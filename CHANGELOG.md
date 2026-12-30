# Changelog

All notable changes are listed here. Versions follow [Semantic Versioning](https://semver.org/).

## [0.1.0-beta.68]

One card, one chart, one question.

### Added
- **The last starts as bars on Overview**: the taller, the longer it ran; green had no crash, red
  crashed. While a fix is tested, a dashed line shows how long a clean run is and empty bars show the
  runs still to go. Each bar has its day and Proton, and opens that start in History.
- **"How did it end?" when a game closes**, in a small window: three answers, then one follow-up only
  if something went wrong. It asks only while a fix is being tested or in the first few starts after a
  crash, never over a running game, and goes away when one starts. The same eight answers are saved as
  before. Turn it off in Settings › General and the question waits on the game's page.

### Changed
- **Overview is one card**: how it's going in a sentence, the bars, and the next step with at most one
  orange button. Everything else is a link under it. The bars replace the progress steps, Stability
  and Recent starts.
- **Moved, not removed**: performance recording is on Setup; the Proton to start on and Keep this fix
  in Steam are on Fixes; what changed since the last start is on History; Check this game is the first
  link on Overview.
- **A fix tried without a crash before it** (for stutter, say) is asked about too.
- The cover picture on a game's page is smaller, so the card fits without scrolling.
- Bug reports say whether the question is on.

### Security
- The library behind desktop notices and the tray icon (zbus) is updated to 6.10.0, which fixes
  RUSTSEC-2026-0740: one bad message could cut a program off from the desktop's message bus.

### Checks
- The window check looks for the parts each page must have (such as **Fix it** on a broken game), and
  also visits a broken game, a game being played and the new question.
- The practice games for the window check bring their own graphics add-on, so the broken one has its
  **Fix it** on every PC. (beta.67 wasn't released: its check needed one installed on the PC.)

## [0.1.0-beta.66]

Less on each page, in a better order.

### Changed
- **Test progress ("1 of 3") is in three places instead of five**: the game list, the line under the
  game's name, and Stability.
- **The notice that changes wait for Steam is on Library only.** The game it's about has it on its
  CachyPlay switch, and the top bar counts them on every page. **Close Steam for me** is in the Steam
  menu there; the notice keeps **Apply now (restarts Steam)**.
- **Setup starts with the game's own settings.** What needs knowledge of launch options is last, under
  **Advanced**: Try these settings, what CachyPlay changes, your tweaks and keeping them.
- **"Crashed" in the progress steps is red with "!"**, not a green tick, and grey once the game works.
- **"Something else"** shows the other answers right there instead of opening History.
- **A bug report starts with a summary** when the game isn't working ("Halo Infinite crashes after
  7–10 min"). It's selected, so typing replaces it.
- The user guide and README use the buttons' current names.

## [0.1.0-beta.65]

One clear next step while a fix is being tested.

### Changed
- **While a fix is being tested, nothing pushes the next one.** The Fixes tab starts with "Testing
  now: …" (it could name only the next fix), the other fixes' buttons are plain, and CachyPlay always
  asks before a second change goes on top. The detailed log for one start doesn't ask: it changes
  nothing in the game.
- **Fixes, Setup and History have a slim header**: the game's name, status and switch on one line.
  The cover, the next step, Check this game and the progress track are on Overview. While the game is
  being played, "It's frozen: close it" stays on every tab.
- **Check this game shows its answer first**, then the questions. Every "Look here" line has a link to
  where something can be done about it.

### Fixed
- **Try again** forgot that a fix hadn't helped even when you then chose not to apply it.

## [0.1.0-beta.64]

The same things in fewer places. Nothing CachyPlay does to games changed.

### Changed
- **Applied fixes are listed once, on the Fixes tab**, each now with its exact setting. Setup says how
  many there are and links there.
- **"Find the cause" is one line**: what's being tested and what to try next. The suggestions below
  it are the list, and what's ruled out keeps its own card.
- **The launch options to keep a game's settings are on its Setup tab only.** Settings lists the games
  with a link to each, and still saves a copy of them all to the Desktop.
- The note that an option you typed in Steam does nothing for this game moved from Settings to the
  fix it's about.

### Removed
- The testing checklists for beta.25 to beta.42, and outdated parts of `RELEASING.md`.

## [0.1.0-beta.63]

Repairs and polish.

### Fixed
- **Check this game** names everything the PC check found worth fixing, as the Library counts it. It
  only knew the most serious level, and could say "no problems" next to "1 to look at".
- **A game that crashed after its good run no longer counts as running fine**, in the text for the
  developer, the comparison and the suggestions.
- **Settings that only write logs or show numbers** (`PROTON_LOG=1`, `DXVK_HUD`) are no longer
  offered as "the settings another game runs with".
- **No other Proton is suggested while a change is being tested** (one change per start), or once the
  game works with a fix. CachyPlay lost track of the game having been played while a change was on.
- **A start that closed after a few seconds isn't a crash** until you say so or a log shows one.
  Every page now calls it "closed early".
- **A controller works in the Check this game window.**
- **Release notes on GitHub** show the version's own section of this file; betas got none.

### Changed
- **Things line up**: the Proton column in Recent starts, the rows of the table in Setup, and the text
  beside coloured labels. Times in 12-hour style get the room they need.
- **Times are written one way**: "2 h 20 min", "2 h", "7–10 min".
- **"How did it end?" has the same answers everywhere.**
- The Library says when its count of games with driver crashes leaves out ones that work again.
- The update window calls a release candidate a release candidate, and `RELEASING.md` explains them.

## [0.1.0-beta.62]

### Fixed
- **A bug report made without a screen no longer starts `kscreen-doctor` or `xrandr`.** They list the
  screens, so without one they can only fail, and kscreen-doctor may crash as plasmashell did. With a
  screen nothing changes.

### Checks
- Qt's `qmake6` no longer warns about the language in the system log during the checks. The library
  that builds the window clears every setting before running it, so the check now sets the language
  right at that step.

## [0.1.0-beta.61]

### Fixed
- **A bug report no longer starts Plasma's own programs.** It ran `plasmashell --version` and
  `kwin_wayland --version` to name their versions. Without a screen, as in the checks before an
  upload, plasmashell crashed each time and left a core dump. The versions now come from their
  packages (`pacman -Q`), asked once per run, and a test makes sure neither program is started.

## [0.1.0-beta.60]

Fixes only.

### Fixed
- **The newest recordings of the graphics card are kept.** CachyPlay keeps about 20, but deleted
  them by the game's number instead of by age, so Halo Infinite's newest could go first.
- **"Works on Proton … by itself"**:
  - A program in the launch options (`gamemoderun`, `mangohud`, `gamescope`) counts as something
    added. It was missed, so the note could say nothing was there.
  - When the game has crashed since, with a setting added or on another Proton, the note says so and
    names it, instead of only "Works".
  - Only starts on the same build count, for Protons that update in place (Proton Experimental,
    proton-cachyos).
  - No other fix or Proton switch is suggested while it holds, not only other players' settings. A
    crash, stutter or glitch brings the suggestions back.
  - **Check this game** says it too.
- **Help a friend**: what you typed for one friend is cleared when you open another, and after a
  test is saved.

### Checks
- **The button check presses only buttons.** It also pressed a mouse area inside Plasma's own scroll
  bar, which isn't a button, and failed on a PC with Plasma's look. It still finds the dead buttons
  of beta.58.

## [0.1.0-beta.59]

Built from helping someone else with the same Halo Infinite freeze.

### Added
- **Check this game**: one button on every game's page. It reads everything again (driver errors,
  starts, heat, power and memory, the Proton, what changed, Proton's log, this PC), asks only what
  no log can tell (how the last start ended, online or offline, the settings inside the game), and
  gives one answer with how sure it is and the next step. It says what's missing, and the same
  check can be saved as a bug report. Checking changes nothing in the game or on the PC.
- **Help a friend** (Help menu, or Ctrl+K). They don't need CachyPlay: copy a message with one
  command that leaves out their PC's name, network addresses and card ID, paste back what it
  prints, or open their CachyPlay bug report. CachyPlay explains it, says what's missing, picks one
  next thing to try, writes the reply, remembers every test, and compares it with your own game.
  What they send is only read, never run; it stays on your PC, apart from your games, and is
  deleted with one button.
- **The game's own settings** (Setup tab): write down what CachyPlay can't see ("async compute off,
  max frame rate 240"). Each start from then on carries it, in History and in bug reports.
- **"3 things changed since the last start"**: a driver or kernel update, another Proton or build,
  fixes, a game update and your own changes, when two or more came at once in a game with trouble.
  History marks it between two starts that went differently.
- **"Works on Proton 10.0-4 by itself"**: once a game has run well twice, or for an hour, with
  nothing in its launch options and no fixes, its page says so, names launch options it ran well
  without, and stops suggesting other players' settings. **Copy to share** gives one line for a
  friend or ProtonDB. The bug report and Help a friend say it too.
- **Heat, power and memory in plain words** for each recorded start: "look fine, so they probably
  weren't the cause", or what to do when the card got hot or its memory was full.
- **The card is recorded with CachyPlay off for a game too**, while CachyPlay's window or tray icon
  is open, and recordings now include graphics memory.
- **A last resort for hangs in Direct3D 12 games**, marked as a long shot: `VKD3D_CONFIG=single_queue`.

### Changed
- **The Xid 109 advice isn't only for RTX 50 cards.** Other NVIDIA cards get their own, after the
  Proton suggestions.

### Fixed
- **Buttons that didn't react to a click**, "Back to games" among them. The outline the tour draws
  stayed over the window, invisible, when no tour was running, and could take a click meant for a
  button with a hint or the one clicked right after it. Tabs, the game list and Settings were
  affected too, now and then. Esc and the keyboard always worked.
- **Uninstalling with "Also delete my settings and logs"** now also deletes your answers about
  starts and the friends you helped. Your answers were left behind before.

### Checks
- **The window check now presses every button in sight with a real mouse press** (let go outside it,
  so nothing is clicked) and fails when one doesn't take it. With the tour's outline put back it
  finds the dead buttons; with the fix, all of them take it.
- **The window check now looks at dialogs and popups too.** It meant to before, but Qt 6 doesn't
  offer them the way it asked, so it silently skipped them. All of them pass.

## [0.1.0-beta.58]

Built from what the Halo Infinite freezes showed: CachyPlay sees more of what goes wrong, tries
Protons in a better order, and says what it doesn't know.

### Fixed
- **Crashes are saved even when CachyPlay is off for the game.** Since beta.50 they were only
  written down after starts through CachyPlay, and the kernel's log forgets after two restarts.
- **A crash notice for every graphics driver crash**, however the game exited (Halo exited
  "normally"), with CachyPlay on or off for the game while its window or tray is running, and for
  games started through CachyPlay even when it isn't.
- **"Ran fine" is no longer said when nobody knows.** In a game that froze lately, a start you
  didn't answer for reads "Ended after 50 min, cause unknown", isn't counted as a clean run and
  can't confirm a fix. In a game with recent crashes it reads "No crash seen".

### Added: freezes
- **"Picture froze, sound kept going"** as an answer to What happened?. It counts as a crash.
- **CachyPlay asks how longer starts ended** for a game with recent trouble, not only short ones.
- **"It's frozen: close it"** on a running Steam game's page: asks first, ends the game, and writes
  down that it froze.

### Added: Proton
- **Valve's own Protons (11.0, 10.0, 9.0, …)** are seen with their exact version, can be switched
  to, and when one is missing CachyPlay says how to install it from Steam.
- **A different Proton generation comes before a third version of the same one**, and before
  "Proton probably isn't the cause". Once the game runs well on one, no switch is suggested.
- **What other players found**, on the Fixes tab: a short list for 129 games counted from
  ProtonDB's public reports, with how many and when. It ships with CachyPlay; nothing is looked up
  online, and what happens on your PC counts for more. For Halo Infinite it puts Proton 10.0 ahead
  of a newer GE-Proton.
- **One-click, marked as a long shot: turn off NVIDIA's generated commands**, and settings other
  players use for the same game. All can be undone.
- **Set now, ran last, exact build**: "Set to: Proton 10.0-4 · Last start: proton-cachyos-slr
  (11.0-20261015)". History names the build of each start and shows Proton updates between them.
  Builds are known from when each Proton arrived on this PC onward.
- **The RTX 50 advice is dated**, names the drivers it was checked against and yours, and says so
  once it's four months old.

### Added: bug reports
- **Protons: set, ran on and tried**: how the game did on each exact build, and which generations
  were never tried.
- **What other players found**, with where each stands on this PC.
- **What CachyPlay couldn't check**: the gaps, so silence isn't read as "fine".
- Every installed Proton is listed with its build.

### Changed (screens)
- A game's page: the header no longer repeats the next step while the card below it shows it, and
  its "Turn on CachyPlay" button is gone (the switch next to it does that).
- What's ruled out and the comparison with other games moved to the Fixes tab. "Up next" is gone:
  the Fixes tab lists the same suggestions in the same order, and **Everything to try** opens it.
- Setup is grouped under three headings: This game's settings, Recording and display, Files and
  backups. "Delete old copies" is red.
- Settings: PC check and everything after it are under **More settings**.
- Notices: what stops games comes first, news last. A change waiting for the open game isn't also a
  banner; its switch card has the same button.
- A search says how many games it hides, with **Show all**.
- The tour's third step points at the game's status line when there's no "what happened" card.
- The "made for CachyOS" screen has an **Uninstall** button (it asks first).

### Changed (libraries)
- **The tray icon and crash notices use zbus 6.9 and ksni 0.4.** zbus before 6.9 has a problem
  published on 26 December (RUSTSEC-2026-0724: another program on the PC could cut CachyPlay off
  from the desktop's message bus). It also needs 25 fewer libraries.

### Checks
- `scripts/check.sh` runs the tests two more ways: as on a CachyOS PC in the US (Pacific time,
  proton-cachyos installed for the whole PC, a bare environment), and, where faketime is
  installed (GitHub), with the date five months ahead.
- The demo games include one that freezes; the window check opens it, its fixes, a running game and
  the question before closing it.

## [0.1.0-beta.57]

A fix for tests only; the app is the same as beta.56.

### Fixed (tests)
- **Two end-to-end tests failed in the check's second time zone on a PC set to Pacific time.**
  Since beta.55 they place their crash data "yesterday", worked out in the test's time zone (Tokyo
  in that run), but the programs they start had their environment cleared, `TZ` included, and ran
  in the PC's own time zone, where part of "yesterday" in Tokyo was still to come. The programs now
  get the test's time zone. Checked with the PC on Pacific time and the tests in Tokyo, UTC+14 and
  UTC-11.

## [0.1.0-beta.56]

A fix for tests only; the app is the same as beta.55.

### Fixed (tests)
- **Two sets of test data aged out with the calendar.** The Nov 23 and Nov 24 crash data in the
  advice tests left out the time they are read at, so the advice used today's date: from 24
  December the Nov 24 crashes were over 30 days old and the summary test saw a game that runs
  fine. Both now carry their own time, as the Nov 27 data already did, and pass on any date
  (checked with the clock moved to 2027).

## [0.1.0-beta.55]

Two parts, checked separately: first a tidy-up and three fixes that change nothing you see, then
the visible changes.

### Changed (tidy-up and fixes: nothing you see changes)
- **Unused code removed:** `heroic_running`, Words `minSec`, and the window commands `quit_app`
  and `desktop_theme` (with the desktop-theme reader only they used). Nothing called them; Ctrl+Q
  and the theme work as before.
- **Qt's warnings go to CachyPlay's log** (and so into bug reports): QML errors, binding loops,
  images that didn't load, each different one once per run, at most 500. They still go to the
  terminal as before.
- **README:** the launch wrapper starts instantly because it doesn't load Qt (it said WebKit).
- **The old testing checklists** (beta.25 to beta.42) moved to `docs/testing/archive/`.
- **`assets/renders/__pycache__`** deleted, and ignored from now on.
- **proton-cachyos updates are noticed.** The window's watcher now also watches
  `/usr/share/steam/compatibilitytools.d`, where CachyOS's proton-cachyos package installs, and a
  Proton updated in place (same folder name) counts as a change for the Proton suggestion.
- **A game's first start on CachyPlay's compatibility tool is quick.** Only the Proton to start
  on is worked out before the game launches (no kernel log, no recordings); the rest happens in the
  background after it closes.
- **One background step at a time.** When two games close close together, the second
  after-start step waits for the first instead of writing the same files at once.

### Changed
- **CachyPlay runs only on CachyOS** (`ID=cachyos` in `/etc/os-release`). On any other system,
  Arch-based ones included: `install.sh` stops and installs nothing; the window is one screen
  saying CachyPlay is made for CachyOS (and how to uninstall), and loads nothing else; the command
  line answers only `--help`, `--version`, `uninstall` and the quick self-test. A game whose launch
  options still go through CachyPlay always starts, exactly as Steam asked, and CachyPlay writes
  nothing.
- **A newer GE-Proton comes first.** When a game crashed on an older GE-Proton and a newer one is
  installed, "Try GE-Proton N (newer than the GE-Proton it crashed on)" is the first suggestion,
  with why. The notice when a new GE-Proton is out (once a day, with the update check; install it
  with ProtonUp-Qt) was already there and is unchanged. Games that run fine are never moved.
- **For a game that needs fixing, the brief with "Fix it" comes first** on its Overview, before
  the questions and heads-up cards. Every game's status and next step stay where they were, in the
  line under its title. The rest of the tab is unchanged.

### Fixed (tests and checks)
- **Three end-to-end tests aged out.** Their crash data was dated 23 November 2026 and CachyPlay
  looks back 30 days, so from 23 December they found no crashes. They now use the same data moved
  to yesterday.
- The checks tell the programs they start that this is CachyOS (`CACHYPLAY_TEST_OS_RELEASE`, a file
  they write in `target/`), and the window check also opens the "made for CachyOS" screen.

## [0.1.0-beta.54]

A fix for GitHub's build only; the app is the same as beta.53.

### Fixed (checks)
- **GitHub's Ubuntu build couldn't find shellcheck.** Beta.51 had the workflow name the
  shellcheck it installed as `~/.local/bin/shellcheck`, but GitHub's runners tell pipx to install
  into `/opt/pipx_bin` (`PIPX_BIN_DIR`). The workflow now uses pipx's own setting, and its install
  step stops at once if shellcheck isn't where it says. If the named shellcheck is missing, the
  check now says so instead of suggesting a package to install.

## [0.1.0-beta.53]

A fix for a test only; the app is the same as beta.52.

### Fixed (tests)
- **"Opening a game page writes nothing"** expected GE-Proton to be the suggested Proton. On
  CachyOS, proton-cachyos is also installed for the whole PC (`/usr/share/steam/compatibilitytools.d`)
  and is rightly suggested first, so the test failed there. It now checks that the page suggests a
  Proton, that reading the page writes nothing, and that settling keeps that same Proton.

## [0.1.0-beta.52]

### Fixed
- **A game's close is no longer held up by CachyPlay.** Beta.50 wrote down what a start showed
  (fixes that failed, crashes, the first-pick Proton, recording summaries) inside the launch
  helper after the game closed, which could take seconds (summarising long performance
  recordings, reading the kernel log) while Steam waited, and broke the check that CachyPlay adds
  under a quarter second per start. The launch helper now starts that in a background process and
  returns at once.

## [0.1.0-beta.51]

A fix for the checks only; the app is the same as beta.50.

### Changed (checks)
- **The shellcheck version is required only for the shellcheck GitHub's workflow installed.** The
  check used to require shellcheck 0.11.0 whenever `CI` was set, so a runner that sets `CI` but
  skips the workflow's install step (StowLock, with shellcheck 0.12.0) failed before looking at a
  script. The workflow now names the shellcheck it installed (`SHELLCHECK`), the check uses exactly
  that one and requires its version; anywhere else the shellcheck on PATH is used and another
  version is a note, as on a PC.

## [0.1.0-beta.50]

Two parts, built and checked separately: first a tidy-up of the code that changes nothing you
see, then the behaviour changes.

### Changed (code only: nothing you see changes)
- **The bug report builder** is split into one function per section, in its own file
  (`report/sections.rs`). Reports made before and after the split are identical apart from times.
- **The updater** (`update.rs`) is split into settings, releases, checking, installing and
  rollback, one file each.
- **The window's shared logic** moved out of `App.qml` into `Facts.qml` (what's known about each
  game) and `Notices.qml` (the banners). A new test fails on any `App.`, `Facts.`, `Notices.`,
  `Words.`, `Colors.` or `Pad.` name that doesn't exist.
- **The demo games are made by Rust** (`cargo run -p cachyplay --example make-demo -- <folder>`),
  not Python: the checks no longer need Python. The demo is the same as before. Covers use Steam's
  newer folder layout (`librarycache/<AppID>/`), which CachyPlay already reads.
- `cpp/app.cpp` stays in C++: cxx-qt-lib 0.10 has no `QApplication`, `QPalette`, `QQuickStyle`
  or `QIcon::fromTheme`, and the window needs all four (Breeze's desktop style and the colour
  scheme).
- serde_json 1.0.157 (three advisories from Dec 6 apply to 1.0.154) and serde 1.0.230 (1.0.229
  was withdrawn).

### Changed
- **Opening a game's page writes nothing.** Remembering a fix that failed, the Proton a game set
  to CachyPlay starts on first, graphics driver crashes kept past two restarts and the summaries
  of performance recordings used to be written while a page was read. They're now written where
  something changes: after a start, before a fix is applied or undone, the first time a game
  starts on CachyPlay's tool, and when a Proton is installed or removed. A test reads a game's page
  data and checks that no file changed.
- **The Proton suggestion looks through a game's folder once per update.** The files it reads
  (Direct3D 12, the EA app, Ubisoft Connect, old video) and the engines of similar games are kept
  until the game's build changes; the suggestion is worked out again only when the game, the
  Protons installed, the ones it crashed on or ProtonDB's rating change.
- **The watcher reads the waiting-changes file only when it changed.** It was already read only
  after a change, but a missing file (the usual case) was tried every quarter second.
- **The crash notice comes with the tray icon on or off** (it used to come only with the tray
  off). It names the game, says what happened and the next step, as the game's page does, and
  "Open the game" (or clicking it) opens that game's page. The tray icon still turns red.
- **"Apply now (restarts Steam)" on the CachyPlay switch** while "Turns on/off when Steam closes"
  waits, the same as in the Steam menu (which keeps its button), with the same questions first.
- At the window's narrowest, the version number next to "CachyPlay" in the top bar is left out,
  so Steam's state and the buttons fit while changes wait. Settings › About still shows it.

### Fixed
- **"Cancel the waiting change"** on the CachyPlay switch wraps instead of running past the card
  with large text.

### Changed (checks)
- The window check also opens a game whose change waits for Steam to close, so the switch card's
  "Apply now" and the top bar in that state are checked at every width and both text sizes. The
  demo's Stardew Valley has "Turn CachyPlay on" waiting, with Steam open.

## [0.1.0-beta.49]

### Fixed
- **"Recent starts" rows** no longer hold a fixed-width column for the details, which pushed the card
  past the page with large text; the details share the row and wrap.
- **The game list's group names** ("Started, not sure yet") shorten with "…" if they don't fit the
  list's fixed width.

### Changed (checks)
- **GitHub's Arch build installs Noto Sans, Plasma's font, before the window check.** Without a
  proper font its container fell back to an unusually wide one, so the check judged layouts in
  letters no Plasma desktop uses, and the 1.5× pass enlarged that further. It now tests the font
  Plasma users have; the 1.5× pass still tests bigger text.

## [0.1.0-beta.48]

The last two findings from GitHub's Arch font; nothing else changes.

### Fixed
- **History's chart**: the last day's label could still run past the chart in a wider font. The
  room for it is measured in the labels' own font, and a label is never drawn past the chart's
  edge (it shortens with "…" instead).
- **Search (Ctrl+K)**: the kind at the start of each result ("Settings") had a fixed width it
  could outgrow; it's now as wide as the longest kind in the font in use.

## [0.1.0-beta.47]

What the layout check found with GitHub's Arch font (wide letters, short lines); nothing else changes.

### Fixed
- **Binding loops on the game page and Library.** A scrolling page's natural width is its content
  width plus padding, and its content width is its own width, so a layout that sized the page by
  its natural width depended on itself. The pages, and the space that holds them, now have a fixed
  natural width and fill the space they're given.
- **History's chart**: its key and "Click a bar…" are one wrapping line (a flowing row of pieces
  could end up past the card's edge), and the chart leaves room for the last day's label, which is
  wider than a bar in a wide font.
- **Headings that share a row** ("Recent starts" beside "All starts in History") wrap instead of
  running into what's beside them.
- **The performance card's icon lines** are at least as tall as their icon (a small font's line
  can be shorter than the icon).
- The coloured squares in the start strip's and chart's keys are solid colours (see-through ones
  may not show in text).

## [0.1.0-beta.46]

One card the larger-text check found; nothing else changes.

### Fixed
- **"Which Proton to start on" was wider than the page with larger text.** With Breeze at 1.5× text
  its "Use …" button asked for over 600 px, and a button in a row is held at the width it asks
  for, so the whole card was pushed past the page. The button and its note now sit in a flowing row
  where the button is never wider than the card (the note goes below it when there's no room).

### Changed (checks)
- When the layout check names a control, it now says how wide it asked to be and where that came
  from (the style's frame or its content), so a summary shows why something is too wide.

## [0.1.0-beta.45]

What the layout check found on GitHub's Arch build (real Kirigami and Breeze, with a wide font),
fixed at the root; and the check's larger-text pass made to work.

### Fixed
- **Text that couldn't wrap or shorten pushed things over each other** with wider fonts:
  - the "only online starts count" check box (and the report and uninstall check boxes) now wrap
    their words; a check box that can't wrap held the whole History card wider than the window;
  - the time at the start of each row is as wide as the longest time in the font in use, instead of
    a fixed width;
  - status chips shorten with "…" (full words in a tooltip) instead of spilling out;
  - "Changed something yourself?" wraps.
- **Cards came out too short and ran into what's below** (the SHRED A BILLION overlap). Qt's
  layouts don't follow wrapping text: a card's width came from its unwrapped words, and wrapping
  then changed its height after the layout was done, so the layout went round in circles, gave up
  and left stale sizes. Cards and flowing rows now take their width from where they're placed; the
  start strip, its key and the Library's "Testing a fix" cards are placed directly instead of in
  nested layouts; and grids pick their column count from the space around them. This also clears
  the "Binding loop" and "Polish loop" warnings in the Library and on game pages.
- The "This PC" cards on the Library share the row evenly and give each line up to two lines.

### Changed (checks)
- The larger-text pass of the window check never enlarged anything: the offscreen display it uses
  ignores `QT_FONT_DPI`. The window now enlarges its own text when `CACHYPLAY_TEXT_SCALE` is set, and
  `check.sh` uses that.

## [0.1.0-beta.44]

The layout check, made to say what it found and to test only sizes the window can really have; and
the one real problem it found.

### Fixed
- **The layout check's findings never showed in StowLock.** StowLock keeps only the first line of a
  failure, and the problems were on the lines after it. They're now on that one line (each different
  problem once, with the pages it's on), and the whole log is kept in
  `target/window-check-normal-text.log` (or `…-text-1-5x-larger.log`).
- **It tested a width the window can't have.** The narrow pass used a fixed 900 px, below the
  window's own minimum at larger text. It now uses the window's minimum width.
- **At the window's narrowest, the game header squeezed the name and status** into about 90 px
  between the cover and the On/Off card, so the status chip didn't fit. In a narrow window the
  On/Off card now sits under the name instead of beside it.

## [0.1.0-beta.43]

A fix for the layout check added in beta.42; nothing else changes.

### Fixed
- **The layout check failed on a real Plasma PC without saying why.** Two causes: Arch's Qt sends
  messages to the system journal when they aren't going to a terminal, so the check's list of
  problems never reached its log (`check.sh` now sets `QT_FORCE_STDERR_LOGGING=1`, and says where to
  look if it's ever empty); and the check judged the insides of buttons, check boxes and fields,
  where Breeze draws frames and focus rings a little outside the control on purpose. It now looks
  at a control's content, not its background, and still catches overlaps inside pages and cards.

## [0.1.0-beta.42]

Fixes found in beta.41's bug reports, a check that catches layout problems, Proton suggestions
before a game's first start, and sharper renders.

### Fixed
- **CachyPlay didn't reopen after an update** (or after Undo update). The old copy restarted
  "itself", but after the update swapped the program file Linux names that "…(deleted)", which
  doesn't exist. It now starts the program at its real path, and if that ever fails it says so in
  the log and a desktop notice instead of just closing. (beta.41 still has this bug, so updating
  from beta.41 to beta.42 won't reopen by itself; from beta.42 on it does.)
- **A fix could come off with no line in History.** Fixes put on by older versions had no record of
  going on, so removing them left no trace. Now every removal is recorded, with the time it went on.
- **One fix showed under two names** ("NVIDIA raw access chains off" in older starts, "New NVIDIA
  graphics feature off" in newer ones). Old records are shown with today's name. Applying a fix
  that's already on no longer shows a second "Turned on".
- **"Tried and undone" showed why a fix was suggested instead of what happened**, and your own
  "made things worse" couldn't replace it. It now saves the outcome (when it crashed with the fix
  on), your answer always wins, and old records are repaired when read.
- **Filled orange buttons with an icon were narrower than their label**, so the words ran past
  the edges. The layout check below found it.
- **The game page didn't fit a narrow window**: the line under the game's name couldn't wrap, which
  held the page wider than the window. The labels under the clean-runs bar now sit under their own
  part, and the key under the start boxes can't run into what's below it.
- **Faint text.** The quieter grey was Plasma's "disabled" colour (2.3–3.7:1); it's now the text
  colour slightly see-through (5.3:1 or more). Green, red and link blue use CachyPlay's own darker
  shades where Breeze's are too light for small text, and dark ink goes on the red button in a dark
  theme.
- A start that crashed within seconds didn't say which graphics card it ran on (the check waited 20
  seconds); it now looks after 3 seconds.

### Changed
- **Bug reports** now:
  - list this game's crashes first and other programs' after, under their own heading;
  - show the kernel's messages around crashes from earlier boots too (read from the journal for the
    minute around each one);
  - say plainly when the graphics card runs on fewer PCIe lanes than it supports, and what that
    usually means (the idle-speed note is only for the speed);
  - name the card model under "This PC", and integrated graphics as such, with which card drives
    which screens;
  - split "What the game received" into what Steam sets for every game and what comes from
    CachyPlay and your launch options;
  - say "not reported" for a screen's missing variable-refresh or HDR setting;
  - give DXVK/VKD3D versions only from a Proton log of the latest start;
  - name the driver and kernel updates before the crashes instead of suggesting a `grep`;
  - say "The Proton chosen in Steam" when that's the fix, and agree with a status confirmed by
    play time;
  - use the current name "Capture the details of the next crash" in the Proton-log note.

### Added
- **Which Proton to start on, before the first start.** A game that hasn't shown which Proton works
  gets a suggestion on its Overview, with how sure it is and why: fixes written for the game inside
  GE-Proton or proton-cachyos (umu-protonfixes), its anti-cheat, Direct3D 12, the EA app or Ubisoft
  Connect, old Windows Media video, a Linux version, similar games that ran well on this PC, and
  ProtonDB's rating if that's on. With no evidence it says so and names the usual first choice.
  Nothing changes until you press "Use …". Games set to CachyPlay in Steam start on it.
- **Bug reports cover everything CachyPlay does**: a "CachyPlay's settings for this game" section
  (launch options, Gamescope, OBS capture, recording, online-only, save backups, kept prefixes, the
  Proton choice and what Undo goes back to, changes waiting for Steam, Vulkan add-ons, anti-cheat,
  similar games, frame-time recordings), every idea CachyPlay had (not only those in place), the PC
  check, and "CachyPlay itself" (fix files, self-test, its own crash traces, update and rollback
  history). A test fails if the game page gets anything the report doesn't cover.
- **A layout check.** The window walk-through (StowLock's `check.sh`) now looks at every page at
  three window widths, with normal and 1.5× text, for parts that overlap, spill out of their row or
  card, or text drawn past its box, and fails naming the page and item.
- **Renders made for where they're shown**: a Library banner for its wide strip (3200×400), and the
  About banner and empty-Library picture at twice the size, each loaded at the size it's shown times
  the screen's scale. The light set uses the light theme's orange. The scripts read the orange from
  Colors.qml and record what they used; a test fails if the colours change and the images don't.
  `render.sh` stops with Blender's log when a scene fails, and uses `magick`.

## [0.1.0-beta.41]

Fixes from testing beta.40 on a real PC, and much more detailed bug reports that still keep personal
details out.

### Changed
- **A game no longer switches Proton by itself.** It stays on the Proton it last ran on until you
  switch it, and **Undo** after a switch puts back the Proton it was on before (beta.35 moved a game
  off a Proton it crashed on without asking). History now says when a start ran on a different
  Proton or kernel than the one before.
- **Whether CachyPlay is on is plain to see.** The game page shows a large On or Off. Games run
  through Steam's Compatibility menu say so instead of showing a switch that does nothing, and a
  change waiting for Steam says "Turns on/off when Steam closes".
- **Main buttons are filled orange**, and the selected game in the list has a tinted background and
  an orange bar, so its name stays easy to read.
- **"Capture the details of the next crash"** turns on Proton's log and VKD3D-Proton's crash
  breadcrumbs for the next start only, and is offered again when the last log is older than the
  latest crash.
- **Settings that hold lists are merged**, not replaced: a fix adding to `VKD3D_CONFIG` keeps what
  Steam's launch options already put there (also `DXVK_CONFIG`, `VKD3D_DISABLE_EXTENSIONS`,
  `VK_LOADER_LAYERS_DISABLE` and `PROTON_ENABLE_WAYLAND_EXTENSIONS`).
- Crash wording says when the crash came ("graphics crash after 7 min; the game closed afterwards")
  instead of only the running time and exit code, and the shader pre-compiler no longer counts as
  another crashing program.

### Added
- **Detailed bug reports.** A report now also has: the graphics card (model and generation, VBIOS,
  video memory, power limit, clocks, PCIe link), the driver (open or proprietary module, GSP
  firmware, the module and DRM options that matter, the graphics-related kernel boot options),
  other graphics cards, CPU and memory, whether LACT or nvidia-settings have clock changes saved;
  the screens (resolution, refresh rate, variable refresh, HDR, which is the main one) and Plasma
  and KWin versions; the exact Proton build, DXVK and VKD3D-Proton versions, Steam's client build,
  the kernel each start ran on and the combined settings the game actually received; and the
  kernel's messages from 30 s before to 30 s after each crash, naming PCIe errors, the memory
  killer, machine checks or thermal throttling when they happen at the same moment.
- **A part of the report for each place it goes**: NVIDIA, CachyOS, the game's developer and GitHub,
  each with what that place asks for. The NVIDIA and Steam buttons copy the matching part.
- **Report choices**: include other games' names (otherwise "another game (1)"; games with the same
  crash keep their names), include monitor model names, include the game's Proton log.
- **More hidden in reports**: the machine ID, NVIDIA's per-card ID, any UUID (disks, partitions),
  serial numbers, and the computer name in kernel lines, besides what was hidden before.
- **What did you see?** for each start in History, in your own words, shown in bug reports.
- **Changed something yourself?** at the bottom of History, for changes made outside CachyPlay;
  they show in History and in bug reports.
- **RTX 50-series cards hanging with NVIDIA Xid 109** get a suggestion that names it as a known
  driver bug: test with fewer or slower screens, and report it to NVIDIA with
  `nvidia-bug-report.sh`. The other-kernel test now says it loads the same NVIDIA driver, so it
  tests the kernel only.
- **Keep CachyPlay running in the tray when I close the window** (Settings, off unless you turn it
  on; needs the tray). The first time, a notice says where it went.

### Fixed
- Gamescope options lost their selection after a click.
- Ctrl+Q was defined twice, so it did nothing.
- ↑ and ↓ in the game list stopped at the end of a group instead of moving to the next one.
- Pages were rebuilt on every change, losing scroll position and focus; they now update in place.
- The "Update available" pill stayed after updating.
- A second question asked while one was open was never answered; questions now wait their turn.
- Cover art that wasn't found was never looked for again until restart.
- Clicking the tray icon didn't bring the window to the front on Wayland.
- Switching from Dark or Light back to System didn't restore the desktop's colour scheme.
- A fresh shader cache wasn't marked as tried.

## [0.1.0-beta.40]

A fix for the window check added in beta.39; nothing else changes.

### Fixed
- **The window check failed on a PC with Plasma's real Kirigami.** The All / Working / CachyPlay on
  filters on Library were tabs without a tab bar, which Plasma's tab style doesn't expect; they're
  now in a tab bar (they look and work the same).
- **The window check is more dependable and says what went wrong.** It finishes by the window's
  exit code rather than by finding a line in its output (which a PC's Qt logging settings could
  hide), shows Qt's warnings whatever those settings are, and puts any QML errors in its failure
  message, so a summary that keeps only the last lines still shows them.

## [0.1.0-beta.39]

The desktop app is rebuilt on Qt and KDE's Kirigami. The core, the launch wrapper, the command-line
tool and the fix files (still TOML) are unchanged; only the window is new.

### Changed
- **A Qt/Kirigami window replaces the Tauri one.** It looks and behaves like the rest of Plasma
  (Breeze controls, fonts, icons and colour scheme, including the desktop's light or dark setting),
  with CachyPlay's orange accent on switches, selections, focus rings and main buttons. Every screen
  is there as before: the game list and Library, each game's Overview, Fixes, Setup and History,
  Notices, Settings, bug reports, updates, the tour, Ctrl+K search, keyboard shortcuts and
  controller navigation. The Tauri window is gone in this beta. The program is still
  `cachyplay-gui`, and it talks to the core through a small Rust–Qt bridge (cxx-qt) that runs the
  same commands as before.
- **Transparent logo.** The black rounded square behind the shield is gone, in the top bar, the app
  menu and the taskbar, and the shield is drawn larger in the space it left.
- **The tray icon uses Plasma's own tray** (StatusNotifierItem), so libayatana-appindicator is no
  longer needed and the "tray library missing" note in Settings is gone.
- **Controllers are read directly** (Qt has no gamepad support), the same buttons as before.
- **Big-screen mode** takes effect when CachyPlay restarts (Settings offers to restart).
- **Light/Dark in Settings › Appearance** switches to Breeze Light or Breeze Dark for CachyPlay's
  window; System follows Plasma.
- Packages: the window needs `qt6-declarative`, `kirigami`, `qqc2-desktop-style` and `qt6-svg`
  (Plasma has them) instead of WebKitGTK. The installer offers to install any that are missing.

### Added
- **Blender-rendered artwork**: six covers (dark and light) for games without cover art, each game
  always getting the same one; a banner behind the Library heading; a picture for an empty library;
  and a strip in About. The scenes are in `assets/renders/` (`sh assets/renders/render.sh` renders
  them again); the pictures are built into the app.
- **A window check** in `scripts/check.sh`: where Kirigami is installed (your PC, the Arch CI job),
  it opens the window with the demo games, goes through every page and dialog, and fails on any QML
  error. `cachyplay-gui --check-window` runs it by hand.

## [0.1.0-beta.38]

Everything the roadmap planned for 1.0, in one beta so it can all be tested before a 1.0 release.

### Added
- **Heroic and Lutris games**, next to Steam's, with a Heroic or Lutris tag. CachyPlay finds Epic,
  GOG, Amazon and added games in Heroic (including the Flatpak) and games in Lutris, turns on
  through Heroic's wrapper setting or Lutris's command prefix (keeping any you had), records their
  starts and the Wine or Proton they ran on, matches GPU crashes to them, and gives the same status,
  fixes and bug reports as for Steam games. For Heroic games, **Switch** changes the game's Proton
  in Heroic's settings, with Undo; for Lutris the suggestion says where to change it. Nothing waits
  for Steam.
- **Gamescope and upscaling** on each game's Setup tab: Gamescope with the game drawn at 77, 67 or
  50% of the screen and upscaled with FSR, NIS, sharp pixels or smooth scaling, a frame limit, HDR
  and fullscreen; and Proton's upscalers (FSR for games without their own, the newest DLSS on
  NVIDIA, FSR 4 on AMD Radeon RX 9000). Used from the next start; the PC check says when Gamescope
  is on for a game but isn't installed.
- **Controller navigation everywhere**, whenever a controller is connected (not only in big-screen
  mode): the D-pad or stick moves to the nearest control in that direction, held directions repeat,
  and dialogs, menus, Notices and Settings keep the focus inside them. B closes what's open or goes
  back; LT/RT change tabs; Start opens Settings; Back opens Notices. A clear focus ring shows where
  you are. Settings › Appearance can turn it off.
- **Signed fix-file updates**: newer fix files come as a signed fix pack between app releases,
  downloaded with the daily update check and used only after the signature and checksum match.
  Every app release carries one too, and a new **Fix pack** workflow publishes fix-only packs. An
  app update with newer fix files always wins. Settings › Updates shows which fix files are in use.
- **Save backups**: before resetting a game's Windows files and before switching its Proton,
  CachyPlay backs up the saves in its Windows files (Documents, Saved Games, AppData, without
  caches). The Setup tab lists them with **Restore** (which backs up what's there first) and **Back
  up now**. The newest five per game are kept.

### Changed
- "Start the game from Steam" now names the game's own launcher (Heroic or Lutris) where it isn't
  Steam.
- Starts recorded by CachyPlay's launch helper now note the Proton or Wine in the game's command.

## [0.1.0-beta.37]

From the Quadrillion Carrots report: games that run their Linux version, a cleaner report, and a
PC check for old Proton logs.

### Added
- **Old Proton logs in the PC check**: Proton's detailed logs left in the home folder
  (`steam-<AppID>.log`, from `PROTON_LOG=1` in launch options) are listed with their size and date,
  with **Delete them**. It asks first and deletes only those files.

### Fixed
- **Games that run their Linux version were taken for Proton games.** A Proton folder left over
  from an earlier start made reports say "Runs with: Proton (Steam's default)". CachyPlay now tells
  a Linux version by the game's files and Steam's setting ("Runs with: the game's Linux version, in
  Steam Linux Runtime 1.0 (scout)" when Steam is set to a runtime), the game page says "Linux
  version", and Proton-only advice (switching Proton, Proton logs, Windows runtimes, Direct3D 12,
  the NVIDIA raw-access-chains setting) isn't offered for such games.
- **"Ran 23965s"** in a report's last start: now "ran 6 h 39 min".
- **"X itself has no GPU crashes"** sat between "Several different games…" and its list of games;
  it now comes after the list.
- **The report's settings line** is split with semicolons, so the tray note's own comma doesn't
  break it up.
- **The PC check's intro** said nothing is changed; it now says nothing is changed unless you press
  a button.

## [0.1.0-beta.36]

beta.35 with one test corrected; CachyPlay itself is unchanged.

### Fixed
- **A report test failed on PCs with real GPU crashes**: it checked that the word "hung" appeared
  nowhere in a bug report, but reports include the PC's kernel log, where an NVIDIA Xid 109 is
  explained as "the game's graphics work hung". It now checks only that the old "still running, or
  hung" sentence is gone.

## [0.1.0-beta.35]

From a morning of Halo Infinite bug reports: the first real run of the Steam compatibility tool and
Apply now, and everything the reports got wrong or left out.

### Added
- **Test on your other kernel**: when a game's GPU hangs started after a kernel update, or
  survived three or more Protons, and another kernel is installed with its NVIDIA module (the LTS
  kernel, usually), CachyPlay suggests booting it once for a test, before snapshots or older
  drivers.
- **A question before switching to a Proton the game already crashed on.**
- **Setting a game to CachyPlay in Steam is suggested** with Proton switches for games that aren't,
  so switching never needs a Steam restart again.
- **Tray library note in Settings**: when the tray is on but libayatana-appindicator isn't
  installed, Settings says so with a **Copy command** button, and the icon appears by itself once
  it's installed (no restart). Bug reports say so too.
- **Bug reports list changes waiting for Steam to close.**
- **Multiplayer note for anti-cheat games** now says whether the game's Proton runs in the Steam
  Linux Runtime ("✓ proton-cachyos-slr is one, so you're set").

### Fixed
- **Games on the CachyPlay tool started on a Proton they had crashed on.** Without a Proton of its
  own, the tool now skips the ones the game crashed on.
- **Starts through the CachyPlay tool didn't say which Proton ran** when CachyPlay was in the launch
  options too, so their crashes weren't counted against that Proton. The tool now keeps its own
  record.
- **Proton advice for games on the CachyPlay tool** told you to pick a Proton in Steam (which takes
  the game off CachyPlay) and to close Steam first. It now says Switch, with Steam open.
- **"Already crashed on this Proton 1 time before the switch"** counted the crash after the switch.
- **Only one change named** when a fix and a Proton change came before the same start: "Crashed
  again after 2 changes at once (Fresh shader cache, Switch to proton-cachyos-slr)".
- **Undoing a fix with "Just testing" brought it back as new** after it crashed. A fix that was on
  for a crash stays crossed off. *It didn't help* is now the first answer when undoing.
- **"The driver version last changed on Nov 20"** after it changed again on Dec 2: reports and the
  driver suggestion now say "The driver updated again on Dec 2 (… → 620.85.02), and it still
  crashes, so the newer driver didn't fix it."
- **Steam's shader pre-compiler counted as another program** when it ran just before a game started
  (it was compiling that game's shaders), making a driver problem look likelier.
- **Recent starts filled with unrelated packages**: Mesa and Radeon updates on an NVIDIA PC, and
  kernels that aren't the one running, are left out.
- **A Proton suggestion between two builds that crashed** (GE-Proton11-15 between 11-11 and 11-16)
  came first. Builds like that now go last; after three crashed Protons the suggestion says Proton
  probably isn't the cause.
- **"This is now the main suspect"** on a Proton or a driver step: now "the one left to try".
- **"This game uses Easy Anti-Cheat"** suggested for GPU hangs. It's only suggested when the game
  won't start or keeps failing without a GPU crash.
- **The "Copied" message was cut off** in the Report a problem dialog. Messages in dialogs now show
  along the dialog's bottom, and long file names wrap.
- **Smaller report fixes**: "Created:" comes right after the title; Proton names without
  "-x86_64"; "What CachyPlay's one-click fix sets" for fixes you tried yourself; "Detailed Proton log (next
  start only)" instead of "(temporary)".
- **Undoing a Proton switch for a game on the CachyPlay tool waited for Steam to close.** It goes
  back at once.

## [0.1.0-beta.34]

Notices you can dismiss for good, clearer game groups, one-click Steam restarts, and bug reports
that say everything added since beta.29.

### Added
- **Apply now (restarts Steam)**: changes waiting for Steam to close (turning CachyPlay on or off,
  switching Proton, resetting Windows files) can be made in one click. CachyPlay closes Steam,
  makes every waiting change at once, and opens Steam again. Not while a game is running (it would
  close); if Steam is downloading, it asks first. **Close Steam for me** is still there.
- **Dismiss on every notice**, saved across restarts. A dismissed notice comes back only when what
  it's about changes (a newer GE-Proton, another game crashing, another change waiting). **Show
  dismissed notices** at the bottom of Notices and in Settings › General brings them back. "Hide
  until the next one" on the GE-Proton notice is now **Dismiss** (an earlier hide carries over).
- **Clearer game groups**: **Working** now means the last start ran fine, however long ago, and
  says when ("Runs fine · Apr 9"). Games played before Steam's log reaches back use Steam's own
  record of when and how long you played. New **Started, not sure yet** for games with only short
  starts. **Other games** now means not played yet, newest installed first.
- **Bug reports bring in everything added lately**: a **This PC** section (graphics card and driver
  version, installed Protons, Steam's default Proton by name, the newest GE-Proton seen online,
  Proton notices and whether they were dismissed, CachyPlay's settings); for the game, its engine,
  how CachyPlay is on (launch options or the Steam compatibility tool) and clean runs since the last
  change; "None of these crashes are from this game" when several other games crashed.

### Fixed
- **"May still be running, or hung"** for a game whose only start came before CachyPlay was turned
  on. Reports and the game page now say "CachyPlay was turned on after the last start (Dec 4,
  20:10). Start the game once more so CachyPlay can watch it."
- **"Runs with: Proton, forced in Steam: cachyplay"** for games set to the CachyPlay compatibility
  tool. Reports say "CachyPlay (Steam compatibility tool), running GE-Proton 11-16", and the game
  page's setup line "CachyPlay tool, running GE-Proton 11-16".
- **"GE-Proton11-16 is out" after installing it**: the window now notices a Proton being installed
  or removed within a few seconds, instead of when a game next starts or Steam opens or closes.
- **"0 days before this report"** for a game updated today: now "today, 49 min before this report".

## [0.1.0-beta.33]

Proton versions: the newest first, a notice when one is gone or a new GE-Proton is out, and
CachyPlay as a Steam compatibility tool (experimental).

### Added
- **CachyPlay as a Steam compatibility tool (experimental)**: Settings › Compatibility tool adds
  CachyPlay to Steam's Properties › Compatibility menu (Steam needs one restart to list it).
  Picking **CachyPlay** there for a Windows game turns CachyPlay on without closing Steam.
  CachyPlay then chooses the game's Proton (the newest proton-cachyos, GE-Proton or Proton
  Experimental, until a fix switches it) and starts it inside the Steam Linux Runtime that Proton's
  own manifest asks for, through the launch helper as usual. Switching Proton for such a game is
  instant, with Steam open. The game's CachyPlay switch says "On: set in Steam's Compatibility
  menu". Launch options keep working and stay the default. The setting can't be turned off while
  games are still set to CachyPlay.
- **A notice when a new GE-Proton is out**: GE-Proton doesn't update itself, so when it's
  installed and the daily update check is on, CachyPlay looks at GE-Proton's GitHub releases at
  most once a day. Notices says "GE-Proton11-13 is out (you have GE-Proton11-12)", with **What's
  new** and **Hide until the next one**; a crashing game's Proton suggestion mentions it too. It
  never installs anything or moves a game. (Privacy note updated.)
- **A notice when a game's Proton is gone**: a game set in Steam to a Proton that isn't installed
  any more (ProtonUp-Qt removed it) gets a notice and a suggestion, with a button to switch to the
  closest one installed. Steam's own Protons, which Steam installs when needed, never count.
- **A newer Proton is named when a game that worked breaks**: "GE-Proton11-12 is newer than
  GE-Proton11-11, which it last worked on", in the Proton suggestion and in the driver-update
  suggestion's first step.

### Fixed
- **Proton suggestions picked by folder name**: with several GE-Proton builds installed,
  "GE-Proton10-25" could be suggested before "GE-Proton11-12". The newest build of each kind now
  comes first.

## [0.1.0-beta.32]

From a real evening of crashes: a driver update that broke a working game, and what CachyPlay
should have said about it.

### Added
- **"Stopped working after a driver update"**: when a game ran properly and every start since a
  graphics driver update has crashed, that's its status (in the game list, on the chip and in the
  track's first step, "Crashed again: after the driver update on Dec 2 (620.73.04 → 620.85.02)"),
  instead of plain "Not working".
- **A suggestion for it, first in the list**: "This started with the Dec 2 graphics driver
  update", with the last good run, the update, the crashes since, other programs that hit GPU
  errors after it, and other games that ran fine on the new driver. Its first step is trying
  another Proton version (a driver update can change which Proton works with a game, and it takes
  a minute); going back to the old driver comes after that.
- **Undoing a fix that proved itself asks first**: "Keep "New NVIDIA graphics feature off"? This
  was in place for 4 clean runs. The crashes started after the graphics driver update on Dec 2,
  not with this fix. Undo it anyway?" (Keep it is the default.) **Undo all** asks the same.

### Changed
- **A Proton version chosen in Steam after crashes is a fix being tested**: "Testing a fix: Switch
  to proton-cachyos-slr · 1 of 3", "1 clean run on proton-cachyos-slr (chosen in Steam)", instead
  of "Runs fine again".
- **One graphics mode at a time**: turning on Direct3D 12 replaces Vulkan (and the other way
  round). The one replaced isn't crossed off.
- **A crash after a driver update doesn't count against a fix that ran clean before it**: the fix
  stays "worked" and isn't flagged as having made things worse.
- **The driver check looks at what changed before the crashes going on now**, not before the
  game's first crash ever, so an update after an earlier, fixed problem is no longer called "can't
  have caused it". "Other games ran fine on this driver" only counts runs since that update.
- **Bug reports for a game that works list "Fixes in place" and "Tried and undone" apart**;
  "None: the game runs without CachyPlay's fixes" when nothing is in place.

### Fixed
- A fix already in place (a fresh shader cache) could be called "the main suspect". Only
  something not tried yet can be. A shader cache made fresh before a driver update now says the
  driver rebuilt its own copy after the update.
- Display errors (Xid 56) no longer count as a program crashing in the fix suggestions, and a
  program the kernel log doesn't name is called that, not `a program named ""`.

## [0.1.0-beta.31]

A usability pass: one name for each state, less said twice, plainer words, and a first screen.

### Changed
- **One set of words for where a game stands**: *Not working*, *Testing a fix · 1 of 3*, *Works
  with a fix*, *Runs fine* and *Not using CachyPlay*, the same in the game list, on the status
  chip and on the track. "Seems to work" and "Testing the fix" are gone; the list no longer
  repeats the fix's name after "Works with a fix".
- **Two clean runs adding up to an hour** now say so in a game's story ("clean run 2: fix
  confirmed (over an hour in all)"), instead of "clean run 2 of 3" next to "Works with a fix".
- **The game page says what to do once.** The sentence under the status says how long to play,
  how many more times, and about how much play that is; **Why 19 min?** opens the reason. The
  Stability card shows only progress ("1 of 3 clean runs").
- **While a crash is being dealt with, Performance is one line** ("Stutters? Record the next
  start") and Stability gets the full width.
- **Every game header has the same shape**: name, status line, what to do, what it runs on. The
  engine tag moved into the last line.
- **Steam being open is no longer a notice.** The Steam chip says so; click it for what that means
  and **Close Steam for me**. A notice appears only when changes are waiting for Steam to close,
  in one line with the button. The CachyPlay switch just says *On for this game* or *Off for this
  game*.
- **"Graphics driver crashes in N games" is in Notices only**; Library's Graphics card already
  says it.
- **The kernel chip left the top bar**; the kernel is under *This PC* on Library.
- **Plainer words**: *Not using CachyPlay* (was "Not set up"), with **Turn on CachyPlay** on the
  game's page; *CachyPlay is on for 4 of 9 games*; *Ended, time not recorded* (was "No end time in
  Steam's log"); *New NVIDIA graphics feature off* and *Graphics add-ons off* as fix names, also
  for fixes applied before (the technical names are in the fix's details); the track says
  "Direct3D 12 and GE-Proton11-12 (2 changes)" instead of "… or …"; a graphics card CachyPlay
  can't read says *Couldn't read the card*.
- **The game's Settings tab is now Setup**, so it isn't confused with the app's Settings.
- **"Other games" folds** in the game list (opened by a click, a search, or when the open game is
  in it).

### Added
- **A first screen**: until CachyPlay is on for any game, Library asks **Which game is giving you
  trouble?**, with three steps and the games that crashed first. Picking one turns CachyPlay on
  for it. **Nothing's wrong: show all my games** skips it.
- **CachyPlay changed N things for this game. See or undo.** at the top of a game's Overview.
- **A notice when a fix is confirmed**, in the window and on the desktop.
- **Opening a game shows its name, status and the cards' outlines at once**, instead of the
  previous game staying on screen while it loads.
- **Crashed starts are striped** in the starts strip as well as red, with counts beside the key
  ("6 crashed, 3 fine"), for colour-blind players.
- **Click or tap instead of hover**: the engine tag and the Steam chip open small panels, so they
  work with touch and controllers. A click elsewhere or Esc closes them.
- **"What happened?"** has four equal buttons, and says older starts can be answered in History.

### Fixed
- The tray icon never showed its amber "testing a fix" dot: it looked for words the game list
  stopped using.
- A game working with a fix showed "3 of 3 clean runs" on its Stability card and "9 clean runs"
  on the track. Both now show the real count.

## [0.1.0-beta.30]

Fixes from a real bug report: clearer credit for what fixed a game, and a tidier report.

### Fixed
- **Credit for a fix ignored hours of clean play.** A short try with a different setup (a
  39-second start in Direct3D 12 on another Proton) that got past the old crash point made
  CachyPlay say the starts that ran fine "didn't all have the same changes", even when every
  clean run had the same ones. Now the clean runs decide: "Works with a fix: GE-Proton11-11,
  Fresh shader cache or NVIDIA raw access chains off. Every clean run had these, so CachyPlay
  can't tell which one helped."
- **Display errors are no longer counted as GPU crashes.** NVIDIA Xid 56 comes from the part of
  the card that drives the screens, often when a monitor wakes or changes mode. Bug reports list
  these under their own heading, and they no longer count towards "several different games hit
  GPU driver errors" or pick the game for a general report.
- In bug reports, a fix's settings are listed one by one and quoted when they contain spaces
  (`DXVK_CONFIG="dxvk.enableNvRawAccessChains = False"` and
  `VKD3D_DISABLE_EXTENSIONS=VK_NV_raw_access_chains`), instead of run together.
- A GPU crash with no program in the kernel log says "no program named in the log", not
  `unknown game (process "?")`.
- A game or driver update in the day before a game's first known start now shows in its story
  (Recent starts in reports), since it's often why the trouble began.

## [0.1.0-beta.29]

A tidier top bar.

### Fixed
- When an update was available, the top bar squeezed its items: "Steam is open" and the update
  button wrapped onto three or four cramped lines. Items now keep their size and stay on one line
  (the Steam chip on its two), and the search box gives way first.
- The update button now says **Update available**; the version is in its tooltip and in the
  update window.
- On a narrow window (or zoomed in) the top bar shortens step by step instead of squeezing: the
  account name and the Ctrl K hint go first, then the Notices label, then Steam's words, leaving
  the dot and the count. The full text stays in the tooltips and for screen readers.

## [0.1.0-beta.27]

Engines: CachyPlay recognises far more of them, and the game page says which one a game uses.

### Added
- **An engine tag next to the game's name**: "Unity 6", "Unreal Engine", "Godot 4.3", "Source 2",
  "Slipspace". Hover it (or move to it with Tab) to see which graphics options that engine reads.
  Games whose engine isn't recognised show no tag.
- **More engines recognised from their files**: Godot (3 and 4, with the version read from the
  game's pack), Source, Source 2, Halo: The Master Chief Collection (Blam!), Halo Infinite
  (Slipspace), id Tech, RE Engine, REDengine, Frostbite, CryEngine, Creation / Gamebryo,
  GameMaker, Ren'Py, RPG Maker and FNA / MonoGame. Unreal games that keep their program in
  `<Game>/Binaries/Win64` without an `Engine` folder are now recognised too.
- **Godot's own options count.** `--rendering-driver vulkan` (and `d3d12`, `opengl3`, or Godot 3's
  `--video-driver GLES3`) typed in Steam is now seen as one option, credited like `-force-vulkan`
  for a Unity game, and not added twice by a fix.

### Changed
- Only Unity, Unreal, Godot and Source 2 have their graphics spellings matched strictly. For every
  other engine CachyPlay still counts every spelling as the same (as for all games before
  beta.25), so it never says an option is ignored when it can't know.
- A game with a Unity log counts as Unity even when its files don't say.

### Fixed
- Halo: The Master Chief Collection could be taken for an Unreal game: its program is named like
  Unreal's (`MCC-Win64-Shipping.exe`). Halo is now checked first.
- Options starting with `--` that you typed after the game in Steam's launch options were ignored
  entirely; Steam's own `--verb=…` options are still left out.

## [0.1.0-beta.25]

Lag spike detection, a calmer and more consistent game page, and advice you can trust: an option
the game ignores no longer counts as a fix.

### Added
- **Lag spike detection.** Record a start ("Record next start") or every start of a game (History
  tab). MangoHud logs every frame with nothing shown on screen; it has to be installed.
  CachyPlay then:
  - measures spikes against the game's own usual frame, not a fixed number (at 144 FPS a 30 ms
    frame is a visible hitch, at 30 FPS it's normal), and leaves loading screens out;
  - says what each spike had in common: shaders being built (right after the start or a new
    area), the GPU slowing down (its clock drops at the spike: heat or a power limit), memory
    running out, or something in the background on a timer;
  - leads with one sentence ("Mostly shaders being built early on, plus the GPU slowing down from
    heat around minute 41"), then the numbers in plain words: noticeable freezes and small
    hitches, and how often;
  - draws each recording as a chart, one colour per cause, with the GPU clock on the same time
    axis, and lists the causes biggest first, each with Likely or Possible and what to do;
  - checks the next recording after a fix: "Heat hitches 7 to 0, slowest 1% 84 to 109 FPS";
  - suggests stopping "Record every start" once the game runs smoothly;
  - says so when you felt lag but the frames were smooth: then it's likely the connection.
  Each recording is analysed once; the result is kept next to it.
- **A frame-rate cap for heat stutter**, in one click: a little under what the game averages
  (116 FPS for a game averaging 118), through DXVK and VKD3D-Proton's own limiters. It's offered as
  Likely once two recordings agree, and it doesn't restart crash testing.
- **"What happened?" after a short start.** When a game closes within a minute right after a
  change, the game page asks: it crashed, the screen stayed black, or I closed it myself. "Closed
  it myself" takes that start out of the evidence; a crash or black screen counts against the
  change.
- **The game page's new Overview.** Two cards in every state: Stability (what's happening now:
  the live run while testing, with a clean-run bar that fills as you play, the last 10 starts,
  fixes in place) and Performance (the latest recording, or how to make one), then Recent starts.
  Above them, one sentence says what to do and a quiet line says what the game runs on
  ("GE-Proton11-12, Direct3D 12"). A broken game still gets "Fix it", Up next and Ruled out; a
  working one keeps "Keep in Steam".
- **Notices.** App-wide messages (Steam is open, driver crashes in several games) sit behind a
  Notices button in the header instead of above every game. Library still shows them in full.
- **CachyPlay knows a game's engine** (Unity or Unreal, from its files) and which spelling of a
  graphics option it reads.
- `scripts/demo/make-demo.py` builds a demo home folder from scratch, with dates worked out from
  now, for screenshots and trying the window.
- docs/PRIVACY.md (what CachyPlay reads and writes, and that nothing leaves the PC unless you send
  it) and docs/USER-GUIDE.md.

### Changed
- **One time format everywhere**: "Today, 9:37 PM", "Yesterday, …", then "Nov 27, 9:37 PM",
  12- or 24-hour as your system's language uses. The game page, History, fix notes and the
  reasons CachyPlay gives all agree.
- **Quieter orange**: links that only move between pages are underlined text, and history events
  ("Turned on: …") are no longer orange. Orange is for doing something.
- The Steam status in the header shows the account on its own line ("Signed in as Matt").
- The track under a game's name keeps one short line per step; the live run moved to the
  Stability card.
- The starts chart moved to the top of History ("Starts at a glance").
- Saved files: every field added after the first version can be missing, so older files keep
  loading; a test reads the smallest file each older version could have written, and one from a
  newer version.
- The changelog has one section per version, and "What's new" shows the whole section for the
  version you're on.

### Fixed
- **`-dx12` typed in Steam for a Unity game counted as the Direct3D 12 fix.** Unity only reads
  `-force-d3d12`. Such starts no longer get the credit, aren't counted as "the fix is in Steam", and
  no longer stop CachyPlay adding `-force-d3d12` when it starts the game (so the fix was never
  applied). The "worked in your other games" hint checks each game's engine too. Games whose
  engine CachyPlay doesn't recognise count every spelling, as before.
- A start row could read "clean run 9 of 3"; past three it just says "clean run".
- "Didn't count" in the start strip was too faint to see; it's outlined now.
- The update checker is tested to put release candidates between the last beta and the release
  (`1.0.0-beta.30` < `1.0.0-rc.1` < `1.0.0`).

## [0.1.0-beta.24]

The three biggest source files split into smaller ones, with no change in what the app does.

### Changed
- **Smaller source files (beta.24), no change in behaviour**: progress.rs, report.rs and the
  window's main.rs, each 1,500–1,700 lines, are split into modules by topic (which change gets the
  credit, the starts timeline, PC facts for reports, redaction, and the window's commands grouped
  by area). Every line of code is the same; only where it lives changed. All 202 tests pass
  unchanged.

## [0.1.0-beta.23]

Lighter on CPU and memory, the game's own log decides the graphics mode, fixes from a full audit, leftovers removed.

### Added
- **The game's own log decides the graphics mode (beta.23)**: for the last two starts of a Unity
  game, CachyPlay reads Player.log and Player-prev.log and shows the mode it really ran in
  (Direct3D 11, Direct3D 12 or Vulkan) on each start in History and in bug reports. When working
  out what made the difference, this beats the options asked for: `-dx12` typed for a game that
  doesn't read it, but which still ran in Direct3D 11, isn't credited as Direct3D 12.
- **"Several changes went in together" (beta.23)**: when the starts that ran fine since the last
  crash share no single change, the status says so instead of naming the newest change.
- **A note when the same mode is typed twice (beta.23)**: if your own Steam options have `-dx12`
  and CachyPlay adds `-force-d3d12`, Your game settings says the game reads `-force-d3d12` and
  `-dx12` can be removed.

### Changed
- **Lighter on CPU and memory (beta.23)**:
  - Steam's console logs are read a bit at a time: only what Steam added since the last look,
    keeping just the game start and stop lines. Before, all of them (25 MB on some PCs) were read
    and parsed every 3 seconds, and every 10 seconds even with the window hidden.
  - The kernel log is read once every 10 seconds at most and shared by every game, instead of
    two journalctl runs per game (a Library refresh could start more than 30). The previous boot's
    log is read once.
  - Launch records are read again only when the folder changes.
  - The watcher reads the waiting-changes file and settings only when they change, and finds
    Steam once a minute instead of every look.
  - NVIDIA temperature and clock logging runs one `nvidia-smi` for the whole game instead of a new
    one every 2 seconds (about 1,800 an hour). It still can't be left running: it ends on its own
    if CachyPlay goes away.
  - Covers are shrunk to the size they're shown at, so the window doesn't hold a 600 × 900 picture
    in memory for every game.
  - Big-screen mode checks for a controller only while one is connected.
  - While a game runs, only the progress track ticks over each minute, not the whole page, and
    not at all while the window is hidden. The old 15-second timer is gone.
  - The loading shimmer stops after about 10 seconds.
- **Leftovers removed (beta.23)**: window code nothing used any more (an old progress timer,
  unused buttons' code and styles, four unused window commands) and core functions nothing called.
- **Proton names without `-x86_64` (beta.23)** everywhere: History, Overview, the comparison with
  working games and bug reports.
- **Bug reports say "Applied by CachyPlay" (beta.23)** for a fix that's already applied, instead
  of offering it as a one-click fix.
- **Ctrl+K finds more (beta.23)**: settings sections answer to more words, like "backup",
  "controller", "kernel" or "reset".

### Fixed
- **beta.23** (from a full audit of beta.22):
  - A game running with CachyPlay off was invisible in the starts chart.
  - The timer said "It counts once you quit" for a start that won't count (CachyPlay off and the
    fix not in Steam, or a game started before CachyPlay was turned on). It now says the run
    won't count and what to do, and the "clean run reached" notice only shows for a run that
    counts.
  - The History tab's status card was squashed into a thin pill (it shared a name with the update
    progress bar). It now just says how a clean run is counted, with the online-only choice.
  - A suggestion's steps showed as pills instead of a numbered list.
  - History rows had a stray orange dash before "Turned on".
  - Long statuses in the game list wrapped to two lines; they now end in "…", with the full text
    on hover.
  - "Your game settings" could add a game option that was already in the line.

## [0.1.0-beta.22]

Credit goes to what every clean start had in common; a running test shows a timer; help for games before their first crash; report and self-test fixes.

### Added
- **Credit for what actually made the difference (beta.22)**: CachyPlay compares every start
  since the last crash: its own fixes, the options in Steam's launch line and the Proton build.
  It credits what all of them had and no crashing start had, even when that's something you typed
  into Steam (like `-dx12`) while CachyPlay was testing its own fixes. When several things fit,
  it says it can't tell which one helped instead of picking the newest change.
- **Run timer (beta.22)**: while a game that's testing a fix is running, the progress track shows
  "This run: 12 of 20 min" and updates every minute. When the run is long enough, CachyPlay says
  so (and sends a desktop notification): it counts as a clean run once you quit.
- **Heads-up for new games (beta.22)**: when a game that hasn't had a problem yet is the same
  kind as games on this PC that needed Direct3D 12 (same Unity version and graphics mode), its
  page offers to turn Direct3D 12 on before it crashes. The game has to have been started once.
- **Turn CachyPlay on for new games (beta.22)**: an optional setting (off by default) that turns
  CachyPlay on for games installed from then on. Games you already have are left alone.
- **Moon Sweepers fix file (beta.22)**: CachyPlay starts it in Direct3D 12 on NVIDIA cards
  (confirmed on driver 620.73).
- **Each start's own Steam launch options (beta.22)** in bug reports and on the History tab.

### Changed
- **Direct3D 12 goes first (beta.22)** for Unity games that hang with NVIDIA Xid 109 when
  similar games on this PC were fixed by it (marked Likely once two were).
- **A fix that's already in Steam's launch options (beta.22)** is shown as there ("It's in your
  Steam launch options (-dx12)") instead of being offered as new.
- **Undone fixes are remembered in suggestions (beta.22)**: "Tried through CachyPlay before
  (Nov 25): 3 starts, none crashed".
- **A game that has never crashed (beta.22)** gets no crash advice (no driver, log or GPU-clock
  suggestions) and isn't shown as testing a fix while you play it; a game that works with a fix
  stays "Works with a fix" while played again.
- **Driver advice is more careful (beta.22)**: it only says a game "stopped crashing once an
  NVIDIA Vulkan feature was switched off" when starts without that switch didn't also get past
  the old crash point.

### Fixed
- **False "CachyPlay isn't installed" (beta.22)** in self-tests and bug reports made from the
  window: it checked the window program's location instead of the `cachyplay` command.
- **"Switched to GE-Proton: applied, not tried yet" after hours on it (beta.22)**.
- **Bug reports (beta.22)**: Steam's shader pre-compiler is named as such (it showed as
  "unknown game (process fossilize_repla)"); the auto-picked game's reason is accurate; the
  self-test names games instead of AppIDs; the Games list says when CachyPlay was removed from a
  game's launch options in Steam; no clean-run length or "No Proton log" note for a game with
  nothing to test; "8–9 s" instead of "8 s–9 s"; no repeated version line or repeated "CachyPlay
  is off"; days are rounded.

## [0.1.0-beta.21]

43 fixes from testing beta.20: a fix typed into Steam counts as a fix, big-screen and tour repairs, working games no longer look broken.

### Added
- **A fix typed into Steam counts as a fix (beta.21)**: if a game crashed, you added something
  like `-dx12` to its launch options in Steam, and it has run clean since, CachyPlay shows "Works
  with a fix: Direct3D 12" and where the fix lives, even if CachyPlay never applied anything.
- **Dismiss on the driver-crash banner (beta.21)**: hides it until something changes.
- **Library and Keep this fix in Steam in Ctrl+K (beta.21)**.

### Changed
- **A game that works looks like it works (beta.21)**: no "Did it help?" once clean runs have
  answered it, the Fixes tab says "Nothing to fix right now" (other ideas are folded away), and
  History no longer offers "Tell NVIDIA" or "Tell the developer". The header counts clean runs
  with the fix, not old crashes. The driver-crash banner no longer counts games that work again.
- **Games that never had a problem aren't offered fixes (beta.21)**: no Fix it button, no Up
  next, and no number on the Fixes tab.
- **Every launch-time fix must be in Steam for a CachyPlay-off start to count (beta.21)**, not
  only the newest one.
- **Library (beta.21)**: "Needs you" and "Testing a fix" are separate sections, the search box
  filters the tiles too, and the CachyPlay card shows the real update state.
- **Recent starts chart (beta.21)**: every day is labelled, the whole column is clickable, the
  legend explains every colour, and clicking a bar scrolls History to that start.

### Fixed
- **"null" under the game's cover (beta.21)**: shown on games without a progress track.
- **Big-screen mode (beta.21)**: the game header no longer overlaps itself, and the controller
  hints stay at the bottom when Settings is open.
- **First-run tour (beta.21)**: it opens a game first, so every step points at something.
- **A fix is never added twice (beta.21)**: when it's in Steam's launch options and CachyPlay is
  on, CachyPlay leaves its copy out (also when spelled differently, like `-dx12`).
- **Messages show above an open dialog (beta.21)**, and an old message's Undo button goes away
  when a newer message arrives.
- **Smaller fixes (beta.21)**: the game list and the game's page agree on its status; launch
  options never wrap after a hyphen; What's new shows code words properly; "Sweepers'" instead
  of "Sweepers's"; a kept fix isn't listed as "[your tweaks]"; clearer wording on the Settings
  tab and in bug reports; pre-release kernels show their "rc" part; times with an unusual
  offset spelling are read exactly as before the jiff change.

## [0.1.0-beta.20]

The redesign: library home, progress track, mission brief, recent starts chart; games that work with a fix show green and name it; Keep this fix in Steam; dates and times moved from chrono to jiff.

### Added
- **Library home (beta.20)**: the window opens on Library: games that need you with their next
  step, this PC at a glance (graphics, system, PC check, CachyPlay), and every game as a tile.
  Click **CachyPlay** at the top left or **Library** in the game list to come back.
- **Progress track (beta.20)**: a game's page shows where it is: Crashed → Try a fix → Testing
  (clean runs so far) → Works with a fix.
- **Mission brief (beta.20)**: what happened, why and what to do, side by side, with one main
  button.
- **Recent starts chart (beta.20)**: one bar per start (height = minutes played, green ran fine,
  red crashed), outlined when CachyPlay was off, with a marker for each fix or update. Click a
  bar for that start's details.
- **Up next and Ruled out (beta.20)**: the next suggestions with a Try button, and everything
  already crossed off, side by side under the chart.
- **Keep this fix in Steam (beta.20)**: for a game that works with a fix, the page shows where
  the fix lives (added by CachyPlay, in Steam's launch options) and can write it into Steam's
  launch options, so the game keeps working with CachyPlay off. Undo puts everything back. It
  waits for Steam to close if Steam is open.
- **Driver and kernel in the top bar (beta.20)**: e.g. "NVIDIA 620.73 · Kernel 7.3.6-3".
- **Bigger big-screen mode (beta.20)**: everything 50% larger, with controller hints at the
  bottom: A choose, B back, X Library, Y report a problem, LB/RB previous or next game.

### Changed
- **Works with a fix is green, and names the fix (beta.20)**: "Works with a fix: Direct3D 12".
  Amber now only means a fix is being tested.
- **Game list grouped (beta.20)**: Needs you, Testing a fix, Working, Other games. Old crashes no
  longer keep a game that now works under Needs you.
- **Starts with CachyPlay off count only when the fix was used (beta.20)**: a start counts
  towards testing a fix when CachyPlay started the game, or when the fix was in Steam's own
  launch options (`-dx12` counts for CachyPlay's `-force-d3d12`). Starts with CachyPlay off and
  without the fix no longer count either way, and their row says so.
- **One way to turn CachyPlay on or off (beta.20)**: the switch at the top right of a game. The
  extra "Turn on CachyPlay" and "Put CachyPlay back" buttons are gone.
- **Ctrl+K puts an exact match first (beta.20)**: typing "report" puts Report a problem above a
  game whose name contains the word.
- **Dates and times use jiff instead of chrono (beta.20)**: chrono is no longer maintained
  (RUSTSEC-2026-0543). No behaviour change: every date and time comes out as before, and saved
  files from older versions read back the same. This was done first and checked on its own (full
  checks, every existing test unchanged) before the rest of beta.20.

### Fixed
- **No more words split in the middle (beta.20)**: lists of facts and launch options only break
  long paths, not ordinary words.

## [0.1.0-beta.19]

A tidy-up with no behaviour changes: smaller code files, the GPL-3.0-or-later licence, licence checks.

### Changed
- **Licence (beta.19)**: From this version CachyPlay is GPL-3.0-or-later; earlier releases remain
  MIT. Every source file now starts with an `SPDX-License-Identifier: GPL-3.0-or-later` line, and
  `scripts/check.sh` checks both that and, with `cargo deny`, that every dependency's licence works
  with the GPL (all are MIT, Apache-2.0, BSD-3-Clause, ISC, Zlib, MPL-2.0, Unicode-3.0, CC0, 0BSD,
  MIT-0 or Unlicense). The bundled fonts (SIL OFL) and icons (ISC) keep their own licences.
- **Smaller code files (beta.19, no behaviour change)**: the 2,950-line suggestion engine is now
  six files by topic (the rules, Proton, driver history, the summary, the game page's insights,
  and the tests), and the window's 2,280-line script is eleven files (core, game list, game page,
  fixes, actions, live updates, bug reports, updates, settings, menus, start-up). The code itself
  moved unchanged, and every test passes as it was; the only test edits point at the new file
  names. Nothing else changed in this release, so anything that behaves differently afterwards is
  down to the split.
- **Templates and notes (beta.19)**: the GitHub bug report form matches the Report a problem
  dialog (summary, what happened, the details lines, the saved file), and the pull request
  checklist uses `scripts/check.sh`. The known `cargo audit` warnings are listed in RELEASING.md
  with where each comes from.

## [0.1.0-beta.18]

Fixes from testing beta.17: no empty band at the top, the new icon shows in KDE, clearer Steam status, better Proton and driver advice.

### Fixed
- **Empty band at the top of the window (beta.18)**: beta.17 hid its icon set with an inline style,
  which the window's security rules ignore on some systems, leaving 150 px of empty space above the
  top bar. It's now hidden by the stylesheet and by its size, and a test stops inline styles
  coming back.
- **The new logo shows in KDE (beta.18)**: the icon is now named after the app
  (`io.github.matt-b-007.cachyplay`, like the menu entry), the old `cachyplay` icons are removed,
  and the desktop is told when icons change. KDE kept showing the old cyan icon from its own copy
  until you logged out. The AUR package installs the menu entry and icons under the same name.
- **Steam status colours (beta.18)**: green when Steam is open and CachyPlay can read it, grey when
  it's closed (nothing wrong: every change can be made now), amber while it's closing or changes are
  waiting, red when Steam isn't found. Closed used to be green.
- **"Not working" is always red (beta.18)**: the status next to the game's name used the game
  list's light, so it could say "Not working" in amber while a fix waited to be tried.
- **Proton advice (beta.18)**: CachyPlay never suggests the Proton a game already crashed on, and a
  switch to that same Proton is crossed off straight away ("already crashed on this Proton 6 times
  before the switch"). Before, Halo Infinite was "switched" to proton-cachyos-slr, the build all
  six crashes happened on, and CachyPlay waited for a test. Names for the same build match
  (`GE-Proton11-11-x86_64` = `GE-Proton11-11`). Reports show when CachyPlay switched a game's Proton.
- **Driver advice looks at the first crash (beta.18)**: "Check whether a driver update caused this"
  named the newest update, even one installed after every crash (Nov 26 for Halo's Nov 25 crashes).
  It now names the closest graphics update *before* the game's first crash, counting a kernel's
  NVIDIA module rebuild (for Halo: linux-cachyos-nvidia-open 7.3.6-2, 9 hours before), says when the
  driver version itself last changed, and says if the game ran after that update without crashing,
  and whether those runs were long enough to clear it. Updates that only came after the crashes are
  ruled out. The driver timeline in reports and the "go back to the older driver" step use the same
  rules, and only count real driver packages (not nvidia-settings or OpenCL).

## [0.1.0-beta.17]

The family look: new colours, fonts, icons and logo, Help menu, Ctrl+K search, keyboard shortcuts, first-run tour, standard update/report/uninstall dialogs, optional tray icon.

### Added
- **Help menu (beta.17)**: the **?** button at the top right has Report a problem, What's new,
  Keyboard shortcuts, Show the tour and About, in the same place as in the other apps.
- **Search everything with Ctrl+K (beta.17)**: games, the open game's fixes, every Settings
  section, and actions like Report a problem, Check for updates or Close Steam for me.
- **Keyboard shortcuts (beta.17)**: Ctrl+K search, Ctrl+, Settings, **?** this list, F1 the Help
  menu, **/** search games, Esc back, Ctrl+Q quit. Buttons show their shortcut when you hover.
- **First-run tour (beta.17)**: five short steps (the game list and its traffic lights, What
  happened, Fix it, the Fixes tab, Settings). It starts by itself only on a new install, can be
  skipped, and is always in Help › Show the tour. After an update, CachyPlay offers What's new
  instead.
- **Report a problem (beta.17)**: one dialog for every report: a short summary, what happened, and
  a preview of what's included, then **Save to file**, **Copy report** or **Open log folder**.
  Sending is a separate step: **Open on GitHub** (fills in the summary and system details and asks
  you to attach the file; it says when only the owner can see the repository), **NVIDIA forum**,
  or the game's **Steam discussions**. Tell NVIDIA, Tell the developer, every error message and the
  "closed unexpectedly" notice open it. Reports now start with the app, version, channel, install
  type, distro, desktop, Wayland/X11 and kernel.
- **Skip this version (beta.17)**: in the update dialog, with Undo. Settings › Updates shows when
  CachyPlay last checked, and the daily check can be turned off.
- **Tray icon (beta.17, optional)**: off unless turned on in Settings › General. Lit while a game
  runs, a red badge when CachyPlay is off for the game you're playing, an amber dot while a fix is
  being tested, a change waits for Steam, or an update is ready, a red dot after a crash, grey when
  Steam isn't found. It needs libayatana-appindicator (CachyPlay says so if it's missing). When the
  tray is off, a crash while CachyPlay is in the background shows a desktop notification.
- **Undo right in the message (beta.17)**: resetting a game's Windows files or shader cache, and
  turning CachyPlay off for a game, show an Undo button in the message that confirms it.

### Changed
- **The family look (beta.17)**: the same colours, corners, spacing and type as Gimbot, Sluice,
  StowLock and Stream Preflight: navy-tinted dark and light backgrounds, cards with a faint accent
  edge, small accent corner brackets on the focused card and the selected game, a soft glow only on
  the main action (Fix it) and the focused control, and a faint dot grid behind empty areas (none
  when motion is reduced). Every colour lives in one file (`ui/tokens.css`), and a test checks that
  every text colour reaches 4.5:1 on every surface in both themes, plus the ink on accent buttons.
- **New accent: aerospace orange (beta.17)**: CachyPlay's colour changes from cyan to orange
  (#FF7A45, a darker #B23A0A in the light theme), so each app in the family has its own. System
  theme now follows only your desktop's light or dark setting; the accent is always CachyPlay's
  own (it no longer takes KDE's accent colour). Warnings stay amber and errors red, and every banner
  starts with its status icon, so a warning never looks like the accent.
- **Fonts and icons (beta.17)**: Inter for text and JetBrains Mono for code and logs (both built
  in, nothing downloaded), and Lucide icons.
- **New logo (beta.17)**: the shield and play button in solid orange on a dark navy rounded square,
  no gradient, sharp down to 16 px. The tray icon's "game running" state is orange too. Installed in every size from 16 to 512 px.
- **Top bar (beta.17)**: update button (only when there's an update), Help, Settings. Bug reports
  you saved moved to Settings › Privacy.
- **Settings in the standard order (beta.17)**: General, Appearance, Updates, Privacy, PC check, OBS
  game capture, Your game settings, Advanced, About & uninstall (with the red Uninstall box last).
- **Update dialog (beta.17)**: "CachyPlay X is available" with a Beta tag, "You have X", release
  notes, **Update now · Later · Skip this version**, a progress bar, then "Update installed. Restart
  to use it." On a beta while following Stable it says it installs the newest normal version.
- **Uninstall dialog (beta.17)**: says what's removed and what isn't touched. **Also delete my
  settings and logs** is off by default, so settings and logs now stay unless you tick it (the
  command line has `--delete-settings`). Ends with "CachyPlay is uninstalled. Thanks for trying it."
- **While the window is hidden (beta.17)**: still no window updates, but a light look every 10
  seconds keeps the tray icon or crash notifications current.
- **Version numbers stay in bug reports (beta.17)**: numbers like `0.11.0.1` after `==`, `v`, `@`,
  `-` or a name are no longer mistaken for IP addresses.
- **`scripts/check.sh` (beta.17)**: lists every missing tool at once with the CachyOS/Arch install
  command, and exits with 3 when only tools are missing (1 when a check fails). Colours only in a
  terminal, never with NO_COLOR. A different shellcheck version on a PC is a note, not a failure
  (GitHub still requires the pinned one).

## [0.1.0-beta.16]

Everything planned for beta.15: the window never freezes, signed updates, one window, crash notice; plus the script fix.

### Added
- **Signed updates (beta.16)**: every release is signed, and CachyPlay checks the signature (two
  built-in keys: the one GitHub uses and an offline backup) as well as the checksum. A release
  without a signature isn't offered, and a tampered one is refused with nothing changed. Releases
  are published as drafts first, so an update is never seen half-uploaded. Releases from before
  beta.16 can't be installed by the updater any more; **Go back** still works from the copy on your
  PC. Checksums are now in `SHA256SUMS`; `SHA256SUMS.txt` is still published for beta.14 and older,
  until no supported version needs it.
- **The new version checks itself before it's installed (beta.16)**: `--self-test --quick` (starts,
  finds its files, reads your settings; no network) runs on the download before it replaces the
  current version. If it fails, you keep the version you have.
- **One window (beta.16)**: opening CachyPlay while it's already open brings the open window to the
  front instead of starting a second copy. The launch helper Steam uses is never affected.
- **"CachyPlay closed unexpectedly last time" (beta.16)**: with **Report** and **Dismiss**, when the
  app didn't close normally. A crash trace is saved when CachyPlay itself crashed (the last 10 are
  kept), and errors in the window are written to the log. Logging out or shutting down closes it
  normally, so that doesn't count.
- **Standard command-line flags (beta.16)**: `--self-test` (same as `doctor`), `--self-test --quick`,
  `--report`, `--update`, `--rollback`, `--uninstall`. The installer gains `--version X` and
  `--uninstall`, and checks signatures when minisign is installed.
- **Install and release scripts pass shellcheck (beta.16)**: GitHub now checks `install.sh` and the
  release scripts with shellcheck on every push. beta.15 was never published because its check
  found one line in `scripts/version-guard.sh` written in a way that's easy to misread; it's now a
  plain `if`.
- **One check script (beta.16)**: `scripts/check.sh` runs exactly what CI runs, and CI runs only
  that script, so a check that passes before a release passes on GitHub too. Rust is pinned in
  `rust-toolchain.toml` and shellcheck to 0.11.0, so a new tool release can't break CI overnight.
  CI steps are named for what they run.
- **Public DNS fallback (beta.16)**: if the PC's DNS can't find GitHub, updates try again through
  public DNS over HTTPS before giving up.

### Changed
- **The window never freezes (beta.16)**: everything that reads the disk, Steam or other programs now
  runs in the background, not on the window's thread (46 actions moved), so scanning a big library
  or checking the PC no longer stops the window responding.
- **No more checking every 3 seconds from the window (beta.16)**: a watcher in the background tells
  the window only when something changed (Steam opened or closed, a game started, ended or crashed,
  a waiting change ran). Nothing runs while the window is minimized or hidden, it looks less often
  while unfocused, and the controller check pauses too. Changes waiting for Steam to close still run
  while the window is hidden. Switching back to the window no longer reloads everything.
- **Cover art loads directly (beta.16)** from Steam's cache through a `cover://` link that can only
  return game covers, instead of being copied through the app as text.
- **Settings file has a format number (beta.16)**: older files are upgraded automatically, a copy is
  kept at most every 15 minutes (5 kept), and every file CachyPlay saves is written to a temporary
  file first and then swapped in, so a crash can't leave half a file.
- **Logs (beta.16)**: at most 1 MB per file with 3 files kept (was 2), and bug reports include this
  session's last 500 lines and the latest crash trace.
- **Bug report placeholders match the other apps (beta.16)**: `<user>` (was `$USER`), `<host>` (was
  `<hostname>`), `<ip>` for every IP address, `<secret>` (was `<redacted>`), Windows-style paths
  with the drive letter, and GitHub tokens and Bearer tokens are now hidden too.

## [0.1.0-beta.14]

Every change undoable and remembered, no constant refreshing, reliable start records, per-game fixes.

### Added
- **Applied for this game (beta.14)**: one card listing every fix, your settings, Proton switch and
  shader cache CachyPlay applies to a game, each with Undo, plus Undo all. It no longer disappears
  when a suggestion stops matching (Direct3D 12 couldn't be undone in the app).
- **Every try remembered (beta.14)**: a change that crashed, black-screened, or was undone because it
  made things worse stays ruled out for that game, with the reason and a date, and isn't offered
  again until you choose **Try again**. Undo asks why: made things worse, didn't help, or just
  testing. The timeline shows when each change went on and off.
- **Broken graphics modes spotted (beta.14)**: when a forced mode makes the game log missing shader
  pieces or the same rendering error over and over (SHRED A BILLION in Direct3D 12), that mode is
  ruled out for the game on the first start.
- **One change at a time (beta.14)**: CachyPlay asks before a second change goes in before the game
  has started, and the status names every change being tested together.
- **"Black screen" (beta.14)** in What happened?, counted as a problem even without a driver crash.

### Fixed
- Constant refreshing (beta.14): the app no longer redraws every few seconds because Steam writes to
  its console log; only games starting or ending, crashes and changes count. While a game runs,
  only the "Playing now" card ticks over, and opened starts stay open.
- Start records (beta.14): one-start fixes (detailed Proton log, performance recording) come off when
  the start begins, so they never stay on; the GPU logger takes short readings from a thread, so
  nothing can be left running; reports use Steam's end time when CachyPlay's record wasn't finished;
  CachyPlay's log notes every start and how it ended.
- Short starts (beta.14): a start that closed early without a crash no longer counts as a failure for
  a fix or a Proton switch; finished starts count their real play time (170 s showed as 0).
- Other games' fixes (beta.14): only mentioned for similar games (same Unity version and graphics
  mode, or same NVIDIA hang and translation layer), with the reason, and never above Possible.
- NVIDIA advice (beta.14): says per game whether the raw-access-chains switch is the confirmed case
  (Direct3D 11 through DXVK) or only reported (Direct3D 12 through vkd3d). A game that only runs with
  that NVIDIA feature off now counts as evidence toward the driver, and the NVIDIA report says so.
- Driver timeline (beta.14): ignores kernel-module rebuilds (same version, new release) and games
  first played after the update.
- Reports (beta.14): the "several games" section says where each game stands; game update times are
  in local time (they were UTC); Proton names are plain ("GE-Proton11-11"); "Share that this worked"
  only appears once a fix reaches "Works with a fix" or you confirm it.

## [0.1.0-beta.13]

Everything from beta.12, plus the test fix.

### Fixed
- Tests and launch helper (beta.13): starting a program that was written a moment earlier no longer
  fails with "Text file busy"; it waits a moment and tries again. This made one test fail on GitHub
  and kept beta.12 from being published.

## [0.1.0-beta.12]

Status steps, live updates, Try these settings, Steam handling, Find the cause, GPU logging; never published because a test failed on GitHub.

### Added
- **Status steps (beta.12)**: Testing the fix → Seems to work → Works with a fix, naming the fix.
  A clean run is twice the longest recent crash time (10–60 minutes); "Works with a fix" needs 3
  clean runs, or 2 adding up to an hour. Crashes from before the fix no longer keep a game red, every
  start in Steam's log counts (CachyPlay on or off), and a crash in the last seconds of a start counts
  against it. Online-only problems count only online starts.
- **Live updates (beta.12)**: the app refreshes by itself when a game starts, ends or crashes, shows
  "Playing now, 12 of 18 min", and follows Steam opening, closing ("Steam is closing…") or hiding in
  the tray.
- **Try these settings (beta.12)**: per-game settings and game options applied at launch, without
  touching Steam's launch options. Works with Steam open, and counts as a tested change.
  `cachyplay try <appid> "..."`.
- **Steam handling (beta.12)**: turning CachyPlay on or off, switching Proton and resetting Windows
  files wait for Steam to close and then happen by themselves; **Close Steam for me** and **Open
  Steam**; **Put CachyPlay back** when its part of the launch options was replaced in Steam.
- **Recent starts timeline (beta.12)**: plain outcomes, crashes inside their starts, what was on
  for each start, clean-run progress, dividers for fixes, Proton switches, driver and game updates,
  details on click, and **What happened?** (ran fine, stutter, glitches, crashed, network lag;
  online or offline).
- **Find the cause (beta.12)**: the tests in order with what's ruled out, including settings tried in
  Steam's launch options. Confidence labels Likely / Possible / Long shot that move with the
  evidence, "what would prove it" on each suggestion, and the last remaining suspect rising.
- **New suggestions (beta.12)**: fresh shader cache (with Undo), NVIDIA raw-access-chains off for Xid
  109 hangs, performance recording (MangoHud, one start), "it only happens online", **Big step: go
  back to the previous NVIDIA driver** (only when the evidence fits and the old driver is in pacman's
  cache; never automatic; undo first), and **Report it to NVIDIA** after the same error 3 times, with
  ready-made text. Fixes that worked for another game on this PC are offered with that evidence.
- **GPU log (beta.12)**: temperature, power and clocks every 2 seconds while a game runs, summed up
  in bug reports ("cool and steady", "waiting on stuck work", or "hot").
- **Driver timeline (beta.12)**: "first crash came 4 days after nvidia-utils 620.73.04 was installed;
  it ran 3 times before without driver errors", in reports and the driver suggestion.

### Fixed
- Window icon (beta.12): the title bar and taskbar show the CachyPlay icon instead of KDE's white
  "W". The menu entry is now named after the app's ID (plus a hidden alias), and the app fixes up
  older installs by itself.
- Bug reports (beta.12): a Proton log from an earlier start is labelled as such; the detailed Proton
  log is written to CachyPlay's own folder (so proton-cachyos logs are found) and turns itself off
  after one start; reports say when CachyPlay was off and how many newer starts ran without it;
  crash lists in another game's report say "none of these are from this game"; status, timeline,
  GPU log and performance recording are included.
- Advice (beta.12): a setting after `%command%` is no longer called "does nothing" when CachyPlay
  applies it anyway. The "Keep these settings" line moves misplaced settings in front without
  duplicates and warns that pasting it turns CachyPlay off.
- Dependabot removed (beta.12): one CI row on main and one Release row per version tag in Actions;
  `cargo audit` in CI still fails on libraries with known security problems.

## [0.1.0-beta.11]

Graphics card vs built-in chip, crash history across restarts, accurate bug reports, automatic releases.

### Added
- **Use the graphics card (beta.11)**: on PCs that also have a graphics chip built into the
  processor or motherboard, CachyPlay points the games it's on for at the graphics card (NVIDIA:
  PRIME offload settings; AMD/Intel cards: Mesa's device selection; DirectX games through DXVK and
  VKD3D too). On by default, with a switch per game. Settings you set yourself win.
- **Which chip each start used (beta.11)**: shown in the game's History, and the game page says so
  near the top if a game ran on the built-in chip.
- **Monitor check (beta.11)**: the PC check warns when the monitor is plugged into the motherboard
  instead of the graphics card. Laptops are recognised and get a note instead.
- **Crash history across restarts (beta.11)**: graphics driver crashes are remembered for 30 days.
  Before, the kernel log only reached back two starts of the PC.
- **Fuller general bug reports (beta.11)**: every game and its state, PC check and self-test
  results, the driver and kernel update timeline, hardware hints (like a USB device that fails to
  start every time), and every installed graphics and gaming package.
- **Delete old copies of Windows files (beta.11)** set aside by resets, with the space they use; the
  PC check says how much space they take. `cachyplay reset-prefix all --delete-kept`.
- **Switch to Stable now (beta.11)**: on a beta that's newer than the newest stable, choosing Stable
  offers to install that stable version straight away. `cachyplay update --to-stable`.
- **Automatic releases (beta.11)**: pushing a new version number to GitHub tests, tags and
  publishes it by itself. Nothing is published if a test fails, and a version that would rank below
  an existing release is refused.

### Fixed
- 32-bit driver check (beta.11): no more "32-bit AMD driver missing" on PCs with an NVIDIA card and
  a Ryzen processor's built-in graphics. It now checks the driver library and pacman's records
  instead of a file name Mesa changed, and only for the chip games draw on.
- Bug reports (beta.11) no longer blank out version numbers that look like network addresses, and
  now hide Steam's device ID and lobby IDs. Harmless kernel messages are left out.
- Restore all and Uninstall (beta.11) put back any Proton version CachyPlay switched (or keep it, with
  "Keep the settings"), keep the "Use the graphics card" settings with "Keep the settings", and
  say where old copies of Windows files are.
- Updates (beta.11) never offer a release that has no download attached.
- Theme (beta.11): "Follow my desktop" reads the desktop's own setting, and is dark when it doesn't
  say (before, it often turned light).

## [0.1.0-beta.10]

Crash times no longer depend on the PC's time zone; dependency updates.

### Fixed
- Crash times (beta.10) are kept as the wall-clock time they were written, like Steam's own log,
  instead of being converted to the PC's current time zone. Before, a time-zone or daylight-saving
  change could stop crashes from lining up with the game that was running; it also made two tests
  fail on GitHub's UTC machines. Tests now also run in another time zone in CI.
- Dependencies updated (beta.10): zip 9, toml 1, base64 0.23, minisign-verify 0.3,
  actions/checkout v7, action-gh-release v3.

## [0.1.0-beta.9]

Plain-language diagnosis, Fix it, PC check, Proton history, settings page, themes.

### Added
- **Three-line summary (beta.9)** at the top of every game: what happened, why (with how sure
  CachyPlay is: Likely, Possible or Not sure yet), and what to do. One **Fix it** button applies the
  most likely one-click fix, and says what it will try.
- **Traffic lights (beta.9)** in the game list: green runs fine, yellow works with (or is trying) a
  fix, red not working, grey not played lately.
- **"Did it work?" (beta.9)**: after playing with a fix, CachyPlay asks once. The answer beats its
  own guess and decides the next suggestion. While a fix is being tried, no other fix is stacked.
- **Learning from games that work (beta.9)**: a comparison card puts a broken game next to games
  that ran long and clean on the same PC (Proton version, graphics mode, launch options), and
  offers settings a working game uses, one at a time.
- **Proton history (beta.9)**: which Proton each start used and how it went; one-click switch with
  Undo; "you've tried 3 versions, switching won't help"; help installing proton-cachyos or
  GE-Proton when they're missing.
- **Game-update detection (beta.9)**: when a game broke right after its own update and other
  games still run fine, CachyPlay says so instead of blaming the driver.
- **Unity tips (beta.9)**: reads the game's own log; suggests trying `-force-d3d12` /
  `-force-vulkan` for Direct3D 11 games that crash, and turning off the game's own frame
  generation.
- **Anti-cheat warning (beta.9)** before anyone tries fixes that can't work.
- **PC check (beta.9)**: games on NTFS drives, missing 32-bit drivers, two graphics chips, NVIDIA
  mode-setting, game performance mode, ntsync, memory map limit. Problems show as a banner with a
  command to copy. Also in `cachyplay doctor`.
- **Reset the game's Windows files (beta.9)** (Proton prefix): set aside, never deleted, with Undo.
  Also `cachyplay reset-prefix <appid> [--undo]`.
- **Tell the developer (beta.9)**: a short, specific report (version, when it broke, driver errors,
  graphics mode, Proton versions tried, games that work) with Copy and a link to the game's Steam
  discussions. **Share that this worked** opens a prefilled GitHub issue for fixes that helped.
- **Optional ProtonDB rating (beta.9)**, off by default; only the game's number is sent; kept a week.
- **Settings page (beta.9)** with a sidebar (Updates, PC check, Display, Privacy, OBS, your game
  settings, self-test, restore and uninstall), **light theme**, **KDE accent color**, and
  **big-screen mode** with controller support for the TV / Big Picture.
- **Self-test (beta.9)**: Settings → About & self-test, or `cachyplay doctor`.

### Changed
- Every change to Steam's files is checked after writing: if anything other than the intended
  setting changed, or the file doesn't read back as written, the original is put back.
- If Steam's settings file is in a format CachyPlay doesn't know, it changes nothing and keeps only
  its read-only features until an update supports it.
- A copy of CachyPlay's settings is kept before a new version first uses them.
- Launch records and logs are trimmed so they never fill a drive (bug reports are never deleted).
- The background update check asks GitHub at most once a day; every feature but updates works offline.
- Optional release signing (minisign): once a key is set up, unsigned updates are refused.
- Tests for the launch helper's speed and every way it could fail, for your real Moon Sweepers case,
  for Steam libraries with spaces and symlinks; CI on an Arch-based system; dependency audit and
  automatic dependency updates; `scripts/release-check.sh`, RELEASING.md and SUPPORT.md.

### Fixed
- Launches are recorded when they start (beta.9), so a game that hangs after a GPU crash shows as
  "running or stopped responding" instead of "CachyPlay isn't turned on".
- Steam libraries listed through a symlink are no longer counted twice (beta.9).

## [0.1.0-beta.8]

Installer falls back to the newest beta; OBS test fix.

### Fixed
- Installer (beta.8): when no stable release exists yet, it installs the newest beta instead of
  stopping with "Couldn't find a CachyPlay release", and its error now says why nothing was found.
- Tests (beta.8): the OBS capture test no longer fails on PCs that have obs-vkcapture installed.

## [0.1.0-beta.7]

One-command installer, working update button, OBS game capture.

### Added
- One-command installer (beta.7): `sh install.sh` in the unzipped folder. It downloads the
  ready-made build of that version from GitHub Releases (checksum-checked), or builds it on your PC
  if there isn't one, after asking to install the build tools. Also works piped from `gh api` with
  nothing downloaded, and inside release downloads. Opens CachyPlay when done.
- OBS game capture (beta.7): a switch per game (game → Settings tab) or for every game, which
  starts games through `obs-gamecapture` so OBS's Game Capture source records just the game.
  Skipped if obs-vkcapture isn't installed, kept on uninstall with "Keep the settings",
  `cachyplay obs <appid|all> on|off` in the terminal.

### Fixed
- Updates (beta.7): Settings → Updates now has an **Update to v…** button (before, it only said an
  update existed). Beta builds follow the Beta channel until you pick one, so they see newer betas;
  on Stable, a newer beta is offered with **Switch to Beta and update**. When nothing has been
  published on GitHub yet, it says so instead of claiming you're up to date.

## [0.1.0-beta.6]

New layout: game list on the left, one clear status and button per game, tabs.

### Added
- New app layout (beta.6): a searchable game list on the left with crashing games pinned under
  "Needs attention"; each game opens with one plain sentence about its state and one main button
  (for example "Apply recommended fix"); Overview, Fixes, Settings and History tabs; icon buttons for
  bug reports and settings; a banner when the graphics driver crashed in several games, which points
  at the driver or a shared add-on rather than the games. Arrow keys move through the game list and tabs.

## Earlier betas (entries from before versions were tagged)

### Added
- `cachyplay worked <appid> <fix> yes|no` answers "Did it work?" from the terminal.
- Desktop app (`cachyplay-gui`, Tauri 2): game library with Steam cover art and status badges, a
  launch-path view, a before/after changes table with plain-English reasons, an on/off switch per game,
  a crash card after failed launches, one-click bug reports, Install, Restore all, and Uninstall.
- Core engine (`cachyplay-core`) and command-line tool (`cachyplay`).
- Native Steam discovery: libraries, installed games, logged-in account (per-account handling).
- Byte-preserving `localconfig.vdf` editing with snapshots, atomic writes, verification and 5 rotating backups.
- `apply` / `undo` / `restore-all`: adds a fail-open launch wrapper while keeping the user's own launch options.
- Launch wrapper `cachyplay run`: applies fix files, records runtime and exit code, falls back to an unmodified launch on any error.
- Fix-file format (schema 1) with a fixed list of actions, allowed-variable list and hardware conditions.
- Detection of user tweaks: renamed files/folders, drop-in DLL and ASI mods, own launch options.
- Timestamped, redacted bug report zip on the Desktop with known crash-pattern matching.
- `install` copies a downloaded build to `~/.local/bin`; `uninstall` restores every game first.
- Refuses to edit games while Steam is running, under Flatpak Steam, or when not installed.
- Updates from GitHub Releases with a Stable or Beta channel: two clicks in the app, or `cachyplay update`.
  Downloads are checked against SHA-256 checksums and test-run before installing; the previous version
  is kept for one-click roll back. AUR installs show the paru command instead.
- Bug reports screen: list of saved reports, general (not game-specific) reports, link to GitHub issues.
- Desktop notification when a game closes early.
- Bug reports name the game that crashed: GPU driver errors in the kernel log are matched against
  Steam's record of which game was running, and CachyPlay's own launches. A general report is filed
  under the most recently crashed game automatically.
- Bug reports list GPU crashes newest first, explain NVIDIA Xid codes in plain English, and flag when
  several different games hit driver errors (a driver or system problem, not one broken game).
- Game reports include the game's Unity `Player.log`, when Steam last updated the game, which Proton
  version it uses, the kernel log from the previous boot, recent driver upgrades from pacman's log,
  the full Vulkan GPU list and loaded Vulkan layers.
- Suggested fixes: CachyPlay works out what to try from GPU crashes, which games were affected,
  Vulkan add-ons loaded into every game, driver upgrades, game updates and the game's own logs. No AI
  and no internet: fixed rules, each showing the evidence behind it. Fixes for one game apply with
  one click and can be undone; system-wide steps (driver rollback, GPU clocks) are explained, never
  done automatically. CachyPlay tracks whether a fix worked after the next launch. Also in bug
  reports and `cachyplay suggest` / `cachyplay fix`.
- Detects always-on third-party Vulkan add-ons (implicit layers) from their manifests and can turn
  them off for one game (`VK_LOADER_LAYERS_DISABLE`).
- "Crashed recently" badge and crash card for games the GPU driver crashed in, even when CachyPlay
  isn't turned on for them.
- "Your game settings" in Settings, and on each game: every setting CachyPlay applies, written as a
  Steam launch-options line you can copy, plus "Save a copy to Desktop" (`CachyPlay game settings.txt`).
  Also `cachyplay settings [--export]`.
- Uninstall can keep the settings that made your games work: each game's settings are written straight
  into its Steam launch options (no CachyPlay needed) and a copy is saved to the Desktop. On by
  default in the app; `cachyplay uninstall --keep-settings` in the terminal.

### Changed
- **Undo for Keep this fix in Steam stays available after CachyPlay is switched back on
  (beta.21)**, and the switch is disabled while another change for the game waits for Steam.

### Fixed
- Driver downgrades appear in the driver timeline (pacman's "downgraded" lines).
- The driver-update list includes every NVIDIA package (nvidia-utils, lib32-nvidia-utils,
  nvidia-settings, …), Mesa's Vulkan drivers and CachyOS kernels with NVIDIA modules (beta.9).
- Bug reports no longer contain MAC addresses, IP addresses or the GPU's unique ID, and firewall log
  lines are left out entirely.
- General reports no longer say "this game"; duplicate package lines removed.
- Steam account detection when several account folders exist and none is marked "most recent".
  Uninstall and "Restore all games" no longer need the current account at all.

## Not yet included

- Tested fix files. The bundled Halo Infinite file (`recipes/1240440.toml`) is only an example of
  the format with general, low-risk settings: it isn't a confirmed fix, and its comments now say
  what was tried for Halo's online Xid 109 crashes without success.
