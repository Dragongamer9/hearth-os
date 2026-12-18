// Hearth Files' own blocks (the Mantel overhaul, desk-10), drawn wherever they are put: Files' Home, the desktop,
// Today, Game Mode, other apps; on the lock screen only their counts (countsOnly: a number and its name, no file
// names). Quick access, the drive (free of total and what uses it), Recent, New pictures (since you last looked),
// Tagged, Network places, Bin (what's in it, Empty: press twice). What they show comes from FilesHomeData (one read
// for all of them, only while one is on screen). Nothing here is ever a dead end: each empty one says what to do.
import QtQuick
import QtQuick.Layouts
import Quickshell

Item {
    id: ff
    property var host: null                  // the BlockFace drawing it (its kind, size k, preview, live)
    property bool countsOnly: false
    readonly property string kind: host ? host.kind : ""
    readonly property var d: FilesHomeData.data || ({})
    readonly property bool preview: !!host && host.preview
    readonly property var cfg: host ? host.cfg : ({})
    function t(px) { return host ? host.t(px) : px; }
    function gb(n) {
        if (n === null || n === undefined) return "?";
        const u = ["B", "KB", "MB", "GB", "TB"]; let i = 0, v = n;
        while (v >= 1000 && i < u.length - 1) { v /= 1000; i++; }
        return (v >= 100 || i === 0 ? Math.round(v) : Math.round(v * 10) / 10) + " " + u[i];
    }
    function ago(s) {
        if (!s) return "";
        const m = Math.max(0, Math.round((Date.now() / 1000 - s) / 60));
        return m < 1 ? "just now" : m < 60 ? m + " min ago" : m < 24 * 60 ? Math.round(m / 60) + " h ago" : m < 48 * 60 ? "yesterday" : Math.round(m / 1440) + " days ago";
    }
    function homePath(p) { const h = Quickshell.env("HOME") || ""; return p && h && p.indexOf(h) === 0 ? "~" + p.slice(h.length) : (p || ""); }
    function folderOf(p) { return p ? p.substring(0, p.lastIndexOf("/")) : ""; }
    Component.onCompleted: FilesHomeData.watch(true)
    Component.onDestruction: FilesHomeData.watch(false)

    // the number a block shows on the lock screen (and in its title elsewhere)
    readonly property var count: {
        const x = ff.d;
        switch (ff.kind) {
        case "quick": return { n: (x.quick || []).length, t: "folders in Quick access" };
        case "drive": return { n: x.drive ? ff.gb(x.drive.free) : "?", t: "free on " + (x.drive ? x.drive.label : "Hearth (C:)") };
        case "recent": return { n: (x.recent || []).length, t: "recent files" };
        case "newpics": return { n: x.newPictures ? x.newPictures.count : 0, t: "new pictures" };
        case "tagged": return { n: (x.tags || []).reduce((m, g) => m + (g.count || 0), 0), t: "tagged files" };
        case "network": return { n: (x.network || []).length, t: "network places" };
        case "bin": return { n: x.bin ? x.bin.count : 0, t: "in the Bin" };
        }
        return { n: 0, t: "" };
    }
    component Line: Text { color: Theme.text; font.family: Theme.font; elide: Text.ElideRight; textFormat: Text.PlainText }
    component Muted: Line { color: Theme.muted }
    component Head: RowLayout {
        property string icon
        property string title
        property string rightText: ""
        width: ff.width
        Icon { name: parent.icon; size: ff.t(18); color: Theme.text }
        Line { text: parent.title; font.pixelSize: ff.t(17); font.weight: Font.Bold; Layout.fillWidth: true }
        Muted { visible: parent.rightText !== ""; text: parent.rightText; font.pixelSize: ff.t(12) }
    }

    // ---- the lock screen: counts only
    Column {
        visible: ff.countsOnly
        anchors.centerIn: parent
        spacing: ff.t(4)
        Line { anchors.horizontalCenter: parent.horizontalCenter; text: String(ff.count.n); font.pixelSize: ff.t(34); font.weight: Font.Bold }
        Muted { anchors.horizontalCenter: parent.horizontalCenter; text: ff.count.t; font.pixelSize: ff.t(13) }
    }

    Loader {
        anchors.fill: parent
        active: !ff.countsOnly
        sourceComponent: ff.kind === "quick" ? quickC : ff.kind === "drive" ? driveC : ff.kind === "recent" ? recentC
            : ff.kind === "newpics" ? picsC : ff.kind === "tagged" ? tagsC : ff.kind === "network" ? netC : ff.kind === "bin" ? binC : null
    }

    // ---- Quick access: your usual folders as coloured tiles
    Component {
        id: quickC
        Item {
            Head { id: qh; icon: "pin"; title: "Quick access" }
            Muted { anchors.top: qh.bottom; anchors.topMargin: ff.t(12); visible: (ff.d.quick || []).length === 0; text: FilesHomeData.failed ? "Files couldn't read your folders. It tries again in a minute" : "Pin a folder in Files (right-click it › Pin to Quick access)"; font.pixelSize: ff.t(13); width: parent.width; wrapMode: Text.Wrap }
            Row {
                anchors { top: qh.bottom; topMargin: ff.t(14); left: parent.left; right: parent.right }
                spacing: ff.t(12)
                Repeater {
                    model: (ff.d.quick || []).slice(0, Math.max(1, Math.floor((ff.width + ff.t(12)) / ff.t(130))))
                    delegate: Column {
                        id: qa
                        required property var modelData
                        readonly property color own: { const c = ["#f0a04a", "#7eb6e8", "#b08ad8", "#7dcaa0", "#f0c060", "#e08aa0", "#8ad0c8", "#e0a070"]; let h = 0; const n = String(modelData.label || ""); for (let i = 0; i < n.length; i++) h = (h * 33 + n.charCodeAt(i)) >>> 0; return c[h % c.length]; }
                        width: ff.t(118); spacing: ff.t(6)
                        Rectangle {
                            width: parent.width; height: ff.t(74); radius: ff.t(18)
                            gradient: Gradient { GradientStop { position: 0; color: Qt.lighter(qa.own, qma.containsMouse ? 1.3 : 1.15) } GradientStop { position: 1; color: Qt.darker(qa.own, 1.06) } }
                            Rectangle { x: 10; y: 2; width: parent.width - 20; height: 2; radius: 1; color: Qt.rgba(1, 1, 1, 0.7) }
                            transform: GelPress { pressed: qma.pressed; item: parent }
                            MouseArea { id: qma; anchors.fill: parent; enabled: !ff.preview; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: FilesHomeData.open(qa.modelData.path) }
                        }
                        Line { width: parent.width; horizontalAlignment: Text.AlignHCenter; text: qa.modelData.label || ""; font.pixelSize: ff.t(13) }
                    }
                }
            }
        }
    }
    // ---- the drive: free of total, a bar, what uses it
    Component {
        id: driveC
        ColumnLayout {
            spacing: ff.t(6)
            readonly property var dr: ff.d.drive || null
            Line { text: dr ? dr.label : "Hearth (C:)"; font.pixelSize: ff.t(16); font.weight: Font.Bold }
            Line { text: dr ? ff.gb(dr.free) : "…"; font.pixelSize: ff.t(34); font.weight: Font.Bold }
            Muted { text: dr ? "free of " + ff.gb(dr.total) : (FilesHomeData.failed ? "Couldn't read the drive. Trying again in a minute" : "Reading…"); font.pixelSize: ff.t(13) }
            Rectangle {
                Layout.fillWidth: true; Layout.topMargin: ff.t(6); implicitHeight: ff.t(10); radius: height / 2
                color: Qt.rgba(1, 1, 1, 0.22)
                Rectangle { height: parent.height; radius: height / 2; width: dr && dr.total ? parent.width * (1 - dr.free / dr.total) : 0; gradient: Gradient { orientation: Gradient.Horizontal; GradientStop { position: 0; color: "#ff8a3d" } GradientStop { position: 1; color: "#e8344e" } } }
            }
            Muted { Layout.fillWidth: true; Layout.topMargin: ff.t(6); visible: !!dr && dr.uses.length > 0; text: dr ? dr.uses.map(u => u.name + " " + ff.gb(u.size)).join(" · ") : ""; font.pixelSize: ff.t(12) }
            Item { Layout.fillHeight: true }
            MouseArea { Layout.fillWidth: true; implicitHeight: 1; enabled: !ff.preview }
        }
    }
    // ---- Recent: name, where, when
    Component {
        id: recentC
        Item {
            Head { id: rh; icon: "clock"; title: "Recent" }
            Muted { anchors.top: rh.bottom; anchors.topMargin: ff.t(12); visible: (ff.d.recent || []).length === 0; text: "Files you open show here"; font.pixelSize: ff.t(13) }
            Column {
                anchors { top: rh.bottom; topMargin: ff.t(10); left: parent.left; right: parent.right }
                spacing: ff.t(4)
                Repeater {
                    model: (ff.d.recent || []).slice(0, Math.max(1, Math.floor((ff.height - ff.t(40)) / ff.t(26))))
                    delegate: Rectangle {
                        id: rr
                        required property var modelData
                        readonly property string p: modelData.path || ""
                        width: parent.width; height: ff.t(24); radius: ff.t(8)
                        color: rma.containsMouse ? Qt.rgba(1, 1, 1, 0.1) : "transparent"
                        RowLayout {
                            anchors { fill: parent; leftMargin: 4; rightMargin: 4 }
                            spacing: ff.t(8)
                            Icon { name: "file"; size: ff.t(14) }
                            Line { text: rr.modelData.name || rr.p.split("/").pop(); font.pixelSize: ff.t(13); font.weight: Font.DemiBold; Layout.maximumWidth: rr.width * 0.4 }
                            Muted { visible: ff.width > ff.t(360); text: ff.homePath(ff.folderOf(rr.p)); font.pixelSize: ff.t(12); Layout.fillWidth: true }
                            Item { visible: ff.width <= ff.t(360); Layout.fillWidth: true }
                            Muted { text: ff.ago(rr.modelData.when || rr.modelData.time || rr.modelData.mtime || 0); font.pixelSize: ff.t(12) }
                        }
                        MouseArea { id: rma; anchors.fill: parent; enabled: !ff.preview; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: Quickshell.execDetached(["xdg-open", rr.p]) }
                    }
                }
            }
        }
    }
    // ---- New pictures: since you last looked (opening them counts as looking)
    Component {
        id: picsC
        Item {
            readonly property var np: ff.d.newPictures || ({ count: 0, files: [] })
            Head { id: ph; icon: "image"; title: parent.np.count > 0 ? "Pictures: " + parent.np.count + " new" : "Pictures" }
            Muted { anchors.top: ph.bottom; anchors.topMargin: ff.t(12); visible: parent.np.count === 0; text: "Nothing new since you last looked"; font.pixelSize: ff.t(13) }
            Row {
                anchors { top: ph.bottom; topMargin: ff.t(12); left: parent.left; right: parent.right }
                spacing: ff.t(8)
                Repeater {
                    model: (parent.parent.np.files || []).slice(0, Math.max(1, Math.floor((ff.width + ff.t(8)) / ff.t(84))))
                    delegate: Rectangle {
                        required property string modelData
                        width: ff.t(76); height: ff.t(76); radius: ff.t(14); clip: true; color: Qt.rgba(1, 1, 1, 0.15)
                        Image { anchors.fill: parent; source: "file://" + parent.modelData; fillMode: Image.PreserveAspectCrop; asynchronous: true; sourceSize.width: 160; sourceSize.height: 160 }
                    }
                }
            }
            MouseArea { anchors.fill: parent; z: -1; enabled: !ff.preview && !!parent.np.folder; cursorShape: Qt.PointingHandCursor; onClicked: { FilesHomeData.picturesSeen(); FilesHomeData.open(parent.np.folder); } }
        }
    }
    // ---- Tagged: your tags with how many files each
    Component {
        id: tagsC
        Item {
            Head { id: th; icon: "list"; title: "Tagged" }
            Muted { anchors.top: th.bottom; anchors.topMargin: ff.t(12); width: parent.width; wrapMode: Text.Wrap; visible: (ff.d.tags || []).length === 0; text: "No tags yet: right-click a file in Files › Tags"; font.pixelSize: ff.t(13) }
            Flow {
                anchors { top: th.bottom; topMargin: ff.t(12); left: parent.left; right: parent.right }
                spacing: ff.t(6)
                Repeater {
                    model: ff.d.tags || []
                    delegate: Rectangle {
                        required property var modelData
                        width: tgT.implicitWidth + ff.t(20); height: ff.t(26); radius: height / 2; color: Qt.rgba(1, 1, 1, 0.14)
                        Line { id: tgT; anchors.centerIn: parent; text: parent.modelData.name + " · " + parent.modelData.count; font.pixelSize: ff.t(12) }
                        MouseArea { anchors.fill: parent; enabled: !ff.preview; cursorShape: Qt.PointingHandCursor; onClicked: FilesHomeData.open("hearth:tag:" + parent.modelData.name) }
                    }
                }
            }
        }
    }
    // ---- Network places
    Component {
        id: netC
        Item {
            Head { id: nh; icon: "globe"; title: "Network places" }
            Muted { anchors.top: nh.bottom; anchors.topMargin: ff.t(12); width: parent.width; wrapMode: Text.Wrap; visible: (ff.d.network || []).length === 0; text: "None yet: add one in Files › Network"; font.pixelSize: ff.t(13) }
            Column {
                anchors { top: nh.bottom; topMargin: ff.t(10); left: parent.left; right: parent.right }
                spacing: ff.t(4)
                Repeater {
                    model: ff.d.network || []
                    delegate: Line {
                        required property var modelData
                        width: parent.width; text: modelData.label || modelData.path; font.pixelSize: ff.t(13)
                        MouseArea { anchors.fill: parent; enabled: !ff.preview; cursorShape: Qt.PointingHandCursor; onClicked: FilesHomeData.open(parent.modelData.path) }
                    }
                }
            }
        }
    }
    // ---- Bin: what's in it, Empty (press twice: it can't be undone)
    Component {
        id: binC
        ColumnLayout {
            id: bc
            property bool sure: false
            spacing: ff.t(6)
            readonly property int n: ff.d.bin ? ff.d.bin.count : 0
            Head { icon: "trash"; title: "Bin" }
            Muted { text: bc.n === 0 ? "Empty" : bc.n + (bc.n === 1 ? " thing in it" : " things in it"); font.pixelSize: ff.t(13) }
            Item { Layout.fillHeight: true }
            RowLayout {
                spacing: ff.t(6)
                Rectangle {
                    implicitWidth: obT.implicitWidth + ff.t(20); implicitHeight: ff.t(28); radius: height / 2; color: Qt.rgba(1, 1, 1, 0.14)
                    Line { id: obT; anchors.centerIn: parent; text: "Open"; font.pixelSize: ff.t(12) }
                    MouseArea { anchors.fill: parent; enabled: !ff.preview; onClicked: FilesHomeData.open(ff.d.bin ? ff.d.bin.path : "") }
                }
                Rectangle {
                    visible: bc.n > 0
                    implicitWidth: ebT.implicitWidth + ff.t(20); implicitHeight: ff.t(28); radius: height / 2; color: bc.sure ? "#e5484d" : Qt.rgba(1, 1, 1, 0.14)
                    Line { id: ebT; anchors.centerIn: parent; text: bc.sure ? "Sure? Empty it" : "Empty"; color: bc.sure ? "white" : Theme.text; font.pixelSize: ff.t(12) }
                    MouseArea { anchors.fill: parent; enabled: !ff.preview; onClicked: { if (!bc.sure) { bc.sure = true; sureTimer.restart(); return; } bc.sure = false; FilesHomeData.emptyBin(ok => { if (!ok) SettingsNav.toast("The Bin couldn't be emptied. Open it and try again"); }); } }
                }
            }
            Timer { id: sureTimer; interval: 4000; onTriggered: bc.sure = false }
        }
    }
}
