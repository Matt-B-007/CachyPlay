# Testing beta.42 on a real PC

Fixes from beta.41's bug reports, a layout check, Proton suggestions before a first start, and new
renders. Commands are for fish.

## 0. Updating

beta.41 has the restart bug, so updating from it to beta.42 closes CachyPlay without reopening it.
Open it from the app menu. **Should see** Settings › About saying 0.1.0-beta.42.

From beta.42 on, an update reopens by itself. Two ways to see that now:

1. Settings › Undo update (back to beta.41), then **Restart now**. **Should see** the window come
   back (this restart is done by beta.42).
2. Update to beta.42 again (it closes; beta.41 did that restart). Open it from the menu.

## 1. StowLock's check

`sh scripts/check.sh` now opens the window twice (normal text, then 1.5× text) and looks at every
page at three widths. **Should see** "every page opened, nothing overlaps, at normal and larger
text". If it fails, the message names the page, the window width and the item, for example
`StabilityCard › … › QQuickFlow's contents (…) don't fit …`. Send those lines: this check runs
against Plasma's real Kirigami and Breeze, which this workspace doesn't have, so it's the real test
of the SHRED A BILLION overlap.

## 2. The window

1. SHRED A BILLION › Overview › Stability. **Should see** the boxes and the key under them inside
   the card, nothing overlapping.
2. A game being tested: **should see** "Done / Next run / To go" each under its own part of the bar.
3. Make the window narrow (about 900 px). **Should see** the line under the game's name wrap, and
   nothing cut off on the right.
4. Grey text (start times, "CachyPlay changed 1 thing", notes under headings) **should be** easy to
   read in Light and Dark. Green, red and link text too.
5. Filled orange buttons with an icon (Use …, Save to file): **should see** the whole label inside.

## 3. Proton before the first start

1. Install a game you haven't started (or pick one that hasn't run cleanly yet). Overview: **should
   see** "Which Proton to start on" with a Proton, Likely / Possible / No evidence yet, and the
   reasons. With a GE-Proton that has a fix file for the game, it **should say** so.
2. Press **Use …**. **Should see** the game switch (or wait for Steam to close), and History record
   it.

## 4. History records every change

1. Undo a fix that an older version put on. **Should see** a "Turned off" line in History.
2. SHRED A BILLION's report: "Tried and undone" for the NVIDIA feature **should say** "You undid it
   because it made things worse", and older starts **should show** "New NVIDIA graphics feature off".

## 5. Bug report

Make a report for SHRED A BILLION, then for Halo.

- **GPU crashes**: SHRED's own crashes first, then "Other programs' GPU crashes".
- **The driver's own messages around the crashes**: SHRED's Dec 2 lines (from an earlier boot)
  **should be** there.
- **Hardware and driver**: "Connection: PCIe Gen 5 x8, but the card supports x16 …"; "AMD integrated
  graphics, in the processor", and which card drives DP-1…DP-5.
- **This PC**: "NVIDIA GeForce RTX 5090".
- **What the game ran on**: two lines, "from CachyPlay and its launch options" and "Set by Steam
  itself"; no DXVK version taken from the Nov 25 log.
- **Fixes in place**: "The Proton chosen in Steam for this game (proton-cachyos-slr)".
- **Status**: the clean-runs line agrees ("confirmed by play time").
- New sections: **CachyPlay's settings for this game**, **Other ideas CachyPlay had**, **PC check**,
  **CachyPlay itself** (updates should list the beta.41 → beta.42 update after you update once more
  from beta.42).

## 6. Renders

1. Library at full width on DP-5. **Should see** the fins and orange line sharp across the banner.
2. Light theme: the orange in the banner, About and covers **should match** the light theme's
   buttons (deeper orange).
