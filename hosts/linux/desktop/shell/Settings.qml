pragma Singleton

// Desktop Mode settings that are kept between sessions (~/.local/share/nimbus/desktop.json).
// Changed in Hearth Settings (SettingsApp.qml) and Quick Access.
import QtQuick
import Quickshell
import Quickshell.Io

Singleton {
    id: root
    property bool nightLight: false      // warm the screen from sunset to sunrise
    // Night light's details (Settings › Display, 1.14; wlsunset under labwc, KWin's Night Light under KWin)
    property int nightTemp: 3700         // how warm (K)
    property string nightMode: "times"   // "times" (from nightFrom to nightTo) | "location" (sunset to sunrise) | "always"
    property string nightFrom: "19:30"
    property string nightTo: "07:00"
    // "location" mode: sunset to sunrise at nightPlace (picked by name in Settings › Display; "" = none picked yet)
    property string nightPlace: ""
    property real nightLat: 0
    property real nightLon: 0
    property int nightFade: 30           // minutes the colours take to change
    property string wallpaper: ""        // a picture file; "" = the look's own (Hearth: the animated fireside, Steam-style: Slate Tide); "builtin:<name>" = one of images/wallpapers; "anim:lava" / "anim:aurora" = the other moving ones
    property bool reduceMotion: false    // still wallpaper, fewer animations
    property real pointerSpeed: 1.0      // controller pointer speed, 0.4 – 2
    property bool lockOnWake: false      // lock the screen when the device goes to sleep (Desktop Mode)
    property bool clock24: false         // taskbar clock: 24-hour ("14:05") instead of 12-hour ("2:05 PM"); Settings › Date & time
    // Keep what you copy for Super+V (hearth-clipboard); Settings › Clipboard and the popup's switch. A new install's
    // desktop.json (/etc/skel) says false, so history is off until you turn it on; a file without the key keeps what
    // it always had (on), so an update never turns it off (or on) by itself.
    property bool clipboardHistory: true
    property int screenOffMinutes: 10    // turn the screen off after this long without use (0 = never); Settings › Power
    property int sleepMinutes: 0         // go to sleep after this long without use (0 = never); Settings › Power
    property string look: "steam"        // Mantel's look: "hearth" (warm) or "steam" (Steam-style blue-slate); Settings › Appearance
    property string mode: "dark"         // "dark" or "light"
    property string accent: ""           // "#rrggbb", or "" for the look's own (Hearth: your profile's accent)
    property bool countMe: true          // Hearth OS's anonymous player count (hearth-counter reads it); Settings › About › Privacy
    // ---- Mantel 2026 (Settings › Appearance). New keys: a missing key is the default and is never written by itself;
    // "" always means "the look's own" (theme/palettes.json), so choosing a look never changes these.
    property string barStyle: ""         // "" (the look's own) | "floating" (islands) | "bar" (one full-width bar)
    property string dockMode: ""         // "" (the look's own) | "shown" | "autohide"
    property string deskClock: ""        // the desktop clock and weather: "" (the look's own) | "on" | "off"
    property string panelGlass: ""       // panel transparency: "" (the look's own) | "solid" | "frosted" | "clear"
    // Glass (board 4, Settings › Personalization › Look). Missing = the default, never written by itself.
    property int glassClear: 50          // how clear the glass is, 0 (frosted) – 100 (clear)
    property int glassBlur: 25           // how blurred what's behind is, 0 (clear) – 100 (frosted); Firebox gets it too
    property bool glassTint: false       // tint the glass with your accent
    property bool glassBattery: false    // turn glass off (Solid) while on battery
    // Glass, the see-through material, on any layout (Settings › Personalization › Glass; the owner, Dec 12: "glass should
    // be able to be on the old look as well"): "" (the look's own: on for the Glass look and the Liquid Glass layout) |
    // "on" | "off". Missing = "", never written by itself (except the once-only move below, with a copy kept).
    property string glassMaterial: ""
    // The main bar's size (Settings › Personalization › Bar and dock › Bar size): its height in px at 100 %, 32–72;
    // 0 = Medium (the layout's own, 1.18.21's bar). Missing = 0, never written by itself.
    property int barSize: 0
    property string windowAnimations: "normal"   // Accessibility › Motion › Window animations: off | fast | normal | slow (FireboxLink.qml)
    property string fireboxQuality: "auto"   // Settings › Hearth › Firebox › Blur quality: auto | full | light (FireboxLink.qml)
    property bool reduceSeeThrough: false   // Accessibility: no see-through at all, in every look (Solid surfaces)
    property bool sunset: false          // Mode "Sunset": light by day, dark by night on your times. OFF unless you turn it on
    property string sunsetLight: "07:00" // Sunset: light from
    property string sunsetDark: "19:30"  // Sunset: dark from
    property string roomAccent: ""       // Rooms: "" = the accent is each room's colour (a room with none keeps yours) | "own" = your accent everywhere
    property string accentFrom: ""       // "wallpaper": the accent was worked out from your wallpaper (once, when you picked it)
    property var wallSwatches: []        // the colours "From wallpaper" found (shown as swatches)
    // ---- Bar layout and app menus (Settings › Appearance › Bar and dock). Missing = the default, never written by
    // itself: "" is "Top bar + floating dock" / the bottom edge / the dock floating / the app menu's default.
    property string barLayout: ""        // "" or "split" (top bar + floating dock) | "one" (one main bar on barEdge) | "liquid" (Liquid Glass, Theme.liquid)
    property string barEdge: ""          // the one main bar's edge: "" (bottom) | "bottom" | "top" | "left" | "right"
    property string dockFloat: ""        // the floating dock (app menu button + apps): "" (on) | "on" | "off" (in the main bar)
    property string appMenu: ""          // "" (the default: Hearth; Start screen on a handheld installed with this) | "hearth" | "centred" | "tiles" | "start" | "classic" | "kickoff" | "spot" | "appgrid"
    // Settings › Hearth Link: your paired devices may see this device's status (Your devices). On is only the default
    // read when the key is missing (it only reaches devices paired with this one); never written by itself.
    property bool shareStatus: true
    // Settings › Personalization › Bar and dock › Right-click menu: "" (today's menu, the default; never written by
    // itself) | "today" | "windows" (Windows 11 style) | "compact" (Compact list) | "tiles" (Tiles and groups). Theme.menuStyle.
    property string menuStyle: ""
    property var menuTiles: ({})
    property var themeQuick: ({})           // each whole theme's own quick settings buttons, once you change them there: { "<theme>": [ids] }
    property var themeExtras: ({})          // GNOME's Extensions: { off: true, was: [the ones that were on] } (GnomeTools.qml)
    property var startMenu: ({})            // the taskbar theme's Start and GNOME's app grid: { folders: [{id, name, items}], pins: "" | "more", places: [...] } (start-pins.js)
    property var quickHidden: []         // Quick settings › Edit: the tiles you hid there (ids), only changed by you
    property bool roomsOff: false        // the Mantel overhaul: rooms replace the 1 2 3 4 desktops; true = "Turn rooms off" (one desktop, the desktops back)
    // ---- Sub themes (Settings › Personalisation; palettes.json "subThemes"). Missing = the default, never written by
    // itself: "" is the look's own colours (today's), so nobody's desktop changes until they pick one.
    property string subTheme: ""         // "" (the look's first: Firelight, Steam blue, Cyber…) | a sub theme's id
    property bool restoreApps: false     // reopen the apps that were open when you signed out (SessionRestore.qml; 1.14)
    // Game Mode on this PC (Settings › System › Startup; the owner, Nov 19): true = Off: the PC starts in Desktop Mode
    // and the Game Mode buttons are hidden (nimbus-session and nimbus-mode read the same key). Missing = On, never
    // written by itself.
    property bool gameModeOff: false
    // 1.14 (wave 3). Missing = the default, never written by itself.
    property bool kbdLights: false       // the keyboard's RGB lights follow the accent (KbdLights.qml, hearth-kbd-lights); Settings › Appearance
    property bool confirmLogout: false   // Log out asks first (LeaveConfirm.qml); Settings › Startup. Off: today's, logs out at once
    property string leaveDefault: ""     // what the power menu has picked when it opens: "" (Lock, today's) | "Sleep" | "Restart" | "Shut down" | "Log out" | "Game Mode"; Settings › Startup
    property bool netSpeed: false        // the network's speed next to its icon in the bar (Settings › Bar and dock; 1.14)
    property bool wallMatch: true        // Match sub theme: "" wallpaper shows the sub theme's. A wallpaper you chose always wins         // live tiles you resized or took off: {sizes: {id: "small"|"medium"|"wide"|"large"}, hidden: [id]}
    // ---- 1.14, more of KDE System Settings (docs/SETTINGS-MORE-1.14.md). Missing = the default, never written by itself.
    property bool dockScrollVolume: true // scrolling on an app's dock icon changes that app's volume (Sound › Apps' sound)
    property bool pttOn: false           // push to talk (Sound › Push to talk; Mantel on KWin)
    property string pttKey: "f13"        // hearth-ptt's key id
    property int screenOffBattery: -1    // on battery: turn the screen off after (minutes, 0 never); -1 = as plugged in
    property int sleepBattery: -1        // on battery: go to sleep after (minutes, 0 never); -1 = as plugged in
    property var wallScreens: ({})       // a picture per screen: {screen name: path}; a screen not in it shows `wallpaper`
    property var wallShow: ({})          // slideshow: {on, folder, minutes, shuffle}
    property var wallPotd: ({})          // picture of the day: {on, source: "bing"|"apod"|"wikimedia"}; off unless you turn it on
    property var wallPair: ({})          // a light and a dark wallpaper that follow the look: {on, light, dark}
    property bool terminalFollows: true  // Hearth Terminal takes the look's colors (theme/hearth-theme); off: its own
    property bool appsFollow: true       // Qt, KDE and GTK apps take Hearth's colours (theme/hearth-theme, theme/apply.sh)
    property int frameTint: 0            // window frames tinted with the accent, 0–100 % (hearth-theme)
    property string signinSplash: ""     // the splash after signing in: "" (none) | "flame" | "logo" | "plain"
    property var removable: ({})         // what happens when a drive is plugged in: {storage: "ask"|"open"|"nothing"}
    property bool usbNotify: true        // a notice when a new USB device is plugged in (Devices › USB devices)
    property bool firmwareNotify: true   // a notice when firmware updates are there (Firmware & device security)
    property bool welcomeAfterUpdates: true   // the Welcome screen once after each new version
    property bool oomNotice: true        // a notice with tips when memory ran out
    property bool btReceive: false       // receive files over Bluetooth, each asked about (Bluetooth › Receive files)
    property string btReceiveFolder: ""  // where received files go ("" = ~/Downloads)
    property bool btReceiveTrusted: false     // take files from trusted devices without asking
    property bool inkNotify: true        // a notice when ink or toner runs low (Printers › Ink & toner)
    // ---- Desktop layouts (hosts/hearth-layout; Settings › Personalization › Desktop layout). Only a layout writes these
    // (through hearth-layout, with Undo); never saved from here.
    property string layout: ""           // the layout in place: "" (none chosen), "hearth", "plasma", your own…
    property string gameModeAt: ""       // Game Mode in the main bar: "" (last) | "start" (first) | "before-status"
    property string windowButtons: ""    // labwc's titlebar text (hearth-system window-buttons puts it on)
    property string clockAt: ""          // the main bar's clock: "" (the look's own) | "end" | "end-one" (one line)
    property string dockStyle: ""        // the dock: "" (the look's own) | "floating" | "attached"
    // The overhaul's bar and dock editor (desk-09). Missing = the default, never written by itself.
    property string barScreens: ""       // "" (a bar on every screen) | "main" (the main screen only)
    property string barTv: ""            // the TV (a room's Picture goes to screen): "" its own bar | "big" bigger, for the couch | "none" no bar
    property int dockIconSize: 0         // the dock's icons, 0 = the look's own size, else 28–64 pixels
    property string dockSide: ""        // the Mac theme's dock: "" (the bottom) | left | right
    // The new Hearth look and the Android style (RiseBar.qml): missing = as drawn, never written by itself
    property int riseHeight: 0           // the bar's height on a 1080p screen, 56-110; 0 = 88
    property string riseOpens: ""        // what opens the dashboard: "" pointing at the clock | "press" | "key" (Super+D only)
    property string riseMix: ""          // how the colors are mixed (rise.js MIXES): "" as drawn
    property int riseRound: -1           // how round everything is, 0-100; -1 as drawn
    property string riseCorners: ""      // the bar: "" floating | "hug" | "flat"
    property var riseBarHas: []          // what's in the bar (rise.js PARTS); [] as drawn
    property bool lockStayOn: false      // the lock screen keeps a dim clock on instead of turning the screen off (plugged in only)
    property var swellOff: []            // what you turned off making the bar swell (rise.js SWELLS)
    property bool dockGrow: false        // icons grow under the pointer
    property string statusPill: ""       // the status icons in a pill in a full-width bar: "" | "on"
    // a room's own look (desk-05): Font and text, Sounds. Missing = the look's own font, sounds.json's set
    property string fontFamily: ""       // "" (the look's own) | a font family Mantel draws its text in
    property string soundSet: ""         // "" (Sound's own choice) | "hearth" | "soft" | "glass" | "freedesktop" | "off"
    property string iconSet: ""          // a whole theme's own app icons (theme-icons.js): "" | windows11 | macos | gnome | plasma
    // the Windows 11, Mac and KDE themes' own pages in Hearth Settings (docs/mockups/whole-themes): missing = as drawn
    property bool taskBadges: true       // counts and progress on the apps in the bar and the dock
    property bool taskGroup: true        // an app's windows share one button; off: a button for each
    property int dockGrowBy: 60          // how much the Mac theme's icons swell under the pointer (dockGrow switches it), 5-100
    property bool dockDots: true         // a dot under the open apps in the dock
    property bool dockRecents: true      // the Mac theme's dock: the last apps you opened that aren't kept in it
    property string minimizeWith: ""     // "" the theme's own | "pour" into the dock | "shrink"
    property var hotCorners: ({})        // tl tr bl br: "windows" | "note" | "desktop" | "lock" | "menu" ("" or missing: nothing)
    property string appSet: ""           // how every Hearth app draws its window (hearth_ui theme::os; Firebox rounds them: FireboxLink.qml): the same names
    property string lockSet: ""          // a whole theme's own lock screen (lock-screens/<it>.json), unless you made your own: the same names
    property string keySet: ""           // a whole theme's own shortcuts (hearth-system rc_with_theme_keys): the same names
    // A layout's keys go back to their default when the file doesn't have them (a layout put in place, or Undo), so the
    // desktop follows the file; every other key keeps what it had (the file is never written from this).
    readonly property var layoutKeys: ["barLayout", "barEdge", "dockFloat", "dockMode", "appMenu", "menuStyle", "barStyle", "layout", "gameModeAt", "windowButtons", "clockAt", "dockStyle", "statusPill"]
    // Whole themes (hosts/hearth-layout theme.rs; Settings › Themes). `theme` is only read here: hearth-layout writes it
    // with a theme's settings in one go. When it changes, a theme's keys the file doesn't have go back to their default.
    property string theme: ""
    readonly property var themeKeys: ["dockGrow", "dockIconSize", "deskClock", "fontFamily", "soundSet", "iconSet", "appSet", "keySet", "lockSet", "look", "mode", "accent", "accentFrom", "subTheme", "wallpaper", "glassMaterial", "frameTint"]
    property bool loaded: false
    // Which defaults this file was made with (its "defaults" key, read only, never written by Hearth): 2 = made for a new
    // install (/etc/skel), whose Steam-style look gets the Sky accent by default (Theme.qml); files without it keep the
    // defaults they always had.
    property int defaultsGen: 1

    readonly property var keys: ["nightLight", "wallpaper", "reduceMotion", "pointerSpeed", "lockOnWake", "clock24", "clipboardHistory",
        "screenOffMinutes", "sleepMinutes", "look", "mode", "accent", "countMe"]
        .concat(["barStyle", "dockMode", "deskClock", "panelGlass", "sunset", "sunsetLight", "sunsetDark", "accentFrom", "wallSwatches"])
        .concat(["barLayout", "barEdge", "dockFloat", "appMenu", "menuTiles", "startMenu", "themeQuick", "themeExtras"])
        .concat(["shareStatus"])
        .concat(["menuStyle"])
        .concat(["barScreens", "barTv", "dockIconSize", "dockGrow", "dockSide", "riseHeight", "riseOpens", "swellOff", "lockStayOn", "riseMix", "riseRound", "riseCorners", "riseBarHas"])
        .concat(["subTheme", "wallMatch"])
        .concat(["nightTemp", "nightMode", "nightFrom", "nightTo"])
        .concat(["nightPlace", "nightLat", "nightLon", "nightFade"])
        .concat(["restoreApps"])
        .concat(["gameModeOff"])
        .concat(["roomAccent", "quickHidden", "roomsOff"])
        .concat(["fontFamily", "soundSet", "iconSet", "appSet", "keySet", "lockSet"])
        .concat(["kbdLights", "confirmLogout", "leaveDefault"])
        .concat(["dockScrollVolume", "pttOn", "pttKey", "screenOffBattery", "sleepBattery", "wallScreens", "wallShow", "frameTint",
                 "signinSplash", "removable", "usbNotify", "firmwareNotify", "welcomeAfterUpdates", "oomNotice"])
        .concat(["wallPotd", "wallPair", "appsFollow"])
        .concat(["terminalFollows"])
        .concat(["taskBadges", "taskGroup", "dockGrowBy", "dockDots", "dockRecents", "minimizeWith", "hotCorners"])
        .concat(["btReceive", "btReceiveFolder", "btReceiveTrusted", "inkNotify"])
        .concat(["netSpeed"])
        .concat(["layout", "gameModeAt", "windowButtons", "clockAt", "dockStyle", "statusPill"])
        .concat(["glassClear", "glassBlur", "glassTint", "glassBattery", "reduceSeeThrough"])
        .concat(["fireboxQuality", "windowAnimations"])
        .concat(["glassMaterial", "barSize"])
    onNightLightChanged: save("nightLight")
    onNightTempChanged: save("nightTemp")
    onNightModeChanged: save("nightMode")
    onNightFromChanged: save("nightFrom")
    onNightToChanged: save("nightTo")
    onNightPlaceChanged: save("nightPlace")
    onNightLatChanged: save("nightLat")
    onNightLonChanged: save("nightLon")
    onNightFadeChanged: save("nightFade")
    onWallpaperChanged: save("wallpaper")
    onReduceMotionChanged: save("reduceMotion")
    onPointerSpeedChanged: save("pointerSpeed")
    onLockOnWakeChanged: save("lockOnWake")
    onClock24Changed: save("clock24")
    onClipboardHistoryChanged: save("clipboardHistory")
    onScreenOffMinutesChanged: save("screenOffMinutes")
    onSleepMinutesChanged: save("sleepMinutes")
    onLookChanged: save("look")
    onModeChanged: save("mode")
    onAccentChanged: save("accent")
    onCountMeChanged: save("countMe")
    onBarStyleChanged: save("barStyle")
    onDockModeChanged: save("dockMode")
    onBarScreensChanged: save("barScreens")
    onBarTvChanged: save("barTv")
    onFontFamilyChanged: save("fontFamily")
    onSoundSetChanged: save("soundSet")
    onIconSetChanged: { save("iconSet"); if (loaded) pointerOn.restart(); }
    // another theme's pointer and icons, for every app, then the desktop's own pointer (hearth-lookset, hearth-system)
    Timer { id: pointerOn; interval: 900; onTriggered: { const d = decodeURIComponent(Qt.resolvedUrl(".").toString().replace(/^file:\/\//, "")); Quickshell.execDetached(["sh", "-c", 'python3 "$1/hearth-lookset" theme >/dev/null 2>&1; exec python3 "$1/hearth-system" window-buttons', "sh", d]); } }
    onAppSetChanged: save("appSet")
    onLockSetChanged: save("lockSet")
    onKeySetChanged: { save("keySet"); if (loaded) keysOn.restart(); }
    // another theme's shortcuts: Desktop Mode's keys made again and read (only when they change)
    Timer { id: keysOn; interval: 700; onTriggered: Quickshell.execDetached(["python3", decodeURIComponent(Qt.resolvedUrl("hearth-system").toString().replace(/^file:\/\//, "")), "window-buttons"]) }
    onDockIconSizeChanged: save("dockIconSize")
    onDockGrowChanged: save("dockGrow")
    onDockSideChanged: save("dockSide")
    onRiseHeightChanged: save("riseHeight")
    onRiseOpensChanged: save("riseOpens")
    onSwellOffChanged: save("swellOff")
    onLockStayOnChanged: save("lockStayOn")
    onRiseMixChanged: save("riseMix")
    onRiseRoundChanged: save("riseRound")
    onRiseCornersChanged: save("riseCorners")
    onRiseBarHasChanged: save("riseBarHas")
    onDeskClockChanged: save("deskClock")
    onPanelGlassChanged: save("panelGlass")
    onGlassClearChanged: save("glassClear")
    onGlassBlurChanged: save("glassBlur")
    onGlassTintChanged: save("glassTint")
    onFireboxQualityChanged: save("fireboxQuality")
    onWindowAnimationsChanged: save("windowAnimations")
    onGlassBatteryChanged: save("glassBattery")
    onReduceSeeThroughChanged: save("reduceSeeThrough")
    onGlassMaterialChanged: save("glassMaterial")
    onBarSizeChanged: save("barSize")
    onSunsetChanged: save("sunset")
    onSunsetLightChanged: save("sunsetLight")
    onSunsetDarkChanged: save("sunsetDark")
    onAccentFromChanged: save("accentFrom")
    onRoomAccentChanged: save("roomAccent")
    onWallSwatchesChanged: save("wallSwatches")
    onBarLayoutChanged: save("barLayout")
    onBarEdgeChanged: save("barEdge")
    onDockFloatChanged: save("dockFloat")
    onAppMenuChanged: save("appMenu")
    onMenuTilesChanged: save("menuTiles")
    onStartMenuChanged: save("startMenu")
    onThemeQuickChanged: save("themeQuick")
    onThemeExtrasChanged: save("themeExtras")
    onQuickHiddenChanged: save("quickHidden")
    onRoomsOffChanged: save("roomsOff")
    onShareStatusChanged: save("shareStatus")
    onMenuStyleChanged: save("menuStyle")
    onSubThemeChanged: save("subTheme")
    onWallMatchChanged: save("wallMatch")
    onRestoreAppsChanged: save("restoreApps")
    onGameModeOffChanged: save("gameModeOff")
    onKbdLightsChanged: save("kbdLights")
    onConfirmLogoutChanged: save("confirmLogout")
    onLeaveDefaultChanged: save("leaveDefault")
    onDockScrollVolumeChanged: save("dockScrollVolume")
    onPttOnChanged: save("pttOn")
    onPttKeyChanged: save("pttKey")
    onScreenOffBatteryChanged: save("screenOffBattery")
    onSleepBatteryChanged: save("sleepBattery")
    onWallScreensChanged: save("wallScreens")
    onWallShowChanged: save("wallShow")
    onFrameTintChanged: save("frameTint")
    onWallPotdChanged: save("wallPotd")
    onWallPairChanged: save("wallPair")
    onAppsFollowChanged: save("appsFollow")
    onTerminalFollowsChanged: save("terminalFollows")
    onTaskBadgesChanged: save("taskBadges")
    onTaskGroupChanged: save("taskGroup")
    onDockGrowByChanged: save("dockGrowBy")
    onDockDotsChanged: save("dockDots")
    onDockRecentsChanged: save("dockRecents")
    onMinimizeWithChanged: save("minimizeWith")
    onHotCornersChanged: save("hotCorners")
    onSigninSplashChanged: save("signinSplash")
    onRemovableChanged: save("removable")
    onUsbNotifyChanged: save("usbNotify")
    onFirmwareNotifyChanged: save("firmwareNotify")
    onWelcomeAfterUpdatesChanged: save("welcomeAfterUpdates")
    onOomNoticeChanged: save("oomNotice")
    onBtReceiveChanged: save("btReceive")
    onBtReceiveFolderChanged: save("btReceiveFolder")
    onBtReceiveTrustedChanged: save("btReceiveTrusted")
    onInkNotifyChanged: save("inkNotify")
    onNetSpeedChanged: save("netSpeed")
    // Settings must always be remembered and never change by themselves (docs/SETTINGS-PERSISTENCE.md): only the
    // key you changed is merged into the latest file (hearth-wallpaper and Hearth's Game Mode write it too), and
    // values read from the file are never written back. A file that can't be read is put back from its .bak; until
    // then nothing here writes the defaults over it.
    property bool applying: false
    // ---- each room's own look (the Mantel overhaul, desk-05; activities.js LOOK_GROUPS). roomOver: the room you're
    // in's own values ({key: value}); while it's set those keys show the room's value, and a change to one is saved into
    // the room (roomLookSave, set by Widgets.qml), never into desktop.json. globals: the room-wide values they stand in
    // for, put back when you walk out. Walking between rooms writes nothing.
    property var roomOver: ({})
    property var globals: ({})
    property bool roomApplying: false
    property var roomLookSave: null
    function applyRoom(over) {
        const o = over || {};
        roomApplying = true;
        const g = Object.assign({}, globals);
        for (const k in g) if (o[k] === undefined) { if (root[k] !== undefined) root[k] = g[k]; delete g[k]; }
        for (const k in o) {
            if (root[k] === undefined || typeof o[k] !== typeof root[k]) continue;
            if (g[k] === undefined) g[k] = root[k];
            root[k] = o[k];
        }
        globals = g;
        roomOver = o;
        roomApplying = false;
    }
    function save(k) {
        if (!loaded || applying || roomApplying) return;
        if (roomOver[k] !== undefined && roomLookSave) { const r = Object.assign({}, roomOver); r[k] = root[k]; roomOver = r; roomLookSave(k, root[k]); return; }
        const o = {};
        o[k] = root[k];
        // Rooms, fully customizable (board 1's card): changed while you're in a room that doesn't have it as its own,
        // it's saved for every room as always, and Hearth asks once: Just in Couch (it moves into the room and every
        // room gets the old value back) or In every room. Nothing changes unless you answer.
        const before = saved[k] !== undefined ? saved[k] : first[k];
        if (roomAskHook && JSON.stringify(before) !== JSON.stringify(root[k])) {
            const a = roomAskHook(k);
            if (a) { roomAsk = Object.assign({ before: before, value: root[k] }, a); if (a.auto && roomAskAuto) { roomAskAuto(); return; } }
        }
        const sv = Object.assign({}, saved); sv[k] = root[k]; saved = sv;
        writer.merge(o);
    }
    // ---- the one-time ask (RoomQuestion.qml answers through Widgets.qml)
    property var roomAskHook: null       // (key) => null or { room, key, group, row } (activities.js askFor)
    property var roomAsk: null           // the question shown now
    property var roomAskAuto: null       // "Don't ask again" with Just in <room>: answered at once (Widgets.qml)
    property var saved: ({})             // what desktop.json has (what every room has), as read or saved
    property var first: ({})             // the built-in values, before the file was read
    Component.onCompleted: { const f = {}; for (const k of keys) f[k] = root[k]; first = f; }
    // "Just in <room>": every room gets K's value from before back (the room keeps the new one as its own)
    function everyRoomBack(k, v) {
        const g = Object.assign({}, globals); g[k] = v; globals = g;
        const sv = Object.assign({}, saved); sv[k] = v; saved = sv;
        const o = {}; o[k] = v; writer.merge(o);
    }
    // the values of the keys K's group has, as every room had them before the change
    function groupBefore(keysOfGroup, k, before) {
        const o = {};
        for (const x of keysOfGroup) if (root[x] !== undefined) o[x] = x === k ? before : (globals[x] !== undefined ? globals[x] : root[x]);
        return o;
    }
    SettingsWriter { id: writer; path: file.path; history: true }

    // Once (Mantel 1.18.23): the Glass look was both the Apple-style bar and the glass. They're two choices now
    // (Theme.liquid, Theme.glassOn). Someone on the Glass look keeps the glass, now as its own switch, and gets the
    // classic bar back (barLayout is left as it is: "" is the classic layout again). Nothing else changes, for anyone.
    // The file as it was is kept first as desktop.json.pre-glass-split.bak (never overwritten), then only the two
    // keys are merged in; the change shows in Settings › Home › Changed lately with Undo.
    function needsGlassSplit(o) {
        return !!o && o.look === "glass" && o.glassMaterial === undefined && o.glassSplit === undefined;
    }
    function splitGlass(o) {
        if (!needsGlassSplit(o) || splitKeep.running || splitDone) return;
        splitDone = true;
        splitKeep.running = true;
    }
    property bool splitDone: false
    Process {
        id: splitKeep
        command: ["sh", "-c", "[ -e \"$1.pre-glass-split.bak\" ] || cp -p \"$1\" \"$1.pre-glass-split.bak\"", "sh", file.path]
        onExited: code => {
            if (code !== 0) { console.warn("settings: couldn't keep a copy of desktop.json before moving Glass to its own switch; left as it was"); return; }
            console.info("settings: Glass is its own switch now; your Glass look keeps its glass (desktop.json.pre-glass-split.bak kept)");
            writer.merge({ glassMaterial: "on", glassSplit: 1 });
        }
    }

    FileView {
        id: file
        path: Quickshell.env("HOME") + "/.local/share/nimbus/desktop.json"
        // hearth-wallpaper (the file manager's "Set as Hearth wallpaper") changes this file too
        watchChanges: true
        onFileChanged: reload()
        onLoaded: {
            let o = null;
            try { o = JSON.parse(text()); } catch (e) { o = null; }
            if (!o || typeof o !== "object") {
                // Damaged (a power cut on an older version): put back from desktop.json.bak; the watcher then
                // loads it. Saves stay merges of the one key changed, so the defaults never replace the file.
                console.warn("settings: desktop.json couldn't be read; restoring the last good copy");
                writer.repair();
                root.loaded = true;
                return;
            }
            root.applying = true;
            root.defaultsGen = typeof o.defaults === "number" ? o.defaults : 1;
            if (root.loaded) for (const k of root.layoutKeys) if (o[k] === undefined && root[k] !== "" && !writer.owns(k)) root[k] = "";
            const th = typeof o.theme === "string" ? o.theme : "";
            if (root.loaded && th !== root.theme) {
                const own = Object.assign({}, root.globals);
                for (const k of root.themeKeys) if (o[k] === undefined && !writer.owns(k)) { if (root.roomOver[k] !== undefined) own[k] = root.first[k]; else root[k] = root.first[k]; }
                root.globals = own;
            }
            root.theme = th;
            // (a key the room you're in has its own value for keeps the room's; the file's is the room-wide one)
            const g = Object.assign({}, root.globals);
            for (const k of root.keys) if (o[k] !== undefined && typeof o[k] === typeof root[k] && Array.isArray(o[k]) === Array.isArray(root[k]) && !writer.owns(k)) {
                if (root.roomOver[k] !== undefined) g[k] = o[k]; else root[k] = o[k];
            }
            root.globals = g;
            const sv = {};
            for (const k of root.keys) if (o[k] !== undefined) sv[k] = o[k];
            root.saved = sv;
            root.applying = false;
            root.loaded = true;
            root.splitGlass(o);
        }
        onLoadFailed: root.loaded = true
    }
}
