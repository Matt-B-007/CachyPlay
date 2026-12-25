# Testing beta.31 on a real PC

What to try, what you should see, and how to check it. Commands are for fish.

## 1. One name for each state

1. Open a game that's testing a fix (or apply one and start the game once).
2. **Should see** the same words in three places: the game list ("Testing a fix · 1 of 3"), the
   chip under the game's name, and the track ("Testing · 1 of 3 clean runs"). Nowhere should say
   "Seems to work" or "Testing the fix".
3. A game that works with a fix says only **Works with a fix** in the list.

## 2. The game page says what to do once

1. On that game, read the sentence under the status: how long to play, how many more times, and
   about how much play in all.
2. Click **Why 19 min?** (or whatever length it shows). **Should see** the reason open underneath.
3. **Should see** the Stability card show only "N of 3 clean runs" and the bar, and
   Performance as one line: "Stutters? Record the next start".
4. **Should see** "CachyPlay changed N things for this game. See or undo." above the cards;
   **See or undo** opens Fixes.

## 3. Steam

1. With Steam open and nothing waiting: **Should see** no Steam notice on Library, and the
   CachyPlay switch saying *On for this game*.
2. Click the **Steam is open** chip: a panel explains what waits for Steam, with **Close Steam for
   me**. Click elsewhere or press Esc to close it.
3. Turn CachyPlay off for a game while Steam is open: **Should see** one line on Library,
   "1 change is waiting for Steam to close." with **Close Steam for me**.

## 4. A fix being confirmed

1. Play the testing game until its last clean run, then quit.
2. **Should see** a toast and a desktop notification: "…: the fix is confirmed. Nothing more to
   check." (The window has to be open, or in the tray.)

## 5. First screen

Only on a fresh setup, or after turning CachyPlay off for every game:

1. Open the window. **Should see** "Which game is giving you trouble?", three steps, and your games
   with the ones that crashed first.
2. Type in the search box: the list narrows.
3. Pick a game. **Should see** CachyPlay turn on for it (or wait for Steam to close) and its page
   open.
4. **Nothing's wrong: show all my games** shows the normal Library.

## 6. Smaller things

- The game's tabs are **Overview, Fixes, Setup, History**.
- A game with CachyPlay off says **Not using CachyPlay**, with **Turn on CachyPlay** on its page.
- Library says "CachyPlay is on for N of M games."
- The kernel version isn't in the top bar; it's under *This PC*.
- **Other games** in the list is folded; click it to open.
- Opening another game shows its name and status straight away, then fills in.
- Crashed starts in the strip are striped; the key says how many crashed and how many were fine.
- The engine tag opens on click.
- The tray icon shows its amber dot while a fix is being tested (tray turned on in Settings ›
  General).
- Check all of this in the light theme too, and with the window at its narrowest.
