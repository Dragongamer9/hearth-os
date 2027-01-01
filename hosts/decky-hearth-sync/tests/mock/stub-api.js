// CI only (render-panel.mjs): a stand-in for @decky/api. The backend answers with made-up games and a status after a
// sync (no Hearth, no Steam, no network).
const G = (id, title, source, store, storeName) => ({ id, title, source, store, storeName, cloud: false, cover: "", wide: "", hero: "", logo: "", icon: "",
  exe: "/bin/sh", startDir: "/home/you", options: "" });
const games = [
  G("epic:alan-wake-2", "Alan Wake 2", "epic", "epic", "Epic"), G("epic:fortnite", "Fortnite", "epic", "epic", "Epic"),
  G("gog:cyberpunk", "Cyberpunk 2077", "gog", "gog", "GOG"), G("gog:witcher3", "The Witcher 3", "gog", "gog", "GOG"),
  G("battlenet:d4", "Diablo IV", "battlenet", "battlenet", "Battle.net"), G("xbox:cloud", "Xbox Cloud Gaming", "xbox", "xbox", "Xbox"),
  G("emu:snes:smw", "Super Mario World", "emu", "emu", "Emulators"), G("recomps:zelda64", "Zelda 64", "recomps", "recomps", "Recomps"),
  G("beacon:bfme2", "BFME II", "beacon", "beacon", "Beacon"), G("manual:arena", "Pixel Arena", "manual", "manual", "Added by hand"),
];
// window.HS_STATE picks what the panel shows: synced (all fine), problem, toggles, syncing, confirm.
const state = () => window.HS_STATE || "synced";
const ago = (m) => Date.now() - m * 60000;
const statusFor = () => ({
  synced: { lastSync: ago(4), lastArtTry: ago(4), synced: 10, artMissing: 0, signature: "s", off: "", problems: [] },
  problem: { lastSync: ago(95), lastArtTry: ago(95), synced: 9, artMissing: 2, signature: "s",
    off: "Steam changed (SetCustomArtworkForApp missing): Hearth Sync turned itself off.",
    problems: ["2 games still missing a picture (tried again later; see the log)", "1 change Steam didn't take (tried again next sync)"] },
  toggles: { lastSync: ago(1), lastArtTry: ago(1), synced: 7, artMissing: 0, signature: "s", off: "", problems: [] },
}[state()] || { lastSync: ago(12), lastArtTry: ago(12), synced: 10, artMissing: 0, signature: "s", off: "", problems: [] });
const settingsFor = () => (state() === "toggles" ? { stores: { recomps: false, emu: false, manual: false } } : { stores: {} });
// The import section (src/import.tsx): games in Flathub Steam's folder and on another drive, or none.
const F = (appid, name, how, why) => ({ appid, name, how, why, source: how === "move" ? "/home/you/.var/app/com.valvesoftware.Steam/.local/share/Steam" : "/run/media/you/Games/SteamLibrary" });
const importScan = () => (["import", "import-confirm", "import-waiting", "import-done"].includes(state())
  ? { ok: true, target: "/home/you/.local/share/Steam", games: [F("1091500", "Cyberpunk 2077", "move"), F("292030", "The Witcher 3: Wild Hunt", "move"),
      F("1245620", "ELDEN RING", "move"), F("413150", "Stardew Valley", "register")],
    skipped: [F("570", "Dota 2", "move", "Steam already has it"), F("1174180", "Red Dead Redemption 2", "move", "a folder with its name is already in /home/you/.local/share/Steam")] }
  : { ok: true, target: "/home/you/.local/share/Steam", games: [], skipped: [F("570", "Dota 2", "move", "Steam already has it")] });
const importState = () => ({ "import-waiting": { pending: true, result: null },
  "import-done": { pending: false, result: { ok: true, counts: { moved: 3, registered: 1, libraries: 1, skipped: 2, failed: 0 } } } }[state()] || { pending: false, result: null });
// Which Game Mode (src/gamemode.tsx): Steam Game Mode in use by default; "gamemode-fallback" shows Hearth Game Mode picked
// and the reason it didn't start.
const gameModeFor = () => (state() === "gamemode-fallback"
  ? { choice: "hearth", saved: true, hearth: { ok: true, why: "" }, steam: { ok: true, why: "" }, fallback: "Hearth's app closed with an error 3 times within 2 minutes (code 1)", paused: "" }
  : state() === "steam-game" ? { choice: "hearth", saved: true, hearth: { ok: true, why: "" }, steam: { ok: true, why: "" }, fallback: "", paused: "", steamGame: "570" }
  : { choice: "steam", saved: false, hearth: { ok: true, why: "" }, steam: { ok: true, why: "" }, fallback: "", paused: "" });
// Quick Access › Resources (src/resources.tsx): numbers only in the "resources" pictures (else no section, like a system
// without Resource Monitor's helper).
const brief = { gpu: { busy: 72, temp: 64, name: "NVIDIA GeForce RTX 5070", vramUsed: 8482000000, vramTotal: 12884000000, watts: 168 }, cpu: { busy: 46, temp: 71 },
  mem: { used: 12025000000, total: 33350000000, cache: 15140000000 }, net: { recv: 53477376, send: 409600, kind: "Wi-Fi" },
  game: { name: "Cyberpunk 2077", cpu: 31, gpu: 68, mem: 7945000000, tag: "Game · Proton" },
  others: [{ name: "steam", tag: "Steam", color: "steam", cpu: 4, mem: 1181000000, disk: 0 }, { name: "Discord", tag: "", color: "app", cpu: 2, mem: 640000000, disk: 0 },
           { name: "hearth-home-server", tag: "Home server", color: "home", cpu: 0, mem: 52000000, disk: 0 }] };
const pauseFor = (a) => ({ backups: { available: true, count: 2, lightMode: state() !== "resources-light-off", resumed: a === "off", paused: a === "off" ? [] : ["backups"], waiting: a !== "off" && state() !== "resources-light-off" },
  needsOption: state() === "resources-light-off" && a !== "light-on" });
const handlers = {
  resources_sample: () => (String(state()).startsWith("resources") ? brief : null),
  // Quick Access › Mods (mods.tsx): the Mod Manager's answer, only in the "mods" picture
  mods_status: () => (String(state()) === "mods" ? { downloads: [{ name: "Community Shaders · Main file 1.2", done: 412 * 1048576, size: 640 * 1048576, state: "downloading" }],
    fetch: [{ list: "Lorerim", files: 3 }], updates: 2, firstUpdate: "SkyUI 5.2.1", crash: { game: "Skyrim Special Edition", fixReady: true, ago: 1800 } } : null),
  mods_open: () => true,
  // Quick Access › Performance · Hearth Memory (memory.tsx): the handheld's numbers, only in the "memory" picture
  memory_brief: () => (String(state()) === "memory" ? { on: true, kind: "apu", limit: 8 * 1073741824, using: 6.4 * 1073741824, next: 9, card: null } : null),
  memory_open: () => true,
  resources_pause: (a) => (String(state()).startsWith("resources") ? pauseFor(a) : null),
  get_games: (force) => (force && state() === "syncing" ? new Promise(() => {}) : { ok: true, error: null, games, signature: "s" }),
  get_status: () => statusFor(), set_status: (s) => s, get_settings: () => settingsFor(), set_settings: (s) => s,
  import_scan: () => importScan(), import_state: () => importState(), import_arm: () => true,
  hearth_os: () => (state() === "not-hearth" ? { ok: false, message: "This plugin is part of Hearth OS. Get Hearth OS at hearthos.fun" } : { ok: true }),
  game_mode_get: () => gameModeFor(), game_mode_set: (c) => Object.assign(gameModeFor(), { choice: c, saved: true }), game_mode_switch: () => true, game_mode_notice: () => ({}),
  get_shortcuts: () => ({}), set_shortcuts: (m) => m, get_applied: () => ({}), set_applied: (a) => a, get_art: () => null, art_error: () => null, report: () => null,
};
// Brackhorn's page (src/menu.tsx): only in the "menu" pictures (else the system doesn't have it).
if (state().startsWith("menu")) window.brackhornMusic = { enabled: true };
const menuNow = { on: true, battery: 64, remote: { on: true, says: "Living room TV" }, saves: { on: true }, over: "small", limit: { at: 120, top: 120 }, fans: { mode: "balanced" }, fixer: true,
  devices: [{ id: "a", name: "Main PC", on: true, says: "On. Has 3 games this one doesn't.", more: 3 }], server: { on: true, says: "4 things running. Heavy jobs wait while you play." }, sound: { at: 55, off: false, name: "Headphones" } };
handlers.menu_show = async () => (state() === "menu-bare" ? { ...menuNow, battery: null, remote: null, saves: null, limit: null, fans: null, fixer: false, devices: [], server: null }
  : state() === "menu-silent" ? { error: "It didn't answer. Try again." } : state().startsWith("menu") ? JSON.parse(JSON.stringify(menuNow)) : null);
handlers.menu_do = async (what, value) => { window.HS_DID = [...(window.HS_DID || []), `${what} ${value}`]; if (state() === "menu-refused") return { error: "The fans weren't changed." }; if (what === "over") menuNow.over = value; if (what === "server") menuNow.server = { on: value === "on", says: "Everything is paused." }; return { error: "" }; };
handlers.menu_games = async () => ({ games: [{ id: "gog:1", title: "Celeste" }, { id: "epic:2", title: "Control" }, { id: "gog:3", title: "Tunic" }] });
export function callable(name) { return async (...a) => (handlers[name] ? handlers[name](...a) : null); }
export function definePlugin(f) { return f; }
export const toaster = { toast() {} };
// Enough of Steam's frontend for Sync now to start (the picture of it syncing).
window.SteamClient = { Apps: Object.fromEntries(["AddShortcut", "RemoveShortcut", "SetShortcutName", "SetShortcutExe", "SetShortcutStartDir",
  "SetAppLaunchOptions", "SetCustomArtworkForApp", "SetShortcutIcon"].map((n) => [n, async () => 1])) };
window.appStore = { GetAppOverviewByAppID: () => null };
