#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Make crates/cachyplay-core/data/known-fixes.json: what other players set for a game.

Run by the maintainer when ProtonDB publishes a new export, never on a player's PC (the export is
over 500 MB unpacked). Needs `pip install ijson` and the unpacked reports_piiremoved.json from
https://github.com/bdefore/protondb-data (Open Database License).

    python3 scripts/known-fixes.py reports_piiremoved.json

It only counts. For each game: how many reports in the last year, and which problem-solving
settings at least three players who say the game works had in their launch options, with the date
of the newest one. Preferences (HDR, Wayland, overlays, frame caps) are left out. Notes read by
hand are in HAND below; nothing that says who wrote a report is kept.
"""
import collections
import json
import re
import sys
import time
from pathlib import Path

import ijson

# Settings that work around a problem. (Not WINE_CPU_TOPOLOGY: its value only fits one processor.)
NAMES = {
    "PROTON_USE_WINED3D", "PROTON_NO_ESYNC", "PROTON_NO_FSYNC", "PROTON_NO_NTSYNC",
    "PROTON_FORCE_LARGE_ADDRESS_AWARE", "PROTON_HIDE_NVIDIA_GPU", "PROTON_DISABLE_NVAPI",
    "PROTON_USE_WOW64", "PROTON_SET_GAME_DRIVE", "PROTON_MEDIA_USE_GST", "PROTON_NO_D3D12",
    "PROTON_NO_D3D11", "PROTON_HEAP_DELAY_FREE", "PROTON_OLD_GL_STRING",
    "VKD3D_CONFIG", "VKD3D_DISABLE_EXTENSIONS", "VKD3D_FEATURE_LEVEL", "DXVK_CONFIG",
    "STAGING_SHARED_MEMORY", "SDL_VIDEODRIVER",
}
# Values that turn a preference on, or do nothing.
SKIP = {"PROTON_USE_WINED3D=0", "PROTON_HIDE_NVIDIA_GPU=0", "PROTON_NO_ESYNC=0",
        "PROTON_NO_FSYNC=0", "PROTON_NO_NTSYNC=0", "SDL_VIDEODRIVER=wayland"}
SKIP_WORDS = ("descriptor_heap", "dxr", "experimental", "FrameRate", "HDR", "enableAsync")

HAND = {
    # Read by hand, 27 December 2026: every NVIDIA report since January 2025 (67).
    "1240440": [
        {"kind": "proton", "tool": "proton_10", "n": 4, "gpu": "nvidia", "first": "2026-06-23",
         "last": "2026-09-14", "newer_worse": True,
         "text": "Valve's Proton 10.0 ran better than Proton 11 for them. One was about freezing, "
                 "the others about stutter, broken graphics and stability."},
        {"kind": "setting", "set": "VKD3D_DISABLE_EXTENSIONS=VK_NV_device_generated_commands_compute",
         "n": 1, "gpu": "nvidia", "first": "2026-07-20", "last": "2026-07-20",
         "text": "One player says it stopped the freezing, together with Proton 10.0. Another says "
                 "it caused freezing with Proton 9.0."},
        {"kind": "tip", "n": 14, "gpu": "nvidia", "first": "2025-08-12", "last": "2026-09-30",
         "text": "If the Microsoft sign-in window stays blank: turn on \"GPU accelerated rendering "
                 "in web views\" in Steam's Settings, under Interface."},
    ],
}


def day(t):
    return time.strftime("%Y-%m-%d", time.gmtime(t))


def main():
    rows = collections.defaultdict(list)
    newest = 0
    with open(sys.argv[1], "rb") as f:
        for r in ijson.items(f, "item"):
            app = ((r.get("app") or {}).get("steam") or {}).get("appId")
            t = int(r.get("timestamp") or 0)
            if not app or not str(app).isdigit():
                continue
            newest = max(newest, t)
            q = r.get("responses") or {}
            gpu = ((r.get("systemInfo") or {}).get("gpu") or "").lower()
            brand = "nvidia" if "nvidia" in gpu or "geforce" in gpu else "other"
            rows[str(app)].append((t, brand, q.get("verdict"), q.get("launchOptions") or ""))
    since = newest - 365 * 86400
    games = {}
    for app, all_rows in rows.items():
        recent = [r for r in all_rows if r[0] >= since]
        seen = collections.defaultdict(list)
        for t, brand, verdict, options in recent:
            if verdict != "yes":
                continue
            for name, value in set(re.findall(r'\b([A-Z][A-Z0-9_]{3,})=("[^"]*"|[^\s"]+)', options)):
                value = value.strip('"')
                pair = f"{name}={value}"
                plain = re.fullmatch(r"[A-Za-z0-9_.,;:= -]{1,80}", value)
                if name in NAMES and plain and pair not in SKIP and not any(w in value for w in SKIP_WORDS):
                    seen[pair].append((t, brand))
        settings = []
        for pair, uses in sorted(seen.items(), key=lambda x: (-len(x[1]), x[0])):
            if len(uses) < 3:
                continue
            brands = {b for _, b in uses}
            settings.append({"kind": "setting", "set": pair, "n": len(uses),
                             "gpu": "nvidia" if brands == {"nvidia"} else "",
                             "first": day(min(uses)[0]), "last": day(max(uses)[0])})
        known = HAND.get(app, []) + settings[:4]
        if known:
            games[app] = {"reports": len(recent), "known": known}
    out = Path(__file__).resolve().parent.parent / "crates/cachyplay-core/data/known-fixes.json"
    head = {"source": "ProtonDB player reports (protondb.com), Open Database License 1.0",
            "newest_report": day(newest), "since": day(since)}
    lines = ",\n".join(f"  {json.dumps(k)}: {json.dumps(v, ensure_ascii=False)}"
                       for k, v in sorted(games.items(), key=lambda x: int(x[0])))
    out.write_text(json.dumps(head)[:-1] + ',\n "games": {\n' + lines + "\n }}\n")
    print(len(games), "games,", out.stat().st_size, "bytes")


main()
