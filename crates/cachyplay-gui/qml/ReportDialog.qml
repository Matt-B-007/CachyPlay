// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// Report a problem. Main buttons: Save to file, Copy report, Open log folder. Then where to send
// it (GitHub, NVIDIA's forum, the game's Steam discussions). Nothing is sent by CachyPlay itself.
QQC2.Dialog {
    id: dlg
    parent: QQC2.Overlay.overlay
    anchors.centerIn: parent
    width: Math.min(Kirigami.Units.gridUnit * 38, parent ? parent.width - Kirigami.Units.gridUnit * 2 : 700)
    height: Math.min(implicitHeight, parent ? parent.height - Kirigami.Units.gridUnit * 2 : 700)
    modal: true
    padding: Kirigami.Units.gridUnit
    property var opts: ({})
    property var game: null
    property string headerText: ""
    property var saved: null

    function openFor(o) {
        opts = o
        game = o.appId ? App.gameById(o.appId) : null
        saved = null
        summary.text = o.summary || ""
        description.text = o.description || (o.problem ? o.problem + "\n\nWhat I expected: " : "")
        headerText = ""
        App.call("report_header").then(h => dlg.headerText = h, () => dlg.headerText = "")
        open()
        summary.forceActiveFocus()
    }

    /* Save once per dialog; the other buttons reuse the saved file. */
    function ensureSaved() {
        if (saved) return Promise.resolve(saved)
        const key = App.ui.toast("Saving bug report…", "info", null)
        return App.call("create_report", { app_id: game ? game.app_id : null, summary: summary.text, description: description.text })
            .then(function (r) { App.ui.dropToast(key); saved = r; return r }, function (e) {
                App.ui.dropToast(key)
                App.toast("Couldn't save the bug report: " + e, "error", { label: "Try again", run: ensureSaved })
                return null
            })
    }
    function showFolder() { return { label: "Show in folder", run: () => App.openFolder(dlg.saved.folder) } }
    function reportTitle() { return summary.text.trim() || (game ? "Problem with " + game.name : "Problem with CachyPlay") }

    function sendTo(where) {
        ensureSaved().then(function (s) {
            if (!s) return
            const said = description.text.trim()
            if (where === "github") {
                const body = (said || "(describe what happened)") + "\n\n" + headerText.trim() + "\n\nPlease attach the saved report: " + s.name + " (in " + s.folder + ")."
                const repo = App.info.repo || "Matt-B-007/CachyPlay"
                App.openUrl("https://github.com/" + repo + "/issues/new?title=" + encodeURIComponent(reportTitle()) + "&body=" + encodeURIComponent(body))
            } else {
                App.ui.copyText(reportTitle() + "\n\n" + said, "Copied. Paste it into your post and attach the saved file.", showFolder())
                App.openUrl(where === "nvidia" ? "https://forums.developer.nvidia.com/c/gpu-graphics/linux/148" : dlg.opts.discussions)
            }
            App.toast("Attach " + s.name + " to your post.", "info", showFolder())
        })
    }

    contentItem: QQC2.ScrollView {
        contentWidth: availableWidth
        ColumnLayout {
            width: dlg.availableWidth
            spacing: Kirigami.Units.largeSpacing
            Kirigami.Heading { text: "Report a problem"; level: 2 }
            Para {
                muted: true
                say: dlg.game ? "For " + dlg.game.name + ": the report includes its logs, crashes and what was tried."
                              : "A general report about CachyPlay and this PC. For a problem with one game, open that game first."
            }
            QQC2.Label { text: "Short summary" }
            QQC2.TextField {
                id: summary
                Layout.fillWidth: true
                maximumLength: 120
                placeholderText: "For example: Halo Infinite freezes in online matches"
                onTextEdited: dlg.saved = null // new words make a new file
            }
            QQC2.Label { text: "What happened, and what did you expect?" }
            QQC2.TextArea {
                id: description
                Layout.fillWidth: true
                Layout.preferredHeight: Kirigami.Units.gridUnit * 5
                wrapMode: TextEdit.Wrap
                onTextChanged: if (activeFocus) dlg.saved = null
            }
            QQC2.Label { text: "Details that will be included" }
            CodeText {
                text: dlg.headerText + "\nAlso included: " + (dlg.game ? "this game's crashes, starts, fixes and logs (Proton, Steam), " : "") + "system details (graphics card, driver, kernel), CachyPlay's log and settings, and recent driver messages."
            }
            Para { muted: true; small: true; say: "Your home folder, user name, computer name, Steam IDs, IP addresses and anything that looks like a password are replaced before anything is saved. Nothing is sent until you choose to." }
            Flow {
                Layout.fillWidth: true
                spacing: Kirigami.Units.smallSpacing
                CButton {
                    kind: "primary"
                    icon.name: "document-save"
                    text: "Save to file"
                    run: () => dlg.ensureSaved().then(s => { if (s) App.toast("Saved " + s.name, "success", dlg.showFolder()) })
                }
                CButton {
                    icon.name: "edit-copy"
                    text: "Copy report"
                    run: () => dlg.ensureSaved().then(s => { if (s) App.ui.copyText(s.text, "Report copied. The logs are in the saved file.", dlg.showFolder()) })
                }
                CButton {
                    icon.name: "folder-open"
                    text: "Open log folder"
                    run: () => App.call("report_folders").then(f => App.openFolder(f.logs), e => App.toast(String(e), "error", { label: "OK", run: () => {} }))
                }
            }
            Para { muted: true; say: "Send it somewhere (opens in your browser; attach the saved file there):" }
            Flow {
                Layout.fillWidth: true
                spacing: Kirigami.Units.smallSpacing
                CButton { icon.name: "internet-services"; text: "Open on GitHub"; run: () => dlg.sendTo("github") }
                CButton {
                    readonly property var ins: dlg.game ? App.insightsFor(dlg.game.app_id) : null
                    visible: dlg.opts.destination === "nvidia" || !!(ins && ins.nvidia_report)
                    kind: dlg.opts.destination === "nvidia" ? "primary" : ""
                    icon.name: "internet-services"
                    text: "NVIDIA forum"
                    run: () => dlg.sendTo("nvidia")
                }
                CButton {
                    visible: dlg.opts.destination === "steam" || !!dlg.opts.discussions
                    kind: dlg.opts.destination === "steam" ? "primary" : ""
                    icon.name: "internet-services"
                    text: "Steam discussions"
                    run: () => dlg.sendTo("steam")
                }
            }
            Para {
                muted: true
                small: true
                say: App.info.repo_private ? "GitHub: only the owner can see this repository while it's private."
                                           : "GitHub: this creates a PUBLIC issue that anyone can read."
            }
            CButton { text: "Close"; Layout.alignment: Qt.AlignRight; run: () => dlg.close() }
        }
    }
}
