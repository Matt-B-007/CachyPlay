// SPDX-License-Identifier: GPL-3.0-or-later
/* Frame-time recordings on the History tab: the "Record every start" choice, the before/after
   check for a fix, the connection case, and each recording with its chart and what caused the
   spikes. One colour per cause, the same in the chart and in the list. */

const CAUSE = {
  heat: "The GPU slowed down",
  shaders: "Shaders being built",
  memory: "Memory ran out",
  timer: "Something on a timer",
  unknown: "No clear cause",
};

function perfHistory(d, ins) {
  const pv = ins && ins.performance;
  if (!pv) return [];
  const id = d.summary.app_id;
  const out = [];
  if (pv.available) {
    out.push(card("record-row",
      h("div", { class: "record-text" },
        h("strong", {}, "Record every start"),
        h("span", { class: "muted" }, "Frame times and what slowed them down, with nothing shown on screen. Uses MangoHud.")),
      h("button", {
        class: "switch",
        role: "switch",
        "aria-checked": pv.mode === "every" ? "true" : "false",
        "aria-label": `Record every start of ${d.summary.name}`,
        onclick: () => setRecording(id, pv.mode === "every" ? "off" : "every"),
      })));
  }
  if (pv.compare) out.push(compareRecordings(pv.compare));
  const recs = pv.recordings || [];
  recs.forEach((rec, i) => out.push(recordingCard(d, ins, rec, i > 0)));
  if (pv.connection) out.push(card("connection", h("h2", { class: "card-title" }, "Felt laggy, but the frames were smooth"), h("p", {}, pv.connection)));
  return out;
}

function compareRecordings(c) {
  const what = c.cause ? `${CAUSE[c.cause].replace("The GPU slowed down", "Heat")} hitches` : "Hitches";
  const temp = c.before_temp != null && c.after_temp != null;
  return card("compare-rec" + (c.helped ? " helped" : ""),
    h("div", { class: "card-head" },
      h("h2", {}, `First start with ${c.fix.replace(/^Capped at /, "the ").replace(/ FPS$/, " FPS cap")}`),
      c.helped ? h("span", { class: "good-tag" }, icon("check", 13), "It helped") : h("span", { class: "muted" }, "No better yet")),
    h("div", { class: "compare-grid" },
      compareCell(what, c.before_count, c.after_count, ""),
      compareCell("Slowest 1% of frames", Math.round(c.before_low), Math.round(c.after_low), " FPS"),
      temp ? compareCell("Hottest GPU", Math.round(c.before_temp), Math.round(c.after_temp), " °C") : null));
}

function compareCell(label, before, after, unit) {
  return h("div", { class: "compare-cell" },
    h("span", { class: "card-sub" }, label),
    h("span", { class: "big-num" }, `${before}`, h("span", { class: "muted thin" }, " to "), h("span", { class: "after" }, `${after}${unit}`)));
}

function recordingCard(d, ins, rec, older) {
  const r = rec.recording;
  const body = [
    h("p", { class: "rec-verdict" }, rec.verdict),
    h("p", { class: "muted" }, `${Math.round(r.avg_fps)} FPS on average. ${rec.numbers}${r.loading ? " Loading screens are left out." : ""}`),
    recordingChart(r),
    findingsList(d, ins, r),
  ];
  const head = h("div", { class: "card-head" },
    h("h2", {}, rec.when, h("span", { class: "muted thin" }, ` Played ${duration(rec.played_secs)}`)),
    h("button", { class: "secondary", onclick: () => openReport({ appId: d.summary.app_id }) }, "Add to a bug report"));
  if (older) {
    // The summary line already gives the date and verdict.
    const inside = [h("div", { class: "card-head" }, h("span", { class: "muted" }, `Played ${duration(rec.played_secs)}`),
      h("button", { class: "secondary", onclick: () => openReport({ appId: d.summary.app_id }) }, "Add to a bug report")), ...body.slice(1)];
    return card("recording older", h("details", {}, h("summary", {}, h("strong", {}, rec.when), h("span", { class: "muted" }, ` ${rec.verdict}`)), ...inside));
  }
  return card("recording", head, ...body);
}

/* Frame time over the whole start, spikes in their cause's colour, freezes ringed, and the GPU
   clock as a faint line on the same time axis. */
function recordingChart(r) {
  const W = 900, H = 200, X0 = 40, X1 = 890, BASE = 175, TOP = 30;
  const cap = Math.max(r.threshold_ms * 3, 40);
  const x = (t) => X0 + (t / Math.max(r.secs, 1)) * (X1 - X0);
  const y = (ms) => BASE - (Math.min(ms, cap) / cap) * (BASE - TOP);
  const n = r.chart.length;
  const line = r.chart.map((ms, i) => `${i ? "L" : "M"}${(X0 + (i / Math.max(n - 1, 1)) * (X1 - X0)).toFixed(1)} ${y(Math.min(ms, r.threshold_ms * 0.95)).toFixed(1)}`).join(" ");
  const kids = [
    svg("line", { x1: X0, y1: y(r.threshold_ms), x2: X1, y2: y(r.threshold_ms), class: "threshold" }),
    svg("path", { d: line, class: "frame-line" }),
  ];
  if (r.clock && r.clock.length && r.clock_usual) {
    const lo = Math.min(...r.clock.filter((c) => c > 0), r.clock_usual) * 0.95;
    const cy = (c) => 22 - ((c - lo) / Math.max(r.clock_usual - lo, 1)) * 14;
    kids.push(svg("path", { d: r.clock.map((c, i) => `${i ? "L" : "M"}${(X0 + (i / Math.max(r.clock.length - 1, 1)) * (X1 - X0)).toFixed(1)} ${cy(c || r.clock_usual).toFixed(1)}`).join(" "), class: "clock-line" }));
    kids.push(svg("text", { x: X1, y: 12, class: "chart-note", "text-anchor": "end" }, "GPU clock"));
  }
  for (const s of r.spikes) {
    kids.push(svg("line", { x1: x(s.at), y1: y(r.usual_ms), x2: x(s.at), y2: y(s.ms), class: `spike cause-${s.cause}` }, svg("title", {}, `${minSec(s.at)}, a ${Math.round(s.ms)} ms ${s.ms >= 100 ? "freeze" : "hitch"}: ${CAUSE[s.cause]}`)));
    if (s.ms >= 100) kids.push(svg("circle", { cx: x(s.at), cy: y(cap) - 5, r: 4, class: "freeze" }));
  }
  kids.push(svg("line", { x1: X0, y1: BASE, x2: X1, y2: BASE, class: "axis" }));
  kids.push(svg("text", { x: X0, y: H - 6, class: "chart-note" }, "0 min"));
  kids.push(svg("text", { x: (X0 + X1) / 2, y: H - 6, class: "chart-note", "text-anchor": "middle" }, `${Math.round(r.secs / 120)} min`));
  kids.push(svg("text", { x: X1, y: H - 6, class: "chart-note", "text-anchor": "end" }, `${Math.round(r.secs / 60)} min`));
  const causes = [...new Set(r.spikes.map((s) => s.cause))];
  return h("figure", { class: "rec-chart" },
    h("figcaption", {},
      h("span", {}, h("strong", {}, "Frame time"), `, lower is smoother. Usual frame: ${r.usual_ms.toFixed(1)} ms. A spike is over ${Math.round(r.threshold_ms)} ms.`),
      h("span", { class: "chart-key" }, causes.map((c) => h("span", {}, h("span", { class: `key cause-${c}` }), CAUSE[c])),
        r.freezes ? h("span", {}, h("span", { class: "key freeze-key" }), "Noticeable freeze") : null)),
    svg("svg", { viewBox: `0 0 ${W} ${H}`, width: "100%", role: "img", "aria-label": `Frame time over ${Math.round(r.secs / 60)} minutes with ${r.spikes.length} spikes.` }, ...kids));
}

function minSec(t) {
  const m = Math.floor(t / 60), s = Math.floor(t % 60);
  return `${m}:${String(s).padStart(2, "0")}`;
}

function findingsList(d, ins, r) {
  if (!r.findings.length) return h("p", { class: "muted" }, "No lag spikes in this start.");
  const id = d.summary.app_id;
  const cap = (ins.suggestions || []).find((x) => x.id === "frame_cap");
  const capped = (ins.applied || []).find((a) => a.id === "frame_cap");
  return h("div", { class: "findings" },
    h("h3", {}, "What caused them"),
    r.findings.length > 1 ? h("p", { class: "card-sub" }, "Biggest effect on the slowest moments first.") : null,
    r.findings.map((f) => h("div", { class: "finding" },
      h("span", { class: `key key-lg cause-${f.cause}` }),
      h("div", { class: "finding-text" },
        h("div", { class: "finding-title" },
          h("strong", {}, CAUSE[f.cause]),
          f.confidence ? h("span", { class: `conf ${f.confidence}` }, f.confidence === "likely" ? "Likely" : "Possible") : null,
          h("span", { class: "muted" }, `${f.count} ${f.count === 1 ? "hitch" : "hitches"}`)),
        h("p", { class: "muted" }, f.evidence),
        findingAction(id, f, cap, capped)))));
}

function findingAction(appId, f, cap, capped) {
  switch (f.cause) {
    case "heat": {
      if (capped) {
        return h("div", { class: "applied-row" }, icon("check", 14),
          h("span", {}, h("strong", {}, capped.label), h("span", { class: "muted" }, ` since ${capped.since.replace(/^(Today|Yesterday)/, (m) => m.toLowerCase())}. A little under what it averages keeps the GPU cooler.`)),
          h("button", { class: "secondary", onclick: () => switchTab("fixes") }, "Undo on Fixes"));
      }
      if (!cap || !cap.fix) return h("p", { class: "card-sub" }, "Check the case airflow and the GPU fan curve.");
      return h("div", { class: "applied-row" },
        h("span", { class: "muted" }, cap.why[cap.why.length - 1]),
        h("button", { class: "primary", onclick: (e) => applyFix(appId, cap.id, e.currentTarget) }, cap.title.replace(/^Cap the frame rate at/, "Cap at")));
    }
    case "shaders":
      return h("p", {}, h("strong", {}, "Nothing to do. "), h("span", { class: "muted" }, "This fades over the next 2 to 3 starts as the shader cache fills."));
    case "memory":
      return h("p", { class: "card-sub" }, "Close other programs while playing, or lower the texture quality in the game's settings.");
    case "timer":
      return h("p", { class: "card-sub" }, "Look for programs that wake up regularly: sync tools, update checkers, RGB or monitoring software.");
    default:
      return null;
  }
}
