pragma Singleton

// The screen went and came back (a TV switched off and on, a cable pulled, a laptop taken off its dock). A window that
// has no screen of its own (the menu, notifications, the keyboard, the power menu…: the window manager picks where it
// goes) is thrown away by the window manager together with the screen it was on. Mantel still took it for shown, so
// showing it again did nothing: the menu key looked dead (Dec 26, 2026: the menu keeps an empty window for 20 seconds
// after it closes, so pressing the key again and again never helped).
//   visible: ScreenBack.here && shown
// lets go of such a window when a screen goes, and puts it back as it was once there's a screen. Windows with a
// `screen:` of their own (the bar, the dock, the wallpaper) are made anew by themselves. Reads only.
import QtQuick
import Quickshell

Singleton {
    id: sb
    property bool here: true
    property var had: sb.real()
    // Without any screen Qt has a stand-in, which has no name.
    function real() { return Quickshell.screens.filter(s => !!s && !!s.name); }
    Connections {
        target: Quickshell
        function onScreensChanged() {
            const now = sb.real();
            const went = sb.had.some(s => now.indexOf(s) < 0);
            sb.had = now;
            if (went || !now.length) sb.here = false;
            if (!sb.here) back.restart();
        }
    }
    // A moment later, when the window manager has the new screen ready; not before there is one.
    Timer { id: back; interval: 250; onTriggered: if (sb.real().length) sb.here = true }
}
