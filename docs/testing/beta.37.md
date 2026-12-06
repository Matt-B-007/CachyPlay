# Testing beta.37 on a real PC

Everything in `beta.35.md` still applies; these are the new parts. Commands are for fish.

## 1. A game that runs its Linux version

1. Make a bug report for Quadrillion Carrots. **Should see** "Runs with: the game's Linux version"
   (not "Proton (Steam's default)").
2. Its game page setup line **should** say "Linux version".
3. If it ever crashes, the Fixes tab **shouldn't** offer switching Proton or a detailed Proton log.

## 2. Report polish

In the same report:

- "Last start through CachyPlay: …, ran 6 h 39 min" style, not seconds;
- "Quadrillion Carrots itself has no GPU crashes in this list." after the list of games;
- the settings line uses semicolons: "daily update check on; tray on, but …; turn on for new games
  off; …".

## 3. Old Proton logs

1. If the old logs are still in your home folder, Settings › PC check **should** list "Old Proton
   logs in your home folder (1.3 GB)" with each file's size and date.
2. **Delete them** asks first; **Cancel** keeps them. After deleting:

   ```fish
   ls ~/steam-*.log
   ```

   **Should** find none, and the item **should** be gone from the PC check.
