# Testing beta.33 on a real PC

What to try, what you should see, and how to check it. Commands are for fish.

## 1. The compatibility tool (experimental): the main thing to test

1. Settings › Compatibility tool › tick **Add CachyPlay to Steam's compatibility tools**.
   **Should see** a toast saying to restart Steam once.
2. Check the files are there:

   ```fish
   ls ~/.local/share/Steam/compatibilitytools.d/CachyPlay/
   cat ~/.local/share/Steam/compatibilitytools.d/CachyPlay/cachyplay-compat
   ```

   **Should see** `cachyplay-compat`, `compatibilitytool.vdf`, `toolmanifest.vdf`; the script
   points at your `~/.local/bin/cachyplay`.
3. Restart Steam. In Steam, right-click **SHRED A BILLION** › Properties › Compatibility › tick
   "Force the use…" › pick **CachyPlay**.
4. In CachyPlay, open SHRED A BILLION. **Should see** the switch say "On: set in Steam's
   Compatibility menu". (No Steam restart was needed for this.)
5. Start the game from Steam and play a minute. **Should see** it run on the Proton CachyPlay
   picked. Check which one:

   ```fish
   ps -eo args | grep -i '/proton waitforexitandrun' | grep -v grep
   ```

   It should be the newest proton-cachyos you have (or GE-Proton if there's no proton-cachyos).
6. Quit. **Should see** the start in History with that Proton's name (not "CachyPlay").
7. With Steam still open, use a Proton suggestion (or the Fixes tab) to switch it to another
   Proton, for example GE-Proton11-11. **Should see** it switch at once, with no "when Steam
   closes". Start the game: it runs on the new one (check with the `ps` line above).
8. Do the same with **Halo Infinite**.
9. If it goes wrong (the game won't start), send CachyPlay's log and switch the game back to a
   Proton in Steam:

   ```fish
   tail -50 ~/.local/state/cachyplay/cachyplay.log
   ```

10. To stop: pick a Proton for each game in Steam again, then untick the setting. Unticking while
    a game is still set to CachyPlay should refuse and name the game.

## 2. A new GE-Proton

1. If you're not on the newest GE-Proton: open CachyPlay (the check runs with the update check).
   **Should see** in Notices "GE-Proton… is out (you have …)", with **What's new** and **Hide
   until the next one**.
2. Press **Hide until the next one**: the notice goes and stays gone after reopening.

## 3. A Proton that's gone

1. In ProtonUp-Qt, remove an old GE-Proton that a game is set to in Steam (or set a game to an old
   one first).
2. **Should see** "GE-Proton… isn't installed any more" in Notices and on Library, naming the game,
   with **Switch to …** for the closest one you have.

## 4. Newest first

1. With several GE-Proton builds installed, open a crashing game's suggestions.
   **Should see** the newest GE-Proton suggested, not an older one.
