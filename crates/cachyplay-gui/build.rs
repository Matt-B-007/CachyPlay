// SPDX-License-Identifier: GPL-3.0-or-later
//! Builds the window: the Rust–Qt bridge, the QML screens (compiled ahead of time by
//! qmlcachegen) and the pictures they show, all built into the program.
use cxx_qt_build::{CxxQtBuilder, QResource, QResources, QmlFile, QmlModule};
use qt_build_utils::QResourceFile;
use std::path::Path;

/// QML files that are one shared object rather than a screen part.
const SINGLETONS: [&str; 6] = [
    "App.qml",
    "Colors.qml",
    "Facts.qml",
    "Notices.qml",
    "Pad.qml",
    "Words.qml",
];

fn files_in(dir: &str, exts: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{dir}: {e}"))
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .and_then(|x| x.to_str())
                .is_some_and(|x| exts.contains(&x))
        })
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    out.sort();
    println!("cargo::rerun-if-changed={dir}");
    out
}

fn main() {
    // QML files must sit at the top of the module (qrc:/qt/qml/CachyPlay/Main.qml): in a
    // subfolder, a file's own folder would shadow the module and its shared objects. So the
    // build works from inside qml/.
    let crate_dir =
        std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets it"));
    std::env::set_current_dir(crate_dir.join("qml")).expect("qml folder");
    let names: Vec<String> = files_in(".", &["qml", "js"])
        .into_iter()
        .map(|f| f.trim_start_matches("./").to_string())
        .collect();
    // The list the self-test checks against what's built in.
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets it"));
    std::fs::write(out.join("window_files.rs"), format!("&{:?}", names))
        .expect("write window_files.rs");
    let qml: Vec<QmlFile> = names
        .iter()
        .cloned()
        .map(|f| {
            let name = Path::new(&f)
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned();
            QmlFile::from(f).singleton(SINGLETONS.contains(&name.as_str()))
        })
        .collect();
    // Pictures: the Blender renders (assets/renders/render.sh) and the logo.
    let mut pictures = QResource::new().prefix("/cachyplay".to_string());
    for (dir, exts, into) in [(
        "../../../assets/renders/out",
        &["jpg", "png"][..],
        "renders",
    )] {
        if !Path::new(dir).is_dir() {
            continue;
        }
        for f in files_in(dir, exts) {
            let name = Path::new(&f)
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned();
            let alias = if into.is_empty() {
                name
            } else {
                format!("{into}/{name}")
            };
            pictures = pictures.file(QResourceFile::new(&f).alias(alias));
        }
    }
    pictures = pictures.file(QResourceFile::new("../../../assets/cachyplay.svg").alias("logo.svg"));
    println!("cargo::rerun-if-changed=../../../assets/cachyplay.svg");
    println!("cargo::rerun-if-changed=../cpp");
    CxxQtBuilder::new_qml_module(QmlModule::new("CachyPlay").qml_files(qml))
        .qt_module("Quick")
        .qt_module("QuickControls2")
        .qt_module("Widgets")
        .include_dir(crate_dir.join("cpp"))
        .cpp_file(crate_dir.join("cpp/app.cpp"))
        .files(["src/bridge.rs", "src/qtapp.rs"])
        .qrc_resources(QResources::new().resource(pictures))
        .build();
}
