// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// The Setup tab, under four headings: this game's settings (its own, the graphics card), recording
// and display (performance, OBS, Gamescope, Vulkan add-ons), files and backups (saves, the Windows files), and
// advanced (settings to try, what CachyPlay changes, your own tweaks, keeping it all without
// CachyPlay).
ColumnLayout {
    id: tab
    property var d: null
    property var ins: null
    readonly property var s: d.summary
    readonly property string appId: s.app_id
    readonly property string blocked: { void App.rev; return Facts.editBlocked() }
    readonly property bool queue: { void App.rev; return Facts.canQueueNow() }
    spacing: Kirigami.Units.gridUnit

    Kirigami.Heading { text: "This game's settings"; level: 2; Layout.fillWidth: true; wrapMode: Text.Wrap }

    // The game's own settings, written down: CachyPlay can't read them.
    Card {
        title: "The game's own settings"
        Para { muted: true; say: "CachyPlay can't see what you set inside the game, and it can decide whether it crashes. Write down what matters: each start from now on carries it, in History and in bug reports." }
        RowLayout {
            Layout.fillWidth: true
            QQC2.TextField {
                id: inGame
                readonly property string stored: tab.ins ? tab.ins.in_game || "" : ""
                Layout.fillWidth: true
                maximumLength: 300
                text: stored
                placeholderText: "For example: async compute off, max frame rate 240"
                Accessible.name: Words.possessives(tab.s.name + "'s own settings")
                onAccepted: App.setInGame(tab.appId, text)
            }
            CButton { text: "Save"; enabled: inGame.text.trim() !== inGame.stored; run: () => App.setInGame(tab.appId, inGame.text) }
        }
    }

    // The fixes in place are listed on the Fixes tab.
    RowLayout {
        id: appliedLine
        readonly property int count: tab.ins ? (tab.ins.applied || []).length : 0
        visible: count > 0
        spacing: Kirigami.Units.largeSpacing
        QQC2.Label { text: Words.plural(appliedLine.count, "change is", "changes are") + " in place for this game." }
        NavLink { text: "See or undo on the Fixes tab"; run: () => { App.tab = "fixes"; App.touch() } }
    }

    // Use the graphics card (laptops with two graphics chips).
    Card {
        id: gpu
        readonly property var c: tab.d.graphics_card
        visible: !!c
        RowLayout {
            Layout.fillWidth: true
            ColumnLayout {
                Layout.fillWidth: true
                Kirigami.Heading { text: "Use the graphics card"; level: 3 }
                Para { muted: true; say: gpu.c ? "This PC has " + gpu.c.card + " and " + gpu.c.builtin + ". Games should draw on the card; the built-in chip is much slower." : "" }
            }
            QQC2.Switch {
                checked: !!gpu.c && gpu.c.on
                enabled: !App.busy
                Accessible.name: "Use the graphics card for " + tab.s.name
                onToggled: App.setPreferCard(tab.appId, checked)
            }
        }
        Para {
            color: gpu.c && gpu.c.last_was_builtin && gpu.c.on ? Colors.warn : Colors.text
            say: !gpu.c ? "" : !gpu.c.on ? "Off. The game picks a chip by itself, which can be " + gpu.c.builtin + "."
                : !tab.s.enabled ? "On, but CachyPlay is off for this game, so it isn't used. Turn CachyPlay on above."
                : gpu.c.last_was_builtin ? "The last start still ran on " + gpu.c.builtin + ". Check the game's own graphics settings for a display adapter option."
                : gpu.c.last_used ? "On. The last start ran on " + gpu.c.last_used + "."
                : "On. CachyPlay checks which chip the game uses the next time it runs."
        }
    }

    Kirigami.Heading { text: "Recording and display"; level: 2; Layout.fillWidth: true; wrapMode: Text.Wrap }

    PerformanceCard { d: tab.d; ins: tab.ins }

    // OBS game capture.
    Card {
        id: obs
        readonly property var o: tab.d.obs
        // Turning it on may need to turn CachyPlay on too, which needs Steam closed and CachyPlay installed.
        readonly property bool needsEnable: !tab.s.enabled
        readonly property bool off: App.busy || o.in_your_options || (needsEnable && !o.on && (!!tab.blocked || !App.overview.installed_cli))
        RowLayout {
            Layout.fillWidth: true
            ColumnLayout {
                Layout.fillWidth: true
                Kirigami.Heading { text: "OBS game capture"; level: 3 }
                Para { muted: true; say: "Records just this game with OBS's Game Capture source, instead of your whole desktop. Same as obs-gamecapture %command% in Steam." }
            }
            QQC2.Switch {
                checked: obs.o.on || obs.o.in_your_options
                enabled: !obs.off
                Accessible.name: "OBS game capture for " + tab.s.name
                QQC2.ToolTip.text: obs.off && tab.blocked ? tab.blocked : ""
                QQC2.ToolTip.visible: hovered && QQC2.ToolTip.text !== ""
                onToggled: App.setObs(tab.appId, !obs.o.on)
            }
        }
        Para {
            say: obs.o.in_your_options ? "Already on: your own Steam launch options start this game with obs-gamecapture."
                : obs.o.on && obs.needsEnable ? "On, but CachyPlay is off for this game, so it isn't used. Turn CachyPlay on above."
                : obs.o.all && obs.o.on ? "On for every game (change it in Settings)."
                : obs.o.on ? "On. In OBS, add a Game Capture source, then start the game from Steam."
                : obs.needsEnable && tab.blocked ? tab.blocked + " Turning this on also turns CachyPlay on for the game."
                : obs.needsEnable ? "Turning this on also turns CachyPlay on for this game."
                : "Off. OBS records your screen as usual."
        }
        InstallNote {
            visible: !obs.o.installed && !obs.o.in_your_options
            what: "obs-gamecapture isn't installed yet. Install it once in a terminal:"
            command: obs.o.install_command || ""
        }
    }

    DisplayCard { d: tab.d }

    // Vulkan add-ons that load into every game.
    Card {
        id: addons
        readonly property var extra: tab.ins ? (tab.ins.layers || []).filter(l => !l.trusted) : []
        visible: extra.length > 0
        title: "Vulkan add-ons on this PC"
        Para { muted: true; say: "Extra programs that can load into games. Only active ones affect games; \"Graphics add-ons off\" is only offered when one is active." }
        Repeater {
            model: App.keep(parent, "SetupTab.qml:52", addons.extra)
            RowLayout {
                required property var modelData
                Layout.fillWidth: true
                Para { say: modelData.name + " — " + modelData.what }
                QQC2.Label { text: modelData.active ? "Active: loads into every game" : "Installed, not active"; color: modelData.active ? Colors.warn : Colors.muted }
            }
        }
    }

    Kirigami.Heading { visible: saves.visible || resetCard.visible; text: "Files and backups"; level: 2; Layout.fillWidth: true; wrapMode: Text.Wrap }

    // Save backups.
    Card {
        id: saves
        visible: tab.d.saves.found || tab.d.saves.backups.length > 0
        title: "Save backups"
        Para { muted: true; say: "Copies of the game's saves in its Windows files (Documents, Saved Games, AppData). CachyPlay makes one before resetting the game's Windows files or switching its Proton." }
        Repeater {
            model: App.keep(parent, "SetupTab.qml:179", tab.d.saves.backups)
            RowLayout {
                required property var modelData
                Layout.fillWidth: true
                Para { say: Words.dateTime(modelData.created) + " · " + modelData.reason + " · " + Words.plural(modelData.files, "file") }
                CButton { text: "Restore"; enabled: !App.busy; run: () => App.restoreSaves(tab.appId, tab.s.name, modelData) }
            }
        }
        Para { visible: tab.d.saves.backups.length === 0; muted: true; say: "No backups yet." }
        CButton { visible: tab.d.saves.found; text: "Back up now"; enabled: !App.busy; run: () => App.backupSaves(tab.appId) }
    }

    // Reset the game's Windows files (Proton prefix), with Undo.
    Card {
        id: resetCard
        visible: !!tab.ins && (tab.ins.has_prefix || !!tab.ins.kept_prefixes)
        title: "Reset the game's Windows files"
        Para { muted: true; say: "Proton keeps a small Windows setup for each game. If it gets damaged, the game can crash at start no matter what else you change. Resetting sets it aside (nothing is deleted) and Steam builds a fresh one next time. Saves kept there come back with Undo, and CachyPlay backs them up first (see Save backups); most games also keep saves in Steam Cloud." }
        Flow {
            Layout.fillWidth: true
            Layout.preferredWidth: 0 // width from its place, not its contents (no layout loop)
            spacing: Kirigami.Units.smallSpacing
            CButton {
                visible: !!tab.ins && tab.ins.has_prefix
                text: tab.queue ? "Reset when Steam closes" : "Reset Windows files"
                enabled: !tab.blocked || tab.queue
                tip: tab.blocked
                run: () => App.prefixAction("reset_prefix", tab.appId, tab.s.name)
            }
            CButton {
                visible: !!tab.ins && !!tab.ins.kept_prefixes
                text: "Undo reset"
                enabled: !tab.blocked
                tip: tab.blocked
                run: () => App.prefixAction("undo_prefix_reset", tab.appId, tab.s.name)
            }
            CButton {
                visible: !!tab.ins && !!tab.ins.kept_prefixes
                kind: "danger"
                text: tab.ins && tab.ins.kept_size ? "Delete old copies (" + tab.ins.kept_size + ")" : "Delete old copies"
                enabled: !tab.blocked
                tip: tab.blocked
                run: () => App.prefixAction("delete_kept_prefixes", tab.appId, tab.s.name, tab.ins.kept_size)
            }
        }
        Para { visible: !!tab.blocked; muted: true; say: "Close Steam first." }
    }

    /* After a note that says the game needs a Steam Linux Runtime Proton: whether its Proton is one. */
    // For people who know launch options.
    Kirigami.Heading { text: "Advanced"; level: 2; Layout.fillWidth: true; wrapMode: Text.Wrap }

    // Try these settings, without touching Steam's launch options.
    Card {
        title: "Try these settings"
        Para { muted: true; say: "Settings (NAME=value) and game options (like -force-d3d12) to test, without touching Steam's launch options. They work with Steam open, and CachyPlay counts each try toward the status steps. Leave out %command%." }
        RowLayout {
            Layout.fillWidth: true
            QQC2.TextField {
                id: yours
                Layout.fillWidth: true
                text: tab.d.your_settings || ""
                placeholderText: "VKD3D_CONFIG=no_upload_hvv -force-d3d12"
                font: Kirigami.Theme.fixedWidthFont
                Accessible.name: Words.possessives("Settings to try for " + tab.s.name)
                onAccepted: save()
                function save() { App.setYourSettings(tab.appId, text, tab.d.your_settings || ""); focus = false }
            }
            CButton { text: "Save"; run: () => yours.save() }
            CButton { visible: !!tab.d.your_settings; text: "Remove"; run: () => { yours.text = ""; yours.save() } }
        }
        Para { visible: !tab.s.enabled; color: Colors.warn; say: "CachyPlay is off for this game, so these aren't used until it's on." }
    }

    // What CachyPlay changes (or would change), next to the stock setting.
    Card {
        title: tab.s.enabled ? "What CachyPlay changes" : "What CachyPlay would change"
        RowLayout {
            Layout.fillWidth: true
            spacing: Kirigami.Units.gridUnit
            QQC2.Label { text: "Setting"; color: Colors.muted; font.weight: Font.DemiBold; Layout.fillWidth: true; Layout.preferredWidth: 1 }
            QQC2.Label { text: "Stock"; color: Colors.muted; font.weight: Font.DemiBold; Layout.fillWidth: true; Layout.preferredWidth: 1 }
            QQC2.Label { text: "CachyPlay"; color: Colors.muted; font.weight: Font.DemiBold; Layout.fillWidth: true; Layout.preferredWidth: 1 }
        }
        Repeater {
            model: App.keep(parent, "SetupTab.qml:73", tab.d.changes.filter(c => c.status !== "your_fix"))
            ColumnLayout {
                id: change
                required property var modelData
                Layout.fillWidth: true
                spacing: Kirigami.Units.smallSpacing
                Kirigami.Separator { Layout.fillWidth: true }
                RowLayout {
                    Layout.fillWidth: true
                    spacing: Kirigami.Units.gridUnit
                    Para { say: change.modelData.setting; strong: true; Layout.alignment: Qt.AlignTop; Layout.preferredWidth: 1 }
                    Para { say: change.modelData.stock; muted: true; Layout.alignment: Qt.AlignTop; Layout.preferredWidth: 1 }
                    Para { say: change.modelData.cachyplay; color: change.modelData.status === "applied" ? Colors.good : Colors.text; Layout.alignment: Qt.AlignTop; Layout.preferredWidth: 1 }
                }
                Para { say: change.modelData.why; muted: true; small: true }
                CodeText { visible: !!change.modelData.technical; text: change.modelData.technical || "" }
            }
        }
        Para { visible: !!tab.d.fix && !tab.d.fix.tested; color: Colors.warn; say: "This game's fix file hasn't been tested on real hardware yet. It only uses general, low-risk settings." }
        Para {
            visible: !tab.d.fix
            say: "CachyPlay has no ready-made fix file for this game" + (tab.d.changes.some(c => c.status === "your_fix") ? ". It adds the fixes you applied, records each start and helps with bug reports."
                                                                                                                          : " yet. It still records each start and helps with bug reports.")
        }
        Para {
            visible: !!tab.d.fix && !!tab.d.fix.notes
            say: tab.d.fix && tab.d.fix.notes ? tab.d.fix.notes + tab.runtimeNote() : ""
        }
    }

    // Your own tweaks.
    Card {
        id: tweaks
        readonly property var bits: (tab.d.user_options.trim() ? ["Launch options: " + tab.d.user_options] : []).concat(tab.d.tweaks)
        visible: bits.length > 0 || !!tab.d.edited_since
        title: "Your own tweaks"
        Para { muted: true; say: "CachyPlay keeps these and works around them." }
        Repeater { model: App.keep(parent, "SetupTab.qml:213", tweaks.bits); Para { required property var modelData; say: "• " + modelData } }
        Para { visible: !!tab.d.edited_since; say: "You edited this game's launch options in Steam after CachyPlay did. Turning CachyPlay off keeps your edits." }
    }

    // Keep these settings without CachyPlay.
    Card {
        visible: !!tab.d.standalone_launch_options
        title: "Keep these settings without CachyPlay"
        Para {
            muted: true
            say: tab.d.fix_home && !tab.d.fix_home.in_steam
                ? "\"Keep this fix in Steam\" on the Fixes tab does this for you, with Undo. Or paste this into the game's Launch options in Steam yourself."
                : "Paste this into the game's Launch options in Steam. Uninstalling with \"Keep the settings\" does this for you."
        }
        Para { visible: tab.s.enabled; color: Colors.warn; say: "Pasting this replaces CachyPlay's part of the launch options, so CachyPlay turns off for this game. To test settings and keep CachyPlay on, use \"Try these settings\" above." }
        CodeText { text: tab.d.standalone_launch_options || "" }
        CButton { text: "Copy"; run: () => App.ui.copyText(tab.d.standalone_launch_options) }
    }

    WhyNote { summary: "Show Steam's launch options for this game"; body: tab.d.launch_options || "(empty)" }

    function runtimeNote() {
        if (!d.fix || !/Steam Linux Runtime/.test(d.fix.notes) || !d.proton_runtime) return ""
        const name = d.proton_runtime[0], ok = d.proton_runtime[1]
        return ok ? " ✓ " + name + " is one, so you're set."
                  : " " + name + " isn't one: pick a Proton that runs in the Steam Linux Runtime (proton-cachyos-slr, a recent GE-Proton or Proton Experimental) for multiplayer."
    }
}
