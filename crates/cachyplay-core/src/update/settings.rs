// SPDX-License-Identifier: GPL-3.0-or-later
//! App settings: what they are, their defaults, saving with backups, and moving old settings files forward.

use super::*;

/// The settings file's format. Bump it and add a step to `migrate` when the format changes.
pub const SETTINGS_VERSION: u32 = 2;
/// A copy of the settings is kept at most this often (seconds), newest 5 kept.
pub(super) const SETTINGS_BACKUP_EVERY: u64 = 15 * 60;
pub(super) const SETTINGS_BACKUPS_KEPT: usize = 5;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    /// Format of this file (see `SETTINGS_VERSION`). Missing means the format before beta.16.
    #[serde(default)]
    pub settings_version: u32,
    #[serde(default)]
    pub channel: Channel,
    /// Look up games' ProtonDB ratings (sends only the AppID). Off unless turned on.
    #[serde(default)]
    pub protondb: bool,
    /// Bigger text and controller-friendly navigation, for the couch.
    #[serde(default)]
    pub big_screen: bool,
    /// "system" (follow the desktop), "dark" or "light".
    #[serde(default)]
    pub theme: Option<String>,
    /// "Skip this version": this release isn't offered (the next one is).
    #[serde(default)]
    pub skipped_version: Option<String>,
    /// Look for a new version once a day by itself. On unless turned off.
    #[serde(default = "yes")]
    pub daily_check: bool,
    /// The first-run tour was shown (or skipped). New installs show it once by themselves.
    #[serde(default)]
    pub tour_seen: bool,
    /// Show a tray icon with CachyPlay's status. Off unless turned on.
    #[serde(default)]
    pub tray: bool,
    /// Turn CachyPlay on by itself for games installed from now on. Off unless turned on, since
    /// it changes Steam's launch options without asking each time.
    #[serde(default)]
    pub auto_on_new: bool,
    /// Experimental: CachyPlay installed as a Steam compatibility tool. Off unless turned on.
    #[serde(default)]
    pub compat_tool: bool,
    /// A controller moves around the window whenever one is connected. On unless turned off.
    #[serde(default = "yes")]
    pub gamepad: bool,
    /// With the tray icon on: closing the window hides it, and CachyPlay keeps running in the
    /// tray. Off unless turned on (closing quits).
    #[serde(default)]
    pub close_to_tray: bool,
    /// The one-time "still running in the tray" message has been shown.
    #[serde(default)]
    pub close_to_tray_told: bool,
    /// "How did it end?" in a small window when a game closes and only the player can tell. On
    /// unless turned off.
    #[serde(default = "yes")]
    pub ask_on_close: bool,
}

pub(super) fn yes() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            settings_version: 0,
            channel: Channel::default(),
            protondb: false,
            big_screen: false,
            theme: None,
            skipped_version: None,
            daily_check: true,
            tour_seen: false,
            tray: false,
            auto_on_new: false,
            compat_tool: false,
            gamepad: true,
            close_to_tray: false,
            close_to_tray_told: false,
            ask_on_close: true,
        }
    }
}

impl Settings {
    fn file(paths: &Paths) -> PathBuf {
        paths.config.join("settings.json")
    }

    /// Read the settings, bringing an older file up to the current format (and saving it).
    pub fn load(paths: &Paths) -> Settings {
        let Some(raw) = read_json::<serde_json::Value>(&Self::file(paths)) else {
            return Settings {
                settings_version: SETTINGS_VERSION,
                ..Default::default()
            };
        };
        let (value, changed) = migrate(raw);
        let s: Settings = serde_json::from_value(value).unwrap_or_default();
        if changed {
            let _ = s.save(paths);
        }
        s
    }

    /// Read the settings without upgrading or saving the file (for reports and checks).
    pub fn load_read_only(paths: &Paths) -> Settings {
        type Cache = Option<(PathBuf, Option<crate::fsutil::Stamp>, Settings)>;
        static CACHE: std::sync::Mutex<Cache> = std::sync::Mutex::new(None);
        let file = Self::file(paths);
        crate::fsutil::cached(&CACHE, &file, || {
            read_json::<serde_json::Value>(&file)
                .map(|v| migrate(v).0)
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_default()
        })
    }

    /// Save with a temp file and rename, keeping a rolling copy of the previous file.
    pub fn save(&self, paths: &Paths) -> Result<()> {
        let file = Self::file(paths);
        if file.is_file() {
            let dir = paths.config.join("backups");
            let newest = fs::read_dir(&dir)
                .map(|rd| {
                    rd.flatten()
                        .filter(|e| {
                            e.file_name()
                                .to_string_lossy()
                                .starts_with("settings.json.")
                        })
                        .filter_map(|e| e.metadata().ok()?.modified().ok())
                        .max()
                })
                .ok()
                .flatten();
            let due = newest
                .and_then(|t| t.elapsed().ok())
                .is_none_or(|age| age.as_secs() >= SETTINGS_BACKUP_EVERY);
            if due {
                let _ = crate::fsutil::backup(&file, &dir, SETTINGS_BACKUPS_KEPT);
            }
        }
        let mut s = self.clone();
        s.settings_version = SETTINGS_VERSION;
        write_json(&file, &s)
    }
}

/// One step per format version: `MIGRATIONS[n]` turns a version-n file into version n+1.
pub(super) type Migration = fn(&mut serde_json::Value);
pub(super) const MIGRATIONS: [Migration; SETTINGS_VERSION as usize] = [
    // 0 → 1 (beta.16): only the version number was added.
    |_| {},
    // 1 → 2 (beta.17): Skip this version, the daily check switch, the tour and the tray. Someone
    // who already used CachyPlay has seen it, so the tour is offered, not shown by itself.
    |v| {
        v["tour_seen"] = serde_json::json!(true);
    },
];

/// Bring a settings file of any earlier format up to `SETTINGS_VERSION`. Returns the new value and
/// whether anything changed. Each step handles one version, so old files go through all of them.
pub fn migrate(mut v: serde_json::Value) -> (serde_json::Value, bool) {
    if !v.is_object() {
        v = serde_json::json!({});
    }
    let start = v["settings_version"].as_u64().unwrap_or(0) as u32;
    let mut ver = start;
    while ver < SETTINGS_VERSION {
        MIGRATIONS[ver as usize](&mut v);
        ver += 1;
    }
    v["settings_version"] = serde_json::json!(ver.max(start));
    (v, ver != start)
}
