// What comes, goes and changes around the desktop, for the one log (HearthLog.qml): screens with their size, rate and scale, where sound goes, the
// network, Bluetooth, the lock and the screen going dark. Only what Mantel knows already: nothing is asked for or started here. (Controllers, USB and
// Bluetooth devices as they come and go are the kernel's own lines.) Loaded by shell.qml by file name: a problem here only loses this.
import QtQuick
import Quickshell
import Quickshell.Services.Pipewire

Scope {
    id: lw
    // ---- screens
    property var had: ({})
    function look() {
        const now = {};
        for (const s of Quickshell.screens) {
            if (!s || !s.name) continue;
            now[s.name] = s.width + "x" + s.height + (s.devicePixelRatio && s.devicePixelRatio !== 1 ? " at " + Math.round(s.devicePixelRatio * 100) + " %" : "")
                + " at " + s.x + "," + s.y + (s.model ? ", " + s.model : "");
        }
        for (const n in now) if (had[n] !== now[n]) HearthLog.say("screen " + n + (had[n] ? " is now " : ": ") + now[n]);
        for (const n in had) if (!now[n]) HearthLog.say("screen " + n + " is gone", "", "warn");
        had = now;
    }
    Timer { id: soon; interval: 700; running: true; onTriggered: lw.look() }
    Connections { target: Quickshell; function onScreensChanged() { soon.restart(); } }
    Variants {
        model: Quickshell.screens
        delegate: Component {
            Connections {
                required property var modelData
                target: modelData
                ignoreUnknownSignals: true
                function onWidthChanged() { soon.restart(); }
                function onHeightChanged() { soon.restart(); }
                function onXChanged() { soon.restart(); }
                function onYChanged() { soon.restart(); }
                function onDevicePixelRatioChanged() { soon.restart(); }
            }
        }
    }

    // ---- sound: a moment after the change, since sound goes from one to the other while a screen or a headset comes
    readonly property var sink: Pipewire.defaultAudioSink
    readonly property var source: Pipewire.defaultAudioSource
    property string sinkWas: "?"
    property string sourceWas: "?"
    // (a headset's own name can be somebody's: what it is instead)
    function named(n) { return !n ? "nothing" : /^bluez/.test(n.name || "") ? "a Bluetooth device" : (n.description || n.nickname || n.name || "one without a name"); }
    onSinkChanged: soundSoon.restart()
    onSourceChanged: soundSoon.restart()
    Timer {
        id: soundSoon; interval: 1500; running: true
        onTriggered: {
            const a = lw.named(lw.sink), b = lw.named(lw.source);
            if (a !== lw.sinkWas) HearthLog.say("sound goes to " + a, "", a === "nothing" ? "warn" : "");
            if (b !== lw.sourceWas) HearthLog.say("the microphone is " + b);
            lw.sinkWas = a; lw.sourceWas = b;
        }
    }

    // ---- network and Bluetooth, as the bar shows them
    readonly property string net: NetBtWatch.netKind === "" ? "no network" : ({ wifi: "Wi-Fi", ethernet: "a cable", mobile: "a phone network" }[NetBtWatch.netKind] || NetBtWatch.netKind)
    property string netWas: ""
    onNetChanged: netSoon.restart()
    Timer { id: netSoon; interval: 2000; running: true; onTriggered: if (lw.net !== lw.netWas) { lw.netWas = lw.net; HearthLog.say("the network: " + lw.net, "", NetBtWatch.netKind === "" ? "warn" : ""); } }
    readonly property string bt: !NetBtWatch.btPresent ? "isn't on this PC" : !NetBtWatch.btPowered ? "is off" : "is on, " + NetBtWatch.btConnected.length + " connected"
    property string btWas: ""
    onBtChanged: btSoon.restart()
    Timer { id: btSoon; interval: 2000; running: true; onTriggered: if (lw.bt !== lw.btWas) { lw.btWas = lw.bt; HearthLog.say("Bluetooth " + lw.bt); } }

    // ---- the desktop itself
    Connections {
        target: DeskState
        function onLockedChanged() { HearthLog.say(DeskState.locked ? "the screen is locked" : "the screen is unlocked"); }
        function onScreenOffChanged() { HearthLog.say(DeskState.screenOff ? "the screen goes dark: nothing was touched for a while" : "the screen is on again"); }
        function onGameFrontChanged() { HearthLog.say(DeskState.gameFront ? "a game is in front: " + (DeskState.gameApp || "one without a name") : "no game is in front any more"); }
    }
    Component.onCompleted: HearthLog.say("Mantel is up")
}
