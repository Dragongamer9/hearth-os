//! The UI's messages, answered: {type:'call', id, method, args} → {type:'result', id, ok, value|error}.
//! Methods come over from the Electron host (hosts/linux/src/bridge.js) a group at a time; anything not here
//! yet answers with a clear error, so the UI says so instead of waiting.

use crate::library::Library;
use crate::paths;
use crate::store::Store;
use crate::system;
use serde_json::{json, Value};

const POWER_ACTIONS: [&str; 4] = ["sleep", "menu", "shutdown", "nothing"];

pub struct Bridge {
    pub library: Library,
    pub version: String,
    /// Sends an event to the UI (set by the app; does nothing in tests).
    pub emit: system::bt_scan::Emit,
    pub updates: crate::admin::Updates,
    pub xodus: crate::xodus::Xodus,
    pub battlenet: crate::battlenet::Battlenet,
    /// Hearth Recomps (recomps.rs): installs, updates and game-file checks in the background.
    pub recomps: crate::recomps::Recomps,
    pub profiles: crate::profiles::Profiles,
    /// The parental-controls PIN unlocks managing profiles for a few minutes.
    pub pin_until: std::time::Instant,
    /// Asks the person to pick a file (set by the app: a file dialog).
    pub pick_file: std::sync::Arc<dyn Fn(&str) -> Option<String> + Send + Sync>,
    /// Asks for a folder (set by the app): (title, starting folder).
    pub pick_folder: std::sync::Arc<dyn Fn(&str, &str) -> Option<String> + Send + Sync>,
    /// Opens a store's sign-in page and waits for the code it ends with (None: closed). Runs off the bridge.
    pub sign_in: SignInFn,
    /// Opens Xbox Cloud Gaming at an address (Some(url, title)) or closes it (None).
    pub stream: std::sync::Arc<dyn Fn(Option<(&str, &str)>) + Send + Sync>,
    /// Hearth's interface zoom (Settings › Display › Scale in Game Mode): the host applies it.
    pub zoom: std::sync::Arc<dyn Fn(u32) + Send + Sync>,
    pub osinstall: crate::osinstall::OsInstaller,
    pub importer: crate::importer::Importer,
    /// The controllers' Guide button (shared with the host, which starts it).
    pub guide: crate::guide::Guide,
    /// The power and volume buttons Hearth watches in Game Mode: {devices, problems}
    pub buttons: std::sync::Arc<std::sync::Mutex<Value>>,
    /// Things only the app's windows can do: ("focusApp", {id, pid}), ("screenshot", {before: bool}), ("comeBack", null)...
    pub host: std::sync::Arc<dyn Fn(&str, &Value) + Send + Sync>,
    /// Parental controls and per-game settings while a game plays.
    parental_since: u64,
    parental_warned: bool,
    /// The frame-rate limit to put back when the game with its own cap ends.
    per_game: Option<u64>,
    /// Per-game power: the game last seen in front, and what to put back when no game with its own power
    /// settings is in front ({"hhd": {key: value}} on Handheld Daemon systems, {"watts": n} elsewhere).
    power_seen: Option<String>,
    power_back: Option<Value>,
    browser: std::sync::Arc<std::sync::Mutex<Value>>,
    /// Claude Desktop / Claude Code being installed by desktop/shell/hearth-claude (Settings › System › Claude).
    claude: std::sync::Arc<std::sync::Mutex<Value>>,
    pub app_updates: crate::appupdate::AppUpdates,
    /// The call being answered (calls that answer later, from background work, reply to it themselves).
    cur_id: Value,
    /// Which window sent the request in hand ("main", "overlay"): an answer given later goes back to it only (each
    /// window numbers its own requests, so the other one could take it for one of its own).
    pub cur_label: String,
}

pub type SignInFn = std::sync::Arc<dyn Fn(&crate::stores::SignIn) -> Option<String> + Send + Sync>;
/// What a call returns when it's answered later, from a thread (crate::space::answer_later).
pub const DEFERRED: &str = "__deferred";
const WIFI_BUSY_TEXT: &str = "Wi-Fi is already busy (looking for networks or connecting). Try again in a moment.";

// ==== Hearth Recorder (hosts/hearth-recorder): Quick Access records the game and saves instant replays through
// Recorder's own command line, which answers in JSON ({"ok": false, "error": ...} when it can't).
fn recorder_cli(args: &[&str]) -> Result<Value, String> {
    if !crate::system::has("hearth-recorder") { return Err("Hearth Recorder isn't installed".into()); }
    let mut a = args.to_vec();
    a.push("--json");
    let text = match crate::system::run_timeout("hearth-recorder", &a, std::time::Duration::from_secs(70)) { Ok(t) => t, Err(e) => e };
    let v: Value = serde_json::from_str(text.trim()).map_err(|_| text.trim().to_string())?;
    if v["ok"] == false { return Err(v["error"].as_str().unwrap_or("Recorder couldn't do that").to_string()); }
    Ok(v)
}
// ==== end of Hearth Recorder

/// A Steam game's app id from a request's "id" ("steam:<id>"), when Hearth's Steam client (Open) is the engine in use:
/// its downloads are controlled in the engine's queue.
fn steam_app(a: &Value) -> Option<u32> {
    if crate::steam_engine::current_mode() != crate::steam_engine::Mode::Open { return None; }
    a["id"].as_str()?.strip_prefix("steam:")?.parse().ok()
}

impl Bridge {
    pub fn new(version: &str) -> Bridge {
        // Before anything else this version does: store sign-ins that went missing are put back from where they
        // still are, they're backed up (privately, on this device), and the log says per store whether it's signed in.
        crate::signins::at_start(version);
        let store = Store::open(paths::data_dir().join("library.json"));
        let mut b = Bridge::with(Library::new(store, paths::home()), crate::profiles::Profiles::open(&paths::data_dir()), version);
        // Quick Resume games (and a game that was running) are still there after Hearth restarts.
        b.library.restore_quick();
        // Steam: with "Start Steam only when needed" (Settings › Library, on by default) it starts hidden when you
        // play, install or use its features (steam_ctl.rs). Turned off: started hidden now and kept running, as before.
        // "Keep Steam ready in the background" (on by default, steam_launch.rs): in Game Mode, when Steam was used here
        // before, it starts hidden 20 s after Hearth (Hearth's own start first), on its own thread so nothing waits for it.
        // The Steam engine (Settings › Library) is never written here: with none saved, Valve's Steam client does
        // everything (steam_engine::Mode::from_setting). An older Hearth switched it to Open by itself at this point.
        {
            let (home, keep, on_demand, bg) = (b.library.home.clone(), b.library.steam_keep_ready_effective(), b.library.steam_on_demand(), b.library.store.data["steamBackground"] != false);
            let seat = std::env::var_os("HEARTH_SEAT").map(|v| !v.is_empty()).unwrap_or(false);
            if !seat && (keep || (!on_demand && bg)) {
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(if keep { 20 } else { 8 }));
                    let game_mode = crate::gamescope::inside() && !crate::gamescope::steam_mode();
                    if crate::steam_launch::warm_start(keep, on_demand, bg, game_mode, crate::steam::client_installed(&home), crate::steam_launch::used_before(&home), crate::steam::is_running()) {
                        if keep { crate::bridge::log("steam: keeping it ready in the background (Settings › Library)"); }
                        crate::steam::ensure_running_silent(&home);
                    }
                });
            }
        }
        // The Steam games on your account (steam_owned.rs), fetched again when older than 12 hours.
        if b.library.store.source_on("steam") {
            let home = b.library.home.clone();
            std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_secs(20)); let _ = crate::steam_owned::refresh(&home, false); });
        } else { crate::steam::note("source", "Steam games are turned off (Settings › Library): Hearth doesn't look for them"); }
        b
    }
    pub fn with(library: Library, profiles: crate::profiles::Profiles, version: &str) -> Bridge {
        use std::sync::Arc;
        Bridge { library, version: version.to_string(), emit: Arc::new(|_| {}), updates: crate::admin::Updates::new(), xodus: crate::xodus::Xodus::new(), battlenet: crate::battlenet::Battlenet::new(), recomps: crate::recomps::Recomps::new(), profiles, pin_until: std::time::Instant::now(),
                 pick_file: Arc::new(|_| None), pick_folder: Arc::new(|_, _| None), sign_in: Arc::new(|_| None), stream: Arc::new(|_| {}), zoom: Arc::new(|_| {}), osinstall: crate::osinstall::OsInstaller::new(), importer: crate::importer::Importer::new(), guide: crate::guide::Guide::new(),
                 buttons: Arc::new(std::sync::Mutex::new(json!({"devices": [], "problems": ["Only in Game Mode"]}))), host: Arc::new(|_, _| {}),
                 parental_since: 0, parental_warned: false, per_game: None, power_seen: None, power_back: None, browser: Arc::new(std::sync::Mutex::new(json!({"state": "idle", "progress": null, "line": "", "error": null}))),
                 claude: Arc::new(std::sync::Mutex::new(json!({"state": "idle", "progress": null, "line": "", "error": null}))),
                 app_updates: crate::appupdate::AppUpdates::new(version), cur_id: Value::Null, cur_label: "main".into() }
    }

    /// Messages from the host's own background work: {type:'internal', what, ...}. Returns what to send the page.
    pub fn internal(&mut self, v: &Value) -> Vec<Value> {
        let mut out = Vec::new();
        match v["what"].as_str().unwrap_or("") {
            "rescan" => {
                self.library.scan();
                out.push(Bridge::event("library.changed", json!({})));
                // {id, to}: the answer to accounts.refresh, for the window that asked (a bare id: any window).
                let r = &v["reply"];
                if !r.is_null() {
                    let mut m = json!({"type": "result", "id": if r.is_object() { r["id"].clone() } else { r.clone() }, "ok": true, "value": null});
                    if let Some(t) = r["to"].as_str() { m["to"] = json!(t); }
                    out.push(m);
                }
            }
            // A picker closed (picker.rs): the call that opened it is finished and answered now.
            "picked" => {
                let r = &v["reply"];
                let mut m = match self.picked(v["method"].as_str().unwrap_or(""), &v["args"], v["path"].as_str().map(str::to_string)) {
                    Ok(value) => json!({"type": "result", "id": r["id"], "ok": true, "value": value}),
                    Err(error) => json!({"type": "result", "id": r["id"], "ok": false, "error": error}),
                };
                if let Some(t) = r["to"].as_str() { m["to"] = json!(t); }
                out.push(m);
            }
            "installDone" => {
                let d = self.library.install_done(v["id"].as_str().unwrap_or(""), v["error"].as_str(), v["gogDir"].as_str());
                out.push(Bridge::event("install.done", d));
            }
            "queueChanged" => self.library.save_queue(),
            "importDone" => out.extend(self.import_done(&v["result"])),
            // Settings › Storage moved a GOG game: its new folder goes in library.json (diskspace.rs waits for this).
            "diskspaceGog" => {
                let (gid, dir) = (v["gid"].as_str().unwrap_or("").to_string(), v["dir"].as_str().unwrap_or("").to_string());
                let r = if gid.is_empty() || dir.is_empty() { Err("Nothing to record".to_string()) } else {
                    self.library.store.update(|d| { crate::store::object_in(d, "gogInstalls").insert(gid.clone(), json!(dir)); }).map_err(|e| e.to_string())
                };
                crate::diskspace::gog_ack(r);
            }
            "epicImported" => {
                let arr = |k: &str| v[k].as_array().cloned().unwrap_or_default();
                let tried = arr("tried");
                let now = crate::importer::pending_after(&self.pending_epic(), &tried, &arr("left"));
                let fresh: Vec<Value> = now.iter().filter(|g| !tried.contains(g)).cloned().collect();
                let _ = self.library.store.update(|d| { d.insert("pendingEpicImports".into(), json!(now)); });
                // Added while that round ran: their turn now.
                if !fresh.is_empty() { self.importer.finish_pending_epic(fresh); }
                if v["done"].as_u64().unwrap_or(0) > 0 { self.library.scan(); out.push(Bridge::event("library.changed", json!({}))); }
            }
            "importOffer" => {
                if crate::admin::can_admin() && self.library.store.data["importOffered"].is_null() {
                    let _ = self.library.store.update(|d| { d.insert("importOffered".into(), json!(now_ms())); });
                    self.importer.offer();
                }
            }
            "epicSignedIn" => self.importer.finish_pending_epic(self.pending_epic()),
            // Steam's own sign-in window finished (steam_ctl::watch_sign_in saw Steam write its account list).
            "steamSignedIn" => {
                (self.host)("comeBack", &Value::Null);
                let (name, _, _) = self.steam_account();
                let _ = crate::steam_owned::refresh(&self.library.home, true);
                self.library.scan();
                out.push(Bridge::event("steam.signedIn", json!({"name": name})));
                out.push(Bridge::event("accounts.changed", json!({})));
                out.push(Bridge::event("library.changed", json!({})));
            }
            "streamClosed" => if self.library.running.as_ref().map(|r| r.cloud).unwrap_or(false) { out.push(self.library.exited()); },
            // Game Mode › Store's store window closed: that store's games fetched again (a purchase shows up).
            "storeWebClosed" => {
                if let Some(st) = crate::stores::STORES.into_iter().find(|x| v["store"] == *x) {
                    if crate::stores::signed_in(st) { crate::stores::refresh(st, self.library.accounts.clone(), Value::Null); }
                    out.push(Bridge::event("store.webClosed", json!({"store": st})));
                }
            }
            _ => {}
        }
        out
    }

    /// The Steam account signed in on this device: (name, avatar picture).
    fn steam_account(&self) -> (Option<String>, Option<String>, bool) {
        let Some(dir) = crate::steam::steam_path(&self.library.home) else { return (None, None, system::has("steam")) };
        let users = crate::vdf::load(&dir.join("config/loginusers.vdf"));
        let auto = std::fs::read_to_string(paths::home().join(".steam/registry.vdf")).ok().map(|t| crate::vdf::parse(&t))
            .and_then(|r| r.str(&["Registry", "HKCU", "Software", "Valve", "Steam", "AutoLoginUser"]).map(str::to_string));
        let list = users.as_ref().and_then(|u| u.obj(&["users"]).cloned()).unwrap_or_default();
        let pick = list.iter().find(|(_, u)| auto.is_some() && u.str(&["AccountName"]) == auto.as_deref())
            .or_else(|| list.iter().find(|(_, u)| u.str(&["MostRecent"]) == Some("1"))).or(list.first());
        match pick {
            Some((id64, u)) => {
                let name = u.str(&["PersonaName"]).or(u.str(&["AccountName"])).map(str::to_string);
                let av = dir.join("config/avatarcache").join(format!("{id64}.png"));
                (name.or(Some("Signed in".into())), if av.exists() { Some(crate::library::art_url(&av.to_string_lossy())) } else { None }, true)
            }
            None => (None, None, true),
        }
    }

    /// Opens a steam:// address (Steam started hidden first when it isn't running), then brings Steam's window in
    /// front in Game Mode. Off the bridge's thread: starting Steam takes a while.
    fn open_steam(&self, url: &str) {
        let (home, host, url) = (self.library.home.clone(), self.host.clone(), url.to_string());
        std::thread::spawn(move || {
            if let Err(e) = crate::steam_ctl::open_url(&home, &url) { log(&format!("steam: {e}")); return; }
            host("showSteam", &json!({"wait": 45, "why": url}));
        });
    }

    /// What Library › Stores shows.
    fn accounts_status(&self) -> Value {
        let mut inst: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
        for g in self.library.games.values() { if g.installed { *inst.entry(g.source).or_default() += 1; } }
        let acc = self.library.accounts.lock().unwrap();
        // expired / expiredAt: the store refused the saved sign-in (stores::expiry); the page offers Sign in again.
        let base = |s: &str| { let x = crate::stores::expiry::get(s);
            json!({"store": s, "installed": inst.get(s).copied().unwrap_or(0), "busy": acc.busy.contains(s), "error": acc.errors.get(s),
                   "expired": x.is_some(), "expiredAt": x.as_ref().map(|x| x["at"].clone())}) };
        // The name to sign in again as: the account's, or the one last seen (legendary forgets it when Epic refuses).
        let named = |s: &str, n: Option<String>| -> Option<String> {
            match n { Some(n) => { crate::stores::expiry::remember_name(s, &n); Some(n) }
                      None => crate::stores::expiry::get(s).and_then(|x| x["name"].as_str().map(str::to_string)).or_else(|| crate::stores::expiry::known_name(s).filter(|_| crate::stores::expiry::is_expired(s))) } };
        let with = |mut b: Value, extra: Value| { for (k, v) in extra.as_object().cloned().unwrap_or_default() { b[k] = v; } b };
        let owned = |s: &str| { let o = crate::owned::Owned::load(crate::stores::cache_of(s)); (o.games.len(), o.fetched) };
        let (sname, savatar, sinstalled) = self.steam_account();
        let steam_owned = self.library.games.values().filter(|g| g.source == "steam").count();
        let so = crate::steam_owned::load_current(&self.library.home).unwrap_or(json!({}));
        let (s_hint, s_error) = crate::steam_owned::card_text(so["problem"].as_str(), so["source"].as_str(), so["games"].as_array().map(|a| a.len()).unwrap_or(0));
        // Why Hearth can't read the Steam games (shown on the card, with Refresh): Steam games turned off, no Steam
        // folder, or no signed-in account in it (steam::find_account says which file and how many accounts).
        let s_on = self.library.store.source_on("steam");
        let s_dir = crate::steam::steam_path(&self.library.home);
        let s_reason: Option<String> = if !sinstalled { None } else if !s_on { Some("Steam games are turned off in Settings › Library.".into()) }
            else { crate::steam::current_account(&self.library.home).err() };
        let (eo, ef) = owned("epic"); let (go, gf) = owned("gog"); let (xo, xf) = owned("xbox"); let (ao, af) = owned("amazon");
        let (gname, gavatar) = crate::stores::gog::profile();
        let gname = named("gog", gname);
        let xb = crate::stores::xbox::saved().unwrap_or(Value::Null);
        let ename = named("epic", crate::stores::epic::display_name());
        let xname = named("xbox", xb["gamertag"].as_str().map(str::to_string));
        let accounts = vec![
            with(base("steam"), json!({"signedIn": sname.is_some(), "name": sname, "avatar": savatar, "owned": steam_owned, "fetched": so["fetched"].as_u64().unwrap_or(0), "toolReady": true,
                "busy": crate::steam_owned::busy(), "signing": crate::steam_ctl::signing_in(), "hint": s_hint, "error": s_error,
                "library": self.library.steam_library().map(|l| l.to_string_lossy().to_string()),
                "reason": s_reason, "sourceOn": s_on, "folder": s_dir.as_deref().map(|d| crate::steam::tilde(&self.library.home, d)),
                "note": if !sinstalled { Some("Steam isn't installed on this device.") } else if sname.is_none() { Some("Not signed in") } else { None }})),
            with(base("epic"), json!({"signedIn": crate::stores::epic::signed_in(), "name": ename, "avatar": null, "owned": eo, "fetched": ef,
                "toolReady": crate::tools::is_ready(&crate::tools::LEGENDARY), "note": null})),
            with(base("gog"), json!({"signedIn": crate::stores::gog::signed_in(), "name": gname, "avatar": gavatar, "owned": go, "fetched": gf,
                "toolReady": crate::tools::is_ready(&crate::tools::GOGDL), "note": null})),
            with(base("amazon"), json!({"signedIn": crate::amazon::signed_in(), "name": named("amazon", crate::amazon::display_name()), "avatar": null, "owned": ao, "fetched": af,
                "toolReady": crate::tools::is_ready(&crate::tools::NILE), "note": null})),
            with(base("xbox"), json!({"signedIn": !xb.is_null(), "name": xname, "avatar": xb["gamerpic"], "owned": xo, "fetched": xf, "toolReady": true, "note": null})),
        ];
        let bs = &self.library.beacon;
        let beacon = json!({"installed": bs.cli.is_some(), "app": bs.app.is_some(), "via": bs.cli.as_ref().map(|c| c.via()),
            "games": bs.games.len(), "setUp": bs.games.iter().filter(|g| g.installed).count(), "error": bs.error});
        // Launchers with a card of their own in Library › Stores, like Beacon's: Xodus Nexus (Hearth OS ships it) and
        // Battle.net (set up with one press). Quick: only files are looked at, never the network.
        let xs = self.xodus.status(false);
        let xodus = json!({"installed": xs["installed"], "preinstalled": xs["preinstalled"], "version": xs["version"], "games": xs["games"],
            "busy": xs["busy"], "error": xs["error"]});
        json!({"accounts": accounts, "installRoot": self.library.install_root().to_string_lossy(), "beacon": beacon, "xodus": xodus,
               "battlenet": self.battlenet.status()})
    }

    /// Signs in to a store: the sign-in page opens in its own window, and the answer comes later (this call is
    /// answered from the background, so Hearth keeps working while you type your password).
    fn start_sign_in(&mut self, store: &str) -> Result<Value, String> {
        let page = crate::stores::sign_in_page(store).ok_or("Unknown store")?;
        let s: &'static str = crate::stores::STORES.into_iter().find(|x| *x == store).unwrap();
        self.library.accounts.lock().unwrap().errors.remove(s);
        let (id, open, acc, to) = (self.cur_id.clone(), self.sign_in.clone(), self.library.accounts.clone(), self.cur_label.clone());
        std::thread::spawn(move || {
            // To the window that asked only (each window numbers its own requests).
            let reply = |r: Result<bool, String>| crate::stores::notify(match r {
                Ok(ok) => json!({"type": "result", "id": id, "ok": true, "value": {"ok": ok}, "to": to}),
                Err(e) => json!({"type": "result", "id": id, "ok": false, "error": e, "to": to}),
            });
            let Some(code) = open(&page) else { return reply(Ok(false)) };
            if code.is_empty() { return reply(Err("The sign-in page didn't give Hearth a code. Try again.".into())); }
            match crate::stores::finish_sign_in(s, &code) {
                Ok(()) => {
                    log(&format!("accounts: signed in to {s}"));
                    crate::signins::clear_signed_out(s);
                    crate::signins::backup(&format!("signed in to {s}"));
                    crate::stores::expiry::clear(s);
                    crate::stores::notify(Bridge::event("accounts.changed", json!({})));
                    reply(Ok(true));
                    if s == "epic" { crate::stores::notify(json!({"type": "internal", "what": "epicSignedIn"})); }
                    crate::stores::refresh(s, acc, Value::Null);
                }
                Err(e) => { log(&format!("accounts: {s} sign-in FAILED {e}")); reply(Err(e)); }
            }
        });
        Ok(json!(DEFERRED))
    }

    /// Messages that aren't calls: the power menu, log lines. Returns true when Hearth should close
    /// (switching to the desktop or signing out, in the Hearth session).
    pub fn other(&mut self, msg: &Value) -> bool {
        match msg["type"].as_str().unwrap_or("") {
            "power" => {
                let in_session = std::env::var("NIMBUS_SESSION").map(|v| v == "1").unwrap_or(false);
                // Desktop Mode with a game stopped (Quick Resume, Pause) froze the desktop: they're ended first (the page
                // asked: "<game> is paused and will be closed"). nimbus-session does it again before Desktop Mode starts.
                if msg["action"] == "desktop" || msg["action"] == "steam" {
                    let ended = self.library.end_stopped();
                    if !ended.is_empty() {
                        log(&format!("desktop mode: ended the games Hearth had stopped first: {}", ended.join(", ")));
                        (self.emit)(Bridge::event("quickResume", self.library.quick_state()));
                    }
                }
                match crate::power::action(msg["action"].as_str().unwrap_or(""), in_session) {
                    Ok(quit) => quit,
                    Err(e) => { (self.emit)(json!({"type": "toast", "text": e})); false }
                }
            }
            "log" => { log(msg["text"].as_str().unwrap_or("")); false }
            _ => false,
        }
    }

    /// One message from the UI. Returns the reply to send back (None for messages that don't get one).
    pub fn handle(&mut self, msg: &Value) -> Option<Value> {
        if msg["type"] != "call" { return None; }
        let id = msg["id"].clone();
        let method = msg["method"].as_str().unwrap_or("");
        let args = if msg["args"].is_object() { msg["args"].clone() } else { json!({}) };
        self.cur_id = id.clone();
        // What's saved now (another program may have changed library.json since Hearth read it).
        self.library.store.refresh();
        // A request that panics (bad data somewhere) still gets an answer. Caught here, with the bridge still held,
        // its lock isn't poisoned: before, the page waited forever, the fail-safe saw "stuck" (killing helpers,
        // sending a report, restarting Hearth), and Game Mode's own uses of the bridge failed until then.
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.dispatch(method, &args))).unwrap_or_else(|p| {
            let why = p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_default();
            log(&format!("{method}: panicked: {why}"));
            Err("Something went wrong in Hearth. Try again; if it keeps happening, send the logs (Settings › System).".to_string())
        });
        Some(match r {
            Ok(Value::String(s)) if s == DEFERRED => return None,
            Ok(value) => json!({"type": "result", "id": id, "ok": true, "value": value}),
            Err(error) => json!({"type": "result", "id": id, "ok": false, "error": error}),
        })
    }

    pub fn dispatch(&mut self, method: &str, a: &Value) -> Result<Value, String> {
        let req = |k: &str| a[k].as_str().filter(|s| !s.is_empty()).map(str::to_string).ok_or(format!("Missing '{k}'"));
        let io = |r: std::io::Result<()>| r.map(|_| Value::Null).map_err(|e| e.to_string());
        match method {
            "host.info" => Ok(json!({
                "platform": "linux", "name": os_name(), "host": "Hearth (Rust)", "version": self.version, "autoReport": self.auto_report(),
                // This version's release date (built in from docs/ROADMAP.md), and the Hearth OS image's version and date
                // (/usr/share/nimbus/version, version-date): Settings › About shows "Hearth OS 1.0 · November 2, 2026".
                "versionDate": crate::version::date_of_build(&self.version),
                "imageVersion": crate::version::image().0, "imageDate": crate::version::image().1,
                // Drawn the compatible way (no DMA-BUF): the page turns its heavy effects down (body.lite).
                "compatDrawing": std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_some() && crate::renderer::running() == "webkit",
                // The engine drawing these screens: "webkit" (Tauri), "chromium" (the Electron window app) or "qt"
                // (the Qt Quick window app, Experimental).
                "renderer": crate::renderer::running(),
                // Multi-seat window: Hearth passes this player's controller on itself (the page doesn't read it).
                "seatPads": crate::multiplay::seat_hosted(),
                // Opened from Steam Game Mode (its running mark, nimbus-session run_steam_mode): Steam's keyboard is the one
                // there, so Hearth's on-screen keyboard waits to be asked for on its prompts.
                "steamGameMode": crate::overlay_link::runtime_dir().join("hearth-steam-mode.pid").exists(),
                // Part of Hearth, the OS: the app updates with the system (Settings › Updates shows Update now).
                "system": system_install(),
                // Opened just for Settings (from Mantel's taskbar), or for one of its pages (--page hhd: Handheld
                // Daemon's settings, from Mantel's Controller page).
                "start": start_page(&std::env::args().collect::<Vec<_>>()),
                // Game Mode (full screen in gamescope): store sign-ins go to Desktop Mode. A windowed Hearth opened there
                // for one gets --signin <store> and starts it (see signin_handoff).
                "gameMode": crate::signin_handoff::game_mode(),
                "windowed": crate::signin_handoff::windowed(),
                "signin": crate::signin_handoff::signin_arg(),
                // Opened from Mantel's Games section with --play <id>: the page plays that game (desktop_games.rs).
                "play": crate::desktop_games::play_arg(),
                // Opened by a friend's Discord invite with --game-page <id>: the page shows that game (Play / Install).
                "gamePage": crate::desktop_games::page_arg(),
                "edition": edition(),
                // The speed test (CI) asks the screens to time themselves.
                "perfLog": std::env::var_os("HEARTH_PERF_LOG").is_some(),
                "session": std::env::var("NIMBUS_SESSION").map(|v| v == "1").unwrap_or(false),
                "user": std::env::var("USER").unwrap_or_default(),
                // The player counter's id for this device: the same across updates (a hash of the machine id).
                "deviceId": counter_device_id(),
                "live": std::path::Path::new("/etc/hearth-live").exists(),
                "installer": std::path::Path::new("/etc/hearth-installer").exists(),
                // A pre-installed PC's stand-in account (hearth-oem-account): setup asks for your name, password and time
                // zone, and comes back (even after Skip) until that's done.
                "features": features(), "setupDone": self.setup_done() && !crate::admin::oem_pending(),
                "oemSetup": crate::admin::oem_pending(),
                "openInstaller": std::path::Path::new("/etc/hearth-live").exists() && crate::osinstall::handoff(false),
            })),
            "library.get" => {
                // Hearth Link: favorites, collections, play time... synced from your other devices.
                let (_, gog) = crate::link::apply_inbox(&mut self.library.store, &self.profiles.active());
                Ok(self.library.get(gog || a["rescan"].as_bool().unwrap_or(false)))
            }
            "library.setFav" => io(self.library.store.set_in("favorites", &req("id")?, a["on"].as_bool().unwrap_or(false))),
            "library.setHidden" => io(self.library.store.set_in("hidden", &req("id")?, a["on"].as_bool().unwrap_or(false))),
            "library.setSources" => {
                let src = a.clone();
                io(self.library.store.update(|d| {
                    let s = d.entry("sources").or_insert(json!({}));
                    for k in ["steam", "epic", "gog", "xbox", "emu"] { if let Some(v) = src.get(k) { s[k] = json!(v == true); } }
                }))?;
                Ok(self.library.get(true))
            }
            "library.setSteamOnDemand" => {
                let on = a["on"] == true;
                // Off: Steam runs all the time again (started now, hidden).
                if !on { let home = self.library.home.clone(); std::thread::spawn(move || crate::steam::ensure_running_silent(&home)); }
                io(self.library.store.update(|d| { d.insert("steamOnDemand".into(), json!(on)); }))
            }
            // Settings › Library › Steam engine (steam_engine.rs). Lightweight starts hosts/hearth-steam; Classic stops it.
            // {engine: "classic"|"lightweight"|"open"}, or the older {lightweight: bool}. Open is Hearth's own Steam client.
            "steam.engine.set" => {
                let mode = match a["engine"].as_str() {
                    Some(e) => crate::steam_engine::Mode::from_setting(&json!(e)),
                    None if a["lightweight"] == true => crate::steam_engine::Mode::Lightweight,
                    None => crate::steam_engine::Mode::Classic,
                };
                io(self.library.store.update(|d| { d.insert("steamEngine".into(), json!(mode.name())); }))?;
                std::thread::spawn(move || crate::steam_engine::set(mode));
                Ok(json!({"engine": mode.name(), "lightweight": mode == crate::steam_engine::Mode::Lightweight, "open": mode == crate::steam_engine::Mode::Open}))
            }
            "steam.engine.status" => Ok(crate::steam_engine::status(self.library.steam_engine_mode())),
            // The once-only "Hearth's own Steam client is now the default" note in Settings › Library: read.
            "steam.engine.explained" => io(self.library.store.update(|d| { d.insert("steamEngineExplain".into(), json!(false)); })),
            // The engine's sign-in screen: what's typed goes to the engine (then steamclient) and nowhere else.
            "steam.engine.signIn" => crate::steam_engine::sign_in(a),
            "library.setSteamKeepReady" => {
                let on = a["on"] == true;
                let r = io(self.library.store.update(|d| { d.insert("steamKeepReady".into(), json!(on)); }));
                if on && crate::gamescope::inside() && self.library.steam_keep_ready_effective() { let home = self.library.home.clone(); std::thread::spawn(move || crate::steam::ensure_running_silent(&home)); }
                r
            }
            "library.setSteamBackground" => {
                let on = a["on"] == true;
                if on { let home = self.library.home.clone(); std::thread::spawn(move || crate::steam::ensure_running_silent(&home)); }
                io(self.library.store.update(|d| { d.insert("steamBackground".into(), json!(on)); }))
            }
            "library.collection.create" => crate::collections::create(&mut self.library.store, a["name"].as_str().unwrap_or("")),
            "library.collection.rename" => crate::collections::rename(&mut self.library.store, &req("id")?, a["name"].as_str().unwrap_or("")).map(|_| Value::Null),
            "library.collection.remove" => crate::collections::remove(&mut self.library.store, &req("id")?).map(|_| Value::Null),
            "library.collection.set" => crate::collections::set_game(&mut self.library.store, &req("id")?, a["game"].as_str().unwrap_or(""), a["on"] == true).map(|_| Value::Null),
            // Backup and restore
            "backup.status" => { let d = crate::backup::destinations(&paths::home()); let dirs: Vec<std::path::PathBuf> = d.iter().filter_map(|x| x["path"].as_str().map(Into::into)).collect(); Ok(json!({"destinations": d, "backups": crate::backup::list(&dirs)})) }
            "backup.create" => crate::backup::create(std::path::Path::new(&req("dest")?), a["signins"] == true, &paths::data_dir(), &paths::config_dir(), &self.version, &chrono::Local::now().format("%Y-%m-%d-%H-%M").to_string()),
            "backup.restore" => {
                let file = req("file")?;
                let d = crate::backup::destinations(&paths::home());
                let dirs: Vec<std::path::PathBuf> = d.iter().filter_map(|x| x["path"].as_str().map(Into::into)).collect();
                if !crate::backup::list(&dirs).iter().any(|b| b["file"] == file.as_str()) { return Err("That backup isn't on a drive Hearth can see anymore".into()); }
                if self.library.running_id().is_some() { return Err("Close the game first".into()); }
                crate::signins::backup("before restoring a Hearth backup");
                let meta = crate::backup::restore(std::path::Path::new(&file), &paths::data_dir(), &paths::config_dir(), &chrono::Local::now().format("%Y-%m-%d-%H-%M-%S").to_string())?;
                (self.emit)(json!({"type": "restart"}));   // Hearth reads it all at start
                Ok(meta)
            }
            // Remote play
            "remote.status" => Ok(crate::remote::status()),
            // Starting Sunshine and waiting for it: up to 45 s, off the bridge.
            "remote.setOn" => { let on = a["on"] == true; self.later(move || crate::remote::set_on(on)) }
            "remote.pair" => crate::remote::pair(a["pin"].as_str().unwrap_or(""), a["name"].as_str().unwrap_or("Moonlight")).map(|v| json!(v)),
            "remote.unpair" => crate::remote::unpair(&req("uuid")?).map(|v| json!(v)),
            "remote.login" => crate::remote::login(a["user"].as_str().unwrap_or(""), a["pass"].as_str().unwrap_or("")).map(|v| json!(v)),
            "moonlight.open" => Ok(json!(crate::remote::open_moonlight())),
            // ---- Nearby Share and Hearth Connect (hosts/hearth-nearby, hosts/hearth-connect), from Game Mode
            "linkapps.open" => crate::link_apps::open(a["app"].as_str().unwrap_or("")).map(|_| json!({"ok": true})),
            // ---- end of Nearby Share and Hearth Connect
            "moonlight.install" => crate::remote::install_moonlight().map(|v| json!(v)),
            // ---- Hearth's gaming apps (gaming_apps.rs): Controller Lab, Saves and Mods, opened on a game
            "gamingApps.open" => crate::gaming_apps::open(&req("app")?, a["game"].as_str(), crate::signin_handoff::game_mode()).map(|_| json!({"ok": true})),
            // ---- Hearth Mods in Game Mode (hearth_mods.rs): Hearth Mods' worker answers, off the bridge (Nexus can be slow)
            "mods.call" => {
                let name = req("name")?;
                if !crate::hearth_mods::allowed(&name) { return Err(format!("Game Mode can't ask Hearth Mods for \"{name}\".")); }
                let (args, start) = (a["args"].clone(), a["start"].as_bool().unwrap_or(true));
                crate::space::answer_later_to(self.cur_id.clone(), Some(self.cur_label.clone()), move || crate::hearth_mods::call(&name, &args, start));
                Ok(json!(DEFERRED))
            }
            // ---- Game Mode made of blocks (build-anything board 6): Describe it (your AI changes the page, through
            // hearth-layout) and Say it (your words heard), by desktop/shell/hearth-gm-blocks; answered when done.
            "gmblocks.describe" | "gmblocks.listen" => {
                let helper = paths::desktop_dir().join("shell/hearth-gm-blocks");
                let args: Vec<String> = if method == "gmblocks.listen" { vec!["listen".to_string()] } else {
                    vec!["describe".to_string(), a["page"].as_str().unwrap_or("home").chars().take(20).collect(),
                         a["text"].as_str().unwrap_or("").chars().take(1000).collect(), a["screen"].to_string()]
                };
                crate::space::answer_later_to(self.cur_id.clone(), Some(self.cur_label.clone()), move || {
                    let r: Vec<&str> = args.iter().map(|x| x.as_str()).collect();
                    helper_run(&helper, &r, &mut |_, _| {})
                });
                Ok(json!(DEFERRED))
            }
            // ---- end of Hearth's gaming apps
            // ---- Bazaar, Hearth OS's app store (bazaar.rs): Game Mode's menu › Apps
            "bazaar.open" => crate::bazaar::open(crate::signin_handoff::game_mode()),
            // ---- Hearth Theater (theater.rs): Game Mode's menu › Theater
            "theater.open" => crate::theater::open(crate::signin_handoff::game_mode()),
            // ---- Steam Game Mode (Experimental, steam_mode.rs, docs/STEAM-GAME-MODE.md): Settings › System
            "steamMode.status" => Ok(crate::steam_mode::status()),
            "steamMode.decky" => {
                let action = a["action"].as_str().unwrap_or("").to_string();
                if !crate::steam_mode::decky_action_ok(&action) { return Err("Unknown choice".into()); }
                // Downloads Decky Loader (and asks for an administrator's password): answered when done.
                crate::space::answer_later_to(self.cur_id.clone(), Some(self.cur_label.clone()), move || crate::steam_mode::decky(&action));
                Ok(json!(DEFERRED))
            }
            // Start in Steam Game Mode (per device, off by default; the session turns it off by itself when it fails)
            "steamMode.setDefault" => crate::steam_mode::set_default(a["on"].as_bool().unwrap_or(false)),
            // ---- end Steam Game Mode
            // ---- Which Game Mode (game_mode_choice.rs, docs/HEARTH-GAME-MODE.md): Settings › System › Game Mode.
            "gameMode.get" => crate::game_mode_choice::get(),
            "gameMode.set" => crate::game_mode_choice::set(a),
            "gameMode.setSteamGames" => crate::game_mode_choice::set_steam_games(a),
            // Why the last Steam game couldn't open in Steam Game Mode (the session came back here), once.
            "gameMode.notice" => crate::game_mode_choice::run(&["notice", "hearth"]),
            // Play on a Steam game in Hearth Game Mode, with "Play Steam games in Steam Game Mode" on: the one-shot request
            // for the session, then Hearth closes (the session opens Steam Game Mode for that game and comes back here
            // when it ends). Refused (the page then starts it here as before) when any of it doesn't hold.
            "gameMode.playSteam" => {
                let id = req("id")?;
                let app = crate::game_mode_choice::steam_app_id(&id).ok_or("Not a Steam game")?.to_string();
                let pc = self.profiles.can_play(Some(&id), chrono::Local::now(), 0.0);
                if pc["ok"] != true { return Err(pc["reason"].as_str().unwrap_or("Not now").to_string()); }
                let st = crate::game_mode_choice::get()?;
                crate::game_mode_choice::steam_game_ok(&st, crate::signin_handoff::game_mode())?;
                let run = std::path::PathBuf::from(std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into()));
                crate::game_mode_choice::write_steam_request(&run, &app)?;
                log(&format!("steam game: {id} opens in Steam Game Mode (back here when it ends)"));
                let emit = self.emit.clone();
                std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_millis(1200)); emit(json!({"type": "quit"})); });
                Ok(json!({"switching": true}))
            }
            // Switch now / Try Hearth Game Mode again: in Game Mode, Hearth closes properly and the session opens it; from a
            // Hearth window in Desktop Mode, through nimbus-mode (which closes Desktop Mode).
            "gameMode.switchNow" => {
                let to = crate::game_mode_choice::switch_target(a);
                if crate::signin_handoff::game_mode() { self.switch_game_mode(to); Ok(Value::Null) }
                else { crate::game_mode_choice::nimbus_mode(to).map(|_| Value::Null) }
            }
            "emu.status" => Ok(crate::emulators::status(&paths::home())),
            "emu.makeFolders" => crate::emulators::make_folders(&paths::home()).map(|p| json!(p)),
            "emu.install" => crate::emulators::install_retroarch().map(|_| json!(true)),
            // Downloads and installs (Epic and GOG through Hearth; Steam's in Steam)
            "library.downloads" => Ok(self.library.downloads()),
            "game.install" => {
                let id = req("id")?;
                // Steam games install without Steam's dialog (steam_ctl.rs): {silent, waiting}.
                if id.starts_with("steam:") { return self.library.install_steam(&id); }
                self.library.install(&id).map(|_| Value::Null)
            }
            "game.cancelInstall" => {
                let id = req("id")?;
                // Hearth's Steam client's download: out of its queue (what's downloaded is kept).
                if let Some(app) = steam_app(a) {
                    if let Ok(v) = crate::steam_engine::download_op("cancel", Some(app), None) {
                        if v["cancelled"] == true { self.library.scan(); (self.emit)(Bridge::event("library.changed", json!({}))); return Ok(json!({"ok": true})); }
                    }
                }
                if let Some(app) = id.strip_prefix("steam:").and_then(|a| a.parse::<u32>().ok()) {
                    if !crate::steam_ctl::cancel_pending(app) { return Err("Steam is downloading it already: cancel it in Steam (Manage in Steam).".into()); }
                    self.library.scan();
                    (self.emit)(Bridge::event("library.changed", json!({})));
                    return Ok(json!({"ok": true}));
                }
                let (ok, removed) = self.library.cancel_install(&id);
                if removed { (self.emit)(Bridge::event("install.done", self.library.install_done(&id, Some("cancelled"), None))); }
                Ok(json!({"ok": ok}))
            }
            // A Steam download of Hearth's Steam client (Open) is paused, resumed and moved in the engine's queue.
            "game.pauseInstall" | "game.resumeInstall" | "game.installFirst" if steam_app(a).is_some() => {
                let op = match method { "game.pauseInstall" => "pause", "game.resumeInstall" => "resume", _ => "move" };
                crate::steam_engine::download_op(op, steam_app(a), if op == "move" { Some("top") } else { None }).map(|_| json!({"ok": true}))
            }
            "game.pauseInstall" => Ok(json!({"ok": self.library.pause_install(&req("id")?)})),
            "game.resumeInstall" => Ok(json!({"ok": self.library.resume_install(&req("id")?)})),
            "game.installFirst" => Ok(json!({"ok": self.library.install_first(&req("id")?)})),
            // Up / down / top in the queue: Hearth's Steam client's downloads; Epic and GOG go to the top only.
            "game.moveInstall" => {
                let to = a["to"].as_str().unwrap_or("top");
                if steam_app(a).is_some() { return crate::steam_engine::download_op("move", steam_app(a), Some(to)).map(|_| json!({"ok": true})); }
                if to == "top" { return Ok(json!({"ok": self.library.install_first(&req("id")?)})); }
                Err("Only Steam downloads of Hearth's Steam client move up and down; Epic and GOG downloads can go first.".into())
            }
            // Pause / resume every download: Hearth's Steam client's queue and Hearth's own (Epic, GOG).
            "downloads.pauseAll" | "downloads.resumeAll" => {
                let pause = method == "downloads.pauseAll";
                let _ = crate::steam_engine::download_op(if pause { "pause" } else { "resume" }, None, None);
                let ids = self.library.queue.lock().unwrap().ids();
                for id in ids { if pause { self.library.pause_install(&id); } else { self.library.resume_install(&id); } }
                Ok(json!({"ok": true}))
            }
            // Settings › Library: automatic updates (off / idle / always) and the download speed limit (KB/s, 0 none).
            // A game page's beta branch and Workshop requests (Hearth's Steam client), answered when Steam has.
            "steam.engine.call" => {
                let args = a.clone();
                crate::watchdog::long_task();
                self.later(move || crate::steam_engine::game_call(&args))
            }
            // A Steam Cloud conflict answered on the page ({id, choice: local|cloud|both}); answered when the saves are done.
            "steam.cloudResolve" => {
                let app = req("id")?.strip_prefix("steam:").and_then(|a| a.parse::<u32>().ok()).ok_or("Not a Steam game.")?;
                let choice = req("choice")?;
                crate::watchdog::long_task();
                self.later(move || crate::steam_engine::cloud_resolve(app, &choice))
            }
            "steam.engine.config" => {
                if let Some(v) = a["autoUpdate"].as_str() { let v = crate::steam_engine::auto_update_setting(&json!(v)); io(self.library.store.update(|d| { d.insert("steamAutoUpdate".into(), json!(v)); }))?; }
                if let Some(k) = a["limitKBps"].as_u64() { io(self.library.store.update(|d| { d.insert("steamLimitKBps".into(), json!(k)); }))?; }
                crate::steam_engine::push_config(json!({"autoUpdate": self.library.steam_auto_update(), "limitKBps": self.library.steam_limit_kbps(), "gameRunning": self.library.running.is_some()}));
                Ok(json!({"autoUpdate": self.library.steam_auto_update(), "limitKBps": self.library.steam_limit_kbps()}))
            }
            "downloads.clearRecent" => { self.library.clear_recent(); Ok(json!({"ok": true})) }
            "steam.downloads" => { self.open_steam("steam://open/downloads"); Ok(json!({"ok": true})) }
            // Steam's window in front again (during a sign-in, after coming back to Hearth).
            "steam.showWindow" => { (self.host)("showSteam", &json!({"wait": 30, "why": "Steam's window button in Hearth"})); Ok(json!({"ok": true})) }
            "steam.signInCancel" => { crate::steam_ctl::cancel_sign_in(); (self.host)("comeBack", &Value::Null); Ok(json!({"ok": true})) }
            // Where Steam games install: Steam's libraries, and the one picked.
            "steam.libraries" => {
                let steam = crate::steam::steam_path(&self.library.home).ok_or("Steam isn't set up yet. Open Steam once, then try again.")?;
                let chosen = self.library.steam_library().unwrap_or_default();
                Ok(json!({"list": crate::steam_ctl::libraries_dto(&steam, &chosen), "chosen": chosen.to_string_lossy()}))
            }
            "steam.setLibrary" => {
                let path = req("path")?;
                let steam = crate::steam::steam_path(&self.library.home).ok_or("Steam isn't set up yet.")?;
                if !crate::steam::libraries(&steam).iter().any(|l| l.to_string_lossy() == path) { return Err("That folder isn't a Steam library.".into()); }
                io(self.library.store.update(|d| { d.insert("steamLibrary".into(), json!(path)); }))?;
                Ok(json!({"chosen": path}))
            }
            "game.uninstall" => {
                let id = req("id")?;
                // Steam games: deleted without Steam's dialog once Hearth's own confirmation was given (steam_ctl::uninstall:
                // never while Steam works on the game or it runs, only inside its Steam library). Answered later: Steam
                // may have to close first.
                if let Some(app) = id.strip_prefix("steam:") {
                    if self.library.running_id().as_deref() == Some(id.as_str()) || self.library.frozen.iter().any(|f| f.id == id) { return Err("Exit the game first.".into()); }
                    let app: u32 = app.parse().map_err(|_| "That isn't a Steam game.".to_string())?;
                    let title = self.library.games.get(&id).map(|g| g.title.clone()).unwrap_or_else(|| "the game".into());
                    let (home, on_demand) = (self.library.home.clone(), self.library.steam_on_demand());
                    let mode = self.library.steam_engine_mode();
                    crate::space::answer_later(self.cur_id.clone(), move || {
                        // Lightweight engine: Steam's engine removes it itself; otherwise as below, with the normal client's files.
                        if crate::steam_engine::uninstall(mode, app) {
                            crate::stores::notify(json!({"type": "internal", "what": "rescan", "reply": null}));
                            return Ok(json!({"steam": true, "silent": true, "lightweight": true, "engine": mode.name()}));
                        }
                        let was_running = crate::steam_ctl::uninstall(&home, app, &title)?;
                        // Steam was closed for it: back hidden, unless it only runs when needed.
                        if was_running && !on_demand { crate::steam::ensure_running_silent(&home); }
                        crate::stores::notify(json!({"type": "internal", "what": "rescan", "reply": null}));
                        Ok(json!({"steam": true, "silent": true}))
                    });
                    return Ok(json!(DEFERRED));
                }
                self.library.uninstall(&id)?;
                Ok(self.library.get(false))
            }
            // Library › Stores
            "accounts.status" => Ok(self.accounts_status()),
            "accounts.signIn" => {
                let store = req("store")?;
                // Steam: its own sign-in window, in front; Hearth only watches Steam's files to see when it's done
                // (steam_ctl::watch_sign_in). Hearth never signs in itself.
                if store == "steam" {
                    if !crate::steam::client_installed(&self.library.home) { return Err("Steam isn't installed on this device.".into()); }
                    crate::steam_ctl::watch_sign_in(&self.library.home);
                    self.open_steam("steam://open/main");
                    return Ok(json!({"ok": true, "watching": true}));
                }
                self.start_sign_in(&store)
            }
            // Game Mode: the sign-in opens in Desktop Mode (the page switches there right after this).
            "accounts.signInDesktop" => { crate::signin_handoff::write_request(&req("store")?)?; Ok(json!({"ok": true})) }
            // A windowed Hearth in Desktop Mode, after a sign-in: back to Game Mode.
            "session.gameMode" => crate::signin_handoff::back_to_game_mode().map(|_| Value::Null),
            "accounts.signOut" => { crate::stores::sign_out(&req("store")?)?; self.library.scan(); (self.emit)(Bridge::event("accounts.changed", json!({}))); Ok(Value::Null) }
            "accounts.refresh" => {
                let store = req("store")?;
                if store == "steam" {
                    // Library › Stores' Refresh: the installed games read again, and the owned list fetched even when
                    // it's fresh. Why it can't be fetched comes back as the error (the page shows it).
                    if !self.library.store.source_on("steam") { return Err("Steam games are turned off in Settings › Library.".into()); }
                    crate::stores::notify(json!({"type": "internal", "what": "rescan", "reply": null}));
                    crate::steam_owned::refresh(&self.library.home, true).map_err(|e| format!("Couldn't get your Steam games list: {e}"))?;
                    return Ok(json!({"ok": true}));
                }
                let s = crate::stores::STORES.into_iter().find(|x| *x == store).ok_or("Unknown store")?;
                crate::stores::refresh(s, self.library.accounts.clone(), json!({"id": self.cur_id, "to": self.cur_label}));
                Ok(json!(DEFERRED))
            }
            // ---- Game Mode › Store (storefront.rs): browsing the stores' public pages; buying happens on their own
            // pages (Steam's client, or the store window signed in with Library › Stores' sign-in), never in Hearth.
            "store.status" => {
                let (steam_name, _, _) = self.steam_account();
                Ok(crate::storefront::status(steam_name.is_some(), crate::steam::client_installed(&self.library.home)))
            }
            "store.home" => { let s = req("store")?; self.later(move || crate::storefront::home(&s)) }
            "store.search" => { let (s, q) = (req("store")?, a["q"].as_str().unwrap_or("").to_string()); self.later(move || crate::storefront::search(&s, &q)) }
            "store.details" => { let (s, id) = (req("store")?, req("id")?); self.later(move || crate::storefront::details(&s, &id)) }
            // Steam's own store or install dialog, in Steam's window (signed in already): steam://store/<appid>.
            "store.steam" => {
                let id: u64 = req("id")?.parse().map_err(|_| "That isn't a Steam game.".to_string())?;
                if !crate::steam::client_installed(&self.library.home) { return Err("Steam isn't installed on this device.".into()); }
                self.open_steam(&format!("steam://{}/{id}", if a["what"] == "install" { "install" } else { "store" }));
                Ok(json!({"ok": true}))
            }
            // GOG, Epic, Xbox: the store's page in the store window.
            "store.web" => crate::storefront::open_web(&req("store")?, &req("url")?, a["title"].as_str().unwrap_or("")).map(|_| json!({"ok": true})),
            "store.webClose" => { crate::storefront::close_web(); Ok(json!({"ok": true})) }
            // ---- end of Game Mode › Store
            // Pickers open off the bridge and answer later (picker.rs; the choice comes back to `picked`).
            "accounts.pickFolder" => {
                let cur = self.library.install_root().to_string_lossy().to_string();
                self.pick_later(method, a, crate::picker::Ask::Folder("Where should Hearth install games?".into(), cur))
            }
            // Settings › Import games, and removing the old system afterwards
            "import.status" => Ok(self.importer.status(self.pending_epic().len())),
            "import.scan" => self.importer.scan(self.pending_epic().len()),
            "import.start" => self.importer.start(&a["items"], a["mode"].as_str().unwrap_or("copy"), &self.library.install_root(), self.pending_epic().len()),
            "import.cancel" => Ok(self.importer.cancel(self.pending_epic().len())),
            "takeover.plan" => { let (st, n) = (self.importer.state.clone(), self.pending_epic().len()); self.later(move || crate::importer::takeover_plan_with(&st, n)) }
            "takeover.run" => self.importer.takeover_run(&a["remove"], a["windowsBoot"] != false, self.pending_epic().len()),
            // Move (Beta Experimental): copy, check every file, register, then delete the original (hearth-import).
            "import.move" => self.importer.start(&a["items"], "move", &self.library.install_root(), self.pending_epic().len()),
            // Make Hearth bigger (Beta Experimental): space from the other systems on Hearth's drive (hearth-space,
            // docs/MOVE-AND-GROW.md). Looking can take half a minute, so it answers from another thread.
            "space.status" => self.later(crate::space::status),
            "space.grow" => {
                let (from, gb) = (req("from")?, a["gb"].as_u64().unwrap_or(0));
                if a["dryRun"] == true {
                    self.later(move || crate::space::plan(&from, gb))
                } else { crate::space::grow(&from, gb, self.emit.clone()) }
            }
            "space.clearJournal" => crate::space::clear_journal(),
            // Settings › Storage (diskspace.rs, docs/STORAGE.md): drives, games by size, moving, clean up, low space.
            "diskspace.status" => {
                let (ctx, warn, want) = (crate::diskspace::ctx_from(&self.library), crate::diskspace::warn_settings(&self.library.store.data), a["scan"] == true);
                self.later(move || Ok(crate::diskspace::status(&ctx, warn, want)))
            }
            "diskspace.scan" => Ok(crate::diskspace::scan(crate::diskspace::ctx_from(&self.library))),
            "diskspace.move" => {
                let (id, to) = (req("id")?, req("to")?);
                let (ctx, on_demand) = (crate::diskspace::ctx_from(&self.library), self.library.steam_on_demand());
                self.later(move || crate::diskspace::start_move(ctx, &id, &to, on_demand))
            }
            "diskspace.cancel" => Ok(crate::diskspace::cancel()),
            "diskspace.cleanList" => { let ctx = crate::diskspace::ctx_from(&self.library); self.later(move || Ok(crate::diskspace::clean_list(&ctx))) }
            "diskspace.clean" => {
                let list = |k: &str| a[k].as_array().map(|v| v.iter().filter_map(|x| x.as_str().map(str::to_string)).collect::<Vec<_>>()).unwrap_or_default();
                let (keys, confirmed, ctx) = (list("keys"), list("confirmed"), crate::diskspace::ctx_from(&self.library));
                self.later(move || crate::diskspace::clean(&ctx, &keys, &confirmed))
            }
            "diskspace.low" => {
                let (ctx, warn) = (crate::diskspace::ctx_from(&self.library), crate::diskspace::warn_settings(&self.library.store.data));
                self.later(move || Ok(crate::diskspace::low(&ctx, warn)))
            }
            // Before an install: is the drive it goes to low on space?
            "diskspace.check" => {
                let id = req("id")?;
                let warn = crate::diskspace::warn_settings(&self.library.store.data);
                let dest = if id.starts_with("steam:") { self.library.steam_library() } else { Some(self.library.install_root()) };
                match dest { Some(d) => Ok(crate::diskspace::install_check(&d, warn)), None => Ok(json!({"low": false})) }
            }
            "diskspace.setWarn" => {
                let (on, gb) = (a["on"] != false, a["gb"].as_u64().unwrap_or(15).clamp(1, 500));
                io(self.library.store.update(|d| { d.insert("lowSpace".into(), json!({"on": on, "gb": gb})); }))?;
                Ok(json!({"on": on, "gb": gb}))
            }
            "art.status" => Ok(crate::artcache::status()),
            // Steam friends: who's online and what they're playing
            "steam.friends" => Ok(crate::friends::list(&self.library.home)),
            "friends.action" => {
                let r = crate::friends::action(a["platform"].as_str().unwrap_or(""), a["id"].as_str().unwrap_or(""), a["what"].as_str().unwrap_or(""), a["server"].as_str())?;
                if let Some(u) = r["open"].as_str() {
                    // Steam's chat or game in front of Hearth (it's a separate window in Game Mode), Steam started
                    // hidden first if it isn't running.
                    self.open_steam(u);
                }
                Ok(r)
            }
            // Game Mode: frame-rate limit, performance overlay, Quick Access over the game, open apps
            "perf.setFpsLimit" => {
                let fps = a["fps"].as_f64().unwrap_or(0.0).max(0.0).round() as u64;
                // Quick Access over a game with "Saved for <game> only": the limit is that game's (game options), and
                // your usual one comes back when it ends (after_events: per_game).
                if a["game"] == true {
                    if let Some(id) = self.library.running_id() {
                        let n = crate::gamescope::set_fps_limit(fps)?;
                        crate::game_options::set(&mut self.library.store, &id, &json!({"fpsLimit": n, "perfSaved": true}))?;
                        if self.per_game.is_none() { self.per_game = Some(self.library.store.data["fpsLimit"].as_u64().unwrap_or(0)); }
                        return Ok(json!({"fpsLimit": n, "game": id}));
                    }
                }
                let n = crate::gamescope::set_fps_limit(fps)?; io(self.library.store.update(|d| { d.insert("fpsLimit".into(), json!(n)); }))?; Ok(json!({"fpsLimit": n}))
            }
            "perf.setOverlay" => { let n = crate::gamescope::set_perf_overlay(a["level"].as_f64().unwrap_or(0.0).max(0.0).round() as u64)?; io(self.library.store.update(|d| { d.insert("perfOverlay".into(), json!(n)); }))?; Ok(json!({"perfOverlay": n})) }
            "overlay.settings" | "overlay.setGameBarButton" => Ok(self.overlay_settings()),
            // Quick glance (a short Guide press over a game: a thin bar for a few seconds; held: Quick Access).
            "overlay.setGlance" => {
                let on = a["on"] == true;
                io(self.library.store.update(|d| { d.insert("glance".into(), json!(on)); }))?;
                self.guide.tap_hold.store(on, std::sync::atomic::Ordering::SeqCst);
                Ok(self.overlay_settings())
            }
            // Quick replies in Quick Access › Friends over a game (Friends › Settings changes them).
            "overlay.setQuickReplies" => {
                let list: Vec<String> = a["list"].as_array().map(|l| l.iter().filter_map(|v| v.as_str()).map(|s| s.trim().chars().take(40).collect::<String>()).filter(|s| !s.is_empty()).take(6).collect()).unwrap_or_default();
                io(self.library.store.update(|d| { d.insert("quickReplies".into(), json!(list)); }))?;
                Ok(self.overlay_settings())
            }
            // Settings › You › Appearance › Quick Access style: the top dock or the classic side panel. Kept here as well
            // as in the page's own look settings, because Handheld Daemon's overlay app has storage of its own.
            "overlay.setQaStyle" => {
                let v = if a["style"] == "side" { "side" } else { "dock" };
                io(self.library.store.update(|d| { d.insert("qaStyle".into(), json!(v)); }))?;
                Ok(self.overlay_settings())
            }
            "overlay.setHoldView" => {
                let on = a["on"] == true;
                io(self.library.store.update(|d| { d.insert("holdView".into(), json!(on)); }))?;
                self.guide.hold_view.store(on, std::sync::atomic::Ordering::SeqCst);
                Ok(self.overlay_settings())
            }
            "overlay.screenshot" => {
                (self.host)("screenshot", &json!({"before": true}));
                let r = crate::gamescope::screenshot();
                (self.host)("screenshot", &json!({"before": false}));
                r
            }
            // ==== Hearth Recorder (hosts/hearth-recorder) from Quick Access › Now playing (ui/index.html recQam)
            "recorder.status" => recorder_cli(&["--status"]),
            "recorder.toggle" => self.later(|| recorder_cli(&["--toggle"])),
            "recorder.replay" => self.later(|| recorder_cli(&["--replay"])),
            "recorder.saveReplay" => self.later(|| recorder_cli(&["--save-replay"])),
            // ==== end of Hearth Recorder
            "screenshots.list" => Ok(json!({"dir": crate::gamescope::screenshot_dir().to_string_lossy(), "list": crate::gamescope::screenshots()})),
            "screenshots.delete" => { crate::gamescope::delete_screenshot(a["file"].as_str().unwrap_or(""))?; Ok(json!({"list": crate::gamescope::screenshots()})) }
            "apps.list" => Ok(if crate::gamescope::inside() { self.apps_list() } else { json!([]) }),
            "apps.focus" => { (self.host)("focusApp", &json!({"id": a["id"], "pid": a["pid"]})); Ok(Value::Null) }
            "apps.close" => {
                let pid = a["pid"].as_u64().unwrap_or(0);
                if pid == 0 || pid == std::process::id() as u64 { return Err("Hearth can't close itself here.".into()); }
                if self.library.game_pids().contains(&(pid as u32)) { return Ok(json!({"ok": self.library.close_running()})); }
                std::process::Command::new("kill").args(["-TERM", &pid.to_string()]).status().map_err(|e| format!("Couldn't close it: {e}"))?;
                Ok(json!({"ok": true}))
            }
            // A Hearth Store app opened from Game Mode (only these, with their own words): Quick settings › Storage opens
            // Hearth Cleanup's controller view on its list (docs/mockups/checklists/hearth-cleanup.md "Also in").
            "storeApp.open" => {
                let (prog, args): (&str, &[&str]) = match a["id"].as_str().unwrap_or("") {
                    "cleanup" => ("hearth-cleanup-app", &["--controller", "--page", "clean"]),
                    _ => return Err("Hearth doesn't know that app.".into()),
                };
                let home = std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_default();
                let store = home.join(".local/bin").join(prog);
                if !store.exists() {
                    return Ok(json!({"ok": false, "missing": true, "text": "Get Hearth Cleanup from the Hearth Store first."}));
                }
                std::process::Command::new(&store).args(args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().map(crate::procs::detach).map_err(|e| format!("Couldn't open it: {e}"))?;
                Ok(json!({"ok": true}))
            }
            // Game Mode's controller mouse (padmouse.rs): Quick Access › Controller mouse, or View + Menu.
            "pad.status" => Ok(json!({"connected": 0, "mouseMode": "off", "mouseOn": crate::padmouse::is_on()})),
            "pad.toggleMouse" => Ok(json!({"mouseOn": crate::padmouse::toggle()?})),
            "pad.setMouseMode" => Err("On Hearth OS the controller mouse is in Quick Access (or View + Menu together).".into()),
            // Settings › Controls: remapping (InputPlumber)
            "controller.status" => crate::guide::controller(&["status"]),
            "controller.set" => {
                let mut r = Value::Null;
                if !a["button"].is_null() { r = crate::guide::controller(&["set", &value_text(&a["button"]), &value_text(&a["to"])])?; }
                if !a["target"].is_null() { r = crate::guide::controller(&["type", &value_text(&a["target"])])?; }
                if r.is_null() { crate::guide::controller(&["status"]) } else { Ok(r) }
            }
            "controller.preset" => crate::guide::controller(&["preset", &req("name")?]),
            "controller.reset" => crate::guide::controller(&["reset"]),
            // ---- Accessibility (Settings › Accessibility: zoom, colour filters, screen reader; access.rs)
            // The on-screen keyboard (ui/osk/hearth-osk.js): Settings › Keyboard and learned words, shared with Desktop Mode.
            "osk.get" => Ok(crate::osk::get()),
            "osk.set" => crate::osk::set(&a["settings"]).map(|_| Value::Null),
            "osk.learn" => crate::osk::learn(&a["data"]).map(|_| Value::Null),
            "osk.clear" => crate::osk::clear().map(|_| Value::Null),
            // The on-screen keyboard over a game types through Hearth Input's virtual keyboard (input_map.rs).
            "osk.type" | "osk.key" => crate::input_map::call(method, a, None),
            "access.status" => crate::access::run(&["status"]),
            "access.set" => { let j = crate::access::set_args(a)?; crate::access::run(&["set", &j]) }
            "access.apply" => crate::access::run(&["apply", "game"]),
            // ---- end Accessibility
            // Settings › Default apps (desktop/shell/hearth-system, shared with Desktop Mode's page)
            "defaults.list" | "defaults.set" | "defaults.reset" => { let (m, a) = (method.to_string(), a.clone()); self.later(move || crate::defaults::call(&m, &a)) }
            // Is Handheld Daemon running, its controllers and power limit (Settings › Controls shows the way in).
            "hhd.status" => Ok(crate::hhd::status()),
            // Settings › Controls › Handheld Daemon: HHD's whole settings tree with its state, the state alone (the
            // page keeps current while it's open), and changes to any setting it shows (checked against the tree).
            // hhd.set answers with hhd.status, or with the new state when the page asks for it ("state": true).
            "hhd.settings" => crate::hhd::settings(),
            "hhd.state" => crate::hhd::state(),
            // From Quick Access › Performance while a game is in front ("game": true), a power setting is kept for
            // that game too (see game_power_set).
            "hhd.set" => {
                let key = req("key")?;
                if a["game"] == true && crate::hhd::game_power_key(&key) {
                    if let Some(id) = self.library.running_id() { return self.game_power_set(&id, &key, &a["value"]); }
                }
                if a["state"] == true { crate::hhd::write(&key, &a["value"]) } else { crate::hhd::set(&key, &a["value"]) }
            }
            // Settings › Updates: the new Hearth OS (on Anatase) as a clean install that keeps your games, from the
            // Bazzite-based one; and on the new one, Settings › System: the files put aside (~/.old-hearth-<date>).
            "newos.status" => self.later(|| Ok(crate::newos::status())),
            "newos.move" => crate::newos::start(self.emit.clone(), a["edition"].as_str().unwrap_or(crate::newos::MAIN), a["testing"] == true),
            "oldfiles.status" => Ok(crate::newos::old_files_status()),
            "oldfiles.delete" => { let name = req("name")?; self.later(move || crate::newos::delete(&name)) }
            "oldfiles.restore" => crate::newos::restore(&req("name")?, &req("item")?),
            // Web browsers: Hearth Browser (Hearth's own: Firefox, hearth_browser.rs) and Aloha (optional, downloaded
            // on the device)
            "browser.status" => Ok(self.browser_status()),
            "browser.act" => { self.browser_act(&req("action")?)?; Ok(self.browser_status()) }
            "browser.hearth" => {
                if a["action"] == "open" {
                    let url = a["url"].as_str().filter(|u| crate::beacon::valid_link(u));
                    crate::hearth_browser::open(url)?;
                    return Ok(json!(true));
                }
                if a["action"] == "default" { system::run("xdg-settings", &["set", "default-web-browser", "hearth-browser.desktop"]).map_err(|_| "Couldn't make it the default".to_string())?; }
                Ok(self.browser_status())
            }
            // Claude (Anthropic): Claude Desktop from Anthropic's repository and Claude Code with Anthropic's installer,
            // both put in your home folder by desktop/shell/hearth-claude (also Desktop Mode's Settings › Claude).
            "claude.status" => Ok(self.claude_status()),
            "claude.act" => { self.claude_act(&req("action")?)?; Ok(self.claude_status()) }
            // "Make Hearth my shell" (a Hearth session on the login screen)
            "shell.status" => Ok(shell_status()),
            "shell.register" => { shell_install(false)?; Ok(shell_status()) }
            "shell.unregister" => { let _ = std::fs::remove_file(paths::config_dir().join("app-path")); if std::path::Path::new(SESSION_FILE).exists() { shell_install(true)?; } Ok(shell_status()) }
            "shell.returnToDesktop" => {
                if crate::power::action("desktop", crate::gamescope::in_session())? {
                    let emit = self.emit.clone();
                    std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_millis(50)); emit(json!({"type": "quit"})); });
                }
                Ok(Value::Null)
            }
            "app.restart" => { (self.emit)(json!({"type": "restart"})); Ok(Value::Null) }
            "app.exportLogs" => export_logs(&self.version),
            "logs.save" => crate::logs::save(&self.version).map(|(p, _)| json!({"path": p.to_string_lossy()})),
            "logs.send" => crate::logs::send(&self.version),
            "logs.sendToDeveloper" => crate::logs::send_to_developer_note(&self.version, edition(), a["note"].as_str().unwrap_or("")),
            "game.resetPrefix" => {
                let id = req("id")?;
                let g = self.library.games.get(&id).cloned().ok_or("That game isn't in the library anymore.")?;
                if !(g.can_uninstall && (g.source == "epic" || g.source == "gog")) { return Err("This game doesn't have a Hearth Wine prefix.".into()); }
                if self.library.running_id().as_deref() == Some(id.as_str()) { return Err("Close the game first.".into()); }
                crate::stores::remove_prefix(g.source, id.split_once(':').map(|x| x.1).unwrap_or(""));
                Ok(json!({"ok": true}))
            }
            "profile.pickImage" => {
                let kind = req("kind")?;
                self.pick_later(method, a, crate::picker::Ask::File(if kind == "avatar" { "Choose a profile picture" } else { "Choose a background picture" }.into()))
            }
            "desktop.wallpaper" => Ok(json!({"wallpaper": crate::admin::desktop_wallpaper()})),
            "desktop.setWallpaper" => {
                if a["value"] == "profile" {
                    let f = crate::profile::image("background").ok_or("Choose a background picture in your profile first")?;
                    return Ok(json!({"wallpaper": crate::admin::set_desktop_wallpaper("", Some(&f))?}));
                }
                Ok(json!({"wallpaper": crate::admin::set_desktop_wallpaper(a["value"].as_str().unwrap_or(""), None)?}))
            }
            // Profiles: switching closes Steam, signs it in as theirs, puts their files out and restarts Hearth.
            "profiles.switch" => {
                let id = req("id")?;
                let to = self.profiles.find(&id).ok_or("No such profile")?;
                if self.library.running_id().is_some() { return Err("Close the game first".into()); }
                if self.profiles.restricted(&self.profiles.active()) && id != self.profiles.active() { self.need_pin()?; }
                log(&format!("profiles: switching to {}", to["name"]));
                (self.emit)(Bridge::event("profiles.switching", json!({"name": to["name"]})));
                crate::signins::backup("before switching profiles");
                crate::profiles::stop_steam();
                // The Steam account this profile used stays its own (Steam writes its files as it closes, so read after).
                let leaving = self.profiles.active();
                if let Some(acc) = crate::profiles::keep_steam_account(&self.profiles.list(), &leaving, crate::profiles::current_steam_account().as_deref()) {
                    if self.profiles.update(&leaving, &json!({"steam": acc})).is_ok() { log(&format!("profiles: {leaving} keeps Steam account {acc}")); }
                }
                // Theirs, or Steam's own sign-in for a profile that hasn't signed in yet (that account becomes theirs).
                crate::profiles::set_steam_account(to["steam"].as_str().unwrap_or(""));
                self.profiles.switch_to(&id)?;
                let _ = std::fs::write(picked_file(), "1");
                (self.emit)(json!({"type": "restart"}));
                Ok(json!(true))
            }
            "profiles.addSteam" => {
                let id = req("id")?;
                self.need_pin()?;
                let before: Vec<String> = crate::profiles::known_steam_accounts().iter().filter_map(|a| a["account"].as_str().map(str::to_lowercase)).collect();
                crate::profiles::stop_steam();
                crate::profiles::set_steam_account("");
                let _ = crate::steam::spawn(&self.library.home, "steam://open/main");
                // The account that signs in (within 10 minutes) is linked to the profile.
                std::thread::spawn(move || {
                    for _ in 0..300 {
                        std::thread::sleep(std::time::Duration::from_secs(2));
                        let now = crate::profiles::known_steam_accounts().into_iter().find(|a| a["account"].as_str().map(|x| !before.contains(&x.to_lowercase())).unwrap_or(false));
                        if let Some(acc) = now {
                            let mut ps = crate::profiles::Profiles::open(&paths::data_dir());
                            if ps.update(&id, &json!({"steam": acc["account"]})).is_ok() { log(&format!("profiles: linked Steam account {}", acc["account"])); }
                            crate::stores::notify(Bridge::event("profiles.changed", json!({})));
                            return;
                        }
                    }
                });
                Ok(json!(true))
            }
            // Hearth's own installer (live USB)
            "osinstall.status" => Ok(self.osinstall.status()),
            "osinstall.disks" => self.osinstall.disks(),
            "osinstall.check" => self.osinstall.check(a["part"].as_str(), a["disk"].as_str()),
            "osinstall.start" => self.osinstall.start(&a["plan"]),
            "osinstall.restart" => Ok(json!(self.osinstall.restart())),
            "osinstall.useMantel" => Ok(json!(crate::osinstall::handoff(true))),
            // The 1.1 USB installer (ui/installer.html)
            "osinstall.screen" => { crate::osinstall::screen(a["name"].as_str().unwrap_or("")); Ok(Value::Null) }
            "osinstall.tzGuess" => self.later(|| Ok(crate::osinstall::tz_guess())),
            "osinstall.rotate" => crate::osinstall::rotate(a["turn"].as_u64().unwrap_or(0) as u32).map(|_| Value::Null),
            "osinstall.poweroff" => Ok(json!(crate::osinstall::poweroff())),
            // Updates to the app itself
            // Hearth app updates without a system update (appchannel.rs, docs/APP-UPDATES.md): Settings › Updates.
            "appUpdates.status" => Ok(crate::appchannel::status()),
            "appUpdates.setMode" => {
                let m = crate::appchannel::Mode::parse(a["mode"].as_str().unwrap_or("")).ok_or("Unknown choice")?;
                crate::appchannel::set_mode(m)?;
                Ok(crate::appchannel::status())
            }
            "appUpdates.check" => {
                // In the background: the download can take minutes. Its progress comes as "appUpdates" events.
                let install = a["install"] == true || crate::appchannel::mode() == crate::appchannel::Mode::Auto;
                std::thread::spawn(move || { crate::appchannel::updater().check(install); });
                Ok(crate::appchannel::status())
            }
            "appUpdates.useBuiltin" => { crate::appchannel::use_builtin()?; Ok(crate::appchannel::status()) }
            // Hearth starts again (the session's watchdog starts the chosen version: an update, or the built-in one).
            "appUpdates.restart" => { (self.emit)(json!({"type": "restart"})); Ok(Value::Null) }
            "update.status" => Ok(self.app_updates.status(self.auto_update())),
            "update.check" => Ok(self.app_updates.check(self.auto_update())),
            "update.download" => Ok(self.app_updates.download(self.auto_update())),
            "update.install" => { self.app_updates.install()?; (self.emit)(json!({"type": "restart"})); Ok(Value::Null) }
            "logs.setAutoReport" => { let on = a["on"] == true; io(self.library.store.update(|d| { d.insert("autoReportStuck".into(), json!(on)); }))?; crate::watchdog::set_auto_send(on); Ok(json!(on)) }
            "update.setAuto" => { io(self.library.store.update(|d| { d.insert("autoUpdateCheck".into(), json!(a["on"] == true)); }))?; Ok(self.app_updates.status(self.auto_update())) }
            // Settings › Display
            "display.get" => Ok(self.display_get()),
            "display.setMode" => {
                let (w, h, hz) = (a["w"].as_f64().unwrap_or(0.0).round() as u32, a["h"].as_f64().unwrap_or(0.0).round() as u32, a["hz"].as_f64().unwrap_or(0.0));
                if w == 0 || h == 0 || hz <= 0.0 { return Err("Pick a resolution and refresh rate".into()); }
                if crate::display::set_mode(w, h, hz, self.zoom_pct())? {
                    // New gamescope options take effect when Game Mode starts again.
                    let mut d = self.display_get(); d["restarting"] = json!(true);
                    self.restart_game_mode();
                    return Ok(d);
                }
                Ok(self.display_get())
            }
            // A new Game Mode mode on trial: keep it, or go back now (Game Mode restarts).
            "display.keep" => { crate::display::keep(); Ok(self.display_get()) }
            // Game Mode's own appearance and button swaps, kept in a file as well as in WebKit's localStorage (ui/index.html
            // uiPrefsLoad; docs/SETTINGS-PERSISTENCE.md). Only short string values; merged, so other keys stay.
            // Its blocks (nimbus.gmblocks) are the one block format's once they've moved there (blocks.json, the Mantel
            // overhaul's item 22): read from it, and a change written to it as well (gm_blocks_file.rs).
            "uiprefs.get" => {
                let mut v = crate::settings_file::read_json(&paths::config_dir().join("game-mode-ui.json"));
                crate::gm_blocks_file::overlay(&mut v, &crate::gm_blocks_file::blocks_path());
                Ok(v)
            }
            "uiprefs.set" => {
                let ch: serde_json::Map<String, Value> = a["values"].as_object().cloned().unwrap_or_default().into_iter()
                    .filter(|(k, v)| k.starts_with("nimbus.") && k.len() < 60 && v.as_str().map(|s| s.len() < 64 << 10).unwrap_or(false)).collect();
                if let Some(gm) = ch.get("nimbus.gmblocks").and_then(Value::as_str) {
                    crate::gm_blocks_file::write_through(&crate::gm_blocks_file::blocks_path(), gm);
                }
                crate::settings_file::merge_json(&paths::config_dir().join("game-mode-ui.json"), &ch).map(Value::Object).map_err(|e| e.to_string())
            }
            "display.revertedDismiss" => { crate::display::dismiss_reverted(); Ok(self.display_get()) }
            "display.retry" => {
                if crate::display::retry_reverted() { self.restart_game_mode(); }
                Ok(self.display_get())
            }
            "display.revert" => {
                if crate::display::revert() { self.restart_game_mode(); }
                Ok(self.display_get())
            }
            "display.setScale" => {
                let pct = a["v"].as_f64().unwrap_or(0.0).round() as u32;
                if let Some(z) = crate::display::set_scale(pct, self.zoom_pct())? {
                    io(self.library.store.update(|d| { d.insert("uiScale".into(), json!(z)); }))?;
                    (self.zoom)(z);
                }
                Ok(self.display_get())
            }
            "game.info" => {
                let id = req("id")?;
                let g = self.library.games.get(&id).cloned().ok_or("That game isn't in the library anymore.")?;
                let home = paths::home();
                let ach = if let Some(app) = id.strip_prefix("steam:") { crate::gameinfo::achievements(&home, app) } else { Value::Null };
                Ok(json!({"protondb": crate::gameinfo::protondb(&id, &g.title, g.source), "achievements": ach}))
            }
            // Hearth Games stage two (1.13, game_extras.rs): a game's cloud saves and DLC. Slow ones are answered later.
            "game.saves" => {
                let id = req("id")?;
                let g = self.library.games.get(&id).cloned().ok_or("That game isn't in the library anymore.")?;
                let on = crate::game_options::get(&self.library.store, &id)["cloudSaves"] != false;
                self.later(move || Ok(crate::game_extras::saves(&g, on)))
            }
            "game.setCloudSaves" => {
                let id = req("id")?;
                if !self.library.games.contains_key(&id) { return Err("That game isn't in the library anymore.".into()); }
                crate::game_options::set(&mut self.library.store, &id, &json!({"cloudSaves": a["on"] == true}))?;
                Ok(json!({"on": a["on"] == true}))
            }
            // Sharper graphics (vkbasalt.rs): a game's switch, strength, SMAA and colour boost (off unless turned on), and
            // the launch options to copy for Steam and Faugus Launcher's own games. Reading them writes nothing.
            "game.vkbasalt" => {
                let id = req("id")?;
                if !self.library.games.contains_key(&id) { return Err("That game isn't in the library anymore.".into()); }
                Ok(crate::vkbasalt::status(&id, &crate::game_options::get(&self.library.store, &id)["vkbasalt"], &paths::config_dir()))
            }
            "game.setVkbasalt" => {
                let id = req("id")?;
                if !self.library.games.contains_key(&id) { return Err("That game isn't in the library anymore.".into()); }
                let mut patch = serde_json::Map::new();
                for k in ["on", "strength", "smaa", "vibrance", "key"] { if !a[k].is_null() { patch.insert(k.into(), a[k].clone()); } }
                let patch = crate::vkbasalt::clean(&Value::Object(patch));
                if patch.is_empty() { return Err("Nothing to change.".into()); }
                crate::game_options::set(&mut self.library.store, &id, &json!({"vkbasalt": patch}))?;
                let s = crate::game_options::get(&self.library.store, &id)["vkbasalt"].clone();
                // The conf is made from what's saved now (the next start writes it too, if this one couldn't).
                if s["on"] == true {
                    if let Err(e) = crate::vkbasalt::write_conf(&crate::vkbasalt::conf_path(&paths::config_dir(), &id), &s) { log(&format!("vkbasalt: {id}: {e}")); }
                }
                Ok(crate::vkbasalt::status(&id, &s, &paths::config_dir()))
            }
            "vkbasalt.info" => Ok(crate::vkbasalt::info(&paths::config_dir())),
            "vkbasalt.shared" => crate::vkbasalt::write_shared(&paths::config_dir()),
            "game.syncSaves" => {
                let (id, dir) = (req("id")?, req("direction")?);
                let g = self.library.games.get(&id).cloned().ok_or("That game isn't in the library anymore.")?;
                crate::watchdog::long_task();
                self.later(move || crate::game_extras::sync_now(&g, &dir))
            }
            "game.dlc" => {
                let id = req("id")?;
                let g = self.library.games.get(&id).cloned().ok_or("That game isn't in the library anymore.")?;
                self.later(move || crate::game_extras::dlc(&g))
            }
            "game.installDlc" => {
                let id = req("id")?;
                let g = self.library.games.get(&id).cloned().ok_or("That game isn't in the library anymore.")?;
                let want: Vec<String> = a["dlc"].as_str().filter(|d| !d.is_empty()).map(|d| vec![d.to_string()]).unwrap_or_default();
                self.later(move || crate::game_extras::install_dlc(&g, want))
            }
            "game.uninstallDlc" => {
                let (id, dlc) = (req("id")?, req("dlc")?);
                let g = self.library.games.get(&id).cloned().ok_or("That game isn't in the library anymore.")?;
                self.later(move || crate::game_extras::uninstall_dlc(&g, &dlc))
            }
            "game.options.get" => self.game_options(&req("id")?),
            // Beacon (beacon.rs): the mod a game starts with (saved in Beacon), and Beacon's own window.
            "beacon.selectMod" => {
                let m = a["mod"].as_str().filter(|m| !m.is_empty() && *m != "@none");
                self.library.beacon_select_mod(&req("id")?, m)
            }
            "beacon.open" => self.library.beacon_open().map(|_| json!({"ok": true})),
            // Beacon's screens in Hearth (Game setup, Mods, the Beacon tab): beacon.rs checks everything and runs Beacon
            // off this thread.
            m if m.starts_with("beacon.") => { let id = self.cur_id.clone(); crate::beacon::bridge_call(self, m, a, id) }
            "game.options.set" => { let id = req("id")?; crate::game_options::set(&mut self.library.store, &id, &a["options"])?; self.game_options(&id) }
            "game.launch" => {
                let id = req("id")?;
                // Parental controls: allowed games and play time a day.
                let pc = self.profiles.can_play(Some(&id), chrono::Local::now(), 0.0);
                if pc["ok"] != true { return Err(pc["reason"].as_str().unwrap_or("Not now").to_string()); }
                // Beacon's games: "mod" plays with that mod this time ("@none": without mods).
                let m = a["mod"].as_str().map(|m| if m == "@none" { "" } else { m });
                let r = self.library.launch_with(&id, m)?;
                if let Some(url) = r["stream"].as_str() { (self.stream)(Some((url, r["title"].as_str().unwrap_or("Xbox Cloud Gaming")))); }
                (self.emit)(Bridge::event("quickResume", self.library.quick_state()));
                if r["resumed"] == true { (self.host)("resumeGame", &Value::Null); }
                Ok(json!({"tracked": r["tracked"], "resumed": r["resumed"] == true, "expired": r["expired"], "cloudConflict": r["cloudConflict"]}))
            }
            // Quick Resume: games put aside stay frozen in memory and carry on where they were
            "game.quickResume" => {
                let id = req("id")?;
                let pc = self.profiles.can_play(Some(&id), chrono::Local::now(), 0.0);
                if pc["ok"] != true { return Err(pc["reason"].as_str().unwrap_or("Not now").to_string()); }
                self.library.quick_resume(&id)?;
                (self.host)("resumeGame", &Value::Null);
                let st = self.library.quick_state();
                (self.emit)(Bridge::event("quickResume", st.clone()));
                Ok(st)
            }
            "game.putAside" => {
                // Only ever on a choice in Quick Access (asked first there): what chose it, for Send logs.
                log(&format!("quick resume: put aside asked for by the page: {}", a["why"].as_str().map(|w| w.chars().take(600).collect::<String>()).unwrap_or_else(|| "no reason given".into())));
                self.library.freeze_running()?;
                (self.host)("comeBack", &Value::Null);
                let st = self.library.quick_state();
                (self.emit)(Bridge::event("quickResume", st.clone()));
                Ok(st)
            }
            "game.quickClose" => {
                let dto = self.library.close_frozen(&req("id")?)?;
                let st = self.library.quick_state();
                (self.emit)(Bridge::event("quickResume", st.clone()));
                Ok(json!({"state": st, "game": dto}))
            }
            "quickResume.set" => {
                let on = a["on"] != false;
                io(self.library.store.update(|d| { d.insert("quickResume".into(), json!(on)); }))?;
                Ok(self.library.quick_state())
            }
            // Turned off with the games kept (hibernation: memory saved to the drive), the closest Linux gets to
            // Xbox's Quick Resume surviving a power-off.
            "power.hibernateStatus" => Ok(crate::power::hibernate_status()),
            "power.hibernateSetup" => { crate::admin::run(&["hibernate-setup"], None, &mut |_| {})?; Ok(crate::power::hibernate_status()) }
            "game.close" => {
                if self.library.running.as_ref().map(|r| r.cloud).unwrap_or(false) {
                    (self.stream)(None);
                    let e = self.library.exited();
                    (self.emit)(e);
                    return Ok(json!({"ok": true}));
                }
                Ok(json!({"ok": self.library.close_running()}))
            }
            "game.pause" => {
                if self.library.running.as_ref().map(|r| r.cloud).unwrap_or(false) { return Err("Cloud games can't be paused here: pause from the game's own menu.".into()); }
                Ok(json!({"paused": self.library.pause()?}))
            }
            "game.unpause" => { self.library.resume(); Ok(json!({"paused": false})) }
            "library.addManual" => match a["path"].as_str() {
                Some(p) if !p.is_empty() => self.add_manual(p),
                _ => self.pick_later(method, a, crate::picker::Ask::File("Choose a game: a program, AppImage, .desktop file or Windows .exe".into())),
            },
            "library.remove" => {
                let id = req("id")?;
                io(self.library.store.update(|d| {
                    for list in ["manual"] { if let Some(a) = d.get_mut(list).and_then(|v| v.as_array_mut()) { a.retain(|m| m["id"] != id.as_str()); } }
                    for list in ["favorites", "hidden"] { if let Some(a) = d.get_mut(list).and_then(|v| v.as_array_mut()) { a.retain(|m| m != id.as_str()); } }
                    if let Some(st) = d.get_mut("stats").and_then(|v| v.as_object_mut()) { st.remove(&id); }
                }))?;
                self.library.scan();
                Ok(Value::Null)
            }
            // The top bar and Quick Access
            "sys.status" => Ok(system::status(self.max_volume())),
            "radios.set" => {
                let on = a["on"].as_bool().unwrap_or(false);
                if a["kind"] == "wifi" { system::wifi::set_radio(on)?; } else { system::bt::set_power(on)?; }
                Ok(system::status(self.max_volume()))
            }
            "airplane.set" => { system::set_airplane(a["on"].as_bool().unwrap_or(false))?; Ok(system::status(self.max_volume())) }
            // Scanning (up to 30 s) and connecting (up to 45 s) run off the bridge and answer when done: under it, every
            // other request waited, and the fail-safe stopped nmcli at 15 s (slow networks never connected).
            "wifi.scan" => { let t = system::take_turn(&system::WIFI_BUSY).ok_or(WIFI_BUSY_TEXT)?; self.later(move || { let _t = t; system::wifi::scan() }) }
            "wifi.connect" => {
                let (ssid, pw) = (req("ssid")?, a["password"].as_str().filter(|p| !p.is_empty()).map(str::to_string));
                let t = system::take_turn(&system::WIFI_BUSY).ok_or(WIFI_BUSY_TEXT)?;
                self.later(move || { let _t = t; Ok(system::wifi::connect(&ssid, pw.as_deref())) })
            }
            "wifi.disconnect" => system::wifi::disconnect().map(|_| Value::Null),
            "wifi.forget" => system::wifi::forget(&req("ssid")?).map(|_| Value::Null),
            "audio.setVolume" => system::audio::set_volume(a["v"].as_f64().unwrap_or(0.0).round().max(0.0) as u32, self.max_volume()).map(|_| Value::Null),
            "audio.setMute" => system::audio::set_mute(a["m"].as_bool().unwrap_or(false)).map(|_| Value::Null),
            "display.setBrightness" => system::set_brightness(a["v"].as_f64().unwrap_or(0.0).round().max(0.0) as u32).map(|_| Value::Null),
            // Settings › Sign-in
            "login.get" => Ok(crate::admin::login()),
            "login.setAutologin" => { crate::admin::run(&["autologin", if a["on"] == true { "on" } else { "off" }], None, &mut |_| {})?; Ok(crate::admin::login()) }
            "login.setStartMode" => crate::admin::set_start_mode(&req("mode")?),
            "login.desktop" => Ok(crate::admin::desktop()),
            "login.setDesktop" => crate::admin::set_desktop(&req("desktop")?),
            "login.setLockOnWake" => crate::admin::set_lock_on_wake(a["on"] == true),
            "login.setHostname" => { crate::admin::run(&["hostname", req("name")?.trim()], None, &mut |_| {})?; Ok(crate::admin::login()) }
            "login.password" => { crate::admin::run(&["password"], Some(&format!("{}\n", json!({"old": req("old")?, "new": req("new")?}))), &mut |_| {})?; Ok(json!({"ok": true})) }
            "login.unlock" => Ok(json!({"ok": crate::admin::check_password(a["password"].as_str().unwrap_or(""))})),
            // Settings › Updates (Hearth OS itself)
            "xodus.status" => Ok(self.xodus.status(true)),
            "xodus.install" => {
                if let Some(f) = a["folder"].as_str() { crate::xodus::set_folder(f)?; }
                Ok(self.xodus.install(self.emit.clone()))
            }
            "xodus.places" => Ok(json!(crate::xodus::places())),
            "xodus.setFolder" => { crate::xodus::set_folder(a["folder"].as_str().unwrap_or(""))?; Ok(self.xodus.status(false)) }
            "xodus.signInDesktop" => { crate::xodus::open_in_desktop()?; Ok(json!({})) }
            "xodus.remove" => { crate::xodus::remove()?; self.library.scan(); Ok(self.xodus.status(false)) }
            // Hearth Recomps (recomps.rs, docs/RECOMPS.md): native PC ports of console games, from their GitHub releases.
            "recomps.list" => { self.recomps.check_updates(false, self.emit.clone()); Ok(self.recomps.list()) }
            "recomps.details" => { let (id, fresh) = (req("id")?, a["fresh"] == true); self.later(move || crate::recomps::Recomps::details(&id, fresh)) }
            "recomps.install" => self.recomps.install(&req("id")?, a["tag"].as_str().map(str::to_string), a["asset"].as_str().map(str::to_string), a["place"].as_str().map(str::to_string), self.emit.clone()),
            "recomps.cancel" => { self.recomps.cancel(&req("id")?); Ok(json!({})) }
            "recomps.uninstall" => { let kept = crate::recomps::uninstall(&req("id")?, a["keep"] == true)?; self.library.scan(); Ok(json!({"backup": kept})) }
            "recomps.places" => Ok(json!(crate::recomps::places())),
            "recomps.pickGame" => self.pick_later(method, a, crate::picker::Ask::File("Choose your copy of the game (a ROM or disc image you made from your own game)".into())),
            "recomps.useGame" => self.recomps.set_game(&req("id")?, &req("path")?, a["anyway"] == true, self.emit.clone()),
            "recomps.adopt" => self.pick_later(method, a, crate::picker::Ask::Folder("Choose the folder the port is in".into(), paths::home().to_string_lossy().to_string())),
            "recomps.exes" => crate::recomps::exe_choices(&req("id")?),
            "recomps.setExe" => { let s = crate::recomps::set_exe(&req("id")?, &req("exe")?)?; self.library.scan(); Ok(s) }
            "recomps.skip" => crate::recomps::set_skip(&req("id")?, a["tag"].as_str()),
            "recomps.pin" => crate::recomps::set_pin(&req("id")?, a["tag"].as_str()),
            "recomps.shortcut" => Ok(json!({"on": crate::recomps::set_shortcut(&req("id")?, a["on"] == true)?})),
            "recomps.backup" => { let id = req("id")?; self.later(move || crate::recomps::backup(&id).map(|f| json!({"file": f}))) }
            "recomps.hide" => { crate::recomps::set_hidden(&req("id")?, a["on"] == true)?; Ok(json!({})) }
            "recomps.addCustom" => { let (r, t) = (req("repo")?, a["title"].as_str().map(str::to_string)); self.later(move || crate::recomps::add_custom(&r, t.as_deref())) }
            "recomps.removeCustom" => { crate::recomps::remove_custom(&req("id")?)?; Ok(json!({})) }
            "recomps.checkUpdates" => { self.recomps.check_updates(true, self.emit.clone()); Ok(json!({})) }
            // Battle.net (battlenet.rs): one-press setup through Faugus Launcher (or Hearth's own prefix); you sign in in Battle.net's own window.
            "battlenet.status" => Ok(self.battlenet.status()),
            "battlenet.install" => Ok(self.battlenet.install(self.emit.clone())),
            "battlenet.signInDesktop" => { crate::battlenet::open_in_desktop()?; Ok(json!({})) }
            "battlenet.remove" => {
                if self.battlenet.state.lock().unwrap()["busy"] == true { return Err("Battle.net is still being set up".into()); }
                crate::battlenet::remove()?; self.library.scan(); Ok(self.battlenet.status())
            }
            // Which engine draws Hearth: Chromium (the Electron window app; automatic on Nvidia) or WebKit (renderer.rs).
            "display.renderer" => {
                if let Some(v) = a["set"].as_str() { crate::renderer::set(v)?; }
                // One start only with another engine: the Qt renderer's "Open in the web renderer" ("web").
                if let Some(v) = a["once"].as_str() { crate::renderer::set_once(v)?; }
                Ok(crate::renderer::status())
            }
            // Nvidia: how Hearth draws (fast, the default on newer drivers, or compatible if fast draws a black window).
            "display.nvidiaDrawing" => {
                let f = crate::paths::config_dir().join("nvidia-drawing");
                if let Some(v) = a["set"].as_str() {
                    if !["fast", "compatible", "auto"].contains(&v) { return Err("Unknown choice".into()); }
                    let _ = std::fs::create_dir_all(crate::paths::config_dir());
                    if v == "auto" { let _ = std::fs::remove_file(&f); } else { crate::settings_file::write_text(&f, v).map_err(|e| e.to_string())?; }
                }
                let pick = std::fs::read_to_string(&f).unwrap_or_default().trim().to_string();
                Ok(json!({"pick": if pick.is_empty() { "auto".to_string() } else { pick }, "fast": std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none()}))
            }
            // Couch Co-op: several players on this screen, each with their own controller and copy of the game.
            "coop.check" => crate::multiplay::ask(crate::multiplay::COOP, &["check"]),
            "coop.pads" => crate::multiplay::ask(crate::multiplay::COOP, &["pads"]),
            "coop.games" => crate::multiplay::ask(crate::multiplay::COOP, &["games"]),
            "coop.profiles" => crate::multiplay::ask(crate::multiplay::COOP, &["profiles"]),
            "coop.setName" => {
                let seat = a["seat"].as_u64().unwrap_or(0).to_string();
                crate::multiplay::ask(crate::multiplay::COOP, &["profile-set", "--seat", &seat, "--name", a["name"].as_str().unwrap_or("")])
            }
            "coop.status" => crate::multiplay::ask(crate::multiplay::COOP, &["status"]),
            // "Player N, press A": the next controller with a button pressed (as the event coop.pad.done).
            "coop.waitButton" => {
                let exclude: Vec<String> = a["exclude"].as_array().map(|l| l.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
                let mut args = vec!["wait-button".to_string(), "--timeout".into(), a["timeout"].as_u64().unwrap_or(20).to_string()];
                if !exclude.is_empty() { args.push("--exclude".into()); args.push(exclude.join(",")); }
                crate::multiplay::spawn_job("coop.pad", crate::multiplay::COOP, args, self.emit.clone(), None);
                Ok(Value::Null)
            }
            "coop.start" => {
                let pads: Vec<String> = a["pads"].as_array().map(|l| l.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
                if pads.len() < 2 { return Err("Couch Co-op needs at least two players.".into()); }
                let args = vec!["start".to_string(), "--game".into(), req("game")?, "--players".into(), pads.len().to_string(),
                                "--pads".into(), pads.join(","), "--layout".into(), a["layout"].as_str().unwrap_or("auto").to_string()];
                let host = self.host.clone();
                crate::multiplay::spawn_job("coop.start", crate::multiplay::COOP, args, self.emit.clone(), Some(Box::new(move |v: &Value| {
                    let pid = v["labwcPid"].as_u64().or(v["containerPid"].as_u64()).unwrap_or(0);
                    host("showPid", &json!({"pid": pid}));
                })));
                Ok(Value::Null)
            }
            // Back to the split screen from Hearth.
            "coop.show" => {
                let st = crate::multiplay::ask(crate::multiplay::COOP, &["status"])?;
                if st["running"] != true { return Err("Couch Co-op isn't running.".into()); }
                (self.host)("showPid", &json!({"pid": st["labwcPid"].as_u64().or(st["containerPid"].as_u64()).unwrap_or(0)}));
                Ok(st)
            }
            "coop.stop" => { let r = crate::multiplay::ask(crate::multiplay::COOP, &["stop"])?; (self.host)("comeBack", &Value::Null); Ok(r) }
            // Multi-seat: a separate Game Mode on each screen, for other people with their own accounts.
            "seats.scan" => crate::multiplay::ask(crate::multiplay::SEATS, &["scan"]),
            "seats.plan" => crate::multiplay::ask(crate::multiplay::SEATS, &["plan"]),
            "seats.status" => crate::multiplay::ask(crate::multiplay::SEATS, &["status"]),
            "seats.start" => crate::multiplay::ask(crate::multiplay::SEATS, &["start"]),
            // Game Mode starts again to share the screens out (or to stop sharing them): the session's next round
            // (signing out instead left you at the sign-in screen without automatic sign-in).
            "seats.restartGameMode" => { self.restart_game_mode(); Ok(Value::Null) }
            // First-time setup finished (ui setupFinish): Hearth leaves and the session opens its Game Mode, which is
            // Steam Game Mode on Hearth OS (or Desktop Mode with the reason, when Steam Game Mode can't start).
            "session.restartGameMode" => { self.restart_game_mode(); Ok(Value::Null) }
            "seats.stop" => crate::multiplay::ask(crate::multiplay::SEATS, &["stop"]),
            "seats.assignPad" => {
                let seat = a["seat"].as_u64().unwrap_or(1).to_string();
                crate::multiplay::ask(crate::multiplay::SEATS, &["assign-pad", "--pad", &req("pad")?, "--seat", &seat])
            }
            "seats.setup" => {
                let mut args = vec!["setup".to_string(), "--seats".into(), a["layout"].to_string()];
                if a["start"] == true { args.push("--start".into()); }
                crate::multiplay::spawn_job("seats.setup", crate::multiplay::SEATS, args, self.emit.clone(), None);
                Ok(Value::Null)
            }
            "seats.remove" => {
                let mut args = vec!["remove".to_string()];
                if a["deleteUsers"] == true { args.push("--delete-users".into()); }
                crate::multiplay::spawn_job("seats.remove", crate::multiplay::SEATS, args, self.emit.clone(), None);
                Ok(Value::Null)
            }
            // "Player N, press A on your controller" (as the event seats.pad.done {pad}).
            "seats.waitButton" => {
                let exclude: Vec<String> = a["exclude"].as_array().map(|l| l.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
                let mut args = vec!["wait-button".to_string(), "--timeout".into(), a["timeout"].as_u64().unwrap_or(20).clamp(1, 120).to_string()];
                if !exclude.is_empty() { args.push("--exclude".into()); args.push(exclude.join(",")); }
                crate::multiplay::spawn_job("seats.pad", crate::multiplay::SEATS, args, self.emit.clone(), None);
                Ok(Value::Null)
            }
            // Streamed players (Beta Experimental): their Sunshine's address, paired devices and Moonlight's PIN.
            "seats.streamInfo" => crate::multiplay::ask(crate::multiplay::SEATS, &["stream-info"]),
            "seats.pair" => {
                // Sunshine holds the answer until Moonlight finishes pairing, so this runs as a job (seats.pair.done).
                let mut args = vec!["stream-pair".to_string(), "--seat".into(), a["seat"].as_u64().unwrap_or(0).to_string(), "--pin".into(), req("pin")?];
                if let Some(n) = a["name"].as_str().filter(|n| !n.is_empty()) { args.push("--name".into()); args.push(n.to_string()); }
                crate::multiplay::spawn_job("seats.pair", crate::multiplay::SEATS, args, self.emit.clone(), None);
                Ok(Value::Null)
            }
            "seats.unpair" => {
                let seat = a["seat"].as_u64().unwrap_or(0).to_string();
                crate::multiplay::ask(crate::multiplay::SEATS, &["stream-unpair", "--seat", &seat, "--uuid", &req("uuid")?])
            }
            // Split screen sound: a player's volume, or only player 1's sound.
            "seats.audio" => {
                let mut args: Vec<String> = vec!["audio".into()];
                if let (Some(seat), Some(vol)) = (a["seat"].as_u64(), a["volume"].as_u64()) {
                    args.extend(["--seat".to_string(), seat.to_string(), "--volume".to_string(), vol.min(100).to_string()]);
                }
                if let Some(on) = a["onlyP1"].as_bool() { args.extend(["--only-p1".to_string(), if on { "on" } else { "off" }.to_string()]); }
                let refs: Vec<&str> = args.iter().map(String::as_str).collect();
                crate::multiplay::ask(crate::multiplay::SEATS, &refs)
            }
            "system.update.status" => Ok(self.updates.refresh()),
            "system.update.check" => Ok(self.updates.start(false, self.emit.clone())),
            "system.update.install" => Ok(self.updates.start(true, self.emit.clone())),
            "system.update.rollback" => self.updates.rollback(),
            // Settings › Updates & Recovery (Dragonfire look): Hearth Recovery opens once at the next start
            // (hearth-admin recovery-next-start, which runs hearth-recovery --next-start); the page restarts after.
            "system.recovery.nextStart" => { crate::admin::run(&["recovery-next-start"], None, &mut |_| {})?; Ok(json!({"ok": true})) }
            // Hearth OS on Peppermint's writable system (hearth-unlock): its status, and Settings' switch (on/off from the
            // next restart), Turn back on after a safe start, Try again (packages put back in the background), the notice.
            "system.unlock.status" => Ok(crate::admin::unlock_status()),
            "system.unlock.set" => {
                let act = a["action"].as_str().unwrap_or("");
                if !crate::admin::unlock_action_ok(act) { return Err("Unknown action.".into()); }
                crate::admin::run(&["unlock", act], None, &mut |_| {})
            }
            // Profiles and parental controls (switching restarts Hearth; that part comes with the app's restart)
            "profiles.get" => Ok(self.profiles_info()),
            "profiles.create" => { self.need_pin()?; self.profiles.create(a["name"].as_str().unwrap_or(""), a["color"].as_str()) }
            "profiles.update" => {
                let id = req("id")?;
                let own_look = id == self.profiles.active() && ["steam"].iter().all(|k| a.get(*k).is_none());
                if !own_look { self.need_pin()?; }
                self.profiles.update(&id, a)
            }
            "profiles.remove" => { self.need_pin()?; self.profiles.remove(&req("id")?).map(|_| Value::Null) }
            "profiles.setAsk" => { self.need_pin()?; self.profiles.set_ask_at_start(a["on"] == true).map(|_| Value::Null) }
            "profiles.unlock" => {
                if !self.profiles.check_pin(a["pin"].as_str().unwrap_or("")) { return Err("That PIN isn't right".into()); }
                self.pin_until = std::time::Instant::now() + std::time::Duration::from_secs(300); Ok(json!(true))
            }
            "profiles.setPin" => { self.need_pin()?; let pin = a["pin"].as_str().unwrap_or(""); self.profiles.set_pin(pin)?;
                if !pin.is_empty() { self.pin_until = std::time::Instant::now() + std::time::Duration::from_secs(300); } Ok(json!(true)) }
            "profiles.setLimits" => { self.need_pin()?; self.profiles.set_limits(&req("id")?, a) }
            "profile.get" => Ok(crate::profile::get(&self.library.store)),
            "profile.set" => crate::profile::set(&mut self.library.store, a),
            "audio.get" => Ok(system::audio::get(self.max_volume())),
            "audio.setDefault" => { system::audio::set_default(&req("id")?)?; Ok(system::audio::get(self.max_volume())) }
            "perf.stats" => {
                let mut s = crate::perf::sample();
                s["quickResume"] = self.library.quick_state();
                // The game in front, and whether it keeps its own power settings (Quick Access says so).
                s["gamePower"] = match self.library.running_id() {
                    Some(id) => { let o = crate::game_options::get(&self.library.store, &id);
                        json!({"id": id, "saved": Self::has_game_power(&o), "label": o["powerLabel"], "tdp": o["tdp"]}) }
                    None => Value::Null,
                };
                // Quick Access shows Handheld Daemon's own power settings when it runs ("hhd": true): Hearth's power
                // mode and limit (hearth-power, a helper run every second otherwise) aren't needed then.
                let st = if a["hhd"] == true { json!({"mode": {"supported": false}, "tdp": {"supported": false}}) } else { crate::power::status_cached() };
                s["battery"] = system::battery(std::path::Path::new("/sys/class/power_supply"));
                s["runningId"] = json!(self.library.running_id()); s["runningSince"] = json!(self.library.running_since());
                s["canFpsLimit"] = json!(crate::gamescope::can_fps_limit()); s["fpsLimit"] = json!(self.library.store.data["fpsLimit"].as_u64().unwrap_or(0));
                s["canOverlay"] = json!(crate::gamescope::perf_overlay_supported()); s["perfOverlay"] = json!(self.library.store.data["perfOverlay"].as_u64().unwrap_or(0));
                s["powerMode"] = if st["mode"]["supported"] == true { st["mode"]["mode"].clone() } else { Value::Null };
                s["powerModes"] = st["mode"]["available"].clone(); s["tdp"] = st["tdp"].clone();
                Ok(s)
            }
            // Quick Access › Resources (docs/RESOURCE-MONITOR.md): Resource Monitor's numbers in short and its pause (Hearth's
            // existing pauses only). Off the bridge: the helper takes two samples half a second apart.
            "resources.sample" => self.later(|| crate::resources::run(&["sample", "brief"])),
            "resources.pause" => { let act = crate::resources::pause_arg(a)?; self.later(move || crate::resources::run(&["pause", act])) }
            "system.info" => Ok(crate::sysinfo::info(std::path::Path::new("/"))),
            // hearth-power can take seconds: what it said last answers at once, and changing the mode runs off the
            // bridge (every other request waited for it, and the fail-safe saw Hearth as stuck).
            "power.get" => Ok(power_get(crate::power::status_cached())),
            "power.setMode" => {
                let mode = req("mode")?;
                self.later(move || { crate::power::set_mode(&mode)?; Ok(power_get(crate::power::status())) })
            }
            "perf.setTdp" => { let w = a["watts"].as_f64().unwrap_or(0.0).round().max(0.0) as u32; self.later(move || crate::power::set_tdp(w)) }
            // Quick Access › Performance: the game in front goes back to the usual power settings.
            "perf.gamePowerForget" => {
                let id = req("id")?;
                crate::game_options::set(&mut self.library.store, &id, &json!({"tdp": 0, "hhdPower": {}, "powerLabel": ""}))?;
                if self.library.running_id().as_deref() == Some(id.as_str()) { self.power_restore(); }
                Ok(crate::hhd::state().unwrap_or(json!({"running": false})))
            }
            "bt.paired" => Ok(system::bt_devices::paired()),
            // Pairing waits for the controller (up to a minute): it runs off the bridge and answers when done. Under
            // the bridge, every other request waited, and the fail-safe stopped bluetoothctl at 15 s mid-pairing.
            "bt.pair" => {
                let id = req("id")?;
                let t = system::take_turn(&system::BT_BUSY).ok_or("A Bluetooth device is already pairing. Try again when it's done.")?;
                self.later(move || { let _t = t; Ok(system::bt_devices::pair(&id)) })
            }
            "bt.unpair" => Ok(system::bt_devices::unpair(&req("id")?)),
            "bt.confirmPin" => Ok(Value::Null),
            "bt.scanStart" => {
                if system::bt::powered() != Some(true) { return Err("Bluetooth is off".into()); }
                system::bt_scan::start(a["seconds"].as_u64().unwrap_or(15), self.emit.clone()); Ok(Value::Null)
            }
            "bt.scanStop" => { system::bt_scan::stop(); Ok(Value::Null) }
            "bt.autoPads" => { system::bt_scan::auto_pads(a["on"].as_bool().unwrap_or(false), self.emit.clone()); Ok(Value::Null) }
            "buttons.get" => Ok(self.button_prefs()),
            "buttons.set" => self.set_button_prefs(a),
            // First-time setup on a pre-installed PC: your name, password and time zone (hearth-admin oem-finish).
            "setup.oemFinish" => crate::admin::run(&["oem-finish"], Some(&format!("{}\n", json!({"full": a["full"], "password": a["password"], "nopassword": a["nopassword"] == true, "timezone": a["timezone"]}))), &mut |_| {}),
            "setup.done" => io(self.library.store.update(|d| { d.insert("setupDone".into(), json!(now_ms())); })).map(|_| json!({"ok": true})),
            // Hearth Input: controller layouts for games without controller support (input_map.rs)
            m if m.starts_with("input.") => crate::input_map::call(m, a, self.library.running_id()),
            // ==== Discord (discord.rs, docs/DISCORD.md): Rich Presence, its switches and the app ID; opening and installing
            // Discord. Hearth Friends (Matrix) was archived in 1.6: its old mfriends.* calls answer that it's gone.
            "mfriends.openSteam" => {
                let u = req("url")?;
                if !crate::discord::steam_link_ok(&u) { return Err("Hearth doesn't open that link.".into()); }
                self.open_steam(&u);
                Ok(Value::Null)
            }
            "discord.status" => Ok(crate::discord::status()),
            "discord.set" => {
                if let Some(id) = a["appId"].as_str() { crate::discord::set_app_id(id) }
                else if let Some(on) = a["askToJoin"].as_bool() { crate::discord::set_ask_to_join(on) }
                else { crate::discord::set_enabled(a["enabled"] != false) }
            }
            "discord.ptEnd" => self.later(|| crate::play_together::host_end(None)),
            "mfriends.discord" | "discord.installed" => Ok(json!({"installed": crate::discord::flatpak_installed(), "flathub": format!("https://flathub.org/apps/{}", crate::discord::FLATPAK)})),
            "mfriends.installDiscord" | "discord.install" => self.later(|| {
                if !crate::system::has("flatpak") { return Err("Flatpak is needed to install Discord.".into()); }
                crate::system::run_timeout("flatpak", &["install", "--user", "-y", "--noninteractive", "flathub", crate::discord::FLATPAK], std::time::Duration::from_secs(900))?;
                Ok(json!({"installed": true}))
            }),
            // The Discord the owner picked (desktop/shell/hearth-discord: the app, the web window or Dorion), full size.
            "mfriends.openDiscord" | "discord.open" => std::process::Command::new("python3").arg(paths::desktop_dir().join("shell/hearth-discord")).args(["open", "--full"])
                .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null())
                .spawn().map(|c| { crate::procs::detach(c); Value::Null }).map_err(|e| e.to_string()),
            m if m.starts_with("mfriends.") => Err("Hearth Friends (Matrix) was replaced by Discord in Hearth OS 1.6.".into()),
            // ==== end of Discord
            // ---- Hearth Link (Settings › Hearth Link, Library › Get from another Hearth)
            m if m.starts_with("link.") => crate::link::bridge_call(self, m, a),
            // ---- end of Hearth Link
            // ---- Discover, game details, achievements, artwork, profile, downloads (play/, docs/HYDRA-FEATURES.md)
            m if m.starts_with("play.") => crate::play::bridge_call(self, m, a),
            _ => Err(format!("{method} isn't in the Rust version of Hearth yet")),
        }
    }
}

impl Bridge {
    /// 100, or 150 with louder-than-100% sound turned on (Settings › Audio).
    pub fn max_volume(&self) -> u32 {
        let prefs = crate::settings_file::read_json(&paths::config_dir().join("buttons.json"));
        if prefs["overamp"] == true { 150 } else { 100 }
    }
    pub fn button_prefs(&self) -> Value {
        let saved = crate::settings_file::read_json(&paths::config_dir().join("buttons.json"));
        let pick = |k: &str, d: &str| saved[k].as_str().filter(|v| POWER_ACTIONS.contains(v)).unwrap_or(d).to_string();
        json!({"press": pick("press", "sleep"), "hold": pick("hold", "menu"), "overamp": saved["overamp"] == true, "maxVolume": self.max_volume(),
               "watching": {"devices": [], "problems": ["Only in Game Mode"]}})
    }
    pub fn set_button_prefs(&mut self, a: &Value) -> Result<Value, String> {
        // Only what was sent, merged into the latest buttons.json (Desktop Mode's Buttons.qml writes it too).
        let mut change = serde_json::Map::new();
        for k in ["press", "hold"] { if let Some(v) = a[k].as_str().filter(|v| POWER_ACTIONS.contains(v)) { change.insert(k.into(), json!(v)); } }
        if let Some(o) = a["overamp"].as_bool() { change.insert("overamp".into(), json!(o)); }
        crate::settings_file::merge_json(&paths::config_dir().join("buttons.json"), &change).map_err(|e| e.to_string())?;
        Ok(self.button_prefs())
    }
    pub fn game_options(&self, id: &str) -> Result<Value, String> {
        let g = self.library.games.get(id).ok_or("That game isn't in the library anymore.")?;
        let own_proton = (g.source == "epic" || g.source == "gog") && g.can_uninstall;   // installed by Hearth, started with Proton
        let kind = match g.source { "steam" => "steam", "emu" => "emu", "beacon" => "beacon", "manual" if g.exe.as_deref().map(|e| e.to_lowercase().ends_with(".exe")).unwrap_or(false) => "proton", "manual" => "native", "recomps" if g.exe.as_deref().map(|e| e.to_lowercase().ends_with(".exe")).unwrap_or(false) => "proton", "recomps" => "native", _ if own_proton => "proton", _ => "external" };
        Ok(json!({"id": id, "kind": kind, "options": crate::game_options::get(&self.library.store, id),
                  "protonChoices": if kind == "proton" { crate::game_options::proton_choices(&paths::home()) } else { vec![] },
                  "gamemode": system::has("gamemoderun"), "canResetPrefix": own_proton,
                  "vkbasalt": crate::vkbasalt::status(id, &crate::game_options::get(&self.library.store, id)["vkbasalt"], &paths::config_dir())}))
    }
    /// Opens a picker for the request in hand without holding the bridge (picker.rs) and answers it when the picker
    /// closes: the choice comes back as {type:'internal', what:'picked'} and `picked` finishes the call.
    pub(crate) fn pick_later(&self, method: &str, a: &Value, ask: crate::picker::Ask) -> Result<Value, String> {
        let (m, args, id, to) = (method.to_string(), a.clone(), self.cur_id.clone(), self.cur_label.clone());
        crate::picker::open(&self.pick_file, &self.pick_folder, ask, method, move |path| crate::stores::notify(crate::picker::picked_message(&m, &args, path, &id, &to)))?;
        Ok(json!(DEFERRED))
    }
    /// The rest of a call that opened a picker, with what was picked (None: closed without a choice).
    pub fn picked(&mut self, method: &str, a: &Value, path: Option<String>) -> Result<Value, String> {
        match method {
            "accounts.pickFolder" => {
                if let Some(dir) = path.filter(|d| !d.is_empty()) {
                    self.library.store.update(|d| { d.insert("installRoot".into(), json!(dir)); }).map_err(|e| e.to_string())?;
                }
                Ok(json!({"installRoot": self.library.install_root().to_string_lossy()}))
            }
            "profile.pickImage" => match path {
                Some(f) => crate::profile::set_image(&mut self.library.store, a["kind"].as_str().unwrap_or("avatar"), &f),
                None => Ok(Value::Null),
            },
            "library.addManual" => match path { Some(f) => self.add_manual(&f), None => Ok(Value::Null) },
            // Hearth Recomps: your copy of a game (checked in the background), or a folder with the port in it.
            "recomps.pickGame" => match path { Some(f) => self.recomps.set_game(a["id"].as_str().unwrap_or(""), &f, false, self.emit.clone()).map(|v| { let mut v = v; v["file"] = json!(f); v }), None => Ok(Value::Null) },
            "recomps.adopt" => match path { Some(d) => { let s = crate::recomps::adopt(a["id"].as_str().unwrap_or(""), &d)?; self.library.scan(); Ok(s) } None => Ok(Value::Null) },
            m if m.starts_with("play.") => crate::play::picked(self, m, a, path),   // Library › Find games in a folder
            _ => Err(format!("Nothing waits for a picker in {method}")),
        }
    }
    /// Library › Add a game: a program, AppImage, .desktop file or Windows .exe, as a library entry.
    fn add_manual(&mut self, file: &str) -> Result<Value, String> {
        if !std::path::Path::new(file).exists() { return Err(format!("File not found: {file}")); }
        let id = format!("manual:{:012x}", crate::library::now_ms() * 1000 + (std::process::id() as u64 % 1000));
        let m = json!({"id": id, "title": crate::manual::title_for(file), "path": file, "added": crate::library::now_ms()});
        self.library.store.update(|d| { crate::store::array_in(d, "manual").push(m); }).map_err(|e| e.to_string())?;
        self.library.scan();
        self.library.games.get(&id).map(|g| self.library.dto(g)).ok_or("Couldn't add it".into())
    }
    /// Runs `f` on its own thread and answers the request in hand with its result then (to the window that asked).
    pub(crate) fn later(&self, f: impl FnOnce() -> Result<Value, String> + Send + 'static) -> Result<Value, String> {
        crate::space::answer_later_to(self.cur_id.clone(), Some(self.cur_label.clone()), f);
        Ok(json!(DEFERRED))
    }
    fn need_pin(&self) -> Result<(), String> {
        if self.profiles.has_pin() && std::time::Instant::now() >= self.pin_until { Err("Enter the PIN first".into()) } else { Ok(()) }
    }
    pub fn profiles_info(&self) -> Value {
        let now = chrono::Local::now();
        let active = self.profiles.active();
        let steam_users = crate::steam::steam_path(&paths::home()).and_then(|s| std::fs::read_to_string(s.join("config/loginusers.vdf")).ok()).unwrap_or_default();
        let list: Vec<Value> = self.profiles.list().into_iter().map(|mut p| {
            let id = p["id"].as_str().unwrap_or("").to_string();
            p["current"] = json!(id == active); p["limits"] = self.profiles.limits(&id); p["playedToday"] = json!(self.profiles.played_today(&id, now).round());
            p
        }).collect();
        json!({"active": active, "askAtStart": self.profiles.data["askAtStart"] == true, "picked": picked(),
               "hasPin": self.profiles.has_pin(), "unlocked": self.profiles.has_pin() && std::time::Instant::now() < self.pin_until,
               "restricted": self.profiles.restricted(&active), "left": self.profiles.can_play(None, now, 0.0)["minutesLeft"],
               "list": list, "steamAccounts": crate::profiles::steam_accounts(&steam_users)})
    }
    /// First-start setup: only on Hearth, the OS, and only for a fresh install. An install already in use
    /// before setup existed (games played, accounts, the import offer) counts as set up.
    pub fn setup_done(&mut self) -> bool {
        // Not Hearth OS: no first-start setup. Saved, so a Hearth session (nimbus-session setup_pending, which reads
        // library.json) knows too.
        if !crate::admin::can_admin() {
            if self.library.store.data["setupDone"].is_null() { let _ = self.library.store.update(|x| { x.insert("setupDone".into(), json!(now_ms())); }); }
            return true;
        }
        let d = &self.library.store.data;
        if !d["setupDone"].is_null() && d["setupDone"] != false { return true; }
        let used = d["stats"].as_object().map(|o| !o.is_empty()).unwrap_or(false) || d["manual"].as_array().map(|a| !a.is_empty()).unwrap_or(false)
            || d["importOffered"] == true || d["profile"].is_object();
        if used { let _ = self.library.store.update(|x| { x.insert("setupDone".into(), json!(now_ms())); }); }
        used
    }
    fn overlay_settings(&self) -> Value {
        let replies = match self.library.store.data["quickReplies"].as_array() {
            Some(l) => json!(l.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>()),
            None => json!(["On my way", "GG", "👍"]),
        };
        json!({"holdView": self.library.store.data["holdView"] == true, "gameBarButton": false, "hotkey": "Ctrl+Alt+Q", "guide": self.guide.status(),
               "glance": self.library.store.data["glance"] != false, "quickReplies": replies,
               "qaStyle": match self.library.store.data["qaStyle"].as_str() { Some("side") => json!("side"), Some(_) => json!("dock"), None => Value::Null }})
    }
    /// Open apps for Quick Access: Hearth first, then every window, then Steam if it runs without a window.
    fn apps_list(&self) -> Value {
        let game: Vec<u64> = self.library.game_pids().into_iter().map(u64::from).collect();
        let me = std::process::id() as u64;
        let own: Vec<u64> = ["Hearth", "Hearth Overlay"].iter().filter_map(|t| crate::gamescope::window_named(t)).collect();
        let mut exclude = vec![me]; exclude.extend(own.iter().copied());
        let list: Vec<Value> = crate::gamescope::apps(&exclude).into_iter().map(|mut a| { let pid = a["pid"].as_u64().unwrap_or(0); a["hearth"] = json!(false); a["game"] = json!(game.contains(&pid)); a }).collect();
        let front = !list.iter().any(|a| a["focused"] == true);
        let mut out = vec![json!({"id": own.first().copied().unwrap_or(0), "pid": me, "title": "Hearth", "app": "hearth", "hearth": true, "game": false, "focused": front})];
        let steam_listed = list.iter().any(|a| a["app"].as_str().unwrap_or("").to_lowercase().contains("steam") || a["title"].as_str().map(|t| t.eq_ignore_ascii_case("steam")).unwrap_or(false));
        out.extend(list);
        let steam_up = std::process::Command::new("pgrep").args(["-x", "steam"]).output().map(|o| o.status.success()).unwrap_or(false);
        if steam_up && !steam_listed { out.push(json!({"id": 0, "pid": 0, "title": "Steam", "app": "steam", "steam": true, "game": false, "focused": false})); }
        json!(out)
    }

    /// After the library's events (every couple of seconds): parental controls count play time, and a game's own
    /// frame-rate cap and power limit go on while it plays.
    pub fn after_events(&mut self, events: &[Value]) -> Vec<Value> {
        let mut out = Vec::new();
        for e in events {
            match e["name"].as_str().unwrap_or("") {
                // Steam's window is needed (its install window after a silent install didn't start): in front.
                "steam.window" => (self.host)("showSteam", &json!({"wait": 30, "why": format!("Steam's install window ({})", e["data"]["id"].as_str().unwrap_or("?"))})),
                "game.started" => {
                    crate::link::set_playing(true);   // Hearth Link stays quiet while you play
                    if let Some(g) = e["data"]["id"].as_str().and_then(|id| self.library.games.get(id)) { crate::discord::set_playing(Some(crate::discord::playing_from(&g.id, &g.title, &g.art))); }
                    self.parental_since = now_ms(); self.parental_warned = false;
                    out.extend(self.parental_tick());
                    let id = e["data"]["id"].as_str().unwrap_or("").to_string();
                    // "Continue on this device": the other paired devices can offer this game.
                    if crate::link::available() {
                        let title = self.library.games.get(&id).map(|g| g.title.clone()).unwrap_or_default();
                        crate::link::now_playing(&crate::link::link_dir(), &id, &title, now_ms());
                    }
                    let o = crate::game_options::get(&self.library.store, &id);
                    let fps = o["fpsLimit"].as_u64().unwrap_or(0);
                    if fps > 0 {
                        let back = self.library.store.data["fpsLimit"].as_u64().unwrap_or(0);
                        if crate::gamescope::in_session() { let _ = crate::gamescope::set_root("GAMESCOPE_FPS_LIMIT", fps); }
                        log(&format!("game settings: {id} fps {fps}"));
                        self.per_game = Some(back);
                    }
                }
                "game.exited" => {
                    crate::link::set_playing(false);
                    crate::discord::set_playing(None);
                    if self.parental_since > 0 {
                        let mins = now_ms().saturating_sub(self.parental_since) as f64 / 60000.0;   // the clock set back (time sync) wrapped to years
                        let active = self.profiles.active();
                        let _ = self.profiles.add_played(&active, mins, chrono::Local::now());
                    }
                    self.parental_since = 0;
                    if let Some(fps) = self.per_game.take() {
                        if crate::gamescope::in_session() { let _ = crate::gamescope::set_root("GAMESCOPE_FPS_LIMIT", fps); }
                    }
                }
                _ => {}
            }
        }
        // A game's own power settings go on while it's in front (started, or back from Quick Resume), and what
        // was there before comes back when it leaves the front.
        let front = self.library.running_id();
        if front != self.power_seen {
            self.power_seen = front.clone();
            self.game_power_front(front.as_deref());
        }
        out
    }

    /// Does this game keep its own power settings (a limit, or Handheld Daemon's settings)?
    fn has_game_power(o: &Value) -> bool {
        o["tdp"].as_u64().unwrap_or(0) > 0 || o["hhdPower"].as_object().map(|m| !m.is_empty()).unwrap_or(false)
    }

    /// A game came to the front (or none is): its power settings on, or the usual ones back. With Handheld
    /// Daemon running they go through HHD (it owns the power limit; anything else would fight it); elsewhere the
    /// limit goes through hearth-power, as before.
    fn game_power_front(&mut self, id: Option<&str>) {
        let saved = id.map(|i| crate::game_options::get(&self.library.store, i)).filter(Self::has_game_power);
        let Some(o) = saved else { return self.power_restore() };
        let id = id.unwrap_or("");
        let st = crate::hhd::current_state();
        if !st.is_null() && st["tdp"].is_object() {
            let changes = crate::hhd::game_changes(&o["hhdPower"], o["tdp"].as_u64().unwrap_or(0), &st);
            if changes.is_empty() { return; }
            if self.power_back.is_none() { self.power_back = Some(json!({"hhd": crate::hhd::game_power(&st)})); }
            match crate::hhd::write_many(&changes, true) {
                Ok((_, left)) => log(&format!("game power: {id} through Handheld Daemon {}{}", Value::Object(changes.clone()),
                    if left.is_empty() { String::new() } else { format!(" (left out: {})", left.join("; ")) })),
                Err(e) => log(&format!("game power: {id}: {e}")),
            }
            return;
        }
        let w = o["tdp"].as_u64().unwrap_or(0) as u32;
        if w == 0 { return; }
        let st = crate::power::status();
        if st["tdp"]["supported"] != true { return; }
        if self.power_back.is_none() { self.power_back = st["tdp"]["watts"].as_u64().map(|w| json!({"watts": w})); }
        match crate::power::set_tdp(w) { Ok(_) => log(&format!("game power: {id} {w} W")), Err(e) => log(&format!("game power: {id}: {e}")) }
    }

    /// The power settings from before a game's own went on, back (nothing to do when none are kept).
    fn power_restore(&mut self) {
        let Some(back) = self.power_back.take() else { return };
        if let Some(m) = back["hhd"].as_object() {
            if m.is_empty() { return; }
            match crate::hhd::write_many(m, true) {
                Ok(_) => log("game power: the usual settings are back (Handheld Daemon)"),
                Err(e) => log(&format!("game power: couldn't put the usual settings back: {e}")),
            }
        } else if let Some(w) = back["watts"].as_u64() {
            match crate::power::set_tdp(w as u32) { Ok(_) => log(&format!("game power: back to {w} W")), Err(e) => log(&format!("game power: {e}")) }
        }
    }

    /// A Handheld Daemon power setting changed in Quick Access while a game is in front: HHD gets it, and the game
    /// keeps the power settings now in effect (mode, and the custom limit and boost), which come back whenever it's
    /// in front again. What was there before the game had its own is kept, to put back when it leaves the front.
    /// Answers like hhd.set with "state": {running, version, state}, plus the game's kept settings.
    fn game_power_set(&mut self, id: &str, key: &str, value: &Value) -> Result<Value, String> {
        if self.power_back.is_none() {
            let st = crate::hhd::current_state();
            if !st.is_null() { self.power_back = Some(json!({"hhd": crate::hhd::game_power(&st)})); }
        }
        let r = crate::hhd::write(key, value)?;
        let st = &r["state"];
        let kept = crate::hhd::game_power(st);
        let watts = crate::hhd::tdp(st)["watts"].as_f64().map(|w| w.round().max(0.0) as u64).unwrap_or(0);
        let label = crate::hhd::power_label(&crate::hhd::settings_tree(), st);
        crate::game_options::set(&mut self.library.store, id, &json!({"hhdPower": kept, "tdp": watts, "powerLabel": label}))?;
        self.power_seen = Some(id.to_string());
        log(&format!("game power: {id} keeps {label}"));
        let mut out = r;
        out["gamePower"] = json!({"id": id, "saved": true, "label": label, "tdp": watts});
        Ok(out)
    }
    /// Every 20 seconds while a game plays, for profiles with a daily limit: a warning 5 minutes before the
    /// end, then the game closes.
    pub fn parental_tick(&mut self) -> Vec<Value> {
        if self.parental_since == 0 || !self.profiles.restricted(&self.profiles.active()) { return vec![]; }
        let session = now_ms().saturating_sub(self.parental_since) as f64 / 60000.0;
        let r = self.profiles.can_play(self.library.running_id().as_deref(), chrono::Local::now(), session);
        let Some(left) = r["minutesLeft"].as_f64() else { return vec![] };
        if r["ok"] != true {
            log("parental: time is up");
            self.parental_since = 0;
            let emit = self.emit.clone();
            let lib_close = self.host.clone();
            std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_secs(5)); lib_close("closeGame", &Value::Null); let _ = emit; });
            return vec![Bridge::event("parental.timeup", json!({})), Bridge::event("osd", json!({"kind": "msg", "icon": "clock", "text": "Play time's up for today. The game is closing.", "ms": 6000}))];
        }
        if left <= 5.0 && !self.parental_warned {
            self.parental_warned = true;
            let m = left.round() as u64;
            return vec![Bridge::event("osd", json!({"kind": "msg", "icon": "clock", "text": format!("{m} minute{} of play time left today. Time to find a save point!", if m == 1 { "" } else { "s" }), "ms": 7000}))];
        }
        vec![]
    }

    /// Aloha Browser, through desktop/shell/hearth-browser; and Hearth Browser (`hearth`).
    fn browser_status(&self) -> Value {
        let helper = paths::desktop_dir().join("shell/hearth-browser");
        let job = self.browser.lock().unwrap().clone();
        let mut s = if helper.exists() {
            let last = if job["state"] == "idle" { helper_run(&helper, &["status"], &mut |_, _| {}).unwrap_or(Value::Null) } else { Value::Null };
            let mut s = if last.is_object() { last } else { json!({}) };
            s["available"] = json!(true);
            // Your browser (1.12): Hearth Browser (Firefox) or Google Chrome, and whether you were asked yet.
            if job["state"] == "idle" { s["choice"] = helper_run(&helper, &["choice"], &mut |_, _| {}).unwrap_or(Value::Null); }
            s
        } else { json!({"available": false}) };
        for (k, v) in job.as_object().cloned().unwrap_or_default() { s[k] = v; }
        let hb = std::path::Path::new("/usr/bin/hearth-browser").exists();
        s["hearth"] = if hb { json!({"available": true, "installed": true, "engine": "Firefox", "version": crate::hearth_browser::version(), "default": system::run("xdg-settings", &["get", "default-web-browser"]).map(|o| o.trim() == "hearth-browser.desktop").unwrap_or(false)}) } else { json!({"available": false}) };
        s
    }
    fn browser_act(&self, what: &str) -> Result<(), String> {
        if !["install", "update", "default", "remove", "pick-firefox", "pick-chrome", "asked"].contains(&what) { return Err("Unknown action".into()); }
        let helper = paths::desktop_dir().join("shell/hearth-browser");
        { let mut j = self.browser.lock().unwrap(); if j["state"] != "idle" { return Ok(()); } *j = json!({"state": what, "progress": if what == "install" || what == "update" || what == "pick-chrome" { json!(0) } else { Value::Null }, "line": "", "error": null}); }
        let (job, what) = (self.browser.clone(), what.to_string());
        std::thread::spawn(move || {
            let push = |j: &Value| { let mut s = j.clone(); s["available"] = json!(true); crate::stores::notify(Bridge::event("browser", s)); };
            // pick-firefox / pick-chrome: your browser (Chrome is downloaded from Google first when it isn't here).
            let args: Vec<&str> = match what.as_str() { "pick-firefox" => vec!["pick", "firefox"], "pick-chrome" => vec!["pick", "chrome"], w => vec![w] };
            let r = helper_run(&helper, &args, &mut |p, line| { let mut j = job.lock().unwrap(); j["progress"] = json!(p); j["line"] = json!(line); push(&j); });
            let mut j = job.lock().unwrap();
            *j = json!({"state": "idle", "progress": null, "line": "", "error": r.err()});
            push(&j);
        });
        Ok(())
    }

    /// Claude Desktop and Claude Code (desktop/shell/hearth-claude): its status, with the running job's progress.
    fn claude_status(&self) -> Value {
        let helper = paths::desktop_dir().join("shell/hearth-claude");
        let job = self.claude.lock().unwrap().clone();
        let mut s = if helper.exists() {
            let last = if job["state"] == "idle" { helper_run(&helper, &["status"], &mut |_, _| {}).unwrap_or(Value::Null) } else { Value::Null };
            let mut s = if last.is_object() { last } else { json!({}) };
            s["available"] = json!(true); s
        } else { json!({"available": false}) };
        for (k, v) in job.as_object().cloned().unwrap_or_default() { s[k] = v; }
        s
    }
    fn claude_act(&self, what: &str) -> Result<(), String> {
        let args = claude_args(what).ok_or("Unknown action")?;
        let helper = paths::desktop_dir().join("shell/hearth-claude");
        if !helper.exists() { return Err("Claude is installed from Hearth OS's Desktop Mode helper, which isn't here".into()); }
        if what == "open" { return helper_run(&helper, &args, &mut |_, _| {}).map(|_| ()); }
        { let mut j = self.claude.lock().unwrap(); if j["state"] != "idle" { return Ok(()); } *j = json!({"state": what, "progress": json!(0), "line": "", "error": null}); }
        let job = self.claude.clone();
        std::thread::spawn(move || {
            let push = |j: &Value| { let mut s = j.clone(); s["available"] = json!(true); crate::stores::notify(Bridge::event("claude", s)); };
            let r = helper_run(&helper, &args, &mut |p, line| { let mut j = job.lock().unwrap(); j["progress"] = json!(p); j["line"] = json!(line); push(&j); });
            let mut j = job.lock().unwrap();
            *j = json!({"state": "idle", "progress": null, "line": "", "error": r.err()});
            push(&j);
        });
        Ok(())
    }

    fn pending_epic(&self) -> Vec<Value> { self.library.store.data["pendingEpicImports"].as_array().cloned().unwrap_or_default() }

    /// An import finished: what was copied goes in the library (GOG list, your own games, Epic waiting list).
    fn import_done(&mut self, r: &Value) -> Vec<Value> {
        let mut notes: Vec<String> = Vec::new();
        let list = |k: &str| r[k].as_array().cloned().unwrap_or_default();
        let gog = list("gog");
        if !gog.is_empty() {
            let _ = self.library.store.update(|d| {
                { let o = crate::store::object_in(d, "gogInstalls"); for g in &gog { if let (Some(id), Some(p)) = (g["id"].as_str().map(str::to_string).or(g["id"].as_u64().map(|n| n.to_string())), g["path"].as_str()) { o.insert(id, json!(p)); } } }
            });
        }
        let lutris = list("lutris");
        if !lutris.is_empty() {
            let missing: Vec<String> = lutris.iter().filter(|g| g["exe"].as_str().map(str::is_empty).unwrap_or(true)).filter_map(|g| g["name"].as_str().map(str::to_string)).collect();
            let _ = self.library.store.update(|d| {
                let arr = crate::store::array_in(d, "manual");
                for (i, g) in lutris.iter().enumerate() {
                    let Some(exe) = g["exe"].as_str().filter(|e| !e.is_empty()) else { continue };
                    if arr.iter().any(|x| x["path"] == exe) { continue; }
                    arr.push(json!({"id": format!("manual:{:012x}", now_ms() * 100 + i as u64), "title": g["name"], "path": exe, "added": now_ms()}));
                }
            });
            if !missing.is_empty() {
                let one = missing.len() == 1;
                notes.push(format!("Copied {} from Lutris, but couldn't tell which program starts {}. Add {} with Library › Add a game.", missing.join(", "), if one { "it" } else { "them" }, if one { "it" } else { "them" }));
            }
        }
        let epic = list("epic");
        if !epic.is_empty() {
            let mut p = self.pending_epic(); p.extend(epic);
            let n = p.len();
            let _ = self.library.store.update(|d| { d.insert("pendingEpicImports".into(), json!(p.clone())); });
            if crate::stores::epic::signed_in() { self.importer.finish_pending_epic(p); }
            else { notes.push(format!("Sign in to Epic Games (Library › Stores) to finish {}.", if n == 1 { "1 Epic game".to_string() } else { format!("{n} Epic games") })); }
        }
        // Steam reads its game list when it starts: restart it if it's running.
        let steam_games = r["steam"].as_u64().unwrap_or(0);
        let running = std::process::Command::new("pgrep").args(["-x", "steam"]).output().map(|o| o.status.success()).unwrap_or(false);
        if steam_games > 0 && running {
            notes.push("Steam restarted to find the new games. It checks each one before you play.".into());
            let _ = crate::steam::spawn(&self.library.home, "steam://exit");
            let home = self.library.home.clone();
            std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_secs(8)); crate::steam::ensure_running_silent(&home); });
        } else if steam_games > 0 { notes.push("Steam checks each game the first time you start it.".into()); }
        self.importer.finish(r, notes);
        self.library.scan();
        vec![Bridge::event("library.changed", json!({}))]
    }
    /// Whether the fail-safe sends a report by itself when Hearth gets stuck (Settings; on unless turned off).
    pub fn auto_report(&self) -> bool { self.library.store.data["autoReportStuck"] != false }
    pub fn edition_name() -> &'static str { edition() }
    pub fn version_str(&self) -> String { self.version.clone() }
    pub fn zoom_pct(&self) -> u32 { self.library.store.data["uiScale"].as_u64().unwrap_or(100) as u32 }
    fn auto_update(&self) -> bool { self.library.store.data["autoUpdateCheck"] != false }
    /// Game Mode again as `to` ("game": the one you picked, "hearth": Hearth Game Mode asked for by name), Hearth closing
    /// first (the session reads nimbus-next when it has).
    pub fn switch_game_mode(&self, to: &str) {
        let in_session = std::env::var("NIMBUS_SESSION").map(|v| v == "1").unwrap_or(false);
        if in_session { let _ = std::fs::write(std::path::PathBuf::from(std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into())).join("nimbus-next"), format!("{to}\n")); }
        let emit = self.emit.clone();
        std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_millis(600)); emit(json!({"type": if in_session { "quit" } else { "restart" }})); });
    }
    /// Game Mode starts again (gamescope with its new options): the session's next round is Game Mode, and Hearth
    /// leaves (outside the session, Hearth restarts itself).
    pub fn restart_game_mode(&self) {
        let in_session = std::env::var("NIMBUS_SESSION").map(|v| v == "1").unwrap_or(false);
        if in_session { let _ = std::fs::write(std::path::PathBuf::from(std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into())).join("nimbus-next"), "game\n"); }
        let emit = self.emit.clone();
        std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_millis(600)); emit(json!({"type": if in_session { "quit" } else { "restart" }})); });
    }
    fn display_get(&self) -> Value {
        let mut d = crate::display::get(self.zoom_pct());
        let b = system::brightness();
        d["supported"] = json!(b.is_some());
        d["brightness"] = json!(b.unwrap_or(0));
        d["reverted"] = crate::display::reverted();
        d
    }
    /// An event for the UI ({type:'event', name, data}), like the status the top bar refreshes every 30 s.
    pub fn event(name: &str, data: Value) -> Value { json!({"type": "event", "name": name, "data": data}) }
}

/// Hearth's log (the same file the Electron host writes): ~/.local/share/nimbus/bridge.log
pub fn log(text: &str) {
    use std::io::Write;
    let f = paths::data_dir().join("bridge.log");
    // Kept to a few MB: the old one becomes bridge.log.old.
    if std::fs::metadata(&f).map(|m| m.len() > 4_000_000).unwrap_or(false) { let _ = std::fs::rename(&f, paths::data_dir().join("bridge.log.old")); }
    // One write per line: writeln! on a file writes the pieces separately, and lines from several threads (and the
    // other processes writing this log) came out mixed up.
    let line = format!("{} [rust] {}\n", now_ms(), text);
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(f) { let _ = file.write_all(line.as_bytes()); }
}

fn now_ms() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0) }

/// Started again after switching profiles (the profile picker doesn't show again).
fn picked_file() -> std::path::PathBuf { std::path::PathBuf::from(std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into())).join("hearth-picked") }
pub fn picked() -> bool {
    static P: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *P.get_or_init(|| std::env::args().any(|a| a == "--picked") || std::fs::remove_file(picked_file()).is_ok())
}

/// The player counter's id: 32 hex characters, the same on every update and reinstall of the app on this device.
/// From /etc/machine-id, hashed (the machine id itself never leaves the device). The live USB has a new machine
/// id every boot, so it gets none (the page then uses its own).
pub fn counter_device_id() -> String {
    if std::path::Path::new("/etc/hearth-live").exists() { return String::new(); }
    let mid = std::fs::read_to_string("/etc/machine-id").unwrap_or_default();
    let mid = mid.trim();
    if mid.len() < 16 { return String::new(); }
    let h = sha1_smol::Sha1::from(format!("hearth-counter:{mid}")).digest().to_string();
    h[..32].to_string()
}

/// Settings › System › Save logs: Hearth's logs in one file in your home folder, for bug reports.
fn export_logs(version: &str) -> Result<Value, String> {
    let stamp = chrono::Local::now().format("%Y-%m-%d-%H-%M").to_string();
    let dir = std::env::temp_dir().join(format!("hearth-logs-{}", now_ms()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let data = paths::data_dir();
    let run = std::path::PathBuf::from(std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into()));
    let mut files: Vec<(&str, String)> = Vec::new();
    for (from, name) in [(data.join("bridge.log"), "bridge.log"), (data.join("session.log"), "session.log"), (run.join("nimbus-shell.log"), "desktop-shell.log"), ("/etc/os-release".into(), "os-release.txt")] {
        if let Ok(b) = std::fs::read(from) { files.push((name, String::from_utf8_lossy(&b).into_owned())); }
    }
    let mut info = crate::sysinfo::info(std::path::Path::new("/")); info["version"] = json!(version); info["host"] = json!("rust");
    files.push(("about.json", serde_json::to_string_pretty(&info).unwrap_or_default()));
    let limit = std::time::Duration::from_secs(15);
    files.push(("bootc-status.txt", system::run_timeout("bootc", &["status"], limit).unwrap_or_default()));
    files.push(("journal-user.txt", system::run_timeout("journalctl", &["--user", "-b", "-n", "3000", "--no-pager"], limit).unwrap_or_default()));
    let user = std::env::var("USER").unwrap_or_default();
    write_redacted(&dir, &files, &user, &paths::home().to_string_lossy());
    let out = paths::home().join(format!("Hearth-logs-{stamp}.tar.gz"));
    let ok = std::process::Command::new("tar").arg("-czf").arg(&out).arg("-C").arg(&dir).arg(".").status().map(|s| s.success()).unwrap_or(false);
    let _ = std::fs::remove_dir_all(&dir);
    if !ok { return Err("Couldn't save the logs".into()); }
    Ok(json!({"path": out.to_string_lossy()}))
}

/// power.get's answer: the battery, with the power mode and limit from hearth-power's answer `st`.
fn power_get(st: Value) -> Value {
    let mut b = system::battery(std::path::Path::new("/sys/class/power_supply"));
    b["mode"] = st["mode"]["mode"].clone(); b["modes"] = st["mode"]["available"].clone(); b["modeSupported"] = st["mode"]["supported"].clone(); b["tdp"] = st["tdp"].clone();
    b
}

/// The files for "Save logs", with personal details taken out the same way as Send logs (they were copied as they
/// were: sign-in tokens, e-mail addresses, the user name and home folder).
fn write_redacted(dir: &std::path::Path, files: &[(&str, String)], user: &str, home: &str) {
    for (name, text) in files { let _ = std::fs::write(dir.join(name), crate::logs::redact(text, user, home)); }
}

fn value_text(v: &Value) -> String { match v { Value::String(s) => s.clone(), Value::Null => String::new(), other => other.to_string() } }

/// What `claude.act` may ask hearth-claude to do (nothing else reaches its command line).
fn claude_args(what: &str) -> Option<Vec<&'static str>> {
    Some(match what {
        "install" => vec!["install"], "update" => vec!["update"], "remove" => vec!["remove"], "open" => vec!["open"],
        "check" => vec!["status", "--check"], "install-code" => vec!["install-code"], "remove-code" => vec!["remove-code"],
        _ => return None,
    })
}

/// Runs one of Desktop Mode's helpers (hearth-browser, hearth-claude): "progress: <pct> <line>" lines while it
/// works, then its JSON answer; "error: ..." is the failure to show.
fn helper_run(helper: &std::path::Path, args: &[&str], on_progress: &mut dyn FnMut(f64, &str)) -> Result<Value, String> {
    use std::io::BufRead;
    let mut child = std::process::Command::new("python3").arg(helper).args(args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null())
        .spawn().map_err(|e| e.to_string())?;
    let (mut result, mut err) = (Value::Null, None);
    if let Some(out) = child.stdout.take() {
        for line in std::io::BufReader::new(out).lines().map_while(Result::ok) {
            let line = line.trim();
            if let Some(p) = line.strip_prefix("progress: ") {
                let (n, rest) = p.split_once(' ').unwrap_or((p, ""));
                if let Ok(n) = n.parse::<f64>() { on_progress(n / 100.0, rest); }
            } else if let Some(e) = line.strip_prefix("error: ") { err = Some(e.to_string()); }
            else if line.starts_with('{') { if let Ok(v) = serde_json::from_str(line) { result = v; } }
        }
    }
    let code = child.wait().map(|s| s.code().unwrap_or(-1)).unwrap_or(-1);
    let name = helper.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    match (err, code) { (Some(e), _) => Err(e), (None, 0) => Ok(result), (None, c) => Err(format!("{name} exited with {c}")) }
}

// ------------------------------------------------------------------ "Make Hearth my shell"

const SESSION_FILE: &str = "/usr/share/wayland-sessions/nimbus.desktop";
/// Part of Hearth, the OS (installed under /usr), not a downloaded copy.
fn system_install() -> bool { std::env::current_exe().map(|e| e.starts_with("/usr/")).unwrap_or(false) }
fn shell_status() -> Value {
    let value = std::fs::read_to_string(paths::config_dir().join("app-path")).ok().map(|s| s.trim().to_string());
    let system = system_install();
    json!({"running": crate::gamescope::in_session(), "registered": std::path::Path::new(SESSION_FILE).exists() && (value.is_some() || system), "system": system,
           "value": value, "exe": std::env::current_exe().map(|e| e.to_string_lossy().to_string()).unwrap_or_default(),
           "gamescope": system::has("gamescope"), "labwc": system::has("labwc"), "quickshell": system::has("quickshell") || system::has("qs")})
}
/// Copies the session scripts somewhere root can read, then installs (or removes) the session with pkexec.
fn shell_install(remove: bool) -> Result<(), String> {
    if !system::has("pkexec") { return Err("pkexec is missing. Run install-session.sh as root instead".into()); }
    let desk = paths::desktop_dir();
    let session = desk.parent().map(|p| p.join("session")).filter(|p| p.is_dir()).ok_or("Hearth's session files are missing")?;
    let dst = paths::data_dir().join("session");
    let _ = std::fs::remove_dir_all(&dst);
    system::run("cp", &["-r", &session.to_string_lossy(), &dst.to_string_lossy()])?;
    let _ = system::run("cp", &["-r", &desk.to_string_lossy(), &dst.join("desktop").to_string_lossy()]);
    let _ = system::run("sh", &["-c", "cd \"$0\" && for f in *; do [ -f \"$f\" ] || continue; case \"$f\" in *.desktop) chmod 644 \"$f\";; *) chmod 755 \"$f\";; esac; done", &dst.to_string_lossy()]);
    if !remove {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        std::fs::create_dir_all(paths::config_dir()).map_err(|e| e.to_string())?;
        std::fs::write(paths::config_dir().join("app-path"), format!("{}\n", exe.to_string_lossy())).map_err(|e| e.to_string())?;
    }
    let script = dst.join("install-session.sh").to_string_lossy().to_string();
    let mut args = vec![script.as_str()];
    if remove { args.push("--remove"); }
    system::run_timeout("pkexec", &args, std::time::Duration::from_secs(120)).map(|_| ())
}

fn features() -> Vec<&'static str> {
    let mut f = vec!["restartApp", "exportLogs", "powerButton", "overamp", "quickResume", "friends", "screenshots", "sendLogs", "xodus", "battlenet", "recomps"];
    f.push("diskspace");   // Settings › Storage (Ember doesn't have it, so the page stays hidden there)
    // Quick Access on the starting screen (a game or Steam loading) is the overlay, as over the game (gamemode.rs).
    f.push("overlayOverLaunch");
    if crate::guide::controller_available() { f.push("remap"); }
    if crate::multiplay::coop_available() { f.push("coop"); }
    if crate::multiplay::seats_available() { f.push("seats"); }
    if std::env::var_os("HEARTH_SEAT").is_some() { f.push("extraSeat"); }
    if std::path::Path::new("/sys/module/nvidia").exists() { f.push("nvidiaDrawing"); }
    if std::path::Path::new(crate::renderer::ELECTRON_APP).is_file() || std::path::Path::new(crate::renderer::QT_APP).is_file() { f.push("renderer"); }
    if std::path::Path::new(crate::renderer::QT_APP).is_file() { f.push("qtRenderer"); }
    // ---- Hearth's gaming apps: Settings › Controls › Controller Lab, a game's ⋯ › Back up saves / Mods
    if crate::gaming_apps::available() { f.push("gamingApps"); }
    if crate::gaming_apps::benchmark_available() { f.push("benchmark"); }
    if crate::hearth_mods::available() { f.push("mods"); }
    // ---- Hearth Friends (Matrix) was archived in 1.6 (Discord replaced it): "mfriends" is never offered, so the page
    // hides its Friends chats, requests and sign-in.
    // ---- end of Hearth's gaming apps
    if crate::link::available() { f.push("hearthLink"); }
    if crate::bazaar::available() { f.push("bazaar"); }
    if crate::theater::available() { f.push("theater"); }
    // Steam Game Mode (Experimental): the power menu's and Settings › System's switch, where it can run.
    if crate::steam_mode::available() { f.push("steamMode"); }
    // Hearth OS's Game Mode is Steam Game Mode (nimbus-session exports HEARTH_STEAM_ONLY=1 unless Hearth's own Game Mode
    // is switched back on): first-time setup hands over to it when it finishes.
    if crate::steam_mode::steam_only(std::env::var("HEARTH_STEAM_ONLY").ok().as_deref()) { f.push("steamOnly"); }
    // Which Game Mode (Steam's or Hearth's): Settings › System's two cards, where Hearth OS's helper is.
    if crate::game_mode_choice::available() { f.push("gameModeChoice"); }
    f
}
/// Where Hearth opens when started for one thing: `--settings` (Settings), `--page <page>` or `--page=<page>` for a
/// page of Settings (only the ones listed here; "hhd" is Settings › Controls › Handheld Daemon). Null: the usual start.
/// Mantel's Settings opens the rest of PAGES in a window for what doesn't have its own app yet (docs/SETTINGS-MOVE.md,
/// "Interim"): Library sources, Import, Settings › Storage's moves, Hearth Storage's extras, a backup's restore, the
/// store accounts, the library and downloads (Epic and GOG installs, getting a game from another Hearth) and Recomps.
pub fn start_page(args: &[String]) -> Value {
    const PAGES: &[&str] = &["hhd", "settings", "shop",   // shop: the Hearth Decky plugin's Store link (Steam Game Mode)
        "sources", "import", "diskspace", "storage", "system", "stores", "library", "downloads", "recomps"];
    let mut start = Value::Null;
    let mut it = args.iter().skip(1);
    while let Some(a) = it.next() {
        let page = if a == "--page" { it.next().map(String::as_str) } else { a.strip_prefix("--page=") };
        if let Some(p) = page.and_then(|p| PAGES.iter().find(|k| **k == p)) { return json!(p); }
        if a == "--settings" { start = json!("settings"); }
    }
    start
}

/// "Hearth 0.0.25 (Bazzite)": the system's own name, for About and the top of Settings.
fn os_name() -> String {
    std::fs::read_to_string("/etc/os-release").ok().and_then(|t| t.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=").map(|v| v.trim_matches('"').to_string())))
        .unwrap_or_else(|| "Linux".into())
}
/// Which Hearth this is, for the player counter: the live USB, the Nvidia or AMD/Intel image, or a download.
fn edition() -> &'static str {
    if std::path::Path::new("/etc/hearth-live").exists() { return "live"; }
    if !system_install() { return "appimage"; }
    // The non-Bazzite editions (Anatase, Ubuntu, CachyOS, Peppermint) describe themselves here.
    let own = std::fs::read_to_string("/usr/share/nimbus/image-info.json").ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
    if let Some(base) = own.as_ref().and_then(|v| v["base"].as_str()) {
        return match base { "anatase" => "anatase", "ubuntu" => "ubuntu", "cachyos" => "cachyos", "peppermint" => "peppermint", _ => "other" };
    }
    let info = std::fs::read_to_string("/usr/share/ublue-os/image-info.json").unwrap_or_default();
    if info.to_lowercase().contains("nvidia") { "nvidia" } else { "amd" }
}

#[allow(dead_code)]
fn hostname() -> String { std::fs::read_to_string("/etc/hostname").map(|s| s.trim().to_string()).unwrap_or_default() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn answers_calls_and_says_what_is_missing() {
        let dir = tempfile::tempdir().unwrap();
        let mut b = Bridge::with(Library::new(Store::open(dir.path().join("l.json")), dir.path().to_path_buf()), crate::profiles::Profiles::open(dir.path()), "0.0.23");
        let r = b.handle(&json!({"type":"call","id":7,"method":"library.get","args":{}})).unwrap();
        assert_eq!(r["id"], 7); assert_eq!(r["ok"], true);
        // Nothing installed: only Xbox Cloud Gaming's tile (it needs no install).
        let ids: Vec<&str> = r["value"]["games"].as_array().unwrap().iter().filter_map(|g| g["id"].as_str()).collect();
        assert_eq!(ids, vec!["xbox:cloud"]);
        let r = b.handle(&json!({"type":"call","id":8,"method":"epic.signIn"})).unwrap();
        assert_eq!(r["ok"], false); assert!(r["error"].as_str().unwrap().contains("Rust version"));
        assert!(b.handle(&json!({"type":"log","text":"hi"})).is_none());
        let r = b.handle(&json!({"type":"call","id":9,"method":"library.setFav","args":{"id":"steam:1","on":true}})).unwrap();
        assert_eq!(r["ok"], true);
        assert!(b.library.store.list_has("favorites", "steam:1"));
    }
    /// Settings never change by themselves: Hearth starting (Bridge::new) never writes a Steam engine, and with none
    /// saved, opening Hearth Game Mode (its first calls) writes nothing and Steam games go to Valve's client.
    #[test]
    fn no_steam_engine_saved_writes_nothing_and_uses_valves_client() {
        let src = include_str!("bridge.rs");
        let start = &src[src.find("pub fn new(version: &str) -> Bridge {").unwrap()..src.find("pub fn with(library: Library").unwrap()];
        assert!(!start.contains("\"steamEngine\""), "Hearth's start writes no Steam engine");
        assert!(!start.contains("steam_engine::migrate"), "no switch to another engine at start");
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("l.json");
        std::fs::write(&file, "{\"favorites\": []}\n").unwrap();
        let before = std::fs::read(&file).unwrap();
        let mut b = Bridge::with(Library::new(Store::open(file.clone()), dir.path().to_path_buf()), crate::profiles::Profiles::open(dir.path()), "0.0.23");
        for (id, m) in [(1, "library.get"), (2, "steam.engine.status")] {
            let r = b.handle(&json!({"type":"call","id":id,"method":m,"args":{}})).unwrap();
            assert_eq!(r["ok"], true, "{m}: {r}");
        }
        let st = b.handle(&json!({"type":"call","id":3,"method":"steam.engine.status","args":{}})).unwrap();
        assert_eq!(st["value"]["mode"], "classic");
        assert_eq!(b.library.steam_engine_mode(), crate::steam_engine::Mode::Classic);
        assert!(!crate::steam_engine::launch(b.library.steam_engine_mode(), 10), "a Steam game goes to Valve's client");
        assert_eq!(std::fs::read(&file).unwrap(), before, "library.json is byte for byte as it was");
        assert!(b.library.store.data.get("steamEngine").map(|v| v.is_null()).unwrap_or(true));
    }
    /// The page's other calls are answered while a picker waits for the person (it held the bridge before 0.6.5,
    /// so Hearth froze and the fail-safe stopped it: "stuck in accounts.pickFolder").
    #[test]
    fn keeps_answering_while_a_picker_is_open() {
        use std::sync::{mpsc, Arc, Mutex};
        let _turn = crate::picker::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        static SEEN: Mutex<Vec<Value>> = Mutex::new(Vec::new());
        crate::stores::set_notify(Arc::new(|v| SEEN.lock().unwrap_or_else(|e| e.into_inner()).push(v)));
        let dir = tempfile::tempdir().unwrap();
        let bridge = Arc::new(Mutex::new(Bridge::with(Library::new(Store::open(dir.path().join("l.json")), dir.path().to_path_buf()), crate::profiles::Profiles::open(dir.path()), "0.0.23")));
        let (choose, chosen) = mpsc::channel::<Option<String>>();
        let chosen = Mutex::new(chosen);
        let (asked_tx, asked) = mpsc::channel::<(String, String)>();
        let asked_tx = Mutex::new(asked_tx);
        bridge.lock().unwrap().pick_folder = Arc::new(move |title: &str, start: &str| {
            asked_tx.lock().unwrap().send((title.to_string(), start.to_string())).unwrap();
            chosen.lock().unwrap().recv().unwrap()
        });
        let t = std::time::Instant::now();
        let r = bridge.lock().unwrap().handle(&json!({"type":"call","id":101,"method":"accounts.pickFolder","args":{}}));
        assert!(r.is_none(), "answered later, not now: {r:?}");
        let (title, _) = asked.recv_timeout(std::time::Duration::from_secs(5)).expect("the picker opened");
        assert_eq!(title, "Where should Hearth install games?");
        assert!(t.elapsed() < std::time::Duration::from_secs(3), "the call waited for the picker");
        assert!(crate::picker::is_open());
        // Other calls, from another thread as the windows send them, while the picker is open.
        let b2 = bridge.clone();
        let other = std::thread::spawn(move || b2.lock().unwrap().handle(&json!({"type":"call","id":102,"method":"library.get","args":{}})).unwrap());
        let r = other.join().unwrap();
        assert_eq!((r["id"].as_u64(), r["ok"].as_bool()), (Some(102), Some(true)), "{r}");
        assert!(crate::watchdog::busy().map(|(m, _)| m != "accounts.pickFolder").unwrap_or(true), "the fail-safe doesn't see the picker");
        // A second picker isn't opened over the first.
        let r = bridge.lock().unwrap().handle(&json!({"type":"call","id":103,"method":"profile.pickImage","args":{"kind":"avatar"}})).unwrap();
        assert_eq!(r["error"], crate::picker::ALREADY_OPEN);
        // The choice comes back as an internal message, and the bridge answers call 101 with it.
        let games = dir.path().join("Games2");
        choose.send(Some(games.to_string_lossy().to_string())).unwrap();
        let mut picked = None;
        for _ in 0..250 {
            picked = SEEN.lock().unwrap().iter().find(|m| m["what"] == "picked" && m["reply"]["id"] == 101).cloned();
            if picked.is_some() { break; }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let picked = picked.expect("the choice came back");
        assert_eq!(picked["reply"]["to"], "main");
        assert!(SEEN.lock().unwrap().iter().any(|m| m["name"] == "picker" && m["data"]["open"] == false));
        let out = bridge.lock().unwrap().internal(&picked);
        let res = out.iter().find(|m| m["type"] == "result").expect("an answer");
        assert_eq!((res["id"].as_u64(), res["ok"].as_bool(), res["to"].as_str()), (Some(101), Some(true), Some("main")), "{res}");
        assert_eq!(res["value"]["installRoot"], games.to_string_lossy().as_ref());
        // Closed without a choice: the folder stays, the call is still answered.
        let mut b = bridge.lock().unwrap();
        let same = b.picked("accounts.pickFolder", &json!({}), None).unwrap();
        assert_eq!(same["installRoot"], games.to_string_lossy().as_ref());
        assert_eq!(b.picked("library.addManual", &json!({}), None).unwrap(), Value::Null);
        assert!(b.picked("library.addManual", &json!({}), Some("/nonexistent/game.exe".into())).unwrap_err().contains("File not found"));
    }
    #[test]
    fn claude_actions_are_a_fixed_list() {
        assert_eq!(claude_args("install"), Some(vec!["install"]));
        assert_eq!(claude_args("check"), Some(vec!["status", "--check"]));
        assert_eq!(claude_args("install-code"), Some(vec!["install-code"]));
        assert_eq!(claude_args("remove-code"), Some(vec!["remove-code"]));
        for bad in ["", "auto-update", "install; rm -rf ~", "--help", "status"] { assert_eq!(claude_args(bad), None, "{bad}"); }
    }
    #[test]
    fn helper_run_reads_progress_answer_and_errors() {
        let dir = tempfile::tempdir().unwrap();
        let ok = dir.path().join("hearth-claude");
        std::fs::write(&ok, "import sys\nprint('progress: 40 Downloading Claude Desktop', flush=True)\nprint('log: ignored')\nprint('{\"installed\": true, \"args\": \"' + ' '.join(sys.argv[1:]) + '\"}')\n").unwrap();
        let mut seen = Vec::new();
        let v = helper_run(&ok, &["status", "--check"], &mut |p, l| seen.push((p, l.to_string()))).unwrap();
        assert_eq!(v["installed"], true);
        assert_eq!(v["args"], "status --check");
        assert_eq!(seen, vec![(0.4, "Downloading Claude Desktop".to_string())]);
        let bad = dir.path().join("bad");
        std::fs::write(&bad, "print('error: Close Claude first, then try again')\nraise SystemExit(1)\n").unwrap();
        assert_eq!(helper_run(&bad, &[], &mut |_, _| {}).unwrap_err(), "Close Claude first, then try again");
        let silent = dir.path().join("silent");
        std::fs::write(&silent, "raise SystemExit(3)\n").unwrap();
        assert_eq!(helper_run(&silent, &[], &mut |_, _| {}).unwrap_err(), "silent exited with 3");
    }
    #[test]
    fn claude_act_refuses_what_isnt_on_the_list() {
        let dir = tempfile::tempdir().unwrap();
        let mut b = Bridge::with(Library::new(Store::open(dir.path().join("l.json")), dir.path().to_path_buf()), crate::profiles::Profiles::open(dir.path()), "0.0.23");
        let r = b.handle(&json!({"type":"call","id":4,"method":"claude.act","args":{"action":"auto-update"}})).unwrap();
        assert_eq!(r["ok"], false);
        assert_eq!(r["error"], "Unknown action");
    }
    #[test]
    fn saved_logs_leave_out_personal_details() {
        let dir = tempfile::tempdir().unwrap();
        write_redacted(dir.path(), &[("bridge.log", "12:00:00 gog: refresh_token=abcdef123456 for sam.smith@gmail.com in /home/sam/Games".to_string())], "sam", "/home/sam");
        let t = std::fs::read_to_string(dir.path().join("bridge.log")).unwrap();
        assert!(!t.contains("abcdef123456") && !t.contains("gmail") && !t.contains("/home/sam"), "{t}");
    }
    #[test]
    fn a_request_that_panics_still_gets_an_answer() {
        let dir = tempfile::tempdir().unwrap();
        let mut b = Bridge::with(Library::new(Store::open(dir.path().join("l.json")), dir.path().to_path_buf()), crate::profiles::Profiles::open(dir.path()), "0.0.23");
        // A damaged library.json ("manual" isn't a list) made adding a game panic.
        b.library.store.data["manual"] = json!(5);
        let file = dir.path().join("game.sh");
        std::fs::write(&file, "#!/bin/sh\n").unwrap();
        let r = b.handle(&json!({"type":"call","id":1,"method":"library.addManual","args":{"path": file.to_string_lossy()}})).unwrap();
        assert_eq!(r["id"], 1);
        // And now it's repaired instead: the game goes in a fresh list.
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(b.library.store.data["manual"].as_array().map(|a| a.len()), Some(1));
        let r = b.handle(&json!({"type":"call","id":2,"method":"library.setFav","args":{"id":"steam:1","on":true}})).unwrap();
        assert_eq!(r["ok"], true);
    }
    #[test]
    fn answers_everything_the_electron_host_does() {
        // Every method the Electron host's bridge answers has an answer here too.
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let node = std::fs::read_to_string(dir.join("../linux/src/bridge.js")).unwrap();
        let rust = std::fs::read_to_string(dir.join("src/bridge.rs")).unwrap();
        let methods = regex::Regex::new(r"case '([a-zA-Z]+\.[a-zA-Z.]+)'").unwrap();
        let missing: Vec<String> = methods.captures_iter(&node).map(|c| c[1].to_string())
            .filter(|m| !rust.contains(&format!("\"{m}\" =>")) && !rust.contains(&format!("\"{m}\" |")) && !rust.contains(&format!("| \"{m}\""))).collect();
        assert!(missing.is_empty(), "not in the Rust host yet: {missing:?}");
    }
    #[test]
    fn reads_the_start_page() {
        let a = |v: &[&str]| start_page(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(a(&["nimbus"]), Value::Null);
        assert_eq!(a(&["nimbus", "--windowed", "--settings"]), json!("settings"));
        assert_eq!(a(&["nimbus", "--windowed", "--page", "hhd"]), json!("hhd"));
        assert_eq!(a(&["nimbus", "--page=hhd", "--windowed"]), json!("hhd"));
        assert_eq!(a(&["nimbus", "--windowed", "--page", "shop"]), json!("shop"));
        assert_eq!(a(&["nimbus", "--settings", "--page", "hhd"]), json!("hhd"));
        // Pages Hearth doesn't know, or none given: the usual start (or Settings, when asked for too).
        assert_eq!(a(&["nimbus", "--windowed", "--page", "diskspace"]), json!("diskspace"));
        assert_eq!(a(&["nimbus", "--windowed", "--page=recomps"]), json!("recomps"));
        assert_eq!(a(&["nimbus", "--windowed", "--page", "seats"]), Value::Null);
        assert_eq!(a(&["nimbus", "--page", "rm -rf"]), Value::Null);
        assert_eq!(a(&["nimbus", "--page"]), Value::Null);
        assert_eq!(a(&["nimbus", "--page", "nope", "--settings"]), json!("settings"));
        // The program's own name is never read as an option.
        assert_eq!(a(&["--settings"]), Value::Null);
    }
    #[test]
    fn quick_access_glance_and_quick_replies() {
        let dir = tempfile::tempdir().unwrap();
        let mut b = Bridge::with(Library::new(Store::open(dir.path().join("l.json")), dir.path().to_path_buf()), crate::profiles::Profiles::open(dir.path()), "0.0.23");
        let s = b.dispatch("overlay.settings", &json!({})).unwrap();
        assert_eq!(s["glance"], true);
        assert_eq!(s["quickReplies"], json!(["On my way", "GG", "👍"]));
        assert!(s["qaStyle"].is_null());
        assert_eq!(b.dispatch("overlay.setQaStyle", &json!({"style": "side"})).unwrap()["qaStyle"], "side");
        assert_eq!(b.dispatch("overlay.setQaStyle", &json!({"style": "nonsense"})).unwrap()["qaStyle"], "dock");
        let s = b.dispatch("overlay.setGlance", &json!({"on": false})).unwrap();
        assert_eq!(s["glance"], false);
        assert!(!b.guide.tap_hold.load(std::sync::atomic::Ordering::SeqCst));
        let long = "x".repeat(60);
        let s = b.dispatch("overlay.setQuickReplies", &json!({"list": ["Brb", "", 5, long, "a", "b", "c", "d", "e"]})).unwrap();
        let l = s["quickReplies"].as_array().unwrap();
        assert_eq!(l.len(), 6);
        assert_eq!(l[0], "Brb");
        assert_eq!(l[1].as_str().unwrap().chars().count(), 40);
    }
    #[test]
    fn read_only_calls_answer() {
        let dir = tempfile::tempdir().unwrap();
        let mut b = Bridge::with(Library::new(Store::open(dir.path().join("l.json")), dir.path().to_path_buf()), crate::profiles::Profiles::open(dir.path()), "0.0.23");
        for (i, m) in ["host.info", "library.get", "library.downloads", "accounts.status", "display.get", "update.status", "import.status", "osinstall.status",
                       "overlay.settings", "apps.list", "shell.status", "art.status", "perf.stats", "pad.status", "profiles.get", "profile.get", "desktop.wallpaper",
                       "audio.get", "sys.status", "power.get", "system.info"].iter().enumerate() {
            let r = b.handle(&json!({"type": "call", "id": i, "method": m, "args": {}})).unwrap_or_else(|| panic!("{m}: no answer"));
            assert!(r["ok"] == true || !r["error"].as_str().unwrap_or("").contains("isn't in the Rust version"), "{m}: {r}");
        }
        // Settings › Updates shows Update now only when it knows this is the OS install ("system").
        let info = b.handle(&json!({"type": "call", "id": 98, "method": "host.info", "args": {}})).unwrap();
        for k in ["system", "start", "edition", "live", "installer", "session", "features", "setupDone", "version", "name"] {
            assert!(info["value"].get(k).is_some(), "host.info is missing {k}");
        }
        let a = b.handle(&json!({"type": "call", "id": 99, "method": "accounts.status", "args": {}})).unwrap();
        assert_eq!(a["value"]["accounts"].as_array().unwrap().len(), 5);   // Steam and the four stores (Amazon too)
        assert_eq!(b.handle(&json!({"type": "call", "id": 100, "method": "library.downloads", "args": {}})).unwrap()["value"]["active"], json!([]));
    }
}
