//! Lumen Archives.
//!
//! `lumen-archives FILE`                    browse and extract
//! `lumen-archives --extract-here FILE...`  extract next to each archive
//! `lumen-archives --compress OUT INPUT...` create OUT (type from its extension)

mod formats;

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

use lumen_app::{Align, App, AppPalette, BTN_LEFT, Canvas, Color, Ctx, Fonts, KeyEvent, Keysym, Pointer, Symbol, Weight};

use crate::formats::{Format, Item, Progress};

const TOOLBAR_H: f32 = 56.0;
const STATUS_H: f32 = 56.0;
const ROW_H: f32 = 38.0;

enum Job {
    Idle,
    Running { label: String, progress: Progress },
    Done { message: String, open: Option<PathBuf> },
    Failed(String),
}

#[derive(Clone, Copy, PartialEq)]
enum Hit {
    Up,
    Extract,
    OpenFolder,
    Cancel,
    Row(usize),
}

struct Archives {
    palette: AppPalette,
    fonts: Arc<Fonts>,
    /// Browsing: the archive and its items.
    archive: Option<PathBuf>,
    format: Option<Format>,
    items: Vec<Item>,
    cwd: String,
    rows: Vec<usize>,
    selected: BTreeSet<usize>,
    scroll: f32,
    hover: Option<Hit>,
    last_click: Option<(usize, Instant)>,
    job: Job,
    /// Run this job at start and close when done (command-line modes).
    batch: Option<Batch>,
    error: Option<String>,
}

enum Batch {
    ExtractHere(Vec<PathBuf>),
    Compress(PathBuf, Vec<PathBuf>),
}

fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 { format!("{bytes} B") } else { format!("{v:.1} {}", UNITS[u]) }
}

fn sibling(name: &str) -> String {
    std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|d| d.join(name)))
        .filter(|p| p.is_file())
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| name.to_string())
}

fn spawn(cmd: &str) {
    use std::os::unix::process::CommandExt;
    let _ = std::process::Command::new("/bin/sh").arg("-c").arg(cmd).process_group(0).spawn();
}

fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

impl Archives {
    fn refresh_rows(&mut self) {
        let prefix = if self.cwd.is_empty() { String::new() } else { format!("{}/", self.cwd) };
        let mut rows: Vec<usize> = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, i)| i.path.starts_with(&prefix) && !i.path[prefix.len()..].is_empty() && !i.path[prefix.len()..].contains('/'))
            .map(|(n, _)| n)
            .collect();
        rows.sort_by(|&a, &b| {
            let (a, b) = (&self.items[a], &self.items[b]);
            b.is_dir.cmp(&a.is_dir).then_with(|| a.path.to_lowercase().cmp(&b.path.to_lowercase()))
        });
        self.rows = rows;
        self.selected.clear();
        self.scroll = 0.0;
    }

    fn open(&mut self, path: PathBuf, ctx: &mut Ctx<Self>) {
        match formats::list(&path) {
            Ok((format, items)) => {
                self.format = Some(format);
                self.items = items;
                self.cwd.clear();
                ctx.set_title(format!("{} — Archives", path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
                self.archive = Some(path);
                self.refresh_rows();
            }
            Err(e) => self.error = Some(format!("Couldn't open {}: {e}", path.display())),
        }
    }

    fn name_of(&self, i: usize) -> &str {
        let p = &self.items[i].path;
        p.rsplit('/').next().unwrap_or(p)
    }

    fn run_job(&mut self, ctx: &mut Ctx<Self>, label: String, work: impl FnOnce(&Progress) -> Result<(String, Option<PathBuf>), String> + Send + 'static) {
        let progress = Progress::default();
        self.job = Job::Running {
            label,
            progress: progress.clone(),
        };
        let sender = ctx.sender();
        let p2 = progress.clone();
        std::thread::spawn(move || {
            let result = work(&p2);
            let _ = sender.send(Box::new(move |a: &mut Archives, ctx: &mut Ctx<Archives>| {
                a.job = match result {
                    Ok((message, open)) => Job::Done { message, open },
                    Err(e) => Job::Failed(e),
                };
                if a.batch.is_some() && matches!(a.job, Job::Done { .. }) {
                    // Command-line jobs close themselves shortly after finishing.
                    ctx.after(Duration::from_millis(900), |_: &mut Archives, ctx| ctx.close());
                }
                ctx.redraw();
            }));
        });
        // Animate the progress bar.
        fn tick(a: &mut Archives, ctx: &mut Ctx<Archives>) {
            if matches!(a.job, Job::Running { .. }) {
                ctx.redraw();
                ctx.after(Duration::from_millis(100), tick);
            }
        }
        ctx.after(Duration::from_millis(100), tick);
        ctx.redraw();
    }

    fn extract(&mut self, ctx: &mut Ctx<Self>, selected_only: bool) {
        let Some(archive) = self.archive.clone() else { return };
        let only = if selected_only && !self.selected.is_empty() {
            Some(self.selected.iter().map(|&r| self.items[self.rows[r]].path.clone()).collect::<Vec<_>>())
        } else {
            None
        };
        let dest = formats::default_destination(&archive, &self.items);
        let label = format!("Extracting to {}", dest.display());
        self.run_job(ctx, label, move |p| {
            formats::extract(&archive, &dest, only, p).map_err(|e| e.to_string())?;
            Ok((format!("Extracted to {}", dest.display()), Some(dest)))
        });
    }

    fn layout_rows(&self, _w: f32, h: f32) -> Vec<(f32, usize)> {
        let top = TOOLBAR_H + 8.0;
        let bottom = h - STATUS_H;
        self.rows
            .iter()
            .enumerate()
            .map(|(n, _)| (top + n as f32 * ROW_H - self.scroll, n))
            .filter(|(y, _)| *y + ROW_H > top && *y < bottom)
            .collect()
    }

    fn hit(&self, x: f32, y: f32, w: f32, h: f32) -> Option<Hit> {
        if y < TOOLBAR_H {
            if x < 56.0 {
                return Some(Hit::Up);
            }
            if x > w - 196.0 && x < w - 16.0 && (10.0..46.0).contains(&y) {
                return Some(Hit::Extract);
            }
            return None;
        }
        if y > h - STATUS_H {
            match &self.job {
                Job::Done { open: Some(_), .. } if x > w - 156.0 => return Some(Hit::OpenFolder),
                Job::Running { .. } if x > w - 120.0 => return Some(Hit::Cancel),
                _ => return None,
            }
        }
        self.layout_rows(w, h)
            .into_iter()
            .find(|(ry, _)| y >= *ry && y < ry + ROW_H)
            .map(|(_, n)| Hit::Row(n))
    }
}

impl App for Archives {
    fn palette_changed(&mut self, palette: AppPalette) {
        self.palette = palette;
    }

    fn app_id(&self) -> &'static str {
        "lumen-archives"
    }

    fn title(&self) -> String {
        "Archives".into()
    }

    fn initial_size(&self) -> (u32, u32) {
        if self.batch.is_some() { (520, 180) } else { (820, 600) }
    }

    fn min_size(&self) -> (u32, u32) {
        if self.batch.is_some() { (420, 160) } else { (480, 320) }
    }

    fn started(&mut self, ctx: &mut Ctx<Self>) {
        match self.batch.take() {
            Some(Batch::ExtractHere(files)) => {
                self.batch = Some(Batch::ExtractHere(Vec::new()));
                let label = if files.len() == 1 {
                    format!("Extracting {}", files[0].file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
                } else {
                    format!("Extracting {} archives", files.len())
                };
                self.run_job(ctx, label, move |p| {
                    let mut last = None;
                    for f in &files {
                        let (_, items) = formats::list(f).map_err(|e| format!("{}: {e}", f.display()))?;
                        let dest = formats::default_destination(f, &items);
                        formats::extract(f, &dest, None, p).map_err(|e| format!("{}: {e}", f.display()))?;
                        last = Some(dest);
                    }
                    Ok(("Done".into(), last))
                });
            }
            Some(Batch::Compress(out, inputs)) => {
                self.batch = Some(Batch::Compress(PathBuf::new(), Vec::new()));
                let label = format!("Creating {}", out.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
                self.run_job(ctx, label, move |p| {
                    formats::create(&out, &inputs, p).map_err(|e| e.to_string())?;
                    Ok((format!("Created {}", out.display()), out.parent().map(Path::to_path_buf)))
                });
            }
            None => {
                if let Some(path) = self.archive.take() {
                    self.open(path, ctx);
                }
            }
        }
    }

    fn draw(&mut self, c: &mut Canvas, ctx: &Ctx<Self>) {
        let p = &self.palette;
        let f = &self.fonts;
        let (w, h) = (ctx.width, ctx.height);
        c.rounded_rect(0.0, 0.0, w, h, 0.0, p.surface);

        if self.batch.is_some() {
            // Compact progress window for command-line jobs.
            let (label, frac, sub) = match &self.job {
                Job::Running { label, progress } => (label.clone(), progress.fraction(), format!("{:.0}%", progress.fraction() * 100.0)),
                Job::Done { message, .. } => (message.clone(), 1.0, "Done".into()),
                Job::Failed(e) => ("Something went wrong".into(), 0.0, e.clone()),
                Job::Idle => ("Starting…".into(), 0.0, String::new()),
            };
            let label = Canvas::ellipsize(f, &label, 15.0, Weight::Medium, w - 48.0);
            c.text(f, &label, 24.0, 44.0, 15.0, Weight::Medium, Align::Start, p.on_surface);
            c.rounded_rect(24.0, 76.0, w - 48.0, 8.0, 4.0, p.secondary_container);
            c.rounded_rect(24.0, 76.0, (w - 48.0) * frac, 8.0, 4.0, p.primary);
            let sub = Canvas::ellipsize(f, &sub, 13.0, Weight::Regular, w - 48.0);
            c.text(f, &sub, 24.0, 110.0, 13.0, Weight::Regular, Align::Start, p.on_surface_variant);
            return;
        }

        if let Some(e) = &self.error {
            c.text(f, e, w / 2.0, h / 2.0, 14.0, Weight::Regular, Align::Center, p.on_surface);
            return;
        }

        // Rows.
        for (y, n) in self.layout_rows(w, h) {
            let i = self.rows[n];
            let item = &self.items[i];
            if self.selected.contains(&n) {
                c.rounded_rect(8.0, y, w - 16.0, ROW_H - 2.0, 8.0, p.secondary_container);
            } else if self.hover == Some(Hit::Row(n)) {
                c.rounded_rect(8.0, y, w - 16.0, ROW_H - 2.0, 8.0, p.secondary_container.with_alpha(0.3));
            }
            let cy = y + ROW_H / 2.0 - 1.0;
            if item.is_dir {
                c.rounded_rect(22.0, cy - 8.0, 9.0, 4.0, 1.5, p.primary.layer(p.surface, 0.35));
                c.rounded_rect(22.0, cy - 6.0, 22.0, 15.0, 2.5, p.primary);
            } else {
                c.rounded_rect(25.0, cy - 10.0, 16.0, 20.0, 2.0, Color::rgba(0.93, 0.93, 0.95, 1.0));
                c.rounded_rect(23.0, cy + 1.0, 20.0, 6.0, 1.5, p.tertiary_container);
            }
            let fg = if self.selected.contains(&n) { p.on_secondary_container } else { p.on_surface };
            let name = Canvas::ellipsize(f, self.name_of(i), 13.0, Weight::Regular, w - 200.0);
            c.text(f, &name, 58.0, cy, 13.0, Weight::Regular, Align::Start, fg);
            if !item.is_dir {
                c.text(f, &human_size(item.size), w - 28.0, cy, 12.5, Weight::Regular, Align::End, p.on_surface_variant);
            }
        }

        // Toolbar.
        c.rounded_rect(0.0, 0.0, w, TOOLBAR_H, 0.0, p.surface_container);
        c.rounded_rect(0.0, 0.0 + TOOLBAR_H - 1.0, w, 1.0, 0.0, p.outline_variant);
        let up_enabled = !self.cwd.is_empty();
        if up_enabled && self.hover == Some(Hit::Up) {
            c.circle(30.0, TOOLBAR_H / 2.0, 18.0, p.secondary_container.with_alpha(0.3));
        }
        c.symbol(Symbol::ArrowUp, 30.0, TOOLBAR_H / 2.0, 20.0, if up_enabled { p.on_surface } else { p.on_surface.with_alpha(0.38) });
        let archive_name = self.archive.as_ref().and_then(|a| a.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let crumb = if self.cwd.is_empty() { archive_name } else { format!("{archive_name}  ›  {}", self.cwd.replace('/', "  ›  ")) };
        let crumb = Canvas::ellipsize(f, &crumb, 14.0, Weight::Medium, w - 300.0);
        c.text(f, &crumb, 60.0, TOOLBAR_H / 2.0, 14.0, Weight::Medium, Align::Start, p.on_surface);
        let label = if self.selected.is_empty() { "Extract all" } else { "Extract selected" };
        let (accent, on_accent) = p.accent_fill();
        let bg = if self.hover == Some(Hit::Extract) { accent.layer(on_accent, 0.1) } else { accent };
        c.rounded_rect(w - 196.0, 10.0, 180.0, 36.0, 18.0, bg);
        c.text(f, label, w - 106.0, 28.0, 13.5, Weight::Medium, Align::Center, on_accent);

        // Status / progress.
        let sy = h - STATUS_H;
        c.rounded_rect(0.0, sy, w, STATUS_H, 0.0, p.surface_container_low);
        c.rounded_rect(0.0, sy, w, 1.0, 0.0, p.outline_variant);
        match &self.job {
            Job::Running { label, progress } => {
                let l = Canvas::ellipsize(f, label, 12.5, Weight::Regular, w - 180.0);
                c.text(f, &l, 20.0, sy + 18.0, 12.5, Weight::Regular, Align::Start, p.on_surface);
                c.rounded_rect(20.0, sy + 34.0, w - 160.0, 6.0, 3.0, p.secondary_container);
                c.rounded_rect(20.0, sy + 34.0, (w - 160.0) * progress.fraction(), 6.0, 3.0, p.primary);
                let fg = if self.hover == Some(Hit::Cancel) { p.error } else { p.on_surface_variant };
                c.text(f, "Cancel", w - 24.0, sy + STATUS_H / 2.0, 13.0, Weight::Medium, Align::End, fg);
            }
            Job::Done { message, open } => {
                let m = Canvas::ellipsize(f, message, 13.0, Weight::Regular, w - 200.0);
                c.text(f, &m, 20.0, sy + STATUS_H / 2.0, 13.0, Weight::Regular, Align::Start, p.on_surface);
                if open.is_some() {
                    let bg = if self.hover == Some(Hit::OpenFolder) { p.secondary_container.layer(p.on_surface, 0.08) } else { p.secondary_container };
                    c.rounded_rect(w - 156.0, sy + 10.0, 140.0, 36.0, 18.0, bg);
                    c.text(f, "Open folder", w - 86.0, sy + STATUS_H / 2.0, 13.0, Weight::Medium, Align::Center, p.on_secondary_container);
                }
            }
            Job::Failed(e) => {
                let m = Canvas::ellipsize(f, e, 13.0, Weight::Regular, w - 40.0);
                c.text(f, &m, 20.0, sy + STATUS_H / 2.0, 13.0, Weight::Regular, Align::Start, p.error);
            }
            Job::Idle => {
                let total: u64 = self.items.iter().map(|i| i.size).sum();
                let files = self.items.iter().filter(|i| !i.is_dir).count();
                let s = format!(
                    "{}   ·   {files} file{}   ·   {}",
                    self.format.map(|f| f.label()).unwrap_or(""),
                    if files == 1 { "" } else { "s" },
                    human_size(total)
                );
                c.text(f, &s, 20.0, sy + STATUS_H / 2.0, 12.5, Weight::Regular, Align::Start, p.on_surface_variant);
            }
        }
    }

    fn key(&mut self, e: &KeyEvent, ctx: &mut Ctx<Self>) {
        match e.keysym {
            Keysym::BackSpace => {
                if let Some((parent, _)) = self.cwd.rsplit_once('/') {
                    self.cwd = parent.to_string();
                } else {
                    self.cwd.clear();
                }
                self.refresh_rows();
            }
            Keysym::a if ctx.modifiers.ctrl => self.selected = (0..self.rows.len()).collect(),
            Keysym::Return => {
                if let Some(&n) = self.selected.iter().next()
                    && self.items[self.rows[n]].is_dir
                {
                    self.cwd = self.items[self.rows[n]].path.clone();
                    self.refresh_rows();
                }
            }
            Keysym::Escape => ctx.close(),
            _ => {}
        }
        ctx.redraw();
    }

    fn pointer(&mut self, ev: Pointer, ctx: &mut Ctx<Self>) {
        let (w, h) = (ctx.width, ctx.height);
        match ev {
            Pointer::Motion { x, y } => {
                let hover = self.hit(x, y, w, h);
                if hover != self.hover {
                    self.hover = hover;
                    ctx.redraw();
                }
            }
            Pointer::Press { x, y, button: BTN_LEFT } => {
                match self.hit(x, y, w, h) {
                    Some(Hit::Up) => {
                        if let Some((parent, _)) = self.cwd.rsplit_once('/') {
                            self.cwd = parent.to_string();
                        } else {
                            self.cwd.clear();
                        }
                        self.refresh_rows();
                    }
                    Some(Hit::Extract) => {
                        let sel = !self.selected.is_empty();
                        self.extract(ctx, sel);
                    }
                    Some(Hit::OpenFolder) => {
                        if let Job::Done { open: Some(dir), .. } = &self.job {
                            spawn(&format!("{} {}", quote(&sibling("lumen-files")), quote(&dir.to_string_lossy())));
                        }
                    }
                    Some(Hit::Cancel) => {
                        if let Job::Running { progress, .. } = &self.job {
                            progress.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                        }
                    }
                    Some(Hit::Row(n)) => {
                        let now = Instant::now();
                        let double = self.last_click.is_some_and(|(m, t)| m == n && now.duration_since(t).as_millis() < 450);
                        self.last_click = Some((n, now));
                        if double && self.items[self.rows[n]].is_dir {
                            self.cwd = self.items[self.rows[n]].path.clone();
                            self.refresh_rows();
                        } else if ctx.modifiers.ctrl {
                            if !self.selected.remove(&n) {
                                self.selected.insert(n);
                            }
                        } else {
                            self.selected = [n].into();
                        }
                    }
                    None => {
                        if y > TOOLBAR_H && y < h - STATUS_H {
                            self.selected.clear();
                        }
                    }
                }
                ctx.redraw();
            }
            Pointer::Scroll { dy, discrete, .. } => {
                let d = if discrete != 0 { discrete as f32 * 48.0 } else { dy };
                let max = (self.rows.len() as f32 * ROW_H - (h - TOOLBAR_H - STATUS_H - 16.0)).max(0.0);
                self.scroll = (self.scroll + d).clamp(0.0, max);
                ctx.redraw();
            }
            _ => {}
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (archive, batch) = match args.first().map(String::as_str) {
        Some("--extract-here") => (None, Some(Batch::ExtractHere(args[1..].iter().map(PathBuf::from).collect()))),
        Some("--compress") if args.len() >= 3 => (
            None,
            Some(Batch::Compress(PathBuf::from(&args[1]), args[2..].iter().map(PathBuf::from).collect())),
        ),
        Some(path) => (Some(PathBuf::from(path.strip_prefix("file://").unwrap_or(path))), None),
        None => (None, None),
    };
    let error = (archive.is_none() && batch.is_none()).then(|| "Open an archive from Files".to_string());
    lumen_app::run(Archives {
        palette: AppPalette::load(),
        fonts: lumen_app::fonts(),
        archive,
        format: None,
        items: Vec::new(),
        cwd: String::new(),
        rows: Vec::new(),
        selected: BTreeSet::new(),
        scroll: 0.0,
        hover: None,
        last_click: None,
        job: Job::Idle,
        batch,
        error,
    });
}
