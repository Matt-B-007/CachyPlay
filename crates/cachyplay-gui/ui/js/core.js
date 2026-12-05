// SPDX-License-Identifier: GPL-3.0-or-later
"use strict";
// The basics: talking to CachyPlay, state, the DOM helper, messages, loading and the top bar.

const invoke = (cmd, args) => window.__TAURI__.core.invoke(cmd, args);

const state = {
  overview: null,
  selected: null,
  query: "",
  covers: new Map(),
  busy: false,
  update: null,
};

const BADGE_TEXT = {
  ready: "Ready",
  fix_available: "Fix available",
  your_tweaks: "Your tweaks",
  last_failed: "Last start failed",
  crashed: "Crashed recently",
  off: "Not using CachyPlay",
};

/* ---------- tiny DOM helper (no innerHTML: game names are data) ---------- */
function h(tag, attrs = {}, ...kids) {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (v === null || v === undefined || v === false) continue;
    if (k === "class") el.className = v;
    else if (k.startsWith("on")) el.addEventListener(k.slice(2), v);
    else el.setAttribute(k, v === true ? "" : v);
  }
  for (const kid of kids.flat()) {
    if (kid === null || kid === undefined || kid === false) continue;
    el.append(kid instanceof Node ? kid : document.createTextNode(possessives(String(kid))));
  }
  return el;
}

/* "Moon Sweepers's fix" reads better as "Moon Sweepers' fix" (names ending in s). */
function possessives(text) {
  return text.includes("s's") ? text.replace(/\b([A-Z0-9][\w-]*s)'s(?![\w])/g, "$1'") : text;
}

const $ = (id) => document.getElementById(id);

/* ---------- toasts ---------- */
function toast(message, kind = "info", action) {
  // When CachyPlay itself fails, offer the one useful next step.
  if (kind === "error" && !action) action = { label: "Report", run: () => openReport({ appId: state.selected, problem: message }) };
  const box = $("toasts");
  placeToasts();
  // An older message's button (Undo, Close Steam) belongs to a moment that has passed.
  for (const old of box.querySelectorAll(".toast")) {
    if (old.querySelector("button")) old.remove();
  }
  while (box.children.length >= 3) box.firstElementChild.remove();
  const t = h("div", { class: `toast ${kind}` }, h("p", {}, message));
  if (action) t.append(h("button", { class: "secondary", onclick: () => { t.remove(); action.run(); } }, action.label));
  box.append(t);
  setTimeout(() => t.remove(), action ? 12000 : 6000);
  return t;
}

/* Messages show above an open dialog (a dialog covers everything outside itself). */
function placeToasts() {
  const open = [...document.querySelectorAll("dialog[open]")].pop();
  const host = open || document.body;
  if ($("toasts").parentElement !== host) host.append($("toasts"));
}
/* ---------- loading ---------- */
state.tab = "overview";
state.detail = null;
state.insights = new Map();
state.protondb = new Map();
state.settings = {};

async function load() {
  const before = new Map(((state.overview && state.overview.games) || []).map((g) => [g.app_id, g.stage || ""]));
  try {
    state.overview = await invoke("overview");
  } catch (e) {
    state.overview = { version: "", games: [], steam: null, steam_error: String(e), installed_cli: null, system_crashes: null, system: {} };
  }
  noticeConfirmed(before);
  renderChrome();
  renderRail();
  if (state.settings.auto_on_new) {
    invoke("auto_enable_new").then((names) => {
      if (names.length) {
        toast(`CachyPlay is on for ${names.join(", ")}: new ${names.length === 1 ? "game" : "games"}.`, "success");
        load();
      }
    }).catch(() => {});
  }
  const games = state.overview.games;
  // The window opens on the library home; a game opens when you pick it.
  if (state.selected && !games.some((g) => g.app_id === state.selected)) state.selected = null;
  if (state.selected) showGame(state.selected, { keepScroll: true });
  else renderEmptyMain();
}

/* A fix that has just been confirmed (testing → works): say so, here and on the desktop, so
   nobody has to keep checking. */
function noticeConfirmed(before) {
  for (const g of state.overview.games) {
    const was = before.get(g.app_id);
    if (was && was.startsWith("Testing a fix") && (g.stage || "").startsWith("Works with a fix")) {
      const msg = `${g.name}: the fix is confirmed. Nothing more to check.`;
      toast(msg, "success");
      invoke("desktop_notice", { title: "Fix confirmed", body: msg }).catch(() => {});
    }
  }
}

function editBlocked() {
  const o = state.overview;
  if (!o.steam) return o.steam_error || "Steam wasn't found.";
  return o.steam.blocked_reason;
}

// Old crashes don't put a game that now works (green) or is testing a fix (amber) back on top.
const needsAttention = (g) => g.light === "red" || ((g.gpu_crashes > 0 || g.last_failed) && !["yellow", "green"].includes(g.light));

function times(n) {
  return n === 1 ? "once" : `${n} times`;
}

const LIGHT_TEXT = { green: "Runs fine", yellow: "Trying a fix", red: "Not working", grey: "Not sure yet" };

function statusText(g) {
  if (g.waiting) return "Waiting for Steam to close";
  // Working games say when they last ran: "Runs fine · Mar 3".
  if (g.stage === "Runs fine" && g.last_played) return `Runs fine · ${playedDay(g.last_played)}`;
  if (g.stage && g.stage !== "Not working") return g.stage;
  if (g.light === "yellow") return "Trying a fix";
  if (g.gpu_crashes > 0) return `Crashed ${times(g.gpu_crashes)}`;
  if (g.light === "red") return "Not working";
  if (g.light === "green" || g.light === "yellow") return LIGHT_TEXT[g.light];
  if (g.played) return g.last_played ? `Not sure yet · ${playedDay(g.last_played)}` : "Not sure yet";
  if (g.badge === "fix_available" || g.badge === "your_tweaks") return BADGE_TEXT[g.badge];
  return "Not played yet";
}

/* "today", "yesterday", "Mar 3", or "Mar 3, 2024" for another year. */
function playedDay(unix) {
  const d = new Date(unix * 1000);
  const now = new Date();
  const day = (x) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const ago = Math.round((day(now) - day(d)) / 86400000);
  if (ago === 0) return "today";
  if (ago === 1) return "yesterday";
  const opts = d.getFullYear() === now.getFullYear() ? { month: "short", day: "numeric" } : { month: "short", day: "numeric", year: "numeric" };
  return d.toLocaleDateString(undefined, opts);
}

/* ---------- top bar ---------- */
function renderChrome() {
  const o = state.overview;
  $("version").textContent = o.version ? `v${o.version}` : "";
  // The driver and kernel are under "This PC" on Library; the top bar keeps to what changes.
  const chip = $("steam-chip");
  // Green: Steam is open and CachyPlay can read it. Grey: closed (nothing wrong; every change can
  // be made now). Amber: closing, or changes are waiting for it to close. Red: Steam not found.
  chip.hidden = false;
  if (o.steam) {
    const st = (state.live && state.live.steam) || o.steam.state || (o.steam.running ? "running" : "closed");
    const waiting = ((state.live && state.live.waiting) || []).length;
    const kind = st === "closing" || (st === "running" && waiting) ? "busy" : st === "running" ? "open" : "closed";
    const open = chip.open;
    chip.className = `steam-chip ${kind}`;
    const who = `Signed in as ${o.steam.persona || `account ${o.steam.account_id}`}`;
    const what = kind === "closed"
      ? "Steam is closed: CachyPlay can make every change right away."
      : kind === "busy" ? "Changes are waiting for Steam to close. They go in as soon as it does."
      : "Steam is open and CachyPlay can read it. Fixes and your settings work right away; turning CachyPlay on or off, switching Proton and keeping a fix in Steam wait until Steam closes.";
    // Opens on click or tap (not hover), so it works with touch and controllers too.
    chip.replaceChildren(
      h("summary", { "aria-label": `${st === "running" ? "Steam is open" : st === "closing" ? "Steam is closing" : "Steam is closed"}. ${who}.` },
        h("span", { class: "dot" }),
        h("span", { class: "steam-lines" },
          h("span", {}, st === "closing" ? "Steam is closing…" : st === "running"
            ? (waiting ? `Steam is open, ${waiting} waiting` : "Steam is open") : "Steam is closed"),
          h("span", { class: "who" }, who))),
      h("div", { class: "pop-body" }, h("p", {}, what), h("p", { class: "muted" }, `${who}.`),
        kind !== "closed" && o.steam.can_queue
          ? (waiting && st === "running"
            ? h("button", { class: "secondary small", onclick: applyNow }, "Apply now (restarts Steam)")
            : h("button", { class: "secondary small", onclick: closeSteam }, "Close Steam for me"))
          : null));
    chip.open = open;
  } else {
    chip.className = "steam-chip missing";
    chip.replaceChildren(h("summary", {}, h("span", { class: "dot" }), h("span", {}, "Steam not found")),
      h("div", { class: "pop-body" }, h("p", {}, o.steam_error || "Install Steam and log in once.")));
  }
  updateNotices();
}

/* App-wide notices: behind the Notices button on every page, and shown in full on Library. */
function updateNotices() {
  const list = state.overview ? banners() : [];
  const btn = $("open-notices");
  btn.hidden = !list.length;
  const bad = list.some((b) => b.classList.contains("bad"));
  btn.className = `notices-btn${bad ? " bad" : list.some((b) => b.classList.contains("warn")) ? " warn" : ""}`;
  $("notices-count").textContent = String(list.length);
  btn.setAttribute("aria-label", `Notices: ${list.length}`);
  const panel = $("notices-panel");
  const hidden = state.hiddenNotices || 0;
  panel.replaceChildren(h("h2", {}, "Notices"), ...list,
    ...(hidden ? [h("button", { class: "link", onclick: showDismissedNotices },
      `Show dismissed notices (${hidden})`)] : []));
  if (!list.length) closeNotices();
}

function openNotices() {
  const panel = $("notices-panel");
  panel.hidden = false;
  $("open-notices").setAttribute("aria-expanded", "true");
  const first = panel.querySelector("button");
  if (first) first.focus();
}

function closeNotices() {
  $("notices-panel").hidden = true;
  $("open-notices").setAttribute("aria-expanded", "false");
}

/* Banners that apply to the whole app. */
function banners() {
  const o = state.overview;
  const out = [];
  if (!o.installed_cli) {
    out.push(notice(h("div", { class: "banner info" },
      h("p", {}, h("strong", {}, "Install CachyPlay before turning games on"),
        "Steam needs to find CachyPlay in a fixed place, not in your Downloads folder."),
      h("button", { class: "primary", onclick: installSelf }, "Install")), "install", "1"));
  }
  if (!o.steam) {
    out.push(notice(h("div", { class: "banner bad" },
      h("p", {}, h("strong", {}, "Steam wasn't found"), o.steam_error || "Install Steam and log in once.")),
      "no-steam", o.steam_error || ""));
  } else if (o.steam.blocked_reason) {
    // Steam being open is normal: the Steam chip says so. A notice only when something waits for
    // it to close, or when Steam can't be changed at all.
    const waiting = (state.live && state.live.waiting) || [];
    if (o.steam.kind === "flatpak" || !o.steam.running) {
      out.push(notice(h("div", { class: `banner ${o.steam.kind === "flatpak" ? "bad" : "warn"}` },
        h("p", {}, h("strong", {}, o.steam.kind === "flatpak" ? "Flatpak Steam" : "Read-only for now"), o.steam.blocked_reason)),
        "steam-blocked", o.steam.blocked_reason));
    } else if (waiting.length && o.steam.can_queue) {
      out.push(notice(h("div", { class: "banner warn one-line", title: o.steam.blocked_reason },
        h("p", {}, h("strong", {}, `${waiting.length === 1 ? "1 change is" : waiting.length + " changes are"} waiting for Steam to close.`)),
        h("div", { class: "actions" },
          h("button", { class: "primary", title: "Closes Steam, makes the changes, and opens Steam again", onclick: applyNow }, "Apply now (restarts Steam)"),
          h("button", { class: "secondary", onclick: closeSteam }, "Close Steam for me"))),
        "waiting", JSON.stringify(waiting)));
    }
  }
  const problems = (state.pcCheck || []).filter((c) => c.level === "bad");
  if (problems.length) {
    out.push(notice(h("div", { class: "banner bad" },
      h("p", {}, h("strong", {}, problems.length === 1 ? problems[0].title : `The PC check found ${problems.length} problems`),
        problems.length === 1 ? problems[0].detail : problems.map((c) => c.title).join(", ") + "."),
      h("button", { class: "secondary", onclick: () => { openSettings(); setTimeout(() => $("set-pc").scrollIntoView({ block: "start" }), 50); } }, "See how to fix")),
      "pc-check", problems.map((c) => c.title).sort().join("|")));
  }
  if (state.lastCrash) {
    out.push(h("div", { class: "banner warn" },
      h("p", {}, h("strong", {}, "CachyPlay closed unexpectedly last time"),
        state.lastCrash.details ? "A crash report was saved. Sending it helps fix the problem." : "It may have been closed by the system or a power cut. A bug report helps if it keeps happening."),
      h("button", { class: "secondary", onclick: () => { const c = state.lastCrash; dismissCrash(); openReport({ problem: "CachyPlay closed unexpectedly." + (c && c.details ? "" : " (No crash trace: it may have been closed by the system.)") }); } }, "Report"),
      h("button", { class: "secondary", onclick: dismissCrash }, "Dismiss")));
  }
  // Games that work again don't count any more; with fewer than two left there's no pattern.
  const sc = o.system_crashes;
  const fixed = new Set(o.games.filter((g) => g.light === "green").map((g) => g.name));
  const still = sc ? sc.programs.filter((n) => !fixed.has(n)) : [];
  const scKey = sc ? `${sc.crashes}:${still.join("|")}` : "";
  if (sc && still.length >= 2) {
    // In Notices only: Library's This PC card already says "Driver crashes in N games".
    out.push(notice(h("div", { class: "banner warn system notice-only" },
      h("p", {},
        h("strong", {}, still.length === sc.programs.length
          ? `${sc.crashes} graphics driver crashes in ${still.length} different games`
          : `Graphics driver crashes in ${still.length} different games`),
        `${still.join(", ")}. When several games crash the same way, the cause is usually the driver or an add-on every game loads, not the games.`)),
      "driver-crashes", scKey));
  }
  // A game set to a Proton that's gone: Steam can't start it with it.
  for (const m of o.missing_protons || []) {
    out.push(notice(h("div", { class: "banner warn" },
      h("p", {}, h("strong", {}, `${m.tool} isn't installed any more`),
        `${m.game} is set to it in Steam, so Steam can't start it with it.${m.replacement ? ` ${m.replacement.display} is the closest one you have.` : ""}`),
      m.replacement
        ? h("button", { class: "secondary", onclick: () => compatAction("switch_compat_tool", { appId: m.app_id, name: m.replacement.name }) },
          canQueueNow() && !viaTool(m.app_id) ? `Switch to ${m.replacement.display} when Steam closes` : `Switch to ${m.replacement.display}`)
        : h("button", { class: "secondary", onclick: () => openGame(m.app_id) }, "Open the game")),
      `missing:${m.app_id}`, m.tool));
  }
  // A new GE-Proton: it doesn't update itself, and nobody opens ProtonUp-Qt every day.
  const ge = o.ge_news;
  if (ge) {
    out.push(notice(h("div", { class: "banner info notice-only" },
      h("p", {}, h("strong", {}, `${ge.latest} is out`),
        `You have ${ge.installed}. Install it with ProtonUp-Qt (sudo pacman -S protonup-qt) and restart Steam. Games that work keep the Proton they're on.`),
      h("div", { class: "actions" },
        h("button", { class: "secondary", onclick: () => openUrl(ge.url) }, "What's new"))),
      "ge-proton", ge.latest));
  }
  // Dismissed ones stay hidden until what they're about changes (a newer GE-Proton, another game
  // crashing, another change waiting).
  const dismissed = o.dismissed || {};
  const shown = out.filter((b) => !b.dataset.notice || dismissed[b.dataset.notice] !== b.dataset.key);
  state.hiddenNotices = out.length - shown.length;
  // Every banner leads with its status icon, so an amber warning never reads as the accent.
  for (const b of shown) {
    const kind = b.classList.contains("info") ? "info" : b.classList.contains("bad") ? "octagon" : "alert";
    b.prepend(icon(kind, 18));
  }
  return shown;
}

/* Every notice can be dismissed. It stays dismissed after a restart and comes back when what it's
   about changes (the key): a newer release, another game, another waiting change. */
function notice(el, id, key) {
  el.dataset.notice = id;
  el.dataset.key = key;
  const btn = h("button", { class: "secondary", title: "Hidden until something about it changes",
    onclick: () => dismissNotice(id, key) }, "Dismiss");
  // The banner's own buttons and Dismiss sit together.
  let actions = el.querySelector(".actions");
  if (!actions) {
    actions = h("div", { class: "actions" }, ...el.querySelectorAll(":scope > button"));
    el.append(actions);
  }
  actions.append(btn);
  return el;
}

async function dismissNotice(id, key) {
  try {
    await invoke("dismiss_notice", { id, key });
    state.overview.dismissed = { ...(state.overview.dismissed || {}), [id]: key };
  } catch (e) {
    toast(String(e), "error");
  }
  redrawBanners();
}

async function showDismissedNotices() {
  try {
    await invoke("show_dismissed_notices");
    state.overview.dismissed = {};
  } catch (e) {
    toast(String(e), "error");
  }
  redrawBanners();
}
