# Testing beta.34 on a real PC

What to try, what you should see, and how to check it. Commands are for fish.

## 1. Apply now (restarts Steam)

1. With Steam open, turn CachyPlay on (or off) for a game. **Should see** the notice "1 change is
   waiting for Steam to close" with **Apply now (restarts Steam)** and **Close Steam for me**, and
   the Steam chip saying "Steam is open, 1 waiting".
2. Start any game from Steam, then press **Apply now**. **Should see** "… is running. Quit it
   first", and Steam stays open.
3. Quit the game. Press **Apply now** again. **Should see** Steam close, the change made (the
   game's switch shows on), and Steam open again by itself within about half a minute.
4. Check the change stuck:

   ```fish
   grep -A3 '"LaunchOptions"' ~/.local/share/Steam/userdata/*/config/localconfig.vdf | grep -i cachyplay
   ```

5. While Steam is updating or downloading a game, press **Apply now**. **Should see** a question
   ("Steam is downloading…"); **Cancel** leaves Steam alone.
6. Press **Close Steam for me** instead. **Should see** Steam close and stay closed.

## 2. Dismiss on every notice

1. Open **Notices**. **Should see** a **Dismiss** button on every notice.
2. Dismiss the GE-Proton notice (if there is one) and another notice. **Should see** them go and
   "Show dismissed notices (2)" at the bottom.
3. Quit CachyPlay completely (tray › Quit) and reopen it. **Should see** they're still hidden.
4. Settings › General › **Show dismissed notices**. **Should see** them back under Notices.
5. Check what's saved:

   ```fish
   cat ~/.local/state/cachyplay/dismissed-notices.json
   ```

## 3. A new Proton is noticed by itself

1. With "GE-Proton… is out" showing, install that version with ProtonUp-Qt. Don't restart
   anything. **Should see** the notice go within about 10 seconds.
2. Remove an old GE-Proton that a game is set to. **Should see** "… isn't installed any more"
   appear within about 10 seconds.

## 4. Game groups

1. Look at the game list. **Should see** Working games with the day they last ran ("Runs fine ·
   Apr 9"), including games you played long ago.
2. A game you opened once for a minute or two is under **Started, not sure yet**.
3. **Other games** (folded) only has games you've never started, the newest installed first.

## 5. Bug report

1. Open a game set to CachyPlay in Steam's Compatibility menu and press Report a problem. Open
   `00-summary.md` in the zip. **Should see**:
   - **This PC**: your card and driver version, the Protons installed, Steam's default Proton by
     name, the newest GE-Proton seen online, CachyPlay's settings;
   - "Runs with: CachyPlay (Steam compatibility tool), running …" (not "forced in Steam:
     cachyplay");
   - the engine, and "CachyPlay is on as the Steam compatibility tool";
   - "today, N min before this report" if the game updated today.
2. Turn CachyPlay on for a game you've played before but not since, and make a report for it
   without starting it. **Should see** "CachyPlay was turned on after the last start … Start the
   game once more", and no "hung".
