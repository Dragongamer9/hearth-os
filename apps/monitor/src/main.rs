//! Windows 10-style task manager, using Lumen's native application framework.
mod backend;
use backend::{Process, Sample, Sampler, Service};
use lumen_app::{
    Align, App, AppPalette, BTN_LEFT, Canvas, Color, Ctx, Fonts, KeyEvent, Keysym, Pointer, Weight,
};
use std::{
    collections::VecDeque,
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};

const TOP: f32 = 74.0;
const ROW: f32 = 28.0;
const FOOTER: f32 = 46.0;
type History = VecDeque<(Instant, [f64; 4])>;
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Processes,
    Performance,
    Details,
    Services,
}
impl Tab {
    const ALL: [Self; 4] = [
        Self::Processes,
        Self::Performance,
        Self::Details,
        Self::Services,
    ];
    fn name(self) -> &'static str {
        match self {
            Self::Processes => "Processes",
            Self::Performance => "Performance",
            Self::Details => "Details",
            Self::Services => "Services",
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Resource {
    Cpu,
    Memory,
    Disk,
    Network,
}
impl Resource {
    const ALL: [Self; 4] = [Self::Cpu, Self::Memory, Self::Disk, Self::Network];
    fn name(self) -> &'static str {
        match self {
            Self::Cpu => "CPU",
            Self::Memory => "Memory",
            Self::Disk => "Disk",
            Self::Network => "Network",
        }
    }
    fn color(self) -> Color {
        match self {
            Self::Cpu => rgb(0x0078d7),
            Self::Memory => rgb(0x8b4fba),
            Self::Disk => rgb(0x579b35),
            Self::Network => rgb(0xc77c11),
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sort {
    Name,
    Pid,
    Status,
    Cpu,
    Memory,
    Disk,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Tab(usize),
    Resource(usize),
    Column(usize),
    Row(usize),
    EndTask,
    ConfirmEnd,
    Cancel,
    Compact,
    Pause,
    Filter,
    Menu,
    Refresh,
    Exit,
}
enum Command {
    Refresh,
    Services,
    End(u32, u64),
}
struct Monitor {
    palette: AppPalette,
    fonts: Arc<Fonts>,
    sample: Sample,
    history: History,
    services: Vec<Service>,
    services_error: Option<String>,
    tab: Tab,
    resource: Resource,
    sort: Sort,
    descending: bool,
    rows: Vec<usize>,
    selected: Option<(u32, u64)>,
    offset: usize,
    hover: Option<Hit>,
    filter: String,
    filter_focus: bool,
    paused: bool,
    compact: bool,
    menu: bool,
    confirm: bool,
    message: Option<String>,
    worker: Option<mpsc::Sender<Command>>,
}
fn rgb(hex: u32) -> Color {
    Color::from_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}
fn bytes(value: f64) -> String {
    if value >= 1_073_741_824.0 {
        format!("{:.1} GB", value / 1_073_741_824.0)
    } else if value >= 1_048_576.0 {
        format!("{:.1} MB", value / 1_048_576.0)
    } else if value >= 1024.0 {
        format!("{:.1} KB", value / 1024.0)
    } else {
        format!("{:.0} B", value.max(0.0))
    }
}
fn state(state: char) -> &'static str {
    match state {
        'R' => "Running",
        'S' | 'I' => "Sleeping",
        'D' => "Disk wait",
        'T' | 't' => "Suspended",
        'Z' => "Zombie",
        _ => "Other",
    }
}
fn graph(
    c: &mut Canvas,
    history: &History,
    resource: Resource,
    rect: (f32, f32, f32, f32),
    maximum: f64,
    grid: bool,
) {
    let (x, y, w, h) = rect;
    let color = resource.color();
    c.rounded_rect(x, y, w, h, 0.0, color.with_alpha(0.045));
    if grid {
        for i in 1..10 {
            let gx = x + w * i as f32 / 10.0;
            c.line(gx, y, gx, y + h, 1.0, color.with_alpha(0.13));
        }
        for i in 1..5 {
            let gy = y + h * i as f32 / 5.0;
            c.line(x, gy, x + w, gy, 1.0, color.with_alpha(0.13));
        }
    }
    let index = resource as usize;
    let latest = history.back().map_or_else(Instant::now, |(t, _)| *t);
    let points: Vec<_> = history
        .iter()
        .map(|(time, values)| {
            let px =
                x + w * (1.0 - latest.duration_since(*time).as_secs_f32() / 60.0).clamp(0.0, 1.0);
            let py = y + h * (1.0 - (values[index] / maximum.max(1.0)).clamp(0.0, 1.0) as f32);
            (px, py)
        })
        .collect();
    if let (Some(first), Some(last)) = (points.first(), points.last()) {
        let mut area = tiny_skia::PathBuilder::new();
        area.move_to(first.0, y + h);
        for &(px, py) in &points {
            area.line_to(px, py);
        }
        area.line_to(last.0, y + h);
        area.close();
        if let Some(path) = area.finish() {
            c.fill_path(&path, color.with_alpha(0.14));
        }
        let mut line = tiny_skia::PathBuilder::new();
        line.move_to(first.0, first.1);
        for &(px, py) in points.iter().skip(1) {
            line.line_to(px, py);
        }
        if let Some(path) = line.finish() {
            c.stroke_path(&path, 1.5, color);
        }
    }
    c.rounded_rect_outline(x, y, w, h, 0.0, 1.0, color.with_alpha(0.65));
}
impl Monitor {
    fn text(
        &self,
        c: &mut Canvas,
        text: &str,
        x: f32,
        y: f32,
        size: f32,
        weight: Weight,
        align: Align,
        color: Color,
    ) {
        c.text(&self.fonts, text, x, y, size, weight, align, color);
    }
    fn fit(&self, text: &str, width: f32) -> String {
        Canvas::ellipsize(&self.fonts, text, 12.0, Weight::Regular, width.max(8.0))
    }
    fn visible(&self, h: f32) -> usize {
        ((h - self.table_top() - FOOTER) / ROW).max(1.0) as usize
    }
    fn table_top(&self) -> f32 {
        if self.compact {
            12.0
        } else if self.tab == Tab::Services {
            TOP + 34.0
        } else {
            TOP + 70.0
        }
    }
    fn rebuild(&mut self, h: f32) {
        let query = self.filter.to_lowercase();
        self.rows = self
            .sample
            .processes
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                query.is_empty()
                    || p.name.to_lowercase().contains(&query)
                    || p.pid.to_string().contains(&query)
                    || p.user.to_lowercase().contains(&query)
            })
            .map(|(i, _)| i)
            .collect();
        let sort = self.sort;
        self.rows.sort_by(|&a, &b| {
            let (a, b) = (&self.sample.processes[a], &self.sample.processes[b]);
            let order = match sort {
                Sort::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                Sort::Pid => a.pid.cmp(&b.pid),
                Sort::Status => a.state.cmp(&b.state),
                Sort::Cpu => a.cpu.total_cmp(&b.cpu),
                Sort::Memory => a.memory.cmp(&b.memory),
                Sort::Disk => a.disk.unwrap_or(0.0).total_cmp(&b.disk.unwrap_or(0.0)),
            };
            (if self.descending {
                order.reverse()
            } else {
                order
            })
            .then(a.pid.cmp(&b.pid))
        });
        if self.selected.is_some_and(|id| {
            !self
                .sample
                .processes
                .iter()
                .any(|p| (p.pid, p.started) == id)
        }) {
            self.selected = None;
            self.confirm = false;
        }
        self.offset = self
            .offset
            .min(self.row_count().saturating_sub(self.visible(h)));
    }
    fn row_count(&self) -> usize {
        if self.tab == Tab::Services {
            self.services.len()
        } else {
            self.rows.len()
        }
    }
    fn selected_process(&self) -> Option<&Process> {
        self.sample
            .processes
            .iter()
            .find(|p| Some((p.pid, p.started)) == self.selected)
    }
    fn request(&mut self, cmd: Command) {
        if let Some(tx) = &self.worker {
            if tx.send(cmd).is_err() {
                self.message = Some("The monitoring worker stopped. Reopen Task Manager.".into());
            }
        }
    }
    fn columns(w: f32) -> [f32; 6] {
        [
            0.0,
            (w - 450.0).max(190.0),
            w - 330.0,
            w - 230.0,
            w - 120.0,
            w,
        ]
    }
    fn controls(&self, w: f32, h: f32) -> Vec<(Hit, f32, f32, f32, f32)> {
        if self.confirm {
            let x = (w - 410.0) / 2.0;
            let y = (h - 184.0) / 2.0;
            return vec![
                (Hit::Cancel, x + 170.0, y + 126.0, 100.0, 32.0),
                (Hit::ConfirmEnd, x + 282.0, y + 126.0, 104.0, 32.0),
            ];
        }
        let mut hits = vec![(Hit::Compact, 12.0, h - 36.0, 130.0, 28.0)];
        if !self.compact {
            for (i, _) in Tab::ALL.iter().enumerate() {
                hits.push((Hit::Tab(i), 8.0 + i as f32 * 94.0, 36.0, 94.0, 34.0));
            }
            hits.extend([
                (Hit::Menu, 8.0, 4.0, 50.0, 28.0),
                (Hit::Pause, 66.0, 4.0, 120.0, 28.0),
            ]);
            if matches!(self.tab, Tab::Processes | Tab::Details) {
                hits.push((Hit::Filter, w - 228.0, 5.0, 216.0, 26.0));
            }
            if self.tab == Tab::Performance {
                for i in 0..4 {
                    hits.push((
                        Hit::Resource(i),
                        8.0,
                        TOP + 12.0 + i as f32 * 90.0,
                        194.0,
                        84.0,
                    ));
                }
            } else if self.tab != Tab::Services {
                let cols = Self::columns(w);
                for i in 0..5 {
                    hits.push((Hit::Column(i), cols[i], TOP, cols[i + 1] - cols[i], 70.0));
                }
            }
        }
        if self.compact || self.tab != Tab::Performance {
            for i in self.offset..(self.offset + self.visible(h)).min(self.row_count()) {
                hits.push((
                    Hit::Row(i),
                    0.0,
                    self.table_top() + (i - self.offset) as f32 * ROW,
                    w,
                    ROW,
                ));
            }
        }
        if self.compact || matches!(self.tab, Tab::Processes | Tab::Details) {
            hits.push((Hit::EndTask, w - 112.0, h - 36.0, 100.0, 28.0));
        }
        if self.menu {
            hits.splice(
                0..0,
                [
                    (Hit::Refresh, 8.0, 32.0, 160.0, 32.0),
                    (Hit::Exit, 8.0, 64.0, 160.0, 32.0),
                ],
            );
        }
        hits
    }
    fn hit(&self, x: f32, y: f32, w: f32, h: f32) -> Option<Hit> {
        self.controls(w, h)
            .into_iter()
            .find(|(_, rx, ry, rw, rh)| x >= *rx && x < rx + rw && y >= *ry && y < ry + rh)
            .map(|r| r.0)
    }
    fn activate(&mut self, hit: Hit, ctx: &mut Ctx<Self>) {
        self.filter_focus = hit == Hit::Filter;
        match hit {
            Hit::Tab(i) => {
                self.tab = Tab::ALL[i];
                self.offset = 0;
                self.menu = false;
                if self.tab == Tab::Services {
                    self.request(Command::Services);
                }
            }
            Hit::Resource(i) => self.resource = Resource::ALL[i],
            Hit::Column(i) => {
                let sort = match i {
                    0 => Sort::Name,
                    1 => {
                        if self.tab == Tab::Details {
                            Sort::Pid
                        } else {
                            Sort::Status
                        }
                    }
                    2 => Sort::Cpu,
                    3 => Sort::Memory,
                    _ => Sort::Disk,
                };
                if self.sort == sort {
                    self.descending = !self.descending;
                } else {
                    self.sort = sort;
                    self.descending = !matches!(sort, Sort::Name | Sort::Pid | Sort::Status);
                }
                self.rebuild(ctx.height);
            }
            Hit::Row(i) if self.tab != Tab::Services => {
                if let Some(&idx) = self.rows.get(i) {
                    let p = &self.sample.processes[idx];
                    self.selected = Some((p.pid, p.started));
                }
            }
            Hit::EndTask => {
                if self.selected_process().is_some_and(|p| !p.protected) {
                    self.confirm = true;
                    self.menu = false;
                }
            }
            Hit::ConfirmEnd => {
                if let Some((pid, started)) = self.selected {
                    self.request(Command::End(pid, started));
                }
                self.confirm = false;
            }
            Hit::Cancel => self.confirm = false,
            Hit::Compact => {
                self.compact = !self.compact;
                if self.compact {
                    self.tab = Tab::Processes;
                }
                self.offset = 0;
            }
            Hit::Pause => {
                self.paused = !self.paused;
                if !self.paused {
                    self.history.clear();
                }
            }
            Hit::Menu => self.menu = !self.menu,
            Hit::Refresh => {
                self.request(Command::Refresh);
                self.menu = false;
            }
            Hit::Exit => ctx.close(),
            _ => {}
        }
        ctx.redraw();
    }
    fn button(
        &self,
        c: &mut Canvas,
        hit: Hit,
        text: &str,
        rect: (f32, f32, f32, f32),
        enabled: bool,
    ) {
        let (x, y, w, h) = rect;
        let p = &self.palette;
        let bg = if self.hover == Some(hit) && enabled {
            p.secondary_container
        } else {
            p.surface_container
        };
        let fg = if self.hover == Some(hit) && enabled {
            p.on_secondary_container
        } else if enabled {
            p.on_surface
        } else {
            p.on_surface_variant.with_alpha(0.5)
        };
        c.rounded_rect(x, y, w, h, 2.0, bg);
        c.rounded_rect_outline(x, y, w, h, 2.0, 1.0, p.outline_variant);
        self.text(
            c,
            text,
            x + w / 2.0,
            y + h / 2.0,
            12.0,
            Weight::Regular,
            Align::Center,
            fg,
        );
    }
    fn resource_value(&self, resource: Resource) -> String {
        match resource {
            Resource::Cpu => format!("{:.0}%", self.sample.cpu),
            Resource::Memory => format!(
                "{:.1}/{:.1} GB ({:.0}%)",
                self.sample.memory_used as f64 / 1073741824.0,
                self.sample.memory_total as f64 / 1073741824.0,
                self.memory_percent()
            ),
            Resource::Disk => format!(
                "{} /s",
                bytes(self.sample.disk_read + self.sample.disk_write)
            ),
            Resource::Network => format!(
                "{} /s",
                bytes(self.sample.network_tx + self.sample.network_rx)
            ),
        }
    }
    fn memory_percent(&self) -> f64 {
        self.sample.memory_used as f64 / self.sample.memory_total.max(1) as f64 * 100.0
    }
    fn graph_max(&self, resource: Resource) -> f64 {
        if matches!(resource, Resource::Cpu | Resource::Memory | Resource::Disk) {
            100.0
        } else {
            self.history
                .iter()
                .map(|(_, v)| v[3])
                .fold(1024.0, f64::max)
                * 1.1
        }
    }
    fn performance(&self, c: &mut Canvas, w: f32, h: f32) {
        let p = &self.palette;
        c.line(212.0, TOP, 212.0, h - FOOTER, 1.0, p.outline_variant);
        for (i, resource) in Resource::ALL.into_iter().enumerate() {
            let y = TOP + 12.0 + i as f32 * 90.0;
            let selected = self.resource == resource;
            if selected || self.hover == Some(Hit::Resource(i)) {
                c.rounded_rect(8.0, y, 194.0, 84.0, 0.0, p.secondary_container);
            }
            let fg = if selected || self.hover == Some(Hit::Resource(i)) {
                p.on_secondary_container
            } else {
                p.on_surface
            };
            graph(
                c,
                &self.history,
                resource,
                (18.0, y + 14.0, 64.0, 52.0),
                self.graph_max(resource),
                false,
            );
            self.text(
                c,
                resource.name(),
                94.0,
                y + 25.0,
                17.0,
                Weight::Regular,
                Align::Start,
                fg,
            );
            self.text(
                c,
                &Canvas::ellipsize(
                    &self.fonts,
                    &self.resource_value(resource),
                    11.0,
                    Weight::Regular,
                    100.0,
                ),
                94.0,
                y + 52.0,
                11.0,
                Weight::Regular,
                Align::Start,
                fg,
            );
        }
        let x = 242.0;
        let width = (w - x - 28.0).max(100.0);
        let resource = self.resource;
        self.text(
            c,
            resource.name(),
            x,
            TOP + 34.0,
            29.0,
            Weight::Regular,
            Align::Start,
            p.on_surface,
        );
        let subtitle = match resource {
            Resource::Cpu => self.sample.cpu_name.clone(),
            Resource::Memory => bytes(self.sample.memory_total as f64),
            Resource::Disk => "Physical drives · combined activity".into(),
            Resource::Network => self.sample.network_name.clone(),
        };
        self.text(
            c,
            &self.fit(&subtitle, width),
            x,
            TOP + 66.0,
            12.0,
            Weight::Regular,
            Align::Start,
            p.on_surface_variant,
        );
        let gy = TOP + 100.0;
        let gh = (h
            - gy
            - FOOTER
            - if resource == Resource::Cpu {
                150.0
            } else {
                122.0
            })
        .max(100.0);
        let max = self.graph_max(resource);
        self.text(
            c,
            if resource == Resource::Network {
                "Throughput"
            } else {
                "Utilization"
            },
            x,
            gy - 13.0,
            11.0,
            Weight::Regular,
            Align::Start,
            p.on_surface_variant,
        );
        self.text(
            c,
            &if resource == Resource::Network {
                format!("{} /s", bytes(max))
            } else {
                "100%".into()
            },
            x + width,
            gy - 13.0,
            11.0,
            Weight::Regular,
            Align::End,
            p.on_surface_variant,
        );
        graph(c, &self.history, resource, (x, gy, width, gh), max, true);
        self.text(
            c,
            "60 seconds",
            x,
            gy + gh + 14.0,
            11.0,
            Weight::Regular,
            Align::Start,
            p.on_surface_variant,
        );
        self.text(
            c,
            "0",
            x + width,
            gy + gh + 14.0,
            11.0,
            Weight::Regular,
            Align::End,
            p.on_surface_variant,
        );
        let details = match resource {
            Resource::Cpu => vec![
                ("Utilization", format!("{:.0}%", self.sample.cpu)),
                ("Processes", self.sample.processes.len().to_string()),
                ("Logical processors", self.sample.cores.to_string()),
                ("Up time", uptime(self.sample.uptime)),
            ],
            Resource::Memory => vec![
                ("In use", bytes(self.sample.memory_used as f64)),
                (
                    "Available",
                    bytes(
                        self.sample
                            .memory_total
                            .saturating_sub(self.sample.memory_used) as f64,
                    ),
                ),
                ("Total", bytes(self.sample.memory_total as f64)),
            ],
            Resource::Disk => vec![
                ("Active time", format!("{:.0}%", self.sample.disk_busy)),
                ("Read speed", format!("{} /s", bytes(self.sample.disk_read))),
                (
                    "Write speed",
                    format!("{} /s", bytes(self.sample.disk_write)),
                ),
            ],
            Resource::Network => vec![
                ("Send", format!("{} /s", bytes(self.sample.network_tx))),
                ("Receive", format!("{} /s", bytes(self.sample.network_rx))),
                ("Adapter", self.sample.network_name.clone()),
            ],
        };
        for (i, (label, value)) in details.iter().enumerate() {
            let dx = x + (i % 3) as f32 * width / 3.0;
            let dy = gy + gh + 48.0 + (i / 3) as f32 * 56.0;
            self.text(
                c,
                label,
                dx,
                dy,
                11.0,
                Weight::Regular,
                Align::Start,
                p.on_surface_variant,
            );
            self.text(
                c,
                &self.fit(value, width / 3.0 - 12.0),
                dx,
                dy + 24.0,
                22.0,
                Weight::Regular,
                Align::Start,
                p.on_surface,
            );
        }
    }
    fn table(&self, c: &mut Canvas, w: f32, h: f32) {
        let p = &self.palette;
        let cols = Self::columns(w);
        let top = self.table_top();
        if !self.compact && self.tab == Tab::Services {
            for (label, x) in [
                ("Name", 16.0),
                ("Status", w * 0.37),
                ("Description", w * 0.54),
            ] {
                self.text(
                    c,
                    label,
                    x,
                    TOP + 17.0,
                    12.0,
                    Weight::Regular,
                    Align::Start,
                    p.on_surface,
                );
            }
        } else if !self.compact {
            let totals = [
                String::new(),
                String::new(),
                format!("{:.0}%", self.sample.cpu),
                format!("{:.0}%", self.memory_percent()),
                format!("{:.0}%", self.sample.disk_busy),
            ];
            let labels = [
                "Name",
                if self.tab == Tab::Details {
                    "PID"
                } else {
                    "Status"
                },
                "CPU",
                "Memory",
                "Disk",
            ];
            for i in 0..5 {
                if self.hover == Some(Hit::Column(i)) {
                    c.rounded_rect(
                        cols[i],
                        TOP,
                        cols[i + 1] - cols[i],
                        70.0,
                        0.0,
                        p.secondary_container,
                    );
                }
                let fg = if self.hover == Some(Hit::Column(i)) {
                    p.on_secondary_container
                } else {
                    p.on_surface
                };
                if i >= 2 {
                    self.text(
                        c,
                        &totals[i],
                        cols[i + 1] - 12.0,
                        TOP + 23.0,
                        22.0,
                        Weight::Regular,
                        Align::End,
                        fg,
                    );
                }
                let active = match self.sort {
                    Sort::Name => 0,
                    Sort::Pid | Sort::Status => 1,
                    Sort::Cpu => 2,
                    Sort::Memory => 3,
                    Sort::Disk => 4,
                };
                if active == i {
                    let mid = (cols[i] + cols[i + 1]) / 2.0;
                    let direction = if self.descending { 1.0 } else { -1.0 };
                    c.line(
                        mid - 3.0,
                        TOP + 8.0 - direction,
                        mid,
                        TOP + 8.0 + direction,
                        1.2,
                        fg,
                    );
                    c.line(
                        mid,
                        TOP + 8.0 + direction,
                        mid + 3.0,
                        TOP + 8.0 - direction,
                        1.2,
                        fg,
                    );
                }
                self.text(
                    c,
                    labels[i],
                    if i < 2 {
                        cols[i] + 14.0
                    } else {
                        cols[i + 1] - 12.0
                    },
                    TOP + 53.0,
                    12.0,
                    Weight::Regular,
                    if i < 2 { Align::Start } else { Align::End },
                    fg,
                );
                c.line(
                    cols[i + 1],
                    TOP,
                    cols[i + 1],
                    h - FOOTER,
                    1.0,
                    p.outline_variant.with_alpha(0.6),
                );
            }
        }
        c.line(0.0, top, w, top, 1.0, p.outline_variant);
        for row in self.offset..(self.offset + self.visible(h)).min(self.row_count()) {
            let y = top + (row - self.offset) as f32 * ROW;
            if self.tab == Tab::Services {
                let s = &self.services[row];
                let hovered = self.hover == Some(Hit::Row(row));
                if hovered {
                    c.rounded_rect(0.0, y, w, ROW, 0.0, p.secondary_container);
                }
                let fg = if hovered {
                    p.on_secondary_container
                } else {
                    p.on_surface
                };
                self.text(
                    c,
                    &self.fit(&s.name, w * 0.37 - 30.0),
                    16.0,
                    y + ROW / 2.0,
                    12.0,
                    Weight::Regular,
                    Align::Start,
                    fg,
                );
                self.text(
                    c,
                    &self.fit(&s.state, w * 0.17 - 12.0),
                    w * 0.37,
                    y + ROW / 2.0,
                    12.0,
                    Weight::Regular,
                    Align::Start,
                    fg,
                );
                self.text(
                    c,
                    &self.fit(&s.description, w * 0.46 - 20.0),
                    w * 0.54,
                    y + ROW / 2.0,
                    12.0,
                    Weight::Regular,
                    Align::Start,
                    fg,
                );
                continue;
            }
            let process = &self.sample.processes[self.rows[row]];
            let selected = self.selected == Some((process.pid, process.started));
            let hovered = self.hover == Some(Hit::Row(row));
            if selected || hovered {
                c.rounded_rect(0.0, y, w, ROW, 0.0, p.secondary_container);
            } else if !self.compact {
                let heat = rgb(0xe7b32c);
                for (column, value) in [
                    (2, process.cpu as f64 / 100.0),
                    (
                        3,
                        process.memory as f64 / self.sample.memory_total.max(1) as f64,
                    ),
                    (4, process.disk.unwrap_or(0.0) / 100_000_000.0),
                ] {
                    c.rounded_rect(
                        cols[column],
                        y,
                        cols[column + 1] - cols[column],
                        ROW,
                        0.0,
                        heat.with_alpha(0.04 + value.clamp(0.0, 1.0) as f32 * 0.48),
                    );
                }
            }
            let fg = if selected || hovered {
                p.on_secondary_container
            } else {
                p.on_surface
            };
            // A small native app glyph, with the process's actual name beside it.
            let accent = Resource::Cpu.color();
            c.rounded_rect(15.0, y + 7.0, 16.0, 14.0, 1.0, accent.with_alpha(0.2));
            c.rounded_rect_outline(15.0, y + 7.0, 16.0, 14.0, 1.0, 1.0, accent);
            c.line(16.0, y + 11.0, 30.0, y + 11.0, 1.0, accent);
            self.text(
                c,
                &self.fit(
                    &process.name,
                    if self.compact {
                        w - 62.0
                    } else {
                        cols[1] - 56.0
                    },
                ),
                42.0,
                y + ROW / 2.0,
                12.0,
                Weight::Regular,
                Align::Start,
                fg,
            );
            if !self.compact {
                let status = if self.tab == Tab::Details {
                    process.pid.to_string()
                } else {
                    if process.state == 'T' {
                        "Suspended".into()
                    } else {
                        String::new()
                    }
                };
                self.text(
                    c,
                    &status,
                    cols[1] + 14.0,
                    y + ROW / 2.0,
                    12.0,
                    Weight::Regular,
                    Align::Start,
                    fg,
                );
                for (i, value) in [
                    (2, format!("{:.1}%", process.cpu)),
                    (3, bytes(process.memory as f64)),
                    (
                        4,
                        process
                            .disk
                            .map(|n| format!("{} /s", bytes(n)))
                            .unwrap_or_else(|| "—".into()),
                    ),
                ] {
                    self.text(
                        c,
                        &value,
                        cols[i + 1] - 12.0,
                        y + ROW / 2.0,
                        12.0,
                        Weight::Regular,
                        Align::End,
                        fg,
                    );
                }
            }
        }
        if self.row_count() > self.visible(h) {
            let track_h = h - FOOTER - top;
            let thumb_h = (track_h * self.visible(h) as f32 / self.row_count() as f32).max(24.0);
            let y = top
                + (track_h - thumb_h) * self.offset as f32
                    / self.row_count().saturating_sub(self.visible(h)).max(1) as f32;
            c.rounded_rect(
                w - 6.0,
                y,
                4.0,
                thumb_h,
                2.0,
                p.on_surface_variant.with_alpha(0.35),
            );
        }
        if self.row_count() == 0 {
            let empty = if self.tab == Tab::Services {
                self.services_error
                    .as_deref()
                    .unwrap_or("Loading system services…")
            } else if self.filter.is_empty() {
                "Reading processes…"
            } else {
                "No processes match your search."
            };
            self.text(
                c,
                empty,
                20.0,
                top + 40.0,
                13.0,
                Weight::Regular,
                Align::Start,
                p.on_surface_variant,
            );
        }
    }
}
impl Monitor {
    fn draw_ui(&self, c: &mut Canvas, w: f32, h: f32) {
        let p = &self.palette;
        c.clear(p.surface);
        if !self.compact {
            c.rounded_rect(0.0, 0.0, w, TOP, 0.0, p.surface_container_low);
            c.rounded_rect(0.0, 0.0 + TOP - 1.0, w, 1.0, 0.0, p.outline_variant);
            self.button(c, Hit::Menu, "File", (8.0, 4.0, 50.0, 28.0), true);
            self.button(
                c,
                Hit::Pause,
                if self.paused {
                    "Resume updates"
                } else {
                    "Pause updates"
                },
                (66.0, 4.0, 120.0, 28.0),
                true,
            );
            if matches!(self.tab, Tab::Processes | Tab::Details) {
                let search_bg = if self.filter_focus {
                    p.surface_container_highest
                } else {
                    p.surface
                };
                c.rounded_rect(w - 228.0, 5.0, 216.0, 26.0, 2.0, search_bg);
                c.rounded_rect_outline(
                    w - 228.0,
                    5.0,
                    216.0,
                    26.0,
                    2.0,
                    1.0,
                    if self.filter_focus {
                        p.primary
                    } else {
                        p.outline_variant
                    },
                );
                self.text(
                    c,
                    &self.fit(
                        if self.filter.is_empty() {
                            "Search processes (Ctrl+F)"
                        } else {
                            &self.filter
                        },
                        194.0,
                    ),
                    w - 218.0,
                    18.0,
                    12.0,
                    Weight::Regular,
                    Align::Start,
                    p.on_surface_variant,
                );
            }
            for (i, tab) in Tab::ALL.into_iter().enumerate() {
                let x = 8.0 + i as f32 * 94.0;
                if self.tab == tab {
                    c.rounded_rect(x, 36.0, 94.0, 35.0, 0.0, p.surface);
                    c.rounded_rect_outline(x, 36.0, 94.0, 35.0, 0.0, 1.0, p.outline_variant);
                } else if self.hover == Some(Hit::Tab(i)) {
                    c.rounded_rect(x, 36.0, 94.0, 35.0, 0.0, p.secondary_container);
                }
                self.text(
                    c,
                    tab.name(),
                    x + 47.0,
                    53.0,
                    12.0,
                    Weight::Regular,
                    Align::Center,
                    if self.hover == Some(Hit::Tab(i)) && self.tab != tab {
                        p.on_secondary_container
                    } else {
                        p.on_surface
                    },
                );
            }
            c.line(0.0, TOP - 3.0, w, TOP - 3.0, 1.0, p.outline_variant);
        }
        if self.tab == Tab::Performance && !self.compact {
            self.performance(c, w, h);
        } else {
            self.table(c, w, h);
        }
        c.rounded_rect(0.0, h - FOOTER, w, FOOTER, 0.0, p.surface_container_low);
        c.line(0.0, h - FOOTER, w, h - FOOTER, 1.0, p.outline_variant);
        self.button(
            c,
            Hit::Compact,
            if self.compact {
                "More details"
            } else {
                "Fewer details"
            },
            (12.0, h - 36.0, 130.0, 28.0),
            true,
        );
        let direction = if self.compact { -1.0 } else { 1.0 };
        c.line(
            22.0,
            h - 22.0 - direction * 2.0,
            26.0,
            h - 22.0 + direction * 2.0,
            1.2,
            p.on_surface,
        );
        c.line(
            26.0,
            h - 22.0 + direction * 2.0,
            30.0,
            h - 22.0 - direction * 2.0,
            1.2,
            p.on_surface,
        );
        let status = self.message.clone().unwrap_or_else(|| {
            if let Some(process) = self
                .selected_process()
                .filter(|_| self.tab != Tab::Performance)
            {
                format!(
                    "PID {} · {} · {}",
                    process.pid,
                    process.user,
                    state(process.state)
                )
            } else {
                format!(
                    "{} processes{}",
                    self.sample.processes.len(),
                    if self.paused { " · Paused" } else { "" }
                )
            }
        });
        self.text(
            c,
            &self.fit(&status, w - 280.0),
            154.0,
            h - 22.0,
            11.0,
            Weight::Regular,
            Align::Start,
            p.on_surface_variant,
        );
        if self.compact || matches!(self.tab, Tab::Processes | Tab::Details) {
            self.button(
                c,
                Hit::EndTask,
                "End task",
                (w - 112.0, h - 36.0, 100.0, 28.0),
                self.selected_process().is_some_and(|p| !p.protected),
            );
        }
        if self.menu {
            { c.rounded_rect(8.0, 32.0, 160.0, 64.0, 0.0, p.surface_container_high); c.rounded_rect_outline(8.0, 32.0, 160.0, 64.0, 0.0, 1.0, p.outline_variant) };
            self.button(
                c,
                Hit::Refresh,
                "Refresh now     F5",
                (8.0, 32.0, 160.0, 32.0),
                true,
            );
            self.button(c, Hit::Exit, "Exit", (8.0, 64.0, 160.0, 32.0), true);
        }
        if self.confirm {
            c.rounded_rect(0.0, 0.0, w, h, 0.0, rgb(0).with_alpha(0.36));
            let (x, y) = ((w - 410.0) / 2.0, (h - 184.0) / 2.0);
            { c.rounded_rect(x, y, 410.0, 184.0, 3.0, p.surface_container_high); c.rounded_rect_outline(x, y, 410.0, 184.0, 3.0, 1.0, p.outline_variant) };
            let name = self
                .selected_process()
                .map(|p| p.name.as_str())
                .unwrap_or("this process");
            self.text(
                c,
                &self.fit(&format!("End {name}?"), 362.0),
                x + 24.0,
                y + 34.0,
                18.0,
                Weight::Medium,
                Align::Start,
                p.on_surface,
            );
            self.text(
                c,
                "Unsaved work in this process may be lost.",
                x + 24.0,
                y + 76.0,
                13.0,
                Weight::Regular,
                Align::Start,
                p.on_surface_variant,
            );
            self.button(
                c,
                Hit::Cancel,
                "Cancel",
                (x + 170.0, y + 126.0, 100.0, 32.0),
                true,
            );
            self.button(
                c,
                Hit::ConfirmEnd,
                "End task",
                (x + 282.0, y + 126.0, 104.0, 32.0),
                true,
            );
        }
    }
}

fn uptime(seconds: f64) -> String {
    let n = seconds as u64;
    format!(
        "{}:{:02}:{:02}:{:02}",
        n / 86400,
        n / 3600 % 24,
        n / 60 % 60,
        n % 60
    )
}
impl App for Monitor {
    fn app_id(&self) -> &'static str {
        "lumen-monitor"
    }
    fn title(&self) -> String {
        "Task Manager".into()
    }
    fn initial_size(&self) -> (u32, u32) {
        (940, 680)
    }
    fn min_size(&self) -> (u32, u32) {
        (720, 520)
    }
    fn palette_changed(&mut self, p: AppPalette) {
        self.palette = p;
    }
    fn started(&mut self, ctx: &mut Ctx<Self>) {
        let (tx, rx) = mpsc::channel();
        self.worker = Some(tx);
        let sender = ctx.sender();
        std::thread::Builder::new()
            .name("lumen-system-monitor".into())
            .spawn(move || {
                let mut sampler = Sampler::new();
                let mut watch_services = false;
                let mut last_services = Instant::now();
                loop {
                    let cmd = match rx.recv_timeout(Duration::from_secs(1)) {
                        Ok(cmd) => Some(cmd),
                        Err(mpsc::RecvTimeoutError::Timeout) => None,
                        Err(_) => break,
                    };
                    let force = cmd.is_some();
                    let mut action_result = None;
                    let mut services = None;
                    match cmd {
                        Some(Command::End(pid, started)) => {
                            action_result = Some(
                                backend::end_task(pid, started)
                                    .map(|_| "End request sent to the selected process.".into())
                                    .map_err(|e| format!("Could not end the task: {e}")),
                            )
                        }
                        Some(Command::Services) => {
                            watch_services = true;
                            services = Some(backend::services().map_err(|e| e.to_string()));
                            last_services = Instant::now();
                        }
                        _ => {}
                    }
                    if watch_services && last_services.elapsed() >= Duration::from_secs(5) {
                        services = Some(backend::services().map_err(|e| e.to_string()));
                        last_services = Instant::now();
                    }
                    let sample = sampler
                        .sample()
                        .map_err(|e| format!("Could not read system counters: {e}"));
                    if sender
                        .send(Box::new(
                            move |app: &mut Monitor, ctx: &mut Ctx<Monitor>| {
                                if let Some(result) = action_result {
                                    app.message = Some(match result {
                                        Ok(s) | Err(s) => s,
                                    });
                                }
                                if let Some(result) = services {
                                    match result {
                                        Ok(s) => {
                                            app.services = s;
                                            app.services_error = None;
                                        }
                                        Err(s) => app.services_error = Some(s),
                                    }
                                }
                                match sample {
                                    Ok(sample) if !app.paused || force => {
                                        app.history.push_back((
                                            Instant::now(),
                                            [
                                                sample.cpu as f64,
                                                sample.memory_used as f64
                                                    / sample.memory_total.max(1) as f64
                                                    * 100.0,
                                                sample.disk_busy as f64,
                                                sample.network_rx + sample.network_tx,
                                            ],
                                        ));
                                        while app.history.front().is_some_and(|(t, _)| {
                                            t.elapsed() > Duration::from_secs(60)
                                        }) || app.history.len() > 600
                                        {
                                            app.history.pop_front();
                                        }
                                        app.sample = sample;
                                        app.rebuild(ctx.height);
                                    }
                                    Err(e) => app.message = Some(e),
                                    _ => {}
                                }
                                ctx.redraw();
                            },
                        ))
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .expect("system monitor worker");
        self.request(if self.tab == Tab::Services {
            Command::Services
        } else {
            Command::Refresh
        });
    }
    fn draw(&mut self, c: &mut Canvas, ctx: &Ctx<Self>) {
        self.draw_ui(c, ctx.width, ctx.height);
    }
    fn pointer(&mut self, event: Pointer, ctx: &mut Ctx<Self>) {
        match event {
            Pointer::Motion { x, y } => {
                let hit = self.hit(x, y, ctx.width, ctx.height);
                if hit != self.hover {
                    self.hover = hit;
                    ctx.redraw();
                }
            }
            Pointer::Leave => {
                self.hover = None;
                ctx.redraw();
            }
            Pointer::Press {
                x,
                y,
                button: BTN_LEFT,
            } => {
                if let Some(hit) = self.hit(x, y, ctx.width, ctx.height) {
                    self.activate(hit, ctx);
                } else {
                    self.menu = false;
                    self.filter_focus = false;
                    ctx.redraw();
                }
            }
            Pointer::Scroll { dy, discrete, .. }
                if !self.confirm && (self.tab != Tab::Performance || self.compact) =>
            {
                let rows = if discrete != 0 {
                    discrete * 3
                } else {
                    (dy / 10.0).round() as i32
                };
                self.offset = (self.offset as i64 + rows as i64).clamp(
                    0,
                    self.row_count().saturating_sub(self.visible(ctx.height)) as i64,
                ) as usize;
                self.hover = None;
                ctx.redraw();
            }
            _ => {}
        }
    }
    fn key(&mut self, event: &KeyEvent, ctx: &mut Ctx<Self>) {
        let key = event.keysym;
        if self.confirm {
            if matches!(key, Keysym::Escape) {
                self.confirm = false;
            } else if matches!(key, Keysym::Return | Keysym::KP_Enter) {
                self.activate(Hit::ConfirmEnd, ctx);
            }
            ctx.redraw();
            return;
        }
        if ctx.modifiers.ctrl && key == Keysym::f {
            self.filter_focus = true;
        } else if key == Keysym::Escape {
            self.menu = false;
            if self.filter_focus {
                self.filter_focus = false;
            } else {
                self.filter.clear();
                self.rebuild(ctx.height);
            }
        } else if key == Keysym::F5 {
            self.request(if self.tab == Tab::Services {
                Command::Services
            } else {
                Command::Refresh
            });
        } else if ctx.modifiers.ctrl && key == Keysym::Tab {
            let current = Tab::ALL.iter().position(|&t| t == self.tab).unwrap_or(0);
            self.activate(
                Hit::Tab((current + if ctx.modifiers.shift { 3 } else { 1 }) % 4),
                ctx,
            );
        } else if self.filter_focus {
            if key == Keysym::BackSpace {
                self.filter.pop();
            } else if ctx.modifiers.ctrl && key == Keysym::a {
                self.filter.clear();
            } else if ctx.modifiers.ctrl && key == Keysym::v {
                ctx.request_paste();
            } else if !ctx.modifiers.ctrl && !ctx.modifiers.alt {
                if let Some(text) = &event.utf8 {
                    self.filter.extend(
                        text.chars()
                            .filter(|c| !c.is_control())
                            .take(128usize.saturating_sub(self.filter.chars().count())),
                    );
                }
            }
            self.offset = 0;
            self.rebuild(ctx.height);
        } else if matches!(key, Keysym::Delete) {
            self.activate(Hit::EndTask, ctx);
        } else if matches!(key, Keysym::Up | Keysym::Down)
            && matches!(self.tab, Tab::Processes | Tab::Details)
        {
            let current = self
                .rows
                .iter()
                .position(|&i| {
                    self.selected
                        == Some((
                            self.sample.processes[i].pid,
                            self.sample.processes[i].started,
                        ))
                })
                .unwrap_or(0);
            let next = if key == Keysym::Up {
                current.saturating_sub(1)
            } else {
                (current + 1).min(self.rows.len().saturating_sub(1))
            };
            self.activate(Hit::Row(next), ctx);
            if next < self.offset {
                self.offset = next;
            } else if next >= self.offset + self.visible(ctx.height) {
                self.offset = next.saturating_sub(self.visible(ctx.height) - 1);
            }
        }
        ctx.redraw();
    }
    fn paste(&mut self, text: String, ctx: &mut Ctx<Self>) {
        if self.filter_focus {
            self.filter.extend(
                text.chars()
                    .filter(|c| !c.is_control())
                    .take(128usize.saturating_sub(self.filter.chars().count())),
            );
            self.offset = 0;
            self.rebuild(ctx.height);
            ctx.redraw();
        }
    }
}
impl Monitor {
    fn new(palette: AppPalette, fonts: Arc<Fonts>) -> Self {
        Self {
            palette,
            fonts,
            sample: Sample::default(),
            history: VecDeque::new(),
            services: vec![],
            services_error: None,
            tab: Tab::Processes,
            resource: Resource::Cpu,
            sort: Sort::Cpu,
            descending: true,
            rows: vec![],
            selected: None,
            offset: 0,
            hover: None,
            filter: String::new(),
            filter_focus: false,
            paused: false,
            compact: false,
            menu: false,
            confirm: false,
            message: None,
            worker: None,
        }
    }
}
fn main() {
    let mut app = Monitor::new(AppPalette::load(), lumen_app::fonts());
    for arg in std::env::args().skip(1) {
        app.tab = match arg.as_str() {
            "--performance" => Tab::Performance,
            "--details" => Tab::Details,
            "--services" => Tab::Services,
            _ => app.tab,
        };
    }
    lumen_app::run(app);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "writes optional light and dark native UI review images"]
    fn review_views() {
        let directory = std::env::var_os("LUMEN_MONITOR_REVIEW_DIR").unwrap();
        let directory = std::path::Path::new(&directory);
        std::fs::create_dir_all(directory).unwrap();
        for dark in [false, true] {
            let mut palette = AppPalette::load();
            palette.primary = rgb(0x0078d7);
            palette.primary_container = palette.primary;
            palette.secondary_container = palette.primary.with_alpha(0.60);
            palette.on_secondary_container = rgb(if dark { 0xffffff } else { 0x000000 });
            palette.surface = rgb(if dark { 0x1e1e1e } else { 0xffffff });
            palette.surface_container_low = rgb(if dark { 0x191919 } else { 0xf9f9f9 });
            palette.surface_container = rgb(if dark { 0x262626 } else { 0xf2f2f2 });
            palette.surface_container_high = rgb(if dark { 0x2b2b2b } else { 0xe6e6e6 });
            palette.surface_container_highest = rgb(if dark { 0x3a3a3a } else { 0xdadada });
            palette.on_surface = rgb(if dark { 0xffffff } else { 0x000000 });
            palette.on_surface_variant = rgb(if dark { 0xb4b4b4 } else { 0x5d5d5d });
            palette.outline_variant = rgb(if dark { 0x3f3f3f } else { 0xcccccc });
            let mut app = Monitor::new(palette, lumen_app::fonts());
            app.sample = Sample {
                cpu: 17.4,
                cores: 16,
                memory_used: 11_500_000_000,
                memory_total: 32_000_000_000,
                disk_read: 3_500_000.0,
                disk_write: 1_200_000.0,
                disk_busy: 14.0,
                network_rx: 1_300_000.0,
                network_tx: 200_000.0,
                network_name: "eno1".into(),
                uptime: 90061.0,
                cpu_name: "16-core Processor".into(),
                ..Default::default()
            };
            for (i, name) in [
                "firefox",
                "lumen",
                "code",
                "lumen-monitor",
                "wireplumber",
                "NetworkManager",
                "lumen-files",
            ]
            .into_iter()
            .enumerate()
            {
                app.sample.processes.push(Process {
                    pid: 1000 + i as u32,
                    started: 42,
                    name: name.into(),
                    user: "pc".into(),
                    state: 'S',
                    cpu: (12 - i) as f32 / 2.0,
                    memory: (700 - i * 80) as u64 * 1048576,
                    disk: Some(100000.0),
                    protected: name == "lumen",
                });
            }
            app.services = vec![
                Service {
                    name: "NetworkManager".into(),
                    state: "running".into(),
                    description: "Network Manager".into(),
                },
                Service {
                    name: "bluetooth".into(),
                    state: "running".into(),
                    description: "Bluetooth service".into(),
                },
            ];
            let now = Instant::now();
            for i in 0..60 {
                app.history.push_back((
                    now - Duration::from_secs(59 - i),
                    [
                        12.0 + (i as f64 / 5.0).sin() * 8.0,
                        36.0 + i as f64 / 10.0,
                        8.0 + (i as f64 / 3.0).cos().abs() * 35.0,
                        1_000_000.0 + (i as f64 / 4.0).sin().abs() * 2_000_000.0,
                    ],
                ));
            }
            app.rebuild(680.0);
            for (name, tab, resource) in [
                ("processes", Tab::Processes, Resource::Cpu),
                ("cpu", Tab::Performance, Resource::Cpu),
                ("memory", Tab::Performance, Resource::Memory),
                ("disk", Tab::Performance, Resource::Disk),
                ("network", Tab::Performance, Resource::Network),
                ("details", Tab::Details, Resource::Cpu),
                ("services", Tab::Services, Resource::Cpu),
            ] {
                app.tab = tab;
                app.resource = resource;
                let mut canvas = Canvas::new(940.0, 680.0, 1.5);
                app.draw_ui(&mut canvas, 940.0, 680.0);
                canvas
                    .pixmap
                    .save_png(directory.join(format!(
                        "{name}-{}.png",
                        if dark { "dark" } else { "light" }
                    )))
                    .unwrap();
            }
        }
    }

    #[test]
    fn formatting_handles_memory_network_rates_and_uptime() {
        assert_eq!(bytes(1024.0), "1.0 KB");
        assert_eq!(bytes(1_073_741_824.0), "1.0 GB");
        assert_eq!(uptime(90061.0), "1:01:01:01");
        assert_eq!(bytes(-1.0), "0 B");
    }
}
