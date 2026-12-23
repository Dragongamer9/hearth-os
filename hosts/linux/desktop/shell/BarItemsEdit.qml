// The bar and dock editor's Items and panels (BarDockEdit.qml; the owner, Dec 22: one edit system): every bar and panel
// with its items on the left (press one to pick it, drag it anywhere else, right-click it for its menu), what's picked on
// the right with everything about it: Look, Shows, Does, Place, When and Motion (drag and drop board 2,
// docs/mockups/checklists/drag-drop.md part 2), or the bar's or panel's own settings. The real bar and panels show every
// change as you make it. What a change is and how it's written: BarDraft.qml.
import QtQuick
import QtQuick.Layouts
import Quickshell
import "desktop-edit.js" as E
import "widget-tools.js" as T
import "widget-layout.js" as L
import "block-look.js" as BL
import "icon-data.js" as IconData

Item {
    id: iv
    property var ed: null                   // BarDraft.qml
    readonly property bool forBlock: ed.blk !== null
    readonly property bool forBar: !forBlock && ed.barNow !== null
    readonly property color well: Qt.rgba(0, 0, 0, Theme.dark ? 0.28 : 0.06)   // where you type
    readonly property bool narrow: width < 980

    // ---- dragging an item: over a bar's part or a panel in the list, at a place among its items
    property var areas: []                  // every ItemFlow shown: where a dragged item can land
    property string dragId: ""
    property var dragFrom: null
    property point dragAt: Qt.point(0, 0)
    property var target: null               // {area, index, to: {kind, zone | id, index}}
    property string dragNote: ""
    function startDrag(id, from, p) { dragId = id; dragFrom = from; moveDrag(p); }
    function moveDrag(p) {
        dragAt = p;
        let t = null, note = "";
        for (const a of areas) {
            const q = iv.mapToItem(a, p.x, p.y);
            if (!a.visible || q.x < -8 || q.y < -8 || q.x > a.width + 8 || q.y > a.height + 8) continue;
            const f = E.fit(dragId, a.dest, L.info);
            if (!f.id) { note = f.why; break; }
            const i = a.placeAt(q);
            t = { area: a, index: i, to: Object.assign({ index: i }, a.dest) };
            note = "Drop: " + a.says + (i > 0 ? ", after the " + ed.nameOf(a.items[i - 1]).toLowerCase() : ", first");
            break;
        }
        if (!t && !note && dragFrom && dragFrom.kind !== "lib") note = "Let go here to take it out";
        target = t; dragNote = note;
    }
    function endDrag() {
        const id = dragId, from = dragFrom, t = target, refused = dragNote.indexOf("Let go here") !== 0;
        cancelDrag();
        if (!id || !from) return;
        if (t) { if (id.indexOf("make:") === 0) ed.makeOwn(id.slice(5), t.to); else ed.drop(id, from, t.to); }
        else if (from.kind !== "lib" && !refused) ed.takeOutBlock({ id: id, from: from });
    }
    function cancelDrag() { dragId = ""; dragFrom = null; target = null; dragNote = ""; }
    function menuAt(item, x, y, id, from) {
        const p = item.mapToItem(null, x, y);
        DeskState.popMenu.popup(ed.screen, p.x, p.y, { title: ed.nameOf(id) }, ed.menuList(id, from));
    }

    RowLayout {
        anchors.fill: parent
        spacing: 20

        // ---- every bar and panel, with its items
        Flickable {
            id: listFlick
            Layout.preferredWidth: iv.narrow ? Math.round(iv.width * 0.42) : Math.round(iv.width * 0.46)
            Layout.fillHeight: true
            contentHeight: listCol.implicitHeight + 12
            clip: true
            interactive: iv.dragId === "" && contentHeight > height
            boundsBehavior: Flickable.StopAtBounds
            Column {
                id: listCol
                width: listFlick.width - 10
                spacing: 12
                BarCard {
                    which: "main"
                    title: "Main bar"
                    Repeater {
                        model: [["start", "Start"], ["centre", "Middle"], ["end", "End"]]
                        delegate: Column {
                            required property var modelData
                            width: parent ? parent.width : 0
                            spacing: 5
                            Text { text: modelData[1]; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                            ItemFlow { width: parent.width; dest: ({ kind: "main", zone: modelData[0] }); says: "the bar's " + modelData[1].toLowerCase(); items: ed.draft.main[modelData[0]] }
                        }
                    }
                    Text { width: parent.width; wrapMode: Text.WordWrap; text: "Your apps, the clock and Game Mode are always there: Game Mode stays last, one press away."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                    SmallBtn { visible: BarLayout.raw.items !== undefined; label: "Put its items back as they came"; onClicked: { BarLayout.resetItems(); ed.say("The bar's items are back as they came. Undo is here"); } }
                }
                Repeater {
                    model: Object.keys(ed.draft.panels).sort()
                    delegate: BarCard {
                        required property string modelData
                        readonly property var p: T.panelOf(modelData, ed.draft.panels[modelData])
                        which: modelData
                        removable: true
                        title: !p ? "Panel" : p.inside ? "Panel inside " + (p.inside === "main" ? "the main bar" : "a panel") : p.free ? "Panel, floating" : "Panel on the " + p.edge
                        sub: !p || p.inside ? "" : p.screen && !Quickshell.screens.some(s => s.name === p.screen) ? "its screen isn't plugged in" : Quickshell.screens.length > 1 ? "on " + (p.screen || MainScreen.name) : ""
                        ItemFlow { width: parent.width; dest: ({ kind: "panel", id: which }); says: "this panel"; items: ed.draft.panels[which] ? T.panelOf(which, ed.draft.panels[which]).items : [] }
                    }
                }
                Flow {
                    width: parent.width; spacing: 8
                    SmallBtn { label: "+ Add a panel"; onClicked: ed.addPanel(["menu", "windows", "spacer", "clock", "spacer", "status", "notifications"]) }
                    SmallBtn { label: "+ A copy of the main bar"; onClicked: ed.addPanel(T.cloneMain(BarLayout.items)) }
                }
                // ---- Add: everything the picked bar or panel can hold
                Item { width: 1; height: 2 }
                Text { text: "ADD TO " + (iv.where === "main" ? "THE BAR" : "THIS PANEL"); color: Theme.muted; font.family: Theme.font; font.pixelSize: 12; font.weight: Font.DemiBold; font.letterSpacing: 1.4 }
                TextBox { width: parent.width; height: 38; text: iv.words; placeholder: "Find an item"; onTyping: t => iv.words = t; onDone: t => iv.words = t }
                Flow {
                    width: parent.width; spacing: 6
                    Repeater {
                        model: [["all", "All"], ["bar", "Bar items"], ["widgets", "Widgets"], ["launchers", "Launchers"], ["info", "Info"], ["media", "Media"], ["own", "Your own"]]
                        delegate: Chipish { required property var modelData; label: modelData[1]; on: iv.kind === modelData[0]; onClicked: iv.kind = modelData[0] }
                    }
                }
                Flow {
                    width: parent.width; spacing: 6
                    Repeater {
                        model: iv.addable
                        delegate: ItemChip { required property var modelData; bid: modelData.id; from: ({ kind: "lib" }); label: modelData.name; icon: modelData.icon; dim: iv.here.indexOf(modelData.id) >= 0 && modelData.id !== "space" && modelData.id !== "spacer" }
                    }
                }
                Text { visible: iv.addable.length === 0; width: parent.width; wrapMode: Text.WordWrap; text: iv.kind === "own" ? "Nothing of yours yet. Make one below." : "Nothing like that goes here."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13 }
                Text { text: "MAKE YOUR OWN"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12; font.weight: Font.DemiBold; font.letterSpacing: 1.4 }
                Flow {
                    width: parent.width; spacing: 6
                    Repeater {
                        model: [["button", "Button · runs anything", "rocket"], ["text", "Words", "edit"], ["picture", "Picture", "image"], ["spacer", "Space", "dot"]]
                        delegate: ItemChip { required property var modelData; bid: "make:" + modelData[0]; from: ({ kind: "lib" }); label: modelData[1]; icon: modelData[2] }
                    }
                }
            }
        }

        // ---- what's picked, and everything about it
        Rectangle {
            Layout.fillWidth: true
            Layout.fillHeight: true
            radius: 24
            color: Theme.tile; border.width: 1; border.color: Theme.tileEdge
            clip: true
            Column {   // nothing picked
                visible: !iv.forBlock && !iv.forBar
                anchors.centerIn: parent
                width: parent.width - 80
                spacing: 8
                Icon { anchors.horizontalCenter: parent.horizontalCenter; name: "palette"; size: 28; color: Theme.muted }
                Text { width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap; text: "Pick an item, here or in the bar itself"; color: Theme.text; font.family: Theme.font; font.pixelSize: 17; font.weight: Font.DemiBold }
                Text { width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap; text: "Then change how it looks, what it shows and what a press does. Press a bar's or a panel's name for its own settings. Right-click an item for more."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 14 }
            }
            Item {
                id: sideHead
                visible: iv.forBlock || iv.forBar
                width: parent.width; height: 54
                Row {
                    anchors { left: parent.left; leftMargin: 20; verticalCenter: parent.verticalCenter }
                    spacing: 9
                    Icon { anchors.verticalCenter: parent.verticalCenter; name: iv.forBlock ? ed.iconOf(ed.blk.id) : "window"; size: 18; color: Theme.accent }
                    Text { text: iv.forBlock ? ed.nameOf(ed.blk.id) : ed.barTitle(); color: Theme.text; font.family: Theme.font; font.pixelSize: 17; font.weight: Font.Bold; anchors.verticalCenter: parent.verticalCenter }
                    Text { text: "· " + (iv.forBlock ? E.placeName(ed.draft, ed.blk.from, ed.mbl.edge === "free" ? "free" : ed.mainEdge) : ed.barWhere()); color: Theme.muted; font.family: Theme.font; font.pixelSize: 13; anchors.verticalCenter: parent.verticalCenter }
                }
                SmallBtn { anchors { right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter } label: "Reset"; onClicked: { if (iv.forBlock) ed.resetLook(); else ed.resetBar(); } }
            }
            Flow {
                id: tabs
                visible: iv.forBlock
                anchors { left: parent.left; right: parent.right; leftMargin: 20; rightMargin: 14; top: sideHead.bottom }
                spacing: 6
                Repeater {
                    model: [["look", "Look"], ["shows", "Shows"], ["does", "Does"], ["place", "Place"], ["when", "When"], ["motion", "Motion"]]
                    delegate: Chipish { required property var modelData; label: modelData[1]; on: ed.tab === modelData[0]; onClicked: { ed.tab = modelData[0]; ed.popup = ""; } }
                }
            }
            Flickable {
                id: sideFlick
                visible: iv.forBlock || iv.forBar
                anchors { left: parent.left; right: parent.right; top: iv.forBlock ? tabs.bottom : sideHead.bottom; bottom: iv.forBlock ? sideBtns.top : parent.bottom; leftMargin: 20; rightMargin: 14; topMargin: 6; bottomMargin: 10 }
                contentHeight: sideCol.implicitHeight + 10
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                Column {
                    id: sideCol
                    width: sideFlick.width - 8
                    spacing: 4

                // ======== Look
                Column {
                    visible: iv.forBlock && ed.tab === "look"
                    width: parent.width
                    spacing: 4
                    Sec { text: "SIZE AND PLACE" }
                    LRow { label: "Width"
                        Seg { options: [["fit", "Fit"], ["fixed", "Fixed"], ["fill", "Fill"]]; value: ed.cur.w
                              onPicked: v => ed.setLook(v === "fixed" ? { w: v, wpx: ed.cur.wpx > 0 ? ed.cur.wpx : Math.max(40, ed.blk ? ed.blk.w : 120) } : { w: v }, "w") }
                        NumBox { value: ed.cur.wpx > 0 ? ed.cur.wpx : (ed.blk ? ed.blk.w : 0); onTyped: v => ed.setLook({ w: "fixed", wpx: v }, "wpx") }
                    }
                    LRow { label: "Height"
                        NumBox { value: ed.cur.h > 0 ? ed.cur.h : (ed.blk ? ed.blk.h : 0); onTyped: v => ed.setLook({ h: v }, "h") }
                    }
                    LRow { label: "Space around it"
                        NumBox { width: 66; prefix: "↑ "; suffix: ""; hi: 200; value: ed.cur.mt; onTyped: v => ed.setLook({ mt: v }, "mt") }
                        NumBox { width: 66; prefix: "→ "; suffix: ""; hi: 200; value: ed.cur.mr; onTyped: v => ed.setLook({ mr: v }, "mr") }
                        NumBox { width: 66; prefix: "↓ "; suffix: ""; hi: 200; value: ed.cur.mb; onTyped: v => ed.setLook({ mb: v }, "mb") }
                        NumBox { width: 66; prefix: "← "; suffix: ""; hi: 200; value: ed.cur.ml; onTyped: v => ed.setLook({ ml: v }, "ml") }
                    }
                    LRow { label: "Space inside"
                        Slide { from: -1; to: 40; value: ed.cur.pad; onMoved: v => ed.setLook({ pad: v }, "pad") }
                        Val { text: ed.cur.pad < 0 ? "its own" : ed.cur.pad + " px" }
                    }
                    Sec { text: "BACKGROUND AND EDGE" }
                    LRow { label: "Fill"
                        Swatches { value: ed.cur.fill; onPicked: h => ed.setLook({ fill: h }, "fill") }
                        Hex { value: ed.cur.fill; onPicked: h => ed.setLook({ fill: h }, "fill") }
                    }
                    LRow { label: "See-through"
                        Slide { from: 0; to: 100; value: ed.cur.see; onMoved: v => ed.setLook({ see: v }, "see") }
                        Val { text: ed.cur.see + " %" }
                    }
                    LRow { label: "Blur behind it"
                        Toggle { on: ed.cur.blur; onToggled: ed.setLook({ blur: !ed.cur.blur }, "blur") }
                    }
                    LRow { label: "Corners"
                        Slide { width: 180; from: -1; to: 21; value: ed.cur.corners >= 99 ? 21 : ed.cur.corners; onMoved: v => ed.setLook({ corners: v >= 21 ? 99 : v }, "corners") }
                        Val { text: BL.cornersLabel(ed.cur.corners) }
                    }
                    LRow { label: "Edge"
                        Seg { options: [["none", "None"], ["line", "Line"], ["glow", "Glow"]]; value: ed.cur.edge; onPicked: v => ed.setLook({ edge: v }, "edge") }
                        ColourDot { value: ed.cur.edgeColor; key: "edgeColor" }
                        NumBox { value: ed.cur.edgeW; lo: 1; hi: 12; onTyped: v => ed.setLook({ edgeW: v }, "edgeW") }
                    }
                    LRow { label: "Shadow"
                        Seg { options: [["none", "None"], ["soft", "Soft"], ["deep", "Deep"]]; value: ed.cur.shadow; onPicked: v => ed.setLook({ shadow: v }, "shadow") }
                    }
                    Sec { text: "ICON AND WORDS" }
                    Text { visible: !BL.simple(ed.curBase); width: parent.width; wrapMode: Text.WordWrap; text: BL.why(ed.curBase); color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                    LRow { label: "Icon"
                        PickBtn { icon: ed.cur.icon !== "" ? ed.cur.icon : ed.iconOf(ed.blk ? ed.blk.id : ""); label: ed.iconLabel(ed.cur.icon !== "" ? ed.cur.icon : ed.iconOf(ed.blk ? ed.blk.id : "")); onClicked: ed.popup = ed.popup === "icon" ? "" : "icon" }
                        ColourDot { value: ed.cur.iconColor; key: "iconColor" }
                        NumBox { value: ed.cur.iconSize > 0 ? ed.cur.iconSize : 16; lo: 8; hi: 128; onTyped: v => ed.setLook({ iconSize: v }, "iconSize") }
                    }
                    LRow { label: "Words"
                        TextBox { width: 220; text: ed.cur.words; placeholder: ed.wordsHint(); onDone: t => ed.setLook({ words: t }, "words") }
                    }
                    Text { visible: BL.hasValue(ed.curBase); width: parent.width; horizontalAlignment: Text.AlignRight; text: "It can show: " + BL.valueKeys(ed.curBase).map(k => "{" + k + "}").join("  "); color: Theme.muted; font.family: Theme.font; font.pixelSize: 11 }
                    LRow { label: "Font"
                        PickBtn { label: (ed.cur.font !== "" ? ed.cur.font : "The look's"); onClicked: ed.popup = ed.popup === "font" ? "" : "font" }
                        NumBox { value: ed.cur.fontSize > 0 ? ed.cur.fontSize : 13; suffix: ""; lo: 6; hi: 96; onTyped: v => ed.setLook({ fontSize: v }, "fontSize") }
                        Seg { options: [["light", "Light"], ["medium", "Medium"], ["bold", "Bold"]]; value: ed.cur.weight; onPicked: v => ed.setLook({ weight: v }, "weight") }
                    }
                    LRow { label: "Show"
                        Seg { options: [["icon", "Icon"], ["words", "Words"], ["both", "Both"]]; value: ed.cur.show; onPicked: v => ed.setLook({ show: v }, "show") }
                    }
                    Sec { text: "WHEN IT'S POINTED AT · PRESSED" }
                    LRow { label: "Hover look"
                        Seg { options: [["same", "Same"], ["lighter", "Lighter"], ["accent", "Accent"], ["own", "Own…"]]; value: ed.cur.hover
                              onPicked: v => { ed.setLook({ hover: v }, "hover"); if (v === "own") ed.popup = "colour:hoverOwn"; } }
                    }
                    LRow { label: "Pressed look"
                        Seg { options: [["same", "Same"], ["darker", "Darker"], ["own", "Own…"]]; value: ed.cur.pressed
                              onPicked: v => { ed.setLook({ pressed: v }, "pressed"); if (v === "own") ed.popup = "colour:pressedOwn"; } }
                    }
                }
                }

                // ======== Shows: what's in it
                Column {
                    visible: iv.forBlock && ed.tab === "shows"
                    width: parent.width
                    spacing: 6
                    Sec { text: "WHAT'S IN IT" }
                    Choices { options: [["own", "Its own (what Hearth shows)"], ["count", "A count"], ["list", "A list"], ["picture", "A picture"], ["clock", "A clock"], ["words", "Words"]]; value: ed.cur.shows; onPicked: v => ed.setLook({ shows: v }, "shows") }
                    Text { width: parent.width; wrapMode: Text.WordWrap; text: BL.hasValue(ed.curBase) ? "Its count and values: " + BL.valueKeys(ed.curBase).map(k => "{" + k + "}").join("  ") : "It has no count of its own: a count shows what you write, with {time} and {date}"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                    LRow { visible: ed.cur.shows === "count" || ed.cur.shows === "words"; label: ed.cur.shows === "count" ? "Words with the count" : "Words"
                        TextBox { width: 260; text: ed.cur.words; placeholder: ed.wordsHint(); onDone: t => ed.setLook({ words: t }, "words") } }
                    Column {
                        visible: ed.cur.shows === "list"
                        width: parent.width; spacing: 4
                        Text { text: "Its lines, one on each line"; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 }
                        Rectangle {
                            width: parent.width; height: 110; radius: 8; color: iv.well; border.color: listEd.activeFocus ? Theme.accent : Theme.tileEdge
                            TextEdit {
                                id: listEd
                                anchors { fill: parent; margins: 10 }
                                text: ed.cur.list; color: Theme.text; font.family: Theme.font; font.pixelSize: 13; wrapMode: TextEdit.Wrap; selectByMouse: true
                                onActiveFocusChanged: if (!activeFocus && text !== ed.cur.list) ed.setLook({ list: text }, "list")
                            }
                        }
                    }
                    LRow { visible: ed.cur.shows === "picture"; label: "Its picture (a file)"
                        TextBox { width: 280; text: ed.cur.pic; placeholder: "/home/you/Pictures/it.png"; onDone: t => ed.setLook({ pic: t.trim() }, "pic") } }
                    LRow { visible: ed.cur.shows === "clock"; label: "Its format"
                        TextBox { width: 200; text: ed.cur.clock; placeholder: Settings.clock24 ? "HH:mm" : "h:mm AP"; onDone: t => ed.setLook({ clock: t }, "clock") } }
                }

                // ======== Does: press, right-click, middle-click, scroll, hover
                Column {
                    visible: iv.forBlock && ed.tab === "does"
                    width: parent.width
                    spacing: 6
                    Text { visible: ed.blk !== null && E.isOwn(ed.blk.id); width: parent.width; wrapMode: Text.WordWrap; text: "Your own button: \"Its own\" runs what you gave it."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                    Repeater {
                        model: [["Press", "PRESS"], ["Right", "RIGHT-CLICK"], ["Middle", "MIDDLE-CLICK"], ["Scroll", "SCROLL"], ["Hover", "HOVER (POINTED AT A MOMENT)"]]
                        delegate: Column {
                            id: dk
                            required property var modelData
                            readonly property string k: modelData[0]
                            readonly property string kind: ed.cur["do" + k]
                            readonly property string arg: ed.cur["arg" + k]
                            width: sideCol.width
                            spacing: 6
                            Sec { text: dk.modelData[1] }
                            Choices { options: [["default", "Its own"], ["app", "Open an app"], ["run", "Run a command"], ["panel", "Show a panel"], ["nothing", "Nothing"]]; value: dk.kind
                                      onPicked: v => { const o = {}; o["do" + dk.k] = v; ed.setLook(o, "do" + dk.k); } }
                            TextBox {
                                visible: dk.kind === "app" || dk.kind === "run"
                                width: parent.width
                                text: dk.arg
                                placeholder: dk.kind === "app" ? "The app (type its name, then pick it below)" : "A command, as you'd type it"
                                onDone: t => { const o = {}; o["arg" + dk.k] = t.trim(); ed.setLook(o, "arg" + dk.k); }
                                onTyping: t => dk.typed = t
                            }
                            property string typed: ""
                            Flow {
                                visible: dk.kind === "app"
                                width: parent.width; spacing: 6
                                Repeater {
                                    model: dk.kind === "app" ? ed.appsLike(dk.typed !== "" ? dk.typed : dk.arg) : []
                                    delegate: Rectangle {
                                        required property var modelData
                                        readonly property bool on: dk.arg === modelData.id
                                        width: an.implicitWidth + 20; height: 28; radius: 8
                                        color: on ? Theme.accent : Theme.tile; border.color: Theme.tileEdge
                                        Text { id: an; anchors.centerIn: parent; text: parent.modelData.name; color: parent.on ? Theme.accentInk : Theme.text; font.family: Theme.font; font.pixelSize: 12 }
                                        MouseArea { anchors.fill: parent; onClicked: { const o = {}; o["arg" + dk.k] = parent.modelData.id; ed.setLook(o, "arg" + dk.k); } }
                                    }
                                }
                            }
                            Choices {
                                visible: dk.kind === "panel"
                                options: BL.PANELS; value: dk.arg
                                onPicked: v => { const o = {}; o["arg" + dk.k] = v; ed.setLook(o, "arg" + dk.k); }
                            }
                        }
                    }
                }

                // ======== Place: which bar, panel or the desktop, which screen, which desktops, above or under windows
                Column {
                    visible: iv.forBlock && ed.tab === "place"
                    width: parent.width
                    spacing: 6
                    Sec { text: "WHERE IT IS" }
                    Flow {
                        width: parent.width; spacing: 6
                        Chipish { label: ed.blk ? E.placeName(ed.draft, ed.blk.from, ed.mbl.edge === "free" ? "free" : ed.mainEdge).replace(/^in /, "") : ""; on: true }
                        Repeater {
                            model: ed.blk ? ed.targets(ed.blk) : []
                            delegate: Chipish { required property var modelData; label: modelData.label; dim: !modelData.ok
                                onClicked: { if (modelData.ok) ed.moveBlock(ed.blk, modelData.dest); else ed.say(ed.whyNot(ed.blk, modelData.dest)); } }
                        }
                    }
                    Flow {
                        width: parent.width; spacing: 6
                        SmallBtn { label: "◀ Earlier"; onClicked: ed.step(ed.blk, -1) }
                        SmallBtn { label: "Later ▶"; onClicked: ed.step(ed.blk, 1) }
                    }
                    Sec { text: "WHICH SCREEN" }
                    Choices { options: [["", "Every screen"]].concat(Quickshell.screens.map(s => [s.name, s.name])); value: ed.cur.screen; onPicked: v => ed.setLook({ screen: v }, "screen") }
                    Sec { text: "WHICH DESKTOPS" }
                    Flow {
                        width: parent.width; spacing: 6
                        Chipish { label: "Every desktop"; on: ed.cur.desktops.length === 0; onClicked: ed.setLook({ desktops: [] }, "desktops") }
                        Repeater {
                            model: Math.max(1, DeskState.deskCount)
                            delegate: Chipish {
                                required property int index
                                label: "Desktop " + (index + 1)
                                on: ed.cur.desktops.indexOf(index + 1) >= 0
                                onClicked: { const l = ed.cur.desktops.slice(); const i = l.indexOf(index + 1); if (i >= 0) l.splice(i, 1); else l.push(index + 1); ed.setLook({ desktops: l.sort((a, b) => a - b) }, "desktops"); }
                            }
                        }
                    }
                    Sec { text: "ABOVE OR UNDER WINDOWS (THE WHOLE BAR IT'S IN)" }
                    Choices { options: [["top", "Above windows"], ["bottom", "Under windows"]]; value: ed.blkLayer(); onPicked: v => ed.setBlkLayer(v) }
                }

                // ======== When: always, only on hover, only when there's something to show, only in some apps
                Column {
                    visible: iv.forBlock && ed.tab === "when"
                    width: parent.width
                    spacing: 6
                    Sec { text: "WHEN IT SHOWS" }
                    Choices { options: [["always", "Always"], ["hover", "Only on hover (pointed at)"], ["something", "Only when there's something to show"], ["apps", "Only in some apps"]]; value: ed.cur.when; onPicked: v => ed.setLook({ when: v }, "when") }
                    Text { visible: ed.cur.when === "something" && !BL.hasValue(ed.curBase); width: parent.width; wrapMode: Text.WordWrap; text: "It always has something to show, so it always shows."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                    LRow { visible: ed.cur.when === "apps"; label: "The apps (their ids, with commas)"
                        TextBox { width: 260; text: ed.cur.apps; placeholder: "firefox, org.kde.dolphin"; onDone: t => ed.setLook({ apps: t }, "apps") } }
                    Text { visible: ed.cur.when === "apps"; width: parent.width; wrapMode: Text.WordWrap; text: "In front now: " + (WinList.activeToplevel ? (WinList.activeToplevel.appId || "—") : "—"); color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                }

                // ======== Motion: how it appears, bounces when something new comes
                Column {
                    visible: iv.forBlock && ed.tab === "motion"
                    width: parent.width
                    spacing: 6
                    Sec { text: "HOW IT APPEARS" }
                    Choices { options: [["none", "At once"], ["fade", "Fades in"], ["slide", "Slides in"], ["grow", "Grows"]]; value: ed.cur.appear; onPicked: v => ed.setLook({ appear: v }, "appear") }
                    LRow { label: "Bounces when something new comes"
                        Toggle { on: ed.cur.bounce; onToggled: ed.setLook({ bounce: !ed.cur.bounce }, "bounce") } }
                    Text { visible: !BL.hasValue(ed.curBase); width: parent.width; wrapMode: Text.WordWrap; text: "It bounces when its count goes up; this block has no count of its own."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                    Text { visible: Settings.reduceMotion; width: parent.width; wrapMode: Text.WordWrap; text: "Fewer animations is on (Settings › Accessibility), so it doesn't move."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                }

                // ======== the bar itself: its own settings
                Column {
                    visible: iv.forBar
                    width: parent.width
                    spacing: 4
                    Sec { text: "WHERE IT IS" }
                    Text { visible: ed.barInside; width: parent.width; wrapMode: Text.WordWrap; text: "It's inside another bar or panel: it takes its place among the blocks there."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                    LRow { visible: !ed.barInside; label: "Edge"
                        Seg { options: [["top", "Top"], ["bottom", "Bottom"], ["left", "Left"], ["right", "Right"], ["free", "Floating anywhere"]]; value: ed.barEdgeNow(); onPicked: v => ed.setBarEdge(v) } }
                    LRow { label: "Length"
                        Seg { options: ed.barNow && ed.barPicked !== "main" && ed.barNow.free ? [["fit", "Fit to its blocks"], ["px", "px"]] : [["full", "Full"], ["fit", "Fit to its blocks"], ["pct", "%"], ["px", "px"]]
                              value: ed.barLenNow(); onPicked: v => ed.setBarLen(v) }
                        NumBox { value: ed.barLenV(); suffix: ed.barLenNow() === "pct" ? " %" : " px"; lo: 1; hi: 8000; onTyped: v => ed.setBarLenV(v) }
                    }
                    LRow { visible: !ed.barInside && !(ed.barNow && ed.barNow.free) && !(ed.barPicked === "main" && ed.mbl.edge === "free"); label: "Offset from the corner"
                        Seg { options: [["corner", "From the corner"], ["centre", "Centred"]]; value: ed.barNow && ed.barNow.offset >= 0 ? "corner" : "centre"; onPicked: v => ed.setBarKey("offset", v === "corner" ? 0 : -1) }
                        NumBox { value: ed.barNow ? Math.max(0, ed.barNow.offset) : 0; onTyped: v => ed.setBarKey("offset", v) }
                    }
                    Sec { text: "ITS LOOK" }
                    LRow { label: "Thickness"
                        NumBox { value: ed.barPicked === "main" ? (Theme.barSize > 0 ? Theme.barSize : ed.mainSize) : ed.barNow ? ed.barNow.size : 44; lo: 20; hi: 120; onTyped: v => ed.setThick(v) } }
                    LRow { label: "Corners"
                        Slide { width: 180; from: -1; to: 21; value: ed.barNow ? (ed.barNow.corners >= 99 ? 21 : ed.barNow.corners) : -1; onMoved: v => ed.setBarKey("corners", v >= 21 ? 99 : v) }
                        Val { text: BL.cornersLabel(ed.barNow ? ed.barNow.corners : -1) } }
                    LRow { label: "Fill"
                        Swatches { value: ed.barNow ? ed.barNow.fill : ""; onPicked: h => ed.setBarKey("fill", h) }
                        Hex { value: ed.barNow ? ed.barNow.fill : ""; onPicked: h => ed.setBarKey("fill", h) } }
                    LRow { label: "See-through"
                        Slide { from: 0; to: 100; value: ed.barNow ? ed.barNow.see : 0; onMoved: v => ed.setBarKey("see", v) }
                        Val { text: (ed.barNow ? ed.barNow.see : 0) + " %" } }
                    LRow { label: "Blur behind it"
                        Toggle { on: !!ed.barNow && ed.barNow.blur; onToggled: ed.setBarKey("blur", !(ed.barNow && ed.barNow.blur)) } }
                    LRow { label: "Gap between blocks"
                        Slide { from: -1; to: 40; value: ed.barNow ? ed.barNow.gap : -1; onMoved: v => ed.setBarKey("gap", v) }
                        Val { text: ed.barNow && ed.barNow.gap >= 0 ? ed.barNow.gap + " px" : "its own" } }
                    Sec { text: "ITS BLOCKS" }
                    LRow { label: "Line up blocks"
                        Seg { options: [["start", "Start"], ["centre", "Centre"], ["end", "End"], ["spread", "Spread"]]; value: ed.barNow ? ed.barNow.lineup : "spread"; onPicked: v => ed.setBarKey("lineup", v) } }
                    LRow { label: "Islands or one strip"
                        Seg { options: [["islands", "Islands"], ["strip", "One strip"]]; value: ed.barIslands(); onPicked: v => { if (ed.barPicked === "main") ed.setBarKey("islands", v); else ed.setBarKey("islands", v === "islands"); } } }
                    Sec { text: "WINDOWS AND SCREENS" }
                    LRow { visible: !ed.barInside; label: "Hide until pointed at"
                        Toggle { on: ed.barHides(); onToggled: { if (ed.barPicked === "main") ed.setBarKey("autoHide", ed.barHides() ? "off" : "on"); else ed.setBarKey("autoHide", !ed.barHides()); } } }
                    LRow { visible: !ed.barInside; label: "Windows"
                        Seg { options: [["over", "Above windows"], ["keep", "Keep their space"]]; value: ed.barNow && ed.barNow.over ? "over" : "keep"; onPicked: v => ed.setBarKey("over", v === "over") } }
                    LRow { visible: !ed.barInside; label: "Above or under windows"
                        Seg { options: [["top", "Above"], ["bottom", "Under"]]; value: ed.barNow ? ed.barNow.layer : "top"; onPicked: v => ed.setBarKey("layer", v) } }
                    LRow { visible: !ed.barInside; label: "Which screen"
                        Seg { options: [["", "Every screen"]].concat(Quickshell.screens.map(s => [s.name, s.name])); value: ed.barScreen(); onPicked: v => ed.setBarKey("screen", v) } }
                    Sec { text: "MORE PANELS" }
                    Flow {
                        width: parent.width; spacing: 8
                        SmallBtn { label: "+ Another panel on this edge"; onClicked: ed.anotherOnEdge() }
                        SmallBtn { label: "+ A panel inside this one"; onClicked: ed.innerPanel() }
                    }
                    Text { width: parent.width; wrapMode: Text.WordWrap; text: "More than one panel on any edge, panels inside panels: each has all of these settings."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                }
                }
            }
            Flow {
                id: sideBtns
                visible: iv.forBlock
                anchors { left: parent.left; right: parent.right; leftMargin: 20; rightMargin: 14; bottom: parent.bottom; bottomMargin: 14 }
                spacing: 8
                SmallBtn { label: "Save as my own block…"; onClicked: ed.popup = ed.popup === "saveas" ? "" : "saveas" }
                SmallBtn { label: "Copy its look"; onClicked: ed.copyLookOf(ed.blk.id) }
                SmallBtn { visible: ed.lookClip !== null; label: "Paste a look"; onClicked: ed.pasteLookOn(ed.blk.id) }
                SmallBtn { label: "Apply to every bar item"; onClicked: ed.applyAll() }
            }

            // ---- an icon, a font, a colour, a name for your own block: over the settings, until it's picked
            MouseArea { anchors.fill: parent; visible: pop.visible; onClicked: ed.popup = "" }
            Rectangle {
                id: pop
                visible: ed.popup !== "" && iv.forBlock
                anchors.centerIn: parent
                width: Math.min(parent.width - 24, ed.popup === "icon" ? 420 : 340)
                height: Math.min(parent.height - 24, ed.popup === "icon" ? 460 : ed.popup === "font" ? 420 : popCol.implicitHeight + 28)
                radius: 20
                color: Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, 0.98); border.width: 1; border.color: Theme.tileEdge
                clip: true
                MouseArea { anchors.fill: parent; onWheel: w => w.accepted = true }
                Column {
                    id: popCol
                    anchors { fill: parent; margins: 14 }
                    spacing: 10
                    Item {
                        width: parent.width; height: 24
                        Text { anchors.verticalCenter: parent.verticalCenter; text: ed.popup === "icon" ? "Its icon" : ed.popup === "font" ? "Its font" : ed.popup === "saveas" ? "Save as my own block" : "A colour"; color: Theme.text; font.family: Theme.font; font.pixelSize: 15; font.weight: Font.DemiBold }
                        Icon { anchors { right: parent.right; verticalCenter: parent.verticalCenter } name: "close"; size: 14; color: Theme.muted; MouseArea { anchors.fill: parent; anchors.margins: -10; cursorShape: Qt.PointingHandCursor; onClicked: ed.popup = "" } }
                    }
            // icon: every one of Mantel's, or a picture file or an icon theme's name
            TextBox { visible: ed.popup === "icon"; width: parent.width; text: ""; placeholder: "Or a picture file, or an icon's name"; onDone: t => { if (t.trim() !== "") ed.setLook({ icon: t.trim() }, "icon"); } }
            Flickable {
                visible: ed.popup === "icon"
                width: parent.width; height: 370
                contentHeight: iconGrid.implicitHeight
                clip: true
                Flow {
                    id: iconGrid
                    width: parent.width
                    spacing: 6
                    Rectangle {
                        width: 44; height: 44; radius: 8
                        color: ed.cur.icon === "" ? Theme.accent : Theme.tile; border.color: Theme.tileEdge
                        Text { anchors.centerIn: parent; text: "Its\nown"; horizontalAlignment: Text.AlignHCenter; color: ed.cur.icon === "" ? Theme.accentInk : Theme.muted; font.family: Theme.font; font.pixelSize: 10 }
                        MouseArea { anchors.fill: parent; onClicked: ed.setLook({ icon: "" }, "icon") }
                    }
                    Repeater {
                        model: Object.keys(IconData.icons)
                        delegate: Rectangle {
                            required property string modelData
                            width: 44; height: 44; radius: 8
                            color: ed.cur.icon === modelData ? Theme.accent : ia.containsMouse ? Theme.tileOver : Theme.tile
                            border.color: Theme.tileEdge
                            Icon { anchors.centerIn: parent; name: parent.modelData; size: 20; color: ed.cur.icon === parent.modelData ? Theme.accentInk : Theme.text }
                            MouseArea { id: ia; anchors.fill: parent; hoverEnabled: true; onClicked: ed.setLook({ icon: parent.modelData }, "icon") }
                        }
                    }
                }
            }
            // font: every font on this PC
            TextBox { id: fontFind; visible: ed.popup === "font"; width: parent.width; text: iv.fontWords; placeholder: "Find a font"; onTyping: t => iv.fontWords = t }
            ListView {
                visible: ed.popup === "font"
                width: parent.width; height: 320
                clip: true
                model: ed.popup === "font" ? [""].concat(Qt.fontFamilies().filter(f => iv.fontWords === "" || f.toLowerCase().indexOf(iv.fontWords.toLowerCase()) >= 0)).slice(0, 400) : []
                delegate: Rectangle {
                    required property string modelData
                    width: ListView.view ? ListView.view.width : 260; height: 30; radius: 6
                    color: ed.cur.font === modelData ? Theme.accent : fa.containsMouse ? Theme.tileOver : "transparent"
                    Text { anchors { left: parent.left; leftMargin: 8; verticalCenter: parent.verticalCenter } text: parent.modelData === "" ? "The look's own" : parent.modelData; font.family: parent.modelData === "" ? Theme.font : parent.modelData; font.pixelSize: 14; color: ed.cur.font === parent.modelData ? Theme.accentInk : Theme.text }
                    MouseArea { id: fa; anchors.fill: parent; hoverEnabled: true; onClicked: ed.setLook({ font: parent.modelData }, "font") }
                }
            }
            // a colour: the swatches or any colour
            Row {
                visible: ed.popup.indexOf("colour:") === 0
                spacing: 8
                Swatches { value: ed.popup.indexOf("colour:") === 0 ? ed.cur[ed.popup.slice(7)] : ""; onPicked: h => { const o = {}; o[ed.popup.slice(7)] = h; ed.setLook(o, ed.popup.slice(7)); } }
                Hex { value: ed.popup.indexOf("colour:") === 0 ? ed.cur[ed.popup.slice(7)] : ""; onPicked: h => { const o = {}; o[ed.popup.slice(7)] = h; ed.setLook(o, ed.popup.slice(7)); } }
            }
            // Save as my own block…
            Column {
                visible: ed.popup === "saveas"
                width: parent.width; spacing: 10
                Text { width: parent.width; wrapMode: Text.WordWrap; text: "A button of yours with this look and what a press does, under Add › Your own."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                TextBox { id: saveName; width: parent.width; text: ed.blk ? ed.nameOf(ed.blk.id) : ""; placeholder: "Its name" }
                SmallBtn { label: "Save"; onClicked: ed.saveAsOwn(saveName.current()) }
                }
            }
        }
    }

    // ---- the item being dragged: it follows the pointer, tilted, and says where it will land
    Rectangle {
        visible: iv.dragId !== ""
        z: 30
        x: iv.dragAt.x - width / 2; y: iv.dragAt.y - height - 6
        rotation: Theme.still ? 0 : -2
        width: ghostRow.implicitWidth + 28; height: 38; radius: 19
        color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.92); border.width: 1; border.color: Qt.rgba(1, 1, 1, 0.6)
        Row {
            id: ghostRow; anchors.centerIn: parent; spacing: 7
            Icon { name: iv.dragId.indexOf("make:") === 0 ? "plus" : ed.iconOf(iv.dragId); size: 15; color: Theme.accentInk; anchors.verticalCenter: parent.verticalCenter }
            Text { text: iv.dragId.indexOf("make:") === 0 ? "Your own" : ed.nameOf(iv.dragId); color: Theme.accentInk; font.family: Theme.font; font.pixelSize: 14; font.weight: Font.DemiBold; anchors.verticalCenter: parent.verticalCenter }
        }
    }
    Rectangle {
        visible: iv.dragNote !== ""
        z: 31
        x: Math.max(0, Math.min(iv.width - width, iv.dragAt.x + 16)); y: Math.min(iv.height - height, iv.dragAt.y + 14)
        width: dnT.implicitWidth + 24; height: 32; radius: 10
        color: Qt.rgba(0.05, 0.05, 0.08, 0.9)
        Text { id: dnT; anchors.centerIn: parent; text: iv.dragNote; color: "white"; font.family: Theme.font; font.pixelSize: 13 }
    }

    // ---- what can be added to the bar or panel that's picked
    property string words: ""
    property string fontWords: ""
    property string kind: "all"
    readonly property string where: ed.barPicked !== "" ? ed.barPicked : ed.blk && ed.blk.from.kind === "panel" ? ed.blk.from.id : "main"
    readonly property var here: E.blocksIn(ed.draft, where)
    readonly property var addable: E.find((where === "main" ? [] : [{ id: "menu", name: "App menu", icon: "menu", kind: "launchers" }]).concat(ed.lib), kind, words).filter(b => ed.canGo(b.id, where))

    // ---- small parts
    // a bar or a panel in the list: press its name for its own settings
    component BarCard: Rectangle {
        id: bc
        property string which: "main"
        property string title: ""
        property string sub: ""
        property bool removable: false
        default property alias body: bcCol.data
        readonly property bool on: iv.ed.barPicked === which
        width: listCol.width
        implicitHeight: bcCol.y + bcCol.implicitHeight + 14
        height: implicitHeight
        radius: 20
        color: Theme.tile
        border.width: on ? 2 : 1; border.color: on ? Theme.accent : Theme.tileEdge
        Item {
            id: bcHead
            width: parent.width; height: 44
            Row {
                anchors { left: parent.left; leftMargin: 14; verticalCenter: parent.verticalCenter }
                spacing: 8
                Text { anchors.verticalCenter: parent.verticalCenter; text: bc.title; color: Theme.text; font.family: Theme.font; font.pixelSize: 15; font.weight: Font.DemiBold }
                Text { anchors.verticalCenter: parent.verticalCenter; text: bc.sub; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
            }
            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: iv.ed.pickBar(bc.which) }
            Row {
                anchors { right: parent.right; rightMargin: 10; verticalCenter: parent.verticalCenter }
                spacing: 6
                SmallBtn { label: "Its settings"; onClicked: iv.ed.pickBar(bc.which) }
                SmallBtn { visible: bc.removable; label: "Remove"; onClicked: iv.ed.removePanel(bc.which) }
            }
        }
        Column {
            id: bcCol
            anchors { left: parent.left; right: parent.right; top: bcHead.bottom; leftMargin: 14; rightMargin: 14 }
            spacing: 8
        }
    }
    // a part of the bar or a panel: its items in order, and where a dragged one lands
    component ItemFlow: Flow {
        id: fl
        property var dest: null             // {kind: "main", zone} | {kind: "panel", id}
        property string says: ""
        property var items: []
        readonly property var from: dest
        readonly property bool over: iv.target !== null && iv.target.area === fl
        spacing: 6
        Component.onCompleted: iv.areas = iv.areas.concat([fl])
        Component.onDestruction: iv.areas = iv.areas.filter(a => a !== fl)
        // the place a point is at: before the item it's on the first half of, after it on the second
        function placeAt(q) {
            let best = -1, bd = 1e9;
            for (let i = 0; i < rep.count; i++) {
                const c = rep.itemAt(i); if (!c) continue;
                const d = Math.abs(q.x - (c.x + c.width / 2)) + 3 * Math.max(0, Math.abs(q.y - (c.y + c.height / 2)) - c.height / 2);
                if (d < bd) { bd = d; best = i; }
            }
            if (best < 0) return 0;
            const b = rep.itemAt(best);
            return q.x < b.x + b.width / 2 ? best : best + 1;
        }
        Repeater {
            id: rep
            model: fl.items
            delegate: ItemChip {
                required property string modelData
                required property int index
                bid: modelData; from: fl.from; placed: true
                label: iv.ed.nameOf(modelData); icon: iv.ed.iconOf(modelData)
                lineBefore: fl.over && iv.target.index === index
                lineAfter: fl.over && iv.target.index === index + 1 && index === rep.count - 1
            }
        }
        Rectangle {   // nothing in it: still somewhere to drop
            visible: rep.count === 0
            width: Math.min(fl.width, 190); height: 34; radius: 17
            color: fl.over ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.3) : "transparent"
            border.width: 1; border.color: Theme.tileEdge
            Text { anchors.centerIn: parent; text: "drop an item here"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
        }
    }
    // an item: press to pick it (or add it), drag it, right-click it
    component ItemChip: Rectangle {
        id: ic
        property string bid: ""
        property var from: null
        property bool placed: false
        property string label: ""
        property string icon: "dot"
        property bool dim: false
        property bool lineBefore: false
        property bool lineAfter: false
        readonly property bool lit: placed && iv.ed.blk !== null && iv.ed.blk.id === bid
        readonly property bool off: placed && iv.ed.hiddenLook(bid)
        width: icRow.implicitWidth + 24; height: 34; radius: 17
        opacity: iv.dragId === bid && placed ? 0.35 : off || dim ? 0.5 : 1
        color: lit ? Theme.accent : icMa.containsMouse ? Theme.tileOver : Theme.tile
        border.width: 1; border.color: lit ? Theme.accent : Theme.tileEdge
        Accessible.role: Accessible.Button
        Accessible.name: label + (off ? ", hidden" : dim ? ", in it already" : "")
        transform: GelPress { pressed: icMa.pressed; item: ic }
        Row {
            id: icRow
            anchors.centerIn: parent
            spacing: 6
            Icon { anchors.verticalCenter: parent.verticalCenter; name: ic.icon; size: 14; color: ic.lit ? Theme.accentInk : Theme.text }
            Text { anchors.verticalCenter: parent.verticalCenter; text: ic.label + (ic.off ? " · hidden" : ""); color: ic.lit ? Theme.accentInk : Theme.text; font.family: Theme.font; font.pixelSize: 13 }
        }
        Rectangle { visible: ic.lineBefore || ic.lineAfter; x: ic.lineBefore ? -5 : ic.width + 2; y: -2; width: 3; height: ic.height + 4; radius: 1.5; color: Theme.accent }
        MouseArea {
            id: icMa
            anchors.fill: parent
            hoverEnabled: true
            preventStealing: true
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            cursorShape: Qt.PointingHandCursor
            property point at: Qt.point(0, 0)
            property bool moved: false
            onPressed: m => { at = Qt.point(m.x, m.y); moved = false; }
            onPositionChanged: m => {
                if (!(pressedButtons & Qt.LeftButton)) return;
                if (!moved && Math.hypot(m.x - at.x, m.y - at.y) > 8) { moved = true; iv.startDrag(ic.bid, ic.from, mapToItem(iv, m.x, m.y)); }
                if (moved) iv.moveDrag(mapToItem(iv, m.x, m.y));
            }
            onReleased: if (moved) iv.endDrag()
            onCanceled: iv.cancelDrag()
            onClicked: m => {
                if (moved) return;
                if (ic.placed) { if (m.button === Qt.RightButton) iv.menuAt(ic, m.x, m.y, ic.bid, ic.from); else iv.ed.pickBlock(ic.bid, ic.from); }
                else if (m.button === Qt.RightButton) { if (E.isOwn(ic.bid) && !E.whereIs(iv.ed.draft, ic.bid)) { iv.ed.forgetOwn(ic.bid); iv.ed.say("Gone for good. Undo brings it back"); } }
                else if (ic.bid.indexOf("make:") === 0) iv.ed.makeOwn(ic.bid.slice(5));
                else if (ic.dim) iv.ed.pickById(ic.bid);
                else iv.ed.addTo(ic.bid);
            }
        }
    }
    component Sec: Text {
        topPadding: 12; bottomPadding: 2
        color: Theme.muted; font.family: Theme.font; font.pixelSize: 11; font.weight: Font.Bold; font.letterSpacing: 1.2
    }
    component Val: Text {
        width: 60; height: 30; horizontalAlignment: Text.AlignRight; verticalAlignment: Text.AlignVCenter
        color: Theme.muted; font.family: Theme.font; font.pixelSize: 12
    }
    // a row: what it is on the left, its controls on the right
    component LRow: Item {
        id: lr
        property string label: ""
        default property alias ctl: lrc.data
        width: sideCol.width
        height: Math.max(38, lrc.implicitHeight + 4)
        Text { anchors { left: parent.left; verticalCenter: parent.verticalCenter } width: Math.max(80, parent.width - lrc.implicitWidth - 12); elide: Text.ElideRight; text: lr.label; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 }
        Row { id: lrc; anchors { right: parent.right; verticalCenter: parent.verticalCenter } spacing: 8 }
    }
    // joined choices, the one on lit
    component Seg: Rectangle {
        id: sg
        property var options: []
        property string value: ""
        signal picked(string v)
        width: segRow.implicitWidth + 4; height: 34; radius: 17
        color: "transparent"; border.color: Theme.tileEdge
        Row {
            id: segRow
            anchors.centerIn: parent
            Repeater {
                model: sg.options
                delegate: Rectangle {
                    required property var modelData
                    readonly property bool on: String(sg.value) === String(modelData[0])
                    width: segT.implicitWidth + 20; height: 30; radius: 15
                    color: on ? Theme.accent : segA.containsMouse ? Theme.tileOver : "transparent"
                    Text { id: segT; anchors.centerIn: parent; text: parent.modelData[1]; color: parent.on ? Theme.accentInk : Theme.muted; font.family: Theme.font; font.pixelSize: 12; font.weight: parent.on ? Font.DemiBold : Font.Normal }
                    MouseArea { id: segA; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: sg.picked(String(parent.modelData[0])) }
                }
            }
        }
    }
    // choices that wrap (longer ones)
    component Choices: Flow {
        id: chs
        property var options: []
        property string value: ""
        signal picked(string v)
        width: sideCol.width
        spacing: 6
        Repeater {
            model: chs.options
            delegate: Chipish { required property var modelData; label: modelData[1]; on: String(chs.value) === String(modelData[0]); onClicked: chs.picked(String(modelData[0])) }
        }
    }
    component Chipish: Rectangle {
        id: cp
        property string label: ""
        property bool on: false
        property bool dim: false
        signal clicked()
        width: cpT.implicitWidth + 24; height: 34; radius: 17
        opacity: dim ? 0.5 : 1
        color: on ? Theme.accent : cpA.containsMouse ? Theme.tileOver : Theme.tile
        border.color: on ? Theme.accent : Theme.tileEdge
        Text { id: cpT; anchors.centerIn: parent; text: cp.label; color: cp.on ? Theme.accentInk : Theme.text; font.family: Theme.font; font.pixelSize: 12; font.weight: cp.on ? Font.DemiBold : Font.Normal }
        MouseArea { id: cpA; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: cp.clicked() }
    }
    // a number, typed
    component NumBox: Rectangle {
        id: nb
        property int value: 0
        property string prefix: ""
        property string suffix: " px"
        property int lo: 0
        property int hi: 4000
        signal typed(int v)
        width: 70; height: 30; radius: 8
        color: iv.well; border.color: ni.activeFocus ? Theme.accent : Theme.tileEdge
        TextInput {
            id: ni
            anchors { fill: parent; leftMargin: 10; rightMargin: 8 }
            verticalAlignment: TextInput.AlignVCenter
            clip: true
            color: Theme.text; font.family: Theme.font; font.pixelSize: 13
            selectByMouse: true
            text: nb.prefix + nb.value + nb.suffix
            onEditingFinished: {
                const v = parseInt(text.replace(/[^0-9-]/g, ""));
                if (!isNaN(v)) nb.typed(Math.max(nb.lo, Math.min(nb.hi, v)));
                text = Qt.binding(() => nb.prefix + nb.value + nb.suffix);
            }
        }
    }
    // words, typed
    component TextBox: Rectangle {
        id: tb
        property string text: ""
        property string placeholder: ""
        signal done(string t)
        signal typing(string t)
        function current() { return ti.text; }
        width: 220; height: 30; radius: 8
        color: iv.well; border.color: ti.activeFocus ? Theme.accent : Theme.tileEdge
        clip: true
        TextInput {
            id: ti
            anchors { fill: parent; leftMargin: 10; rightMargin: 10 }
            verticalAlignment: TextInput.AlignVCenter
            color: Theme.text; font.family: Theme.font; font.pixelSize: 13
            selectByMouse: true
            text: tb.text
            onTextChanged: if (activeFocus) tb.typing(text)
            onEditingFinished: { tb.done(text); text = Qt.binding(() => tb.text); }
        }
        Text { visible: ti.text === "" && !ti.activeFocus; anchors { left: parent.left; leftMargin: 10; right: parent.right; rightMargin: 10; verticalCenter: parent.verticalCenter } elide: Text.ElideRight; text: tb.placeholder; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13 }
    }
    // a slider
    component Slide: Item {
        id: sl
        property real from: 0
        property real to: 100
        property real value: 0
        signal moved(int v)
        width: 150; height: 30
        Rectangle { anchors.verticalCenter: parent.verticalCenter; width: parent.width; height: 4; radius: 2; color: Theme.tileOver }
        Rectangle { anchors.verticalCenter: parent.verticalCenter; width: knob.x + knob.width / 2; height: 4; radius: 2; color: Theme.accent }
        Rectangle {
            id: knob
            anchors.verticalCenter: parent.verticalCenter
            width: 16; height: 16; radius: 8
            color: "#ffffff"; border.color: Theme.accent; border.width: 2
            x: (sl.width - width) * Math.max(0, Math.min(1, (sl.value - sl.from) / Math.max(0.0001, sl.to - sl.from)))
        }
        MouseArea {
            anchors.fill: parent
            preventStealing: true
            cursorShape: Qt.PointingHandCursor
            function at(mx) { const k = Math.max(0, Math.min(1, (mx - 8) / Math.max(1, sl.width - 16))); return Math.round(sl.from + k * (sl.to - sl.from)); }
            onPressed: m => sl.moved(at(m.x))
            onPositionChanged: m => sl.moved(at(m.x))
        }
    }
    component Toggle: Rectangle {
        id: tg
        property bool on: false
        signal toggled()
        width: 38; height: 22; radius: 11
        color: on ? Theme.accent : Theme.tileOver; border.color: Theme.tileEdge
        Rectangle { width: 16; height: 16; radius: 8; y: 3; x: tg.on ? tg.width - 19 : 3; color: "#ffffff" }
        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: tg.toggled() }
    }
    // colours: its own (none), dark, the accent, blue, pink
    component Swatches: Row {
        id: sws
        property string value: ""
        signal picked(string h)
        spacing: 8
        Repeater {
            model: ["", "#2a2d36", String(Theme.accent), "#3b5ba5", "#ff6b9a"]
            delegate: Rectangle {
                required property string modelData
                readonly property bool on: String(sws.value).toLowerCase() === modelData.toLowerCase()
                width: 22; height: 22; radius: 5
                color: modelData === "" ? "transparent" : modelData
                border.color: on ? "#ffffff" : Theme.tileEdge; border.width: on ? 2 : 1
                Rectangle { visible: parent.modelData === ""; anchors.centerIn: parent; width: 2; height: parent.height - 6; rotation: 45; color: Theme.muted }
                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: sws.picked(parent.modelData) }
            }
        }
    }
    // any colour, by its hex
    component Hex: TextBox {
        id: hx
        property string value: ""
        signal picked(string h)
        width: 88
        text: value.toUpperCase()
        placeholder: "Its own"
        onDone: t => {
            const v = t.trim();
            if (v === "") { hx.picked(""); return; }
            const h = v.charAt(0) === "#" ? v : "#" + v;
            if (/^#[0-9a-fA-F]{6}$/.test(h)) hx.picked(h.toLowerCase());
        }
    }
    // a colour of the look (its edge's, its icon's…): click for the swatches and any colour
    component ColourDot: Rectangle {
        id: cd
        property string value: ""
        property string key: ""
        width: 30; height: 30; radius: 8
        color: "transparent"; border.color: iv.ed.popup === "colour:" + key ? Theme.accent : Theme.tileEdge
        Rectangle { anchors.centerIn: parent; width: 20; height: 20; radius: 5; color: cd.value !== "" ? cd.value : Theme.accent }
        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: iv.ed.popup = iv.ed.popup === "colour:" + cd.key ? "" : "colour:" + cd.key }
    }
    // a picker's button: what it is, ▾
    component PickBtn: Rectangle {
        id: pk
        property string icon: ""
        property string label: ""
        signal clicked()
        width: pkRow.implicitWidth + 24; height: 30; radius: 8
        color: pkA.containsMouse ? Theme.tileOver : Theme.tile; border.color: Theme.tileEdge
        Row {
            id: pkRow
            anchors.centerIn: parent
            spacing: 8
            Rectangle { visible: pk.icon !== ""; width: 16; height: 16; radius: 4; color: Theme.accent; anchors.verticalCenter: parent.verticalCenter
                Icon { anchors.centerIn: parent; name: pk.icon || "dot"; size: 12; color: Theme.accentInk } }
            Text { text: pk.label + " ▾"; color: Theme.text; font.family: Theme.font; font.pixelSize: 13; anchors.verticalCenter: parent.verticalCenter }
        }
        MouseArea { id: pkA; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: pk.clicked() }
    }
    component SmallBtn: Rectangle {
        id: sb
        property string label: ""
        signal clicked()
        width: sbT.implicitWidth + 26; height: 34; radius: 17
        color: sbA.containsMouse ? Theme.tileOver : Theme.tile; border.color: Theme.tileEdge
        Text { id: sbT; anchors.centerIn: parent; text: sb.label; color: Theme.text; font.family: Theme.font; font.pixelSize: 13; font.weight: Font.Medium }
        MouseArea { id: sbA; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: sb.clicked() }
    }
}
