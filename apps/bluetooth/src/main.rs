mod backend;

use backend::{Command, Event, Input, Prompt, Snapshot};
use lumen_app::{
    Align, App, AppPalette, BTN_LEFT, Canvas, Color, Ctx, Fonts, KeyEvent, Keysym, Pointer, Symbol,
    Weight,
};
use std::{
    sync::{Arc, mpsc},
    time::Duration,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Adapter,
    Power,
    Scan,
    Refresh,
    Device(usize),
    Accept,
    Reject,
}
struct Button {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: String,
    action: Action,
    enabled: bool,
    accent: bool,
}
struct Bluetooth {
    palette: AppPalette,
    fonts: Arc<Fonts>,
    tx: mpsc::Sender<Command>,
    events: mpsc::Receiver<Event>,
    state: Snapshot,
    adapter: usize,
    loading: bool,
    busy: bool,
    error: Option<String>,
    prompt: Option<Prompt>,
    input: String,
    scroll: f32,
    hover: Option<Action>,
    focus: usize,
    pairing: Option<String>,
}

fn icon(c: &mut Canvas, x: f32, y: f32, size: f32, color: Color) {
    c.symbol(Symbol::Bluetooth, x, y, size, color);
}
fn fit(fonts: &Fonts, text: &str, width: f32, size: f32) -> String {
    if Canvas::text_width(fonts, text, size, Weight::Regular) <= width {
        return text.into();
    }
    let mut out = text.to_string();
    while !out.is_empty()
        && Canvas::text_width(fonts, &format!("{out}…"), size, Weight::Regular) > width
    {
        out.pop();
    }
    format!("{out}…")
}
impl Bluetooth {
    fn adapter(&self) -> Option<&backend::Adapter> {
        self.state.adapters.get(self.adapter)
    }
    fn device_rows(&self, h: f32) -> Vec<(usize, f32, bool)> {
        let Some(adapter) = self.adapter().filter(|a| a.powered) else {
            return vec![];
        };
        let mut rows = vec![];
        let mut y = 294.0 - self.scroll;
        let mut last = None;
        for (i, device) in self
            .state
            .devices
            .iter()
            .enumerate()
            .filter(|(_, d)| d.adapter == adapter.path)
        {
            let known = device.paired || device.connected;
            let section = last != Some(known);
            if section {
                y += 32.0;
                last = Some(known);
            }
            if y >= 282.0 && y + 68.0 <= h - 24.0 {
                rows.push((i, y, section));
            }
            y += 76.0;
        }
        rows
    }
    fn buttons(&self, w: f32, h: f32) -> Vec<Button> {
        let mut out = vec![];
        let mut add = |x, y, bw, bh, label: &str, action, enabled, accent| {
            out.push(Button {
                x,
                y,
                w: bw,
                h: bh,
                label: label.into(),
                action,
                enabled,
                accent,
            })
        };
        if let Some(prompt) = &self.prompt {
            let y = (h - 242.0) / 2.0;
            if prompt.input != Input::Display {
                add(
                    w / 2.0 + 6.0,
                    y + 178.0,
                    142.0,
                    40.0,
                    "Confirm",
                    Action::Accept,
                    self.valid_input(),
                    true,
                );
            }
            add(
                w / 2.0 - 148.0,
                y + 178.0,
                142.0,
                40.0,
                "Cancel pairing",
                Action::Reject,
                true,
                false,
            );
            return out;
        }
        let ready = !self.busy && !self.loading;
        add(
            w - 120.0,
            20.0,
            96.0,
            36.0,
            "Refresh",
            Action::Refresh,
            ready,
            false,
        );
        if let Some(a) = self.adapter() {
            add(
                36.0,
                161.0,
                w - 220.0,
                36.0,
                &a.name,
                Action::Adapter,
                ready && self.state.adapters.len() > 1,
                false,
            );
            add(
                w - 100.0,
                112.0,
                52.0,
                32.0,
                if a.powered { "Turn off" } else { "Turn on" },
                Action::Power,
                ready,
                true,
            );
            if self.pairing.is_some() {
                add(
                    w - 170.0,
                    220.0,
                    146.0,
                    40.0,
                    "Cancel pairing",
                    Action::Reject,
                    true,
                    false,
                );
            } else {
                add(
                    w - 170.0,
                    220.0,
                    146.0,
                    40.0,
                    if self.state.scan_adapter.as_deref() == Some(&a.path) {
                        "Stop search"
                    } else {
                        "Find devices"
                    },
                    Action::Scan,
                    ready && a.powered,
                    true,
                );
            }
        }
        for (i, y, _) in self.device_rows(h) {
            let d = &self.state.devices[i];
            add(
                w - 148.0,
                y + 15.0,
                108.0,
                38.0,
                if d.connected {
                    "Disconnect"
                } else if d.paired {
                    "Connect"
                } else {
                    "Pair"
                },
                Action::Device(i),
                ready,
                true,
            );
        }
        out
    }
    fn valid_input(&self) -> bool {
        match self.prompt.as_ref().map(|p| p.input) {
            Some(Input::Pin) => !self.input.is_empty() && self.input.len() <= 16,
            Some(Input::Passkey) => {
                self.input.len() == 6 && self.input.bytes().all(|b| b.is_ascii_digit())
            }
            Some(Input::Confirm) => true,
            _ => false,
        }
    }
    fn send(&mut self, cmd: Command) {
        if self.tx.send(cmd).is_ok() {
            self.busy = true;
            self.error = None;
        } else {
            self.error =
                Some("Bluetooth service connection ended. Reopen Bluetooth to retry.".into());
        }
    }
    fn act(&mut self, action: Action) {
        match action {
            Action::Accept | Action::Reject => {
                if action == Action::Accept && !self.valid_input() {
                    return;
                }
                if let Some(p) = self.prompt.take() {
                    if let Some(tx) = p.reply {
                        let _ = tx.try_send((action == Action::Accept).then(|| self.input.clone()));
                    }
                }
                if action == Action::Reject && self.pairing.is_some() {
                    self.cancel_pair();
                }
                self.input.clear();
            }
            Action::Adapter => {
                self.adapter = (self.adapter + 1) % self.state.adapters.len();
                self.scroll = 0.0;
            }
            Action::Refresh => {
                if self.tx.send(Command::Refresh).is_ok() {
                    self.loading = true;
                    self.error = None;
                } else {
                    self.error = Some("Reopen Bluetooth to reconnect to the system service".into());
                }
            }
            Action::Power => {
                if let Some(a) = self.adapter() {
                    self.send(Command::Power(a.path.clone(), !a.powered));
                }
            }
            Action::Scan => {
                if let Some(a) = self.adapter() {
                    self.send(Command::Scan(
                        a.path.clone(),
                        self.state.scan_adapter.as_deref() != Some(&a.path),
                    ));
                }
            }
            Action::Device(i) => {
                if let Some(d) = self.state.devices.get(i) {
                    let cmd = if d.connected {
                        Command::Disconnect(d.path.clone())
                    } else if d.paired {
                        Command::Connect(d.path.clone())
                    } else {
                        Command::Pair(d.path.clone())
                    };
                    if let Command::Pair(path) = &cmd {
                        self.pairing = Some(path.clone());
                    }
                    self.send(cmd);
                }
            }
        }
    }
    fn cancel_pair(&mut self) {
        if let Some(path) = &self.pairing {
            backend::cancel_pair(path.clone());
        }
    }
    fn poll(&mut self, ctx: &mut Ctx<Self>) {
        while let Ok(event) = self.events.try_recv() {
            match event {
                Event::State(state) => {
                    let old = self.adapter().map(|a| a.path.clone());
                    self.state = state;
                    self.adapter = old
                        .and_then(|p| self.state.adapters.iter().position(|a| a.path == p))
                        .unwrap_or(0);
                    self.loading = false;
                }
                Event::Done(result) => {
                    self.busy = false;
                    self.loading = false;
                    self.error = result.err();
                    self.pairing = None;
                }
                Event::Prompt(prompt) => {
                    self.prompt = Some(prompt);
                    self.input.clear();
                    self.focus = 0;
                }
                Event::ClearPrompt => {
                    self.prompt = None;
                    self.input.clear();
                }
            }
            ctx.redraw();
        }
        ctx.after(Duration::from_millis(150), |app, ctx| app.poll(ctx));
    }
    fn text(&self, c: &mut Canvas, s: &str, x: f32, y: f32, width: f32, size: f32, color: Color) {
        c.text(
            &self.fonts,
            &fit(&self.fonts, s, width, size),
            x,
            y,
            size,
            Weight::Regular,
            Align::Start,
            color,
        );
    }
}
impl App for Bluetooth {
    fn app_id(&self) -> &'static str {
        "lumen-bluetooth"
    }
    fn title(&self) -> String {
        "Bluetooth".into()
    }
    fn initial_size(&self) -> (u32, u32) {
        (680, 760)
    }
    fn min_size(&self) -> (u32, u32) {
        (560, 620)
    }
    fn started(&mut self, ctx: &mut Ctx<Self>) {
        self.poll(ctx);
    }
    fn palette_changed(&mut self, palette: AppPalette) {
        self.palette = palette;
    }
    fn draw(&mut self, c: &mut Canvas, ctx: &Ctx<Self>) {
        let p = &self.palette;
        let w = ctx.width;
        let h = ctx.height;
        c.rounded_rect(0.0, 0.0, w, h, 0.0, p.surface);
        icon(c, 36.0, 34.0, 26.0, p.primary);
        c.text(
            &self.fonts,
            "Bluetooth",
            58.0,
            34.0,
            26.0,
            Weight::Medium,
            Align::Start,
            p.on_surface,
        );
        self.text(
            c,
            "Connect your headphones, keyboards and more",
            24.0,
            67.0,
            w - 48.0,
            14.0,
            p.on_surface_variant,
        );
        { c.rounded_rect(24.0, 94.0, w - 48.0, 112.0, 16.0, p.surface_container); c.rounded_rect_outline(24.0, 94.0, w - 48.0, 112.0, 16.0, 1.0, p.outline_variant) };
        let (title, sub) = if self.loading {
            ("Checking Bluetooth…", "Reading adapters and devices")
        } else if let Some(a) = self.adapter() {
            (
                if a.powered {
                    "Bluetooth is on"
                } else {
                    "Bluetooth is off"
                },
                if a.powered {
                    "Choose a device below to connect"
                } else {
                    "Turn on Bluetooth to find nearby devices"
                },
            )
        } else {
            (
                "No Bluetooth adapter found",
                "Check that an adapter is connected and BlueZ is running",
            )
        };
        self.text(c, title, 36.0, 119.0, w - 220.0, 18.0, p.on_surface);
        self.text(c, sub, 36.0, 145.0, w - 220.0, 12.0, p.on_surface_variant);
        let status = if let Some(e) = &self.error {
            e.as_str()
        } else if self.busy {
            "Working…"
        } else if self.adapter().is_some_and(|a| a.discovering) {
            "Searching for nearby devices…"
        } else {
            "Your devices"
        };
        self.text(
            c,
            status,
            24.0,
            240.0,
            w - 210.0,
            14.0,
            if self.error.is_some() {
                p.error
            } else {
                p.on_surface_variant
            },
        );
        if let Some(error) = &self.error {
            self.text(c, error, 24.0, 275.0, w - 48.0, 12.0, p.error);
        }
        let rows = self.device_rows(h);
        if rows.is_empty() && self.adapter().is_some_and(|a| a.powered) {
            icon(c, w / 2.0, 365.0, 48.0, p.on_surface_variant);
            c.text(
                &self.fonts,
                "No devices here yet",
                w / 2.0,
                419.0,
                18.0,
                Weight::Medium,
                Align::Center,
                p.on_surface,
            );
            c.text(
                &self.fonts,
                "Make your device discoverable, then choose Find devices.",
                w / 2.0,
                449.0,
                13.0,
                Weight::Regular,
                Align::Center,
                p.on_surface_variant,
            );
        }
        for (i, y, section) in rows {
            let d = &self.state.devices[i];
            if section {
                self.text(
                    c,
                    if d.paired || d.connected {
                        "SAVED DEVICES"
                    } else {
                        "NEARBY DEVICES"
                    },
                    28.0,
                    y - 18.0,
                    w - 56.0,
                    11.0,
                    p.on_surface_variant,
                );
            }
            { c.rounded_rect(24.0, y, w - 48.0, 68.0, 14.0, p.surface_container_low); c.rounded_rect_outline(24.0, y, w - 48.0, 68.0, 14.0, 1.0, p.outline_variant) };
            c.circle(
                54.0,
                y + 34.0,
                18.0,
                if d.connected {
                    p.secondary_container
                } else {
                    p.surface_container_high
                },
            );
            icon(
                c,
                54.0,
                y + 34.0,
                22.0,
                if d.connected {
                    p.on_secondary_container
                } else {
                    p.on_surface_variant
                },
            );
            self.text(c, &d.name, 84.0, y + 24.0, w - 248.0, 15.0, if d.connected { p.on_secondary_container } else { p.on_surface });
            let detail = format!(
                "{} · {}",
                if d.connected {
                    "Connected"
                } else if d.paired {
                    "Paired"
                } else {
                    "Available"
                },
                d.address
            );
            self.text(
                c,
                &detail,
                84.0,
                y + 47.0,
                w - 248.0,
                12.0,
                if d.connected { p.on_secondary_container } else { p.on_surface_variant },
            );
        }
        if let Some(prompt) = &self.prompt {
            c.rounded_rect(
                0.0,
                0.0,
                w,
                h,
                0.0,
                Color::from_u8(0, 0, 0).with_alpha(0.65),
            );
            let y = (h - 242.0) / 2.0;
            { c.rounded_rect(32.0, y, w - 64.0, 242.0, 22.0, p.surface_container_high); c.rounded_rect_outline(32.0, y, w - 64.0, 242.0, 22.0, 1.0, p.outline_variant) };
            c.text(
                &self.fonts,
                "Pair Bluetooth device",
                w / 2.0,
                y + 32.0,
                21.0,
                Weight::Medium,
                Align::Center,
                p.on_surface,
            );
            self.text(
                c,
                &prompt.message,
                52.0,
                y + 77.0,
                w - 104.0,
                14.0,
                p.on_surface,
            );
            if matches!(prompt.input, Input::Pin | Input::Passkey) {
                { c.rounded_rect(52.0, y + 103.0, w - 104.0, 48.0, 10.0, p.surface_container); c.rounded_rect_outline(52.0, y + 103.0, w - 104.0, 48.0, 10.0, 1.0, p.outline_variant) };
                c.rounded_rect_outline(52.0, y + 103.0, w - 104.0, 48.0, 10.0, 2.0, p.primary);
                self.text(
                    c,
                    if self.input.is_empty() {
                        "Type code here"
                    } else {
                        &self.input
                    },
                    66.0,
                    y + 127.0,
                    w - 132.0,
                    18.0,
                    p.on_surface,
                );
            }
        }
        let buttons = self.buttons(w, h);
        for (i, b) in buttons.iter().enumerate() {
            if b.action == Action::Power {
                let on = self.adapter().is_some_and(|a| a.powered);
                c.toggle(b.x, b.y, on, b.enabled, self.hover == Some(b.action), p.controls());
                if self.focus == i && b.enabled {
                    c.rounded_rect_outline(b.x - 3.0, b.y - 3.0, 58.0, 38.0, 19.0, 2.0, p.primary);
                }
                continue;
            }
            let (bg, fg) = p.controls().button(b.enabled, b.accent || self.hover == Some(b.action));
            c.rounded_rect(b.x, b.y, b.w, b.h, b.h / 2.0, bg);
            if self.focus == i && b.enabled {
                c.rounded_rect_outline(
                    b.x - 2.0,
                    b.y - 2.0,
                    b.w + 4.0,
                    b.h + 4.0,
                    b.h / 2.0 + 2.0,
                    1.0,
                    p.outline,
                );
            }
            c.text(
                &self.fonts,
                &fit(&self.fonts, &b.label, b.w - 16.0, 13.0),
                b.x + b.w / 2.0,
                b.y + b.h / 2.0,
                13.0,
                Weight::Medium,
                Align::Center,
                fg,
            );
        }
    }
    fn pointer(&mut self, event: Pointer, ctx: &mut Ctx<Self>) {
        match event {
            Pointer::Motion { x, y } => {
                self.hover = self
                    .buttons(ctx.width, ctx.height)
                    .iter()
                    .find(|b| b.enabled && x >= b.x && x < b.x + b.w && y >= b.y && y < b.y + b.h)
                    .map(|b| b.action);
            }
            Pointer::Press {
                x,
                y,
                button: BTN_LEFT,
            } => {
                let hit = self
                    .buttons(ctx.width, ctx.height)
                    .into_iter()
                    .find(|b| b.enabled && x >= b.x && x < b.x + b.w && y >= b.y && y < b.y + b.h);
                if let Some(b) = hit {
                    self.act(b.action);
                }
            }
            Pointer::Scroll { dy, discrete, .. } if self.prompt.is_none() => {
                let delta = if discrete != 0 {
                    discrete as f32 * 76.0
                } else {
                    dy
                };
                let count = self
                    .state
                    .devices
                    .iter()
                    .filter(|d| self.adapter().is_some_and(|a| a.path == d.adapter))
                    .count();
                let max = (count as f32 * 76.0 + 80.0 - (ctx.height - 294.0)).max(0.0);
                self.scroll = (self.scroll + delta).clamp(0.0, max);
            }
            Pointer::Leave => self.hover = None,
            _ => {}
        }
        ctx.redraw();
    }
    fn key(&mut self, event: &KeyEvent, ctx: &mut Ctx<Self>) {
        if event.keysym == Keysym::Escape {
            if self.prompt.is_some() {
                self.act(Action::Reject);
            } else {
                ctx.close();
            }
        } else if event.keysym == Keysym::Tab {
            let buttons = self.buttons(ctx.width, ctx.height);
            if !buttons.is_empty() {
                for _ in 0..buttons.len() {
                    self.focus = (self.focus
                        + if ctx.modifiers.shift {
                            buttons.len() - 1
                        } else {
                            1
                        })
                        % buttons.len();
                    if buttons[self.focus].enabled {
                        break;
                    }
                }
            }
        } else if event.keysym == Keysym::Return || event.keysym == Keysym::KP_Enter {
            let buttons = self.buttons(ctx.width, ctx.height);
            if let Some(b) = buttons.get(self.focus).filter(|b| b.enabled) {
                self.act(b.action);
            }
        } else if let Some(prompt) = &self.prompt {
            if matches!(prompt.input, Input::Pin | Input::Passkey) {
                if event.keysym == Keysym::BackSpace {
                    self.input.pop();
                } else if let Some(text) = &event.utf8 {
                    for c in text.chars().filter(|c| !c.is_control()) {
                        if self.input.len()
                            < if prompt.input == Input::Passkey {
                                6
                            } else {
                                16
                            }
                            && (prompt.input == Input::Pin || c.is_ascii_digit())
                        {
                            self.input.push(c);
                        }
                    }
                }
            }
        }
        ctx.redraw();
    }
}
fn main() {
    let (tx, events) = backend::start();
    lumen_app::run(Bluetooth {
        palette: AppPalette::load(),
        fonts: lumen_app::fonts(),
        tx,
        events,
        state: Snapshot::default(),
        adapter: 0,
        loading: true,
        busy: false,
        error: None,
        prompt: None,
        input: String::new(),
        scroll: 0.0,
        hover: None,
        focus: 0,
        pairing: None,
    });
}
