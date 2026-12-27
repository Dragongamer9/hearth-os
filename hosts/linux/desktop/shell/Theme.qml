pragma Singleton

// Mantel's palette. Settings › Appearance picks the look (Settings.look: "hearth" = warm, firelit darks with an
// ember accent; "steam" = Steam-style deep blue-slate, flat panels, square-ish corners, a bright blue accent),
// dark or light (Settings.mode) and the accent (Settings.accent: a colour, or "" for the look's own; with the
// Hearth look your profile's accent from ~/.local/share/nimbus/library.json is used then, as before).
// The colours come from ../theme/palettes.json (shared with theme/hearth-theme, which gives labwc's window
// decorations and Qt / GTK / KDE apps the same look); the Hearth dark values below are used until it's read.
import QtQuick
import Quickshell
import Quickshell.Io
import "subthemes.js" as SubThemes
import "rise.js" as RiseColors

Singleton {
    id: root
    property var palettes: ({})
    readonly property string look: palettes[Settings.look] ? Settings.look : "steam"
    // Mode "Sunset" (off unless you turn it on, Settings.sunset): light from Settings.sunsetLight to sunsetDark, dark
    // the rest of the day; Settings.mode itself is never changed (theme/hearth-theme works it out the same way).
    SystemClock { id: sunClock; precision: SystemClock.Minutes }
    function minutesOf(t, d) { const m = /^([01]?\d|2[0-3]):([0-5]\d)$/.exec(t || ""); return m ? parseInt(m[1]) * 60 + parseInt(m[2]) : d; }
    readonly property string sunsetMode: {
        if (!Settings.sunset) return "";
        const now = sunClock.date, m = now.getHours() * 60 + now.getMinutes();
        const a = minutesOf(Settings.sunsetLight, 420), b = minutesOf(Settings.sunsetDark, 1170);
        return (a <= b ? (m >= a && m < b) : (m >= a || m < b)) ? "light" : "dark";
    }
    // A sub theme can keep the shell dark while the apps are light (KDE's Breeze Twilight: "shell": "dark").
    readonly property bool shellDark: { if (lookDef.shell === "dark") return true; const l = lookDef.subThemes; for (let i = 0; l && i < l.length; i++) if (l[i].id === Settings.subTheme) return l[i].shell === "dark"; return false; }
    readonly property string mode: shellDark ? "dark" : sunsetMode !== "" ? sunsetMode : Settings.mode === "light" ? "light" : "dark"
    readonly property bool dark: mode === "dark"
    readonly property bool steam: look === "steam"
    readonly property var lookDef: palettes[look] || ({})
    // Sub themes (Settings.subTheme; subthemes.js, palettes.json "subThemes"): only the colours and the default
    // wallpaper. "" or one that isn't there (or a broken entry) = the look's own colours, as before.
    readonly property var subThemes: SubThemes.list(palettes, look)
    readonly property var subDef: SubThemes.find(palettes, look, Settings.subTheme)
    readonly property string subTheme: subDef ? subDef.id : ""
    readonly property bool subOwn: !subDef || subDef.own === true
    readonly property string subLabel: subDef ? subDef.label : "Default"
    // The new Hearth look and the Android style: from the wallpaper on show (Rise.qml), not from the file
    readonly property bool riseLook: Rise.on && Rise.ownColors
    onLookAccentChanged: Rise.lookAccent = riseLook ? "" : "" + accent
    onAccentChanged: Rise.lookAccent = riseLook ? "" : "" + accent
    Component.onCompleted: Rise.lookAccent = riseLook ? "" : "" + accent
    Binding { target: Rise; property: "sunsetLight"; value: root.mode === "light" }
    readonly property var p: riseLook ? RiseColors.palette(Rise.c, mode === "light") : SubThemes.palette(lookDef[mode] || ({}), palettes, look, Settings.subTheme, mode)
    readonly property var pDark: SubThemes.palette(lookDef.dark || ({}), palettes, look, Settings.subTheme, "dark")
    function c(k, d) { return p[k] || d; }
    // A colour as a CSS string, for Canvas drawing ("rgba(r,g,b,a)"; alpha from the colour unless given).
    function css(col, a) { return "rgba(" + Math.round(col.r * 255) + "," + Math.round(col.g * 255) + "," + Math.round(col.b * 255) + "," + (a === undefined ? col.a : a) + ")"; }

    readonly property color bg: c("bg", "#0f0b09")
    readonly property color bg2: c("bg2", "#17110e")
    readonly property color panel: c("panel", "#1c1512")
    readonly property color panel2: c("panel2", "#261d18")
    readonly property color panel3: c("panel3", "#33271f")
    readonly property color line: c("line", "#3b2e26")
    readonly property color text: c("text", "#f4ece3")
    readonly property color muted: c("muted", "#a69484")
    readonly property color danger: c("danger", "#ff5d5d")
    readonly property color ember: c("ember", "#ff8a3d")       // the look's own accent
    readonly property color flame: c("flame", "#ffd166")       // its second, brighter highlight
    readonly property color third: c("third", flame)           // a sub theme's third colour (Traffic Light), else flame
    property string profileAccent: ""
    readonly property bool validAccent: /^#[0-9a-fA-F]{6}$/.test(Settings.accent || "")
    // New installs (desktop.json made with "defaults": 2, from /etc/skel) start Steam-style with the Sky accent; everyone
    // else keeps the look's own. Only a default, filled in when read: the accent you see is never written for you.
    readonly property bool skyDefault: steam && subOwn && Settings.defaultsGen >= 2
    readonly property color lookAccent: skyDefault ? "#66c0f4" : ember
    readonly property string lookAccentName: !subOwn ? "From the sub theme, " + subLabel : skyDefault ? "Sky" : steam ? "Steam blue" : look === "hearth" && profileAccent ? "Your profile's" : "The look's own"
    // Rooms (docs/ROOMS.md): the room you're in gives the accent its colour, unless you picked "my own accent" in
    // Settings › Hearth › Rooms. A room with no colour of its own (Desk, until you pick one) leaves the accent as it was.
    // (roomColorSet is put here by Widgets.qml, like activityWall, so Theme never depends on Activities loading.)
    property string roomColorSet: ""
    readonly property string roomColor: Settings.roomAccent !== "own" && /^#[0-9a-fA-F]{6}$/.test(roomColorSet) ? roomColorSet : ""
    readonly property color ownAccent: validAccent ? Settings.accent : (look === "hearth" && subOwn && profileAccent) ? profileAccent : lookAccent
    readonly property color accent: roomColor !== "" ? roomColor : ownAccent
    // Text on an accent background: dark on light accents, white on dark ones. A sub theme's own accent uses its
    // own ink (chosen for 4.5:1).
    readonly property color accentInk: roomColor === "" && !subOwn && !validAccent && /^#[0-9a-fA-F]{6}$/.test(p.ink || "") ? p.ink
        : (accent.r * 0.2126 + accent.g * 0.7152 + accent.b * 0.0722) > 0.45 ? (pDark.ink || "#2a1206") : "#ffffff"
    // Frosted panels over the wallpaper (Steam-style: nearly solid, flat).
    // Settings › Appearance › Panel transparency: the look's own, or solid / frosted / clear for every look.
    readonly property real glassAlpha: Settings.panelGlass === "solid" ? 0.985 : Settings.panelGlass === "frosted" ? 0.9
        : Settings.panelGlass === "clear" ? 0.62 : (p.glass || 0.92)
    readonly property color glass: Qt.rgba(panel.r, panel.g, panel.b, glassAlpha)
    // A tile, switch or button inside a panel (approved boards docs/mockups/mantel-glass, "clear glass for small
    // controls"): in the Glass look it is clear glass (a wash of white with a light edge) so the panel's own glass
    // shows through; in every other look it is the look's own panel colours, exactly as before.
    readonly property bool glassy: frame === "frost"
    // ---- Layout and Glass are two choices (the owner, Dec 12, 2026, after Mantel 1.18.22: "the apple look should be a
    // layout, but glass should be able to be on the old look as well").
    // Layout: Settings › Personalization › Bar and dock › Layout "Liquid Glass" (Settings.barLayout "liquid"): the
    // Apple-style bar, menus and quick settings of the glass boards (docs/mockups/mantel-glass), from palettes.json
    // "_liquid". Every other layout is Mantel's classic one, as in 1.18.21; the Glass look no longer brings a bar.
    readonly property var liquidDef: palettes._liquid && typeof palettes._liquid === "object" ? palettes._liquid : ({})
    readonly property bool liquid: Settings.barLayout === "liquid"
    // Glass: the see-through material (GlassPane, the Blur setting) on any layout and any look, its own switch in
    // Settings › Personalization › Glass (Settings.glassMaterial "on" | "off"). Not chosen: the look's own (the Glass
    // look's frost) or, in the Liquid Glass layout, on. Only read here, never written for you.
    readonly property string lookFrame: ["plain", "chamfer", "neon", "wood", "frost"].indexOf(lookDef.frame) >= 0 ? lookDef.frame : "plain"
    readonly property bool glassOn: Settings.glassMaterial === "on" || (Settings.glassMaterial !== "off" && (lookFrame === "frost" || liquid))
    // Bar size (Settings › Personalization › Bar and dock › Bar size; the owner, Dec 12: "there needs to be a size
    // selection for the bar"): the main bar's height in pixels at 100 % (labwc scales it with the screen); 0 = Medium,
    // the layout's own size (1.18.21's bar). The icons, text, clock, orb and tray grow and shrink with it (Islands.qml k).
    readonly property int barSizeMin: 32
    readonly property int barSizeMax: 72
    // The date in the bar, as the desktop of a whole theme writes it; Mantel's own otherwise
    readonly property bool usDates: /^(en_US|C)/.test(Qt.locale().name)
    readonly property string barDate: Settings.theme === "windows11" ? (usDates ? "M/d/yyyy" : "dd/MM/yyyy") : Settings.theme === "plasma" ? (usDates ? "M/d/yy" : "dd/MM/yy")
        : Settings.theme === "macos" ? (usDates ? "ddd MMM d" : "ddd d MMM") : Settings.theme === "gnome" ? (usDates ? "MMM d" : "d MMM") : "ddd d MMM"
    readonly property var barSizes: [{ value: 40, label: "Small" }, { value: 0, label: "Medium" }, { value: 64, label: "Large" }]
    readonly property int barSize: Settings.barSize >= barSizeMin && Settings.barSize <= barSizeMax ? Settings.barSize : 0
    // Solid (board 8, "glass off"): the Glass look's shapes with no see-through at all: Panel transparency set to
    // Solid (Settings.panelGlass). Nothing is blurred or drawn behind; panels and tiles are the look's own colours.
    // Solid (board 8): Panel transparency's Solid, Reduce see-through, or Glass off on battery while on battery
    readonly property bool glassOff: glassy && (Settings.panelGlass === "solid" || Settings.reduceSeeThrough || (Settings.glassBattery && DeskState.onBattery))
    readonly property bool clearTiles: glassy && !glassOff
    // Liquid Glass on Firebox (the owner, Dec 12, 2026: "need the full see-through like liquid glass, so one app can see
    // the other app behind it"): Mantel's surfaces, its Settings window and Hearth's apps show the real windows behind
    // them, blurred by Firebox, under a tint as clear as Settings › Personalization › Glass › See through says (0
    // frosted, 100 clear). Never while the glass is solid (glassOff) or under stock labwc (the wallpaper-only glass).
    readonly property bool seeThrough: glassy && !glassOff && DeskState.firebox
    readonly property real seeAlpha: Math.max(0.35, Math.min(0.92, 0.9 - Settings.glassClear / 100 * 0.5))
    readonly property color tile: clearTiles ? Qt.rgba(1, 1, 1, dark ? 0.11 : 0.5) : panel2
    readonly property color tileOver: clearTiles ? Qt.rgba(1, 1, 1, dark ? 0.2 : 0.7) : panel3
    readonly property color tileEdge: clearTiles ? Qt.rgba(1, 1, 1, dark ? 0.24 : 0.85) : glassOff ? line : "transparent"
    // Ember glass (the one main action, and a switch that is on): the accent, still glassy, with a lit top edge.
    readonly property color emberFill: glassOff ? accent : Qt.rgba(accent.r, accent.g, accent.b, dark ? 0.92 : 0.96)
    readonly property color emberEdge: Qt.rgba(1, 1, 1, dark ? 0.55 : 0.85)

    // ---- Mantel 2026: how the look draws the bar, dock and islands (theme/palettes.json style tokens; docs/MANTEL.md).
    // Your own Settings › Appearance › Bar and dock choices win over the look's.
    readonly property var looks: Object.keys(palettes).filter(k => !k.startsWith("_") && palettes[k] && palettes[k].dark)
        .sort((a, b) => (palettes[a].order || 99) - (palettes[b].order || 99))
    readonly property string lookIslands: liquid ? "bar" : ["floating", "bar", "shelf"].indexOf(lookDef.islandStyle) >= 0 ? lookDef.islandStyle : (steam ? "bar" : "floating")
    readonly property string islandStyle: Settings.barStyle === "floating" || Settings.barStyle === "bar" ? Settings.barStyle : lookIslands
    readonly property bool thin: islandStyle === "bar" && lookDef.thin === true && Settings.barStyle !== "bar"
    readonly property string frame: glassOn ? "frost" : lookFrame === "frost" ? "plain" : lookFrame
    readonly property bool dockAutoHide: Settings.dockMode === "autohide" || (Settings.dockMode !== "shown" && Settings.dockMode !== "dodge" && lookDef.dockAutoHide === true)
    // "When a window touches it" (the overhaul, desk-09): the dock hides while a window fills the screen it's on
    readonly property bool dockDodge: Settings.dockMode === "dodge"
    readonly property bool deskClock: Settings.deskClock === "on" || (Settings.deskClock !== "off" && lookDef.deskClock === true)
    readonly property bool perfIsland: lookDef.perfIsland === true
    readonly property bool edgeGlow: lookDef.edgeGlow === true
    readonly property bool scanlines: lookDef.scanlines === true
    readonly property bool hints: lookDef.hints === true
    readonly property string lookLabel: lookDef.label || look

    // ---- Bar layout (Settings › Appearance › Bar and dock; docs/MANTEL.md). Nothing set = today's Mantel 2026:
    // the top bar and the floating dock. "One main bar" puts everything in one bar on the edge you pick; with the
    // floating app menu off, the app menu button and your apps move into the main bar and there's no dock.
    // A look may give the bar's layout as its default (theme/palettes.json "bar": {layout: "one", edge, dock: "off",
    // search, lift, own: the bar's own look as bar.json's "bar"}): Mantel refreshed's one floating bar at the bottom
    // (docs/mockups/mantel-glass, board 10). Only where you haven't chosen: your own Bar and dock settings always
    // win, and a look without "bar" is exactly as before.
    // The Liquid Glass layout brings its own bar the same way (palettes.json "_liquid".bar).
    // A whole theme (Settings.theme; palettes.json "_<theme>", "whole": true) brings its own bar whatever the colours are:
    // with "Colors and wallpaper" left out, your look keeps its colours and the bar is still the theme's.
    readonly property var wholeDef: { const w = Settings.theme ? palettes["_" + Settings.theme] : null; return w && w.whole === true && w.bar && typeof w.bar === "object" ? w.bar : null; }
    readonly property bool taskbarTheme: Settings.theme === "windows11"
    readonly property bool whole: wholeDef !== null      // a whole theme's desktop (Windows 11 style, Mac style, GNOME, KDE Plasma)
    readonly property var lookBar: liquid ? (liquidDef.bar && typeof liquidDef.bar === "object" ? liquidDef.bar : ({})) : wholeDef ? wholeDef
        : lookDef.bar && typeof lookDef.bar === "object" ? lookDef.bar : ({})
    readonly property bool oneBar: Settings.barLayout === "one" || liquid || (Settings.barLayout === "" && lookBar.layout === "one")
    readonly property string barEdge: oneBar ? (["bottom", "top", "left", "right"].indexOf(Settings.barEdge) >= 0 ? Settings.barEdge
        : ["bottom", "top", "left", "right"].indexOf(lookBar.edge) >= 0 ? lookBar.edge : "bottom") : "top"
    readonly property bool barVertical: barEdge === "left" || barEdge === "right"
    readonly property bool dockFloats: Settings.dockFloat !== "off" && Settings.dockFloat !== "none" && !(Settings.dockFloat === "" && lookBar.dock === "off")
    // a layout with no dock and no apps in the bar (GNOME-style: they're in the overview's dash)
    readonly property bool appsNowhere: Settings.dockFloat === "none"
    // Auto-hide hides the dock (as before) and, in One main bar or when the apps are in the bar, the main bar too.
    readonly property bool barAutoHide: dockAutoHide && (oneBar || !dockFloats)
    // The main bar's style: the look's (floating islands, one full-width bar); Console's big status row only sits over
    // its shelf of tiles, so a bar that holds the apps or isn't at the top is a full-width bar there.
    readonly property string mainStyle: islandStyle === "shelf" && (oneBar || !dockFloats) ? "bar" : islandStyle
    // When this changes, shell.qml builds the bar and the dock again (so nothing keeps space reserved on the old edge).
    readonly property string barKey: barEdge + "/" + (dockFloats ? "dock" : appsNowhere ? "none" : "nodock")

    // ---- App menu (Settings › Appearance › Bar and dock › App menu): Hearth (the centred launcher), Centred,
    // Tiles, Start screen or Classic. Not chosen: Hearth, except Start screen on a handheld that was installed with
    // a Hearth OS that has the five menus (/etc/nimbus/installed.json "appMenus", written by the installer). The
    // default is only worked out here, when read; it's never written, so existing devices keep the Hearth menu.
    readonly property var appMenus: ["hearth", "centred", "tiles", "start", "classic", "kickoff", "spot", "appgrid"]
    property bool handheld: false            // a handheld PC, by name (as hearth-link's device_kind)
    property bool installedWithMenus: false
    // A look may name its own menu (theme/palettes.json "bar": {menu}; Mantel refreshed, board 12: Centred); only a default.
    readonly property string lookMenu: appMenus.indexOf(lookBar.menu) >= 0 ? lookBar.menu : "hearth"
    readonly property string appMenuDefault: handheld && installedWithMenus ? "start" : lookMenu
    readonly property string appMenu: appMenus.indexOf(Settings.appMenu) >= 0 ? Settings.appMenu : appMenuDefault
    readonly property var handheldNames: ["jupiter", "galileo", "rog ally", "rc71l", "rc72l", "legion go", "83e1", "claw", "ayaneo", "onexplayer", "gpd win", "zotac gaming zone"]
    property string dmiProduct: ""
    function checkHandheld() {
        const k = Quickshell.env("HEARTH_LINK_KIND") || "";
        if (["handheld", "laptop", "desktop", "tablet", "tv"].indexOf(k) >= 0) { handheld = k === "handheld"; return; }
        const p = dmiProduct.toLowerCase();
        handheld = handheldNames.some(h => p.indexOf(h) >= 0);
    }
    Process {
        command: ["sh", "-c", "cat /sys/class/dmi/id/sys_vendor /sys/class/dmi/id/product_name /sys/class/dmi/id/board_name 2>/dev/null | tr '\\n' ' '"]
        running: true
        stdout: StdioCollector { onStreamFinished: { root.dmiProduct = text; root.checkHandheld(); } }
    }
    FileView {
        path: "/etc/nimbus/installed.json"
        blockLoading: true
        onLoaded: { try { root.installedWithMenus = (JSON.parse(text()).appMenus || 0) >= 1; } catch (e) { root.installedWithMenus = false; } }
    }
    // ---- Right-click menu (Settings › Personalization › Bar and dock › Right-click menu; PopMenu.qml, Hearth Files):
    // "today" (the 268 px menu, the default), "windows" (Windows 11 style), "compact" (Compact list) or "tiles" (Tiles
    // and groups). Not chosen = today's; only read here, never written for you.
    readonly property var menuStyles: ["today", "windows", "compact", "tiles"]
    readonly property string menuStyle: menuStyles.indexOf(Settings.menuStyle) >= 0 ? Settings.menuStyle : "today"
    // The wallpaper on show: yours, or the look's own ("" = Hearth's fireside). With Match sub theme on (the
    // default), the look's own is the sub theme's; a wallpaper you chose always wins (subthemes.js shownWallpaper).
    readonly property string ownWall: SubThemes.ownWallpaper(palettes, look, Settings.subTheme, Settings.wallMatch)
    // Activities (1.14): an activity with its own wallpaper shows it while you're on it ("" = the desktop's own). Set by
    // Widgets.qml (Activities.qml), so Theme never depends on it.
    property string activityWall: ""
    readonly property string wall: activityWall !== "" ? activityWall : Settings.wallpaper !== "" ? Settings.wallpaper : ownWall
    // A controller focus ring: crisp, in the accent.
    readonly property int focusWidth: 2

    // Slow, calm motion everywhere.
    readonly property int quick: 140
    readonly property int calm: 260
    // Liquid Glass's spring (the owner, Dec 12, 2026: "I want it to have animations like liquid glass"): damped, a
    // slight overshoot (about 4 %), settled by the end; the same curve as hearth_ui::motion::spring. Animate a
    // progress 0..1 linearly over `spring` ms and show springAt(progress). Reduce motion: no spring (fades only).
    readonly property int spring: 420
    readonly property bool still: Settings.reduceMotion
    // The same spring for a Behavior or any animation (Behavior on x { GlassSpring {} }): a two-part Bézier fitted to
    // springAt (within 1.2 %), for easing.type: Easing.BezierSpline. Its peak (1.038) is at 0.666 of the time.
    readonly property var springCurve: [0.1894, 0.1414, 0.2338, 1.0751, 0.666, 1.0384, 0.8844, 1.0183, 1.0, 1.0144, 1.0, 1.0]
    function springAt(t) {
        if (t <= 0) return 0;
        if (t >= 1) return 1;
        const z = 0.72, w = 6.8, wd = w * Math.sqrt(1 - z * z);
        return 1 - Math.exp(-z * w * t) * (Math.cos(wd * t) + (z * w / wd) * Math.sin(wd * t));
    }

    readonly property string font: Settings.fontFamily || lookDef.font || "sans-serif"   // a room's own font (desk-05) first
    readonly property int radius: r(14)
    // A corner radius in this look: Hearth's soft corners as they are, Steam-style ones capped at 2–4 px.
    function r(n) { const cap = lookDef.corner || 0; return cap > 0 ? Math.min(n, cap) : n; }

    FileView {
        // (Qt.resolvedUrl can't reach outside the shell's folder: Quickshell answers qrc:/qs-blackhole there.)
        path: Quickshell.shellDir + "/../theme/palettes.json"
        blockLoading: true
        onLoaded: { try { root.palettes = JSON.parse(text()); } catch (e) { console.warn("Theme: palettes.json: " + e); } }
    }

    // Apps and window decorations follow (theme/apply.sh runs theme/hearth-theme, which rewrites the Qt / GTK / KDE
    // colours and labwc's theme and asks labwc to reload). Once things settle, not on every step of a change.
    readonly property string key: look + "/" + subTheme + "/" + mode + "/" + accent + "/" + Settings.frameTint + "/" + Settings.appsFollow + "/" + Settings.terminalFollows + (shellDark ? "/" + Settings.mode : "") + (riseLook ? "/" + Rise.c.p + Rise.c.s + Rise.c.t : "")   // (1.14: the frames' tint and "Apps follow Hearth" too)
    property string appliedKey: ""
    onKeyChanged: if (Settings.loaded) applyTimer.restart()
    Timer {
        id: applyTimer
        interval: 600
        onTriggered: {
            // The first settle: labwc's autostart already ran it. Under KWin nothing has, and KWin's window frames
            // (Hearth's Aurorae theme) are written by it, so it runs now.
            if (root.appliedKey === "" && Quickshell.env("HEARTH_WM") !== "kwin") { root.appliedKey = root.key; return; }
            if (root.appliedKey === root.key) return;
            root.appliedKey = root.key;
            // The new Hearth look's and the Android style's colors come from the wallpaper: window frames and apps read them here
            // (hearth-theme, hearth_ui theme.rs), written whole and moved into place. State, not a setting.
            if (root.riseLook) {
                const o = {};
                o[root.look] = { dark: RiseColors.palette(Rise.darkColors, false), light: RiseColors.palette(Rise.lightColors, true) };
                Quickshell.execDetached(["sh", "-c", 'd="${XDG_STATE_HOME:-$HOME/.local/state}/nimbus"; mkdir -p "$d" && printf %s "$0" > "$d/rise-colors.json.new" && mv -f "$d/rise-colors.json.new" "$d/rise-colors.json"; exec sh "$1"', JSON.stringify(o), Quickshell.shellDir + "/../theme/apply.sh"]);
                return;
            }
            Quickshell.execDetached(["sh", Quickshell.shellDir + "/../theme/apply.sh"]);
        }
    }
    Connections {
        target: Settings
        function onLoadedChanged() { if (Settings.loaded) applyTimer.restart(); }
    }

    FileView {
        path: Quickshell.env("HOME") + "/.local/share/nimbus/library.json"
        watchChanges: true
        onFileChanged: reload()
        onLoaded: {
            try {
                const a = JSON.parse(text()).profile?.accent;
                if (/^#[0-9a-fA-F]{6}$/.test(a || "")) root.profileAccent = a;
            } catch (e) {}
        }
    }
}
