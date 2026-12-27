# Privacy

CachyPlay runs on your PC and keeps everything it learns there. It has no account, no analytics
and no tracking. Nothing leaves your PC unless you send it yourself.

## What it reads

To work out why a game crashes or stutters, CachyPlay reads, on your PC only:

- **Steam's files**: which games are installed, their launch options and Proton settings, and
  Steam's console logs (when each game started and stopped, and with which options).
- **The kernel log** (`journalctl -k`): graphics driver errors, such as NVIDIA's Xid messages,
  and when they happened. For a bug report, also the minute around each remembered crash from an
  earlier boot.
- **Games' own logs**: Proton's log when you turn it on, and Unity's Player.log (which graphics
  mode a game really ran in).
- **Frame-time recordings**, only for games you choose to record: MangoHud writes them while the
  game runs, with nothing shown on screen.
- **Your PC's setup**: graphics card and driver, kernel, Vulkan add-ons and gaming packages, for
  the PC check and bug reports.
- **For bug reports only, when you make one**: named fields about the graphics card (model, VBIOS,
  memory, power limit, clocks and PCIe link, from `nvidia-smi` and `/proc/driver/nvidia`), a short
  list of driver options, the kernel boot options that concern graphics (nothing else from the
  boot line), CPU model and memory size, whether LACT or nvidia-settings have clock changes saved
  (not the settings themselves), each screen's connector, resolution, refresh rate, variable
  refresh and HDR (from `kscreen-doctor` or `xrandr`), and the Plasma and KWin versions. Only these
  fields are read, never whole outputs: GPU UUIDs and serials, monitor serials, disk IDs and the
  like aren't read in the first place.

### What a bug report hides

Before anything is saved, a report replaces: your home folder, user name and computer name (also in
kernel lines), Steam IDs and your Steam name, IP and MAC addresses, the machine ID, GPU UUIDs and
NVIDIA's per-card ID, any other UUID (disks, partitions), serial numbers, multiplayer lobby numbers,
and anything that looks like a password or access token. **Other games' names** become "another
game (1)", "another game (2)" unless you tick "Include other games' names"; games that crashed with
the same driver error keep their names, since they're part of the problem. Monitor model names are
left out unless you tick "Include monitor model names", and the game's Proton log can be left out
with its box. Nothing is sent: you choose where the report goes.

## What it writes

- Its own settings and records, in `~/.config/cachyplay`, `~/.local/share/cachyplay` and
  `~/.local/state/cachyplay`: the fixes you applied, when each game was started through
  CachyPlay, your answers to "What happened?", the Proton suggested for each game, a short list of
  its own updates and rollbacks (for bug reports), and recordings with their summaries.
- **Steam's launch options**, only for games you turn on, and only when Steam is closed. It keeps
  a backup first, and Undo, turning a game off, "Restore all games" or uninstalling puts them back.
- Bug reports, only when you ask for one: a zip file on your Desktop.
- **A CachyPlay folder in Steam's compatibility tools**, only if you turn on the experimental
  "Steam compatibility tool" setting: three small files in `compatibilitytools.d/CachyPlay`.
  Turning the setting off removes them. The Proton chosen for each game set to CachyPlay is saved
  in CachyPlay's own data folder.

**Help a friend** keeps what was understood from what they sent (card, driver, errors, readings and
the tests you wrote down) in `~/.local/share/cachyplay/friends`, one file per friend. PC names,
network addresses and IDs aren't kept, it isn't part of your own bug reports, and nothing is sent.

## What goes over the network

- **Checking for updates**: CachyPlay asks GitHub for its newest release. If your system can't
  look up GitHub's address, it tries once more through public DNS over HTTPS (Cloudflare 1.1.1.1, then Quad9 9.9.9.9).
- **Fix packs**, with the update check: when the newest release on your channel has a newer
  signed fix pack (`cachyplay-fixes.zip`), CachyPlay downloads it and its signed checksum from
  GitHub. Nothing about you or your games is sent.
- **New GE-Proton releases**, only if GE-Proton is installed and the daily update check is on:
  at most once a day, CachyPlay asks GitHub for GE-Proton's newest release (no information about
  you or your games is sent). Turning off the daily check in Settings › Updates turns this off too.
- **ProtonDB ratings**, only if you turn on "Show each game's ProtonDB rating" in Settings: it asks
  ProtonDB for the rating of each game in your list.

That's all. Bug reports are never sent for you: you choose where to post them. Before a report is
saved, personal details are taken out of it: your user name, Steam IDs, account names, and lines
that look like keys or tokens.

## Removing everything

Settings › About & uninstall › Uninstall puts every game's launch options back the way they were,
then removes CachyPlay and, if you choose, everything it saved.
