// SPDX-License-Identifier: GPL-3.0-or-later
//! Runs a window command by name with its arguments as JSON (`{"app_id": "1240440"}`), and
//! answers with JSON. The commands themselves are the plain functions in the other modules.

use super::*;
use serde_json::Value;

fn arg<T: serde::de::DeserializeOwned>(args: &Value, key: &str) -> CmdResult<T> {
    serde_json::from_value(args.get(key).cloned().unwrap_or(Value::Null))
        .map_err(|e| format!("{key}: {e}"))
}

fn json<T: Serialize>(v: T) -> CmdResult<Value> {
    serde_json::to_value(v).map_err(|e| e.to_string())
}

/// `fallible` commands return `CmdResult<T>`; `plain` ones can't fail. Makes `invoke` and the
/// list of names (`NAMES`, for the tests).
macro_rules! commands {
    (fallible: [$($f:ident($($fa:ident: $ft:ty),*)),* $(,)?];
     plain: [$($p:ident($($pa:ident: $pt:ty),*)),* $(,)?]) => {
        #[cfg(test)]
        pub(super) const NAMES: &[&str] = &[$(stringify!($f),)* $(stringify!($p),)*];

        pub(super) fn invoke(name: &str, args: &Value) -> CmdResult<Value> {
            match name {
                $(stringify!($f) => {
                    $(let $fa: $ft = arg(args, stringify!($fa))?;)*
                    json($f($($fa),*)?)
                })*
                $(stringify!($p) => {
                    $(let $pa: $pt = arg(args, stringify!($pa))?;)*
                    json($p($($pa),*))
                })*
                other => Err(format!("unknown command {other}")),
            }
        }
    };
}

commands!(
    fallible: [
        overview(), game_detail(app_id: String), set_enabled(app_id: String, enabled: bool),
        set_prefer_card(app_id: String, on: bool), live_status(),
        queue_action(action: cachyplay_core::live::Action), keep_in_steam(app_id: String),
        undo_keep_in_steam(app_id: String), auto_enable_new(), cancel_waiting(app_id: String),
        close_steam(), steam_busy(), apply_now(), open_steam(),
        set_your_settings(app_id: String, text: String), reset_shader_cache(app_id: String),
        undo_change(app_id: String, id: String, reason: String), try_again(app_id: String, id: String),
        undo_shader_cache(app_id: String),
        set_run_note(app_id: String, start: String, kind: String, online: Option<bool>),
        set_run_said(app_id: String, start: String, said: String),
        add_my_change(app_id: String, text: String), remove_my_change(app_id: String, at: String),
        set_in_game(app_id: String, text: String), check_game(app_id: String),
        friends(), friend_view(id: String), friend_new(name: String, app_id: String, game: String),
        friend_paste(id: String, text: String), friend_report(id: String, path: String),
        friend_test(id: String, test: cachyplay_core::friend::Test),
        friend_remove_test(id: String, at: String), friend_delete(id: String),
        set_online_only(app_id: String, on: bool), set_recording(app_id: String, mode: String),
        switch_compat_tool(app_id: String, name: String), undo_compat_tool(app_id: String),
        set_obs_capture(app_id: String, on: bool), set_obs_all(on: bool), obs_settings(),
        set_display(app_id: String, display: cachyplay_core::gamescope::Display),
        backup_saves(app_id: String), restore_saves(app_id: String, file: String),
        create_report(app_id: Option<String>, summary: Option<String>, description: Option<String>,
            other_games: Option<bool>, monitor_models: Option<bool>, proton_log: Option<bool>),
        report_header(), report_folders(), saved_reports(),
        open_folder(path: String), restore_all(),
        uninstall(remove_backups: bool, keep_settings: bool, delete_settings: Option<bool>),
        install_self(), skip_version(tag: Option<String>),
        update_status(force: Option<bool>), set_channel(channel: update::Channel),
        dismiss_notice(id: String, key: String), fix_files_status(), show_dismissed_notices(),
        compat_tool_state(), set_compat_tool(on: bool), install_update(to_stable: Option<bool>),
        roll_back(), game_insights(app_id: String), fix_it(app_id: String),
        set_verdict(app_id: String, id: String, worked: bool), pc_check(), delete_proton_logs(),
        self_test(), close_frozen(app_id: String), reset_prefix(app_id: String), undo_prefix_reset(app_id: String),
        delete_kept_prefixes(app_id: String), protondb_rating(app_id: String), app_settings(),
        set_app_setting(key: String, value: Value), open_url(url: String),
        apply_fix(app_id: String, id: String), game_settings_all(), export_settings(),
        cover_file(app_id: String)
    ];
    plain: [
        app_info(), whats_new(), restart_app(), set_visible(visible: bool),
        set_focused(focused: bool), question_done(), last_crash(), dismiss_crash(), log_ui_error(message: String),
        desktop_notice(title: String, body: String)
    ]
);
