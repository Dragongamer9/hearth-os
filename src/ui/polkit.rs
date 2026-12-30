//! The administrator password dialog shown for polkit requests.

use std::time::{Duration, Instant};

use smithay::{
    backend::renderer::gles::GlesRenderer,
    utils::{Logical, Point, Rectangle},
};

use super::{
    Layer, Ui,
    canvas::{Align, Canvas, Symbol, Weight},
    hash_of, solid,
};
use crate::{polkit_agent::AuthRequest, render::LumenElement, theme::Color};

const CARD_W: f32 = 440.0;
const CARD_H: f32 = 300.0;
const OPEN: Duration = Duration::from_millis(220);
const SHAKE: Duration = Duration::from_millis(420);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AuthHit {
    Cancel,
    Confirm,
    Field,
    Card,
}

pub struct AuthDialog {
    pub request: AuthRequest,
    pub password: String,
    pub busy: bool,
    pub error: Option<String>,
    error_at: Option<Instant>,
    opened: Instant,
}

impl AuthDialog {
    pub fn new(request: AuthRequest) -> AuthDialog {
        AuthDialog {
            request,
            password: String::new(),
            busy: false,
            error: None,
            error_at: None,
            opened: Instant::now(),
        }
    }

    pub fn failed(&mut self, message: String) {
        self.busy = false;
        self.error = Some(message);
        self.error_at = Some(Instant::now());
        self.password.clear();
    }

    /// Tells polkit the outcome and drops the dialog's claim on it.
    pub fn finish(self, ok: bool) {
        let _ = self.request.reply.try_send(if ok { Ok(()) } else { Err(()) });
    }
}

fn card(output: Rectangle<i32, Logical>) -> (f32, f32) {
    ((output.size.w as f32 - CARD_W) / 2.0, (output.size.h as f32 - CARD_H) / 2.0)
}

fn buttons(x: f32, y: f32) -> [(AuthHit, f32, f32, f32, f32); 2] {
    let (bw, bh) = (120.0, 40.0);
    let by = y + CARD_H - 24.0 - bh;
    [
        (AuthHit::Cancel, x + CARD_W - 24.0 - bw * 2.0 - 12.0, by, bw, bh),
        (AuthHit::Confirm, x + CARD_W - 24.0 - bw, by, bw, bh),
    ]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AuthPart { Card, Field, Buttons }
impl AuthPart {
    fn rect(self) -> Rectangle<i32, Logical> {
        match self {
            Self::Card => Rectangle::new((-32, -32).into(), (504, 364).into()),
            Self::Field => Rectangle::new((24, 150).into(), (392, 80).into()),
            Self::Buttons => Rectangle::new((164, 236).into(), (252, 40).into()),
        }
    }
}

impl Ui {
    pub fn auth_hit(&self, output: Rectangle<i32, Logical>, pos: Point<f64, Logical>) -> Option<AuthHit> {
        let local = pos - output.loc.to_f64();
        let (px, py) = (local.x as f32, local.y as f32);
        let (x, y) = card(output);
        for (hit, bx, by, bw, bh) in buttons(x, y) {
            if px >= bx && px <= bx + bw && py >= by && py <= by + bh {
                return Some(hit);
            }
        }
        let fy = y + 150.0;
        if px >= x + 24.0 && px <= x + CARD_W - 24.0 && py >= fy && py <= fy + 44.0 {
            return Some(AuthHit::Field);
        }
        (px >= x && px <= x + CARD_W && py >= y && py <= y + CARD_H).then_some(AuthHit::Card)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn auth_elements(
        &mut self,
        renderer: &mut GlesRenderer,
        dialog: &AuthDialog,
        output_name: &str,
        output: Rectangle<i32, Logical>,
        scale: f64,
        hover: Option<AuthHit>,
        out: &mut Vec<LumenElement>,
    ) {
        let shake = dialog
            .error_at
            .map(|t| super::anim_t(t, SHAKE))
            .filter(|t| *t < 1.0)
            .map(|t| ((t * std::f64::consts::PI * 7.0).sin() * 12.0 * (1.0 - t)) as i32)
            .unwrap_or(0);
        let t = super::Curve::EMPHASIZED_DECELERATE.at(super::anim_t(dialog.opened, OPEN));
        let (x, y) = card(output);
        for part in [AuthPart::Field, AuthPart::Buttons, AuthPart::Card] {
            let content = match part {
                AuthPart::Card => hash_of(&(&dialog.request.message, &dialog.request.user)),
                AuthPart::Field => hash_of(&(dialog.password.chars().count(), dialog.busy, &dialog.error)),
                AuthPart::Buttons => hash_of(&hover.filter(|h| matches!(h, AuthHit::Cancel | AuthHit::Confirm))),
            };
            let key = hash_of(&(content, (scale * 1000.0) as i64));
            let cache_key = format!("{output_name}/auth/{part:?}");
            let rect = part.rect();
            if self.overlays.get(&cache_key).and_then(|v| v.first()).is_none_or(|l| l.key != key) {
                let c = self.draw_auth(dialog, scale as f32, hover, part);
                self.overlays.insert(cache_key.clone(), vec![Layer::from_canvas(&c, rect, key)]);
            }
            if let Some(e) = self.overlays.get(&cache_key).and_then(|v| v.first()).and_then(|l| {
                l.element(renderer, output.loc, scale, t as f32,
                    (x as f64 + shake as f64, y as f64 + (1.0 - t) * 18.0).into())
            }) { out.push(e); }
        }
        // A GPU solid covers the output; typing only uploads the small card.
        out.push(solid(&mut self.scrim, output, scale, Color::rgba(0.0, 0.0, 0.0, 0.45 * t as f32)));
    }

    fn draw_auth(&mut self, d: &AuthDialog, scale: f32, hover: Option<AuthHit>, part: AuthPart) -> Canvas {
        let p = self.palette.clone();
        let fonts = self.fonts.clone();
        let rect = part.rect();
        let mut c = Canvas::new(rect.size.w as f32, rect.size.h as f32, scale);
        let (x, y) = (-rect.loc.x as f32, -rect.loc.y as f32);
        if part == AuthPart::Card {
            // Draw only the visible shadow rings; filling underneath the opaque
            // card eight times wastes most of the prompt's initial frame budget.
            for (spread, alpha) in [(18.0, 0.025), (12.0, 0.045), (6.0, 0.07)] {
                c.rounded_rect_outline(x - spread, y - spread + 7.0, CARD_W + spread * 2.0, CARD_H + spread * 2.0,
                    16.0 + spread, 8.0, Color::rgba(0.0, 0.0, 0.0, alpha));
            }
            { c.rounded_rect(x, y, CARD_W, CARD_H, 16.0, p.surface_container_high); c.rounded_rect_outline(x, y, CARD_W, CARD_H, 16.0, 1.0, p.outline_variant) };
            c.circle(x + 44.0, y + 46.0, 20.0, p.primary_container);
            c.symbol(Symbol::Settings, x + 44.0, y + 46.0, 20.0, p.on_primary_container);
            c.text(&fonts, "Authentication required", x + 76.0, y + 46.0, 18.0, Weight::Medium, Align::Start, p.on_surface);
            // polkit messages are one sentence; wrap onto two lines at most.
            let msg = d.request.message.trim();
            let max = CARD_W - 48.0;
            let (line1, line2) = split_line(&fonts, msg, max);
            c.text(&fonts, &line1, x + 24.0, y + 90.0, 14.0, Weight::Regular, Align::Start, p.on_surface_variant);
            if !line2.is_empty() {
                let l2 = Canvas::ellipsize(&fonts, &line2, 14.0, Weight::Regular, max);
                c.text(&fonts, &l2, x + 24.0, y + 110.0, 14.0, Weight::Regular, Align::Start, p.on_surface_variant);
            }
            let label = format!("Password for {}", d.request.user);
            c.text(&fonts, &label, x + 24.0, y + 138.0, 12.0, Weight::Medium, Align::Start, p.primary);

        }
        if part == AuthPart::Field {
            let (fx, fy, fw, fh) = (x + 24.0, y + 150.0, CARD_W - 48.0, 44.0);
            { c.rounded_rect(fx, fy, fw, fh, 10.0, p.surface_container_highest); c.rounded_rect_outline(fx, fy, fw, fh, 10.0, 1.0, p.outline_variant) };
            let outline = if d.error.is_some() { p.error } else { p.primary };
            c.rounded_rect_outline(fx, fy, fw, fh, 10.0, 2.0, outline);
            let n = d.password.chars().count();
            let max_dots = ((fw - 32.0) / 15.0) as usize;
            for i in 0..n.min(max_dots) {
                c.circle(fx + 20.0 + i as f32 * 15.0, fy + fh / 2.0, 4.2, p.on_surface);
            }
            if !d.busy {
                let cx = fx + 14.0 + n.min(max_dots) as f32 * 15.0;
                c.rounded_rect(cx, fy + 11.0, 2.0, fh - 22.0, 1.0, p.primary);
            }
            if let Some(e) = &d.error {
                c.text(&fonts, e, fx, fy + fh + 18.0, 13.0, Weight::Medium, Align::Start, p.error);
            } else if d.busy {
                c.text(&fonts, "Checking…", fx, fy + fh + 18.0, 13.0, Weight::Medium, Align::Start, p.on_surface_variant);
            }

        }
        if part == AuthPart::Buttons {
            for (hit, bx, by, bw, bh) in buttons(x, y) {
                let hovered = hover == Some(hit);
                let (bg, fg, label) = match hit {
                    AuthHit::Confirm => (p.accent_fill().0, p.accent_fill().1, "Authenticate"),
                    _ => (p.surface_container_highest, p.on_surface, "Cancel"),
                };
                let bg = if hovered { bg.layer(fg, 0.1) } else { bg };
                c.rounded_rect(bx, by, bw, bh, bh / 2.0, bg);
                c.text(&fonts, label, bx + bw / 2.0, by + bh / 2.0, 14.0, Weight::Medium, Align::Center, fg);
            }
        }
        c
    }
}

/// Splits `text` into a first line that fits `max` and the rest.
fn split_line(fonts: &super::canvas::Fonts, text: &str, max: f32) -> (String, String) {
    if Canvas::text_width(fonts, text, 14.0, Weight::Regular) <= max {
        return (text.to_string(), String::new());
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut first = String::new();
    for (i, word) in words.iter().enumerate() {
        let candidate = if first.is_empty() { word.to_string() } else { format!("{first} {word}") };
        if Canvas::text_width(fonts, &candidate, 14.0, Weight::Regular) > max && !first.is_empty() {
            return (first, words[i..].join(" "));
        }
        first = candidate;
    }
    (first, String::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_dialog_raster_is_card_sized_at_4k() {
        let config = crate::config::Config::default();
        let seed = Color::from_u8(0, 120, 215);
        let theme = crate::theme::Theme { palette: crate::theme::Palette::windows(seed, true),
            seed, dark: true, radius: 12.0, wallpaper: None };
        let mut ui = Ui::new(&config, &theme);
        let (reply, _answer) = async_channel::bounded(1);
        let mut d = AuthDialog::new(AuthRequest { cookie: String::new(), action_id: "test".into(),
            user: "Test user".into(), message: "Authentication is required to install software".into(), reply });
        d.password = "test".into();
        let canvas = ui.draw_auth(&d, 2.0, None, AuthPart::Field);
        assert_eq!(canvas.physical_size(), (784, 160));
        assert!(canvas.pixmap.width() * canvas.pixmap.height() < 3840 * 2160 / 10);
        if let Some(directory) = std::env::var_os("LUMEN_PROMPT_REVIEW_DIR") {
            std::fs::create_dir_all(&directory).unwrap();
            let mut image = ui.draw_auth(&d, 2.0, None, AuthPart::Card).pixmap;
            for part in [AuthPart::Field, AuthPart::Buttons] {
                let rect = part.rect();
                let c = ui.draw_auth(&d, 2.0, None, part);
                image.draw_pixmap((rect.loc.x + 32) * 2, (rect.loc.y + 32) * 2, c.pixmap.as_ref(), &Default::default(), Default::default(), None);
            }
            image.save_png(std::path::Path::new(&directory).join("polkit-card.png")).unwrap();
            let start = Instant::now();
            for _ in 0..100 { let _ = ui.draw_auth(&d, 2.0, None, AuthPart::Field); }
            println!("4K polkit password raster average: {:?}", start.elapsed() / 100);
        }
    }
}
