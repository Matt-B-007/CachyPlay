# Testing beta.25 on a real PC

What to try, what you should see, and how to check it. Commands are for fish.

## 1. The `-dx12` fix (Unity games)

1. Open Moon Sweepers (or any Unity game) and check its launch options in Steam. If you typed
   `-dx12` there yourself, leave it for now.
2. With CachyPlay on for the game, start it from Steam and play a minute.
3. Check what the game really ran in:

   ```fish
   grep -h "Direct3D\|GfxDevice" ~/.local/share/Steam/steamapps/compatdata/5335510/pfx/drive_c/users/steamuser/AppData/LocalLow/*/*/Player.log
   ```

   **Should see:** Direct3D 12. Before beta.25, a typed `-dx12` stopped CachyPlay adding
   `-force-d3d12`, so the game stayed on Direct3D 11.
4. Settings tab › Your game settings: the D3D12 fix says `-dx12` in your own options does nothing
   and can be removed.

## 2. "What happened?" after a short start

1. On a game that has a fix applied, start it from Steam and quit within a minute.
2. **Should see** on the game's Overview: "… closed after N s. What happened?" with It crashed, The
   screen stayed black, I closed it myself, Something else.
3. Press **I closed it myself**. The card goes away and the start doesn't count against the fix.

## 3. Lag spike recording

1. Make sure MangoHud is installed: `pacman -Q mangohud`.
2. On a game's Overview, press **Record next start**, then play at least 10 minutes and quit.
3. **Should see:** the Performance card with a one-line verdict, FPS numbers and hitches; History
   shows the recording with its chart and "What caused them".
4. The recording is in the game's own folder:

   ```fish
   ls ~/.local/state/cachyplay/performance/<appid>/
   ```

5. Turn on **Record every start** on History, play twice more. Once two recordings in a row are
   smooth, the Overview offers **Stop recording every start**.

## 4. The NVIDIA recorder (from beta.23)

While a game runs through CachyPlay:

```fish
pgrep -a nvidia-smi
```

**Should see** exactly one `nvidia-smi … --loop-ms=2000` line. After you quit the game, the same
command shows nothing.

## 5. The new game page

- A game being tested shows the track (Crashed → Tried a fix → Testing → Works with a fix) and,
  while it runs, "This run: N of 10 min" in the Stability card, with the bar filling every minute.
- **Notices** in the header opens the app-wide messages; Escape closes it.
- The Steam status shows "Signed in as …" on its own line.
- Times read "Today, …", "Yesterday, …", then dates, in the same 12- or 24-hour style everywhere.
- Settings › Appearance › Light: every page reads clearly, including History's chart colours.

## 6. Things that should not have changed

- Turning CachyPlay on and off for a game puts Steam's launch options back exactly.
- **Keep this fix in Steam** still works for a game that works with a fix.
- Help › What's new shows the beta.25 notes.

## Other hardware

If you can, try a PC with an AMD or Intel GPU, the Flatpak version of Steam, or a Steam Deck, and
send a bug report from each (Help › Report a problem), even if nothing went wrong.
