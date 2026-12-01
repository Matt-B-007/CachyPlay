# Using CachyPlay

CachyPlay watches your Steam games on CachyOS, works out why one crashes or stutters, suggests a
fix you can undo, and checks that the fix really works.

## Getting started

1. Install CachyPlay (the window offers it the first time) so Steam can always find it.
2. Open a game in the list on the left and turn on the **CachyPlay** switch. Do this while Steam is
   closed; if Steam is open, the change waits and is made the moment Steam closes.
3. Play the game from Steam as usual. CachyPlay checks every start.

## The game page

- **The engine tag** next to the game's name, when CachyPlay recognises the engine from the
  game's files: *Unity 6*, *Unreal Engine*, *Godot 4.3*, *Slipspace*. Hover it to see which
  graphics options that engine reads. For engines whose options aren't known, CachyPlay counts
  every spelling (`-dx12`, `-d3d12`, `-force-d3d12`) as the same.
- **The status** next to the game's name: *Runs fine*, *Not working*, *Testing a fix*, *Works with
  a fix*. A green dot and *Playing now* show while the game is running.
- **The sentence under the name** says what to do now. The line under it says what the game runs
  on, for example "GE-Proton11-12, Direct3D 12".
- **The track** (for a game that has crashed) shows where it is on the way to working: Crashed,
  Tried a fix, Testing, Works with a fix.
- **Overview**:
  - **Stability**: what's happening now. While a fix is being tested, the bar fills as you play
    and shows how far this run is from counting.
  - **Performance**: how smoothly the game ran in its latest recording, or how to record one.
  - **Recent starts**: the last few starts, fixes and game updates.
- **Fixes**: what CachyPlay suggests and what's in place, each with Undo.
- **Settings**: try your own launch options without changing Steam's.
- **History**: every start, recordings, and the chart of recent starts.

## When a game crashes

CachyPlay reads the crash from the kernel log and the game's logs, and suggests the fix most likely
to help. **Fix it** applies it; you can undo it any time.

Then play normally. A **clean run** is a start that runs long enough without a crash: longer than
the game used to last. After three clean runs, the fix is confirmed and the game shows *Works with
a fix*.

If a start only counts when something is true (for example the problem only happens online), say
so on the History tab.

### "What happened?"

If a game closes within a minute right after a change, the game page asks what happened:

- **It crashed** or **The screen stayed black**: that start counts against the change.
- **I closed it myself**: that start is left out, so it doesn't count against anything.

## When a game stutters

On the Overview, **Record next start** records the next time you play. Nothing shows on screen.
Recording needs MangoHud (`sudo pacman -S mangohud`) and the CachyPlay switch on for that game.

After you quit, CachyPlay shows:

- one sentence about how it ran, then the frame rate and the slowest moments;
- the spikes it found, measured against the game's own usual frame, with loading screens left out;
- what they had in common, biggest first, and what to do:
  - **Shaders being built** (at the start or a new area): nothing to do, it fades over the next few
    starts.
  - **The GPU slowed down** (its clock dropped at each spike): usually heat. CachyPlay offers a
    frame-rate cap a little under what the game averages, which keeps the GPU cooler. Check the
    case airflow and the GPU fan curve too.
  - **Memory ran out**: close other programs, or lower texture quality.
  - **Something on a timer**: look for programs that wake up regularly.
- after a fix, the next recording is compared with the one before it.

To keep watching a game, turn on **Record every start** on its History tab. CachyPlay suggests
turning it off once the game runs smoothly.

If you said a start felt laggy but its frames were smooth, the lag was most likely your connection
or the game's server.

## Bug reports

**Report a problem** saves a zip file to your Desktop with what's needed to look into it, with
personal details taken out. Attach it wherever you ask for help: the game's Steam discussions, the
developer's Discord, or NVIDIA's Linux forum.

## Notices

Messages about the whole app (Steam is open, driver crashes in several games, a PC check problem)
are behind the **Notices** button in the header. The Library page shows them in full.

## Undo everything

- Turn the CachyPlay switch off for a game: its launch options go back to how they were.
- Settings › Advanced › **Restore all games** does that for every game.
- Settings › About & uninstall › **Uninstall** restores every game, then removes CachyPlay.

See [PRIVACY.md](PRIVACY.md) for what CachyPlay reads and writes.
