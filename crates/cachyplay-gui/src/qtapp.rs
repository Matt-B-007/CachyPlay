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
