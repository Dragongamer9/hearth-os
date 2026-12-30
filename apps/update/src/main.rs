//! Lumen Update: one button, one loading bar.

mod backend;

use std::{f32::consts::TAU, sync::Arc};

use backend::Event;
use lumen_app::{Align, App, AppPalette, BTN_LEFT, Canvas, Color, Ctx, Fonts, KeyEvent, Keysym, Pointer, Weight};

const BUTTON_W: f32 = 180.0;
const BUTTON_H: f32 = 44.0;
const BAR_W: f32 = 300.0;
const BAR_H: f32 = 8.0;

enum State {
    Ready,
    Updating { status: String, fraction: f32 },
    UpToDate,
    RestartNeeded,
    Failed(String),
}

struct Update {
    palette: AppPalette,
    fonts: Arc<Fonts>,
    state: State,
    hovered: bool,
}

impl Update {
    fn button_label(&self) -> Option<&'static str> {
        match self.state {
            State::Ready => Some("Update"),
            State::Updating { .. } => None,
            State::UpToDate => Some("Done"),
            State::RestartNeeded => Some("Restart"),
            State::Failed(_) => Some("Try Again"),
        }
    }

    fn button_rect(ctx: &Ctx<Self>) -> (f32, f32) {
        ((ctx.width - BUTTON_W) / 2.0, ctx.height - BUTTON_H - 20.0)
    }

    fn over_button(&self, x: f32, y: f32, ctx: &Ctx<Self>) -> bool {
        let (bx, by) = Self::button_rect(ctx);
        self.button_label().is_some() && x >= bx && x < bx + BUTTON_W && y >= by && y < by + BUTTON_H
    }

    fn activate(&mut self, ctx: &mut Ctx<Self>) {
        match self.state {
            State::Ready | State::Failed(_) => self.start(ctx),
            State::UpToDate => ctx.close(),
            State::RestartNeeded => backend::restart(),
            State::Updating { .. } => {}
        }
    }

    fn start(&mut self, ctx: &mut Ctx<Self>) {
        self.state = State::Updating { status: "Checking for updates".into(), fraction: 0.0 };
        self.hovered = false;
        let sender = ctx.sender();
        backend::run(move |event| {
            let _ = sender.send(Box::new(move |app: &mut Update, ctx: &mut Ctx<Update>| {
                app.state = match event {
                    Event::Progress { status, fraction } => State::Updating { status, fraction },
                    Event::Finished { restart: true } => State::RestartNeeded,
                    Event::Finished { restart: false } => State::UpToDate,
                    Event::Failed(message) => State::Failed(message),
                };
                ctx.redraw();
            }));
        });
    }

    fn message(&self) -> &str {
        match &self.state {
            State::Ready => "Keep lumenOS and your apps up to date.",
            State::Updating { status, .. } => status,
            State::UpToDate => "Everything is up to date.",
            State::RestartNeeded => "Update ready. Restart to finish.",
            State::Failed(message) => message,
        }
    }
}

/// The app's icon: two arrows circling the sun, all in the logo's solid yellow (#FFB900).
fn draw_update_icon(canvas: &mut Canvas, cx: f32, cy: f32, radius: f32) {
    let color = Color::from_u8(255, 185, 0);
    let point = |angle: f32, distance: f32| (cx + angle.cos() * distance, cy + angle.sin() * distance);
    let line_width = radius * 0.17;
    for start in [0.0, TAU / 2.0] {
        // Each arrow sweeps most of a half circle, then ends in an arrowhead.
        let (from, to) = (start + 0.10 * TAU, start + 0.40 * TAU);
        const STEPS: u32 = 18;
        for step in 0..STEPS {
            let a = from + (to - from) * step as f32 / STEPS as f32;
            let b = from + (to - from) * (step + 1) as f32 / STEPS as f32;
            let (x0, y0) = point(a, radius * 0.8);
            let (x1, y1) = point(b, radius * 0.8);
            canvas.line(x0, y0, x1, y1, line_width, color);
        }
        let (tip_x, tip_y) = point(to + 0.045 * TAU, radius * 0.8);
        for offset in [radius * 0.56, radius * 1.04] {
            let (x, y) = point(to - 0.01 * TAU, offset);
            canvas.line(tip_x, tip_y, x, y, line_width, color);
        }
    }
    canvas.circle(cx, cy, radius * 0.36, color);
}

impl App for Update {
    fn app_id(&self) -> &'static str {
        "lumen-update"
    }

    fn title(&self) -> String {
        "Lumen Update".into()
    }

    fn initial_size(&self) -> (u32, u32) {
        (400, 232)
    }

    fn min_size(&self) -> (u32, u32) {
        (360, 220)
    }

    fn palette_changed(&mut self, palette: AppPalette) {
        self.palette = palette;
    }

    fn draw(&mut self, canvas: &mut Canvas, ctx: &Ctx<Self>) {
        let palette = self.palette.clone();
        let (width, height) = (ctx.width, ctx.height);
        let center = width / 2.0;
        canvas.rounded_rect(0.0, 0.0, width, height, 0.0, palette.surface);

        draw_update_icon(canvas, center, 40.0, 22.0);
        canvas.text(&self.fonts, "Lumen Update", center, 78.0, 18.0, Weight::Medium, Align::Center, palette.on_surface);

        let message = Canvas::ellipsize(&self.fonts, self.message(), 13.0, Weight::Regular, width - 48.0);
        canvas.text(&self.fonts, &message, center, 104.0, 13.0, Weight::Regular, Align::Center, palette.on_surface_variant);

        if let State::Updating { fraction, .. } = self.state {
            let (x, y) = (center - BAR_W / 2.0, 134.0);
            canvas.rounded_rect(x, y, BAR_W, BAR_H, BAR_H / 2.0, palette.outline_variant);
            let filled = (BAR_W * fraction.clamp(0.0, 1.0)).max(BAR_H);
            canvas.rounded_rect(x, y, filled, BAR_H, BAR_H / 2.0, palette.primary);
        }

        if let Some(label) = self.button_label() {
            let (x, y) = Self::button_rect(ctx);
            let (fill, text) = palette.accent_fill();
            let fill = if self.hovered { fill.with_alpha(0.86) } else { fill };
            canvas.rounded_rect(x, y, BUTTON_W, BUTTON_H, BUTTON_H / 2.0, fill);
            canvas.text(&self.fonts, label, center, y + BUTTON_H / 2.0, 14.0, Weight::Medium, Align::Center, text);
        }
    }

    fn key(&mut self, event: &KeyEvent, ctx: &mut Ctx<Self>) {
        if event.keysym == Keysym::Return {
            self.activate(ctx);
            ctx.redraw();
        }
    }

    fn pointer(&mut self, event: Pointer, ctx: &mut Ctx<Self>) {
        match event {
            Pointer::Motion { x, y } => self.hovered = self.over_button(x, y, ctx),
            Pointer::Press { x, y, button: BTN_LEFT } if self.over_button(x, y, ctx) => self.activate(ctx),
            Pointer::Leave => self.hovered = false,
            _ => return,
        }
        ctx.redraw();
    }
}

fn main() {
    lumen_app::run(Update {
        palette: AppPalette::load(),
        fonts: lumen_app::fonts(),
        state: State::Ready,
        hovered: false,
    });
}
