//! Native Wi-Fi manager. NetworkManager operations run on one background worker.
mod backend;
use backend::{Backend, Command, Network, Security, Snapshot};
use lumen_app::{
    Align, App, AppPalette, BTN_LEFT, Canvas, Ctx, Fonts, KeyEvent, Keysym, Pointer, Weight,
};
use std::{
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};
use zeroize::{Zeroize, Zeroizing};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Toggle,
    Scan,
    Available,
    SavedTab,
    Row(usize),
    Password,
    Ssid,
    Remember,
    Connect,
    Cancel,
}
struct Prompt {
    network: Network,
    password: Zeroizing<String>,
    cursor: usize,
    ssid: String,
    ssid_cursor: usize,
    remember: bool,
    focus: usize,
}
impl Prompt {
    fn new(network: Network) -> Self {
        Self {
            focus: if network.hidden { 4 } else if network.security.password() { 0 } else { 1 },
            network,
            password: Zeroizing::new(String::new()),
            cursor: 0,
            ssid: String::new(),
            ssid_cursor: 0,
            remember: true,
        }
    }
}
struct Manager {
    palette: AppPalette,
    fonts: Arc<Fonts>,
    snapshot: Option<Snapshot>,
    error: Option<String>,
    message: String,
    busy: bool,
    saved_tab: bool,
    offset: usize,
    hover: Option<Hit>,
    focus: Option<Hit>,
    prompt: Option<Prompt>,
    worker: Option<mpsc::Sender<Command>>,
}
impl Manager {
    fn send(&mut self, command: Command, ctx: &mut Ctx<Self>) {
        if self.busy {
            return;
        }
        let refresh = matches!(command, Command::Refresh);
        if self
            .worker
            .as_ref()
            .is_some_and(|tx| tx.send(command).is_ok())
        {
            self.busy = !refresh;
            self.error = None;
            self.message = "Working…".into();
        } else {
            self.error = Some("Network worker is unavailable. Reopen Network Manager.".into());
        }
        ctx.redraw();
    }
    fn row_count(&self) -> usize {
        self.snapshot
            .as_ref()
            .map(|s| {
                if self.saved_tab {
                    s.saved.len()
                } else {
                    s.networks.len()
                }
            })
            .unwrap_or(0)
    }
    fn visible(h: f32) -> usize {
        ((h - 274.0) / 70.0).max(1.0) as usize
    }
    fn controls(&self, w: f32, h: f32) -> Vec<(Hit, f32, f32, f32, f32)> {
        if self.prompt.is_some() {
            let x = (w - 420.0) / 2.0;
            let extra = if self.prompt.as_ref().is_some_and(|p| p.network.hidden) { 76.0 } else { 0.0 };
            let y = (h - 330.0 - extra) / 2.0 + extra;
            let mut controls = vec![
                (Hit::Remember, x + 24.0, y + 166.0, 372.0, 28.0),
                (Hit::Cancel, x + 168.0, y + 258.0, 104.0, 40.0),
                (Hit::Connect, x + 284.0, y + 258.0, 112.0, 40.0),
            ];
            if self
                .prompt
                .as_ref()
                .is_some_and(|p| p.network.security.password())
            {
                controls.insert(0, (Hit::Password, x + 24.0, y + 108.0, 372.0, 48.0));
            }
            if extra > 0.0 { controls.insert(0, (Hit::Ssid, x + 24.0, y + 108.0 - extra, 372.0, 48.0)); }
            return controls;
        }
        let mut controls = vec![
            (Hit::Toggle, w - 84.0, 33.0, 52.0, 32.0),
            (Hit::Scan, w - 128.0, 110.0, 96.0, 36.0),
            (Hit::Available, 24.0, 170.0, 150.0, 36.0),
            (Hit::SavedTab, 182.0, 170.0, 150.0, 36.0),
        ];
        for (visible, i) in (self.offset..self.row_count())
            .take(Self::visible(h))
            .enumerate()
        {
            controls.push((
                Hit::Row(i),
                24.0,
                220.0 + visible as f32 * 70.0,
                w - 48.0,
                62.0,
            ));
        }
        controls
    }
    fn hit(&self, x: f32, y: f32, w: f32, h: f32) -> Option<Hit> {
        self.controls(w, h)
            .into_iter()
            .find(|(_, rx, ry, rw, rh)| x >= *rx && x < rx + rw && y >= *ry && y < ry + rh)
            .map(|r| r.0)
    }
    fn activate(&mut self, hit: Hit, ctx: &mut Ctx<Self>) {
        if self.prompt.is_some() {
            match hit {
                Hit::Ssid => {
                    if let Some(p) = &mut self.prompt { p.focus = 4; }
                }
                Hit::Password => {
                    if let Some(p) = &mut self.prompt {
                        p.focus = 0
                    }
                }
                Hit::Remember => {
                    if let Some(p) = &mut self.prompt {
                        p.remember = !p.remember;
                        p.focus = 1;
                    }
                }
                Hit::Cancel => {
                    self.prompt = None;
                }
                Hit::Connect => {
                    let valid = self
                        .prompt
                        .as_ref()
                        .is_some_and(|p| backend::valid_password(p.network.security, &p.password)
                            && (!p.network.hidden || (1..=32).contains(&p.ssid.len())));
                    if valid {
                        let mut p = self.prompt.take().unwrap();
                        if p.network.hidden {
                            p.network.ssid = p.ssid.as_bytes().to_vec();
                            p.network.name = p.ssid;
                        }
                        self.send(Command::Connect(p.network, p.password, p.remember), ctx);
                    } else {
                        self.error = Some(
                            "Enter a valid password and a network name of 1–32 bytes for hidden Wi-Fi.".into(),
                        );
                    }
                }
                _ => {}
            }
            ctx.redraw();
            return;
        }
        if self.busy {
            return;
        }
        match hit {
            Hit::Toggle => {
                if let Some(s) = &self.snapshot {
                    if s.hardware && s.devices > 0 {
                        self.send(Command::Enable(!s.enabled), ctx);
                    }
                }
            }
            Hit::Scan => self.send(Command::Scan, ctx),
            Hit::Available | Hit::SavedTab => {
                self.saved_tab = hit == Hit::SavedTab;
                self.offset = 0;
            }
            Hit::Row(i) => {
                if self.saved_tab {
                    if let Some((_, path)) = self.snapshot.as_ref().and_then(|s| s.saved.get(i)) {
                        self.send(Command::Saved(path.clone()), ctx);
                    }
                } else if let Some(n) = self
                    .snapshot
                    .as_ref()
                    .and_then(|s| s.networks.get(i))
                    .cloned()
                {
                    if n.connecting {
                        self.message="Connecting… NetworkManager is negotiating authentication and IP settings.".into();
                    } else if n.connected {
                        self.send(Command::Disconnect(n.device), ctx);
                    } else if n.security == Security::Unsupported && n.saved.is_none() {
                        self.error=Some("This security type needs a preconfigured NetworkManager profile. Enterprise, WEP and OWE setup are not supported here.".into());
                    } else if n.saved.is_none() {
                        self.error = None;
                        self.prompt = Some(Prompt::new(n));
                    } else {
                        self.send(
                            Command::Connect(n, Zeroizing::new(String::new()), true),
                            ctx,
                        );
                    }
                }
            }
            _ => {}
        }
        ctx.redraw();
    }
    fn text(&self, c: &mut Canvas, text: &str, x: f32, y: f32, size: f32, color: lumen_app::Color) {
        c.text(
            &self.fonts,
            text,
            x,
            y,
            size,
            Weight::Regular,
            Align::Start,
            color,
        );
    }
    fn fit(&self, text: &str, size: f32, width: f32) -> String {
        Canvas::ellipsize(&self.fonts, text, size, Weight::Regular, width)
    }
    fn button(&self, c: &mut Canvas, hit: Hit, label: &str, x: f32, y: f32, w: f32, active: bool) {
        let p = &self.palette;
        let (bg, fg) = p.controls().button(true, active || self.hover == Some(hit));
        c.rounded_rect(x, y, w, 36.0, 18.0, bg);
        if self.focus == Some(hit) && self.prompt.is_none() {
            c.rounded_rect_outline(x - 2.0, y - 2.0, w + 4.0, 40.0, 20.0, 2.0, p.primary);
        }
        c.text(
            &self.fonts,
            label,
            x + w / 2.0,
            y + 18.0,
            13.0,
            Weight::Medium,
            Align::Center,
            fg,
        );
    }
}
impl App for Manager {
    fn app_id(&self) -> &'static str {
        "lumen-network"
    }
    fn title(&self) -> String {
        "Network Manager".into()
    }
    fn initial_size(&self) -> (u32, u32) {
        (560, 680)
    }
    fn min_size(&self) -> (u32, u32) {
        (480, 440)
    }
    fn palette_changed(&mut self, p: AppPalette) {
        self.palette = p;
    }
    fn started(&mut self, ctx: &mut Ctx<Self>) {
        let (tx, rx) = mpsc::channel();
        self.worker = Some(tx);
        let sender = ctx.sender();
        std::thread::spawn(move || {
            let mut backend = None;
            let mut scans = ScanProgress::default();
            loop {
                let command = match rx.recv_timeout(Duration::from_secs(if scans.pending.is_some() { 1 } else { 3 })) {
                    Ok(c) => c,
                    Err(mpsc::RecvTimeoutError::Timeout) => Command::Refresh,
                    Err(_) => break,
                };
                let is_refresh = matches!(command, Command::Refresh);
                let explicit_scan = matches!(command, Command::Scan);
                let result = (|| {
                    if backend.is_none() {
                        backend = Some(
                            Backend::new().map_err(|e| format!("System bus unavailable: {e}"))?,
                        );
                    }
                    let b = backend.as_ref().unwrap();
                    // Do not include error bodies from calls containing credentials.
                    // RequestScan is asynchronous: keep polling until LastScan
                    // advances, rather than displaying the old empty cache.
                    let before = if explicit_scan { Some(b.snapshot().map_err(|e| format!("NetworkManager unavailable: {e}"))?) } else { None };
                    b.action(command).map_err(action_error)?;
                    if let Some(before) = before { scans.requested(before.last_scan, Instant::now()); }
                    let mut snapshot = b.snapshot().map_err(|e| format!("NetworkManager unavailable: {e}"))?;
                    scans.observe(&mut snapshot, Instant::now());
                    if scans.should_scan(&snapshot, Instant::now()) {
                        match b.action(Command::Scan) {
                            Ok(()) => {
                                scans.requested(snapshot.last_scan, Instant::now());
                                snapshot.scanning = true;
                            }
                            Err(e) => {
                                scans.last_request = Some(Instant::now());
                                snapshot.warning = Some(action_error(e));
                            }
                        }
                    }
                    Ok(snapshot)
                })();
                let failed = result.is_err();
                let delivered = sender.send(Box::new(move |app: &mut Manager, ctx: &mut Ctx<Manager>| {
                    if !is_refresh {
                        app.busy = false;
                    }
                    match result {
                        Ok(snapshot) => {
                            if app.snapshot.is_none() {
                                app.error = None;
                                app.message = "Choose Remember network to reconnect automatically across logins.".into();
                            }
                            app.snapshot = Some(snapshot);
                            if !is_refresh {
                                app.error = None;
                                app.message = "Request accepted; connection status updates automatically.".into();
                            }
                        }
                        Err(error) => {
                            app.error = Some(error);
                            if is_refresh {
                                app.snapshot = None;
                            }
                        }
                    }
                    app.offset = app.offset.min(app.row_count().saturating_sub(Self::visible(ctx.height)));
                    ctx.redraw();
                }));
                if delivered.is_err() {
                    break;
                }
                if failed {
                    backend = None;
                }
            }
        });
        self.send(Command::Refresh, ctx);
    }
    fn draw(&mut self, c: &mut Canvas, ctx: &Ctx<Self>) {
        let p = &self.palette;
        let (w, h) = (ctx.width, ctx.height);
        c.rounded_rect(0.0, 0.0, w, h, 0.0, p.surface);
        c.text(
            &self.fonts,
            "Wi-Fi",
            24.0,
            44.0,
            26.0,
            Weight::Medium,
            Align::Start,
            p.on_surface,
        );
        self.text(c, "Network Manager", 24.0, 76.0, 13.0, p.on_surface_variant);
        let enabled = self.snapshot.as_ref().is_some_and(|s| s.enabled);
        let available = self.snapshot.as_ref().is_some_and(|s| s.hardware && s.devices > 0) && !self.busy;
        c.toggle(w - 84.0, 33.0, enabled, available, self.hover == Some(Hit::Toggle), p.controls());
        if self.focus == Some(Hit::Toggle) {
            c.rounded_rect_outline(w - 87.0, 30.0, 58.0, 38.0, 19.0, 2.0, p.primary);
        }
        let status = match &self.snapshot {
            None => "Waiting for NetworkManager",
            Some(s) if s.devices == 0 => "No Wi-Fi adapter found",
            Some(s) if !s.hardware => "Wi-Fi is blocked by a hardware switch",
            Some(s) if !s.enabled => "Wi-Fi is off",
            Some(s) => &s.status,
        };
        { c.rounded_rect(24.0, 102.0, w - 48.0, 54.0, 16.0, p.surface_container); c.rounded_rect_outline(24.0, 102.0, w - 48.0, 54.0, 16.0, 1.0, p.outline_variant) };
        self.text(
            c,
            &self.fit(status, 13.0, w - 184.0),
            40.0,
            129.0,
            13.0,
            p.on_surface_variant,
        );
        self.button(
            c,
            Hit::Scan,
            if self.busy { "Working…" } else if self.snapshot.as_ref().is_some_and(|s| s.scanning) { "Scanning…" } else { "Rescan" },
            w - 128.0,
            110.0,
            96.0,
            false,
        );
        self.button(
            c,
            Hit::Available,
            "Available",
            24.0,
            170.0,
            150.0,
            !self.saved_tab,
        );
        self.button(
            c,
            Hit::SavedTab,
            "Saved",
            182.0,
            170.0,
            150.0,
            self.saved_tab,
        );
        if self.row_count() == 0 {
            let msg = if self.saved_tab {
                "No saved Wi-Fi connections"
            } else if self.snapshot.as_ref().is_some_and(|s| s.scanning) {
                "Scanning for nearby Wi-Fi networks…"
            } else if enabled {
                "No networks found. Check signal or antennas, then Rescan."
            } else {
                "Turn on Wi-Fi to discover networks"
            };
            self.text(c, msg, 40.0, 252.0, 14.0, p.on_surface_variant);
        }
        if let Some(s) = &self.snapshot {
            for (r, i) in (self.offset..self.row_count())
                .take(Self::visible(h))
                .enumerate()
            {
                let y = 220.0 + r as f32 * 70.0;
                let hit = Hit::Row(i);
                c.rounded_rect(
                    24.0,
                    y,
                    w - 48.0,
                    62.0,
                    16.0,
                    if self.hover == Some(hit) {
                        p.surface_container_high
                    } else {
                        p.surface_container
                    },
                );
                if self.focus == Some(hit) {
                    c.rounded_rect_outline(24.0, y, w - 48.0, 62.0, 16.0, 2.0, p.primary);
                }
                let (name, subtitle, action) = if self.saved_tab {
                    (
                        &s.saved[i].0,
                        "Saved profile · Connect using NetworkManager".to_string(),
                        "Connect",
                    )
                } else {
                    let n = &s.networks[i];
                    let sub = format!(
                        "{} · {}%{}",
                        n.security.label(),
                        n.strength,
                        if n.connected {
                            " · Connected"
                        } else if n.connecting {
                            " · Connecting…"
                        } else if n.saved.is_some() {
                            " · Saved"
                        } else {
                            ""
                        }
                    );
                    (
                        &n.name,
                        sub,
                        if n.connected {
                            "Disconnect"
                        } else if n.connecting {
                            "Connecting…"
                        } else {
                            "Connect"
                        },
                    )
                };
                self.text(
                    c,
                    &self.fit(name, 15.0, w - 202.0),
                    40.0,
                    y + 21.0,
                    15.0,
                    p.on_surface,
                );
                self.text(
                    c,
                    &self.fit(&subtitle, 12.0, w - 202.0),
                    40.0,
                    y + 44.0,
                    12.0,
                    p.on_surface_variant,
                );
                c.text(
                    &self.fonts,
                    action,
                    w - 40.0,
                    y + 31.0,
                    12.0,
                    Weight::Medium,
                    Align::End,
                    p.primary,
                );
            }
        }
        let footer = self
            .error
            .as_deref()
            .or_else(|| self.snapshot.as_ref().and_then(|s| s.warning.as_deref()))
            .unwrap_or(&self.message);
        self.text(
            c,
            &self.fit(footer, 12.0, w - 48.0),
            24.0,
            h - 32.0,
            12.0,
            if self.error.is_some() {
                p.error
            } else {
                p.on_surface_variant
            },
        );
        if self.row_count() > Self::visible(h) {
            self.text(
                c,
                &format!(
                    "{}–{} of {} · Scroll for more",
                    self.offset + 1,
                    (self.offset + Self::visible(h)).min(self.row_count()),
                    self.row_count()
                ),
                24.0,
                h - 13.0,
                11.0,
                p.on_surface_variant,
            );
        }
        if let Some(prompt) = &self.prompt {
            c.rounded_rect(0.0, 0.0, w, h, 0.0, p.surface.with_alpha(0.88));
            let x = (w - 420.0) / 2.0;
            let extra = if prompt.network.hidden { 76.0 } else { 0.0 };
            let y = (h - 330.0 - extra) / 2.0;
            { c.rounded_rect(x, y, 420.0, 330.0 + extra, 24.0, p.surface_container_high); c.rounded_rect_outline(x, y, 420.0, 330.0 + extra, 24.0, 1.0, p.outline_variant) };
            self.text(
                c,
                "Connect to Wi-Fi",
                x + 24.0,
                y + 32.0,
                20.0,
                p.on_surface,
            );
            self.text(
                c,
                &self.fit(&prompt.network.name, 14.0, 372.0),
                x + 24.0,
                y + 64.0,
                14.0,
                p.on_surface_variant,
            );
            if prompt.network.hidden {
                self.text(c, "Network name (SSID)", x + 24.0, y + 92.0, 12.0, p.on_surface_variant);
                c.rounded_rect(x + 24.0, y + 108.0, 372.0, 48.0, 12.0, p.surface);
                c.rounded_rect_outline(x + 24.0, y + 108.0, 372.0, 48.0, 12.0,
                    if prompt.focus == 4 { 2.0 } else { 1.0 }, if prompt.focus == 4 { p.primary } else { p.outline_variant });
                self.text(c, &self.fit(&prompt.ssid, 15.0, 340.0), x + 40.0, y + 132.0, 15.0, p.on_surface);
            }
            let y = y + extra;
            if prompt.network.security.password() {
                self.text(
                    c,
                    "Password",
                    x + 24.0,
                    y + 92.0,
                    12.0,
                    p.on_surface_variant,
                );
                c.rounded_rect(x + 24.0, y + 108.0, 372.0, 48.0, 12.0, p.surface);
                c.rounded_rect_outline(
                    x + 24.0,
                    y + 108.0,
                    372.0,
                    48.0,
                    12.0,
                    if prompt.focus == 0 { 2.0 } else { 1.0 },
                    if prompt.focus == 0 {
                        p.primary
                    } else {
                        p.outline_variant
                    },
                );
                let shown = "•".repeat(prompt.password.chars().count());
                // The cursor stays visible for long secrets; never draw the password itself.
                let before = prompt.password[..prompt.cursor].chars().count();
                let start = before.saturating_sub(30);
                let mask: String = shown.chars().skip(start).take(33).collect();
                self.text(c, &mask, x + 40.0, y + 132.0, 18.0, p.on_surface);
                if prompt.focus == 0 {
                    let cw = Canvas::text_width(
                        &self.fonts,
                        &"•".repeat(before - start),
                        18.0,
                        Weight::Regular,
                    );
                    c.rounded_rect(x + 40.0 + cw, y + 120.0, 2.0, 24.0, 1.0, p.primary);
                }
            } else {
                self.text(
                    c,
                    "Open network — traffic may be unencrypted.",
                    x + 24.0,
                    y + 128.0,
                    13.0,
                    p.on_surface_variant,
                );
            }
            c.rounded_rect(
                x + 24.0,
                y + 170.0,
                20.0,
                20.0,
                5.0,
                if prompt.remember {
                    p.primary_container
                } else {
                    p.surface
                },
            );
            c.rounded_rect_outline(x + 24.0, y + 170.0, 20.0, 20.0, 5.0, 1.0, p.outline);
            if prompt.remember {
                c.line(
                    x + 29.0,
                    y + 180.0,
                    x + 33.0,
                    y + 184.0,
                    2.0,
                    p.on_primary_container,
                );
                c.line(
                    x + 33.0,
                    y + 184.0,
                    x + 40.0,
                    y + 175.0,
                    2.0,
                    p.on_primary_container,
                );
            }
            self.text(
                c,
                "Remember network",
                x + 56.0,
                y + 180.0,
                14.0,
                p.on_surface,
            );
            if prompt.focus == 1 {
                c.rounded_rect_outline(x + 20.0, y + 164.0, 380.0, 32.0, 8.0, 2.0, p.primary);
            }
            self.text(
                c,
                if prompt.remember {
                    "NetworkManager saves this profile for future logins."
                } else {
                    "This connection is temporary until disconnected."
                },
                x + 24.0,
                y + 212.0,
                12.0,
                p.on_surface_variant,
            );
            if let Some(error) = &self.error {
                self.text(
                    c,
                    &self.fit(error, 11.0, 372.0),
                    x + 24.0,
                    y + 237.0,
                    11.0,
                    p.error,
                );
            }
            self.button(c, Hit::Cancel, "Cancel", x + 168.0, y + 258.0, 104.0, false);
            self.button(
                c,
                Hit::Connect,
                "Connect",
                x + 284.0,
                y + 258.0,
                112.0,
                true,
            );
            if matches!(prompt.focus, 2 | 3) {
                let bx = if prompt.focus == 2 {
                    x + 168.0
                } else {
                    x + 284.0
                };
                c.rounded_rect_outline(
                    bx - 2.0,
                    y + 256.0,
                    if prompt.focus == 2 { 108.0 } else { 116.0 },
                    40.0,
                    20.0,
                    2.0,
                    p.primary,
                );
            }
        }
    }
    fn key(&mut self, e: &KeyEvent, ctx: &mut Ctx<Self>) {
        if let Some(p) = &mut self.prompt {
            match e.keysym {
                Keysym::Escape => {
                    self.prompt = None;
                    self.error = None;
                }
                Keysym::Tab | Keysym::ISO_Left_Tab => {
                    let mut order = vec![];
                    if p.network.hidden { order.push(4); }
                    if p.network.security.password() { order.push(0); }
                    order.extend([1, 2, 3]);
                    let index = order.iter().position(|&f| f == p.focus).unwrap_or(0);
                    p.focus = order[(index + if ctx.modifiers.shift { order.len() - 1 } else { 1 }) % order.len()];
                }
                Keysym::Return | Keysym::KP_Enter => {
                    let hit = match p.focus {
                        1 => Hit::Remember,
                        2 => Hit::Cancel,
                        _ => Hit::Connect,
                    };
                    self.activate(hit, ctx);
                }
                Keysym::space if p.focus == 1 => self.activate(Hit::Remember, ctx),
                _ if p.focus == 4 => {
                    if ctx.modifiers.ctrl && e.keysym == Keysym::v { ctx.request_paste(); }
                    else { edit_ssid(p, e, ctx.modifiers.ctrl, ctx.modifiers.alt); }
                }
                _ if p.focus == 0 => {
                    if ctx.modifiers.ctrl && e.keysym == Keysym::v {
                        ctx.request_paste();
                    } else if ctx.modifiers.ctrl && e.keysym == Keysym::a {
                        p.password.zeroize();
                        p.cursor = 0;
                    } else {
                        match e.keysym {
                            Keysym::BackSpace => {
                                if p.cursor > 0 {
                                    let prev = p.password[..p.cursor]
                                        .char_indices()
                                        .last()
                                        .map(|(i, _)| i)
                                        .unwrap_or(0);
                                    p.password.replace_range(prev..p.cursor, "");
                                    p.cursor = prev;
                                }
                            }
                            Keysym::Delete => {
                                if p.cursor < p.password.len() {
                                    let end = p.cursor
                                        + p.password[p.cursor..].chars().next().unwrap().len_utf8();
                                    p.password.replace_range(p.cursor..end, "");
                                }
                            }
                            Keysym::Left => {
                                p.cursor = p.password[..p.cursor]
                                    .char_indices()
                                    .last()
                                    .map(|(i, _)| i)
                                    .unwrap_or(0)
                            }
                            Keysym::Right => {
                                if p.cursor < p.password.len() {
                                    p.cursor +=
                                        p.password[p.cursor..].chars().next().unwrap().len_utf8();
                                }
                            }
                            Keysym::Home => p.cursor = 0,
                            Keysym::End => p.cursor = p.password.len(),
                            _ => {
                                if !ctx.modifiers.ctrl && !ctx.modifiers.alt {
                                    if let Some(text) = &e.utf8 {
                                        insert_password(p, text);
                                    }
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        } else {
            match e.keysym {
                Keysym::Tab | Keysym::ISO_Left_Tab => {
                    let controls = self.controls(ctx.width, ctx.height);
                    let len = controls.len();
                    let current = controls.iter().position(|r| Some(r.0) == self.focus);
                    let next = match current {
                        Some(i) => (i + if ctx.modifiers.shift { len - 1 } else { 1 }) % len,
                        None => 0,
                    };
                    self.focus = Some(controls[next].0);
                }
                Keysym::Return | Keysym::KP_Enter | Keysym::space => {
                    if let Some(hit) = self.focus {
                        self.activate(hit, ctx);
                    }
                }
                Keysym::Down => {
                    self.offset = (self.offset + 1)
                        .min(self.row_count().saturating_sub(Self::visible(ctx.height)))
                }
                Keysym::Up => self.offset = self.offset.saturating_sub(1),
                Keysym::F5 => self.send(Command::Scan, ctx),
                _ => {}
            }
        }
        ctx.redraw();
    }
    fn paste(&mut self, mut text: String, ctx: &mut Ctx<Self>) {
        if let Some(p) = &mut self.prompt {
            if p.focus == 0 {
                insert_password(p, &text);
            } else if p.focus == 4 { insert_ssid(p, &text); }
        }
        text.zeroize();
        ctx.redraw();
    }
    fn pointer(&mut self, event: Pointer, ctx: &mut Ctx<Self>) {
        match event {
            Pointer::Motion { x, y } => {
                self.hover = self.hit(x, y, ctx.width, ctx.height);
            }
            Pointer::Leave => self.hover = None,
            Pointer::Press {
                x,
                y,
                button: BTN_LEFT,
            } => {
                if let Some(hit) = self.hit(x, y, ctx.width, ctx.height) {
                    self.focus = Some(hit);
                    self.activate(hit, ctx);
                }
            }
            Pointer::Scroll { dy, discrete, .. } if self.prompt.is_none() => {
                let down = if discrete != 0 {
                    discrete > 0
                } else {
                    dy > 0.0
                };
                self.offset = if down {
                    (self.offset + 1)
                        .min(self.row_count().saturating_sub(Self::visible(ctx.height)))
                } else {
                    self.offset.saturating_sub(1)
                };
            }
            _ => {}
        }
        ctx.redraw();
    }
}
// NetworkManager returns from RequestScan before its AP cache is updated.
#[derive(Default)]
struct ScanProgress {
    last_request: Option<Instant>,
    pending: Option<(i64, Instant)>,
}
impl ScanProgress {
    fn requested(&mut self, baseline: i64, now: Instant) {
        self.last_request = Some(now);
        self.pending = Some((baseline, now));
    }
    fn should_scan(&self, snapshot: &Snapshot, now: Instant) -> bool {
        snapshot.enabled && snapshot.hardware && snapshot.devices > 0 && self.pending.is_none()
            && self.last_request.is_none_or(|t| now.duration_since(t) >= Duration::from_secs(30))
    }
    fn observe(&mut self, snapshot: &mut Snapshot, now: Instant) {
        if let Some((baseline, requested)) = self.pending {
            if snapshot.last_scan > baseline || !snapshot.enabled || !snapshot.hardware || snapshot.devices == 0 {
                self.pending = None;
            } else if now.duration_since(requested) >= Duration::from_secs(20) {
                self.pending = None;
                snapshot.warning = Some("Wi-Fi scan did not finish. Check the adapter, then try Rescan.".into());
            }
        }
        snapshot.scanning = self.pending.is_some();
    }
}

fn action_error(error: zbus::Error) -> String {
    if let zbus::Error::MethodError(name, _, _) = error {
        let name = name.as_str();
        if name.contains("AccessDenied")
            || name.contains("NotAuthorized")
            || name.contains("PermissionDenied")
        {
            return "Permission denied. Authorize NetworkManager changes through the desktop authentication prompt.".into();
        }
        if name.contains("NoSecrets") || name.contains("SecretsRequired") {
            return "This profile needs a password from a NetworkManager secret agent. A new personal network can be joined from Available.".into();
        }
    }
    "NetworkManager could not complete the request. Check Wi-Fi availability, authentication and permissions, then retry.".into()
}
fn insert_ssid(p: &mut Prompt, text: &str) {
    let clean: String = text.chars().filter(|c| !c.is_control()).collect();
    if p.ssid.len() + clean.len() <= 32 {
        p.ssid.insert_str(p.ssid_cursor, &clean);
        p.ssid_cursor += clean.len();
    }
}
fn edit_ssid(p: &mut Prompt, e: &KeyEvent, ctrl: bool, alt: bool) {
    if ctrl && e.keysym == Keysym::a { p.ssid.clear(); p.ssid_cursor = 0; return; }
    match e.keysym {
        Keysym::BackSpace | Keysym::Left => {
            let previous = p.ssid[..p.ssid_cursor].char_indices().last().map_or(0, |(i, _)| i);
            if e.keysym == Keysym::BackSpace { p.ssid.replace_range(previous..p.ssid_cursor, ""); }
            p.ssid_cursor = previous;
        }
        Keysym::Delete | Keysym::Right if p.ssid_cursor < p.ssid.len() => {
            let end = p.ssid_cursor + p.ssid[p.ssid_cursor..].chars().next().unwrap().len_utf8();
            if e.keysym == Keysym::Delete { p.ssid.replace_range(p.ssid_cursor..end, ""); } else { p.ssid_cursor = end; }
        }
        Keysym::Home => p.ssid_cursor = 0,
        Keysym::End => p.ssid_cursor = p.ssid.len(),
        _ if !ctrl && !alt => { if let Some(text) = &e.utf8 { insert_ssid(p, text); } }
        _ => {},
    }
}

fn insert_password(p: &mut Prompt, text: &str) {
    let clean = Zeroizing::new(text.chars().filter(|c| !c.is_control()).collect::<String>());
    if p.password.len() + clean.len() <= 128 {
        p.password.insert_str(p.cursor, &clean);
        p.cursor += clean.len();
    }
}
fn main() {
    lumen_app::run(Manager {
        palette: AppPalette::load(),
        fonts: lumen_app::fonts(),
        snapshot: None,
        error: None,
        message: "Choose Remember network to reconnect automatically across logins.".into(),
        busy: false,
        saved_tab: false,
        offset: 0,
        hover: None,
        focus: None,
        prompt: None,
        worker: None,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn prompt() -> Prompt {
        Prompt::new(Network {
            name: "Test".into(),
            ssid: b"Test".to_vec(),
            hidden: false,
            device: "/device".into(),
            ap: "/ap".into(),
            strength: 50,
            security: Security::Personal,
            saved: None,
            connected: false,
            connecting: false,
        })
    }
    #[test]
    fn hidden_network_name_is_editable_and_limited_to_32_bytes() {
        let mut network = prompt().network;
        network.hidden = true; network.ssid.clear();
        let mut p = Prompt::new(network);
        assert_eq!(p.focus, 4);
        insert_ssid(&mut p, "café");
        assert_eq!(p.ssid, "café");
        assert_eq!(p.ssid_cursor, p.ssid.len());
        insert_ssid(&mut p, &"x".repeat(32));
        assert_eq!(p.ssid, "café");
    }

    #[test]
    fn scans_when_opened_and_waits_for_fresh_networkmanager_results() {
        let mut scan = ScanProgress::default();
        let mut snapshot = Snapshot { enabled: true, hardware: true, devices: 1, last_scan: -1, ..Default::default() };
        let now = Instant::now();
        assert!(scan.should_scan(&snapshot, now));
        scan.requested(-1, now);
        scan.observe(&mut snapshot, now + Duration::from_secs(1));
        assert!(snapshot.scanning);
        assert!(!scan.should_scan(&snapshot, now + Duration::from_secs(1)));
        snapshot.last_scan = 100;
        scan.observe(&mut snapshot, now + Duration::from_secs(2));
        assert!(!snapshot.scanning);
        assert!(!scan.should_scan(&snapshot, now + Duration::from_secs(2)));
        assert!(scan.should_scan(&snapshot, now + Duration::from_secs(30)));
        scan.requested(100, now + Duration::from_secs(30));
        scan.observe(&mut snapshot, now + Duration::from_secs(51));
        assert!(!snapshot.scanning);
        assert!(snapshot.warning.is_some());
        snapshot.enabled = false;
        assert!(!scan.should_scan(&snapshot, now + Duration::from_secs(90)));
    }

    #[test]
    fn new_connections_default_to_remembered_for_personal_and_open_networks() {
        let p = prompt();
        assert!(p.remember);
        assert_eq!(p.focus, 0);
        let mut network = p.network;
        network.security = Security::Open;
        let open = Prompt::new(network);
        assert!(open.remember);
        assert_eq!(open.focus, 1);
        assert!(backend::valid_password(
            open.network.security,
            &open.password
        ));
    }
    #[test]
    fn password_insert_preserves_unicode_cursor_and_filters_controls() {
        let mut p = prompt();
        insert_password(&mut p, "é🔒");
        p.cursor = "é".len();
        insert_password(&mut p, "a\n\0");
        assert_eq!(&*p.password, "éa🔒");
        assert_eq!(p.cursor, 3);
        assert!(p.password.is_char_boundary(p.cursor));
    }
    #[test]
    fn oversized_paste_is_rejected_atomically() {
        let mut p = prompt();
        insert_password(&mut p, "password");
        insert_password(&mut p, &"x".repeat(129));
        assert_eq!(&*p.password, "password");
        assert_eq!(p.cursor, 8);
    }
}
