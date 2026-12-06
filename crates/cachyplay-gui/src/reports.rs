// SPDX-License-Identifier: GPL-3.0-or-later
//! Window commands for bug reports.

use super::*;

#[derive(Serialize)]
pub(super) struct ReportResult {
    pub(super) path: String,
    pub(super) folder: String,
    pub(super) name: String,
    pub(super) files: Vec<String>,
    /// The saved summary (personal details removed), for "Copy report".
    pub(super) text: String,
    /// A short part for each place the report may go: [file, label, text].
    pub(super) parts: Vec<(String, String, String)>,
}

/// Save a bug report, with what the person wrote in the Report a problem dialog (if anything).
pub(super) fn create_report(
    app_id: Option<String>,
    summary: Option<String>,
    description: Option<String>,
    other_games: Option<bool>,
    monitor_models: Option<bool>,
    proton_log: Option<bool>,
) -> CmdResult<ReportResult> {
    let p = paths()?;
    let c = ctx(&p).ok();
    let g = match (&app_id, &c) {
        (Some(id), Some(c)) => c.steam.find_game(id),
        _ => None,
    };
    let note = report::UserNote {
        summary: summary.unwrap_or_default(),
        description: description.unwrap_or_default(),
        other_games: other_games.unwrap_or(false),
        monitor_models: monitor_models.unwrap_or(false),
        proton_log: proton_log.unwrap_or(true),
    };
    let r = report::create_with(&p, c.as_ref(), g.as_ref(), Some(&note))
        .map_err(|e| format!("{e:#}"))?;
    Ok(ReportResult {
        folder: r
            .path
            .parent()
            .map(|d| d.display().to_string())
            .unwrap_or_default(),
        name: r
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        path: r.path.display().to_string(),
        files: r.files,
        text: r.text,
        parts: r
            .destinations
            .into_iter()
            .map(|(file, text)| {
                let label = match file.as_str() {
                    f if f.contains("nvidia") => "NVIDIA",
                    f if f.contains("cachyos") => "CachyOS",
                    f if f.contains("developer") => "the game's developer",
                    _ => "GitHub",
                };
                (file, label.to_string(), text)
            })
            .collect(),
    })
}

/// The header lines every report starts with (shown in the Report dialog's preview).
pub(super) fn report_header() -> CmdResult<String> {
    Ok(report::header_text(&paths()?))
}

/// Where reports are saved and where CachyPlay's logs are.
pub(super) fn report_folders() -> CmdResult<serde_json::Value> {
    let p = paths()?;
    Ok(serde_json::json!({
        "reports": p.report_dir().display().to_string(),
        "logs": p.state.display().to_string(),
    }))
}

/* ---------- bug reports ---------- */

#[derive(Serialize)]
pub(super) struct ReportEntry {
    #[serde(flatten)]
    pub(super) report: report::SavedReport,
    pub(super) game: Option<String>,
}

pub(super) fn saved_reports() -> CmdResult<Vec<ReportEntry>> {
    let p = paths()?;
    let games = ctx(&p).map(|c| c.steam.games()).unwrap_or_default();
    Ok(report::saved_reports(&p)
        .into_iter()
        .map(|r| {
            let game = r
                .app_id
                .as_ref()
                .and_then(|id| games.iter().find(|g| &g.app_id == id))
                .map(|g| g.name.clone());
            ReportEntry { report: r, game }
        })
        .collect())
}
