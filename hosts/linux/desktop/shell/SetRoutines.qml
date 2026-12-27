// Settings › Hearth › Routines (docs/mockups/checklists/mantel-rise.md): how many are on, each with its switch, and Open
// Routines, where they're made and changed (RoutinesWindow.qml). The same file and the same rules: Routines.qml writes it.
import QtQuick
import QtQuick.Layouts
import "rise-routines.js" as RT

SetPage {
    id: page
    title: "Routines"
    readonly property var ro: SettingsNav.routines
    readonly property var all: ro ? ro.list : []
    readonly property int on: all.filter(r => r.on).length

    SetRow {
        title: page.ro && page.ro.broken ? "Your routines can't be read" : page.all.length === 0 ? "No routines yet" : page.on === 1 ? "1 routine is on" : page.on + " routines are on"
        sub: page.ro && page.ro.broken ? "None run, and nothing is saved until the file is put right. Open Routines to see more." : "Your PC does these by itself when something happens, and puts things back after"
        chip: "Open Routines"
        onActivated: if (page.ro) page.ro.open()
    }
    SetHeader { visible: page.all.length > 0; text: "Your routines" }
    Repeater {
        model: page.all
        SetSwitch {
            required property var modelData
            title: page.ro.nameOf(modelData)
            sub: RT.whenText(modelData.when, page.ro.names)
            enabled: !page.ro.broken
            checked: modelData.on === true
            onToggled: v => page.ro.turn(modelData, v)
        }
    }
}
