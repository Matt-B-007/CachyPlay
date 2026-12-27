// SPDX-License-Identifier: GPL-3.0-or-later
//! Every file CachyPlay saves must keep loading in later versions. Each test reads the smallest
//! file an older version could have written (only the fields every version has written) and
//! checks it loads. A new field without `#[serde(default)]` fails here.

fn loads<T: serde::de::DeserializeOwned>(json: &str) -> T {
    serde_json::from_str(json)
        .unwrap_or_else(|e| panic!("an older file no longer loads: {e}\n{json}"))
}

#[test]
fn older_saved_files_still_load() {
    let _: crate::wrapper::LaunchRecord =
        loads(r#"{"app_id":"1","started_at":"2026-01-01T10:00:00Z"}"#);
    let _: crate::manage::ChangeLog = loads(r#"{"app_id":"1"}"#);
    let _: crate::manage::Snapshot =
        loads(r#"{"app_id":"1","account_id":"2","taken_at":"2026-01-01T10:00:00Z"}"#);
    let _: crate::fixes::GameFixes = loads(r#"{"app_id":"1"}"#);
    let _: crate::fixes::GameFixes =
        loads(r#"{"app_id":"1","fixes":[{"id":"x","applied_at":"2026-01-01T10:00:00Z"}]}"#);
    let _: crate::tries::Tries = loads(r#"{}"#);
    let _: crate::keep::KeptInSteam = loads(r#"{"app_id":"1","before":"","after":"%command%"}"#);
    let _: crate::notes::RunNotes = loads(r#"{}"#);
    let _: crate::friend::Friend = loads(r#"{"id":"1"}"#);
    let _: crate::obs::ObsSettings = loads(r#"{}"#);
    let _: crate::gpus::CardSettings = loads(r#"{}"#);
    let _: crate::install::Manifest = loads(r#"{"version":"0.1.0-beta.1"}"#);
    let _: crate::update::Settings = loads(r#"{}"#);
}

#[test]
fn files_from_newer_versions_still_load() {
    // A field this version doesn't know (written by a newer one) is ignored, not an error.
    let _: crate::wrapper::LaunchRecord =
        loads(r#"{"app_id":"1","started_at":"2026-01-01T10:00:00Z","from_the_future":true}"#);
    let _: crate::update::Settings = loads(r#"{"from_the_future":1}"#);
}
