// One When (or And also) of a switching rule, as board 3 shows it under the kinds: which screen and turns on / is plugged
// in, the days and times, the place, the Wi-Fi network (on it or off it), which controller or device, which app or any
// game, plugged in or on battery, docked or lid closed. changed(c) gives the condition with the change made.
import QtQuick
import QtQuick.Layouts
import Quickshell
import "activities.js" as A

ColumnLayout {
    id: cc
    property var cond: null
    signal changed(var c)
    spacing: 6
    function with1(k, v) { const c = Object.assign({}, cond); c[k] = v; changed(c); }
    readonly property var appOpts: { void AppEntries.rev; return [{ value: "", label: "Any game" }].concat((AppEntries.values || []).filter(e => e.id).map(e => ({ value: e.id, label: e.name })).sort((a, b) => a.label.localeCompare(b.label))); }

    // screen
    RowLayout {
        visible: !!cc.cond && cc.cond.when === "screen"
        spacing: 10
        SetDropdown { Layout.fillWidth: true; inset: true; title: "Which screen"
                      options: [{ value: "", label: "Any new screen" }].concat(Quickshell.screens.map(s => ({ value: s.name, label: (s.model || s.name) + " on " + s.name })))
                      current: cc.cond ? cc.cond.screen : ""; onChosen: v => cc.with1("screen", v) }
        Row { spacing: 2; RoomPill { small: true; text: "turns on"; tint: "#ffffff"; on: !!cc.cond && cc.cond.how !== "plugged"; onActivated: cc.with1("how", "on") } RoomPill { small: true; text: "is plugged in"; tint: "#ffffff"; on: !!cc.cond && cc.cond.how === "plugged"; onActivated: cc.with1("how", "plugged") } }
    }
    // time and days
    ColumnLayout {
        visible: !!cc.cond && cc.cond.when === "time"
        spacing: 6
        Flow {
            Layout.fillWidth: true; spacing: 4
            Repeater { model: 7; delegate: RoomPill { required property int index; small: true; text: A.DAY_WORDS[index]; tint: "#ffffff"; on: !!cc.cond && (cc.cond.days.length === 0 || cc.cond.days.indexOf(index) >= 0)
                onActivated: { const all = [0, 1, 2, 3, 4, 5, 6], d = cc.cond.days.length ? cc.cond.days.slice() : all.slice(); const i = d.indexOf(index); if (i >= 0) d.splice(i, 1); else d.push(index); d.sort(); cc.with1("days", d.length === 7 ? [] : d); } } }
        }
        RowLayout {
            spacing: 8
            Text { text: "From"; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 }
            SetField { width: 110; Layout.preferredWidth: 110; Layout.fillWidth: false; implicitHeight: 38; text: cc.cond ? cc.cond.from : ""; placeholder: "19:00"; onSubmitted: t => { if (A.hm(t.trim())) cc.with1("from", t.trim()); } }
            Text { text: "until"; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 }
            SetField { width: 110; Layout.preferredWidth: 110; Layout.fillWidth: false; implicitHeight: 38; text: cc.cond ? cc.cond.until : ""; placeholder: "(midnight)"; onSubmitted: t => { if (!t.trim() || A.hm(t.trim())) cc.with1("until", t.trim()); } }
            Text { Layout.fillWidth: true; wrapMode: Text.Wrap; text: "24-hour times, Enter to keep"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
        }
    }
    // place (worked out from your Wi-Fi and your devices, never GPS)
    ColumnLayout {
        visible: !!cc.cond && cc.cond.when === "place"
        spacing: 6
        readonly property var places: Object.keys(Activities.switching.places || {})
        SetDropdown { Layout.fillWidth: true; inset: true; title: "Which place"; options: (parent.places.length ? parent.places : ["Home"]).map(p => ({ value: p, label: p })); current: cc.cond ? cc.cond.place : ""; onChosen: v => cc.with1("place", v) }
        RowLayout {
            Text { Layout.fillWidth: true; wrapMode: Text.Wrap; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12
                   text: { const p = cc.cond ? cc.cond.place || "Home" : "Home"; const l = (Activities.switching.places || {})[p] || []; return p + " is " + (l.length ? "the Wi-Fi " + l.join(", ") : "no Wi-Fi yet") + ". From your Wi-Fi and your devices, never GPS."; } }
            RoomPill { small: true; enabled: RoomSwitch.ssid !== ""; text: RoomSwitch.ssid ? "Add “" + RoomSwitch.ssid + "”" : "Not on Wi-Fi now"
                       onActivated: { const p = cc.cond.place || "Home"; const pl = Object.assign({}, Activities.switching.places || {}); pl[p] = (pl[p] || []).filter(x => x !== RoomSwitch.ssid).concat([RoomSwitch.ssid]); Activities.setSwitching({ places: pl }); if (!cc.cond.place) cc.with1("place", p); } }
        }
    }
    // Wi-Fi
    RowLayout {
        visible: !!cc.cond && cc.cond.when === "wifi"
        spacing: 8
        SetField { Layout.fillWidth: true; implicitHeight: 38; text: cc.cond ? cc.cond.ssid : ""; placeholder: RoomSwitch.ssid || "The network's name"; onSubmitted: t => cc.with1("ssid", t.trim()) }
        RoomPill { small: true; visible: RoomSwitch.ssid !== ""; text: "This one"; onActivated: cc.with1("ssid", RoomSwitch.ssid) }
        Row { spacing: 2; RoomPill { small: true; text: "on it"; tint: "#ffffff"; on: !!cc.cond && !cc.cond.off; onActivated: cc.with1("off", false) } RoomPill { small: true; text: "off it"; tint: "#ffffff"; on: !!cc.cond && cc.cond.off; onActivated: cc.with1("off", true) } }
    }
    // a controller or a device
    SetDropdown {
        visible: !!cc.cond && (cc.cond.when === "controller" || cc.cond.when === "device")
        inset: true
        title: cc.cond && cc.cond.when === "controller" ? "Which controller" : "Which device"
        options: (cc.cond && cc.cond.when === "controller" ? [{ value: "", label: "Any controller" }] : []).concat(RoomSwitch.devices.map(d => ({ value: d, label: d })))
        current: cc.cond ? (cc.cond.when === "controller" ? cc.cond.which : cc.cond.device) : ""
        onChosen: v => cc.with1(cc.cond.when === "controller" ? "which" : "device", v)
    }
    Text { visible: !!cc.cond && cc.cond.when === "device" && RoomSwitch.devices.length === 0; Layout.fillWidth: true; wrapMode: Text.Wrap; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12
           text: "Connect the device (Bluetooth or USB) once and it shows here." }
    // an app or game
    SetDropdown { visible: !!cc.cond && cc.cond.when === "app"; inset: true; title: "Which app"; options: cc.appOpts; current: cc.cond ? cc.cond.app : ""; onChosen: v => cc.with1("app", v) }
    // power, dock
    Row {
        visible: !!cc.cond && (cc.cond.when === "power" || cc.cond.when === "dock")
        spacing: 2
        RoomPill { small: true; tint: "#ffffff"; text: cc.cond && cc.cond.when === "dock" ? "Docked" : "Plugged in"; on: !!cc.cond && (cc.cond.when === "dock" ? cc.cond.how !== "lid" : cc.cond.plugged); onActivated: cc.cond.when === "dock" ? cc.with1("how", "docked") : cc.with1("plugged", true) }
        RoomPill { small: true; tint: "#ffffff"; text: cc.cond && cc.cond.when === "dock" ? "Lid closed" : "On battery"; on: !!cc.cond && (cc.cond.when === "dock" ? cc.cond.how === "lid" : !cc.cond.plugged); onActivated: cc.cond.when === "dock" ? cc.with1("how", "lid") : cc.with1("plugged", false) }
    }
}
