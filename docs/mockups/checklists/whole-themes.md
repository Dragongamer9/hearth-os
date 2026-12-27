# Whole themes (approved Dec 25, 2026)

The owner, Dec 25, 10:12 PM: "instead of layouts we have why not have them entire and I mean entire themes. So when switching to
say Mac OS look everything switch and acts like that, same for windows 11 look and all the other Linux looks. Almost a 1 to 1
look"; 10:14 PM: "Like as close to a 1 to 1 as we can get :)"; 10:19 PM: "Include that android style I found"; 10:21 PM, asked
whether the pictures look right and whether to build in this order (the Themes page and safe switching, the new Hearth look,
Windows 11 style, the rest): "Looks good"; 10:23 PM: "Also needs the customization of every Desktop environment as well so when you
pick that theme it looks and act like that DE, even editing the look ect".

The icons, logos and wallpapers of the Windows 11 and Mac styles are Hearth's own, never copies of Microsoft's or Apple's. The GNOME,
KDE and Android styles may use the real open-source themes, icons and code, with their credit and license. Everything ships as
Mantel and app updates in the Hearth Store.

Mockups: whole-themes/themes-1-pick.webp, whole-themes/themes-2-keep.webp, whole-themes/windows11-1-desktop.webp, whole-themes/windows11-2-settings.webp, whole-themes/mac-1-desktop.webp, whole-themes/mac-2-settings.webp, whole-themes/gnome-1-overview.webp, whole-themes/gnome-2-settings.webp, whole-themes/kde-1-desktop.webp, whole-themes/kde-2-settings.webp, whole-themes/windows11-3-yours.webp, whole-themes/mac-3-yours.webp, whole-themes/gnome-3-yours.webp, whole-themes/kde-3-yours.webp, whole-themes/android-1-yours.webp
Release: later

## 1. Themes (themes-1-pick)
- [x] The themes with their pictures, names and what they're like — hosts/linux/desktop/shell/SetThemes.qml: "images/themes/"
- [x] In use on the current one, Picked with a ring on the chosen one — hosts/linux/desktop/shell/SetThemes.qml: "\"In use\" : \"Picked\""
- [x] Find a theme — hosts/linux/desktop/shell/SetThemes.qml: "Find a theme"
- [x] Make your own — hosts/linux/desktop/shell/SetThemes.qml: "Make your own"
- [x] What switches: seven parts, each with its switch — hosts/linux/desktop/shell/SetThemes.qml: "What switches"
- [x] Switch to this theme, and the words under it — hosts/linux/desktop/shell/SetThemes.qml: "Switch to this theme"
- [ ] More in the Hearth Store: Hyprland, Niri, Cinnamon, COSMIC, elementary, Sway, early 2000s PC, late 2000s glass, each a theme you can get
- [x] The same page in the Hearth Settings app — hosts/hearth-ui/apps/settings/src/cats/pers/themes.rs: "What switches"
- [x] Android style among the themes — hosts/hearth-layout/themes/android.json: "Android style"

## 2. Keep this theme? (themes-2-keep)
- [x] The question at the bottom with its countdown ring — hosts/linux/desktop/shell/ThemeQuestion.qml: "Keep this theme?"
- [x] Go back and Keep it — hosts/linux/desktop/shell/ThemeQuestion.qml: "text: \"Keep it\""
- [x] Nobody answers: it goes back by itself — hosts/linux/desktop/shell/Themes.qml: "if (root.countdown === 0) root.goBack()"
- [x] A crash or restart while trying: it goes back when Mantel starts — hosts/linux/desktop/shell/Themes.qml: "run([\"settle\", \"--start\"])"
- [x] Each theme comes back as you left it — hosts/hearth-layout/src/theme.rs: "keeping_one_and_coming_back_puts_everything_where_it_was"

## 3. Hearth: the new look (hearth-workspace 2026-12-25-mantel-rise, Hearth1-10)
- [x] Its own checklist, from the ten Hearth boards, before it's built — docs/mockups/checklists/mantel-rise.md: "The new Hearth look"

## 4. Windows 11 style (windows11-1-desktop, windows11-2-settings)
- [x] Centered taskbar: Start, the Search pill, app icons with their lines, weather at the left end, the tray group, clock on two lines, bell — hosts/linux/desktop/shell/LayoutBlock.qml: "at the taskbar's left end"
- [x] Start menu: search, Pinned in six columns with All, you and Power at the foot — hosts/linux/desktop/shell/MenuCentred.qml: "readonly property bool win: Theme.taskbarTheme"
- [x] Start menu: Recommended with More — hosts/linux/desktop/shell/MenuCentred.qml: "\"‹ Back\" : \"More ›\""
- [ ] Files: tabs, address bar with back, forward, up and refresh, the command bar, the sidebar, details columns, the status bar
- [ ] Settings: you at the top, Find a setting, the category list with its accent mark, cards
- [x] Snap choices over the maximize button — hosts/firebox/src/input/snap-hover.c: "hearth-mantel-ipc call snap restOpen"
- [x] Quick settings: six tiles, brightness, volume, battery, pen and gear, with the music card over it — hosts/linux/desktop/shell/QuickThemed.qml: "component WinTile"
- [ ] Window buttons on the right, square, full height
- [x] Its shortcuts (Start+E, Start+D, Start+arrows, Alt+Tab…) — hosts/linux/desktop/shell/hearth-system: "THEME_KEYS = {"
- [ ] Its icon set, font, pointer, sounds and animations, drawn by Hearth
- [x] Its lock screen — hosts/linux/desktop/shell/LockBlocks.qml: "themeSets: [\"windows11\""

## 5. Mac style (mac-1-desktop, mac-2-settings)
- [x] Menu bar: the flame, the app in front with its menus, status icons, date and time — hosts/linux/desktop/shell/mac-menus.js: "Keyboard shortcuts"
- [x] Dock: icons that grow under the pointer, the name over it, dots for open apps, a line, Downloads and the trash — hosts/linux/desktop/shell/Dock.qml: "function swell(slot, x)"
- [ ] Files: the buttons in the sidebar, favorites, places and tags, columns with a preview, the path at the foot
- [x] Control panel: the Wi-Fi, Bluetooth and Hearth Link card, Focus, Night light, Display, Sound, music — hosts/linux/desktop/shell/QuickThemed.qml: "component MacRow"
- [ ] Settings: search, you, the colored icon list, grouped rows
- [ ] Search in the middle of the screen: the top hit, files, what's on your other PCs (built; still to come: your other PCs' files)
- [ ] Window buttons on the left, round
- [x] Its shortcuts — hosts/linux/desktop/shell/hearth-system: "THEME_KEYS = {"
- [ ] Its icon set, font, pointer, sounds and animations (minimize pours into the dock), drawn by Hearth
- [x] Its lock screen — hosts/linux/desktop/shell/LockBlocks.qml: "themeSets: [\"windows11\""

## 6. GNOME (gnome-1-overview, gnome-2-settings)
- [x] Black top bar: the desktops pill, date and time in the middle, the status pill — hosts/linux/desktop/theme/palettes.json: "\"fill\": \"#000000\""
- [x] Overview: Type to search, the desktop shrunk with each window and its app's icon, the desktops at the sides, the dash with the app grid button — hosts/linux/desktop/shell/Overview.qml: "readonly property bool gnome: Settings.theme === \"gnome\""
- [ ] Files and every app with header bars: only a round close button
- [ ] Settings: the sidebar, Appearance with Default and Dark, accent colors, backgrounds
- [x] Quick settings: battery, the four round buttons, volume, brightness, six pills with their arrows — hosts/linux/desktop/shell/QuickThemed.qml: "component GnomePill"
- [x] Its shortcuts — hosts/linux/desktop/shell/hearth-system: "THEME_KEYS = {"
- [ ] Its real icon set, font, pointer, sounds and animations, with their credit
- [x] Its lock screen — hosts/linux/desktop/shell/LockBlocks.qml: "themeSets: [\"windows11\""

## 7. KDE Plasma (kde-1-desktop, kde-2-settings)
- [ ] Floating panel: the menu, the desktops pager, app icons with a line on top, the tray, clock on two lines, show desktop
- [x] Menu: you, search, categories, favorites, Applications and Places, Sleep, Restart and Shut down — hosts/linux/desktop/shell/MenuKickoff.qml: "All applications"
- [ ] Files: the toolbar with Icons, Details and Split, places, two panes, the status bar with free space and the size slider
- [x] Desktop widgets: the clock, This PC — hosts/linux/desktop/shell/blocks.js: "plasma: [[\"clock\""
- [ ] Title bars with their three buttons
- [ ] Settings: grouped list, Global theme with its cards, Get new and Edit
- [x] Status and notifications: eight buttons, volume, brightness, music — hosts/linux/desktop/shell/QuickThemed.qml: "component KdeTile"
- [x] Its shortcuts — hosts/linux/desktop/shell/hearth-system: "THEME_KEYS = {"
- [ ] Its real icon set, font, pointer, sounds and animations, with their credit
- [x] Its lock screen — hosts/linux/desktop/shell/LockBlocks.qml: "themeSets: [\"windows11\""

## 8. Android style (hearth-workspace 2026-12-25-mantel-rise, Soft1-10)
- [x] Its own checklist, from the ten Soft boards, before it's built — docs/mockups/checklists/android-style.md: "Android style"
- [x] The credit and license of github.com/P3DROVFX/ii-p3drovfx (GPL-3.0) with any of its code — hosts/hearth-layout/src/theme.rs: "After ii-p3drovfx by P3DROVFX"

## 9. Editing it like that desktop (approved Dec 26, 12:05 AM: "Ok")
Windows 11 style (windows11-3-yours)
- [ ] Personalization: the screen with its preview, Pick a set to use (six), Background, Colors with dark or light and the accent squares, Lock screen, Start, Taskbar, Fonts and pointer
- [x] Start: drag pins to move them, onto each other to make a folder, Show more pins, folders by the power button — hosts/linux/desktop/shell/StartPins.qml: "P.together(ids, folders, key, to"
- [x] Right-click the taskbar: Task Manager, Move the taskbar, Icon size, Taskbar settings — hosts/linux/desktop/shell/ThemeMenus.qml: "Move the taskbar"
Mac style (mac-3-yours)
- [x] Widgets on the desktop with a minus on each while editing, and where one would land — hosts/linux/desktop/shell/MacEdit.qml: "Drop it here"
- [x] The widget gallery: search, kinds, drag one onto the desktop, Done — hosts/linux/desktop/shell/MacEdit.qml: "Drag a widget onto the desktop"
- [x] Edit the control panel in place: Add a control, Done — hosts/linux/desktop/shell/QuickThemed.qml: "Add a control"
- [x] The dock's right-click menu: Keep in the dock, Open when I sign in, Turn off growing, Hide by itself, Where it sits, Dock settings — hosts/linux/desktop/shell/ThemeMenus.qml: "Where it sits"
GNOME (gnome-3-yours)
- [x] Tweaks: Fonts, Appearance (cursor, icons, older apps), Sound, Mouse and touchpad, Keyboard, Windows, Window title bars (minimize, maximize, side), Startup apps — hosts/linux/desktop/shell/GnomeTools.qml: "Startup apps"
- [x] Extensions: Use extensions, each with its switch and settings, Get more in the Hearth Store — hosts/linux/desktop/shell/GnomeTools.qml: "Tile windows"
- [x] App folders in the grid, with a name you can change — hosts/linux/desktop/shell/MenuGrid.qml: "folder"
- [x] Right-click the desktop: Change the background, Display settings, Settings — hosts/linux/desktop/shell/ThemeMenus.qml: "Change the background…"
KDE Plasma (kde-3-yours)
- [x] Edit Mode's bar: Add widgets, Add panel, Manage desktops, Wallpaper, Global theme, Done — hosts/linux/desktop/shell/PlasmaEdit.qml: "Manage desktops…"
- [x] Widgets: search, how many of each are in use, drag one onto the desktop, a 3D printer among them — hosts/linux/desktop/shell/BlockFace.qml: "id: printerFace"
- [x] Each widget's handle: size, settings, take out — hosts/linux/desktop/shell/PlasmaEdit.qml: "Take it out"
- [x] Panel settings: where it sits, how long, hiding, height, floating, see-through — hosts/linux/desktop/shell/PlasmaEdit.qml: "When no window touches"
Android style (android-1-yours)
- [x] Colors: light or dark, from your wallpaper, how it mixes them, see-through, color your apps — hosts/linux/desktop/shell/RiseLook.qml: "How it mixes them"
- [ ] Color your apps too: the terminal, its own switch
- [x] Bar: where, corners, what's in it, hide by itself — hosts/linux/desktop/shell/RiseLook.qml: "Hide by itself"
- [x] The other pages in its list: Quick, Background, Dashboard, Lock screen, Pop-ups, Services, Shapes and motion, and Open the look file — hosts/linux/desktop/shell/RiseLook.qml: "Open the look file"
Every theme
- [ ] Hearth: Blocks and Describe it, as now
- [x] What you change in one theme stays in that theme — hosts/linux/desktop/shell/BlockStore.qml: "\"desktop-\" + themed"
