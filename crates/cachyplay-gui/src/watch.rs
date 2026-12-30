// SPDX-License-Identifier: GPL-3.0-or-later
//! Watching for changes so the window doesn't have to keep asking.

use super::*;

/* ---------- watching for changes (instead of the window asking every few seconds) ---------- */

/// Whether the window can be seen and has focus. Hidden: nothing is refreshed; unfocused: slower.
pub(super) static VISIBLE: AtomicBool = AtomicBool::new(true);
pub(super) static FOCUSED: AtomicBool = AtomicBool::new(true);
/// Set when the window comes back, so the watcher looks at once instead of waiting.
pub(super) static CHECK_NOW: AtomicBool = AtomicBool::new(true);
/// "Apply now" asked Steam to close at this moment: open it again once it has closed and the
/// waiting changes have run. Forgotten after a few minutes, so a later close the player makes
/// themselves never reopens Steam.
static REOPEN_ASKED: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);
const REOPEN_WITHIN: Duration = Duration::from_secs(180);

pub(super) fn reopen_steam_after_close() {
    if let Ok(mut r) = REOPEN_ASKED.lock() {
        *r = Some(Instant::now());
    }
    CHECK_NOW.store(true, Ordering::Relaxed);
}

pub(super) fn cancel_reopen() {
    if let Ok(mut r) = REOPEN_ASKED.lock() {
        *r = None;
    }
}

/// True once per "Apply now", if Steam closed soon enough after it.
fn take_reopen() -> bool {
    REOPEN_ASKED
        .lock()
        .ok()
        .and_then(|mut r| r.take())
        .is_some_and(|at| at.elapsed() < REOPEN_WITHIN)
}

/// How long the watcher waits between looks.
pub(super) fn watch_interval(visible: bool, focused: bool, waiting: bool) -> Duration {
    match (visible, focused) {
        (true, true) => Duration::from_secs(3),
        (true, false) => Duration::from_secs(10),
        // Hidden: the window isn't redrawn at all; a light look keeps the tray or notifications
        // current and runs changes waiting for Steam to close.
        (false, _) if waiting => Duration::from_secs(5),
        (false, _) => Duration::from_secs(10),
    }
}

/// The window tells the watcher when it's hidden (minimized, another workspace) or shown again.
pub(super) fn set_visible(visible: bool) {
    VISIBLE.store(visible, Ordering::Relaxed);
    if visible {
        CHECK_NOW.store(true, Ordering::Relaxed);
    }
}

/// The window has focus (looks every 3 s) or not (every 10 s); coming back looks at once.
pub(super) fn set_focused(focused: bool) {
    FOCUSED.store(focused, Ordering::Relaxed);
    if focused {
        CHECK_NOW.store(true, Ordering::Relaxed);
    }
}

/// When each folder Protons are installed in last changed (a Proton added or removed changes it),
/// and each Proton in the system-wide folder (CachyOS's proton-cachyos package updates in place,
/// keeping its folder's name).
fn proton_folders(c: &Ctx) -> Vec<Option<std::time::SystemTime>> {
    let system = cachyplay_core::compat::system_tools();
    let system_tools: Vec<PathBuf> = std::fs::read_dir(&system)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .collect();
    std::iter::once(c.steam.root.join("compatibilitytools.d"))
        .chain([system])
        .chain(system_tools)
        .chain(
            c.steam
                .library_folders()
                .into_iter()
                .map(|l| l.join("steamapps/common")),
        )
        .map(|d| std::fs::metadata(d).and_then(|m| m.modified()).ok())
        .collect()
}

/// Which exact build each Proton is now, so later starts (and earlier ones) can name theirs.
fn keep_proton_builds(p: &Paths, c: &Ctx) {
    let tools = cachyplay_core::compat::installed(&c.steam.root, &c.steam.library_folders());
    cachyplay_core::protonbuilds::record(p, &tools);
}

/// The card's readings for a start that doesn't go through CachyPlay's launch helper (which
/// records its own): which start, and the recorder. Dropped readings cost nothing but the file.
struct Recording {
    app_id: String,
    start: cachyplay_core::clock::DateTime,
    recorder: cachyplay_core::gpulog::Recorder,
}

/// Start or stop recording as games start and end, CachyPlay on or off for them.
fn keep_recording(p: &Paths, c: &Ctx, now: &mut Option<Recording>) {
    use cachyplay_core::{clock, frozen, gpulog, notes};
    let sessions = c.sessions();
    let at = clock::now_local();
    // Playing, for long enough that the launch helper would have started its own recording.
    let playing = sessions.iter().rev().find(|s| {
        let ran = clock::between(s.start, at);
        s.end.is_none() && ran > clock::secs(10) && ran < clock::hours(12)
    });
    if let Some(r) = now.take() {
        if playing.is_some_and(|s| s.app_id == r.app_id && s.start == r.start) {
            *now = Some(r);
            return;
        }
        r.recorder.stop();
    }
    let Some(s) = playing else { return };
    if gpulog::of_start(&gpulog::for_game(p, &s.app_id), s.start).is_some()
        || frozen::game_processes(&c.proc_root, &s.app_id).is_empty()
    {
        return;
    }
    if let Some(recorder) = gpulog::start(p, &s.app_id, &notes::key(s.start)) {
        *now = Some(Recording {
            app_id: s.app_id.clone(),
            start: s.start,
            recorder,
        });
    }
}

/// The newest start just ended: write down what it showed, on a thread of its own (long
/// performance recordings take a while to sum up).
fn settle_ended(p: &Paths, c: &Ctx) {
    let sessions = c.sessions();
    let Some(s) = sessions.last().filter(|s| s.end.is_some()) else {
        return;
    };
    let (p, id) = (p.clone(), s.app_id.clone());
    let _ = std::thread::Builder::new()
        .name("settle".into())
        .spawn(move || cachyplay_core::wrapper::settle_now(&p, &id));
}

/// A question about a start that just ended, for the small window ("how-ended").
#[derive(Debug, Clone, Serialize)]
pub(super) struct Question {
    app_id: String,
    name: String,
    start: String,
    when: String,
    secs: i64,
    long: bool,
    after: String,
}

/// The question's window is open: look more often, so it goes away soon after a game starts.
static ASKING: AtomicBool = AtomicBool::new(false);

/// It was answered or put off.
pub(super) fn question_done() {
    ASKING.store(false, Ordering::Relaxed);
}

/// What to do about asking right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Asking {
    /// A game is running: never over a game. The question stays on the game's page.
    Never,
    /// The game's programs are still closing.
    Wait,
    Now,
}

/// How long a game may take to close, and to have its crash written down, before it's asked about.
const SETTLE: Duration = Duration::from_secs(3);
const GIVE_UP: Duration = Duration::from_secs(120);

pub(super) fn may_ask(running: bool, still_closing: bool, since: Duration) -> Asking {
    if running || since > GIVE_UP {
        Asking::Never
    } else if still_closing || since < SETTLE {
        Asking::Wait
    } else {
        Asking::Now
    }
}

/// Whether any game is being played (as far as Steam's log knows).
fn a_game_runs(sessions: &[cachyplay_core::crashmatch::Session]) -> bool {
    let now = cachyplay_core::clock::now_local();
    sessions.iter().any(|s| {
        s.end.is_none()
            && cachyplay_core::clock::between(s.start, now) < cachyplay_core::clock::hours(12)
    })
}

/// The start that ended last, if it did so in the last few minutes.
fn just_ended(
    sessions: &[cachyplay_core::crashmatch::Session],
) -> Option<&cachyplay_core::crashmatch::Session> {
    let now = cachyplay_core::clock::now_local();
    sessions
        .iter()
        .filter(|s| s.end.is_some())
        .max_by_key(|s| s.end)
        .filter(|s| {
            s.end.is_some_and(|e| {
                cachyplay_core::clock::between(e, now) < cachyplay_core::clock::secs(300)
            })
        })
}

/// The question about that start, when only the player can tell how it ended and it matters.
fn question_about(c: &Ctx, s: &cachyplay_core::crashmatch::Session) -> Option<Question> {
    let game = c.steam.find_game(&s.app_id)?;
    let p = cachyplay_core::advice::insights(c, &game).progress;
    let ask = p.ask.filter(|_| p.ask_on_close)?;
    (ask.start == cachyplay_core::notes::key(s.start)).then_some(Question {
        app_id: game.app_id,
        name: game.name,
        start: ask.start,
        when: ask.when,
        secs: ask.secs,
        long: ask.long,
        after: ask.after,
    })
}

/// Open the question's window when a game has just closed, and close it when one starts.
fn ask_how_it_ended(p: &Paths, c: &Ctx, ended_at: &mut Option<Instant>, asked: &mut String) {
    let open = ASKING.load(Ordering::Relaxed);
    if ended_at.is_none() && !open {
        return;
    }
    let sessions = c.sessions();
    let running = a_game_runs(&sessions);
    if open && running {
        ASKING.store(false, Ordering::Relaxed);
        crate::shell::log("a game started: the question about the last one is put away");
        crate::shell::emit("how-ended-close", ());
    }
    let Some(at) = *ended_at else { return };
    let last = just_ended(&sessions);
    let closing = last.is_some_and(|s| {
        !cachyplay_core::frozen::game_processes(&c.proc_root, &s.app_id).is_empty()
    });
    match may_ask(running, closing, at.elapsed()) {
        Asking::Wait => {}
        Asking::Never => *ended_at = None,
        Asking::Now => {
            *ended_at = None;
            if !update::Settings::load_read_only(p).ask_on_close {
                return;
            }
            let Some(q) = last.and_then(|s| question_about(c, s)) else {
                return;
            };
            let key = format!("{} {}", q.app_id, q.start);
            if *asked != key {
                *asked = key;
                ASKING.store(true, Ordering::Relaxed);
                crate::shell::log(&format!("asked how {} ended ({})", q.name, q.start));
                crate::shell::emit("how-ended", &q);
            }
        }
    }
}

/// Tell the player a game crashed or didn't start: which game, what happened and the next step,
/// with a button that opens the game's page.
fn crash_notice(c: &Result<&Ctx, String>, status: &tray::Status) {
    let game = status
        .problem
        .as_deref()
        .zip(c.as_ref().ok())
        .and_then(|(id, c)| c.steam.find_game(id).map(|g| (c, g)));
    match game {
        Some((c, g)) => {
            let summary = cachyplay_core::advice::insights(c, &g).summary;
            let (title, body) = cachyplay_core::crashnotice::text(&g.name, &summary);
            tray::notify_game(&g.app_id, &title, &body);
        }
        // Not a Steam game CachyPlay can open a page for: the plain notice.
        None => tray::notify(
            "A game stopped unexpectedly",
            &format!(
                "{}. Open CachyPlay to see why and what to try.",
                status.tooltip.trim_start_matches("CachyPlay: ")
            ),
        ),
    }
}

/// A background thread that looks at Steam and CachyPlay's data, and tells the window (event
/// "live") only when something changed: Steam opened or closed, a game started, ended or crashed,
/// or a change waiting for Steam ran. Linux has no simple signal for "a game started", so this is
/// a cheap look every few seconds on this thread, never on the window's thread.
pub(super) fn watch() {
    use cachyplay_core::live::{self, SteamState};
    let mut last_sent: Option<Live> = None;
    let mut last_steam: Option<SteamState> = None;
    let mut last_look = Instant::now() - Duration::from_secs(60);
    let mut pending_ran: Vec<String> = Vec::new();
    // The tray/notification status, worked out again only when something changed.
    let mut status_key: Option<(String, SteamState, bool, bool)> = None;
    let mut last_status: Option<tray::Status> = None;
    // Finding Steam and the logged-in account, kept for a minute (sooner if it failed).
    let mut kept_ctx: Option<(Instant, CmdResult<Ctx>)> = None;
    // The folders Protons are installed in, to notice one added or removed.
    let mut protons_seen: Option<Vec<Option<std::time::SystemTime>>> = None;
    // Games started and ended, to write down what a start showed even with CachyPlay off for it.
    let mut starts_seen: Option<u128> = None;
    let mut recording: Option<Recording> = None;
    // When a start ended that hasn't been looked at for the question yet, and the last one asked.
    let mut ended_at: Option<Instant> = None;
    let mut asked = String::new();
    loop {
        std::thread::sleep(Duration::from_millis(250));
        let Ok(p) = paths() else { continue };
        let visible = VISIBLE.load(Ordering::Relaxed);
        let waiting_now = !live::queue(&p).is_empty();
        let mut every = watch_interval(visible, FOCUSED.load(Ordering::Relaxed), waiting_now);
        if ended_at.is_some() || ASKING.load(Ordering::Relaxed) {
            every = every.min(Duration::from_secs(2));
        }
        let due = last_look.elapsed() >= every;
        if !(due || (visible && CHECK_NOW.swap(false, Ordering::Relaxed))) {
            continue;
        }
        last_look = Instant::now();
        // What Qt complained about since the last look, into CachyPlay's log (and bug reports).
        crate::qtapp::log_window_warnings();
        let stale = kept_ctx
            .as_ref()
            .is_none_or(|(at, c)| c.is_err() || at.elapsed() >= Duration::from_secs(60));
        if stale {
            kept_ctx = Some((Instant::now(), ctx(&p)));
        }
        let Some((_, c)) = kept_ctx.as_ref() else {
            continue;
        };
        let c = c.as_ref().map_err(Clone::clone);
        let steam = c
            .as_ref()
            .map(|c| live::steam_state(&c.proc_root))
            .unwrap_or(SteamState::Closed);
        if let Ok(c) = &c {
            if last_steam.is_some_and(|s| s != SteamState::Closed)
                && steam == SteamState::Closed
                && waiting_now
            {
                let bin = library::installed_cli(&p);
                match live::run_queue(c, bin.as_deref()) {
                    Ok(lines) => pending_ran.extend(lines),
                    Err(e) => pending_ran.push(format!("{e:#}")),
                }
            }
            if last_steam.is_some_and(|s| s != SteamState::Closed)
                && steam == SteamState::Closed
                && take_reopen()
            {
                if let Err(e) = super::game::open_steam() {
                    pending_ran.push(e);
                }
            }
        }
        last_steam = Some(steam);
        if let Ok(c) = &c {
            // A Proton was installed or removed: the first-pick Proton of games set to CachyPlay
            // in Steam is worked out again (advice::settle). Seeing the folders costs a stat each.
            let now = proton_folders(c);
            if protons_seen.as_ref().is_some_and(|s| *s != now) {
                keep_proton_builds(&p, c);
                cachyplay_core::advice::settle_cachyplay_games(c);
            }
            protons_seen = Some(now);
            // A game started or ended (and once when CachyPlay opens): keep what the kernel log
            // says about graphics crashes, which it forgets after two restarts. The launch helper
            // does this only for games CachyPlay is on for.
            let starts = live::sessions_fingerprint(c);
            if starts_seen != Some(starts) {
                let logs = cachyplay_core::evidence::kernel_logs_now();
                cachyplay_core::evidence::keep_crash_history(&p, &logs);
                keep_proton_builds(&p, c);
                if starts_seen.is_some() {
                    settle_ended(&p, c);
                    ended_at = Some(Instant::now());
                }
                starts_seen = Some(starts);
            }
        }
        if let Ok(c) = &c {
            keep_recording(&p, c, &mut recording);
            ask_how_it_ended(&p, c, &mut ended_at, &mut asked);
        }
        let token = c.as_ref().map(|c| live::token(c)).unwrap_or_default();

        // Tray icon, and a notice when a game crashes (with the tray on or off).
        let tray_on = update::Settings::load_read_only(&p).tray;
        let key = (
            token.clone(),
            steam,
            tray::UPDATE_READY.load(Ordering::Relaxed),
            c.is_ok(),
        );
        if status_key.as_ref() != Some(&key) {
            status_key = Some(key);
            let status = tray::compute(&p, c.clone());
            let became_problem = status.state == tray::State::Problem
                && last_status
                    .as_ref()
                    .is_some_and(|s| s.state != tray::State::Problem);
            if tray_on {
                tray::update(&status);
            }
            if became_problem && !(visible && FOCUSED.load(Ordering::Relaxed)) {
                crash_notice(&c, &status);
            }
            last_status = Some(status);
        }

        if !visible {
            continue; // nothing is redrawn while hidden; the window catches up when shown
        }
        let Ok(_) = &c else { continue };
        let now = Live {
            steam,
            token,
            waiting: live::queue(&p),
            ran: std::mem::take(&mut pending_ran),
        };
        let changed = last_sent.as_ref().is_none_or(|l| {
            l.steam != now.steam || l.token != now.token || l.waiting != now.waiting
        });
        if changed || !now.ran.is_empty() {
            crate::shell::emit("live", &now);
            last_sent = Some(Live { ran: vec![], ..now });
        }
    }
}
