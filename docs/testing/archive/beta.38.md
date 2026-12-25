# Testing beta.38 on a real PC

Everything planned for 1.0 is new in this beta and was built against fake setups, so each part
needs a real try. Earlier checklists (`beta.35.md`, `beta.37.md`) still apply. Commands are for
fish.

## 1. Heroic games

1. With a game installed in Heroic, open CachyPlay. **Should see** it in the game list with a
   **Heroic** tag.
2. In Heroic, open the game's settings once (right-click → Settings), then turn CachyPlay on for it
   in CachyPlay. **Should see** "CachyPlay is on for … Start it from Heroic as usual."
3. Check the game's wrapper setting in Heroic: it **should** list CachyPlay
   first, and any wrapper you had after it.

   ```fish
   grep -A4 wrapperOptions ~/.config/heroic/GamesConfig/*.json
   ```

4. Start the game from Heroic, play a minute, quit. **Should see** the start on its History tab,
   with the Proton it used.
5. If it suggests another Proton, press **Switch**. **Should see** Heroic's Wine version for the
   game change; **Undo** puts it back.
6. Turn CachyPlay off. **Should see** Heroic's wrapper list as it was before.

## 2. Lutris games

1. **Should see** Lutris games with a **Lutris** tag (names come from Lutris's file names, such as
   "Hollow Knight").
2. Turn CachyPlay on. In Lutris: right-click → Configure → System options → Command prefix
   **should** start with CachyPlay's command, followed by any prefix you had.
3. Start from Lutris; the start **should** show in History. Turn CachyPlay off: the command prefix
   **should** be back as it was.

## 3. Gamescope and upscaling

1. Install Gamescope if needed (`sudo pacman -S --needed gamescope`).
2. On a game's Setup tab, turn on **Gamescope**, pick **67%**, **FSR**, frame limit **60**.
   **Should see** a line like "Gamescope: 1715×964 → 2560×1440, FSR, 60 FPS" with your screen's
   size.
3. Start the game. **Should see** it in a Gamescope window, upscaled, capped at 60 FPS. Its History
   entry **should** list the Gamescope line.
4. Turn on **Newest DLSS** (NVIDIA) and start a DLSS game; the start **should** list
   "Upscaling: newest DLSS".
5. Turn everything off: the game **should** start as before.

## 4. Controller

1. Connect a controller and press a button. **Should see** "Controller connected…".
2. Move around with the D-pad and stick: focus **should** go to the nearest button in that
   direction, with an orange ring. Holding a direction repeats.
3. Open a dialog (Report a problem): focus **should** stay inside it; **B** closes it.
4. **LT/RT** change tabs on a game, **LB/RB** change games, **Start** opens Settings, **B** closes
   Settings.
5. Settings › Appearance: untick the controller option; the controller **should** stop moving
   things.

## 5. Save backups

1. On a Proton game's Setup tab, press **Back up now**. **Should see** "Backed up N files".
2. Switch the game's Proton. **Should see** a new backup "Before switching to …".
3. Press **Restore** on a backup (with the game closed). **Should see** "Restored N files. What was
   there before is backed up too."

   ```fish
   ls ~/.local/share/cachyplay/save-backups/
   ```

## 6. Fix-file updates (needs a fix pack published)

1. After a release, Settings › Updates **should** say "Fix files: the ones built into this version
   (1)".
2. To try a pack: raise `recipes/VERSION` to 2, merge, and run Actions → **Fix pack** (Beta channel
   only). On Beta, **Check now** in Settings › Updates; the line **should** change to "Fix files:
   pack 2 …".
