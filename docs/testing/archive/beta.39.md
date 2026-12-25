# Testing beta.39 on a real PC

The window is new: Qt and Kirigami instead of Tauri. It was built and checked in a workspace without
Plasma's real Kirigami, so how it looks and behaves on Plasma needs a real try. The rest of
CachyPlay is unchanged, and the beta.38 checklist still applies. Commands are for fish.

## 0. Before you start

The window needs these packages (Plasma has them; the installer offers them on other desktops):

```fish
sudo pacman -S --needed qt6-declarative kirigami qqc2-desktop-style qt6-svg
```

`sh scripts/check.sh` (StowLock runs it) now also opens the window with the demo games and goes
through every page. If it fails, the lines above "the window printed QML errors" say which file and
line; send them.

## 1. The window opens and looks like Plasma

1. Open CachyPlay from the app menu. **Should see** the window with Breeze buttons, your desktop's
   font and colour scheme, and orange (not blue) switches, focus rings and main buttons.
2. **Should see** the shield logo without a black square, in the top bar, the app menu and the
   taskbar (Wayland matches the window to its icon).
3. Start CachyPlay again from the menu while it's open. **Should see** the open window come to the
   front, not a second one.
4. Close it, then run it from a terminal to see any messages:

   ```fish
   cachyplay-gui 2>&1 | grep -i "qrc:\|qml"
   ```

   **Should see** nothing. Anything printed is a bug; send it.

## 2. Every screen

Go through each and compare with beta.38:

1. **Library**: the rendered banner behind "Library", Needs you / Testing a fix cards with their
   next step, This PC, and the game tiles with All / Working / CachyPlay on.
2. **Game list**: groups, covers, Heroic/Lutris tags, ↑ ↓ moving through games, Other games
   folding.
3. **A game's page**: header with the CachyPlay switch, the progress track, and the four tabs.
   Fixes: Apply, Undo, Undo all. Setup: Try these settings, Gamescope, OBS, save backups, reset
   Windows files. History: the starts chart (click a bar), recordings, What happened? buttons.
4. **Notices** (top bar), **Steam** chip (click it), **Help** menu (Report a problem, What's new,
   Keyboard shortcuts, the tour, About), **Settings** (every section, and Back to games / Esc).
5. **Ctrl+K** search, **?** for shortcuts, **/** for the game search, **Ctrl+,** for Settings.
6. **Report a problem**: Save to file, Copy report, Open log folder, Open on GitHub.
7. **Covers**: a game without Steam cover art (Heroic or Lutris games, or a new install)
   **should** show one of the rendered covers with its first letters, always the same one.

## 3. Theme and big screen

1. Settings › Appearance › **Dark**, then **Light**, then **System**. **Should see** CachyPlay switch
   to Breeze Dark, Breeze Light, then back to your desktop's colours, at once.
2. Turn on **Big-screen mode**. **Should see** a message with **Restart now**; after the restart,
   everything is larger.

## 4. Tray and notifications

1. Settings › General › tray on. **Should see** the CachyPlay icon in Plasma's tray, without
   installing anything. Click it: the window comes to the front. Right-click: Open CachyPlay, Quit.
2. Start a game: the icon **should** light up. Crash or close a game while testing a fix: the
   amber or red dot as before.
3. Tray off: a crash while CachyPlay is in the background **should** show a Plasma notification.

## 5. Controller

1. Connect a controller with CachyPlay open. **Should see** "Controller connected…".
2. D-pad moves the focus (an orange ring), A presses, B goes back or closes a dialog, LB/RB change
   game, LT/RT change tab, Start opens Settings, Back opens Notices.
3. Settings › Appearance › controller off: the buttons **should** do nothing in CachyPlay.

## 6. Updating from beta.38

Update from beta.38 with the in-app updater. **Should see** the new window after the restart. If it
doesn't open, run `cachyplay-gui` in a terminal and send what it prints (most likely a missing
package from step 0).
