// What a screen reader is told outright: Mantel's menus and questions keep the keyboard in one place while the picked thing moves, so
// a reader that follows the keyboard hears nothing of it. teller.say("Notes") is heard as soon as nothing else comes within a moment
// (Qt 6.8's Accessible.announce; without it, or with no reader on, nothing happens).
import QtQuick

Item {
    id: root
    property string next: ""
    Accessible.role: Accessible.StaticText
    Accessible.name: "Mantel"
    function say(text) { next = text || ""; if (next !== "") soon.restart(); }
    Timer { id: soon; interval: 150; onTriggered: if (typeof root.Accessible.announce === "function") root.Accessible.announce(root.next) }
}
