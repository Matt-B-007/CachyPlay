# Using CachyPlay

CachyPlay watches your Steam games on CachyOS, works out why one crashes or stutters, suggests a
fix you can undo, and checks that the fix really works.

## Getting started

1. Install CachyPlay (the window offers it the first time) so Steam can always find it.
2. The first screen asks **Which game is giving you trouble?** Pick it and CachyPlay turns itself
   on for that game. If Steam is open, that waits and is made the moment Steam closes (CachyPlay
   can close Steam for you). For any other game, open it and turn on the **CachyPlay** switch.
3. Play the game from Steam as usual. CachyPlay checks every start.

## The game page

- **The status** under the game's name: *Runs fine*, *Not working*, *Testing a fix · 1 of 3*,
  *Works with a fix* or *Not using CachyPlay*. The same words are used in the game list. A green dot and *Playing now* show while the game is running.
- **The line under it** says what the game runs on ("GE-Proton11-12, Direct3D 12"), with the
  **engine tag** when CachyPlay recognises the engine from the game's files: *Unity 6*, *Unreal
  Engine*, *Godot 4.3*, *Slipspace*. Click it to see which graphics options that engine reads. For
  engines whose options aren't known, CachyPlay counts every spelling (`-dx12`, `-d3d12`,
  `-force-d3d12`) as the same.
- **Overview**: one card.
  - **The headline** says how it's going ("It crashed the last four times you played", "Two more clean
    runs and it's confirmed", "It works on Proton 10.0-4 by itself"), with what that's based on.
  - **The bars** are its last starts, oldest first: the taller, the longer it ran. Green had no crash,
    red crashed or had a problem, amber closed early. The dashed line is how long a clean run is, and
    empty bars are the clean runs still to go. Under each bar are its day and its Proton. Click a bar
    for that start's details in History.
  - **The next step** is under the bars, with at most one orange button: **Fix it** on a broken game.
    While a fix is tested, **Undo this change** is there, and **Why 28 min?** explains how long a clean
    run is.
  - **The links** lead to everything else: Check this game, Other fixes, Performance, All starts.
- **Fixes**: what CachyPlay suggests and what's in place, each with Undo.
  While one fix is being tested, the others wait: CachyPlay asks before adding a second one.
- **Setup**: the game's own settings, performance recording and display, backups, and under **Advanced** your own
  launch options to try without changing Steam's.
- **History**: every start, what changed since the last one, recordings, and a chart with fixes and
  updates marked in it.

## When a game crashes

CachyPlay reads the crash from the kernel log and the game's logs, and suggests the fix most likely
to help. **Fix it** applies it; you can undo it any time.

- **Undoing a fix** asks why: *It didn't help*, *It made things worse* (only if the game got worse
  than before, such as crashing sooner) or *Just testing*. A fix that was on when the game crashed
  stays crossed off for that game whatever you choose, so it isn't suggested again as new.
- **Changing more than one thing before a start** (a fix and another Proton, say): the status names
  both, and a crash rules out both.
- **Switching back to a Proton the game already crashed on** asks first.
- **When several Protons crash the same way**, the cause is likely below Proton. If you have
  another kernel installed with its NVIDIA module (the LTS kernel, usually), CachyPlay suggests
  booting it once for a test before anything bigger, such as going back to a snapshot.

Then play normally. A **clean run** is a start that runs long enough without a crash: longer than
the game used to last. After three clean runs, the fix is confirmed and the game shows *Works with
a fix* (two clean runs adding up to an hour confirm it too). When that happens, CachyPlay tells
you, in the window and on the desktop.

If a start only counts when something is true (for example the problem only happens online), say
so on the History tab.

### "How did it end?"

Some things no log can tell: a frozen picture often leaves nothing. So when a game closes and only you
can know how, a small window asks:

- **It ran fine**: the start counts. After a very short start it's **I closed it myself**, and the
  start is left out.
- **It froze or crashed**, then which: the picture froze, the screen stayed black, or it crashed. That
  start counts against the fix being tested.
- **It ran badly**, then how: stutter, graphics glitches or network lag.

It asks only while a fix is being tested, or for the first few starts after a crash. A game that works
isn't asked about each time. It never opens over a running game, and goes away if you start one.
**Ask me later** leaves the question on the game's page. CachyPlay has to be running for the window
(open, minimized or in the tray). To turn it off: Settings › General › **Ask how a game ended when it
closes**; then the question waits on the game's page.

Open any start in History to add **What did you see?** in your own words ("picture froze on match
load, sound kept going"). It shows next to that start in bug reports. If you change something
outside CachyPlay (removed a texture pack, changed a driver option, a BIOS setting), add it under
**Changed something yourself?** at the bottom of History: it shows in the list with CachyPlay's
own changes and in bug reports, so later starts are read with it in mind.

### Check this game

The first link on a game's Overview reads everything CachyPlay can find out, again: driver errors, the
last starts, heat, power and memory, the Proton, recent changes, Proton's log and this PC. It asks
what no log can tell, then says what it looks like, how sure it is and what to do next. **Save it as
a bug report** puts the same check in a file.

### When the picture freezes

If the picture stops and the sound keeps going, open CachyPlay (Alt+Tab, or another desktop) and
press **It's frozen: close it** on the game's page. It asks first, because unsaved progress is
lost, then ends the game and writes the freeze down. If you closed it another way, pick **The picture
froze, sound kept going** when CachyPlay asks how it ended. A freeze can leave nothing in any log, so in a game
that froze, only starts you say ran fine count as clean runs.

## When a game stutters

On the Setup tab, **Record next start** records the next time you play. Nothing shows on screen.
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

Besides the game's starts, crashes and fixes, it describes the graphics card and how its driver is
set up, the screens and desktop, what the game ran on (the exact Proton build, DXVK and VKD3D-Proton
versions, Steam's client build, and the settings the game actually received from CachyPlay and
Steam's launch options together), and the kernel's messages from 30 seconds before each crash to 30
seconds after. It also has a short part written for each place: NVIDIA, CachyOS, the game's
developer and CachyPlay on GitHub. After saving, **Copy the part for** copies one, ready to paste.
It also lists CachyPlay's settings for the game, every idea it had, the PC check, and CachyPlay's
own health and update history.
[PRIVACY.md](PRIVACY.md) lists what is read and what is hidden.

## Help a friend

Help › **Help a friend**. Pick a name for them and the game, and copy the message: it has a command
to run while they play, one to run right after it goes wrong, and four questions. Paste back what
it prints, or drop their CachyPlay bug report on the page. Write down each thing they try and how
it went: CachyPlay suggests one thing at a time and stops when it works.

What they send is only read as text, never run. PC names, network addresses and IDs aren't kept.
It all stays on your PC, under `~/.local/share/cachyplay/friends`, apart from your own games, and
**Delete this friend** removes it.

## Heroic and Lutris games

Games installed with Heroic (Epic, GOG, Amazon and games you added) and Lutris show in the game
list with a **Heroic** or **Lutris** tag, next to your Steam games.

- **Turning CachyPlay on** puts it in front of the game the way each launcher allows: Heroic's
  wrapper setting for the game, Lutris's command prefix
  (Configure → System options). Wrappers or a prefix you had stay, after CachyPlay. Nothing waits
  for Steam. In Heroic, open the game's settings once first, so Heroic writes them.
- **Starts and crashes** are recorded by CachyPlay itself (there's no Steam log for these games),
  with the Wine or Proton they ran on, so the status, crash matching, fixes and bug reports work as
  for Steam games.
- **Switching Proton**: for Heroic games, **Switch** sets it in Heroic's settings for the game, with
  Undo. For Lutris, the suggestion says where to pick it in Lutris.
- Start the game from its launcher as usual.

## Gamescope and upscaling

The game's Setup tab has **Gamescope and upscaling**:

- **Gamescope** runs the game in its own window. It can draw the game smaller (77%, 67% or 50% of
  your screen) and upscale it with FSR, NIS, sharp pixels or smooth scaling, cap the frame rate,
  turn on HDR, and go fullscreen. It needs `gamescope` (`sudo pacman -S --needed gamescope`); until
  it's installed the game starts without it, and the PC check says so.
- **Upscaling through Proton**: FSR for games without an upscaler of their own (set a lower
  resolution in the game, fullscreen; GE-Proton or proton-cachyos), the newest DLSS on NVIDIA, and
  FSR 4 on AMD Radeon RX 9000.

Each is used from the next start and can be turned off the same way. Start the game while
CachyPlay is on for it.

## Using a controller

Whenever a controller is connected, it moves around the whole window: the D-pad or left stick moves
to the nearest button in that direction, **A** chooses, **B** goes back or closes what's open. Inside
a dialog, a menu, Notices or Settings it stays there.

| Button | Does |
| --- | --- |
| A / B | Choose / back or close |
| X / Y | Library / report a problem |
| LB / RB | Previous / next game |
| LT / RT | Previous / next tab on a game |
| Start / Back | Settings / Notices |

Turn it off in Settings › Appearance. Big-screen mode there makes everything larger, for a TV (it takes effect when CachyPlay restarts).

## Save backups

The game's Setup tab lists **Save backups**: copies of the saves in the game's Windows files
(Documents, Saved Games, AppData; caches left out). CachyPlay makes one before resetting the game's
Windows files and before switching its Proton, and **Back up now** makes one any time. **Restore**
puts one back after backing up what's there now. The newest five per game are kept.

## Fix-file updates

Fix files can be updated between CachyPlay versions: with the daily update check, CachyPlay
downloads a newer signed fix pack from GitHub and checks its signature and checksum before using it.
An app update with newer fix files always wins over a downloaded pack. Settings › Updates shows
which fix files are in use.

## PC check

Settings › PC check looks for the things that most often stop games on Linux, with a command to
copy where something needs fixing. It also finds **old Proton logs in your home folder**
(`steam-<AppID>.log`, written when `PROTON_LOG=1` is in a game's launch options, and growing every
start), shows their size and date, and offers **Delete them**. It asks first, and only those log
files are deleted. CachyPlay's own detailed logs are kept in its own folder.

## Games that run their Linux version

Some games run their own Linux version, often inside Steam Linux Runtime 1.0, 2.0 or 3.0, instead of
the Windows version through Proton. CachyPlay tells them apart by the game's files and what Steam is
set to for the game. Reports say "Runs with: the game's Linux version", and Proton-only advice
(switching Proton, Proton logs, DXVK and vkd3d settings) isn't offered for them. Settings such as
Use the graphics card and OBS game capture work the same.

## Tray icon

Settings › General › tray shows CachyPlay's status in the system tray. It uses Plasma's own
tray (StatusNotifierItem), so nothing extra needs installing. If no tray is running, CachyPlay uses
desktop notifications instead. With the tray on, **Keep CachyPlay running in the tray when I close
the window** (off unless you turn it on) hides the window instead of quitting; click the tray icon
to bring it back, or use Quit (Ctrl+Q) to stop it.

## Notices

Messages about the whole app (changes waiting for Steam to close, driver crashes in several games,
a PC check problem, a new GE-Proton) are behind the **Notices** button in the header. The Library
page shows them in full.

Every notice has **Dismiss**. A dismissed notice stays hidden after CachyPlay restarts and comes
back by itself only when something new happens: a newer GE-Proton, another game crashing, another
change waiting. **Show dismissed notices** (at the bottom of Notices, and in Settings › General)
brings them all back.

## The game list

Your games are grouped on the left:

- **Needs you**: not working, or crashed.
- **Testing a fix**: a fix is in and CachyPlay is counting clean runs.
- **Working**: its last start ran fine, however long ago, with the day it last ran ("Runs fine ·
  Apr 9"). For games played before Steam's own log reaches back, CachyPlay uses Steam's record of
  when you last played and for how long.
- **Started, not sure yet**: only short starts so far (a few minutes in all).
- **Other games**: not played yet, newest installed first. Folded unless you open it.

## Changes that wait for Steam

Turning CachyPlay on or off, switching Proton (for a game not set to the CachyPlay compatibility
tool) and resetting Windows files can't be made while Steam is open, because Steam writes over
them when it closes. They wait, and a notice says how many are waiting:

- **Apply now (restarts Steam)** closes Steam, makes every waiting change in one go, and opens
  Steam again. It won't while a game is running (that would close the game), and asks first if
  Steam is downloading (downloads pause and carry on after Steam reopens).
- **Close Steam for me** just closes Steam; the changes are made as soon as it has.

## Undo everything

- Turn the CachyPlay switch off for a game: its launch options go back to how they were.
- Settings › Advanced › **Restore all games** does that for every game.
- Settings › About & uninstall › **Uninstall** restores every game, then removes CachyPlay.

See [PRIVACY.md](PRIVACY.md) for what CachyPlay reads and writes.

## Proton versions

- **Before the first start**: a game that hasn't shown which Proton works gets a suggestion on its
  Fixes tab, with how sure it is and why (fixes for the game inside GE-Proton or proton-cachyos, its
  anti-cheat, Direct3D 12, its launcher, old video files, similar games that ran well here). With no
  evidence it says so. Nothing changes until you press **Use …**.
- **Which one a game runs on**: CachyPlay doesn't switch a game's Proton by itself. A game stays on
  the Proton it last ran on until you switch it; **Undo** puts back the one it was on before.
- **Which one CachyPlay suggests**: the newest build of each kind you have, proton-cachyos first,
  then GE-Proton, then Proton Experimental. It never suggests one the game already crashed on.
- **A Proton that's gone**: if a game is set to a Proton that isn't installed any more, Notices says
  so, with a button to switch to the closest one you have.
- **New GE-Proton releases**: GE-Proton doesn't update itself. When it's installed, CachyPlay
  checks once a day (if the daily update check is on) and Notices says when a newer one is out.
  **Dismiss** hides that release until the next one. Games that work stay on their Proton. When
  you install it (with ProtonUp-Qt), the notice goes within a few seconds, without restarting
  CachyPlay.

**Valve's Proton 10.0 or 9.0:** Steam only offers the ones that are installed. In Steam's Library,
open the filter next to the search box, tick Tools, search for "Proton 10.0" and press Install.

**What other players found** (Fixes tab) is a short list that comes with CachyPlay, counted from
ProtonDB's public reports (Open Database License). Nothing is looked up online for it.

## Steam compatibility tool (experimental)

1. Settings › Compatibility tool › **Add CachyPlay to Steam's compatibility tools**.
2. Restart Steam once, so it lists CachyPlay.
3. In Steam, right-click a Windows game › Properties › Compatibility › tick "Force the use of a
   specific Steam Play compatibility tool" › pick **CachyPlay**. CachyPlay is now on for that
   game, without closing Steam.
4. From then on, CachyPlay picks the Proton: the newest proton-cachyos, GE-Proton or Proton
   Experimental that the game hasn't crashed on, until a fix switches it. Switching Proton happens
   at once, with Steam open: use **Switch** in CachyPlay, not Steam's Compatibility menu (picking
   another Proton there takes the game off CachyPlay).

For a game that isn't set to CachyPlay, a Proton suggestion also says how to set it up, so later
switches don't need a Steam restart.

To stop, pick a Proton for the game in Steam again, then turn the setting off. The setting can't
be turned off while games are still set to CachyPlay.
