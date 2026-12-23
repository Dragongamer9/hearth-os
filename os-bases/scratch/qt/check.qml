// The qt part's check (checks.d/10-qt.sh), run by Quickshell without a screen from a copy of Mantel's folder: every module Mantel
// imports loads, each kind of picture is read, and each of Mantel's own QML files is understood by this Qt and Quickshell.
import QtQuick
import QtQuick.Effects
import QtQuick.Layouts
import QtQuick.Particles
import QtQuick.Shapes
import QtQuick.Window
import QtQml
import Quickshell
import Quickshell.Io
import Quickshell.Services.Mpris
import Quickshell.Services.Notifications
import Quickshell.Services.Pam
import Quickshell.Services.Pipewire
import Quickshell.Services.Polkit
import Quickshell.Services.SystemTray
import Quickshell.Services.UPower
import Quickshell.Wayland
import Quickshell.WindowManager
import Quickshell.Widgets

ShellRoot {
    id: root
    property var files: (Quickshell.env("QT_CHECK_FILES") || "").split(":").filter(f => f)
    property var pictures: (Quickshell.env("QT_CHECK_PICTURES") || "").split(":").filter(f => f)
    property int at: 0
    property int bad: 0
    function say(t) { console.info("QT-CHECK " + t) }

    Item {
        id: holder
        Repeater {
            id: pics
            model: root.pictures
            Image { required property string modelData; source: "file://" + modelData; asynchronous: false; sourceSize.width: 32 }
        }
    }

    // A few files at a time, so what each says stays with it.
    Timer {
        interval: 1; repeat: true; running: true
        onTriggered: {
            for (let n = 0; n < 10 && root.at < root.files.length; n++, root.at++) {
                const f = root.files[root.at]
                const c = Qt.createComponent(f, Component.PreferSynchronous)
                if (c.status !== Component.Ready) { root.bad++; root.say("BAD " + f + ": " + c.errorString().split("\n").slice(0, 3).join(" | ")) }
            }
            if (root.at < root.files.length) return
            running = false
            let seen = 0
            for (let i = 0; i < pics.count; i++) {
                const p = pics.itemAt(i)
                if (p && p.status === Image.Ready && p.implicitWidth > 0) seen++
                else { root.bad++; root.say("BAD picture " + root.pictures[i]) }
            }
            root.say("sorting " + ["zebra", "Äpfel", "apple"].sort((a, b) => a.localeCompare(b)).join(",") + "; fonts " + (Qt.fontFamilies().includes("Inter") ? "Inter" : "no Inter") + ", " + Qt.fontFamilies().length)
            root.say("DONE " + root.files.length + " files, " + seen + " of " + root.pictures.length + " pictures, " + root.bad + " bad")
            Qt.quit()
        }
    }
}
