#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Build a demo home folder for screenshots and trying the window, from scratch.

Every date is worked out from now, so "Today" and "Yesterday" are always right and the demo
never drifts. Run it again to reset.

    scripts/demo/make-demo.py /tmp/demohome [path/to/cachyplay]

Then start the window with the command it prints. The games, matching the design mockups:

  Halo Infinite       crashed once, fixed (Graphics add-ons off), then stutter from heat; the
                      frame-rate cap fixed it. Five recordings, recording every start.
  Moon Sweepers       crashes after 9 s in Direct3D 11; testing Direct3D 12, 1 of 3 clean runs,
                      playing now (7 min in). A Unity game.
  Cyberpunk 2077      two crashes, a fix this morning, then a start that ended after 12 s:
                      the window asks "What happened?".
  Deep Rock Galactic  six starts, no problems, never recorded.
  Elden Ring          runs fine with your own launch options.
  The Witcher 3       not set up; played for 70 hours last spring, before Steam's log (Working).
  Stardew Valley      not set up; opened once for 4 minutes (Started, not sure yet).
  DOOM Eternal, Hades: not set up, never played (Other games).
  Hades (Heroic, Epic) and Celeste (Lutris, Linux version): from the other launchers, not played.
"""

import json
import math
import os
import random
import shutil
import sys
from datetime import datetime, timedelta
from pathlib import Path

HOME = Path(sys.argv[1] if len(sys.argv) > 1 else "/tmp/demohome").resolve()
BUILT = sys.argv[2] if len(sys.argv) > 2 else str(Path(__file__).resolve().parents[2] / "target/debug/cachyplay")
# Installed where CachyPlay installs itself, so the demo doesn't ask to be installed.
CLI = str(HOME / ".local/bin/cachyplay")
NOW = datetime.now().astimezone().replace(microsecond=0)
STEAM = HOME / ".local/share/Steam"
DATA = HOME / ".local/share/cachyplay"
STATE = HOME / ".local/state/cachyplay"
CONFIG = HOME / ".config/cachyplay"
ACCOUNT = "22202"
WRAP = f"sh -c '[ -x \"$0\" ] && exec \"$0\" run -- \"$@\"; exec \"$@\"' {CLI} %command%"

GAMES = {
    "1240440": ("Halo Infinite", (18, 50, 74)),
    "5335510": ("Moon Sweepers", (42, 30, 58)),
    "1091500": ("Cyberpunk 2077", (58, 30, 38)),
    "548430": ("Deep Rock Galactic", (59, 42, 20)),
    "1245620": ("Elden Ring", (52, 46, 28)),
    "782330": ("DOOM Eternal", (60, 24, 20)),
    "1145360": ("Hades", (50, 18, 22)),
    "292030": ("The Witcher 3", (30, 40, 34)),
    "413150": ("Stardew Valley", (34, 52, 30)),
}
PROTON = "'~/.local/share/Steam/steamapps/common/Proton - Experimental'/proton"
GE = "'~/.local/share/Steam/compatibilitytools.d/GE-Proton11-12-x86_64'/proton"


def at(days=0, hours=0, minutes=0, clock=None):
    """A time `days` ago; with `clock` ("21:40"), at that time of that day, else now minus h/m."""
    t = NOW - timedelta(days=days)
    if clock:
        hh, mm = map(int, clock.split(":"))
        t = t.replace(hour=hh, minute=mm, second=0)
    return t - timedelta(hours=hours, minutes=minutes)


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)


def jwrite(path, obj):
    write(path, json.dumps(obj, indent=2))


# ---------- starts: (app, start, seconds or None while running, tool, args) ----------
starts, crashes, launches, notes, recordings = [], [], [], {}, []


def start(app, t, secs, tool=PROTON, args="", through=None, crash_after=None, note=None, record=None):
    starts.append((app, t, secs, tool, args))
    if through:
        launches.append((app, t, secs, through))
    if crash_after is not None:
        crashes.append((app, t + timedelta(seconds=crash_after)))
    if note:
        notes.setdefault(app, {})[t.strftime("%Y-%m-%dT%H:%M:%S")] = {"kind": note}
    if record:
        recordings.append((app, t, secs, record))


# Halo Infinite: a crash, a fix, clean runs, then heat stutter and the cap.
H = "1240440"
start(H, at(9, clock="19:10"), 2 * 3600 + 300, tool=GE)
start(H, at(8, clock="18:36"), 240, tool=GE, crash_after=236)
start(H, at(8, clock="20:05"), 3700, tool=GE, through=["Fix: Graphics add-ons off"])
start(H, at(7, clock="20:30"), 2900, tool=GE, through=["Fix: Graphics add-ons off"])
start(H, at(6, clock="21:00"), 3300, tool=GE, through=["Fix: Graphics add-ons off"])
start(H, at(5, clock="20:00"), 3600, tool=GE, through=["Fix: Graphics add-ons off"], record="heat")
start(H, at(2, clock="22:05"), 48 * 60, tool=GE, through=["Fix: Graphics add-ons off"], note="network", record="smooth")
start(H, at(1, clock="20:12"), 64 * 60, tool=GE, through=["Fix: Graphics add-ons off"], record="heat")
start(H, at(0, hours=10), 38 * 60, tool=GE, through=["Fix: Graphics add-ons off", "Fix: Capped at 116 FPS"])
start(H, at(0, hours=7), 52 * 60, tool=GE, through=["Fix: Graphics add-ons off", "Fix: Capped at 116 FPS"], record="shaders-fading")
start(H, at(0, hours=4), 45 * 60, tool=GE, through=["Fix: Graphics add-ons off", "Fix: Capped at 116 FPS"], record="smooth")

# Moon Sweepers: works for a while, the game updates, then crashes after 9 s in Direct3D 11.
M = "5335510"
start(M, at(6, clock="18:00"), 3 * 3600)
start(M, at(4, clock="19:30"), 2 * 3600)
start(M, at(3, clock="20:15"), 5400)
for k, clock in enumerate(["19:02", "19:20", "20:40", "21:05", "21:22", "21:31"]):
    start(M, at(1, clock=clock), 9 + (k % 2), crash_after=8 + (k % 2))
start(M, at(0, hours=8), 42 * 60, tool=GE, through=["Fix: Start in Direct3D 12"])
start(M, at(0, minutes=7), None, tool=GE, through=["Fix: Start in Direct3D 12"])

# Cyberpunk 2077: two crashes, a fix this morning, then 12 s.
C = "1091500"
start(C, at(4, clock="20:00"), 2 * 3600)
start(C, at(2, clock="20:30"), 600, crash_after=580)
start(C, at(2, clock="21:10"), 420, crash_after=410)
start(C, at(0, hours=2), 12, through=["Fix: New NVIDIA graphics feature off"])

# Deep Rock Galactic and Elden Ring: fine.
for d, mins in [(13, 80), (11, 125), (9, 100), (6, 95), (3, 75), (1, 80)]:
    start("548430", at(d, clock="20:30"), mins * 60, through=[])
for d, mins in [(10, 140), (5, 95), (2, 120)]:
    start("1245620", at(d, clock="21:00"), mins * 60, args="")


# ---------- MangoHud recordings ----------
def recording(kind, secs, seed):
    rnd = random.Random(seed)
    rows = ["os,cpu,gpu,ram,kernel,driver,cpuscheduler", "Linux,AMD Ryzen 7 9800X3D,NVIDIA GeForce RTX 5080,32GB,6.18,580.95,", "fps,frametime,cpu_load,gpu_load,cpu_temp,gpu_temp,gpu_core_clock,gpu_mem_clock,gpu_vram_used,gpu_power,ram_used,swap_used,process_rss,elapsed"]
    t, i = 0.0, 0
    heat_from = secs * 0.64
    while t < secs:
        ms = 8.5 + (rnd.random() - 0.5) * 1.4
        hot = kind == "heat" and heat_from <= t < heat_from + 200
        clock = 2610 + rnd.randint(-15, 15)
        temp = 70 + 4 * math.sin(t / 600)
        if hot:
            temp = 83
            ms *= 1.35  # a hot GPU slows every frame down a little, not just the spikes
            if (i % 2400) < 240:
                clock = 1850 + rnd.randint(-40, 40)
            if i % 2400 == 120:
                ms = 30 + rnd.random() * 12 + (70 if i % 7200 == 120 else 0)
        early = t < 175 or (kind != "smooth" and secs * 0.34 < t < secs * 0.34 + 60)
        rate = {"heat": 900, "shaders-fading": 9000, "smooth": 0}[kind]
        if early and rate and i % rate == 0 and i > 0:
            ms = 24 + rnd.random() * 30 + (90 if kind == "heat" and rnd.random() < 0.12 else 0)
        if kind == "heat" and i in (int(secs * 118 * 0.2), int(secs * 118 * 0.52), int(secs * 118 * 0.88)):
            ms = 26
        if kind != "smooth" and abs(t - secs * 0.34) < 0.01:
            ms = 2600  # loading a new area
        rows.append(f"{1000 / ms:.0f},{ms:.3f},35,92,62,{temp:.0f},{clock},10501,7.8,280,14.2,0.4,6.1,{int(t * 1e9)}")
        t += ms / 1000
        i += 1
    return "\n".join(rows) + "\n"


def main():
    if HOME.exists():
        shutil.rmtree(HOME)
    (HOME / ".local/bin").mkdir(parents=True)
    os.symlink(BUILT, CLI)
    # Steam: account, library, games, covers.
    write(STEAM / "config/loginusers.vdf", '"users"\n{\n\t"76561197960287930"\n\t{\n\t\t"PersonaName"\t\t"Matt"\n\t\t"MostRecent"\t\t"1"\n\t}\n}\n')
    write(STEAM / "steamapps/libraryfolders.vdf", f'"libraryfolders"\n{{\n\t"0"\n\t{{\n\t\t"path"\t\t"{STEAM}"\n\t}}\n}}\n')
    try:
        from PIL import Image
    except ImportError:
        Image = None
    for app, (name, rgb) in GAMES.items():
        write(STEAM / f"steamapps/appmanifest_{app}.acf", f'"AppState"\n{{\n\t"appid"\t\t"{app}"\n\t"name"\t\t"{name}"\n\t"installdir"\t\t"{name}"\n\t"buildid"\t\t"1"\n\t"LastUpdated"\t\t"{int(at(1, clock="18:50").timestamp()) if app == M else int(at(20).timestamp())}"\n}}\n')
        (STEAM / "steamapps/common" / name).mkdir(parents=True, exist_ok=True)
        if Image:
            img = Image.new("RGB", (600, 900))
            px = img.load()
            for y in range(900):
                f = 0.55 + 0.45 * (1 - y / 900)
                for x in range(600):
                    px[x, y] = tuple(int(c * f * (1.6 if (x + y) % 240 < 120 else 1.3)) for c in rgb)
            (STEAM / "appcache/librarycache").mkdir(parents=True, exist_ok=True)
            img.save(STEAM / f"appcache/librarycache/{app}_library_600x900.jpg", quality=80)
    write(STEAM / "steamapps/common/Moon Sweepers/Moon Sweepers_Data/globalgamemanagers", "")
    # The files each engine leaves, so the game pages show an engine tag. Elden Ring stays
    # unrecognised, to show a page without one.
    write(STEAM / "steamapps/common/Halo Infinite/HaloInfinite.exe", "")
    (STEAM / "steamapps/common/Halo Infinite/deploy").mkdir(parents=True, exist_ok=True)
    write(STEAM / "steamapps/common/Deep Rock Galactic/FSD/Binaries/Win64/FSD-Win64-Shipping.exe", "")
    (STEAM / "steamapps/common/Cyberpunk 2077/archive/pc/content").mkdir(parents=True, exist_ok=True)
    write(STEAM / "compatibilitytools.d/GE-Proton11-12-x86_64/compatibilitytool.vdf", '"compatibilitytools"\n{\n "compat_tools"\n {\n  "GE-Proton11-12"\n  {\n   "install_path" "."\n   "display_name" "GE-Proton11-12"\n   "from_oslist" "windows"\n   "to_oslist" "linux"\n  }\n }\n}\n')
    write(HOME / ".local/share/vulkan/implicit_layer.d/mangohud.json", '{"file_format_version":"1.0.0","layer":{"name":"VK_LAYER_MANGOHUD_overlay_x86_64","type":"GLOBAL","library_path":"/usr/lib/mangohud/libMangoHud.so","api_version":"1.3.0","implementation_version":"1","description":"Vulkan Hud Overlay","enable_environment":{"MANGOHUD":"1"},"disable_environment":{"DISABLE_MANGOHUD":"1"}}}\n')
    opts = {H: WRAP, M: WRAP, C: WRAP, "548430": WRAP, "1245620": "PROTON_LOG=1 %command%"}
    # Steam's own record of play, which reaches back further than its log.
    played = {
        "292030": (int((NOW - timedelta(days=240)).timestamp()), 4200),
        "413150": (int((NOW - timedelta(days=12)).timestamp()), 4),
    }
    apps = "".join(
        f'\t\t\t\t\t"{a}"\n\t\t\t\t\t{{\n\t\t\t\t\t\t"LastPlayed"\t\t"{played.get(a, (1, 0))[0]}"\n'
        + (f'\t\t\t\t\t\t"Playtime"\t\t"{played[a][1]}"\n' if a in played else "")
        + (f'\t\t\t\t\t\t"LaunchOptions"\t\t"{opts[a].replace(chr(34), chr(92) + chr(34))}"\n' if a in opts else "")
        + "\t\t\t\t\t}\n"
        for a in GAMES
    )
    write(STEAM / f"userdata/{ACCOUNT}/config/localconfig.vdf", '"UserLocalConfigStore"\n{\n\t"Software"\n\t{\n\t\t"Valve"\n\t\t{\n\t\t\t"Steam"\n\t\t\t{\n\t\t\t\t"apps"\n\t\t\t\t{\n' + apps + "\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n")

    # A Heroic game (Epic, through Legendary) with its own settings, and a Lutris game.
    heroic = HOME / ".config/heroic"
    jwrite(heroic / "legendaryConfig/legendary/installed.json", {"Sugar": {"app_name": "Sugar", "title": "Hades", "install_path": str(HOME / "Games/Heroic/Hades"), "platform": "Windows"}})
    jwrite(heroic / "GamesConfig/Sugar.json", {"Sugar": {"wrapperOptions": [], "winePrefix": str(HOME / "Games/Heroic/Prefixes/Hades"), "wineVersion": {"bin": str(STEAM / "compatibilitytools.d/GE-Proton11-12-x86_64/proton"), "name": "Proton - GE-Proton11-12", "type": "proton"}}, "version": "v0", "explicit": True})
    write(HOME / "Games/Heroic/Hades/x64/Hades.exe", "")
    write(HOME / ".local/share/lutris/games/celeste-1712345678.yml", f"game:\n  exe: {HOME}/Games/celeste/Celeste\n  working_dir: {HOME}/Games/celeste\n")
    write(HOME / "Games/celeste/Celeste", "")

    # Steam's console log: every start and stop, oldest first.
    events = []
    for app, t, secs, tool, args in starts:
        cmd = f'~/.local/share/Steam/steamrt64/steam-launch-wrapper -- reaper SteamLaunch AppId={app} -- {tool} waitforexitandrun \'game.exe\'{(" " + args) if args else ""}'
        events.append((t, f'Game process added : AppID {app} "{cmd}", ProcID 1, IP 0.0.0.0:0'))
        if secs is not None:
            events.append((t + timedelta(seconds=secs), f'Game process removed: AppID {app} "{cmd}", ProcID 1'))
    events.sort()
    write(STEAM / "logs/console_log.txt", "".join(f"[{t.strftime('%Y-%m-%d %H:%M:%S')}] {line}\n" for t, line in events))

    # The kernel log: one NVIDIA hang (Xid 109) per crash.
    write(HOME / "kernel.log", "".join(
        f"{t.isoformat()} demo kernel: NVRM: Xid (PCI:0000:02:00): 109, pid=4874, name=GameThread, channel 0xa, errorString CTX SWITCH TIMEOUT\n"
        for _, t in sorted(crashes, key=lambda c: c[1])))
    write(HOME / "proc/1/comm", "steam\n")

    # CachyPlay's own records.
    write(CONFIG / "settings.json", '{"settings_version":2,"tour_seen":true,"theme":"dark","channel":"beta"}')
    for app, t, secs, applied in launches:
        jwrite(STATE / f"launches/{app}-{t.strftime('%Y-%m-%d_%H-%M-%S')}.json", {
            "app_id": app, "started_at": (t + timedelta(seconds=1)).isoformat(),
            "runtime_secs": float(secs) if secs else 0.0, "exit_code": 0 if secs else None, "signal": None,
            "failed": False, "passthrough": False, "applied": applied, "skipped": [], "prep_error": None,
            "running": secs is None})
    fix = lambda i, label, when, env=None, args=None: {"id": i, "label": label, "env": env or {}, "args": args or [], "applied_at": when.isoformat(), "temporary": False}
    jwrite(DATA / f"fixes/{H}.json", {"app_id": H, "fixes": [
        {**fix("disable_vulkan_layers", "Graphics add-ons off", at(8, clock="19:40"), {"VK_LOADER_LAYERS_DISABLE": "~implicit~"}), "verdict": True},
        fix("frame_cap", "Capped at 116 FPS", at(1, clock="21:20"), {"DXVK_FRAME_RATE": "116", "VKD3D_FRAME_RATE": "116"})]})
    jwrite(DATA / f"fixes/{M}.json", {"app_id": M, "fixes": [fix("unity_d3d12", "Start in Direct3D 12", at(1, clock="21:40"), args=["-force-d3d12"])]})
    jwrite(DATA / f"fixes/{C}.json", {"app_id": C, "fixes": [fix("nvidia_raw_access_chains", "New NVIDIA graphics feature off", at(0, hours=2, minutes=10), {"VKD3D_DISABLE_EXTENSIONS": "VK_NV_raw_access_chains", "DXVK_CONFIG": "dxvk.enableNvRawAccessChains = False"})]})
    for app, n in notes.items():
        jwrite(DATA / f"run-notes/{app}.json", {"notes": n})
    jwrite(STATE / "performance/choices.json", {"every_start": [H], "next_start": []})
    for k, (app, t, secs, kind) in enumerate(recordings):
        f = STATE / f"performance/{app}/HaloInfinite_{t.strftime('%Y-%m-%d_%H-%M-%S')}.csv"
        write(f, recording(kind, secs, k))
        end = (t + timedelta(seconds=secs - 5)).timestamp()
        os.utime(f, (end, end))

    env = (f"HOME={HOME} XDG_CONFIG_HOME={HOME}/.config XDG_DATA_HOME={HOME}/.local/share XDG_STATE_HOME={HOME}/.local/state "
           f"CACHYPLAY_KERNEL_LOG_FILE={HOME}/kernel.log CACHYPLAY_PROC_ROOT={HOME}/proc")
    print(f"Demo ready in {HOME}. Start the window with:\n  env {env} target/debug/cachyplay-gui")


main()
