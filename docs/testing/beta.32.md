# Testing beta.32 on a real PC

What to try, what you should see, and how to check it. Commands are for fish.

## 1. SHRED A BILLION on proton-cachyos-slr

1. Open SHRED A BILLION.
2. **Should see** "Testing a fix · 1 of 3" (not "Runs fine again"), and under the name
   "1 clean run on proton-cachyos-slr (chosen in Steam)".
3. Play as usual. After two more clean runs of 10 min or more: "Works with a fix: Switch to
   proton-cachyos-slr", with a toast and desktop notice.

## 2. Undoing a fix that worked

1. On a game with a fix that has had clean runs (Halo Infinite, if it still has one), open Fixes and
   press **Undo** on it.
2. **Should see** "Keep "…"? This was in place for N clean runs. Undo it anyway?", with **Keep
   it** selected. Press Keep it (or Esc): nothing changes.
3. **Undo all** asks the same first.

## 3. One graphics mode at a time

Only if a game offers both "Try the game's Direct3D 12 mode" and "Try the game's Vulkan mode":

1. Turn on one, then the other.
2. **Should see** only the second under "Applied for this game"; the first is back in the
   suggestions, not crossed off.

## 4. Bug report for a game that works

1. Save a bug report for SHRED A BILLION once it shows Testing or Works.
2. **Should see** "Fixes in place" (or "None: the game runs without CachyPlay's fixes") and,
   separately, "Tried and undone" listing Direct3D 12, Vulkan and the NVIDIA feature fix with why
   each was undone.
3. The driver suggestion's list of programs has no `a program named ""`.

## 5. If a driver update breaks a game again

There's nothing to set up for this; when it happens:

1. **Should see** "Stopped working after a driver update" in the list and on the chip, and
   "Crashed again: after the driver update on …" in the track.
2. The first suggestion is "This started with the … graphics driver update", and its first step
   is trying another Proton version.
3. Check the update it names against pacman's log:

   ```fish
   grep -i 'upgraded nvidia' /var/log/pacman.log | tail -5
   ```
