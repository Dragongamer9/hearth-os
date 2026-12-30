//! The lumenOS installer: welcome, disk, account, confirm, install.

mod backend;

use std::{f32::consts::TAU, sync::Arc, time::Duration};

use backend::{Disk, Event, Install};
use lumen_app::{Align, App, AppPalette, BTN_LEFT, Canvas, Color, Ctx, Fonts, KeyEvent, Keysym, Pointer, Weight};

const ROW_H: f32 = 56.0;
const FIELD_H: f32 = 38.0;
const VISIBLE_ZONES: usize = 5;
const ERASE_DELAY: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Welcome,
    Disk,
    Account,
    Confirm,
    Installing,
    Done,
    Failed,
}

#[derive(Clone, Copy, PartialEq)]
enum Hit {
    Next,
    Back,
    Quit,
    Disk(usize),
    Field(usize),
    Zone(usize),
}

struct Rect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    hit: Hit,
}

struct Installer {
    palette: AppPalette,
    fonts: Arc<Fonts>,
    page: Page,
    disks: Vec<Disk>,
    disk: Option<usize>,
    /// Full name, username, password, confirm password, time zone search.
    fields: [String; 5],
    username_edited: bool,
    focus: usize,
    zones: Vec<String>,
    zone: Option<String>,
    progress: f32,
    status: String,
    error: String,
    hover: Option<Hit>,
    /// The erase button starts disabled, so a double-click on Continue can't press it.
    erase_armed: bool,
}

const LABELS: [&str; 5] = ["Your name", "Username", "Password", "Confirm password", "Time zone"];

impl Installer {
    fn matching_zones(&self) -> Vec<&String> {
        let query = self.fields[4].to_lowercase().replace(' ', "_");
        self.zones.iter().filter(|z| z.to_lowercase().contains(&query)).take(VISIBLE_ZONES).collect()
    }

    fn account_problem(&self) -> Option<&'static str> {
        let [name, user, password, confirm, _] = &self.fields;
        if name.trim().is_empty() {
            Some("Enter your name.")
        } else if !backend::valid_username(user) {
            Some("Usernames use lowercase letters, numbers, - and _, and start with a letter.")
        } else if password.is_empty() {
            Some("Choose a password.")
        } else if password != confirm {
            Some("The passwords don't match.")
        } else if self.zone.is_none() {
            Some("Choose your time zone from the list.")
        } else {
            None
        }
    }

    fn can_continue(&self) -> bool {
        match self.page {
            Page::Disk => self.disk.is_some_and(|i| self.disks[i].large_enough()),
            Page::Account => self.account_problem().is_none(),
            Page::Confirm => self.erase_armed,
            Page::Welcome | Page::Done | Page::Failed => true,
            Page::Installing => false,
        }
    }

    fn next_label(&self) -> Option<&'static str> {
        match self.page {
            Page::Welcome | Page::Disk | Page::Account => Some("Continue"),
            Page::Confirm => Some("Erase Disk and Install"),
            Page::Done => Some("Restart"),
            Page::Failed | Page::Installing => None,
        }
    }

    fn back_page(&self) -> Option<Page> {
        match self.page {
            Page::Disk => Some(Page::Welcome),
            Page::Account => Some(Page::Disk),
            Page::Confirm => Some(Page::Account),
            Page::Failed => Some(Page::Disk),
            _ => None,
        }
    }

    fn rects(&self, width: f32, height: f32) -> Vec<Rect> {
        let mut rects = Vec::new();
        let y = height - 64.0;
        if let Some(label) = self.next_label() {
            let w = Canvas::text_width(&self.fonts, label, 14.0, Weight::Medium) + 48.0;
            rects.push(Rect { x: width - w - 24.0, y, w, h: 40.0, hit: Hit::Next });
        }
        if self.back_page().is_some() {
            rects.push(Rect { x: 24.0, y, w: 92.0, h: 40.0, hit: Hit::Back });
        }
        if matches!(self.page, Page::Welcome | Page::Failed) && self.back_page().is_none() {
            rects.push(Rect { x: 24.0, y, w: 150.0, h: 40.0, hit: Hit::Quit });
        }
        match self.page {
            Page::Disk => {
                for i in 0..self.disks.len() {
                    rects.push(Rect { x: 40.0, y: 118.0 + i as f32 * (ROW_H + 8.0), w: width - 80.0, h: ROW_H, hit: Hit::Disk(i) });
                }
            }
            Page::Account => {
                for i in 0..5 {
                    rects.push(Rect { x: 200.0, y: 76.0 + i as f32 * (FIELD_H + 10.0), w: width - 240.0, h: FIELD_H, hit: Hit::Field(i) });
                }
                for i in 0..self.matching_zones().len() {
                    rects.push(Rect { x: 200.0, y: 318.0 + i as f32 * 26.0, w: width - 240.0, h: 26.0, hit: Hit::Zone(i) });
                }
            }
            _ => {}
        }
        rects
    }

    fn activate(&mut self, hit: Hit, ctx: &mut Ctx<Self>) {
        match hit {
            Hit::Next if self.can_continue() => self.advance(ctx),
            Hit::Back => {
                if let Some(page) = self.back_page() {
                    self.page = page;
                }
            }
            Hit::Quit => ctx.close(),
            Hit::Disk(i) => self.disk = Some(i),
            Hit::Field(i) => self.focus = i,
            Hit::Zone(i) => {
                if let Some(zone) = self.matching_zones().get(i).map(|z| (*z).clone()) {
                    self.fields[4] = zone.clone();
                    self.zone = Some(zone);
                }
            }
            Hit::Next => {}
        }
    }

    fn advance(&mut self, ctx: &mut Ctx<Self>) {
        match self.page {
            Page::Welcome => {
                self.disks = backend::disks();
                self.disk = None;
                self.page = Page::Disk;
            }
            Page::Disk => self.page = Page::Account,
            Page::Account => {
                self.page = Page::Confirm;
                self.erase_armed = false;
                ctx.after(ERASE_DELAY, |app, ctx| {
                    app.erase_armed = true;
                    ctx.redraw();
                });
            }
            Page::Confirm => self.start(ctx),
            Page::Done => backend::restart(),
            Page::Installing | Page::Failed => {}
        }
    }

    fn start(&mut self, ctx: &mut Ctx<Self>) {
        let Some(disk) = self.disk.map(|i| self.disks[i].path.clone()) else { return };
        let Some(timezone) = self.zone.clone() else { return };
        self.page = Page::Installing;
        self.progress = 0.0;
        self.status = "Starting".into();
        let install = Install {
            disk,
            user: self.fields[1].clone(),
            full_name: self.fields[0].trim().to_string(),
            password: self.fields[2].clone(),
            timezone,
        };
        let sender = ctx.sender();
        backend::run(install, move |event| {
            let _ = sender.send(Box::new(move |app: &mut Installer, ctx: &mut Ctx<Installer>| {
                match event {
                    Event::Progress(fraction, status) => {
                        app.progress = fraction;
                        app.status = status;
                    }
                    Event::Finished => app.page = Page::Done,
                    Event::Failed(message) => {
                        app.error = message;
                        app.page = Page::Failed;
                    }
                }
                ctx.redraw();
            }));
        });
    }

    fn heading(&self, c: &mut Canvas, title: &str, subtitle: &str, width: f32) {
        let p = &self.palette;
        c.text(&self.fonts, title, 40.0, 42.0, 22.0, Weight::Medium, Align::Start, p.on_surface);
        let subtitle = Canvas::ellipsize(&self.fonts, subtitle, 13.0, Weight::Regular, width - 80.0);
        c.text(&self.fonts, &subtitle, 40.0, 72.0, 13.0, Weight::Regular, Align::Start, p.on_surface_variant);
    }

    fn draw_field(&self, c: &mut Canvas, index: usize, rect: &Rect) {
        let p = &self.palette;
        c.text(&self.fonts, LABELS[index], 40.0, rect.y + rect.h / 2.0, 13.0, Weight::Regular, Align::Start, p.on_surface_variant);
        { c.rounded_rect(rect.x, rect.y, rect.w, rect.h, 8.0, p.surface_container); c.rounded_rect_outline(rect.x, rect.y, rect.w, rect.h, 8.0, 1.0, p.outline_variant) };
        let focused = self.focus == index;
        if focused {
            c.rounded_rect_outline(rect.x, rect.y, rect.w, rect.h, 8.0, 2.0, p.primary);
        }
        let shown = if index == 2 || index == 3 { "•".repeat(self.fields[index].chars().count()) } else { self.fields[index].clone() };
        c.text(&self.fonts, &shown, rect.x + 12.0, rect.y + rect.h / 2.0, 13.0, Weight::Regular, Align::Start, p.on_surface);
        if focused {
            let end = rect.x + 12.0 + Canvas::text_width(&self.fonts, &shown, 13.0, Weight::Regular);
            c.rounded_rect(end + 1.0, rect.y + 10.0, 1.5, rect.h - 20.0, 0.0, p.on_surface);
        }
    }
}

/// The lumenOS logo. Always its own yellow, whatever the accent colour is.
/// branding/logo.svg has the same shape and yellow. Change them together.
fn draw_sun(c: &mut Canvas, cx: f32, cy: f32, radius: f32) {
    let color = Color::from_u8(255, 185, 0);
    c.circle(cx, cy, radius * 0.5, color);
    for ray in 0..8 {
        let (sin, cos) = (ray as f32 / 8.0 * TAU).sin_cos();
        c.line(cx + cos * radius * 0.72, cy + sin * radius * 0.72, cx + cos * radius, cy + sin * radius, radius * 0.13, color);
    }
}

impl App for Installer {
    fn app_id(&self) -> &'static str {
        "lumenos-install"
    }
    fn title(&self) -> String {
        "Install lumenOS".into()
    }
    fn initial_size(&self) -> (u32, u32) {
        (640, 520)
    }
    fn min_size(&self) -> (u32, u32) {
        (640, 520)
    }
    fn palette_changed(&mut self, palette: AppPalette) {
        self.palette = palette;
    }

    fn draw(&mut self, c: &mut Canvas, ctx: &Ctx<Self>) {
        let p = self.palette.clone();
        let (w, h) = (ctx.width, ctx.height);
        let center = w / 2.0;
        c.rounded_rect(0.0, 0.0, w, h, 0.0, p.surface);
        let rects = self.rects(w, h);

        match self.page {
            Page::Welcome => {
                draw_sun(c, center, 150.0, 56.0);
                c.text(&self.fonts, "Welcome to lumenOS", center, 244.0, 26.0, Weight::Medium, Align::Center, p.on_surface);
                c.text(&self.fonts, "This takes a few minutes. Nothing changes on your computer", center, 284.0, 14.0, Weight::Regular, Align::Center, p.on_surface_variant);
                c.text(&self.fonts, "until you confirm on the last step.", center, 306.0, 14.0, Weight::Regular, Align::Center, p.on_surface_variant);
            }
            Page::Disk => {
                self.heading(c, "Choose a disk", "lumenOS uses the whole disk. Anything on the disk you choose will be erased.", w);
                if self.disks.is_empty() {
                    c.text(&self.fonts, "No disks were found.", center, 200.0, 14.0, Weight::Regular, Align::Center, p.on_surface_variant);
                }
                for rect in &rects {
                    let Hit::Disk(i) = rect.hit else { continue };
                    let disk = &self.disks[i];
                    let selected = self.disk == Some(i);
                    c.rounded_rect(rect.x, rect.y, rect.w, rect.h, 10.0, if selected { p.secondary_container } else { p.surface_container });
                    if selected {
                        c.rounded_rect_outline(rect.x, rect.y, rect.w, rect.h, 10.0, 2.0, p.primary);
                    }
                    c.text(&self.fonts, &disk.title(), rect.x + 16.0, rect.y + 20.0, 14.0, Weight::Medium, Align::Start, p.on_surface);
                    let detail = if disk.large_enough() { disk.path.clone() } else { format!("{}: too small, needs at least 64 GB", disk.path) };
                    c.text(&self.fonts, &detail, rect.x + 16.0, rect.y + 40.0, 12.0, Weight::Regular, Align::Start, p.on_surface_variant);
                }
            }
            Page::Account => {
                c.text(&self.fonts, "Create your account", 40.0, 42.0, 22.0, Weight::Medium, Align::Start, p.on_surface);
                for rect in &rects {
                    match rect.hit {
                        Hit::Field(i) => self.draw_field(c, i, rect),
                        Hit::Zone(i) => {
                            if let Some(zone) = self.matching_zones().get(i) {
                                if self.hover == Some(rect.hit) || self.zone.as_ref() == Some(*zone) {
                                    c.rounded_rect(rect.x, rect.y, rect.w, rect.h, 6.0, p.secondary_container);
                                }
                                c.text(&self.fonts, &zone.replace('_', " "), rect.x + 12.0, rect.y + 13.0, 12.0, Weight::Regular, Align::Start, p.on_surface);
                            }
                        }
                        _ => {}
                    }
                }
                if let Some(problem) = self.account_problem() {
                    let problem = Canvas::ellipsize(&self.fonts, problem, 12.0, Weight::Regular, w - 280.0);
                    c.text(&self.fonts, &problem, 130.0, h - 44.0, 12.0, Weight::Regular, Align::Start, p.on_surface_variant);
                }
            }
            Page::Confirm => {
                let disk = self.disk.map(|i| self.disks[i].clone());
                self.heading(c, "Ready to install", "Please check this carefully. It can't be undone.", w);
                { c.rounded_rect(40.0, 110.0, w - 80.0, 110.0, 10.0, p.surface_container); c.rounded_rect_outline(40.0, 110.0, w - 80.0, 110.0, 10.0, 1.0, p.outline_variant) };
                c.text(&self.fonts, "Everything on this disk will be permanently erased:", 58.0, 136.0, 13.0, Weight::Regular, Align::Start, p.error);
                if let Some(disk) = disk {
                    c.text(&self.fonts, &disk.title(), 58.0, 166.0, 18.0, Weight::Medium, Align::Start, p.on_surface);
                    c.text(&self.fonts, &disk.path, 58.0, 194.0, 12.0, Weight::Regular, Align::Start, p.on_surface_variant);
                }
                let account = format!("Account: {} ({})", self.fields[0].trim(), self.fields[1]);
                let account = Canvas::ellipsize(&self.fonts, &account, 13.0, Weight::Regular, w - 80.0);
                c.text(&self.fonts, &account, 40.0, 250.0, 13.0, Weight::Regular, Align::Start, p.on_surface);
                let zone = format!("Time zone: {}", self.zone.clone().unwrap_or_default().replace('_', " "));
                c.text(&self.fonts, &zone, 40.0, 274.0, 13.0, Weight::Regular, Align::Start, p.on_surface);
            }
            Page::Installing => {
                draw_sun(c, center, 150.0, 40.0);
                c.text(&self.fonts, "Installing lumenOS", center, 226.0, 22.0, Weight::Medium, Align::Center, p.on_surface);
                c.text(&self.fonts, &self.status, center, 258.0, 13.0, Weight::Regular, Align::Center, p.on_surface_variant);
                let (x, bar) = (center - 200.0, 400.0);
                c.rounded_rect(x, 288.0, bar, 8.0, 4.0, p.outline_variant);
                c.rounded_rect(x, 288.0, (bar * self.progress.clamp(0.0, 1.0)).max(8.0), 8.0, 4.0, p.primary);
            }
            Page::Done => {
                draw_sun(c, center, 150.0, 56.0);
                c.text(&self.fonts, "lumenOS is installed", center, 244.0, 26.0, Weight::Medium, Align::Center, p.on_surface);
                c.text(&self.fonts, "Restart and remove the USB drive when the screen goes dark.", center, 284.0, 14.0, Weight::Regular, Align::Center, p.on_surface_variant);
            }
            Page::Failed => {
                c.text(&self.fonts, "The installation didn't finish", center, 180.0, 22.0, Weight::Medium, Align::Center, p.on_surface);
                let message = Canvas::ellipsize(&self.fonts, &self.error, 13.0, Weight::Regular, w - 80.0);
                c.text(&self.fonts, &message, center, 216.0, 13.0, Weight::Regular, Align::Center, p.on_surface_variant);
            }
        }

        for rect in &rects {
            let hovered = self.hover == Some(rect.hit);
            match rect.hit {
                Hit::Next => {
                    let enabled = self.can_continue();
                    let (fill, text) = if self.page == Page::Confirm { (p.error, p.surface) } else { p.accent_fill() };
                    let fill = if !enabled { p.secondary_container.with_alpha(0.3) } else if hovered { fill.with_alpha(0.86) } else { fill };
                    let text = if enabled { text } else { p.on_surface.with_alpha(0.38) };
                    c.rounded_rect(rect.x, rect.y, rect.w, rect.h, 20.0, fill);
                    c.text(&self.fonts, self.next_label().unwrap_or(""), rect.x + rect.w / 2.0, rect.y + 20.0, 14.0, Weight::Medium, Align::Center, text);
                }
                Hit::Back | Hit::Quit => {
                    let label = if rect.hit == Hit::Back { "Back" } else { "Try lumenOS first" };
                    c.rounded_rect(rect.x, rect.y, rect.w, rect.h, 20.0, if hovered { p.surface_container_high } else { p.surface_container });
                    c.text(&self.fonts, label, rect.x + rect.w / 2.0, rect.y + 20.0, 13.0, Weight::Medium, Align::Center, p.on_surface);
                }
                _ => {}
            }
        }
    }

    fn key(&mut self, event: &KeyEvent, ctx: &mut Ctx<Self>) {
        if self.page == Page::Account {
            let focus = self.focus;
            if event.keysym == Keysym::Tab {
                self.focus = (focus + if ctx.modifiers.shift { 4 } else { 1 }) % 5;
            } else if event.keysym == Keysym::BackSpace {
                self.fields[focus].pop();
                self.changed(focus);
            } else if let Some(text) = event.utf8.as_ref().filter(|t| t.chars().all(|c| !c.is_control())) {
                self.fields[focus].push_str(text);
                self.changed(focus);
            }
            ctx.redraw();
        } else if event.keysym == Keysym::Return && matches!(self.page, Page::Welcome | Page::Disk) && self.can_continue() {
            // The erase step is deliberately excluded: it only responds to a click.
            self.advance(ctx);
            ctx.redraw();
        }
    }

    fn pointer(&mut self, event: Pointer, ctx: &mut Ctx<Self>) {
        let find = |app: &Self, x: f32, y: f32, ctx: &Ctx<Self>| {
            app.rects(ctx.width, ctx.height).into_iter().find(|r| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h).map(|r| r.hit)
        };
        match event {
            Pointer::Motion { x, y } => self.hover = find(self, x, y, ctx),
            Pointer::Press { x, y, button: BTN_LEFT } => {
                if let Some(hit) = find(self, x, y, ctx) {
                    self.activate(hit, ctx);
                }
            }
            Pointer::Leave => self.hover = None,
            _ => return,
        }
        ctx.redraw();
    }
}

impl Installer {
    fn changed(&mut self, field: usize) {
        match field {
            0 if !self.username_edited => self.fields[1] = backend::suggest_username(&self.fields[0]),
            1 => self.username_edited = true,
            4 => self.zone = None,
            _ => {}
        }
    }
}

fn main() {
    lumen_app::run(Installer {
        palette: AppPalette::load(),
        fonts: lumen_app::fonts(),
        page: Page::Welcome,
        disks: Vec::new(),
        disk: None,
        fields: Default::default(),
        username_edited: false,
        focus: 0,
        zones: backend::timezones(),
        zone: None,
        progress: 0.0,
        status: String::new(),
        error: String::new(),
        hover: None,
        erase_armed: false,
    });
}
