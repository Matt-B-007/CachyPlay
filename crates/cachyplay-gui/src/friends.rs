// SPDX-License-Identifier: GPL-3.0-or-later
//! Window commands for Help a friend.

use super::*;
use cachyplay_core::friend::{self, Friend};

/// One friend's case with what CachyPlay makes of it.
#[derive(Serialize)]
pub(super) struct FriendView {
    friend: Friend,
    explained: friend::Explained,
    /// The first message to send them.
    ask: String,
    /// Everything as text, for "Copy everything".
    all: String,
    /// Each test as a line, newest first: (its key, "Proton 10.0-4: ran fine, 45 min", result).
    tests: Vec<(String, String, String)>,
}

#[derive(Serialize)]
pub(super) struct Friends {
    /// (id, name, game), newest first.
    list: Vec<(String, String, String)>,
    /// CachyPlay reports in Downloads: (file name, path).
    reports: Vec<(String, String)>,
}

fn view(p: &Paths, f: Friend) -> FriendView {
    let mine = ctx(p).ok().and_then(|c| friend::mine(&c, &f.app_id));
    let explained = friend::explain(&f, mine.as_ref());
    FriendView {
        ask: friend::first_message(&f),
        all: friend::as_text(&f, &explained),
        tests: f
            .tests
            .iter()
            .rev()
            .map(|t| (t.at.clone(), friend::test_line(t), t.result.clone()))
            .collect(),
        friend: f,
        explained,
    }
}

fn shown(p: &Paths, f: Result<Friend, impl std::fmt::Display>) -> CmdResult<FriendView> {
    f.map(|f| view(p, f)).map_err(|e| format!("{e:#}"))
}

pub(super) fn friends() -> CmdResult<Friends> {
    let p = paths()?;
    Ok(Friends {
        list: friend::all(&p)
            .into_iter()
            .map(|f| (f.id, f.name, f.game))
            .collect(),
        reports: friend::reports_here(&p.home),
    })
}

pub(super) fn friend_view(id: String) -> CmdResult<FriendView> {
    let p = paths()?;
    shown(&p, friend::load(&p, &id))
}

pub(super) fn friend_new(name: String, app_id: String, game: String) -> CmdResult<FriendView> {
    let p = paths()?;
    shown(&p, friend::add(&p, &name, &app_id, &game))
}

pub(super) fn friend_paste(id: String, text: String) -> CmdResult<FriendView> {
    let p = paths()?;
    shown(&p, friend::add_text(&p, &id, &text))
}

pub(super) fn friend_report(id: String, path: String) -> CmdResult<FriendView> {
    let p = paths()?;
    shown(&p, friend::add_report(&p, &id, std::path::Path::new(&path)))
}

pub(super) fn friend_test(id: String, test: friend::Test) -> CmdResult<FriendView> {
    let p = paths()?;
    shown(&p, friend::add_test(&p, &id, test))
}

pub(super) fn friend_remove_test(id: String, at: String) -> CmdResult<FriendView> {
    let p = paths()?;
    shown(&p, friend::remove_test(&p, &id, &at))
}

pub(super) fn friend_delete(id: String) -> CmdResult<()> {
    let p = paths()?;
    friend::delete(&p, &id).map_err(|e| format!("{e:#}"))
}
