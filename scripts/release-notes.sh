#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# Print a version's section of CHANGELOG.md, for its page on GitHub. Fails when there is none.
# Usage: release-notes.sh VERSION
set -eu
ver="${1:?usage: release-notes.sh VERSION}"
ver="${ver#v}"
notes=$(awk -v want="## [$ver]" '
    /^## \[/ { on = (index($0, want) == 1); next }
    on' "$(dirname "$0")/../CHANGELOG.md")
if [ -z "$(printf '%s' "$notes" | tr -d '[:space:]')" ]; then
    echo "CHANGELOG.md has no section for $ver." >&2
    exit 1
fi
printf '%s\n' "$notes"
