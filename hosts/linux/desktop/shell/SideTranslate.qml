// The side panel's Translate (board 9): from one language to another, what you write, copied, said, or drew a box around. The AI
// engine on this PC does it, and the voices on this PC read it out: what you translate never leaves your devices.
import QtQuick
import QtQuick.Shapes
import "side.js" as S

Item {
    id: pg
    property var sp: null
    property string got: ""              // the translation, and what it's of (so an old one is never shown under new words)
    property string gotFor: ""
    property string note: ""             // what went wrong, in plain words
    property string fix: ""              // "engine" | "voices" | "listen" | "read": the button that puts it right
    property var working: null
    property var speaking: null
    property int read: 0                 // how many times it was read out to the end
    property string choosing: ""         // "from" | "to": the list of languages is open
    property var has: null               // what this PC has (hearth-layout side ready)
    readonly property string key: sp ? sp.from + ">" + sp.to + ">" + words.text.trim() : ""
    readonly property bool fresh: got !== "" && gotFor === key
    readonly property bool hearing: !!sp && sp.earFor === "translate" && sp.earState !== ""
    function begin() { words.text = sp.words; got = sp.lastGot; gotFor = sp.lastGotFor; words.forceActiveFocus(); check(); }
    function check() { sp.run(["ready"], null, r => { pg.has = r.ok ? r : null; if (r.ok && r.engine && r.engine.ok === false) pg.trouble(r.engine.error, "engine"); else if (pg.fix === "engine") pg.trouble("", ""); }); }
    Component.onDestruction: if (sp) { sp.words = words.text; sp.lastGot = got; sp.lastGotFor = gotFor; sp.stop(working); sp.stop(speaking); }
    function back() { if (choosing !== "") { choosing = ""; words.forceActiveFocus(); return true; } if (hearing) { sp.stop(sp.ear); sp.ear = null; sp.earState = ""; return true; } return false; }
    // (for the checks. "aloud", not "listen": quickshell has a command of its own called that, "ipc listen", and takes the word for it)
    function put(what, text) { if (what === "langs") { const l = text.split(","); sp.speak(l[0], l[1]); } else if (what === "aloud") listen(); else if (what === "copy") copy(); else { words.text = text; now(); } }
    function state_() { return { got: got, fresh: fresh, note: note, fix: fix, speaking: !!speaking, read: read }; }
    function trouble(t, f) { note = t; fix = f; }

    // a moment after you stop writing, or at once for what was copied, said or read off the screen
    Timer { id: soon; interval: 1100; onTriggered: pg.now() }
    onKeyChanged: { if (!sp) return; if (working) { sp.stop(working); working = null; } if (words.text.trim() !== "" && !fresh) soon.restart(); else soon.stop(); }
    function now() {
        soon.stop();
        const k = key, t = words.text.trim(); if (t === "" || fresh || working) return;
        if (note !== "" && fix !== "engine") trouble("", "");
        working = sp.run(["translate"], { text: t, from: sp.from, to: sp.to }, r => {
            pg.working = null;
            if (r.ok) { pg.got = r.text; pg.gotFor = k; pg.trouble("", ""); } else pg.trouble(r.error, r.off ? "engine" : "again");
        });
    }
    function paste() { sp.clipboard(t => { if (t === "") { trouble("There are no words on the clipboard.", ""); return; } words.text = t.slice(0, 6000); now(); words.forceActiveFocus(); }); }
    function talk() { sp.hear("translate", sp.from, t => { words.text = t; pg.now(); }, r => pg.trouble(r.error, r.missing ? "listen" : "")); }
    function screenWords() {
        if (has && has.read === false) { trouble("Reading words off the screen needs Tesseract, and this PC doesn't have it.", ""); return; }
        const s = sp; s.words = words.text;
        s.readBox(r => {
            if (r.text) { words.text = r.text.slice(0, 6000); pg.now(); } else if (r.error) pg.trouble(r.error, "");
            words.forceActiveFocus();
        });
    }
    function swap() { const f = sp.from, t = sp.to, g = fresh ? got : ""; sp.speak(t, f); if (g !== "") { const w = words.text.trim(); words.text = g; got = w; gotFor = key; } }
    function copy() { if (!fresh) return; sp.toClipboard(got); copied.restart(); }
    Timer { id: copied; interval: 1600 }
    function listen() {
        if (speaking) { sp.stop(speaking); speaking = null; return; }
        if (!fresh) return;
        speaking = sp.run(["say"], { text: got, lang: sp.to }, r => { pg.speaking = null; if (r.ok) pg.read++; else pg.trouble(r.error, r.off ? "voices" : ""); });
    }
    function put_right() {
        switch (fix) {
        case "engine": sp.close(); SettingsNav.openPage("hs-aiengine"); break;
        case "voices": sp.close(); SettingsNav.openPage("hs-ai"); break;
        case "listen": sp.launch("hearth-listen", "Get Hearth Listen in the Hearth Store"); break;
        case "again": trouble("", ""); now(); break;
        }
    }

    component Lang: Item {
        id: lg
        property string label: ""
        property string which: ""
        property bool flip: false
        width: 263; height: 68
        activeFocusOnTab: true
        Accessible.role: Accessible.ComboBox; Accessible.name: label + " " + S.langName(which === "from" ? pg.sp.from : pg.sp.to)
        function go() { pg.choosing = pg.choosing === which ? "" : which; }
        Keys.onReturnPressed: go()
        Keys.onSpacePressed: go()
        RiseFill { anchors.fill: parent; radius: Rise.r(28); kind: "q"; over: la.containsMouse }
        Rectangle { visible: lg.activeFocus; anchors { fill: parent; margins: -3 } radius: Rise.r(31); color: "transparent"; border.width: 2; border.color: Rise.tx }
        Column { x: 24; width: parent.width - 48; anchors.verticalCenter: parent.verticalCenter
            RiseText { width: parent.width; horizontalAlignment: lg.flip ? Text.AlignRight : Text.AlignLeft; text: lg.label; font.pixelSize: 15 }
            RiseText { width: parent.width; horizontalAlignment: lg.flip ? Text.AlignRight : Text.AlignLeft; text: pg.sp ? S.langName(lg.which === "from" ? pg.sp.from : pg.sp.to) : ""; font.pixelSize: 20; font.weight: Font.Bold } }
        MouseArea { id: la; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: lg.go() }
    }
    Lang { id: fromL; label: "From"; which: "from" }
    Lang { x: 271; label: "To"; which: "to"; flip: true }
    Item {
        x: 230; y: -3; width: 74; height: 74
        activeFocusOnTab: true
        Accessible.role: Accessible.Button; Accessible.name: "Swap the languages"
        Keys.onReturnPressed: pg.swap()
        Keys.onSpacePressed: pg.swap()
        RiseIcon { anchors.fill: parent; tile: "t"; size: 74; glyph: 0.4; petals: 8; name: "swap" }
        Rectangle { visible: parent.activeFocus; anchors { fill: parent; margins: -4 } radius: Rise.r(26); color: "transparent"; border.width: 2; border.color: Rise.tx }
        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: pg.swap() }
    }

    readonly property real room: height - 82 - 14 - 14 - 76
    Item {      // what's to translate
        id: top
        y: 82; width: parent.width; height: pg.room / 2.13
        RiseFill { anchors.fill: parent; radius: Rise.r(30); kind: "k" }
        Rectangle { visible: words.activeFocus && SettingsNav.input === "pad"; anchors.fill: parent; radius: Rise.r(30); color: "transparent"; border.width: 2; border.color: Rise.p }
        Flickable {
            id: wf
            x: 26; y: 24; width: parent.width - 52; height: parent.height - 24 - 84
            contentHeight: words.contentHeight; clip: true; boundsBehavior: Flickable.StopAtBounds
            TextEdit {
                id: words
                width: wf.width; height: Math.max(wf.height, contentHeight)
                color: Rise.tx; font.family: Rise.sans; font.weight: Font.Medium; font.pixelSize: text.length > 240 ? 18 : text.length > 110 ? 22 : 28
                wrapMode: TextEdit.Wrap; textFormat: TextEdit.PlainText; selectByMouse: true; selectionColor: Rise.p; selectedTextColor: Rise.op; activeFocusOnTab: true; KeyNavigation.priority: KeyNavigation.BeforeItem; KeyNavigation.tab: clip
                Accessible.name: "What to translate"
                Keys.onPressed: e => { if ((e.key === Qt.Key_Return || e.key === Qt.Key_Enter) && !(e.modifiers & Qt.ShiftModifier)) { pg.now(); e.accepted = true; }
                    else if (e.key === Qt.Key_Down && cursorRectangle.y + cursorRectangle.height >= contentHeight - 2) { clip.forceActiveFocus(); e.accepted = true; }
                    else if (e.key === Qt.Key_Up && cursorRectangle.y < 2) { fromL.forceActiveFocus(); e.accepted = true; } }
                onCursorRectangleChanged: { if (cursorRectangle.y < wf.contentY) wf.contentY = cursorRectangle.y; else if (cursorRectangle.y + cursorRectangle.height > wf.contentY + wf.height) wf.contentY = cursorRectangle.y + cursorRectangle.height - wf.height; }
                RiseText { visible: words.text === ""; width: parent.width; quiet: true; font.pixelSize: 28; text: pg.hearing ? (pg.sp.earState === "on" ? "Listening" : "Writing it down") : "Write something" }
            }
        }
        SideButton { id: clip; x: 4; anchors { bottom: parent.bottom; bottomMargin: 26 } size: 50; kind: "none"; quietText: true; text: "From the clipboard"; pixels: 17; onClicked: pg.paste() }
        SideButton { anchors { right: parent.right; rightMargin: 26; bottom: parent.bottom; bottomMargin: 26 } size: 50; kind: pg.hearing ? "on" : "q"; icon: "mic"; tip: pg.hearing ? "Done talking" : "Say it"; why: pg.sp && pg.sp.earState === "words" ? "writing it down" : ""; onClicked: pg.talk() }
    }
    Item {      // the translation
        id: bottom
        y: top.y + top.height + 14; width: parent.width; height: pg.room - top.height
        clip: true
        RiseFill { id: plate; anchors.fill: parent; radius: Rise.r(34); kind: "q" }
        Shape { x: parent.width - 220; y: parent.height - 200; width: 220; height: 200; visible: bottom.height > 220; preferredRendererType: Shape.CurveRenderer      // the look's own shape, glowing in the corner
            ShapePath { strokeWidth: -1; fillColor: Rise.a(Rise.p, 0.26); PathSvg { path: S.glow(Rise.android, plate.radius) } } }
        Flickable {
            id: gf
            x: 26; y: 24; width: parent.width - 52; height: parent.height - 24 - 84
            contentHeight: said.contentHeight; clip: true; boundsBehavior: Flickable.StopAtBounds
            TextEdit {
                id: said
                width: gf.width; readOnly: true; selectByMouse: true; wrapMode: TextEdit.Wrap; textFormat: TextEdit.PlainText
                font.family: Rise.sans; font.weight: Font.Bold; font.pixelSize: text.length > 240 ? 19 : text.length > 110 ? 24 : 32; color: Rise.tx; selectionColor: Rise.p; selectedTextColor: Rise.op
                opacity: pg.fresh ? 1 : 0.6
                text: pg.fresh ? pg.got : pg.note !== "" ? "" : pg.working ? "Translating" : ""
                Accessible.name: "In " + (pg.sp ? S.langName(pg.sp.to) : "") + ": " + text
            }
            RiseText { visible: pg.note !== "" && !pg.fresh; width: gf.width; wrapMode: Text.Wrap; elide: Text.ElideNone; font.pixelSize: 20; font.weight: Font.DemiBold; lineHeight: 1.15; text: pg.note }
        }
        Row {
            x: 26; anchors { bottom: parent.bottom; bottomMargin: 26 } spacing: 10
            SideButton { visible: pg.fresh || pg.fix === "" ; kind: "on"; text: copied.running ? "Copied" : "Copy"; why: pg.fresh ? "" : "there's no translation yet"; onClicked: pg.copy() }
            SideButton { visible: pg.fresh || pg.fix === ""; kind: "k"; icon: pg.speaking ? "pause" : "vol"; text: pg.speaking ? "Stop" : "Listen"; why: pg.fresh ? "" : "there's no translation yet"; onClicked: pg.listen() }
            SideButton { visible: pg.fix !== ""; kind: pg.fresh ? "k" : "on"; text: ({ engine: "Turn on an AI engine", voices: "Turn on the voices", listen: "Open Hearth Listen", again: "Try again" })[pg.fix] || ""; onClicked: pg.put_right() }
        }
        RiseText { visible: pg.note !== "" && pg.fresh; x: 26; width: parent.width - 52; anchors { bottom: parent.bottom; bottomMargin: 80 } font.pixelSize: 15; text: pg.note }
    }
    Item {      // what's on the screen
        id: scr
        anchors.bottom: parent.bottom; width: parent.width; height: 76
        activeFocusOnTab: true
        Accessible.role: Accessible.Button; Accessible.name: "Translate what's on screen. Draw a box around it"
        Keys.onReturnPressed: pg.screenWords()
        Keys.onSpacePressed: pg.screenWords()
        RiseFill { anchors.fill: parent; radius: Rise.r(30); kind: "k"; over: sa.containsMouse }
        Rectangle { visible: scr.activeFocus; anchors.fill: parent; radius: Rise.r(30); color: "transparent"; border.width: 2; border.color: Rise.tx }
        RiseIcon { x: 14; anchors.verticalCenter: parent.verticalCenter; tile: "t"; shape: "round"; size: 48; name: "scan" }
        Column { x: 76; width: parent.width - 130; anchors.verticalCenter: parent.verticalCenter
            RiseText { width: parent.width; text: "Translate what's on screen"; font.weight: Font.Bold }
            RiseText { width: parent.width; text: "Draw a box around it"; quiet: true } }
        RiseIcon { anchors { right: parent.right; rightMargin: 20; verticalCenter: parent.verticalCenter } size: 24; name: "chev" }
        MouseArea { id: sa; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: pg.screenWords() }
    }

    // ---- the languages
    Item {
        visible: pg.choosing !== ""
        y: 82; width: parent.width; height: parent.height - 82
        Rectangle { anchors.fill: parent; radius: Rise.r(30); color: Rise.s; border.width: 1; border.color: Rise.a(Rise.tx, 0.14) }
        MouseArea { anchors.fill: parent }
        Grid {
            id: grid
            x: 16; y: 16; columns: 2; spacing: 8
            readonly property real cell: Math.min(62, (parent.height - 32 - 7 * 8) / 8)
            Repeater {
                model: pg.choosing === "" ? [] : S.LANGS
                delegate: SideButton {
                    required property var modelData
                    readonly property bool lit: !!pg.sp && (pg.choosing === "from" ? pg.sp.from : pg.sp.to) === modelData[0]
                    width: (pg.width - 40) / 2; size: grid.cell; text: modelData[1]; kind: lit ? "on" : "k"
                    Component.onCompleted: if (lit) forceActiveFocus()
                    onClicked: { const c = modelData[0]; if (pg.choosing === "from") pg.sp.speak(c, pg.sp.to); else pg.sp.speak(c === pg.sp.from ? pg.sp.to : pg.sp.from, c); pg.choosing = ""; words.forceActiveFocus(); }
                }
            }
        }
    }
}
