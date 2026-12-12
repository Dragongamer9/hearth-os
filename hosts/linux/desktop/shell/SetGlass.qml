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

    readonly property string wall: Theme.wall
    readonly property string scene: wall.startsWith("anim:") ? wall.slice(5) : ""
    readonly property string picture: wall.startsWith("builtin:") ? Qt.resolvedUrl("images/wallpapers/" + wall.slice(8) + ".jpg")
        : wall.startsWith("/") ? "file://" + wall.split("/").map(encodeURIComponent).join("/")
        : ["lava", "aurora", "tide", "ridges", "motes"].indexOf(scene) >= 0 ? Qt.resolvedUrl("images/wall-" + scene + ".jpg") : ""

    SetCardGroup {
        title: "Liquid Glass"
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
            sub: "How blurred what's behind the glass is: Clear shows it sharp, Frosted softens it"
            value: page.blur / 100; step: 0.05
            valueText: page.blur === 0 ? "Clear" : page.blur === 100 ? "Frosted" : page.blur + "%"
            onMoved: v => { page.blur = Math.round(v * 20) * 5; saveBlur.restart(); }
        }
        SetSlider {
            icon: "palette"; title: "How clear the glass is"
            sub: "Less clear puts a little more of the look's colour in the glass, so words on it stand out more"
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
        Text {
            Layout.fillWidth: true; Layout.leftMargin: 4
            text: Theme.look !== "glass" ? "These change the Glass look (Personalization › Look); the look you have now isn't glass."
                : DeskState.firebox ? "On Firebox the glass blurs the windows behind it too."
                : "The glass blurs your wallpaper behind it. With Firebox (Hearth's compositor) it blurs the windows behind it too."
            color: Theme.muted; font.family: Theme.font; font.pixelSize: 12; wrapMode: Text.WordWrap
        }
    }
}
