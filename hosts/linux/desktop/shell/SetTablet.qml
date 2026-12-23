// Hearth Settings › System › Drawing tablet: the screen the pen draws on, the tablet turned round, the pen's two buttons,
// and the pen as a plain mouse; labwc's own settings through hearth-system tablet / tablet-set (~/.config/nimbus/
// tablet.json, merged). The same page as the Rust Settings' cats/bt_tablet.rs. Opening it writes nothing.
import QtQuick
import QtQuick.Layouts

SetPage {
    id: page
    title: "Drawing tablet"
    property var st: null
    property string message: ""
    readonly property var screens: [{ value: "", label: "Every screen" }].concat(((st || {}).screens || []).map(s => ({ value: s.name, label: s.label })))
    readonly property var jobs: [{ value: "Right", label: "Right-click" }, { value: "Middle", label: "Middle-click" }, { value: "Side", label: "Back" }]
    function put(k, v) {
        const o = {}; o[k] = v;
        job.run(["tablet-set"], r => { page.st = r; page.message = ""; }, e => { page.message = e; page.load(); }, JSON.stringify(o));
    }
    function load() { job.run(["tablet"], r => page.st = r, e => page.message = e); }
    Component.onCompleted: load()
    SetJob { id: job; helper: "hearth-system" }

    SetCardGroup {
        title: "Pen"
        visible: !!page.st
        SetRow {
            interactive: false; chevron: false; icon: "info"
            title: page.st && page.st.pens.length ? page.st.pens.join(", ") : "No drawing tablet is connected now"
            sub: page.st && page.st.pens.length ? "Connected" : "What you choose is kept for when one is"
        }
        SetDropdown {
            icon: "display"; title: "Screen it draws on"; sub: "The whole tablet covers this screen"
            options: page.screens; current: page.st ? page.st.screen : ""
            onChosen: v => page.put("screen", v)
        }
        SetChoice {
            icon: "sync"; title: "Tablet turned"; sub: "Upside down is for left-handed use"
            options: [{ value: 0, label: "No" }, { value: 90, label: "90°" }, { value: 180, label: "Upside down" }, { value: 270, label: "270°" }]
            current: page.st ? page.st.rotate : 0
            onChosen: v => page.put("rotate", v)
        }
        SetChoice {
            icon: "edit"; title: "Pen's lower button"
            options: page.jobs; current: page.st ? page.st.button1 : ""
            onChosen: v => page.put("button1", v)
        }
        SetChoice {
            icon: "edit"; title: "Pen's upper button"
            options: page.jobs; current: page.st ? page.st.button2 : ""
            onChosen: v => page.put("button2", v)
        }
        SetSwitch {
            icon: "mouse"; title: "Use the pen as a mouse"; sub: "For apps that don't know pens. Pressure isn't sent while it's on"
            checked: !!page.st && page.st.mouse
            onToggled: on => page.put("mouse", on)
        }
    }
    SetCardGroup {
        title: "Touchscreen"
        visible: !!page.st && page.st.touchscreens.length > 0
        SetDropdown {
            icon: "display"; title: "Screen it's on"; sub: "With more than one screen, touches go to this one"
            options: page.screens; current: page.st ? page.st.touchScreen : ""
            onChosen: v => page.put("touchScreen", v)
        }
    }
    SetBanner { visible: page.message !== ""; kind: "bad"; title: "That didn't change"; sub: page.message }
}
