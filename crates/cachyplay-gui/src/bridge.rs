// SPDX-License-Identifier: GPL-3.0-or-later
//! The bridge between the QML window and CachyPlay: one object, `Backend`, that runs a command by
//! name (the same commands the window has always used) and tells the window about events.
//!
//! `call` runs on a background thread and answers with `answered(id, ok, json)`, so the window
//! never waits on Steam or the disk. Events (Steam opened, a game crashed, the tray was clicked)
//! arrive as `happened(name, json)`.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        type Backend = super::BackendRust;

        /// Run a command in the background; the answer comes as `answered` with the same id.
        #[qinvokable]
        fn call(self: Pin<&mut Backend>, id: i32, name: &QString, args: &QString);

        /// Run a quick command right away (one that never touches Steam or the network).
        #[qinvokable]
        fn now(self: &Backend, name: &QString, args: &QString) -> QString;

        /// Follow the desktop's light or dark colours ("system"), or force "dark" or "light".
        #[qinvokable]
        fn theme(self: &Backend, which: &QString);

        /// Use this activation token for the next time the window asks to come to the front.
        #[qinvokable]
        fn activation(self: &Backend, token: &QString);

        /// For --check-window only: a real mouse press at a point of the window (`down`), or its
        /// release away from it, so nothing is clicked. Does nothing otherwise.
        #[qinvokable]
        fn press(self: &Backend, x: f64, y: f64, down: bool);

        #[qsignal]
        fn answered(self: Pin<&mut Backend>, id: i32, ok: bool, data: QString);

        #[qsignal]
        fn happened(self: Pin<&mut Backend>, name: QString, data: QString);
    }

    impl cxx_qt::Threading for Backend {}
    impl cxx_qt::Initialize for Backend {}
}

use core::pin::Pin;
use cxx_qt::Threading;
use cxx_qt_lib::QString;

#[derive(Default)]
pub struct BackendRust;

impl cxx_qt::Initialize for qobject::Backend {
    fn initialize(self: Pin<&mut Self>) {
        let thread = self.qt_thread();
        crate::shell::set_sink(Box::new(move |name: &str, data: String| {
            let name = QString::from(name);
            let data = QString::from(&data);
            let _ = thread.queue(move |b| b.happened(name, data));
        }));
    }
}

/// The answer as JSON text: the value on success, the message on failure.
fn answer(name: &str, args: &str) -> (bool, String) {
    let args: serde_json::Value = if args.trim().is_empty() {
        serde_json::Value::Null
    } else {
        match serde_json::from_str(args) {
            Ok(v) => v,
            Err(e) => {
                return (
                    false,
                    serde_json::json!(format!("bad arguments: {e}")).to_string(),
                )
            }
        }
    };
    match crate::dispatch::invoke(name, &args) {
        Ok(v) => (true, v.to_string()),
        Err(e) => (false, serde_json::Value::String(e).to_string()),
    }
}

impl qobject::Backend {
    fn call(self: Pin<&mut Self>, id: i32, name: &QString, args: &QString) {
        let thread = self.qt_thread();
        let (name, args) = (name.to_string(), args.to_string());
        let spawned = std::thread::Builder::new()
            .name(format!("cmd {name}"))
            .spawn(move || {
                let (ok, data) = answer(&name, &args);
                let data = QString::from(&data);
                let _ = thread.queue(move |b| b.answered(id, ok, data));
            });
        if spawned.is_err() {
            crate::shell::log("couldn't start a thread for a command");
        }
    }

    fn activation(&self, token: &QString) {
        let token = token.to_string();
        if !token.is_empty() {
            // Qt's Wayland support hands this to KWin with the next activation request.
            std::env::set_var("XDG_ACTIVATION_TOKEN", token);
        }
    }

    fn press(&self, x: f64, y: f64, down: bool) {
        if crate::WINDOW_CHECK.load(std::sync::atomic::Ordering::Relaxed) {
            crate::qtapp::ffi::press_at(x, y, down);
        }
    }

    fn theme(&self, which: &QString) {
        crate::qtapp::ffi::apply_color_scheme(which);
    }

    fn now(&self, name: &QString, args: &QString) -> QString {
        let (ok, data) = answer(&name.to_string(), &args.to_string());
        QString::from(&serde_json::json!({ "ok": ok, "data": serde_json::from_str::<serde_json::Value>(&data).unwrap_or_default() }).to_string())
    }
}
