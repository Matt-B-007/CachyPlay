// SPDX-License-Identifier: GPL-3.0-or-later
//! The optional tray icon (off unless turned on in Settings › General), and the desktop
//! notification when a game crashes (sent with the tray on or off). House Standard states: Idle (plain) · Active (lit) · Muted on
//! purpose (red badge) · Needs attention (amber dot) · Problem (red dot) · Disconnected (grey).
//! A state is held at least 400 ms and the icon is only redrawn when the state changes.
//!
//! The icon is a StatusNotifierItem (KDE's tray, over D-Bus), so no extra library is needed.

use cachyplay_core::library::{self, Overview};
use cachyplay_core::live::{self, SteamState};
use cachyplay_core::manage::Ctx;
use cachyplay_core::paths::Paths;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Steam is there, nothing going on.
    Idle,
    /// A game is running with CachyPlay on.
    Active,
    /// A game is running with CachyPlay turned off for it (on purpose).
    Muted,
    /// A fix is being tested, a change waits for Steam to close, or an update is ready.
    Attention,
    /// The last game start crashed or didn't start.
    Problem,
    /// Steam wasn't found.
    Disconnected,
}

impl State {
    fn png(self) -> &'static [u8] {
        match self {
            State::Idle => include_bytes!("../../../assets/tray/idle.png"),
            State::Active => include_bytes!("../../../assets/tray/active.png"),
            State::Muted => include_bytes!("../../../assets/tray/muted.png"),
            State::Attention => include_bytes!("../../../assets/tray/attention.png"),
            State::Problem => include_bytes!("../../../assets/tray/problem.png"),
            State::Disconnected => include_bytes!("../../../assets/tray/disconnected.png"),
        }
    }
}

/// What the tray (or a notification) says.
#[derive(Debug, Clone, PartialEq)]
pub struct Status {
    pub state: State,
    pub tooltip: String,
    /// The game that crashed or didn't start, when the state is Problem.
    pub problem: Option<String>,
}

/// An update is ready (set when the app checks for updates).
pub static UPDATE_READY: AtomicBool = AtomicBool::new(false);

/// Work out the status from Steam and the game list. Only called when something changed.
pub fn compute(p: &Paths, c: Result<&Ctx, String>) -> Status {
    let ctx = match c {
        Ok(c) => c,
        Err(_) => {
            return Status {
                state: State::Disconnected,
                tooltip: "CachyPlay: Steam wasn't found".into(),
                problem: None,
            }
        }
    };
    let ov: Overview = library::overview(p, Ok(ctx));
    let sessions = ctx.sessions();
    let steam_open = live::steam_state(&ctx.proc_root) != SteamState::Closed;
    let name = |id: &str| {
        ov.games
            .iter()
            .find(|g| g.app_id == id)
            .map(|g| g.name.clone())
            .unwrap_or_else(|| format!("Game {id}"))
    };
    let running = sessions
        .iter()
        .rev()
        .find(|s| s.end.is_none())
        .filter(|_| steam_open);
    let last_done = sessions.iter().rev().find(|s| s.end.is_some());
    let failed = last_done.and_then(|s| {
        ov.games
            .iter()
            .find(|g| g.app_id == s.app_id && g.last_failed)
    });
    let testing = ov.games.iter().find(|g| {
        g.stage
            .as_deref()
            .is_some_and(|s| s.starts_with("Testing a fix"))
    });
    let waiting = ov.games.iter().find(|g| g.waiting.is_some());
    let (state, tooltip) = if let (Some(g), None) = (failed, running) {
        (
            State::Problem,
            format!("CachyPlay: {} crashed or didn't start last time", g.name),
        )
    } else if let Some(s) = running {
        let on = ov.games.iter().any(|g| g.app_id == s.app_id && g.enabled);
        if on {
            (
                State::Active,
                format!("CachyPlay: playing {}", name(&s.app_id)),
            )
        } else {
            (
                State::Muted,
                format!("CachyPlay: off for {} (you turned it off)", name(&s.app_id)),
            )
        }
    } else if UPDATE_READY.load(Ordering::Relaxed) {
        (State::Attention, "CachyPlay: an update is ready".into())
    } else if let Some(g) = waiting {
        (
            State::Attention,
            format!(
                "CachyPlay: a change for {} waits for Steam to close",
                g.name
            ),
        )
    } else if let Some(g) = testing {
        (
            State::Attention,
            format!("CachyPlay: testing a fix for {}", g.name),
        )
    } else {
        (State::Idle, "CachyPlay".into())
    };
    Status {
        state,
        tooltip,
        problem: failed
            .filter(|_| state == State::Problem)
            .map(|g| g.app_id.clone()),
    }
}

struct Shown {
    status: Status,
    since: Instant,
}

static SHOWN: Mutex<Option<Shown>> = Mutex::new(None);
const HOLD: Duration = Duration::from_millis(400);

/// The tray item KDE's panel shows.
struct Item {
    status: Status,
}

/// A PNG as the ARGB32 picture StatusNotifierItem wants.
fn pixmap(png_bytes: &[u8]) -> Option<ksni::Icon> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(png_bytes))
        .read_info()
        .ok()?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let rgba: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => buf[..info.buffer_size()].to_vec(),
        png::ColorType::Rgb => buf[..info.buffer_size()]
            .chunks(3)
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        _ => return None,
    };
    let data = rgba
        .chunks(4)
        .flat_map(|p| [p[3], p[0], p[1], p[2]])
        .collect();
    Some(ksni::Icon {
        width: info.width as i32,
        height: info.height as i32,
        data,
    })
}

impl ksni::Tray for Item {
    fn id(&self) -> String {
        "cachyplay".into()
    }
    fn title(&self) -> String {
        "CachyPlay".into()
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        pixmap(self.status.state.png()).into_iter().collect()
    }
    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: self.status.tooltip.clone(),
            ..Default::default()
        }
    }
    fn activate(&mut self, _x: i32, _y: i32) {
        crate::shell::show_window_with(click_token());
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::StandardItem;
        vec![
            StandardItem {
                label: "Open CachyPlay".into(),
                activate: Box::new(|_: &mut Self| crate::shell::show_window_with(click_token())),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Quit".into(),
                activate: Box::new(|_: &mut Self| crate::shell::quit()),
                ..Default::default()
            }
            .into(),
        ]
    }
}

/// The activation token Plasma sends with a tray click. It can arrive just after the click, so
/// this waits a moment for it.
fn click_token() -> Option<String> {
    for _ in 0..20 {
        if let Some(t) = ksni::current_xdg_activation_token() {
            return Some(t);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    None
}

static TRAY: Mutex<Option<ksni::blocking::Handle<Item>>> = Mutex::new(None);

/// Show or remove the tray icon to match the setting.
pub fn apply(on: bool) -> Result<(), String> {
    use ksni::blocking::TrayMethods;
    let Ok(mut tray) = TRAY.lock() else {
        return Err("tray lock".into());
    };
    if !on {
        if let Some(t) = tray.take() {
            t.shutdown();
        }
        if let Ok(mut s) = SHOWN.lock() {
            *s = None;
        }
        return Ok(());
    }
    if tray.is_some() {
        return Ok(());
    }
    let item = Item {
        status: Status {
            state: State::Idle,
            tooltip: "CachyPlay".into(),
            problem: None,
        },
    };
    let handle = item.spawn().map_err(|e| {
        format!(
            "The tray icon couldn't be shown ({e}). CachyPlay uses desktop notifications instead."
        )
    })?;
    *tray = Some(handle);
    Ok(())
}

/// Redraw the tray if the status changed (and the last state has been shown for 400 ms).
/// Returns true when the status changed.
pub fn update(status: &Status) -> bool {
    let Ok(mut shown) = SHOWN.lock() else {
        return false;
    };
    if let Some(s) = shown.as_ref() {
        if s.status == *status || s.since.elapsed() < HOLD {
            return false;
        }
    }
    *shown = Some(Shown {
        status: status.clone(),
        since: Instant::now(),
    });
    if let Ok(tray) = TRAY.lock() {
        if let Some(t) = tray.as_ref() {
            let status = status.clone();
            t.update(move |item| item.status = status);
        }
    }
    true
}

/// The notice when a game crashes or doesn't start: the game's name, what happened and the next
/// step, in the game page's own words.
pub fn crash_notice(name: &str, summary: &cachyplay_core::advice::Summary) -> (String, String) {
    let next = match summary.todo.as_deref() {
        // "Fix it" is a button on the game's page, which the notice opens.
        Some(t) if t.starts_with("Press Fix it") => {
            format!(
                "Open the game and press Fix it{}",
                &t["Press Fix it".len()..]
            )
        }
        Some(t) => t.to_string(),
        None => "Open the game to see why and what to try.".into(),
    };
    let what = summary.what.trim();
    let body = if what.is_empty() {
        next
    } else {
        format!("{what} {next}")
    };
    (format!("{name} stopped unexpectedly"), body)
}

/// A notification about one game with an "Open the game" button: clicking it (or the notice)
/// opens that game's page. Shown whether or not the tray icon is on. Falls back to a plain notice
/// when the desktop's notification service can't be reached over D-Bus.
pub fn notify_game(app_id: &str, title: &str, body: &str) {
    let (app_id, title, body) = (app_id.to_string(), title.to_string(), body.to_string());
    let spawned = std::thread::Builder::new()
        .name("notice".into())
        .spawn(move || {
            if notice_with_action(&app_id, &title, &body).is_err() {
                notify(&title, &body);
            }
        });
    if spawned.is_err() {
        crate::shell::log("couldn't start the notification thread");
    }
}

/// Send the notice and wait for a click (or for it to close).
fn notice_with_action(app_id: &str, title: &str, body: &str) -> zbus::Result<()> {
    use std::collections::HashMap;
    use zbus::zvariant::Value;
    let conn = zbus::blocking::Connection::session()?;
    let proxy = zbus::blocking::Proxy::new(
        &conn,
        "org.freedesktop.Notifications",
        "/org/freedesktop/Notifications",
        "org.freedesktop.Notifications",
    )?;
    // Listen before sending, so a quick click isn't missed.
    let signals = proxy.receive_all_signals()?;
    let mut hints: HashMap<&str, Value> = HashMap::new();
    hints.insert(
        "desktop-entry",
        Value::from("io.github.matt-b-007.cachyplay"),
    );
    let id: u32 = proxy.call(
        "Notify",
        &(
            "CachyPlay",
            0u32,
            "io.github.matt-b-007.cachyplay",
            title,
            body,
            vec!["default", "Open the game", "open", "Open the game"],
            hints,
            -1i32,
        ),
    )?;
    let mut token = None;
    for m in signals {
        let member = m
            .header()
            .member()
            .map(|n| n.to_string())
            .unwrap_or_default();
        match member.as_str() {
            // Sent just before ActionInvoked: lets the window come forward on Wayland.
            "ActivationToken" => {
                if let Ok((nid, t)) = m.body().deserialize::<(u32, String)>() {
                    if nid == id {
                        token = Some(t);
                    }
                }
            }
            "ActionInvoked" => {
                if let Ok((nid, _key)) = m.body().deserialize::<(u32, String)>() {
                    if nid == id {
                        open_game(app_id, token.take());
                        return Ok(());
                    }
                }
            }
            "NotificationClosed" => {
                if let Ok((nid, _why)) = m.body().deserialize::<(u32, u32)>() {
                    if nid == id {
                        return Ok(());
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// Bring the window forward on a game's page.
fn open_game(app_id: &str, token: Option<String>) {
    crate::shell::emit(
        "show-game",
        serde_json::json!({ "app_id": app_id, "token": token.unwrap_or_default() }),
    );
}

/// A plain desktop notification, without a button. Best-effort: needs notify-send.
pub fn notify(title: &str, body: &str) {
    let _ = std::process::Command::new("notify-send")
        .args([
            "--app-name=CachyPlay",
            "--icon=io.github.matt-b-007.cachyplay",
            title,
            body,
        ])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_state_has_an_icon() {
        for s in [
            State::Idle,
            State::Active,
            State::Muted,
            State::Attention,
            State::Problem,
            State::Disconnected,
        ] {
            assert!(
                pixmap(s.png()).is_some_and(|i| i.data.len() == (i.width * i.height * 4) as usize)
            );
        }
    }

    #[test]
    fn the_crash_notice_names_the_game_what_happened_and_the_next_step() {
        let summary = |todo: Option<&str>| cachyplay_core::advice::Summary {
            light: cachyplay_core::advice::Light::Red,
            what: "Crashed 6 times since its update yesterday.".into(),
            why: None,
            todo: todo.map(str::to_string),
            fix_id: None,
            fix_label: None,
        };
        let (title, body) = crash_notice(
            "Moon Sweepers",
            &summary(Some("Press Fix it to try: Start in Direct3D 12.")),
        );
        assert_eq!(title, "Moon Sweepers stopped unexpectedly");
        assert_eq!(
            body,
            "Crashed 6 times since its update yesterday. Open the game and press Fix it to try: Start in Direct3D 12."
        );
        let (_, body) = crash_notice("Moon Sweepers", &summary(None));
        assert!(
            body.ends_with("Open the game to see why and what to try."),
            "{body}"
        );
    }

    #[test]
    fn no_steam_means_disconnected() {
        let d = tempfile::tempdir().unwrap();
        let p = Paths::isolated(d.path());
        let s = compute(&p, Err("no Steam".into()));
        assert_eq!(s.state, State::Disconnected);
    }
}
