// Hearth Settings › System › Storage › Restore points (Dec 12, 2026; the Rust Settings' restore-points page, the same
// helper): each snapshot of your files (Previous versions in Hearth Files) with what it really holds, deleting and
// keeping them, and freeing space by itself when C: runs low (on unless you turn it off; it tells you each time).
import QtQuick
import QtQuick.Layouts
import Quickshell

SetPage {
    id: page
    title: "Restore points"
    property string msg: ""
    property string open: ""           // the point whose choices are showing
    property string asking: ""         // "one:NAME", "older:NAME" (this and older) or "newest" (Free space now)
    RestorePoints { id: rp; onChanged: said => page.msg = said }
    readonly property var v: rp.v
    readonly property var s: v ? v.settings : null

    Text {
        visible: !rp.loaded
        text: "Looking at your restore points…"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13
    }
    Text {
        visible: rp.loaded && rp.err !== ""
        Layout.fillWidth: true
        text: "Restore points can't be shown: the Hearth Storage helper on this PC is older than them (" + rp.err.slice(0, 120) + ")."
        color: Theme.danger; font.family: Theme.font; font.pixelSize: 13; wrapMode: Text.WordWrap
    }
    SetRow {
        visible: rp.loaded && rp.err !== ""
        icon: "store"; chevron: true; title: "Get the newer Hearth Storage helper"
        sub: "Hearth Store › Hearth parts › Hearth Storage helper. It asks for the admin password once."
        onActivated: Quickshell.execDetached(["hearth-store-app", "--page", "parts"])
    }
    SetRow {
        visible: !!page.v && !page.v.available
        interactive: false; icon: "clock"; title: "No restore points on this PC"; sub: page.v ? (page.v.why || "") : ""
    }

    SetRow {
        visible: rp.available
        interactive: false; icon: "clock"; title: "What restore points hold"
        sub: rp.subText() + " · about: sizes before compression"; value: rp.totalText()
    }
    Text {
        visible: rp.warn
        Layout.fillWidth: true
        text: rp.warnText(); color: Theme.danger; font.family: Theme.font; font.pixelSize: 13; wrapMode: Text.WordWrap
    }
    SetRow {
        visible: rp.warn && rp.count > 1
        icon: "drive"; title: "Free space now"; sub: "Deletes every restore point but the newest (kept ones stay). You confirm first."
        onActivated: page.asking = page.asking === "newest" ? "" : "newest"
    }
    SetRow {
        visible: page.asking === "newest"
        icon: "trash"; danger: true
        title: "Yes, delete " + rp.olderThanNewest().length + " restore point" + (rp.olderThanNewest().length === 1 ? "" : "s")
        sub: "Every one but the newest (" + rp.date(page.v ? page.v.newest : "") + "); kept ones stay. " + rp.freedWords(rp.freeNowBytes()) + ". Their versions of your files go for good."
        onActivated: { page.asking = ""; rp.delOlder(page.v.newest); }
    }
    Text {
        visible: rp.freeingText() !== ""
        Layout.fillWidth: true
        text: rp.freeingText(); color: Theme.muted; font.family: Theme.font; font.pixelSize: 13; wrapMode: Text.WordWrap
    }
    Text {
        visible: rp.lastAutoText() !== ""
        Layout.fillWidth: true
        text: rp.lastAutoText(); color: Theme.muted; font.family: Theme.font; font.pixelSize: 13; wrapMode: Text.WordWrap
    }

    SetHeader { text: "Free space for restore points automatically"; visible: rp.available }
    SetSwitch {
        visible: rp.available
        title: "Free space for restore points automatically"
        sub: "When C: runs low, the oldest restore points go first, never kept ones or the newest. You get a notification each time; removed points can't be brought back. Never while a game runs."
        checked: !!page.s && page.s.autoFree
        onToggled: on => rp.set("autoFree", on ? "on" : "off")
    }
    SetChoice {
        visible: rp.available && !!page.s && page.s.autoFree
        title: "When C: has less free than"
        sub: page.v ? "Hearth frees space until 2% more than this is free. C: has " + rp.gb(page.v.drive.free) + " free now (" + Math.round(page.v.drive.freePct) + "%)." : ""
        options: [5, 10, 15, 20, 25].map(x => ({ value: x, label: x + "%" }))
        current: page.s ? page.s.minFreePct : 10
        onChosen: x => rp.set("minFreePct", x)
    }
    SetSwitch {
        visible: rp.available
        title: "Limit how much they hold"
        sub: "Also removes the oldest when restore points hold more than this, even with space free"
        checked: !!page.s && page.s.capOn
        onToggled: on => rp.set("capOn", on ? "on" : "off")
    }
    SetChoice {
        visible: rp.available && !!page.s && page.s.capOn
        title: "Use at most"
        sub: page.v && page.v.drive.size ? "Of C:'s " + rp.gb(page.v.drive.size) : ""
        options: [5, 10, 20, 30, 50].map(x => ({ value: x, label: x + "%" + (page.v && page.v.drive.size ? " (" + rp.gb(page.v.drive.size * x / 100) + ")" : "") }))
        current: page.s ? page.s.capPct : 20
        onChosen: x => rp.set("capPct", x)
    }

    SetHeader { text: "Each restore point"; visible: rp.available }
    Text {
        visible: rp.available
        Layout.fillWidth: true
        text: (page.v && page.v.timer === "off" ? "Snapshots of your files are off (Task Manager › Disk), so no new ones are made" : (page.v ? page.v.retention : ""))
            + ". Hearth Files shows them as Previous versions. Keep one and it stays until you delete it."
        color: Theme.muted; font.family: Theme.font; font.pixelSize: 12; wrapMode: Text.WordWrap
    }
    Repeater {
        model: rp.points.slice().reverse()
        delegate: ColumnLayout {
            id: pt
            required property var modelData
            readonly property string name: modelData.name
            readonly property int older: rp.points.filter(o => o.name < pt.name && !o.kept).length
            Layout.fillWidth: true
            spacing: 6
            SetRow {
                icon: "clock"; chevron: true; chevronIcon: page.open === pt.name ? "chevu" : "chevd"
                title: rp.date(pt.name) + (pt.modelData.kept ? " · kept" : "")
                sub: ({ kept: "Kept", daily: "Daily", hourly: "Hourly" })[pt.modelData.kind] + (typeof pt.modelData.alone === "number" ? " · frees about " + rp.gb(pt.modelData.alone) + " on its own" : "")
                    + (typeof pt.modelData.upto === "number" ? " · with every older one " + rp.gb(pt.modelData.upto) : "")
                onActivated: { page.open = page.open === pt.name ? "" : pt.name; page.asking = ""; }
            }
            SetSwitch {
                visible: page.open === pt.name
                inset: true; title: "Keep this restore point"; sub: "It stays until you delete it: the hourly and daily tidy-up and freeing space leave it alone"
                checked: !!pt.modelData.kept
                onToggled: on => rp.keep(pt.name, on)
            }
            SetRow {
                visible: page.open === pt.name
                inset: true; icon: "trash"; danger: true; title: "Delete just this one"
                sub: rp.freedWords(pt.modelData.alone) + ". Its versions of your files go for good."
                onActivated: page.asking = page.asking === "one:" + pt.name ? "" : "one:" + pt.name
            }
            SetRow {
                visible: page.open === pt.name && pt.older > 0
                inset: true; icon: "trash"; danger: true; title: "Delete this and the " + pt.older + " older one" + (pt.older === 1 ? "" : "s")
                sub: "Kept ones stay. " + rp.freedWords(pt.modelData.upto) + "."
                onActivated: page.asking = page.asking === "older:" + pt.name ? "" : "older:" + pt.name
            }
            SetRow {
                visible: page.open === pt.name && (page.asking === "one:" + pt.name || page.asking === "older:" + pt.name)
                inset: true; icon: "check"; danger: true; title: "Yes, delete " + (page.asking.startsWith("older:") ? "them" : "it")
                sub: "This can't be undone."
                onActivated: { const a = page.asking; page.asking = ""; page.open = ""; if (a.startsWith("older:")) rp.delWithOlder(pt.name); else rp.del(pt.name); }
            }
        }
    }
    Text {
        visible: rp.available && rp.count === 0
        text: "No restore points right now."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12
    }
    Text {
        visible: page.msg !== ""
        Layout.fillWidth: true
        text: page.msg; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13; wrapMode: Text.WordWrap
    }
}
