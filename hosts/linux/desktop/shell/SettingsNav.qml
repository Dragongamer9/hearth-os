pragma Singleton

// Shared by Hearth Settings' pages: focus back to the page list (Left / Esc / B), and the controller
// helper (Pad.qml) for the Controller page. Apps (AppStore.qml, archived: docs/ARCHIVED.md) used the same pages and controls, so its
// own list registers here too: Left / Esc go back to the list of the window you're in.
import QtQuick
import Quickshell
import Quickshell.Io

Singleton {
    // ---- The Firehold preview's hidden switch (the owner's alone on 1.14; not in docs, release notes or the site).
    // How to unlock and test: Settings › System › About, tap or click the "Hearth OS <version>" line (or the Version
    // row, controller A) 7 times within 4 seconds. The 7th tap runs `hearth-your-desktop unlock`
    // ({"firehold": {"unlocked": true}} in ~/.config/nimbus/firehold.json, atomic with .bak), "Firehold unlocked" shows on
    // the page, and Settings › System › Your desktop shows "Firehold (preview)" (Off / Try once / Always) with "Hide
    // Firehold again" next to it (`relock`: Firehold off, the window manager from before back, hidden again). Until
    // then nimbus-session ignores any Firehold setting. Inside Firehold, Ctrl+Alt+Backspace goes back to KWin. Tests:
    // `quickshell ipc call settings tapversion` is one tap (firehold-test.sh taps 7 times).
    property int versionTaps: 0
    property string unlockNote: ""
    function tapVersion() {
        versionTaps += 1;
        tapWindow.restart();
        if (versionTaps >= 7) {
            versionTaps = 0;
            tapWindow.stop();
            unlockProc.running = true;
        }
    }
    property Timer tapWindow: Timer { interval: 4000; onTriggered: versionTaps = 0 }
    property Timer noteTimer: Timer { interval: 6000; onTriggered: unlockNote = "" }
    property Process unlockProc: Process {
        command: ["python3", decodeURIComponent(Qt.resolvedUrl("hearth-your-desktop").toString().replace(/^file:\/\//, "")), "unlock"]
        onExited: (code) => {
            unlockNote = code === 0 ? "Firehold unlocked · Settings › System › Your desktop" : "Couldn't unlock Firehold";
            noteTimer.restart();
            unlocked();
        }
    }
    signal unlocked()

    property var navTarget: null
    property string pageAnchor: ""    // a part of the page to open at ("appearance:bar": Settings › Appearance › Bar and dock)
    property real anchorAt: 0         // when it was asked for (a page loaded more than once in a moment still sees it)
    // Scroll the page that's open to Y (CI's pictures: "settings scroll 1400" pictures what's below the fold; -1 = the end)
    property real scrollTo: 0
    property real scrollAt: 0
    property var settingsApp: null    // Hearth Settings (SettingsApp.qml): a page can open another (openPage)
    property var ruleFor: null        // {wmclass, title}: Window rules opened for a window (its menu's "Special window settings…")
    function openPage(p) { if (settingsApp) settingsApp.open(p); }
    // (pageAnchor above: Settings opened at a part of a page, "keyboard:osk", "appearance:bar"; the page or its SetExpander goes there.)
    property var frame: null          // the frame, for Back (B / Esc): a subpage goes up to its category
    property var appsNav: null        // Apps' list (AppStore.qml)
    property var clipboard: null      // the clipboard history picker (Clipboard.qml), for Settings › Clipboard
    property var apps: null           // Apps (AppStore.qml): archived, always null now (Bazaar is the app store)
    property var debs: null           // the Install Package window (DebInstaller.qml), for Settings › Apps
    property var debNav: null         // its page while it's open: Left / Esc (B) there close it
    // Activities (feature/widgets: Widgets.qml sets these once Activities.qml has loaded, so a problem there never
    // takes the taskbars down). activityShows(window): is it on the activity you're on (null: show everything);
    // activityMoveItems(window): "Move to activity" menu items ([] when there's only one activity).
    property var activityShows: null
    property var activityMoveItems: null
    property bool debShown: false
    property var pad: null
    property var help: null
    // Open windows that want the controller to type arrow keys / Enter / Esc (read by Pad.qml).
    property bool appsShown: false    // Apps
    property bool clipShown: false    // the clipboard history picker (Super+V)
    // 1.14: Hearth Capture (Capture.qml) and the password prompt (PolkitPrompt.qml). captureShown: its Take / Recent
    // pages or the area picker (the controller types keys there; in the editor it's the pointer); captureOpen: any of
    // it is open or a picture is being taken; polkitShown: a password prompt is up. ShellHealth never refreshes then.
    property bool captureShown: false
    property bool captureOpen: false
    property bool polkitShown: false
    // Hearth 1.10's volume mixer (Mixer.qml) and snap layouts (SnapLayouts.qml, Super+Z): set while open, so the
    // controller types arrow keys / Enter / Esc there; the objects themselves for the bar and Settings › Sound.
    property var mixer: null
    property string menuEdit: ""       // the app "Edit app…" opened the menu editor at (Launcher's right-click)
    property string pttProblem: ""     // push to talk couldn't start (PushToTalk.qml), shown in Settings › Sound › Push to talk
    property bool mixerShown: false
    property var snap: null
    property bool snapShown: false
    property bool forceCloseShown: false   // ForceClose.qml's "Force close it?" (KWin): the controller types keys
    property var discord: null        // Discord (Discord.qml): the bar's Discord button toggles its small window
    // What Mantel asks or shows by itself comes one after another, never on top of each other and never over an open app: "How do you
    // want your desktop?" (FirstStart.qml), the tour (FirstTour.qml), "Pick your browser" (BrowserPick.qml), what's new (Welcome.qml). Each
    // waits for this, and for the ones before it.
    property bool firstStartDue: true       // not known yet, still to be answered, or on the screen (shell.qml)
    property bool tourDue: false            // still to be shown, or its window is on its way
    property bool browserPickShown: false
    property bool browserPickWaiting: false
    property bool welcomeShown: false
    readonly property bool windowsOpen: WinList.toplevels.values.some(t => !t.minimized)
    readonly property bool calm: !firstStartDue && !browserPickShown && !welcomeShown && !menuKeys && !windowsOpen
    property bool menuKeys: false           // a menu or window of Mantel's has the keys (Pad.qml's keysContext)
    property bool discordShown: false // its "Which Discord?" chooser is open
    property var winTools: null       // Device Manager, Run and the Super+X menu (WinTools.qml): the Start button's right-click
    property bool winxShown: false    // the Super+X menu is open
    // 1.14: the search bar (SearchBar.qml, Alt+Space): the controller types keys while it's open; Desktop.qml and Pad.qml open it.
    property var searchBar: null
    property bool searchBarShown: false
    // 1.14: desktop widgets and activities (Widgets.qml sets these; Quick Access and the desktop's menu use them, so
    // they never depend on Widgets.qml having loaded).
    property var widgets: null        // Widgets.qml: openGallery(screen), startArrange(screen), openActivities()
    property var blocks: null            // Blocks.qml (the Mantel overhaul: a room's desktop of blocks), when it loaded
    property var blockEditor: null       // BlockEditor.qml while it's open
    property var quickEditor: null       // quick settings while it's edited (QuickAccess.qml), with the same controller buttons
    readonly property var blockPad: blockEditor || quickEditor
    property var notifyPadY: null        // the notification sheet's Y (hand-5: reply to the picked card); true = used
    property var undoWalk: null         // a rule walked you into a room (Walk in and tell me): Undo in the bar walks you back
    // Rooms (docs/ROOMS.md), put here by Widgets.qml (Activities.qml) so nothing else depends on it loading: the room's
    // screen ("Picture goes to"), its night light, who can reach you, and walking in by itself (Pad.qml's controller).
    property string roomScreen: ""
    property bool roomNight: false
    property string roomReach: "all"
    // the room you're in's own notification sounds and what waited (Rooms, fully customizable; set by Widgets.qml)
    property string roomNotify: "on"        // "on" | "soft" | "off"
    property bool roomGamesQuiet: false
    property string roomWaited: "leave"     // "leave": what waited is shown when you leave | "centre": only in the centre
    property string roomWaitedLeft: "leave" // the room you just left's (NotifyHub reads it when the quiet ends)
    property var roomThrough: []           // the room's people and apps that come through with Family only (desk-05)
    property var roomAutoWalk: null
    property string roomsView: ""          // and on this view: overview | room | editor | rules | details (Rooms, fully customizable)
    property string roomsRow: ""           // and this row of a room's settings opened (CI's pictures)
    property string roomsAt: ""            // Settings › Hearth › Rooms opens on this room ("Change this room" in Where are you?)
    property string activityName: ""
    property string activityIcon: ""
    property bool activitiesMany: false
    property bool widgetsShown: false // desktop widgets: Add widgets, Arrange, a widget's settings, the activity switcher (Widgets.qml)
    // Firehold's Couch (Firehold.qml, a hidden preview; all false / null while it's locked): fireholdShown, a Couch
    // screen is in front and takes the controller's buttons as they are (hearth-pad's fhpad); fireholdCouch, the
    // Couch posture is on (Guide goes to it); fireholdPad(button, down), where those buttons go.
    property bool fireholdShown: false
    property bool fireholdCouch: false
    property var fireholdPad: null
    property bool fireholdCards: false // Firehold on labwc's notification cards draw the pop-ups (FireholdCards.qml): Mantel's own step aside
    property bool fireholdDesk: false  // Firehold's Desk bar and dock are up (FireholdDesk.qml): Mantel's own step aside
    function toNav() {
        if (debNav && debNav.Window.active) { debNav.back(); return; }
        const t = appsNav && appsNav.Window.active ? appsNav : navTarget;
        if (t) t.forceActiveFocus();
    }
    // B / Esc on a page: up one level (a subpage to its category's page, a category's page to the list).
    function back() {
        if (debNav && debNav.Window.active) { debNav.back(); return; }
        if (appsNav && appsNav.Window.active) { appsNav.forceActiveFocus(); return; }
        if (frame && frame.isActive && frame.isActive()) { frame.back(); return; }
        toNav();
    }
    function toast(t) { if (help) help.toast(t); }
    // 1.14, the new Settings: "pad" while the controller was used last (its look, B), "mouse" while the mouse,
    // touch or keyboard was (A). hearth-pad says when a controller button is pressed; the pointer moving counts only
    // when no controller button was pressed in the last 1.5 s (the controller's pointer mode moves it too).
    property string input: "mouse"
    property double padAt: 0
    function padUsed() { padAt = Date.now(); if (input !== "pad") input = "pad"; }
    function pointerUsed() { if (input !== "mouse" && Date.now() - padAt > 1500) input = "mouse"; }
}
