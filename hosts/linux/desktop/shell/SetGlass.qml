// Hearth Settings › Personalization › Glass (the owner, Dec 12, 2026: "also needs a blur setting"): Liquid Glass's
// blur, from Clear (0) to Frosted (100), and how clear the glass is, with a live preview drawn by the glass itself
// (GlassPane.qml over a picture of your wallpaper and an app window). Both are remembered in desktop.json and change
// only when you move them; Mantel's glass follows at once, and on Firebox the blur of the windows behind the glass
// follows too (FireboxLink.qml hands it to Firebox).
import QtQuick
import QtQuick.Layouts
import Quickshell

SetPage {
    id: page
    title: "Glass"
    // the preview follows the slider while it moves; saved a moment after it stops
    property int blur: Settings.glassBlur
    property int clear: Settings.glassClear
    Connections { target: Settings; function onGlassBlurChanged() { page.blur = Settings.glassBlur; } function onGlassClearChanged() { page.clear = Settings.glassClear; } }
    Timer { id: saveBlur; interval: 300; onTriggered: Settings.glassBlur = page.blur }
    Timer { id: saveClear; interval: 300; onTriggered: Settings.glassClear = page.clear }
    // "Use Firebox": hearth-your-desktop (session.conf HEARTH_FIREBOX, on unless you turned it off), read live when the page opens
    property var desk: null
    property string fbMsg: ""
    property bool fbBad: false
    SetJob { id: deskJob; helper: "hearth-your-desktop" }
    Component.onCompleted: deskJob.run(["status"], r => page.desk = r, e => { page.fbMsg = e; page.fbBad = true; })

    readonly property string wall: Theme.wall
    readonly property string scene: wall.startsWith("anim:") ? wall.slice(5) : ""
    readonly property string picture: wall.startsWith("builtin:") ? Qt.resolvedUrl("images/wallpapers/" + wall.slice(8) + ".jpg")
        : wall.startsWith("/") ? "file://" + wall.split("/").map(encodeURIComponent).join("/")
        : ["lava", "aurora", "tide", "ridges", "motes"].indexOf(scene) >= 0 ? Qt.resolvedUrl("images/wall-" + scene + ".jpg") : ""

    SetCardGroup {
        title: "Liquid Glass"
        // Glass on or off, on any layout (the owner, Dec 12: "glass should be able to be on the old look as well").
        // The bar's shape is the layout's (Bar and dock › Layout: Liquid Glass or the classic ones); this is only the
        // material. Not chosen: the look's own (on for the Glass look and the Liquid Glass layout).
        SetSwitch {
            objectName: "glassMaterial"
            icon: "sparkle"; title: "Glass"
            sub: Theme.glassOn ? "On: the bar, menus and panels are see-through glass, blurred as you set below"
                               : "Off: solid panels in your look's colours"
            chip: Settings.glassMaterial === "" ? "look's own" : ""
            checked: Theme.glassOn
            onToggled: v => Settings.glassMaterial = v ? "on" : "off"
        }
        // The preview: your wallpaper, an app window behind, and a piece of glass over both.
        SetPanel {
            id: prev
            implicitHeight: 230
            clip: true
            Item {
                id: behind
                anchors { fill: parent; margins: 1 }
                Rectangle { anchors.fill: parent; radius: SetStyle.bigRadius; color: Theme.bg }
                Image {
                    anchors.fill: parent
                    source: page.picture
                    fillMode: Image.PreserveAspectCrop
                    sourceSize.width: 960
                    asynchronous: true
                    onStatusChanged: if (status === Image.Ready) glass.refresh()
                }
                // an app window, with words and stripes, so the blur is easy to see
                Rectangle {
                    x: parent.width * 0.12; y: 26; width: parent.width * 0.46; height: 170; radius: 10
                    color: Theme.panel
                    border.width: 1; border.color: Theme.line
                    Row {
                        x: 14; y: 44; spacing: 9
                        Repeater { model: 6; delegate: Rectangle { required property int index; width: 14; height: 110; radius: 3; color: ["#e8505b", "#f9a03f", "#f6d743", "#4cb944", "#2e86de", "#8e44ad"][index] } }
                    }
                    Text { x: 14; y: 12; text: "Files"; color: Theme.text; font.family: Theme.font; font.pixelSize: 15; font.weight: Font.DemiBold }
                    Text { x: 150; y: 70; text: "Behind\nthe glass"; color: Theme.text; font.family: Theme.font; font.pixelSize: 22; font.weight: Font.Bold }
                }
            }
            GlassPane {
                id: glass
                x: parent.width * 0.42; y: 46; width: Math.min(320, parent.width * 0.48); height: 140
                rad: 30
                source: behind
                blurValue: page.blur
                clearValue: page.clear
                Text {
                    anchors.centerIn: parent
                    text: page.blur === 0 ? "Clear" : page.blur >= 100 ? "Frosted" : "Glass"
                    color: Theme.text; font.family: Theme.font; font.pixelSize: 40; font.weight: Font.DemiBold
                }
            }
        }
        SetSlider {
            icon: "sparkle"; title: "Blur"
            sub: "How blurred what's behind the glass is: Clear shows it sharp, Frosted softens it. On Firebox it's the real windows behind, changed at once"
            value: page.blur / 100; step: 0.05
            valueText: page.blur === 0 ? "Clear" : page.blur === 100 ? "Frosted" : page.blur + "%"
            onMoved: v => { page.blur = Math.round(v * 20) * 5; saveBlur.restart(); }
        }
        SetSlider {
            icon: "palette"; title: "See through"
            sub: "How clear or frosted the glass is: clearer shows more of what's behind it, frosted puts more of the look's colour in it so words stand out"
            value: page.clear / 100; step: 0.05
            valueText: page.clear + "%"
            onMoved: v => { page.clear = Math.round(v * 20) * 5; saveClear.restart(); }
        }
        SetSwitch {
            icon: "palette"; title: "Tint the glass with your accent"
            checked: Settings.glassTint
            onToggled: v => Settings.glassTint = v
        }
        SetSwitch {
            icon: "batt"; title: "Solid glass on battery"
            sub: "Uses a little less power while the PC runs on its battery"
            checked: Settings.glassBattery
            onToggled: v => Settings.glassBattery = v
        }
        // Firebox (Hearth's compositor, based on labwc; the one Mantel runs on since Dec 12, 2026): the real windows
        // behind the glass, blurred. On unless you turned it off; stock labwc is the safe fallback whenever it can't run
        // (and Mantel says why). Everything else about it, live: Settings › Hearth › Firebox.
        SetSwitch {
            icon: "desktops"; title: "Use Firebox"
            readonly property bool here: !!page.desk && !!page.desk.fireboxHere
            interactive: !!page.desk
            checked: !page.desk || !!page.desk.firebox
            chip: !page.desk ? "" : page.desk.wmNow === "firebox" ? "running"
                : page.desk.firebox && (page.desk.fireboxPaused || page.desk.wmNow === "labwc") ? "on labwc" : ""
            chipKind: !page.desk || page.desk.wmNow === "firebox" ? "ok" : "warn"
            sub: !page.desk ? "Checking…"
                : !page.desk.firebox ? "Off: Mantel runs on stock labwc, and the glass blurs only your wallpaper. Turn it on to see the windows behind the glass, blurred."
                : !here ? "On, but Firebox isn't on this PC yet, so Mantel is on stock labwc, the safe fallback. It comes with the Session update in the Hearth Store."
                : page.desk.wmNow === "firebox" ? "On: Mantel runs on Firebox, Hearth's own compositor, so you see the windows behind the glass, blurred."
                : page.desk.fireboxPaused || page.desk.wmNow === "labwc" ? "On, but Mantel is on stock labwc, the safe fallback, right now. Settings › Hearth › Firebox says why and can try it again."
                : "On: Hearth's own compositor shows the windows behind the glass, blurred. If it can't start, Mantel opens on stock labwc, the safe fallback, and says why."
            onToggled: v => deskJob.run(["firebox", v ? "on" : "off"], r => { page.desk = r; page.fbMsg = v ? "Firebox is on from the next time Desktop Mode starts ✓" : "Stock labwc from the next time Desktop Mode starts ✓"; page.fbBad = false; },
                                        e => { page.fbMsg = e; page.fbBad = true; })
        }
        SetLinkCard {   // why it's on labwc, and Try Firebox again
            visible: !!page.desk && page.desk.firebox && page.desk.wmNow !== "firebox"
            target: "firebox"
        }
        SetRow {   // (red flag 20: never a dead end) the state couldn't be read: say so, and try again
            visible: !page.desk && page.fbBad
            icon: "restart"; title: "Couldn't check Firebox"
            sub: page.fbMsg + " · Try again"
            onActivated: { page.fbMsg = ""; page.fbBad = false; deskJob.run(["status"], r => page.desk = r, e => { page.fbMsg = e; page.fbBad = true; }); }
        }
        Text {
            visible: page.fbMsg !== "" && !!page.desk
            Layout.fillWidth: true; Layout.leftMargin: 4
            text: page.fbMsg
            color: page.fbBad ? Theme.danger : Theme.muted; font.family: Theme.font; font.pixelSize: 12; wrapMode: Text.WordWrap
        }
        Text {
            Layout.fillWidth: true; Layout.leftMargin: 4
            text: !Theme.glassOn ? "Glass is off: these apply when you turn it on (above)."
                : Theme.glassOff ? "The glass is solid right now (Solid glass on battery, Reduce see-through or Panel transparency), so nothing is see-through."
                : DeskState.firebox ? "On Firebox: Mantel and Hearth's apps show the real windows behind them, blurred as much as Blur says. Changes show at once."
                : "Mantel isn't on Firebox right now (it's on stock labwc, the safe fallback), so the glass shows only your wallpaper, blurred. On Firebox it shows the windows behind it."
            color: Theme.muted; font.family: Theme.font; font.pixelSize: 12; wrapMode: Text.WordWrap
        }
    }
}
