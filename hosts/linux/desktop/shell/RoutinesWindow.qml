// The Routines window (board 5 of docs/mockups/mantel-rise and android-style): yours with their switches, Ideas, what happened,
// a new one step by step, and Say it. What it does is Routines.qml's; `ro` is that.
import QtQuick
import QtQuick.Layouts
import Quickshell
import "rise-routines.js" as RT

FloatingWindow {
    id: win
    property var ro: null
    title: "Routines"
    readonly property var scr: MainScreen.screen
    implicitWidth: Math.min(1580, (scr ? scr.width : 1920) - 40); implicitHeight: Math.min(850, (scr ? scr.height : 1080) - 150)
    color: Rise.s
    visible: true
    onVisibleChanged: if (!visible && ro) ro.shown = false
    Component.onCompleted: { Rise.wanted = true; if (!draft) draft = blank(); }
    Component.onDestruction: Rise.wanted = false

    property string tab: "yours"         // yours | ideas | log
    property var draft: null             // the one being made or changed
    property string problem: ""          // said by the editor or Say it
    property string openRow: ""          // "when" or a step's number: its choices are open
    property bool adding: false          // Add a step's list is open
    readonly property bool slim: width < 1240
    readonly property bool narrow: width < 860      // one column: the list, or the editor
    property bool editing: false         // (narrow) the editor is in front
    readonly property var names: ro ? ro.names : ({})
    readonly property var list: ro ? ro.list : []
    readonly property int ready: list.filter(r => r.on && !RT.lacks(r)).length
    readonly property var ideas: RT.IDEAS.filter(i => (i.need !== "battery" || (ro && ro.now().battery >= 0)) && !list.some(r => JSON.stringify([r.when.k, r.then]) === JSON.stringify([i.when.k, i.then])))
    readonly property string lack: draft ? RT.lacks(draft) : ""
    readonly property bool trying: !!ro && !!draft && !!ro.runs["try"]
    property double clock: Date.now()
    Timer { interval: 60000; running: win.visible; repeat: true; onTriggered: win.clock = Date.now() }

    function copy(o) { return JSON.parse(JSON.stringify(o)); }
    function blank() { return { id: "", name: "", on: true, when: { k: ro && ro.now().battery >= 0 ? "unplugged" : "game" }, then: [], back: true }; }
    function change(f) { const d = copy(draft); f(d); draft = d; problem = ""; }
    function pick(id) { const r = list.find(x => x.id === id); if (r) { draft = copy(r); openRow = ""; adding = false; problem = ""; editing = true; } }
    function fresh() { draft = blank(); openRow = ""; adding = false; problem = ""; editing = true; }
    function save() {
        if (lack !== "" || !ro) { problem = lack; return; }
        if (trying) ro.end(ro.ghost("try"));
        const d = copy(draft); if (!RT.canBack(d)) d.back = false;
        if (ro.set(d) !== "") { tab = "yours"; editing = false; draft = blank(); openRow = ""; problem = ""; }
    }
    function tryIt() {
        if (trying) { ro.end(ro.ghost("try")); return; }
        if (lack !== "") { problem = lack; return; }
        ro.start(Object.assign(copy(draft), { id: "try", name: draft.name || RT.whenText(draft.when, names) }), true);
    }
    function say(text) {
        const p = RT.parse(text, ro.env);
        if (p.r) { p.r.id = ""; draft = p.r; openRow = ""; adding = false; editing = true; }
        problem = p.say || (RT.lacks(p.r) !== "" ? RT.lacks(p.r) : "");
        return !!p.r && problem === "";
    }
    function take(i) { draft = Object.assign({ id: "", name: "", on: true }, copy(i)); delete draft.need; openRow = ""; adding = false; problem = ""; editing = true; }
    Connections { target: win.ro; function onSaid(t) { win.problem = t; } }

    component Press: MouseArea { anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor }
    component Ring: Rectangle { property real by: 28; anchors.fill: parent; radius: Rise.r(by); color: "transparent"; border.width: 2; border.color: Rise.tx }
    component Btn: RiseButton { activeFocusOnTab: why === ""; focused: activeFocus; Keys.onReturnPressed: if (why === "") clicked(); Keys.onSpacePressed: if (why === "") clicked() }

    // ============================================================ the title
    Item {
        id: head
        x: 20; y: 19; width: parent.width - 40; height: 54
        MouseArea { anchors.fill: parent; onPressed: win.startSystemMove(); onDoubleClicked: win.maximized = !win.maximized }
        RiseIcon { tile: "on"; size: 54; name: "bolt" }
        RiseText { x: 68; anchors.verticalCenter: parent.verticalCenter; text: "Routines"; face: "wide"; font.pixelSize: 28 }
        Row {
            anchors.right: parent.right; spacing: 8
            Btn { visible: win.narrow; size: 46; anchors.verticalCenter: parent.verticalCenter; icon: win.editing ? "back" : "plus"; tip: win.editing ? "Back to the list" : "New routine"; onClicked: win.editing ? win.editing = false : win.fresh() }
            Btn { size: 46; anchors.verticalCenter: parent.verticalCenter; text: "Yours"; kind: win.tab === "yours" ? "on" : "q"; onClicked: { win.tab = "yours"; win.editing = false; } }
            Btn { size: 46; anchors.verticalCenter: parent.verticalCenter; text: "Ideas"; kind: win.tab === "ideas" ? "on" : "q"; onClicked: { win.tab = "ideas"; win.editing = false; } }
            Item { width: 14; height: 1 }
            Btn { size: 50; kind: "k"; tip: "Minimize"; onClicked: win.minimized = true; Rectangle { anchors.centerIn: parent; width: 13; height: 2; radius: 1; color: Rise.tx } }
            Btn { size: 50; kind: "k"; tip: "Maximize"; onClicked: win.maximized = !win.maximized; Rectangle { anchors.centerIn: parent; width: 13; height: 13; radius: 3; color: "transparent"; border.width: 2; border.color: Rise.tx } }
            Btn { size: 50; kind: "k"; tip: "Close"; onClicked: win.ro.shown = false; Repeater { model: [45, -45]; delegate: Rectangle { required property int modelData; anchors.centerIn: parent; width: 17; height: 2; radius: 1; rotation: modelData; antialiasing: true; color: Rise.tx } } }
        }
    }

    // ============================================================ the left: how many, the cards, Say it
    Item {
        id: left
        visible: !win.narrow || !win.editing
        anchors { left: parent.left; leftMargin: 20; top: head.bottom; topMargin: 19; bottom: parent.bottom; bottomMargin: 20; right: win.narrow ? parent.right : panel.left; rightMargin: win.narrow ? 20 : 18 }
        Item {
            id: banner
            width: parent.width; height: 103; clip: true
            RiseFill { anchors.fill: parent; radius: Rise.r(32); kind: "q" }
            Item {   // the look's shape, glowing behind What happened
                visible: win.ready > 0 && banner.width > 760; x: banner.width - 380; y: 1; width: 262; height: parent.height - 2; clip: true
                RiseIcon { tile: "on"; size: 262; y: -14; opacity: 0.3 }
            }
            RiseText { id: many; x: 24; anchors.verticalCenter: parent.verticalCenter; anchors.verticalCenterOffset: -4; text: win.ready; face: "digits"; font.pixelSize: 74 }
            Column {
                anchors { left: many.right; leftMargin: 22; right: happened.left; rightMargin: 16; verticalCenter: parent.verticalCenter }
                RiseText { width: parent.width; face: "wide"; font.pixelSize: 24; text: win.tab === "log" ? "What happened" : win.ready === 1 ? "routine is ready" : "routines are ready" }
                RiseText { width: parent.width; text: win.ro && win.ro.broken ? "Your routines' file can't be read, so none run. Hearth is putting back the last good copy." : win.ready ? "Your PC does these by itself, and puts things back after." : "Take an idea, say one below, or make your own on the right."; elide: Text.ElideRight }
            }
            Btn { id: happened; anchors { right: parent.right; rightMargin: 24; verticalCenter: parent.verticalCenter } kind: "on"; text: win.tab === "log" ? "Back" : "What happened"; onClicked: win.tab = win.tab === "log" ? "yours" : "log" }
        }

        Flickable {
            id: cards
            visible: win.tab !== "log"
            anchors { left: parent.left; right: parent.right; top: banner.bottom; topMargin: 14; bottom: sayBox.top; bottomMargin: 16 }
            contentHeight: grid.implicitHeight; clip: true; boundsBehavior: Flickable.StopAtBounds
            GridLayout {
                id: grid
                width: cards.width
                columns: Math.max(1, Math.min(3, Math.floor((width + 14) / 290)))
                columnSpacing: 14; rowSpacing: 14
                Repeater {
                    model: win.tab === "ideas" ? win.ideas : win.list
                    delegate: Item {
                        id: card
                        required property var modelData
                        readonly property bool idea: win.tab === "ideas"
                        readonly property bool going: !idea && !!win.ro && !!win.ro.runs[modelData.id]
                        readonly property var w: RT.when(modelData.when.k)
                        readonly property bool on: idea || modelData.on === true
                        Layout.fillWidth: true; Layout.preferredWidth: 10
                        implicitHeight: Math.max(220, (cards.height - 14) / 2)
                        activeFocusOnTab: true
                        Accessible.role: Accessible.Button; Accessible.name: title.text + ". " + does.text + ". " + foot.text
                        function press() { if (idea) win.take(modelData); else win.pick(modelData.id); }
                        Keys.onReturnPressed: press()
                        Keys.onSpacePressed: press()
                        RiseFill { anchors.fill: parent; radius: Rise.r(32); kind: card.going ? "q" : "k"; over: ca.containsMouse && !card.going }
                        Ring { visible: card.activeFocus; by: 32 }
                        Press { id: ca; onClicked: card.press() }
                        RiseIcon { x: 21; y: 20; size: 56; tile: card.going ? "on" : card.on ? "t" : "q"; name: card.w ? card.w.icon : "bolt" }
                        RiseSwitch { visible: !card.idea; anchors { right: parent.right; rightMargin: 21 } y: 31; on: card.on; tip: title.text; onFlipped: v => win.ro.turn(card.modelData, v) }
                        RiseIcon { visible: card.idea; anchors { right: parent.right; rightMargin: 26 } y: 36; size: 26; name: "plus" }
                        Column {
                            anchors { left: parent.left; right: parent.right; margins: 21 } y: Math.max(92, card.height * 0.47)
                            spacing: 2
                            RiseText { id: title; width: parent.width; font.pixelSize: 21; font.weight: Font.DemiBold; text: card.modelData.name || RT.whenText(card.modelData.when, win.names) }
                            RiseText { id: does; width: parent.width; quiet: !card.going; text: RT.thenText(card.modelData, win.names); wrapMode: Text.WordWrap; maximumLineCount: 2 }
                        }
                        RiseText { id: foot; anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 21; bottomMargin: 18 } font.pixelSize: 15; opacity: 0.85
                            text: card.idea ? (RT.canBack(card.modelData) ? "Puts it back after" : "Press to look at it") : card.w === null || RT.lacks(card.modelData) !== "" ? "Needs a look: " + RT.lacks(card.modelData).toLowerCase() : RT.foot(card.modelData, win.ro ? win.ro.last[card.modelData.id] : 0, card.going, new Date(win.clock), Settings.clock24) }
                    }
                }
            }
        }
        Item { anchors.fill: cards; visible: win.tab !== "log"
            RiseText { visible: win.tab === "yours" && !win.list.length; anchors.centerIn: parent; width: Math.min(420, cards.width - 40); horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap; elide: Text.ElideNone; quiet: true; text: "None yet. Nothing runs by itself until you make one." }
            RiseText { visible: win.tab === "ideas" && !win.ideas.length; anchors.centerIn: parent; quiet: true; text: "You have all of them." }
        }
        ListView {
            id: logList
            visible: win.tab === "log"
            anchors.fill: cards
            clip: true; spacing: 8; boundsBehavior: Flickable.StopAtBounds
            model: win.tab === "log" && win.ro ? win.ro.log : []
            delegate: Item {
                id: lg
                required property var modelData
                width: ListView.view.width; height: 66
                RiseFill { anchors.fill: parent; radius: Rise.r(24); kind: "k" }
                RiseIcon { x: 12; anchors.verticalCenter: parent.verticalCenter; tile: lg.modelData.ok ? "t" : "q"; shape: "round"; size: 42; name: lg.modelData.ok ? "check" : "warn" }
                Column { anchors { left: parent.left; leftMargin: 70; right: at.left; rightMargin: 14; verticalCenter: parent.verticalCenter }
                    RiseText { width: parent.width; text: lg.modelData.name; font.weight: Font.DemiBold }
                    RiseText { width: parent.width; quiet: true; font.pixelSize: 15; text: lg.modelData.what } }
                RiseText { id: at; anchors { right: parent.right; rightMargin: 20; verticalCenter: parent.verticalCenter } quiet: true; font.pixelSize: 15; text: RT.foot({ on: true, when: { k: "" } }, lg.modelData.at, false, new Date(win.clock), Settings.clock24).replace("Last: ", "").replace(/^./, c => c.toUpperCase()) }
            }
        }
        RiseText { visible: logList.visible && logList.count === 0; anchors.centerIn: cards; quiet: true; text: "Nothing has run yet" }

        Item {   // Say it
            id: sayBox
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom } height: 64
            RiseFill { anchors.fill: parent; radius: Rise.r(32); kind: "k" }
            Rectangle { visible: sayIn.activeFocus; anchors.fill: parent; radius: Rise.r(32); color: "transparent"; border.width: 2; border.color: Rise.p }
            RiseIcon { x: 22; anchors.verticalCenter: parent.verticalCenter; name: "sparkle"; size: 25 }
            TextInput {
                id: sayIn
                anchors { left: parent.left; leftMargin: 61; right: sayGo.left; rightMargin: 14; verticalCenter: parent.verticalCenter }
                clip: true; color: Rise.tx; font.family: Rise.sans; font.pixelSize: 17; selectByMouse: true; selectionColor: Rise.p; selectedTextColor: Rise.op; activeFocusOnTab: true
                Accessible.name: "Say a routine"
                function go() { if (win.say(text)) text = ""; }
                onAccepted: go()
                RiseText { visible: sayIn.text === ""; width: sayIn.width; text: "Say it: “When I plug in my controller, open Game Mode”"; quiet: true }
            }
            Btn { id: sayGo; anchors { right: parent.right; rightMargin: 7; verticalCenter: parent.verticalCenter } size: 50; kind: "on"; icon: "chev"; tip: "Make it"; onClicked: sayIn.go() }
        }
    }

    // ============================================================ the right: a new routine, or the one picked
    Item {
        id: panel
        visible: !win.narrow || win.editing
        anchors { right: parent.right; rightMargin: 20; top: head.bottom; topMargin: 19; bottom: parent.bottom; bottomMargin: 20 }
        width: win.narrow ? parent.width - 40 : win.slim ? 360 : 408
        RiseFill { anchors.fill: parent; radius: Rise.r(32); kind: "k" }
        RiseText { x: 23; y: 19; width: parent.width - 120; face: "wide"; font.pixelSize: 24; text: !win.draft || win.draft.id === "" ? "New routine" : "Change it" }
        Row { anchors { right: parent.right; rightMargin: 20 } y: 14; spacing: 6; visible: !!win.draft && win.draft.id !== ""
            Btn { size: 40; icon: "trash"; tip: "Remove this routine"; onClicked: { win.ro.remove(win.draft); win.fresh(); win.editing = false; } }
            Btn { size: 40; icon: "plus"; tip: "Make a new one instead"; onClicked: win.fresh() } }

        Flickable {
            id: steps
            anchors { left: parent.left; right: parent.right; margins: 23; top: parent.top; topMargin: 58; bottom: tail.top; bottomMargin: 12 }
            contentHeight: stepCol.implicitHeight; clip: true; boundsBehavior: Flickable.StopAtBounds
            ColumnLayout {
                id: stepCol
                width: steps.width
                spacing: 0
                RiseText { text: "When"; color: Rise.p; font.weight: Font.Bold; font.pixelSize: 16 }
                Row_ {
                    Layout.topMargin: 10
                    strong: true; key: "when"
                    readonly property var w: win.draft ? RT.when(win.draft.when.k) : null
                    icon: w ? w.icon : "bolt"; title: win.draft ? RT.whenText(win.draft.when, win.names) : ""
                    sub: w && w.ask === "time" ? RT.daysText(win.draft.when) : "A time, an app, a device, a place"
                    body: Component { ColumnLayout {
                        spacing: 10
                        Choices { Layout.fillWidth: true; model: RT.WHENS; at: win.draft.when.k; onPicked: k => { const d = RT.when(k); win.change(x => { x.when = { k: k }; if (d.v !== undefined) x.when.v = k === "wifi" ? win.ro.wifi || "" : d.v; if (k === "time") x.when.days = []; }); if (!d.ask) win.openRow = ""; } }
                        Ask { Layout.fillWidth: true; ask: (RT.when(win.draft.when.k) || {}).ask || ""; value: win.draft.when.v; onChose: v => win.change(x => x.when.v = v) }
                        Flow { visible: win.draft.when.k === "time"; Layout.fillWidth: true; spacing: 5
                            Repeater { model: RT.DAYS; delegate: Btn { required property string modelData; required property int index; readonly property bool has: (win.draft.when.days || []).indexOf(index) >= 0; size: 36; pixels: 14; implicitWidth: 47; text: modelData; kind: has ? "on" : "q"; onClicked: win.change(x => { const l = x.when.days || []; x.when.days = has ? l.filter(d => d !== index) : l.concat([index]); }) } } }
                    } }
                }
                RiseText { text: "Then"; color: Rise.f1; font.weight: Font.Bold; font.pixelSize: 16; Layout.topMargin: 16 }
                Repeater {
                    model: win.draft ? win.draft.then.length : 0
                    delegate: Row_ {
                        id: st
                        required property int index
                        Layout.topMargin: index === 0 ? 12 : 13
                        readonly property var s: win.draft && win.draft.then[index] ? win.draft.then[index] : ({ k: "" })
                        readonly property var d: RT.step(s.k)
                        key: "" + index; icon: d ? d.icon : "warn"; title: d ? d.t : "A step from a newer Mantel"; sub: RT.valueText(s, win.names)
                        body: Component { ColumnLayout {
                            spacing: 10
                            Ask { Layout.fillWidth: true; ask: st.d && st.d.ask ? st.d.ask : ""; picks: st.d && st.d.picks ? st.d.picks : []; value: st.s.v; onChose: v => win.change(x => x.then[st.index].v = v) }
                            RowLayout { spacing: 8
                                Btn { size: 38; icon: "chevu"; tip: "Earlier"; why: st.index > 0 ? "" : "it's the first"; onClicked: { const i = st.index; win.change(x => { const a = x.then.splice(i, 1)[0]; x.then.splice(i - 1, 0, a); }); win.openRow = "" + (i - 1); } }
                                Btn { size: 38; icon: "chevd"; tip: "Later"; why: win.draft && st.index < win.draft.then.length - 1 ? "" : "it's the last"; onClicked: { const i = st.index; win.change(x => { const a = x.then.splice(i, 1)[0]; x.then.splice(i + 1, 0, a); }); win.openRow = "" + (i + 1); } }
                                Item { Layout.fillWidth: true }
                                Btn { size: 38; pixels: 15; icon: "trash"; text: "Remove"; onClicked: { const i = st.index; win.openRow = ""; win.change(x => x.then.splice(i, 1)); } } }
                        } }
                    }
                }
                Btn { Layout.topMargin: 12; text: win.adding ? "Never mind" : "Add a step"; icon: win.adding ? "back" : "plus"; onClicked: { win.adding = !win.adding; win.openRow = ""; } }
                Choices { visible: win.adding; Layout.fillWidth: true; Layout.topMargin: 10; model: RT.STEPS; at: ""
                    onPicked: k => { const d = RT.step(k); win.change(x => { const s = { k: k }; if (d.v !== undefined) s.v = d.v; x.then.push(s); }); win.adding = false; win.openRow = d.ask ? "" + (win.draft.then.length - 1) : ""; } }
            }
        }

        Item {
            id: tail
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 23; bottomMargin: 23 }
            height: 102 + (note.visible ? note.implicitHeight + 10 : 0)
            RiseText { id: note; width: parent.width; visible: win.problem !== ""; text: win.problem; color: Rise.f1; font.pixelSize: 15; wrapMode: Text.WordWrap; elide: Text.ElideNone }
            Item {
                id: backRow
                anchors { left: parent.left; right: parent.right; bottom: acts.top; bottomMargin: 12 } height: 34
                readonly property bool can: !!win.draft && RT.canBack(win.draft)
                opacity: can ? 1 : 0.5
                RiseText { anchors.verticalCenter: parent.verticalCenter; width: parent.width - 70; text: backRow.can || !win.draft || !win.draft.then.length ? "Put it back after" : "Nothing to put back after"; font.weight: Font.DemiBold }
                RiseSwitch { anchors.right: parent.right; enabled: backRow.can; on: backRow.can && win.draft.back === true; tip: "Put it back after"; onFlipped: v => win.change(x => x.back = v) }
            }
            RowLayout {
                id: acts
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom } height: 56; spacing: 10
                Btn { Layout.fillWidth: true; Layout.preferredWidth: 10; size: 56; text: win.trying ? "Put it back" : "Try it"; kind: "q"; onClicked: win.tryIt() }
                Btn { Layout.fillWidth: true; Layout.preferredWidth: 10; size: 56; text: "Save"; kind: "on"; onClicked: win.save() }
            }
        }
    }

    // ---- a row of the editor: its icon, what it is, and its choices when it's open
    component Row_: Item {
        id: rw
        property string key: ""
        property string icon: ""
        property string title: ""
        property string sub: ""
        property bool strong: false
        property Component body: null
        readonly property bool open: win.openRow === key
        Layout.fillWidth: true
        implicitHeight: 71 + (open && bl.item ? bl.item.implicitHeight + 18 : 0)
        RiseFill { anchors.fill: parent; radius: Rise.r(28); kind: rw.strong ? "q" : "k"; border.width: rw.strong ? 0 : 1 }
        Item {
            width: parent.width; height: 71
            activeFocusOnTab: true
            Accessible.role: Accessible.Button; Accessible.name: rw.title + ", " + rw.sub
            Keys.onReturnPressed: ra.clicked(null)
            Keys.onSpacePressed: ra.clicked(null)
            Ring { visible: parent.activeFocus }
            Press { id: ra; onClicked: { win.openRow = rw.open ? "" : rw.key; win.adding = false; } }
            RiseIcon { x: 12; anchors.verticalCenter: parent.verticalCenter; tile: rw.strong ? "on" : "q"; shape: "round"; size: 48; name: rw.icon }
            Column { anchors { left: parent.left; leftMargin: 74; right: parent.right; rightMargin: 50; verticalCenter: parent.verticalCenter }
                RiseText { width: parent.width; text: rw.title; font.weight: Font.DemiBold; font.pixelSize: 17 }
                RiseText { width: parent.width; text: rw.sub; font.pixelSize: 15; opacity: 0.85 } }
            RiseIcon { anchors { right: parent.right; rightMargin: 18; verticalCenter: parent.verticalCenter } size: 21; name: rw.open ? "chevu" : "chevd" }
        }
        Loader { id: bl; x: 14; y: 72; width: parent.width - 28; active: rw.open; sourceComponent: rw.body }
    }
    // ---- a list to pick one from
    component Choices: Column {
        id: ch
        property var model: []
        property string at: ""
        signal picked(string k)
        spacing: 2
        Repeater {
            model: ch.model
            delegate: Item {
                id: co
                required property var modelData
                width: ch.width; height: 42
                activeFocusOnTab: true
                Accessible.role: Accessible.RadioButton; Accessible.name: modelData.t; Accessible.checked: ch.at === modelData.k
                Keys.onReturnPressed: ch.picked(modelData.k)
                Keys.onSpacePressed: ch.picked(modelData.k)
                Rectangle { anchors.fill: parent; radius: Rise.r(20); color: ch.at === co.modelData.k ? Rise.p : Rise.a(Rise.tx, coa.containsMouse ? 0.1 : 0) }
                Ring { visible: co.activeFocus; by: 20 }
                RiseIcon { x: 12; anchors.verticalCenter: parent.verticalCenter; size: 21; name: co.modelData.icon; ink: ch.at === co.modelData.k ? Rise.op : Rise.tx }
                RiseText { x: 46; width: parent.width - 56; anchors.verticalCenter: parent.verticalCenter; text: co.modelData.t; color: ch.at === co.modelData.k ? Rise.op : Rise.tx }
                Press { id: coa; onClicked: ch.picked(co.modelData.k) }
            }
        }
    }
    // ---- what else a choice needs: how much, which app, what it says
    component Ask: ColumnLayout {
        id: ak
        property string ask: ""
        property var picks: []
        property var value
        signal chose(var v)
        visible: ask !== ""
        spacing: 8
        readonly property int num: typeof value === "number" ? value : 0
        RowLayout {
            visible: ak.ask === "pct" || ak.ask === "mins"
            Layout.fillWidth: true; spacing: 12
            RiseSlider { visible: ak.ask === "pct"; Layout.fillWidth: true; implicitHeight: 40; label: "How much"; icon: "tune"; value: ak.num / 100; activeFocusOnTab: true; focused: activeFocus
                Keys.onLeftPressed: ak.chose(Math.max(1, ak.num - 5)); Keys.onRightPressed: ak.chose(Math.min(100, ak.num + 5)); onMoved: v => ak.chose(Math.max(1, Math.round(v * 20) * 5)) }
            Btn { visible: ak.ask === "mins"; size: 40; tip: "Less"; why: ak.num > 1 ? "" : "one minute is the least"; onClicked: ak.chose(ak.num - (ak.num > 10 ? 5 : 1)); Rectangle { anchors.centerIn: parent; width: 14; height: 2; color: Rise.tx } }
            RiseText { text: ak.ask === "pct" ? ak.num + "%" : ak.num + " min"; font.weight: Font.Bold; Layout.preferredWidth: ak.ask === "mins" ? 66 : 48; horizontalAlignment: Text.AlignHCenter }
            Btn { visible: ak.ask === "mins"; size: 40; icon: "plus"; tip: "More"; why: ak.num < 180 ? "" : "three hours is the most"; onClicked: ak.chose(ak.num + (ak.num >= 10 ? 5 : 1)) }
            Item { visible: ak.ask === "mins"; Layout.fillWidth: true }
        }
        Flow {
            visible: ["onoff", "pick", "color"].indexOf(ak.ask) >= 0
            Layout.fillWidth: true; spacing: 6
            Repeater { model: ak.ask === "onoff" ? [[true, "On"], [false, "Off"]] : ak.ask === "pick" ? ak.picks : ak.ask === "color" ? RT.COLORS : []
                delegate: Btn { id: op; required property var modelData; size: 38; pixels: 15; text: modelData[1]; kind: ak.value === modelData[0] ? "on" : "q"; onClicked: ak.chose(modelData[0])
                    Rectangle { visible: ak.ask === "color"; x: 8; anchors.verticalCenter: parent.verticalCenter; width: 9; height: 9; radius: 5; color: ak.ask === "color" ? op.modelData[0] : "transparent" } } }
        }
        Item {
            visible: ["text", "time", "wifi", "app"].indexOf(ak.ask) >= 0
            Layout.fillWidth: true; implicitHeight: 42
            Rectangle { anchors.fill: parent; radius: Rise.r(20); color: Rise.a(Rise.k, 0.6); border.width: inp.activeFocus ? 2 : 1; border.color: inp.activeFocus ? Rise.p : Rise.a(Rise.tx, 0.14) }
            TextInput {
                id: inp
                anchors { fill: parent; leftMargin: 16; rightMargin: 16 } verticalAlignment: Text.AlignVCenter; clip: true
                color: Rise.tx; font.family: Rise.sans; font.pixelSize: 16; selectByMouse: true; selectionColor: Rise.p; selectedTextColor: Rise.op; activeFocusOnTab: true
                Accessible.name: hint.text
                function put() { if (ak.ask === "app") return; if (ak.ask === "time") { const t = RT.timeOf("at " + text); if (t) ak.chose(t); else if (text.trim() !== "") win.problem = "Write a time like 10:30 PM"; } else ak.chose(text); }
                Component.onCompleted: text = ak.ask === "app" ? "" : ak.ask === "time" ? RT.clock(ak.value, Settings.clock24) : ak.value || ""
                onTextEdited: if (ak.ask === "text" || ak.ask === "wifi") put()
                onEditingFinished: put()
                RiseText { id: hint; visible: inp.text === ""; anchors.verticalCenter: parent.verticalCenter; quiet: true; font.pixelSize: 16; text: ({ text: "What it says", time: "10:30 PM", wifi: "The Wi-Fi's name", app: "Find an app" })[ak.ask] || "" }
            }
        }
        Repeater {   // apps that match, or your rooms
            model: ak.ask === "app" ? win.ro.env.apps.filter(a => inp.text === "" ? a.id === ak.value : a.name.toLowerCase().indexOf(inp.text.toLowerCase()) >= 0).slice(0, 6) : ak.ask === "room" ? win.ro.env.rooms : []
            delegate: Btn { required property var modelData; Layout.fillWidth: true; size: 40; pixels: 15; text: modelData.name; icon: ak.value === modelData.id ? "check" : ""; kind: ak.value === modelData.id ? "on" : "q"; onClicked: { ak.chose(modelData.id); inp.text = ""; } }
        }
        RiseText { visible: ak.ask === "room" && !win.ro.env.rooms.length; quiet: true; font.pixelSize: 15; text: "Rooms are off (Settings › Rooms)" }
        RiseText { visible: ak.ask === "app" && inp.text !== "" && !win.ro.env.apps.some(a => a.name.toLowerCase().indexOf(inp.text.toLowerCase()) >= 0); quiet: true; font.pixelSize: 15; text: "No app by that name" }
    }
}
