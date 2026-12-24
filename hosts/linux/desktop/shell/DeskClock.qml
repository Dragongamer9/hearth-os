// The desktop clock and weather (Mantel 2026, Settings › Appearance › Desktop clock and weather): a big clock, the
// date and Hearth Weather's line at the bottom left of the main screen, drawn on the wallpaper (under every window,
// never in the way of a click). Each look dresses it its own way: Gaming glows, Synthwave is chrome, Cabin is a
// wooden plaque, Glass is thin.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io

Item {
    id: root
    SystemClock { id: clock; precision: SystemClock.Minutes }
    property var weather: ({})
    Process {
        id: wx
        running: true
        command: ["hearth-time", "--weather-summary"]
        stdout: StdioCollector { onStreamFinished: { try { root.weather = JSON.parse(text.trim().split("\n").pop() || "{}"); } catch (e) { root.weather = {}; } } }
    }
    Timer { interval: 900000; running: true; repeat: true; onTriggered: wx.running = true }

    readonly property string look: Theme.look
    // the glass board's clock card (board 1) belongs to the Liquid Glass layout, on any look (the glass/layout split)
    readonly property bool liquid: Theme.liquid
    readonly property real k: Math.max(0.6, Math.min(1.3, height / 1080))
    readonly property string timeText: look === "gaming" ? Qt.formatTime(clock.date, "HH:mm") : Settings.clockTime(clock.date)
    readonly property string dateText: Qt.formatDate(clock.date, "dddd, d MMMM") + (weather.line ? "   ·   " + weather.line : "")
    // The glass card's temperature, in the unit Hearth Weather gives (the person's own choice there; °F on a US PC).
    // Nothing is made up: no place chosen, no temperature.
    readonly property string tempText: {
        const n = parseFloat(String(weather.temp || "").replace("°", ""));
        return isNaN(n) ? "" : Math.round(n) + " " + (weather.unit || "°");
    }
    readonly property string wxIcon: {
        const t = String(weather.text || "").toLowerCase();
        if (t.indexOf("rain") >= 0 || t.indexOf("drizzle") >= 0 || t.indexOf("shower") >= 0) return "rain";
        if (t.indexOf("snow") >= 0) return "snow";
        if (t.indexOf("cloud") >= 0 || t.indexOf("fog") >= 0 || t.indexOf("overcast") >= 0) return weather.day === false ? "cloud" : "partly";
        return weather.day === false ? "moon" : "sun";
    }
    // Hearth Weather (hearth-time) on this PC: without it the card says so and offers the Hearth Store.
    property bool wxApp: true
    Process {
        id: wxHas
        running: root.liquid
        command: ["sh", "-c", "command -v hearth-time >/dev/null && echo yes || echo no"]
        stdout: StdioCollector { onStreamFinished: root.wxApp = text.indexOf("yes") >= 0 }
    }
    // What a click on the card does (the click lands on the desktop's layer, Desktop.qml, which asks DeskState).
    function cardClicked() {
        if (root.wxApp) Quickshell.execDetached(["hearth-weather"]);
        else Quickshell.execDetached(["hearth-store-app"]);
        wx.running = false; wxLater.restart();
    }
    Timer { id: wxLater; interval: 20000; onTriggered: wx.running = true }   // a place just chosen shows up soon after

    // Glass (board 1): a glass card at the top right: the time, the day and date, the weather and the temperature.
    Item {
        id: glassCard
        visible: root.liquid
        readonly property real pad: 22 * root.k
        anchors { right: parent.right; top: parent.top; rightMargin: 28 * root.k; topMargin: 28 * root.k + DeskState.topInset }
        width: Math.min(parent.width - 56 * root.k, Math.max(300 * root.k, glassRow.implicitWidth + 2 * pad))
        height: glassRow.implicitHeight + 2 * pad
        Loader {
            anchors.fill: parent
            source: "Frame.qml"
            onLoaded: item.rad = Qt.binding(() => 30 * root.k)
        }
        RowLayout {
            id: glassRow
            anchors { fill: parent; margins: glassCard.pad }
            spacing: 24 * root.k
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2 * root.k
                Text {
                    text: root.timeText
                    color: Theme.text
                    font.family: Theme.font
                    font.pixelSize: Math.round(52 * root.k)
                    font.weight: Font.DemiBold
                }
                Text {
                    text: Qt.formatDate(clock.date, "dddd, MMMM d")
                    color: Theme.muted
                    font.family: Theme.font
                    font.pixelSize: Math.round(16 * root.k)
                }
            }
            ColumnLayout {
                Layout.alignment: Qt.AlignTop | Qt.AlignRight
                spacing: 6 * root.k
                // Set: the weather's picture and the temperature under it.
                Icon {
                    visible: root.tempText !== ""
                    Layout.alignment: Qt.AlignHCenter
                    name: root.wxIcon
                    size: Math.round(34 * root.k)
                    color: Theme.text
                }
                Text {
                    visible: root.tempText !== ""
                    Layout.alignment: Qt.AlignHCenter
                    text: root.tempText
                    color: Theme.text
                    font.family: Theme.font
                    font.pixelSize: Math.round(17 * root.k)
                }
                // Not set (or no Hearth Weather): what's missing, and a clear-glass pill that fixes it.
                Text {
                    visible: root.tempText === ""
                    Layout.alignment: Qt.AlignRight
                    text: root.wxApp ? "No weather yet" : "Hearth Weather isn't on this PC"
                    color: Theme.muted
                    font.family: Theme.font
                    font.pixelSize: Math.round(13 * root.k)
                }
                Rectangle {
                    visible: root.tempText === ""
                    Layout.alignment: Qt.AlignRight
                    implicitWidth: setWords.implicitWidth + 28 * root.k
                    implicitHeight: 32 * root.k
                    radius: height / 2
                    color: Theme.tile
                    border.width: 1
                    border.color: Theme.tileEdge
                    Text {
                        id: setWords
                        anchors.centerIn: parent
                        text: root.wxApp ? "Choose a place" : "Get it in the Hearth Store"
                        color: Theme.text
                        font.family: Theme.font
                        font.pixelSize: Math.round(13 * root.k)
                        font.weight: Font.DemiBold
                    }
                }
            }
        }
    }
    // Where the card is, for the desktop's layer above it (it takes the click and calls cardClicked()).
    readonly property rect cardRect: glassCard.visible ? Qt.rect(glassCard.x, glassCard.y, glassCard.width, glassCard.height) : Qt.rect(0, 0, 0, 0)
    onCardRectChanged: DeskState.clockCard = cardRect.width > 0 ? { x: cardRect.x, y: cardRect.y, w: cardRect.width, h: cardRect.height, click: root.cardClicked } : null
    Component.onDestruction: DeskState.clockCard = null

    Rectangle {   // Cabin's wooden plaque
        visible: root.look === "cabin"
        x: col.x - 28 * root.k; y: col.y - 18 * root.k
        width: col.width + 56 * root.k; height: col.height + 36 * root.k
        radius: 10 * root.k
        color: "#5a3a22"
        border.color: "#2e1d10"; border.width: 3
        gradient: Gradient {
            GradientStop { position: 0; color: "#6b4528" }
            GradientStop { position: 0.5; color: "#573620" }
            GradientStop { position: 1; color: "#3f2716" }
        }
        Repeater {
            model: 6
            delegate: Rectangle { required property int index; x: 6; width: parent.width - 12; y: 8 + index * (parent.height - 16) / 6; height: 1; color: "#33000000" }
        }
    }
    Column {
        id: col
        visible: !root.liquid
        x: 80 * root.k
        anchors.bottom: parent.bottom
        anchors.bottomMargin: Math.max(110, DeskState.bottomInset + 60) * root.k
        spacing: 4 * root.k
        Text {
            text: root.timeText
            color: root.look === "gaming" ? "#e8fbff" : root.look === "synthwave" ? "#ffe9fb" : root.look === "cabin" ? "#ffe2bf" : "#ffffff"
            style: root.look === "gaming" || root.look === "synthwave" ? Text.Outline : Text.Normal
            styleColor: root.look === "gaming" ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.6) : Qt.rgba(Theme.flame.r, Theme.flame.g, Theme.flame.b, 0.7)
            font.family: root.look === "gaming" ? "DejaVu Sans Condensed" : Theme.font
            font.pixelSize: Math.round((root.look === "cabin" ? 72 : 150) * root.k)
            font.weight: root.liquid ? Font.Light : Font.Bold
            font.italic: root.look === "synthwave"
        }
        Text {
            text: root.look === "gaming" ? root.dateText.toUpperCase() : root.dateText
            color: root.look === "gaming" ? Theme.flame : root.look === "cabin" ? "#f1d3ad" : "#f4f4f4"
            font.family: Theme.font
            font.pixelSize: Math.round((root.look === "cabin" ? 18 : 28) * root.k)
            font.letterSpacing: root.look === "gaming" ? 6 * root.k : 0
            font.bold: root.look === "gaming"
            style: Text.Raised; styleColor: "#66000000"
        }
    }
}
