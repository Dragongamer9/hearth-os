//! A Windows 10 style start menu: a rail, an alphabetical app list and pinned tiles.

use std::time::Duration;

use smithay::{
    backend::renderer::gles::GlesRenderer,
    input::keyboard::{Keysym, ModifiersState},
    utils::{Logical, Point, Rectangle},
};

use super::{
    BAR_HEIGHT, Hit, Layer, Ui, apps,
    canvas::{Align, Canvas, Symbol, Weight},
    hash_of, rk,
};
use crate::render::LumenElement;

const MENU_W: f32 = 700.0;
const MENU_H: f32 = 640.0;
const RAIL_W: f32 = 48.0;
const LIST_W: f32 = 290.0;
const ROW_H: f32 = 40.0;
const HEADER_H: f32 = 36.0;
const TILE: f32 = 102.0;
const TILE_GAP: f32 = 8.0;
const TILE_R: f32 = 12.0;
/// Windows 10's start menu: a short rise out of the taskbar with a fade.
const ANIM: Duration = Duration::from_millis(250);
const ANIM_OUT: Duration = Duration::from_millis(150);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RailItem {
    Files,
    Settings,
    Power,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Row {
    Header(char),
    App(usize),
}

#[derive(Default)]
pub struct Launcher {
    open: bool,
    anim: super::Tween,
    pub query: String,
    /// Index into `apps` of the keyboard-selected app.
    pub selected: Option<usize>,
    scroll: f32,
    rows: Vec<Row>,
}

pub enum LauncherAction {
    None,
    Launch(apps::App),
    Close,
}

impl Launcher {
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn visible(&self) -> bool {
        self.open || self.anim.value() > 0.001
    }

    pub fn animating(&self) -> bool {
        self.anim.animating()
    }

    /// 0 hidden … 1 fully open; reverses smoothly if toggled mid-way.
    pub fn progress(&self) -> f64 {
        self.anim.value()
    }

    pub fn open(&mut self, apps: &[apps::App]) {
        if self.open {
            return;
        }
        self.open = true;
        self.anim.retarget(1.0, ANIM, super::Curve::FLUENT_DECELERATE);
        self.query.clear();
        self.refresh(apps);
    }

    pub fn close(&mut self) {
        if self.open {
            self.open = false;
            self.anim.retarget(0.0, ANIM_OUT, super::Curve::FLUENT_ACCELERATE);
        }
    }

    fn refresh(&mut self, apps: &[apps::App]) {
        self.scroll = 0.0;
        self.rows.clear();
        if self.query.is_empty() {
            let mut last: Option<char> = None;
            for (i, app) in apps.iter().enumerate() {
                let first = app.name.chars().next().map(|c| c.to_ascii_uppercase()).unwrap_or('#');
                let letter = if first.is_ascii_alphabetic() { first } else { '#' };
                if last != Some(letter) {
                    self.rows.push(Row::Header(letter));
                    last = Some(letter);
                }
                self.rows.push(Row::App(i));
            }
            self.selected = None;
        } else {
            let mut scored: Vec<(u32, usize)> = apps
                .iter()
                .enumerate()
                .filter_map(|(i, a)| apps::match_score(a, &self.query).map(|s| (s, i)))
                .collect();
            scored.sort_by(|a, b| b.0.cmp(&a.0));
            self.rows = scored.into_iter().map(|(_, i)| Row::App(i)).collect();
            // Typing selects the best match so Enter launches it, like Windows.
            let first = self.app_rows().next();
            self.selected = first;
        }
    }

    pub fn sync_apps(&mut self, apps: &[apps::App]) {
        if self.open {
            self.refresh(apps);
        }
    }

    fn app_rows(&self) -> impl Iterator<Item = usize> + '_ {
        self.rows.iter().filter_map(|r| match r {
            Row::App(i) => Some(*i),
            _ => None,
        })
    }

    fn content_height(&self) -> f32 {
        self.rows
            .iter()
            .map(|r| if matches!(r, Row::Header(_)) { HEADER_H } else { ROW_H })
            .sum()
    }

    pub fn scroll(&mut self, rows: i32, view_h: f32) {
        let max = (self.content_height() - view_h).max(0.0);
        self.scroll = (self.scroll + rows as f32 * ROW_H * 2.0).clamp(0.0, max);
    }

    fn move_selection(&mut self, delta: i32) {
        let list: Vec<usize> = self.app_rows().collect();
        if list.is_empty() {
            return;
        }
        let pos = self
            .selected
            .and_then(|s| list.iter().position(|&i| i == s))
            .map(|p| p as i32 + delta)
            .unwrap_or(0)
            .clamp(0, list.len() as i32 - 1);
        self.selected = Some(list[pos as usize]);
        // Keep the selection on screen.
        let mut y = 0.0;
        for r in &self.rows {
            if *r == Row::App(list[pos as usize]) {
                break;
            }
            y += if matches!(r, Row::Header(_)) { HEADER_H } else { ROW_H };
        }
        let view = MENU_H - 32.0;
        if y < self.scroll {
            self.scroll = y;
        } else if y + ROW_H > self.scroll + view {
            self.scroll = y + ROW_H - view;
        }
    }

    pub fn key(&mut self, apps: &[apps::App], sym: Keysym, mods: &ModifiersState, utf8: Option<String>) -> LauncherAction {
        match sym {
            Keysym::Escape => return LauncherAction::Close,
            Keysym::Return | Keysym::KP_Enter => {
                let target = self.selected.or_else(|| self.app_rows().next());
                return match target {
                    Some(i) if !self.query.is_empty() || self.selected.is_some() => LauncherAction::Launch(apps[i].clone()),
                    _ => LauncherAction::None,
                };
            }
            Keysym::BackSpace => {
                if mods.ctrl {
                    self.query.clear();
                } else {
                    self.query.pop();
                }
                self.refresh(apps);
            }
            Keysym::Down | Keysym::Tab => self.move_selection(1),
            Keysym::Up | Keysym::ISO_Left_Tab => self.move_selection(-1),
            _ => {
                if let Some(text) = utf8.filter(|t| !t.is_empty() && t.chars().all(|c| !c.is_control()))
                    && !mods.ctrl
                    && !mods.logo
                {
                    self.query.push_str(&text);
                    self.refresh(apps);
                }
            }
        }
        LauncherAction::None
    }
}

/// The start menu's rect relative to the output: flush with the taskbar, left edge.
pub fn card_rect(output: Rectangle<i32, Logical>) -> Rectangle<i32, Logical> {
    let avail_h = output.size.h - BAR_HEIGHT;
    let h = (MENU_H as i32).min(avail_h - 24);
    let w = (MENU_W as i32).min(output.size.w);
    Rectangle::new((0, avail_h - h).into(), (w, h).into())
}

impl Ui {
    pub fn open_launcher(&mut self) {
        self.power_menu = None;
        self.launcher.open(&self.apps);
        self.mark_dirty();
    }

    /// Apps shown as tiles: configured favourites, or a sensible default set.
    pub fn pinned_apps(&self) -> Vec<usize> {
        let wanted: Vec<String> = if self.pinned.is_empty() {
            // Lumen's own apps first, then the usual suspects if installed.
            [
                "lumen-files", "lumen-terminal", "lumen-settings", "firefox", "chrome", "chromium",
                "steam", "lumen-viewer", "lumen-videos", "lumen-calculator", "lumen-archives",
                "discord", "vesktop", "spotify",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect()
        } else {
            self.pinned.iter().map(|s| s.to_lowercase()).collect()
        };
        let mut out = Vec::new();
        for w in &wanted {
            if let Some(i) = self.apps.iter().position(|a| a.id.to_lowercase() == *w).or_else(|| self.apps.iter().position(|a| {
                let id = a.id.to_lowercase();
                id == *w || id.ends_with(&format!(".{w}")) || id.contains(w.as_str())
            })) && !out.contains(&i)
            {
                out.push(i);
            }
            if out.len() >= 9 {
                break;
            }
        }
        out
    }

    fn tile_rects(&self, card: Rectangle<i32, Logical>) -> Vec<(Rectangle<i32, Logical>, usize)> {
        let x0 = RAIL_W + LIST_W + 16.0;
        let y0 = 52.0;
        let cols = (((card.size.w as f32 - x0 - 16.0) + TILE_GAP) / (TILE + TILE_GAP)).floor().max(1.0) as usize;
        self.pinned_apps()
            .into_iter()
            .enumerate()
            .map(|(n, app)| {
                let x = x0 + (n % cols) as f32 * (TILE + TILE_GAP);
                let y = y0 + (n / cols) as f32 * (TILE + TILE_GAP);
                (Rectangle::new((x as i32, y as i32).into(), (TILE as i32, TILE as i32).into()), app)
            })
            .filter(|(r, _)| (r.loc.y + r.size.h) as f32 <= card.size.h as f32 - 8.0)
            .collect()
    }

    pub fn launcher_hit(&self, output: Rectangle<i32, Logical>, pos: Point<f64, Logical>) -> Hit {
        let card = card_rect(output);
        let local = pos - (output.loc + card.loc).to_f64();
        if local.x < 0.0 || local.y < 0.0 || local.x >= card.size.w as f64 || local.y >= card.size.h as f64 {
            return Hit::LauncherBackdrop;
        }
        let (lx, ly) = (local.x as f32, local.y as f32);
        if lx < RAIL_W {
            let h = card.size.h as f32;
            let item = if ly > h - 48.0 {
                Some(RailItem::Power)
            } else if ly > h - 96.0 {
                Some(RailItem::Settings)
            } else if ly > h - 144.0 {
                Some(RailItem::Files)
            } else {
                None
            };
            return item.map(Hit::Rail).unwrap_or(Hit::LauncherSearch);
        }
        if lx < RAIL_W + LIST_W {
            let mut y = 16.0 - self.launcher.scroll;
            for row in &self.launcher.rows {
                let rh = if matches!(row, Row::Header(_)) { HEADER_H } else { ROW_H };
                if ly >= y && ly < y + rh {
                    if let Row::App(i) = row {
                        return Hit::LauncherApp(*i);
                    }
                    break;
                }
                y += rh;
            }
            return Hit::LauncherSearch;
        }
        let p: Point<i32, Logical> = (lx as i32, ly as i32).into();
        for (r, app) in self.tile_rects(card) {
            if r.contains(p) {
                return Hit::LauncherTile(app);
            }
        }
        Hit::LauncherSearch
    }

    pub fn launcher_elements(
        &mut self,
        renderer: &mut GlesRenderer,
        output_name: &str,
        output: Rectangle<i32, Logical>,
        scale: f64,
        out: &mut Vec<LumenElement>,
    ) {
        if !self.launcher.visible() {
            return;
        }
        let progress = self.launcher.progress();
        let card = card_rect(output);
        let key = hash_of(&(
            &self.launcher.query,
            self.launcher.selected,
            (self.launcher.scroll * 10.0) as i32,
            self.launcher.rows.len(),
            format!("{:?}", self.hover),
            rk(card),
            (scale * 1000.0) as i64,
        ));
        let cache_key = format!("{output_name}/launcher");
        let stale = self
            .overlays
            .get(&cache_key)
            .and_then(|v| v.first())
            .is_none_or(|l| l.key != key);
        if stale {
            let t = std::time::Instant::now();
            let canvas = self.draw_start(card, scale as f32);
            tracing::debug!(elapsed = ?t.elapsed(), "drew start menu");
            self.overlays
                .insert(cache_key.clone(), vec![Layer::from_canvas(&canvas, card, key)]);
        }
        // Fades in where it opens, with no motion.
        let offset: Point<f64, Logical> = (0.0, 0.0).into();
        let alpha = progress.clamp(0.0, 1.0) as f32;
        if let Some(layer) = self.overlays.get(&cache_key).and_then(|v| v.first())
            && let Some(e) = layer.element(renderer, output.loc, scale, alpha, offset)
        {
            out.push(e);
        }
    }

    /// Development: time repeated start-menu draws with warm caches.
    pub fn bench(&mut self, output: Rectangle<i32, Logical>, scale: f64) {
        let card = card_rect(output);
        self.launcher.open(&self.apps);
        for i in 0..4 {
            let t = std::time::Instant::now();
            let _ = self.draw_start(card, scale as f32);
            tracing::info!(run = i, elapsed = ?t.elapsed(), "bench start menu");
        }
        self.launcher.close();
    }

    fn draw_start(&mut self, card: Rectangle<i32, Logical>, scale: f32) -> Canvas {
        let p = self.palette.clone();
        let fonts = self.fonts.clone();
        let (w, h) = (card.size.w as f32, card.size.h as f32);
        let mut c = Canvas::new(w, h, scale);
        { c.rounded_rect(0.0, 0.0, w, h, 0.0, p.surface_container); c.rounded_rect_outline(0.0, 0.0, w, h, 0.0, 1.0, p.outline_variant) };
        c.rounded_rect(0.0, 0.0, RAIL_W, h, 0.0, p.surface_container_low);
        c.rounded_rect(0.0 + RAIL_W - 1.0, 0.0, 1.0, h, 0.0, p.outline_variant);
        let hover = self.hover.clone();

        // Rail.
        for (i, (item, sym)) in [
            (RailItem::Power, Symbol::Power),
            (RailItem::Settings, Symbol::Settings),
            (RailItem::Files, Symbol::Folder),
        ]
        .into_iter()
        .enumerate()
        {
            let y = h - 48.0 * (i as f32 + 1.0);
            let hovered = hover == Some(Hit::Rail(item));
            if hovered {
                c.rounded_rect(4.0, y + 4.0, RAIL_W - 8.0, 40.0, 10.0, p.secondary_container.with_alpha(0.3));
            }
            c.symbol(sym, RAIL_W / 2.0, y + 24.0, 18.0, if hovered { p.on_surface } else { p.on_surface_variant });
        }
        c.circle(RAIL_W / 2.0, 30.0, 14.0, p.primary_container);
        let user = std::env::var("USER").unwrap_or_default();
        let initial: String = user.chars().next().unwrap_or('?').to_uppercase().collect();
        c.text(&fonts, &initial, RAIL_W / 2.0, 30.0, 13.0, Weight::Medium, Align::Center, p.on_primary_container);

        // App list.
        let lx = RAIL_W;
        let icon_px = (24.0 * scale).round() as u32;
        let mut y = 16.0 - self.launcher.scroll;
        let rows = self.launcher.rows.clone();
        if rows.is_empty() {
            c.text(&fonts, "No results", lx + LIST_W / 2.0, 80.0, 14.0, Weight::Regular, Align::Center, p.on_surface_variant);
        }
        for row in rows {
            let rh = if matches!(row, Row::Header(_)) { HEADER_H } else { ROW_H };
            if y + rh < 0.0 {
                y += rh;
                continue;
            }
            if y > h {
                break;
            }
            match row {
                Row::Header(letter) => {
                    c.text(&fonts, &letter.to_string(), lx + 18.0, y + rh / 2.0, 14.0, Weight::Medium, Align::Start, p.primary);
                }
                Row::App(i) => {
                    let selected = self.launcher.selected == Some(i);
                    if selected {
                        c.rounded_rect(lx + 4.0, y, LIST_W - 8.0, rh, 4.0, p.secondary_container);
                    } else if hover == Some(Hit::LauncherApp(i)) {
                        c.rounded_rect(lx + 4.0, y, LIST_W - 8.0, rh, 4.0, p.secondary_container.with_alpha(0.3));
                    }
                    let app = self.apps[i].clone();
                    let icon = app
                        .icon
                        .as_deref()
                        .and_then(|n| self.icons.get(n, icon_px).cloned())
                        .or_else(|| self.icons.get("application-x-executable", icon_px).cloned());
                    let cy = y + rh / 2.0;
                    match icon {
                        Some(icon) => c.image(&icon, lx + 14.0, cy - 12.0, 24.0, 24.0, 1.0),
                        None => c.rounded_rect(lx + 14.0, cy - 12.0, 24.0, 24.0, 6.0, p.tertiary_container),
                    }
                    let fg = if selected { p.on_secondary_container } else { p.on_surface };
                    let name = Canvas::ellipsize(&fonts, &app.name, 14.0, Weight::Regular, LIST_W - 64.0);
                    c.text(&fonts, &name, lx + 50.0, cy, 14.0, Weight::Regular, Align::Start, fg);
                }
            }
            y += rh;
        }
        // Fade the list under the top edge.
        c.rounded_rect(lx, 0.0, LIST_W, 12.0, 0.0, p.surface_container);

        // Pinned tiles.
        let tx = RAIL_W + LIST_W + 16.0;
        c.text(&fonts, "Pinned", tx, 30.0, 13.0, Weight::Medium, Align::Start, p.on_surface_variant);
        let tile_icon = (40.0 * scale).round() as u32;
        for (r, app_idx) in self.tile_rects(card) {
            let (x, y) = (r.loc.x as f32, r.loc.y as f32);
            let hovered = hover == Some(Hit::LauncherTile(app_idx));
            // Tonal tiles: a quiet surface that lifts and picks up the accent on hover.
            let bg = if hovered {
                p.surface_container_highest.layer(p.primary, 0.08)
            } else {
                p.surface_container_high
            };
            c.rounded_rect(x, y, TILE, TILE, TILE_R, bg);
            if hovered {
                c.rounded_rect_outline(x, y, TILE, TILE, TILE_R, 1.0, p.primary.with_alpha(0.5));
            }
            let app = self.apps[app_idx].clone();
            let icon = app
                .icon
                .as_deref()
                .and_then(|n| self.icons.get(n, tile_icon).cloned())
                .or_else(|| self.icons.get("application-x-executable", tile_icon).cloned());
            match icon {
                Some(icon) => c.image(&icon, x + (TILE - 40.0) / 2.0, y + 18.0, 40.0, 40.0, 1.0),
                None => c.rounded_rect(x + (TILE - 40.0) / 2.0, y + 18.0, 40.0, 40.0, 10.0, p.tertiary_container),
            }
            let label = Canvas::ellipsize(&fonts, &app.name, 12.0, Weight::Regular, TILE - 14.0);
            let fg = if hovered { p.on_surface } else { p.on_surface_variant };
            c.text(&fonts, &label, x + TILE / 2.0, y + TILE - 22.0, 12.0, Weight::Regular, Align::Center, fg);
        }
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_and_pinned_tile_have_independent_mouse_hover() {
        let config = crate::config::Config::default();
        let seed = crate::theme::Color::from_u8(0, 120, 215);
        let theme = crate::theme::Theme { palette: crate::theme::Palette::windows(seed, false),
            seed, dark: false, radius: 12.0, wallpaper: None };
        let mut ui = Ui::new(&config, &theme);
        ui.apps.truncate(1);
        ui.pinned = vec![ui.apps[0].id.clone()];
        ui.launcher.open(&ui.apps);
        let output = Rectangle::from_size((1920, 1080).into());
        let card = card_rect(output);
        let row = card.loc.to_f64() + Point::from(((RAIL_W + 30.0) as f64, (16.0 + HEADER_H + ROW_H / 2.0) as f64));
        let (tile, app) = ui.tile_rects(card)[0];
        let pinned = (card.loc + tile.loc).to_f64() + Point::from((TILE as f64 / 2.0, TILE as f64 / 2.0));
        assert_eq!(ui.launcher_hit(output, row), Hit::LauncherApp(app));
        assert_eq!(ui.launcher_hit(output, pinned), Hit::LauncherTile(app));
        assert_ne!(ui.launcher_hit(output, row), ui.launcher_hit(output, pinned));
    }
}
