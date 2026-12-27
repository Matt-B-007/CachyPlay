// SPDX-License-Identifier: GPL-3.0-or-later
//! "It's frozen: close it": end a game whose picture has stopped. The game's processes are asked to
//! close, then ended if they don't. Steam, its helpers and CachyPlay's own launch helper are left
//! alone: they finish by themselves once the game is gone, so the start is still recorded.

use anyhow::{bail, Result};
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

/// Process names that are never ended, whatever game they belong to.
const LEAVE: [&str; 5] = [
    "steam",
    "steamwebhelper",
    "reaper",
    "cachyplay",
    "cachyplay-gui",
];

/// The processes of a running Steam game: those Steam started with the game's AppID. (Another
/// person's processes can't be read, so they're never found.)
pub fn game_processes(proc_root: &Path, app_id: &str) -> Vec<u32> {
    let ours = std::process::id();
    let want = [
        format!("SteamAppId={app_id}"),
        format!("SteamGameId={app_id}"),
    ];
    let mut out: Vec<u32> = fs::read_dir(proc_root)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok())
        .filter(|pid| *pid != ours)
        .filter(|pid| {
            let dir = proc_root.join(pid.to_string());
            let comm = fs::read_to_string(dir.join("comm")).unwrap_or_default();
            if LEAVE.contains(&comm.trim()) {
                return false;
            }
            fs::read(dir.join("environ")).is_ok_and(|env| {
                env.split(|b| *b == 0)
                    .any(|v| want.iter().any(|w| v == w.as_bytes()))
            })
        })
        .collect();
    out.sort_unstable();
    out
}

fn signal(name: &str, pids: &[u32]) {
    if pids.is_empty() {
        return;
    }
    let mut args = vec![name.to_string(), "--".into()];
    args.extend(pids.iter().map(u32::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let _ = crate::sys::run("kill", &args, Duration::from_secs(5));
}

/// End the game. Waits up to `grace` for it to close by itself first.
pub fn close(proc_root: &Path, app_id: &str, grace: Duration) -> Result<()> {
    if app_id.is_empty() || !app_id.chars().all(|c| c.is_ascii_digit()) {
        bail!("CachyPlay can only close games started from Steam.");
    }
    let first = game_processes(proc_root, app_id);
    if first.is_empty() {
        bail!("The game isn't running any more.");
    }
    signal("-TERM", &first);
    let gone = |limit: Duration| {
        let from = Instant::now();
        while from.elapsed() < limit {
            if game_processes(proc_root, app_id).is_empty() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        game_processes(proc_root, app_id).is_empty()
    };
    if gone(grace) {
        return Ok(());
    }
    // Looked up again: only what still belongs to this game is ended.
    signal("-KILL", &game_processes(proc_root, app_id));
    if gone(Duration::from_secs(5)) {
        return Ok(());
    }
    bail!("The game didn't close. The graphics driver may be stuck: restart the PC.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn only_this_games_processes_are_ended() {
        let sleep = |id: &str| {
            Command::new("sleep")
                .arg("60")
                .env("SteamAppId", id)
                .spawn()
                .unwrap()
        };
        let mut frozen = sleep("990000001");
        let mut other = sleep("990000002");
        let proc_root = Path::new("/proc");
        // The new process shows its environment once it has started.
        let from = Instant::now();
        while game_processes(proc_root, "990000001").is_empty()
            || game_processes(proc_root, "990000002").is_empty()
        {
            assert!(from.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(game_processes(proc_root, "990000001"), [frozen.id()]);
        // Reaped here as Steam's reaper would, so it doesn't stay behind as a finished process.
        let ended = std::thread::spawn(move || frozen.wait().unwrap());
        close(proc_root, "990000001", Duration::from_secs(5)).unwrap();
        assert!(!ended.join().unwrap().success());
        assert!(
            other.try_wait().unwrap().is_none(),
            "another game was ended"
        );
        other.kill().unwrap();
        other.wait().unwrap();
        assert!(close(proc_root, "990000001", Duration::ZERO).is_err());
        assert!(close(proc_root, "heroic-Sugar", Duration::ZERO).is_err());
    }
}
