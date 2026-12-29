// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

// Where CachyPlay stands on updates, in one line, and the one button that goes with it.
Para {
    id: line
    property var u: null
    readonly property var info: {
        const u = line.u
        if (App.checkingUpdates) return { text: "Checking for updates…", tint: "" }
        if (!u) return { text: "", tint: "" }
        if (u.error) return { text: u.error, tint: "bad" }
        if (u.available && u.latest)
            return { text: u.latest.tag + " is available. You have v" + u.current + ".", tint: "new", label: "Update to " + u.latest.tag,
                     run: () => App.ui.openUpdateDialog({}) }
        if (u.newer_beta)
            return { text: "You have the newest Stable version (v" + u.current + "). A newer " + Words.versionKind(u.newer_beta.tag).toLowerCase() + ", " + u.newer_beta.tag + ", is out.", tint: "new",
                     label: "Switch to Beta and update", run: () => App.setChannel("beta").then(() => App.ui.openUpdateDialog({})) }
        if (u.stable_now && u.kind === "user")
            return { text: "You're on " + Words.versionKind(u.current).toLowerCase() + " v" + u.current + ", which is newer than the newest Stable version (" + u.stable_now.tag + "). You'll get Stable updates from the next one on, or switch now.",
                     tint: "new", label: "Switch to Stable now (" + u.stable_now.tag + ")", run: () => App.ui.openUpdateDialog({ toStable: true }) }
        if (u.skipped && u.latest)
            return { text: "You chose to skip " + u.latest.tag + ". You have v" + u.current + "; the next version will be offered.", tint: "",
                     label: "Install " + u.latest.tag + " anyway",
                     run: () => App.call("skip_version", { tag: null }).catch(() => {}).then(() => App.checkUpdates(false)).then(() => App.ui.openUpdateDialog({})) }
        if (u.no_releases) return { text: "You have v" + u.current + ". No CachyPlay release has been published on GitHub yet, so there's nothing to update to.", tint: "" }
        return { text: "You have the newest " + Words.channelName[u.channel] + " version (v" + u.current + ").", tint: "good" }
    }
    readonly property var action: info.run || null
    readonly property string actionLabel: info.label || ""
    say: info.text
    strong: info.tint !== ""
    color: info.tint === "bad" ? Colors.bad : info.tint === "good" ? Colors.good : info.tint === "new" ? Colors.accent : Colors.text
}
