// The couch's blocks (the Mantel overhaul, hand-2: a room's desktop on the handheld; they work on any screen):
//   continue  your games' pictures, newest played first (hearth-games recent); A / a press plays one
//   friends   who's online and what they're playing (Steam's friends list on this PC: hearth-lockscreen friends)
//   remote    your PCs that are on, with Stream it (Hearth Link; Remote Play opens on that PC)
// Nothing made up: without the data each says what's missing and what to do (red flag 20). They read only while
// shown (live), every few minutes at most (red flag 19).
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io

Item {
    id: pf
    property var face: null
    readonly property string kind: face ? face.kind : ""
    readonly property bool live: !!face && face.live
    readonly property bool preview: !!face && face.preview
    readonly property string dir: face ? face.shellDir : ""
    function t(px) { return face ? face.t(px) : px; }
    component Line: Text { color: Theme.text; font.family: Theme.font; elide: Text.ElideRight; textFormat: Text.PlainText }
    component Muted: Line { color: Theme.muted }

    // ---- data
    property var games: []
    property bool gamesRead: false
    property var friends: null               // null: not read yet; { online: [...] }
    property var link: null
    property bool linkDown: false
    Process {
        id: gamesP
        command: ["python3", pf.dir + "/hearth-games", "recent"]
        stdout: StdioCollector { onStreamFinished: { try { const r = JSON.parse(text.trim().split("\n").pop() || "[]"); pf.games = Array.isArray(r) ? r : []; } catch (e) { pf.games = []; } pf.gamesRead = true; } }
    }
    Process {
        id: friendsP
        command: ["python3", pf.dir + "/hearth-lockscreen", "friends"]
        stdout: StdioCollector { onStreamFinished: { try { const v = JSON.parse(text.trim().split("\n").pop() || "{}"); pf.friends = v && Array.isArray(v.online) ? v : { online: [] }; } catch (e) { pf.friends = { online: [] }; } } }
    }
    Process {
        id: linkP
        command: ["python3", pf.dir + "/hearth-link-settings", "status"]
        stdout: StdioCollector { onStreamFinished: { try { const r = JSON.parse(text.trim().split("\n").pop() || "{}"); pf.link = r.error ? null : r; pf.linkDown = !!r.error; } catch (e) { pf.link = null; pf.linkDown = true; } } }
    }
    Timer {
        interval: 300000; repeat: true; triggeredOnStart: true; running: pf.live || pf.preview
        onTriggered: {
            if (pf.kind === "continue" && !gamesP.running) gamesP.running = true;
            if (pf.kind === "friends" && !friendsP.running) friendsP.running = true;
            if (pf.kind === "remote" && !linkP.running) linkP.running = true;
        }
    }

    Loader { anchors.fill: parent; sourceComponent: pf.kind === "continue" ? continueC : pf.kind === "friends" ? friendsC : pf.kind === "remote" ? remoteC : null }

    // ---- Continue: the games' own pictures
    Component {
        id: continueC
        Item {
            Line { id: ch; text: "Continue"; font.pixelSize: pf.t(17); font.weight: Font.Bold; width: parent.width }
            Muted { anchors.top: ch.bottom; anchors.topMargin: pf.t(10); width: parent.width; wrapMode: Text.Wrap; visible: pf.gamesRead && pf.games.length === 0; text: "Games you play show here (Steam, Heroic, Lutris and the games you add)"; font.pixelSize: pf.t(13) }
            Row {
                id: covers
                anchors { top: ch.bottom; topMargin: pf.t(12); left: parent.left; right: parent.right }
                spacing: pf.t(12)
                readonly property int n: Math.max(1, Math.min(4, Math.floor((width + spacing) / pf.t(150))))
                readonly property real cw: (width - (n - 1) * spacing) / n
                Repeater {
                    model: pf.games.slice(0, covers.n)
                    delegate: Column {
                        id: gcard
                        required property var modelData
                        width: covers.cw; spacing: pf.t(6)
                        Rectangle {
                            width: parent.width; height: Math.min(pf.height - pf.t(70), width * 0.8); radius: pf.t(16); clip: true
                            gradient: Gradient { GradientStop { position: 0; color: "#7a6a3a" } GradientStop { position: 1; color: "#3a2f24" } }
                            Image { anchors.fill: parent; fillMode: Image.PreserveAspectCrop; asynchronous: true; source: gcard.modelData.cover || gcard.modelData.hero || gcard.modelData.icon || ""; sourceSize.width: 320 }
                            transform: GelPress { pressed: gma.pressed; item: parent }
                            MouseArea {
                                id: gma; anchors.fill: parent; enabled: !pf.preview; cursorShape: Qt.PointingHandCursor
                                Accessible.name: "Play " + (gcard.modelData.title || "")
                                onClicked: { DeskState.noteLaunch("game:" + gcard.modelData.id); Quickshell.execDetached(["python3", pf.dir + "/hearth-games", "play", gcard.modelData.id]); }
                            }
                        }
                        Line { width: parent.width; text: gcard.modelData.title || ""; font.pixelSize: pf.t(14); font.weight: Font.DemiBold }
                    }
                }
            }
        }
    }
    // ---- Friends: online, and in what
    Component {
        id: friendsC
        Column {
            spacing: pf.t(6)
            readonly property var on: pf.friends ? pf.friends.online : []
            Line { text: "Friends"; font.pixelSize: pf.t(17); font.weight: Font.Bold; width: parent.width }
            Muted { visible: pf.friends === null; text: "Looking…"; font.pixelSize: pf.t(13) }
            Muted { visible: !!pf.friends && parent.on.length === 0; width: parent.width; wrapMode: Text.Wrap; text: "Nobody's online right now (Steam's friends on this PC)"; font.pixelSize: pf.t(13) }
            Repeater {
                model: parent.on.slice(0, Math.max(1, Math.floor((pf.height - pf.t(30)) / pf.t(22))))
                delegate: Line {
                    required property var modelData
                    width: parent.width
                    text: modelData.name + " · " + (modelData.game ? "in " + modelData.game : "online")
                    font.pixelSize: pf.t(13); color: Theme.text; opacity: 0.85
                }
            }
        }
    }
    // ---- Remote Play: your PCs that are on, Stream it
    Component {
        id: remoteC
        Column {
            spacing: pf.t(8)
            readonly property var on: pf.link ? (pf.link.peers || []).filter(p => p.paired !== false && p.online) : []
            Row {
                spacing: pf.t(8)
                Icon { name: "tv"; size: pf.t(18); color: Theme.text }
                Line { text: "Remote Play"; font.pixelSize: pf.t(17); font.weight: Font.Bold }
            }
            Muted { visible: pf.linkDown; width: parent.width; wrapMode: Text.Wrap; text: "Hearth Link isn't running, so your PCs can't be checked. Settings › Hearth › Your devices"; font.pixelSize: pf.t(13) }
            Muted { visible: !pf.linkDown && !!pf.link && parent.on.length === 0; width: parent.width; wrapMode: Text.Wrap; text: "None of your PCs is on right now"; font.pixelSize: pf.t(13) }
            Repeater {
                model: parent.on.slice(0, 3)
                delegate: Row {
                    required property var modelData
                    spacing: pf.t(6)
                    Line { text: (modelData.name || modelData.host || "PC") + " is on ·"; font.pixelSize: pf.t(13); opacity: 0.85 }
                    Line {
                        text: "Stream it"; font.pixelSize: pf.t(13); color: Theme.accent; font.weight: Font.DemiBold
                        MouseArea {
                            anchors.fill: parent; anchors.margins: -6; enabled: !pf.preview; cursorShape: Qt.PointingHandCursor
                            onClicked: Quickshell.execDetached(["quickshell", "ipc", "-p", Quickshell.shellDir, "call", "settings", "page", "remote"])
                        }
                    }
                }
            }
        }
    }
}
