// GNOME Tweaks' Appearance and Window title bars (GnomeTools.qml; docs/mockups/whole-themes/gnome-3-yours): the cursor,
// the icons and older apps' theme (hearth-lookset, the same choices as Settings › Fonts, cursor & icons), and which
// buttons the title bars have and on which side (desktop.json "windowButtons", put on by hearth-system).
//   part: "look" | "titlebars"
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io

SetPage {
    id: page
    title: part === "titlebars" ? "Window title bars" : "Appearance"
    property var st: null              // hearth-lookset status
    property string message: ""
    readonly property var s: st ? st.saved : ({})
    function opts(list, def) { return [{ value: "", label: "Hearth's (" + def + ")" }].concat((list || []).map(f => ({ value: f.id, label: f.name }))); }
    SetJob { id: job; helper: "hearth-lookset" }
    Component.onCompleted: if (part !== "titlebars") job.run(["status"], r => page.st = r, e => page.message = e)
    function pick(key, v) {
        const req = {}; req[key] = v === "" ? null : v;
        job.run(["set"], r => { page.st = Object.assign({}, page.st, { saved: r.saved, effective: r.effective }); page.message = "Saved. Apps opened from now on use it."; }, e => page.message = e, JSON.stringify(req), "set");
    }

    SetCardGroup {
        visible: page.part !== "titlebars"
        title: "Styles"
        SetDropdown { title: "Cursor"; boxWidth: 230; options: page.opts(page.st ? page.st.cursors : [], "Breeze"); current: page.s.cursor || ""; onChosen: v => page.pick("cursor", v) }
        SetDropdown { title: "Icons"; boxWidth: 230; options: page.opts(page.st ? page.st.icons : [], "light or dark"); current: page.s.icons || ""; onChosen: v => page.pick("icons", v) }
        SetDropdown { title: "Older apps"; boxWidth: 230; options: page.opts(page.st ? page.st.gtkThemes : [], "your look's colors"); current: page.s.gtk || ""; onChosen: v => page.pick("gtk", v) }
        Text { visible: page.message !== ""; Layout.fillWidth: true; Layout.leftMargin: 4; text: page.message; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13; wrapMode: Text.WordWrap }
    }

    // labwc's title bar text, "left buttons:right buttons" (hearth-layout layout.rs titlebar)
    readonly property string bar: Settings.windowButtons !== "" ? Settings.windowButtons : "icon:iconify,max,close"
    readonly property string side: bar.split(":")[0].indexOf("close") >= 0 ? "left" : "right"
    readonly property var has: bar.split(/[:,]/)
    function put(min, max, sd) {
        const l = sd === "left" ? ["close"].concat(min ? ["iconify"] : [], max ? ["max"] : []) : [].concat(min ? ["iconify"] : [], max ? ["max"] : [], ["close"]);
        Settings.windowButtons = sd === "left" ? l.join(",") + ":" : "icon:" + l.join(",");
        putOn.restart();
    }
    Timer { id: putOn; interval: 500; onTriggered: Quickshell.execDetached(["python3", decodeURIComponent(Qt.resolvedUrl("hearth-system").toString().replace(/^file:\/\//, "")), "window-buttons"]) }
    SetCardGroup {
        title: "Title bars"
        SetSwitch { title: "Minimize"; showState: false; checked: page.has.indexOf("iconify") >= 0; onToggled: on => page.put(on, page.has.indexOf("max") >= 0, page.side) }
        SetSwitch { title: "Maximize"; showState: false; checked: page.has.indexOf("max") >= 0; onToggled: on => page.put(page.has.indexOf("iconify") >= 0, on, page.side) }
        SetChoice { title: "Buttons on"; options: [{ value: "left", label: "Left" }, { value: "right", label: "Right" }]; current: page.side; onChosen: v => page.put(page.has.indexOf("iconify") >= 0, page.has.indexOf("max") >= 0, v) }
    }
}
