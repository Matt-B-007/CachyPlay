# Testing beta.36 on a real PC (same as beta.35)

What to try, what you should see, and how to check it. Commands are for fish. Halo Infinite is the
test game throughout, since it has the history these changes came from.

## 1. The CachyPlay tool names its Proton and avoids crashed ones

1. With Halo set to CachyPlay in Steam and no Proton chosen in CachyPlay (Undo any switch), start
   it from Steam and quit after a minute.
2. **Should see** in History the start with a Proton named (not blank), and not proton-cachyos,
   GE-Proton11-11, 11-15 or 11-16 (it crashed on those):

   ```fish
   cat ~/.local/share/cachyplay/compat-tool-avoid/1240440.json
   cat ~/.local/state/cachyplay/compat-tool-runs.json
   ```

3. On Fixes, the Proton suggestion **should** say "Press Switch below … with Steam open", with no
   Steam Properties step. Press Switch: it should go through at once, without Apply now.

## 2. Switching to a Proton it crashed on

1. In Setup or Fixes, pick a Proton Halo crashed on (proton-cachyos). **Should see** "Switch to a
   Proton it crashed on?" first. **Cancel** leaves it alone.

## 3. The kernel test

1. On Fixes (or in a bug report), **should see** "Test once on your other kernel
   (linux-cachyos-lts)" above the Proton suggestion.
2. To try it: restart, pick linux-cachyos-lts in the boot menu, play Halo past 19 minutes, then
   make a bug report. **Should see** "Kernel: 6.18…" in it.

## 4. Undo keeps what was tried

1. Apply "Start the game's shader cache fresh", play until it crashes, then Undo with **Just
   testing**. **Should see** "It's crossed off for this game" and the suggestion stay marked
   "tried, but the game crashed again".
2. The undo question lists **It didn't help** first.

## 5. Bug report

Make a report for Halo and check `00-summary.md`:

- "Created:" right under the title;
- Recent starts without Mesa, vulkan-radeon or linux-cachyos-lts updates;
- the driver line ends with "The driver updated again on Dec 2 … and it still crashes";
- no "This game uses Easy Anti-Cheat" suggestion;
- "Several different games" doesn't count Steam's shader pre-compiler as its own program when it
  ran just before Halo;
- with a change waiting for Steam, "Waiting for Steam to close: …";
- with the tray library missing, "tray on, but libayatana-appindicator isn't installed".

## 6. Messages and Settings

1. Report a problem › **Copy report**. **Should see** "Report copied. The logs are in the saved
   file." in full inside the dialog, above the Close button, with **Show in folder**.
2. With the tray on and libayatana-appindicator not installed, Settings › General **should** show
   the note with **Copy command**. Install it: the tray icon **should** appear within about 10
   seconds, without restarting CachyPlay.
3. Halo's Setup tab: the multiplayer note **should** end "✓ … is one, so you're set."
