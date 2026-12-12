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
    readonly property real k: Math.max(0.6, Math.min(1.3, height / 1080))
    readonly property string timeText: Qt.formatTime(clock.date, Settings.clock24 || look === "gaming" ? "HH:mm" : "h:mm")
    readonly property string dateText: Qt.formatDate(clock.date, "dddd, d MMMM") + (weather.line ? "   ·   " + weather.line : "")
    // The glass card always shows °F (the board). A Celsius reading is converted; nothing is invented when weather isn't set.
    readonly property string degreesF: {
        const n = parseFloat(String(weather.temp || "").replace("°", ""));
        if (isNaN(n)) return "";
        const f = weather.unit === "°C" ? n * 9 / 5 + 32 : n;
        return Math.round(f) + " °F";
    }
    readonly property string wxIcon: {
        const t = String(weather.text || "").toLowerCase();
        if (weather.day === false && t.indexOf("clear") >= 0) return "moon";
        if (t.indexOf("rain") >= 0 || t.indexOf("snow") >= 0 || t.indexOf("cloud") >= 0 || t.indexOf("fog") >= 0 || t.indexOf("overcast") >= 0) return "cloud";
        return weather.day === false ? "moon" : "sun";
    }
    property string wxNote: ""
    function openWeather() {
        wxOpen.running = false;
        wxOpen.running = true;
    }
    Process {
        id: wxOpen
        command: ["sh", "-c", "command -v hearth-time >/dev/null && exec hearth-time; echo missing"]
        stdout: StdioCollector { onStreamFinished: if (text.indexOf("missing") >= 0) root.wxNote = "Weather isn't on this PC" }
    }

    // Glass (board 1): a glass card at the top right. Time, the day and date, the weather and °F.
    Item {
        id: glassCard
        visible: root.look === "glass"
        anchors { right: parent.right; top: parent.top; rightMargin: 28 * root.k; topMargin: 28 * root.k }
        width: Math.min(parent.width - 56 * root.k, Math.max(220, 300 * root.k))
        height: glassRow.implicitHeight + 28 * root.k
        Loader {
            anchors.fill: parent
            source: "Frame.qml"
            onLoaded: item.rad = Qt.binding(() => Math.min(glassCard.width, glassCard.height) / 2)
        }
        RowLayout {
            id: glassRow
            anchors { fill: parent; leftMargin: 22 * root.k; rightMargin: 22 * root.k; topMargin: 12 * root.k; bottomMargin: 12 * root.k }
            spacing: 16 * root.k
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 0
                Text {
                    text: root.timeText
                    color: Theme.text
                    font.family: Theme.font
                    font.pixelSize: Math.round(40 * root.k)
                    font.weight: Font.Light
                }
                Text {
                    text: Qt.formatDate(clock.date, "dddd, MMMM d")
                    color: Theme.muted
                    font.family: Theme.font
                    font.pixelSize: Math.round(14 * root.k)
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }
            }
            ColumnLayout {
                spacing: 2
                Layout.alignment: Qt.AlignVCenter
                RowLayout {
                    spacing: 6
                    Layout.alignment: Qt.AlignRight
                    Icon { name: root.wxIcon; size: Math.round(22 * root.k); color: Theme.text; visible: root.degreesF !== "" }
                    Text {
                        text: root.degreesF !== "" ? root.degreesF : (root.wxNote !== "" ? root.wxNote : "Weather isn't set")
                        color: Theme.text
                        font.family: Theme.font
                        font.pixelSize: Math.round(root.degreesF !== "" ? 16 * root.k : 12 * root.k)
                        wrapMode: Text.WordWrap
                        Layout.maximumWidth: 110 * root.k
                    }
                }
            }
        }
        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: root.openWeather()
        }
    }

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
        visible: root.look !== "glass"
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
            font.weight: root.look === "glass" ? Font.Light : Font.Bold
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
