// SPDX-License-Identifier: GPL-3.0-or-later
"use strict";
// The game list on the left.

/* ---------- game rail ---------- */
function renderRail() {
  const rail = $("rail");
  const q = state.query;
  const games = state.overview.games.filter((g) => !q || g.name.toLowerCase().includes(q));
  const parts = [h("button", {
    class: "rail-item rail-home",
    "aria-current": state.selected ? "false" : "true",
    onclick: goHome,
  }, h("span", { class: "thumb home-thumb" }, icon("gamepad", 18)), h("span", { class: "rail-text" }, h("span", { class: "rail-name" }, "Library"), h("span", { class: "rail-status" }, "All games at a glance")))];
  for (const [title, cls, list] of railGroups(games)) {
    if (!list.length) continue;
    // "Other games" can be most of a big library: folded unless opened, searched, or the open
    // game is in it.
    if (!cls) {
      const open = state.otherOpen || !!q || list.some((g) => g.app_id === state.selected);
      parts.push(h("h2", { class: "rail-title" },
        h("button", { class: "rail-fold", "aria-expanded": open ? "true" : "false", onclick: () => { state.otherOpen = !open; renderRail(); } },
          h("span", { class: "fold-arrow", "aria-hidden": "true" }, open ? "▾" : "▸"), title, h("span", { class: "rail-count" }, String(list.length)))));
      if (open) parts.push(...list.map(railItem));
      continue;
    }
    parts.push(h("h2", { class: `rail-title ${cls}` }, title, h("span", { class: "rail-count" }, String(list.length))));
    parts.push(...list.map(railItem));
  }
  if (!games.length) {
    parts.push(h("p", { class: "rail-empty" }, state.overview.games.length
      ? "No games match your search."
      : state.overview.steam ? "No installed Steam games found." : "Once Steam is found, your games appear here."));
  }
  rail.replaceChildren(...parts);
}

/* Needs you (not working or crashing), Testing a fix, Working (its last start ran fine, however
   long ago), Started, not sure yet (only short starts so far), and Other games (not played yet). */
function railGroup(g) {
  if (needsAttention(g)) return 0;
  if (g.light === "yellow") return 1;
  if (g.light === "green") return 2;
  if (g.played) return 3;
  return 4;
}

function railGroups(games) {
  const by = [[], [], [], [], []];
  for (const g of games) by[railGroup(g)].push(g);
  by[0].sort((a, b) => b.gpu_crashes - a.gpu_crashes);
  // Played most recently first; games not played yet, newest installed first.
  const recent = (a, b) => (b.last_played || 0) - (a.last_played || 0) || a.name.localeCompare(b.name);
  by[2].sort(recent);
  by[3].sort(recent);
  by[4].sort((a, b) => (b.installed_at || 0) - (a.installed_at || 0) || a.name.localeCompare(b.name));
  return [["Needs you", "attention", by[0]], ["Testing a fix", "testing", by[1]], ["Working", "working", by[2]],
    ["Started, not sure yet", "unsure", by[3]], ["Other games", "", by[4]]];
}

/* The selected game (or Library, when no game is open) is marked in the list. */
function markRail() {
  for (const c of document.querySelectorAll(".rail-item")) {
    const here = c.classList.contains("rail-home") ? !state.selected : c.dataset.app === state.selected;
    c.setAttribute("aria-current", here ? "true" : "false");
  }
}

function goHome() {
  state.selected = null;
  state.detail = null;
  markRail();
  renderHome();
  $("main").scrollTop = 0;
}

function railItem(g) {
  const thumb = h("span", { class: "thumb" }, h("span", {}, g.name.slice(0, 2).toUpperCase()));
  loadCover(g.app_id).then((url) => {
    if (!url) return;
    thumb.replaceChildren(h("img", { src: url, alt: "" }));
  });
  return h("button", {
    class: `rail-item ${g.badge} light-${g.light}`,
    "data-app": g.app_id,
    "aria-current": state.selected === g.app_id ? "true" : "false",
    onclick: () => { state.tab = "overview"; showGame(g.app_id); },
  },
    thumb,
    h("span", { class: "rail-text" },
      h("span", { class: "rail-name" }, g.name),
      h("span", { class: "rail-status", title: statusText(g) }, h("span", { class: `light ${g.light}`, "aria-hidden": "true" }), statusText(g))));
}

/* Covers come from cover://localhost/<appid>, served straight from Steam's cache (no copying the
   image through the app). Resolves to the link once the image loads, or null if there's none. */
/* Covers are 600 × 900 pictures shown at 34 px (game list) or about 200 px (tiles, game page).
   Each is drawn once into a canvas at the size it's shown (three times over, for sharp screens)
   and kept as a small JPEG, so the full picture isn't held in memory for every game. */
const COVER_WIDTH = { small: 102, large: 300 };

function loadCover(appId, size = "small") {
  const key = `${appId}:${size}`;
  if (state.covers.has(key)) return state.covers.get(key);
  const url = `cover://localhost/${encodeURIComponent(appId)}`;
  const p = new Promise((resolve) => {
    const img = new Image();
    img.decoding = "async";
    img.crossOrigin = "anonymous";
    img.onload = () => {
      try {
        const w = Math.min(COVER_WIDTH[size] || COVER_WIDTH.large, img.naturalWidth);
        const hgt = Math.round(img.naturalHeight * (w / img.naturalWidth));
        const canvas = document.createElement("canvas");
        canvas.width = w;
        canvas.height = hgt;
        canvas.getContext("2d").drawImage(img, 0, 0, w, hgt);
        canvas.toBlob((b) => resolve(b ? URL.createObjectURL(b) : url), "image/jpeg", 0.86);
      } catch {
        resolve(url);
      }
    };
    img.onerror = () => resolve(null);
    img.src = url;
  });
  state.covers.set(key, p);
  return p;
}
