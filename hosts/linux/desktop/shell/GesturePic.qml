// A touchpad with the fingers of one gesture on it and which way they go (Settings › Mouse & touchpad):
// gesture: "swipe3Up" ... "swipe4Right", "pinchIn", "pinchOut" (hearth-gestures' names).
import QtQuick

Rectangle {
    id: pic
    property string gesture: ""
    readonly property bool pinch: gesture.startsWith("pinch")
    readonly property int fingers: pinch ? 3 : parseInt(gesture.charAt(5)) || 3
    readonly property string way: gesture.replace(/^swipe[34]/, "")
    implicitWidth: 72; implicitHeight: 50
    radius: Math.max(4, Theme.r(8))
    color: SetStyle.sunk
    border.width: 1; border.color: Theme.line
    Accessible.ignored: true
    Canvas {
        id: cv
        anchors.fill: parent
        readonly property color dot: Theme.accent
        readonly property color line: Theme.muted
        onDotChanged: requestPaint()
        onLineChanged: requestPaint()
        onPaint: {
            const c = getContext("2d"), w = width, h = height;
            c.reset();
            c.lineWidth = 2; c.lineCap = "round"; c.lineJoin = "round";
            const arrow = (x1, y1, x2, y2) => {
                const a = Math.atan2(y2 - y1, x2 - x1), s = 5;
                c.strokeStyle = cv.line;
                c.beginPath(); c.moveTo(x1, y1); c.lineTo(x2, y2);
                c.moveTo(x2 - s * Math.cos(a - 0.7), y2 - s * Math.sin(a - 0.7)); c.lineTo(x2, y2);
                c.lineTo(x2 - s * Math.cos(a + 0.7), y2 - s * Math.sin(a + 0.7)); c.stroke();
            };
            const finger = (x, y) => { c.fillStyle = cv.dot; c.beginPath(); c.arc(x, y, 4, 0, 2 * Math.PI); c.fill(); };
            if (pic.pinch) {
                for (const a of [-2.5, -0.64, 1.57]) {
                    const far = [w / 2 + 25 * Math.cos(a), h / 2 + 18 * Math.sin(a)], near = [w / 2 + 11 * Math.cos(a), h / 2 + 8 * Math.sin(a)];
                    const at = pic.gesture === "pinchIn" ? far : near, to = pic.gesture === "pinchIn" ? near : far;
                    arrow(at[0], at[1], to[0], to[1]);
                    finger(at[0], at[1]);
                }
                return;
            }
            const up = pic.way === "Up", down = pic.way === "Down", left = pic.way === "Left";
            const n = pic.fingers;
            for (let i = 0; i < n; i++) {
                const along = (i - (n - 1) / 2);
                if (up || down) {
                    const x = w / 2 + along * 13, y = up ? h - 14 : 14;
                    arrow(x, y, x, up ? 11 : h - 11);
                    finger(x, y);
                } else {
                    const y = h / 2 + along * 10, x = left ? w - 18 : 18;
                    arrow(x, y, left ? 14 : w - 14, y);
                    finger(x, y);
                }
            }
        }
    }
}
