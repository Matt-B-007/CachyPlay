#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# Every check CI runs, in the same order with the same flags. GitHub's CI calls this script and
# nothing else for its checks, and StowLock runs it before pushing, so a pass here means a pass
# there.
#
#   sh scripts/check.sh          all checks
#   sh scripts/check.sh tests    only the tests (the Arch Linux CI job)
#   sh scripts/check.sh window   only the window walk-through (needs Kirigami)
#
# Exit codes: 0 = every check passed, 1 = a check failed, 3 = only tools are missing (all of them
# are listed first, with the command that installs them). You don't need any of this to install
# or use CachyPlay; it's for making releases.
set -eu
cd "$(dirname "$0")/.." || exit 1

# CI installs exactly this shellcheck and names it in $SHELLCHECK (its full path); then that one is
# used and must be this version. Without $SHELLCHECK (a PC, or a runner that skipped GitHub's
# install step), the shellcheck found on PATH is used and another version is only a note.
SHELLCHECK_VERSION=0.11.0
SHELLCHECK_BIN="${SHELLCHECK:-shellcheck}"
PART="${1:-all}"

if [ -t 1 ] && [ -z "${NO_COLOR:-}" ]; then
    BLUE=$(printf '\033[1;36m')
    RED=$(printf '\033[1;31m')
    GREEN=$(printf '\033[1;32m')
    YELLOW=$(printf '\033[1;33m')
    OFF=$(printf '\033[0m')
else
    BLUE=""
    RED=""
    GREEN=""
    YELLOW=""
    OFF=""
fi

step() { printf '\n%s==>%s %s\n' "$BLUE" "$OFF" "$*"; }
note() { printf '%sNote:%s %s\n' "$YELLOW" "$OFF" "$*"; }
fail() {
    printf '%sCheck failed:%s %s\n' "$RED" "$OFF" "$*" >&2
    exit 1
}
have() { command -v "$1" >/dev/null 2>&1; }

# ---------- 1. Every tool first, so all missing ones are listed at once ----------
MISSING_PACMAN=""
MISSING_OTHER=""
missing() { # missing "<what>" "<Arch package>" "<other way to install>"
    printf '  - %s\n' "$1" >&2
    case " $MISSING_PACMAN " in
    *" $2 "*) ;;
    *) MISSING_PACMAN="$MISSING_PACMAN $2" ;;
    esac
    [ -z "$3" ] || MISSING_OTHER="$MISSING_OTHER
    $3"
}

check_tools() {
    found_missing=0
    say_missing() {
        if [ "$found_missing" = 0 ]; then
            printf '%sMissing tools:%s\n' "$RED" "$OFF" >&2
            found_missing=1
        fi
        missing "$@"
    }
    have cargo || say_missing "cargo (Rust)" rustup "Other systems: https://rustup.rs"
    if have cargo && [ "$PART" = all ]; then
        cargo clippy --version >/dev/null 2>&1 || say_missing "clippy" rustup "rustup component add clippy"
        cargo fmt --version >/dev/null 2>&1 || say_missing "rustfmt" rustup "rustup component add rustfmt"
    fi
    have cc || say_missing "a C compiler" base-devel ""
    # The window: Qt 6 (qmake6 finds it) and its QML compiler.
    { have qmake6 || [ -x /usr/lib/qt6/bin/qmake ] || [ -n "${QMAKE:-}" ]; } || say_missing "Qt 6 (for the desktop app)" qt6-base "Ubuntu/Debian: qt6-base-dev"
    { [ -x /usr/lib/qt6/qmlcachegen ] || [ -x /usr/lib/qt6/bin/qmlcachegen ] || [ -x /usr/lib/qt6/libexec/qmlcachegen ] || [ -n "${QMAKE:-}" ]; } || say_missing "Qt Quick (for the desktop app)" qt6-declarative "Ubuntu/Debian: qt6-declarative-dev"
    have zstd || say_missing "zstd (update tests)" zstd ""
    if [ "$PART" = all ]; then
        # A shellcheck named by the workflow that isn't there is the workflow's mistake, not a
        # missing package.
        [ -z "${SHELLCHECK:-}" ] || [ -x "$SHELLCHECK" ] || fail "SHELLCHECK is set to $SHELLCHECK, which isn't there (see the workflow's install step)"
        have "$SHELLCHECK_BIN" || say_missing "shellcheck" shellcheck "Other systems: pip install shellcheck-py==$SHELLCHECK_VERSION.1"
        have cargo-audit || say_missing "cargo-audit" cargo-audit "Other systems: cargo install cargo-audit --locked"
        have cargo-deny || say_missing "cargo-deny" cargo-deny "Other systems: cargo install cargo-deny --locked"
    fi
    if [ "$found_missing" = 1 ]; then
        printf '\nInstall them on CachyOS / Arch with:\n    sudo pacman -S --needed%s\n' "$MISSING_PACMAN" >&2
        [ -z "$MISSING_OTHER" ] || printf '%s\n' "$MISSING_OTHER" | sed '/^$/d' >&2
        printf '(rustup replaces Arch'"'"'s "rust" package; it reads rust-toolchain.toml.)\n' >&2
        exit 3
    fi
}

# ---------- 2. The checks ----------

# install.sh, uninstall.sh, get.sh and everything in scripts/ and tools/ that exists
# (Python ones aside).
shell_scripts() {
    for f in install.sh uninstall.sh get.sh scripts/* tools/*; do
        case "$f" in *.py) continue ;; esac
        if [ -f "$f" ]; then
            printf '%s\n' "$f"
        fi
    done
}

check_shell_scripts() {
    step "Check shell scripts (sh -n / bash -n + shellcheck, every severity)"
    got=$("$SHELLCHECK_BIN" --version | sed -n 's/^version: //p')
    if [ "$got" != "$SHELLCHECK_VERSION" ]; then
        # The pinned install (GitHub's workflow sets $SHELLCHECK) must be the pinned version;
        # anywhere else it's only a note.
        [ -z "${SHELLCHECK:-}" ] || fail "CI must use shellcheck $SHELLCHECK_VERSION, found $got at $SHELLCHECK"
        note "shellcheck $got here; CI uses $SHELLCHECK_VERSION. Results usually match."
    fi
    for f in $(shell_scripts); do
        case "$(head -n 1 "$f")" in
        *bash*)
            bash -n "$f" || fail "$f has a syntax error"
            "$SHELLCHECK_BIN" -s bash --severity=style "$f" || fail "shellcheck found problems in $f"
            ;;
        *)
            sh -n "$f" || fail "$f has a syntax error"
            "$SHELLCHECK_BIN" -s sh --severity=style "$f" || fail "shellcheck found problems in $f"
            ;;
        esac
        echo "ok  $f"
    done
}

# Every source file states its licence (GPL-3.0-or-later) in an SPDX line.
check_licence_lines() {
    step "Check every source file has its licence line (SPDX-License-Identifier: GPL-3.0-or-later)"
    missing_spdx=$(find . \( -path ./target -o -path ./.git -o -path '*/gen' -o -path '*/fixtures' \) -prune -o \
        -type f \( -name '*.rs' -o -name '*.js' -o -name '*.css' -o -name '*.html' -o -name '*.sh' -o -name '*.yml' -o -name '*.qml' -o -name '*.cpp' -o -name '*.h' -o -name '*.py' \) \
        -print | while read -r f; do
        grep -q 'SPDX-License-Identifier: GPL-3.0-or-later' "$f" || printf '%s\n' "$f"
    done)
    [ -z "$missing_spdx" ] || fail "these files have no SPDX licence line:
$missing_spdx"
    echo "ok  every source file"
}

check_format() {
    step "Check Rust formatting (cargo fmt --check)"
    cargo fmt --all --check || fail "the code isn't formatted: run cargo fmt --all"
}

check_lints() {
    step "Check Rust lints (cargo clippy, warnings are errors)"
    cargo clippy --workspace --all-targets --locked -- -D warnings || fail "clippy found problems (above)"
}

run_tests() {
    step "Run all tests (cargo test)"
    cargo test --workspace --locked || fail "a test failed (above)"
    step "Run all tests in another time zone (TZ=Asia/Tokyo; times must not depend on where the PC is)"
    TZ=Asia/Tokyo cargo test --workspace --locked || fail "a test failed in another time zone (above)"
    run_tests_as_on_a_pc
    run_tests_months_ahead
}

# The tests once more as a CachyOS PC in the US has it: Pacific time, proton-cachyos installed for
# the whole PC, and none of this shell's own settings. Failures that only showed there used to
# reach the upload.
run_tests_as_on_a_pc() {
    step "Run all tests as on a CachyOS PC (Pacific time, proton-cachyos installed, bare environment)"
    tools="$PWD/target/system-tools/proton-cachyos-slr"
    mkdir -p "$tools"
    printf '"compatibilitytools"\n{\n "compat_tools"\n {\n  "proton-cachyos-slr"\n  {\n   "install_path" "."\n   "display_name" "proton-cachyos-slr"\n  }\n }\n}\n' >"$tools/compatibilitytool.vdf"
    printf '1792000000 proton-cachyos-11.0-20261015-slr\n' >"$tools/version"
    : >"$tools/proton"
    # Only what cargo and the window's build need is passed on.
    set -- "PATH=$PATH" "HOME=$HOME" "TZ=America/Los_Angeles" \
        "CACHYPLAY_SYSTEM_TOOLS=$PWD/target/system-tools" \
        "CACHYPLAY_TEST_OS_RELEASE=$CACHYPLAY_TEST_OS_RELEASE"
    [ -z "${QMAKE:-}" ] || set -- "$@" "QMAKE=$QMAKE"
    [ -z "${CARGO_HOME:-}" ] || set -- "$@" "CARGO_HOME=$CARGO_HOME"
    [ -z "${RUSTUP_HOME:-}" ] || set -- "$@" "RUSTUP_HOME=$RUSTUP_HOME"
    [ -z "${RUSTUP_TOOLCHAIN:-}" ] || set -- "$@" "RUSTUP_TOOLCHAIN=$RUSTUP_TOOLCHAIN"
    [ -z "${LD_LIBRARY_PATH:-}" ] || set -- "$@" "LD_LIBRARY_PATH=$LD_LIBRARY_PATH"
    env -i "$@" cargo test --workspace --locked || fail "a test failed as on a CachyOS PC (above)"
}

# And with the date five months on: test data must not go out of date. Needs faketime (GitHub's
# Ubuntu run has it); only the tests see the later date, not the compiler.
run_tests_months_ahead() {
    if ! have faketime; then
        note "skipped the tests with a later date: faketime isn't installed (GitHub runs them)"
        return 0
    fi
    step "Run the core tests with the date five months ahead (test data must not go out of date)"
    # Skipped: it compares a file's time with the date, and the file's time isn't moved.
    CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER="faketime -f +150d" \
        cargo test --workspace --locked --lib --bins -- --skip settings_files_are_migrated_and_backed_up ||
        fail "a test failed with a later date (above)"
}

check_licences() {
    step "Check every dependency's licence works with GPL-3.0-or-later (cargo deny)"
    cargo deny --locked check licenses || fail "a dependency's licence isn't allowed (see deny.toml)"
}

check_audit() {
    step "Check dependencies for known security problems (cargo audit)"
    cargo audit || fail "cargo audit found a security problem in a dependency (above)"
}

check_release_build() {
    step "Release build passes its own quick self-test (what the updater runs before installing)"
    cargo build --release --locked -p cachyplay -p cachyplay-gui || fail "the release build failed"
    ./target/release/cachyplay --self-test --quick || fail "the release build fails its quick self-test"
    ./target/release/cachyplay-gui --self-test --quick || fail "the desktop app fails its quick self-test"
}

# The window itself, with Plasma's real Kirigami: open it with the demo games, go through every
# page and dialog, and fail on any QML error. Needs kirigami and qqc2-desktop-style;
# skipped (with a note) where they aren't installed, such as the Ubuntu CI.
# One walk through every page. $1 says how ("normal text", "text 1.5x larger"); the rest are
# extra environment settings. Layout problems (overlaps, spills) and QML errors fail it.
walk_window() {
    how=$1
    shift
    demo=$(mktemp -d)
    ./target/release/examples/make-demo "$demo" >/dev/null || fail "couldn't make the demo games"
    rc=0
    # Warnings must show whatever the PC's own Qt logging settings say (QT_LOGGING_RULES wins
    # over qtlogging.ini), and go to this log: Arch's Qt sends them to the system journal when
    # they aren't going to a terminal, unless QT_FORCE_STDERR_LOGGING is set. The walk ends with
    # exit code 0 only when it went through every page.
    env HOME="$demo" XDG_CONFIG_HOME="$demo/.config" XDG_DATA_HOME="$demo/.local/share" \
        XDG_STATE_HOME="$demo/.local/state" XDG_RUNTIME_DIR="$demo" \
        CACHYPLAY_KERNEL_LOG_FILE="$demo/kernel.log" CACHYPLAY_PROC_ROOT="$demo/proc" \
        CACHYPLAY_NO_FIX_PACKS=1 QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 \
        QT_LOGGING_RULES="*.debug=false;*.warning=true" \
        "$@" timeout 300 ./target/release/cachyplay-gui --check-window >"$demo/window.log" 2>&1 || rc=$?
    grep "qrc:/qt/qml/CachyPlay/" "$demo/window.log" >&2 || true
    # The whole log is kept for reading: target/window-check-<how>.log.
    keep="target/window-check-$(printf '%s' "$how" | tr -c 'A-Za-z0-9' '-').log"
    cp "$demo/window.log" "$keep" 2>/dev/null || keep="(not saved)"
    # StowLock and CI summaries keep only the first line of a failure, so every detail goes on that
    # one line: each different problem once (the same item on several pages and widths is one),
    # joined with " | ".
    one_line() { awk 'NF' | sed 's/^ *//' | sort -u | head -n "$1" | paste -sd '|' - | sed 's/|/ | /g'; }
    errors=$(grep -E "qrc:/qt/qml/CachyPlay/.*(Error|is not a type|unavailable|is not defined|is not a function|Cannot (assign|read|call)|Unable to assign|Non-existent|failed)" "$demo/window.log" | sed 's/^.*qrc:\/qt\/qml\/CachyPlay\///' | one_line 6 || true)
    layout=$(grep -o "layout problem.*" "$demo/window.log" | sed 's/^layout problem ([^)]*): //' | one_line 6 || true)
    pages=$(grep -o "layout problem ([^,]*" "$demo/window.log" | sed 's/^layout problem (//' | sort -u | paste -sd ',' - | sed 's/,/, /g' || true)
    count=$(grep -o "layout problem.*" "$demo/window.log" | sed 's/^layout problem ([^)]*): //' | sort -u | wc -l | tr -d ' ')
    rm -rf "$demo"
    if [ "$rc" = 4 ] && [ -z "$layout" ]; then
        layout="the details didn't reach the log; they're in: journalctl --user -n 300 -o cat | grep 'layout problem'"
    fi
    if [ "$rc" = 4 ]; then
        fail "with $how, $count part(s) of the window overlap or don't fit (on: $pages): $layout. Full log: $keep"
    fi
    if [ "$rc" != 0 ]; then
        why="with $how, it didn't finish (exit $rc: 124 means it stopped part-way, 3 means it couldn't load)"
        [ -z "$errors" ] || why="$why. QML errors: $errors"
        fail "$why. Full log: $keep"
    fi
    [ -z "$errors" ] || fail "with $how, the window printed QML errors: $errors. Full log: $keep"
}

check_window() {
    step "Open the window and go through every page at three widths (QML errors and overlaps fail)"
    if [ ! -d /usr/lib/qt6/qml/org/kde/kirigami ]; then
        echo "skipped: Kirigami (kirigami, qqc2-desktop-style) isn't installed here"
        return 0
    fi
    # The demo games (examples/make-demo.rs), linked to the release command-line app.
    cargo build --release --locked -p cachyplay --example make-demo || fail "couldn't build the demo games generator"
    walk_window "normal text"
    # Text half as big again (as with a larger font setting): what fits only at one size shows up.
    walk_window "text 1.5x larger" CACHYPLAY_TEXT_SCALE=1.5
    # On another system the window is one screen saying CachyPlay is made for CachyOS.
    walk_window "another system (not CachyOS), text 1.5x larger" CACHYPLAY_TEST_OS_RELEASE="$PWD/target/os-release-arch" CACHYPLAY_TEXT_SCALE=1.5
    echo "ok  every page opened, nothing overlaps, at normal and larger text, and on another system"
}

# CachyPlay runs only on CachyOS. These checks also run on Ubuntu and Arch (GitHub), so the
# programs and tests they start are told this is CachyOS, through a file only the checks write.
mkdir -p target
printf 'NAME="CachyOS Linux"\nPRETTY_NAME="CachyOS"\nID=cachyos\nID_LIKE=arch\n' >target/os-release-cachyos
printf 'NAME="Arch Linux"\nPRETTY_NAME="Arch Linux"\nID=arch\n' >target/os-release-arch
CACHYPLAY_TEST_OS_RELEASE="$PWD/target/os-release-cachyos"
export CACHYPLAY_TEST_OS_RELEASE

case "$PART" in
all | tests | window) ;;
*)
    printf 'Unknown part %s (use: all, tests, window)\n' "$PART" >&2
    exit 1
    ;;
esac

check_tools
# The window's build finds Qt through qmake; qmake6 is Qt 6's (plain qmake can be Qt 5's).
if [ -z "${QMAKE:-}" ] && have qmake6; then
    export QMAKE=qmake6
fi
# The build library runs qmake with every setting cleared, the language too, and Qt then warns about
# it in the system log each time. This passes everything on and only sets the language.
if real_qmake=$(command -v "${QMAKE:-}"); then
    mkdir -p target
    printf '#!/bin/sh\nLC_ALL=C.UTF-8 exec "%s" "$@"\n' "$real_qmake" >target/qmake-utf8
    chmod +x target/qmake-utf8
    export QMAKE="$PWD/target/qmake-utf8"
fi
case "$PART" in
tests)
    run_tests
    ;;
window)
    step "Build the desktop app (release)"
    cargo build --release --locked -p cachyplay-gui || fail "the release build failed"
    check_window
    ;;
all)
    check_shell_scripts
    check_licence_lines
    check_format
    check_lints
    run_tests
    check_licences
    check_audit
    check_release_build
    check_window
    ;;
esac

printf '\n%sAll checks passed.%s\n' "$GREEN" "$OFF"
