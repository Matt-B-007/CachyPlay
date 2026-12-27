// SPDX-License-Identifier: GPL-3.0-or-later
//! Starting Qt and the window (cpp/app.cpp).

#[cxx_qt::bridge]
pub mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cachyplay/app.h");

        #[cxx_name = "runWindow"]
        fn run_window() -> i32;

        #[cxx_name = "applyColorScheme"]
        fn apply_color_scheme(which: &QString);

        #[cxx_name = "resourceExists"]
        fn resource_exists(path: &QString) -> bool;

        #[cxx_name = "pressAt"]
        fn press_at(x: f64, y: f64, down: bool);

        #[cxx_name = "takeWindowWarnings"]
        fn take_window_warnings() -> QString;
    }
}

/// Write Qt's warnings since the last call to CachyPlay's log, each different one once per run, so a
/// bug report shows what the window complained about. Called by the watcher thread.
pub fn log_window_warnings() {
    use std::collections::HashSet;
    use std::sync::Mutex;
    static LOGGED: Mutex<Option<HashSet<String>>> = Mutex::new(None);
    let text = ffi::take_window_warnings().to_string();
    if text.is_empty() {
        return;
    }
    let mut logged = LOGGED.lock().unwrap_or_else(|e| e.into_inner());
    let logged = logged.get_or_insert_with(HashSet::new);
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        if logged.insert(line.to_string()) {
            let line: String = line.chars().take(2000).collect();
            crate::shell::log(&format!("window warning: {line}"));
        }
    }
}

/// The QML files the window is made of, all built into the program (checked by
/// `--self-test --quick`).
pub fn missing_window_files() -> Vec<String> {
    crate::WINDOW_FILES
        .iter()
        .map(|f| format!(":/qt/qml/CachyPlay/{f}"))
        .filter(|f| !ffi::resource_exists(&cxx_qt_lib::QString::from(f.as_str())))
        .collect()
}
