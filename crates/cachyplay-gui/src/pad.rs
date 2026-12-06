// SPDX-License-Identifier: GPL-3.0-or-later
//! Controllers, read straight from /dev/input (Qt 6 has no gamepad module). Every connected
//! controller counts. The window gets a "pad" event for each press: "a", "b", "x", "y", "lb",
//! "rb", "lt", "rt", "start", "back", or a direction ("up", "down", "left", "right"), which
//! repeats while held. "pad-connected" is sent the first time a controller shows up.
//! Nothing is read while Settings › Appearance has the controller turned off.

use evdev::{AbsoluteAxisCode as Abs, Device, EventSummary, KeyCode as Key};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

const REPEAT_AFTER: Duration = Duration::from_millis(380);
const REPEAT_EVERY: Duration = Duration::from_millis(110);
/// How far a stick or trigger goes before it counts, as a share of its travel.
const STICK: f32 = 0.55;

/// One change on one controller: a button or direction going down or up.
#[derive(Debug, Clone, PartialEq)]
struct Change {
    device: PathBuf,
    button: &'static str,
    down: bool,
}

/// The name of a controller button, or None for one CachyPlay doesn't use.
pub(super) fn button_name(key: Key) -> Option<&'static str> {
    Some(match key {
        Key::BTN_SOUTH => "a",
        Key::BTN_EAST => "b",
        Key::BTN_NORTH => "x",
        Key::BTN_WEST => "y",
        Key::BTN_TL => "lb",
        Key::BTN_TR => "rb",
        Key::BTN_TL2 => "lt",
        Key::BTN_TR2 => "rt",
        Key::BTN_SELECT => "back",
        Key::BTN_START => "start",
        Key::BTN_DPAD_UP => "up",
        Key::BTN_DPAD_DOWN => "down",
        Key::BTN_DPAD_LEFT => "left",
        Key::BTN_DPAD_RIGHT => "right",
        _ => return None,
    })
}

/// Where a stick, D-pad hat or trigger is, as the buttons it holds down.
/// `share` is how far it is from the middle (sticks) or from rest (triggers), -1.0 to 1.0.
pub(super) fn axis_buttons(axis: Abs, share: f32) -> Vec<(&'static str, bool)> {
    match axis {
        Abs::ABS_X | Abs::ABS_HAT0X => vec![("left", share < -STICK), ("right", share > STICK)],
        Abs::ABS_Y | Abs::ABS_HAT0Y => vec![("up", share < -STICK), ("down", share > STICK)],
        Abs::ABS_Z => vec![("lt", share > STICK)],
        Abs::ABS_RZ => vec![("rt", share > STICK)],
        _ => vec![],
    }
}

fn is_controller(d: &Device) -> bool {
    d.supported_keys()
        .is_some_and(|k| k.contains(Key::BTN_SOUTH))
}

/// Read one controller until it's unplugged.
fn read_device(path: PathBuf, mut dev: Device, tx: Sender<Change>) {
    let ranges: HashMap<u16, (i32, i32)> = dev
        .get_absinfo()
        .map(|it| {
            it.map(|(code, info)| (code.0, (info.minimum(), info.maximum())))
                .collect()
        })
        .unwrap_or_default();
    loop {
        let Ok(events) = dev.fetch_events() else {
            return; // unplugged
        };
        let mut changes = Vec::new();
        for ev in events {
            match ev.destructure() {
                EventSummary::Key(_, key, value) if value != 2 => {
                    if let Some(b) = button_name(key) {
                        changes.push((b, value == 1));
                    }
                }
                EventSummary::AbsoluteAxis(_, axis, value) => {
                    let (min, max) = ranges.get(&axis.0).copied().unwrap_or((-1, 1));
                    let share = if matches!(axis, Abs::ABS_Z | Abs::ABS_RZ) {
                        (value - min) as f32 / (max - min).max(1) as f32
                    } else {
                        let mid = (min + max) as f32 / 2.0;
                        (value as f32 - mid) / ((max - min) as f32 / 2.0).max(1.0)
                    };
                    changes.extend(axis_buttons(axis, share));
                }
                _ => {}
            }
        }
        for (button, down) in changes {
            if tx
                .send(Change {
                    device: path.clone(),
                    button,
                    down,
                })
                .is_err()
            {
                return;
            }
        }
    }
}

fn wanted() -> bool {
    cachyplay_core::paths::Paths::from_env()
        .map(|p| cachyplay_core::update::Settings::load_read_only(&p).gamepad)
        .unwrap_or(true)
}

/// Start watching for controllers (a background thread for the whole run).
pub(super) fn start() {
    let (tx, rx) = channel::<Change>();
    // Looks for newly connected controllers every few seconds.
    let finder = tx.clone();
    let _ = std::thread::Builder::new()
        .name("pad-find".into())
        .spawn(move || {
            let mut reading: HashSet<PathBuf> = HashSet::new();
            loop {
                if wanted() {
                    for (path, dev) in evdev::enumerate() {
                        if reading.contains(&path) || !is_controller(&dev) {
                            continue;
                        }
                        reading.insert(path.clone());
                        let tx = finder.clone();
                        let _ = std::thread::Builder::new()
                            .name("pad".into())
                            .spawn(move || read_device(path, dev, tx));
                    }
                    // Forget unplugged ones, so plugging back in works.
                    reading.retain(|p| p.exists());
                }
                std::thread::sleep(Duration::from_secs(3));
            }
        });
    let _ = std::thread::Builder::new()
        .name("pad-events".into())
        .spawn(move || {
            let mut held: HashMap<(PathBuf, &'static str), Instant> = HashMap::new();
            let mut down: HashSet<(PathBuf, &'static str)> = HashSet::new();
            let mut announced = false;
            loop {
                match rx.recv_timeout(Duration::from_millis(30)) {
                    Ok(c) => {
                        if !announced {
                            announced = true;
                            crate::shell::emit("pad-connected", ());
                        }
                        let key = (c.device.clone(), c.button);
                        let direction = matches!(c.button, "up" | "down" | "left" | "right");
                        if c.down && !down.contains(&key) {
                            down.insert(key.clone());
                            if wanted() {
                                crate::shell::emit("pad", c.button);
                            }
                            if direction {
                                held.insert(key, Instant::now() + REPEAT_AFTER);
                            }
                        } else if !c.down {
                            down.remove(&key);
                            held.remove(&key);
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
                // Held directions repeat after a moment, then steadily.
                let now = Instant::now();
                for ((_, button), next) in held.iter_mut() {
                    if now >= *next {
                        *next = now + REPEAT_EVERY;
                        if wanted() {
                            crate::shell::emit("pad", *button);
                        }
                    }
                }
            }
        });
}
