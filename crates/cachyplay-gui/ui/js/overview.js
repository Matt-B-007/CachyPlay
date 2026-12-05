// SPDX-License-Identifier: GPL-3.0-or-later
/* The Overview tab: questions first, then two cards that every game has in every state
   (Stability and Performance), then the latest starts. A game that's broken also gets the action
   brief with "Fix it", and Up next / Ruled out; a working game keeps "Keep in Steam".
   Nothing is said twice: the track above says where the game is on the way to working, the
   Stability card says what's happening now. */

function overviewTab(d) {
  const s = d.summary;
  const ins = insightsFor(s.app_id);
  if (!ins) return [card("brief", h("div", { class: "skeleton" }), h("div", { class: "skeleton short" }))];
  if (!ins.summary) return [card("brief", h("p", { class: "muted" }, ins.error || "CachyPlay couldn't read this game's history."))];
  const list = ins.suggestions || [];
  const p = ins.progress;
  const out = [...askCards(d, ins, list)];
  const changed = changedLine(ins);
  if (changed) out.push(changed);
  const broken = needsAction(ins);
  if (broken) {
    out.push(brief(d));
    const side = [upNextCard(d), ruledOutCard(d)].filter(Boolean);
    if (side.length) out.push(h("div", { class: "overview-side" }, ...side));
  }
  // While a crash is being dealt with, performance waits: one line instead of a card.
  const slim = performanceLine(d, ins);
  if (slim) out.push(stabilityCard(d, ins), slim);
  else {
    out.push(h("div", { class: "two-cards" + (p && ["testing", "seems_to_work"].includes(p.stage) ? " natural" : "") },
      stabilityCard(d, ins), performanceCard(d, ins)));
  }
  const keep = keepCard(d, ins);
  if (keep) out.push(keep);
  out.push(recentStarts(d, ins));
  if (broken && ins.working && ins.working.length && ins.summary.light === "red") out.push(compareCard(ins));
  return out;
}

/* "CachyPlay changed 2 things for this game. See or undo.": what's in place, in one line. */
function changedLine(ins) {
  const items = (ins.applied || []).filter((it) => !it.temporary);
  if (!items.length) return null;
  return h("div", { class: "changed-line" },
    icon("check", 14),
    h("span", {}, `CachyPlay changed ${items.length === 1 ? "1 thing" : `${items.length} things`} for this game.`),
    h("button", { class: "nav-link", onclick: () => switchTab("fixes") }, "See or undo"));
}

/* Broken and not being tested: the brief with its one main action leads. */
function needsAction(ins) {
  const p = ins.progress;
  const sum = ins.summary;
  if (p && ["testing", "seems_to_work", "works_with_fix"].includes(p.stage)) return false;
  return sum.light === "red" || sum.light === "yellow" || (p && p.stage === "not_working");
}

/* The questions that make everything else smarter. */
function askCards(d, ins, list) {
  const s = d.summary;
  const out = [];
  for (const x of isWorking(s.app_id) ? [] : list.filter((x) => x.ask_verdict)) {
    out.push(card("ask",
      h("h2", {}, `Did "${x.title}" help?`),
      h("p", { class: "muted" }, `You've played ${s.name} since you applied it.`),
      h("div", { class: "actions" },
        h("button", { class: "primary", onclick: () => setVerdict(s.app_id, x.id, true) }, "Yes, it works now"),
        h("button", { class: "secondary", onclick: () => setVerdict(s.app_id, x.id, false) }, "No, still broken"))));
  }
  for (const x of list.filter((x) => x.heads_up && x.status === "new")) {
    out.push(card("ask heads-up",
      h("h2", {}, x.title),
      ...x.why.map((w) => h("p", { class: "muted" }, w)),
      !s.enabled ? h("p", { class: "note" }, "The CachyPlay switch for this game must be on for it to be used.") : null,
      h("div", { class: "actions" },
        h("button", { class: "primary", onclick: (e) => applyFix(s.app_id, x.id, e.currentTarget) }, "Turn on Direct3D 12"),
        h("span", { class: "fix-caption" }, "You can undo it on the Fixes tab."))));
  }
  const ask = ins.progress && ins.progress.ask;
  if (ask) out.push(whatHappenedCard(d, ask));
  return out;
}

/* A short start right after a change: was it the change, or did you just close it? */
function whatHappenedCard(d, ask) {
  const id = d.summary.app_id;
  const answer = (kind) => setRunNote(id, ask.start, kind);
  return card("ask what-happened",
    h("h2", {}, `${d.summary.name} closed after ${duration(ask.secs)}. What happened?`),
    h("p", { class: "muted" }, `${ask.when}, right after "${ask.after}" went on. Your answer decides whether this start counts against that change. Older starts can be answered in History.`),
    h("div", { class: "actions" },
      h("button", { class: "secondary", onclick: () => answer("crash") }, "It crashed"),
      h("button", { class: "secondary", onclick: () => answer("black_screen") }, "The screen stayed black"),
      h("button", { class: "secondary", onclick: () => answer("quit") }, "I closed it myself"),
      h("button", { class: "secondary", onclick: () => { switchTab("history"); setTimeout(() => openRun(ask.start), 50); } }, "Something else")));
}

/* A size worked out from the data. Set through the style object: the window's security rules
   ignore style attributes. */
function sized(el, prop, value) {
  el.style.setProperty(prop, value);
  return el;
}

/* ---------- Stability ---------- */

const STRIP_CLASS = { crash: "bad", problem: "bad", fine: "good", ok: "good", short: "skip", didnt_start: "bad", running: "live" };

function startStrip(runs, label) {
  const last = runs.slice(0, 10).reverse();
  if (!last.length) return null;
  const has = (cls) => last.some((r) => STRIP_CLASS[r.outcome] === cls);
  const count = (cls) => last.filter((r) => STRIP_CLASS[r.outcome] === cls).length;
  return h("div", { class: "strip-box" },
    h("span", { class: "card-sub" }, label),
    h("div", { class: "strip", role: "img", "aria-label": last.map((r) => r.text).join(", ") },
      last.map((r) => h("span", { class: `strip-cell ${STRIP_CLASS[r.outcome] || "skip"}`, title: `${when(r.start)}: ${r.text}` }))),
    h("div", { class: "strip-key" },
      has("bad") ? h("span", {}, h("span", { class: "key bad" }), `${count("bad")} crashed`) : null,
      has("good") ? h("span", {}, h("span", { class: "key good" }), `${count("good")} fine`) : null,
      has("skip") ? h("span", {}, h("span", { class: "key skip" }), `${count("skip")} didn't count`) : null,
      has("live") ? h("span", {}, h("span", { class: "key live" }), "Playing now") : null));
}

function cardNumbers(pairs) {
  return h("div", { class: "card-numbers" }, pairs.filter(Boolean).map(([big, small]) =>
    h("div", {}, h("div", { class: "big-num" }, big), h("div", { class: "card-sub" }, small))));
}

function cardFoot(...kids) {
  return h("div", { class: "card-foot" }, ...kids);
}

function navLink(text, onclick) {
  return h("button", { class: "nav-link", onclick }, text);
}

function playedTotal(runs) {
  return runs.reduce((n, r) => n + (r.secs || 0), 0);
}

function stabilityCard(d, ins) {
  const s = d.summary;
  const p = ins.progress;
  const runs = runsOf(ins);
  const bad = runs.filter((r) => r.outcome === "crash" || r.outcome === "problem");
  const playing = livePlaying(s.app_id);
  const stage = p && p.stage;
  const kids = [];
  let cls = "stability";
  if (stage === "testing" || stage === "seems_to_work") {
    cls += " testing";
    const done = Math.min(p.clean_runs, 3);
    const live = playing != null;
    const reached = live && playing >= p.needed_secs;
    let head;
    if (live && !p.playing_counts) head = notCountingText(s);
    else if (live) head = reached ? "This run is clean." : `This run: ${duration(Math.min(playing, p.needed_secs))} of ${duration(p.needed_secs)}.`;
    else head = `${done} of 3 clean runs`;
    kids.push(h("p", { class: "card-verdict" + (reached && p.playing_counts ? " good" : "") }, head));
    const segs = [0, 1, 2].map((i) => {
      if (i < done) return h("span", { class: "seg done" });
      if (i === done && live && p.playing_counts) {
        return h("span", { class: "seg" }, sized(h("span", { class: "seg-fill" + (reached ? " done" : "") }), "width", `${Math.min(100, (playing / p.needed_secs) * 100)}%`));
      }
      return h("span", { class: "seg" });
    });
    kids.push(h("div", { class: "segs", role: "img", "aria-label": `${done} of 3 clean runs done` }, ...segs));
    kids.push(h("div", { class: "seg-labels" }, ...[0, 1, 2].map((i) =>
      h("span", {}, i < done ? "Done" : i === done ? (live ? "This run" : "Next run") : "To go"))));
    kids.push(startStrip(runs, "Last 10 starts, oldest first"));
    kids.push(cardFoot(navLink("See the fix being tested", () => switchTab("fixes"))));
  } else if (stage === "works_with_fix" || (ins.summary.light === "green" && bad.length)) {
    const lastBad = bad[0];
    kids.push(h("p", { class: "card-verdict" }, lastBad ? `No crashes since ${shortDay(lastBad.start)}.` : "No crashes seen."));
    const since = lastBad ? runs.filter((r) => r.start > lastBad.start) : runs;
    kids.push(cardNumbers([
      // The same count as the track ("9 clean runs"), not "3 of 3" once it's confirmed.
      p && p.clean_runs ? [String(p.clean_runs), p.clean_runs === 1 ? "clean run" : "clean runs"] : null,
      [duration(playedTotal(since)), "played since"],
    ]));
    kids.push(startStrip(runs, "Last 10 starts, oldest first"));
    kids.push(fixesInPlace(ins));
    kids.push(cardFoot(navLink("See fixes", () => switchTab("fixes"))));
  } else if (bad.length) {
    cls += " broken";
    kids.push(h("p", { class: "card-verdict" }, `${bad.length === 1 ? "Crashed once" : `Crashed ${bad.length} times`} in ${runs.length} ${runs.length === 1 ? "start" : "starts"}.`));
    kids.push(startStrip(runs, "Last 10 starts, oldest first"));
    kids.push(cardFoot(navLink("See fixes", () => switchTab("fixes"))));
  } else {
    // Played before Steam's log reaches back: Steam's own record says when ("Last played Apr 9").
    kids.push(h("p", { class: "card-verdict" }, runs.length || (p && p.played) ? "No crashes seen." : "Not played yet."));
    if (runs.length) {
      kids.push(cardNumbers([[String(runs.length), runs.length === 1 ? "start" : "starts"], [duration(playedTotal(runs)), "played"]]));
      kids.push(startStrip(runs, "Every start so far, oldest first"));
    }
    // "Start the game once more so CachyPlay can watch it", or when it was last played.
    if (p && p.detail) kids.push(h("p", { class: "card-sub" }, p.detail));
    kids.push(h("p", { class: "card-sub grow" }, s.enabled
      ? "No fixes needed. CachyPlay keeps watching, and if this game ever crashes it works out why and suggests a fix."
      : "CachyPlay is off for this game. Turn it on and it watches every start for crashes."));
    kids.push(cardFoot(navLink("See starts in History", () => switchTab("history"))));
  }
  return h("section", { class: `card ${cls}`, "aria-label": "Stability" }, h("h2", { class: "card-label" }, "Stability"), ...kids.filter(Boolean));
}

function fixesInPlace(ins) {
  const items = (ins.applied || []).filter((it) => !it.temporary);
  if (!items.length) return null;
  return h("div", { class: "in-place" },
    h("span", { class: "card-sub" }, "Fixes in place"),
    items.map((it) => h("div", { class: "in-place-row" }, icon("check", 14), h("span", {}, it.label.replace(/^Your settings: /, "")))));
}

/* "Keep in Steam" for a game that works with a fix CachyPlay adds. */
function keepCard(d, ins) {
  const p = ins.progress;
  if (!p || p.stage !== "works_with_fix") return null;
  const typed = p.steam_fix ? { by_cachyplay: false, in_steam: true, can_undo: false, launch_options: "", typed: p.steam_fix } : null;
  const protonFix = !!p.fix_label && p.fix_label.startsWith("Switch to ");
  const home = typed || (protonFix ? null : d.fix_home);
  if (!home) return null;
  return card("brief works", h("div", { class: "brief-grid" }, fixHomeBlock(d, home), keepBlock(d, home)));
}

/* ---------- Performance ---------- */

/* While the game crashes or a fix is being tested, and nothing has been recorded or asked for:
   one line, not a card. */
function performanceLine(d, ins) {
  const pv = ins.performance || { available: false, mode: "off", recordings: [] };
  const p = ins.progress;
  const crashFirst = p && ["testing", "seems_to_work", "not_working"].includes(p.stage);
  if (!crashFirst || (pv.recordings || []).length || pv.mode !== "off") return null;
  return h("p", { class: "perf-line" }, icon("activity", 14), "Stutters? ",
    pv.available
      ? h("button", { class: "nav-link", onclick: () => setRecording(d.summary.app_id, "next") }, "Record the next start")
      : h("span", { class: "muted" }, "Install MangoHud to record a start: ", h("code", {}, "sudo pacman -S mangohud")));
}

function performanceCard(d, ins) {
  const s = d.summary;
  const pv = ins.performance || { available: false, mode: "off", recordings: [] };
  const recs = pv.recordings || [];
  const label = h("h2", { class: "card-label" }, "Performance");
  const record = (mode, primary) => h("button", { class: primary ? "primary" : "secondary", onclick: () => setRecording(s.app_id, mode) },
    mode === "next" ? "Record next start" : mode === "every" ? "Record every start" : "Cancel");
  if (!recs.length) {
    const kids = [label];
    if (!pv.available) {
      kids.push(h("p", { class: "card-verdict" }, "Not recorded yet."),
        h("p", { class: "card-sub grow" }, "Recording frame times needs MangoHud, which isn't installed. Install it from a terminal with ", h("code", {}, "sudo pacman -S mangohud"), ", then come back here."));
    } else if (pv.mode !== "off") {
      kids.push(h("p", { class: "card-verdict" }, pv.mode === "every" ? "Recording every start." : "Recording the next start."),
        h("p", { class: "card-sub grow" }, s.enabled
          ? "Play as usual. Nothing shows on screen; the results appear here when you quit."
          : "Turn CachyPlay on for this game: recording happens when it starts the game."),
        cardFoot(record("off", false)));
    } else {
      kids.push(h("p", { class: "card-verdict" }, "Not recorded yet."),
        h("p", { class: "card-sub" }, "If the game stutters or feels slow, record one start. You'll see the frame rate, the slowest moments and any lag spikes, with what caused them."),
        h("div", { class: "in-place grow" },
          h("div", { class: "in-place-row" }, icon("refresh", 14), h("span", { class: "muted" }, "Just the next start, then it stops")),
          h("div", { class: "in-place-row" }, icon("monitor", 14), h("span", { class: "muted" }, "Nothing shown on screen while you play"))),
        cardFoot(record("next", true)));
    }
    return h("section", { class: "card performance", "aria-label": "Performance" }, ...kids);
  }
  const r = recs[0].recording;
  const trend = recs.slice(0, 4).reverse();
  const cmp = pv.compare;
  return h("section", { class: "card performance", "aria-label": "Performance" },
    label,
    h("p", { class: "card-verdict" }, recs[0].verdict),
    cardNumbers([
      [`${Math.round(r.avg_fps)} FPS`, "average"],
      [`${Math.round(r.low_fps)} FPS`, "slowest 1%"],
      [String(r.hitches + r.freezes), `${r.hitches + r.freezes === 1 ? "hitch" : "hitches"}, ${r.freezes} ${r.freezes === 1 ? "freeze" : "freezes"}`],
    ]),
    trend.length > 1 ? lowTrend(trend, cmp) : null,
    cmp && cmp.helped ? h("span", { class: "good-tag" }, icon("check", 13), `Better since ${cmp.fix.replace(/^Capped at /, "the ").replace(/ FPS$/, " FPS cap")}`) : null,
    pv.stop_hint ? h("div", { class: "hint-row" },
      h("span", { class: "card-sub" }, "It's smooth now, so recording every start isn't needed."),
      h("button", { class: "secondary", onclick: () => setRecording(s.app_id, "off") }, "Stop recording every start")) : null,
    cardFoot(navLink("See recordings in History", () => switchTab("history")), h("span", { class: "card-sub" }, `Recorded ${recs[0].when.replace(/^Today/, "today").replace(/^Yesterday/, "yesterday")}`)));
}

/* The slowest 1% across the last few recordings, with where the newest fix went on. */
function lowTrend(trend, cmp) {
  const max = Math.max(...trend.map((x) => x.recording.low_fps), 1);
  return h("div", { class: "trend" },
    h("span", { class: "card-sub" }, `Slowest 1% of frames, last ${trend.length} recordings (higher is smoother)`),
    h("div", { class: "trend-bars", role: "img", "aria-label": trend.map((x) => `${x.when}: ${Math.round(x.recording.low_fps)} FPS`).join(". ") },
      trend.map((x, i) => h("div", { class: "trend-col" },
        h("span", { class: "trend-num" }, String(Math.round(x.recording.low_fps))),
        sized(h("span", { class: "trend-bar" + (i === trend.length - 1 ? " newest" : "") }), "height", `${Math.round((x.recording.low_fps / max) * 56)}px`),
        h("span", { class: "trend-day" }, x.when.split(",")[0])))),
    cmp ? h("span", { class: "card-sub" }, `${cmp.fix} went on before the newest recording.`) : null);
}

async function setRecording(appId, mode) {
  try {
    await invoke("set_recording", { appId, mode });
    toast(mode === "off" ? "Recording stopped." : mode === "every" ? "Every start will be recorded." : "The next start will be recorded.");
    state.insights.delete(appId);
    await load();
  } catch (e) {
    toast(`Couldn't change recording: ${e}`, "error");
  }
}

/* ---------- Recent starts ---------- */

function recentStarts(d, ins) {
  const items = (ins.timeline || []).slice(0, 4);
  return card("recent",
    h("div", { class: "card-head" }, h("h2", {}, "Recent starts"), navLink("All starts in History", () => switchTab("history"))),
    items.length
      ? h("ul", { class: "recent-list" }, items.map((it) => it.kind === "run"
        ? h("li", {}, h("span", { class: "recent-when" }, when(it.start)), h("span", { class: "recent-what" }, it.text), h("span", { class: "recent-detail" }, recentDetail(it)))
        : h("li", {}, h("span", { class: "recent-when" }, when(it.at)), h("span", { class: "recent-what" }, it.text), h("span", { class: "recent-detail" }, it.what === "fix" ? "Applied by CachyPlay" : ""))))
      : h("p", { class: "muted" }, "No starts yet."));
}

function recentDetail(r) {
  if (r.running) return "Playing now";
  if (r.note && r.note.kind) return { fine: "You said it ran fine", stutter: "You said it stuttered", glitches: "You said the graphics glitched", crash: "You said it crashed", black_screen: "You said the screen stayed black", network: "You said it was network lag", quit: "You closed it yourself" }[r.note.kind] || "";
  return [r.tool, r.graphics].filter(Boolean).join(", ");
}
