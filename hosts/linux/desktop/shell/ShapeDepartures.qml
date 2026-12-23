// A departure board (the model railroad): the block's list on flaps, soonest first: when, what, and how it's going. Four
// rows; today's times, another day's name. A row that's a running job opens it, any other press opens Today. A flap turns
// over only when its letter changes (Reduce motion: it just changes).
import QtQuick

ShapeBase {
    id: dep
    readonly property var rows: {
        const o = [];
        for (const i of (knows ? knows.items : []).slice(0, 4)) {
            const today = !i.day || i.day === Qt.formatDate(knows.time, "ddd");
            o.push({ a: String(today ? i.when || "" : i.day), b: String(i.title || ""), c: String(i.line || ""), good: i.good === true, item: i });
        }
        if (!o.length) o.push({ a: "", b: "Nothing", c: "coming up", good: false, item: null });
        while (o.length < 4) o.push({ a: "", b: "", c: "", good: false, item: null });
        return o;
    }
    Rectangle { anchors.fill: parent; radius: 9 * dep.k; color: "#131715" }
    Rectangle { anchors { fill: parent; margins: 6 * dep.k } radius: 5 * dep.k; color: "#2b332f" }
    WorldText { x: 31 * dep.k; width: 400 * dep.k; base: 45 * dep.k; narrow: true; heavy: 700; size: 29 * dep.k; color: "#efe4c8"; text: dep.knows ? dep.knows.title : "Today" }
    WorldText { anchors { right: parent.right; rightMargin: 33 * dep.k } base: 45 * dep.k; narrow: true; heavy: 700; size: 29 * dep.k; color: "#efe4c8"; text: dep.knows ? Qt.formatTime(dep.knows.time, Settings.clock24 ? "HH:mm" : "h:mm AP") : "" }
    component Flaps: Row {
        id: fl
        property string words: ""
        property int count: 5
        property color tint: "#ffd45e"
        readonly property string shown: words.toUpperCase()
        spacing: 3 * dep.k
        Repeater {
            model: fl.count
            delegate: Rectangle {
                id: one
                required property int index
                readonly property string ch: index < fl.shown.length ? fl.shown.charAt(index) : " "
                width: 20 * dep.k; height: 42.6 * dep.k; radius: 3 * dep.k; color: "#1b201d"
                onChChanged: if (!Theme.still && !dep.preview) turn.restart()
                transform: Scale { id: turned; origin.y: one.height / 2 }
                SequentialAnimation { id: turn; PauseAnimation { duration: one.index * 14 } NumberAnimation { target: turned; property: "yScale"; from: 0.05; to: 1; duration: 150; easing.type: Easing.OutCubic } }
                WorldText { visible: one.ch !== " "; width: parent.width; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideNone; base: 32 * dep.k; narrow: true; heavy: 600; size: 30 * dep.k; color: fl.tint; text: one.ch }
                Rectangle { y: 21 * dep.k; width: parent.width; height: Math.max(1, 2 * dep.k); color: "#000000"; opacity: 0.55 }
            }
        }
    }
    Repeater {
        model: 4
        delegate: Item {
            id: rowI
            required property int index
            readonly property var r: dep.rows[index]
            x: 31 * dep.k; y: (65 + index * 56) * dep.k; width: dep.width - 62 * dep.k; height: 43 * dep.k
            Flaps { words: rowI.r.a; count: 5 }
            Flaps { x: 136 * dep.k; words: rowI.r.b; count: 13 }
            Flaps { x: 456 * dep.k; words: rowI.r.c; count: 11; tint: rowI.r.good ? "#9fe0b2" : "#ffd45e" }
            Accessible.role: Accessible.ListItem
            Accessible.name: [rowI.r.a, rowI.r.b, rowI.r.c].filter(x => x !== "").join(", ")
        }
    }
}
