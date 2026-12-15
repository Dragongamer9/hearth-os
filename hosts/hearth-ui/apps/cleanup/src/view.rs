//! Hearth Cleanup's window: the four boards (Overview, Clean up, Big and old files, and Settings) and the controller
//! view (board 04), each part a block (Edit layout).

use crate::scan::{self, Group, How};
use crate::{App, Msg, Page, Pop, PAGES};
use hearth_oss_kit_a::{self as k, Ch, Sz, Tag, E};
use hearth_ui::ui::{self, t, tb, TitleMsgs, G};
use hearth_ui::Pal;
use iced::widget::text::Wrapping;
use iced::widget::{column, container, row, scrollable, Column, Row, Space};
use iced::{Color, Length, Task};
use serde_json::json;

fn gb(b: u64) -> String {
    k::size_words(b)
}

/// The blocks' colours (the boards'): games pink, your files green, AI blue, apps purple, caches yellow, Hearth OS
/// sand, Proton teal, Trash the accent, other grey.
fn colour_of(p: &Pal, id: &str) -> Color {
    match id {
        "games" => k::PINK,
        "files" => k::GREEN,
        "ai" => k::BLUE,
        "apps" => k::rgb("#8b7cff"),
        "caches" => k::YELLOW,
        "os" => k::rgb("#c9b8a8"),
        "proton" => k::rgb("#6ad1b5"),
        "trash" => p.accent,
        _ => k::rgb("#9a8f86"),
    }
}

fn portion(x: u64, total: u64) -> u16 {
    ((x as f64 / total.max(1) as f64) * 1000.0).round().clamp(1.0, 65_000.0) as u16
}

fn cap<'a>(p: &Pal, s: &str) -> E<'a, Msg> {
    container(k::cap::<Msg>(p, s)).padding(k::pad(14.0, 0.0, 6.0, 0.0)).into()
}

fn line_row<'a>(p: &Pal, inner: impl Into<E<'a, Msg>>) -> E<'a, Msg> {
    column![container(inner).padding(k::pad(8.0, 0.0, 8.0, 0.0)).width(Length::Fill), ui::hline(Pal::mix(p.line, p.bg, 0.4))].into()
}

fn dot<'a>(c: Color) -> E<'a, Msg> {
    k::dot(c, 8.0)
}

/// A tick box: on, off, or part-ticked (a group with some of its rows ticked).
fn tickbox<'a>(p: &Pal, state: u8, m: Msg) -> E<'a, Msg> {
    let (bg, line, mark) = match state {
        2 => (p.accent, p.accent, "✓"),
        1 => (Color::TRANSPARENT, p.accent, "–"),
        _ => (Color::TRANSPARENT, p.line, ""),
    };
    let fg = if state == 2 { p.ink } else { p.accent };
    k::click(container(tb(mark, 12.0, fg)).center_x(Length::Fixed(18.0)).center_y(Length::Fixed(18.0)).style(hearth_oss_kit_a::glass_box(&p, fg, bg, 5.0, Some((line, 1.5)))), Some(m))
}

/// A labelled bar of parts (`.stack`): each part as wide as its size, its words on it when it fits.
fn stack_bar<'a>(p: &Pal, parts: Vec<(String, u64, Color)>, total: u64, h: f32) -> E<'a, Msg> {
    let mut r = Row::new();
    let used: u64 = parts.iter().map(|x| x.1).sum();
    for (label, size, c) in parts {
        if size == 0 {
            continue;
        }
        let fits = (size as f64 / total.max(1) as f64) > 0.12;
        let inner: E<'a, Msg> = if fits { tb(label, 11.0, k::rgb("#1b0f06")).wrapping(Wrapping::None).into() } else { Space::new().into() };
        r = r.push(container(inner).center_x(Length::FillPortion(portion(size, total))).center_y(Length::Fixed(h)).clip(true).style(ui::boxed(c, 0.0, None)));
    }
    if total > used {
        r = r.push(Space::new().width(Length::FillPortion(portion(total - used, total))).height(Length::Fixed(h)));
    }
    container(r).width(Length::Fill).height(Length::Fixed(h)).clip(true).style(ui::boxed(Pal::mix(p.bg, Color::BLACK, 0.2), p.r(9.0), Some((p.line, 1.0)))).into()
}

// ------------------------------------------------------------------ Overview (board 01)

fn this_drive(a: &App) -> Option<scan::Drive> {
    a.scan.as_ref().and_then(|s| s.drives.get(a.drive).cloned().or_else(|| s.drives.first().cloned()))
}

fn drives_side(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let mut c = Column::new().push(k::cap::<Msg>(&p, "Drives")).push(k::gap(1.0, 6.0));
    if let Some(s) = &a.scan {
        for (i, d) in s.drives.iter().enumerate() {
            let low = d.pct() >= 85;
            let body = column![
                row![tb(d.name.clone(), 13.0, p.text), t(format!("  · {}", d.kind), 11.0, p.muted).wrapping(Wrapping::None)].align_y(iced::Center),
                ui::bar::<Msg>(vec![(d.pct() as f32 / 100.0, if low { k::RED } else { p.accent })], Pal::mix(p.bg, Color::BLACK, 0.2), 6.0, 3.0),
                t(format!("{} free of {}", gb(d.free), gb(d.total)), 11.0, p.muted),
            ]
            .spacing(5.0);
            c = c.push(k::side_row(&p, body, i == a.drive, 54.0, Msg::Drive(i)));
        }
    }
    c = c.push(cap(&p, "Last cleaned"));
    let last = a.scan.as_ref().and_then(|s| s.last.clone());
    let days = a.set_u64("trashDays", 7);
    c = c.push(match &last {
        Some(l) => k::para(p.muted, format!("{}, {} · {} freed\nEverything it removed went to the Trash first; emptied {} days later.", scan::day(l.when), if l.auto { "by itself" } else { "by you" }, gb(l.freed), days), 12.0),
        None => k::para(p.muted, format!("Not yet. Everything it removes of yours goes to the Trash first, emptied {days} days later."), 12.0),
    });
    c = c.push(cap(&p, "Never touched"));
    c = c.push(k::para(p.muted, "Your saves, settings and their backups, your own files unless you pick them, and the Hearth OS version you can go back to in the boot menu.", 12.0));
    k::side(&p, scrollable(c), 300.0)
}

fn cell<'a>(p: &Pal, b: &scan::Block) -> E<'a, Msg> {
    let parts: Vec<String> = b.parts.iter().take(4).map(|(n, x)| if b.parts.len() == 1 { String::new() } else { format!("{n} {}", (*x as f64 / scan::GB as f64).round() as u64) }).filter(|x| !x.is_empty()).collect();
    let sub = if !b.note.is_empty() { b.note.clone() } else { parts.join(" · ") };
    container(column![tb(format!("{} · {}", b.name, gb(b.size)), 12.0, k::rgb("#1b0f06")), t(sub, 11.0, Pal::a(k::rgb("#1b0f06"), 0.8))].spacing(3.0))
        .padding(10.0)
        .width(Length::Fill)
        .height(Length::Fill)
        .clip(true)
        .style(ui::boxed(colour_of(p, &b.id), p.r(8.0), None))
        .into()
}

/// The blocks (a treemap): the biggest a whole column, the rest in three columns by size.
fn blocks_map(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let Some(s) = &a.scan else { return k::mu(&p, "Looking at what's on your drives…", 13.0) };
    let bl = &s.blocks;
    if bl.is_empty() {
        return k::mu(&p, "Nothing to show yet.", 13.0);
    }
    let total: u64 = bl.iter().map(|b| b.size).sum();
    let mut cols: Vec<Vec<&scan::Block>> = vec![Vec::new(), Vec::new(), Vec::new()];
    let mut sums = [0u64; 3];
    for b in bl.iter().skip(1) {
        let i = (0..3).min_by_key(|i| (sums[*i], cols[*i].len())).unwrap_or(0);
        sums[i] += b.size;
        cols[i].push(b);
    }
    let mut r = Row::new().spacing(4.0).push(container(cell(&p, &bl[0])).width(Length::FillPortion(portion(bl[0].size, total))).height(Length::Fill));
    for (i, col) in cols.iter().enumerate() {
        if col.is_empty() {
            continue;
        }
        let mut c = Column::new().spacing(4.0);
        for b in col {
            c = c.push(container(cell(&p, b)).height(Length::FillPortion(portion(b.size, sums[i]))).width(Length::Fill));
        }
        r = r.push(c.width(Length::FillPortion(portion(sums[i], total))).height(Length::Fill));
    }
    r.height(Length::Fill).into()
}

fn overview(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let d = this_drive(a).unwrap_or_default();
    let low = d.pct() >= 85;
    let safe = a.safe_size();
    let head = row![
        k::h1::<Msg>(&p, format!("{} is {}% full", d.name, d.pct())),
        if low { k::tag::<Msg>(&p, "Low", Tag::Warn) } else { k::tag::<Msg>(&p, "Fine", Tag::Ok) },
        k::fill(),
        k::chip(&p, if a.looking { "Looking…".to_string() } else { format!("Clean up {} safely", gb(safe)) }, Ch::Acc, Sz::Lg, (!a.looking).then_some(Msg::Go(Page::Clean))),
    ]
    .spacing(12.0)
    .align_y(iced::Center);
    let sub = k::mu(&p, "Only things that are made again by themselves or that you no longer use. You see the list first.", 12.0);
    let s = a.scan.clone().unwrap_or_default();
    let tot = |g: &[&str]| -> u64 { s.items.iter().filter(|i| g.iter().any(|x| i.id.starts_with(x)) || g.contains(&group_word(i.group))).map(|i| i.size).sum() };
    let year = scan::now().saturating_sub(365 * 86_400);
    let totals = row![
        total_card(&p, "Caches that rebuild themselves", tot(&["caches"][..])),
        total_card(&p, "Left behind by removed apps and games", tot(&["left"][..])),
        total_card(&p, "Copies of the same file", s.dups.iter().map(|x| x.size * x.others.len() as u64).sum()),
        total_card(&p, "Big files not opened in a year", s.big.iter().filter(|b| b.opened < year).map(|b| b.size).sum()),
    ]
    .spacing(12.0);
    // the right: what filled up lately, at this rate, ideas
    let mut right = Column::new().push(k::h2::<Msg>(&p, "What filled up lately")).push(k::gap(1.0, 6.0));
    for l in &s.lately {
        right = right.push(line_row(&p, row![k::mark::<Msg>(&l.mark, k::PINK, k::rgb("#9b3f8f"), 26.0), t(l.name.clone(), 13.0, p.text), k::fill(), tb(format!("+{}", gb(l.grew)), 13.0, p.text)].spacing(10.0).align_y(iced::Center)));
    }
    if s.lately.is_empty() {
        right = right.push(k::mu(&p, "Nothing grew much this week.", 12.0));
    }
    right = right.push(k::mu(&p, format!("In the last 7 days · {} more used", gb(s.week_grew)), 11.0));
    right = right.push(cap(&p, "At this rate"));
    right = right.push(k::para(p.muted, if s.days_left > 0 { format!("{} fills up in about {}. Hearth tells you a week before, and again at 95%.", d.name, weeks(s.days_left)) } else { "It isn't filling up. Hearth tells you a week before it's full, and again at 95%.".to_string() }, 12.0));
    right = right.push(cap(&p, "Ideas"));
    for (i, idea) in s.ideas.iter().enumerate() {
        let what = if idea.what.starts_with("games:") { "Move them" } else { "Choose" };
        right = right.push(container(k::card_fit(&p, column![row![tb(idea.title.clone(), 12.0, p.text), t(format!(" · frees {}", gb(idea.frees)), 12.0, p.text)], k::mu(&p, idea.line.clone(), 11.0), k::chip(&p, what, Ch::Plain, Sz::Sm, Some(Msg::Idea(i)))].spacing(6.0))).padding(k::pad(0.0, 0.0, 8.0, 0.0)));
    }
    if s.ideas.is_empty() {
        right = right.push(k::mu(&p, "None right now.", 12.0));
    }
    let said = k::said(&p, &a.said);
    hearth_ui::arrange::parts(
        &a.describe,
        &p,
        "overview",
        vec![("drives", drives_side(a)), ("head", column![head, sub].spacing(6.0).into()), ("map", blocks_map(a)), ("totals", totals.into()), ("right", container(scrollable(right)).padding(k::pad(16.0, 18.0, 16.0, 18.0)).width(Length::Fixed(380.0)).height(Length::Fill).into()), ("said", said)],
        |ps| {
            let mid = column![ps.take("head"), container(ps.take("map")).height(Length::Fill), ps.take("totals"), ps.take("said")].spacing(14.0).padding(k::pad(18.0, 24.0, 16.0, 24.0));
            row![ps.take("drives"), container(mid).width(Length::Fill).height(Length::Fill), ui::vline(p.line), ps.take("right")].height(Length::Fill).into()
        },
        Msg::Describe,
    )
}

fn group_word(g: Group) -> &'static str {
    match g {
        Group::Caches => "caches",
        Group::Trash => "trash",
        Group::Left => "left",
        Group::Bigger => "bigger",
    }
}

fn weeks(days: u64) -> String {
    if days >= 14 { format!("{} weeks", days / 7) } else if days == 1 { "1 day".into() } else { format!("{days} days") }
}

fn total_card<'a>(p: &Pal, label: &str, n: u64) -> E<'a, Msg> {
    container(k::card_fit(p, column![k::mu::<Msg>(p, label.to_string(), 12.0), tb(gb(n), 20.0, p.text)].spacing(6.0))).width(Length::FillPortion(1)).into()
}

// ------------------------------------------------------------------ Clean up (board 02)

fn item_row<'a>(a: &'a App, it: &'a scan::Item) -> E<'a, Msg> {
    let p = a.p;
    let on = a.picked.contains(&it.id);
    let size = if it.up_to { format!("up to {}", gb(it.size)) } else { gb(it.size) };
    let mut r = Row::new().spacing(10.0).align_y(iced::Center).push(tickbox(&p, if on { 2 } else { 0 }, Msg::Tick(it.id.clone()))).push(container(t(it.label.clone(), 13.0, p.text)).width(Length::Fill)).push(t(size, 12.0, p.muted).wrapping(Wrapping::None));
    if !it.saves.is_empty() {
        r = r.push(k::chip(&p, "Keep the saves", Ch::Plain, Sz::Sm, Some(Msg::KeepSaves(it.id.clone()))));
    }
    if it.how == How::EmptyTrash {
        r = r.push(k::chip(&p, "Look inside", Ch::Plain, Sz::Sm, Some(Msg::LookInside)));
    }
    line_row(&p, r)
}

fn group_card<'a>(a: &'a App, g: Group) -> Option<E<'a, Msg>> {
    let p = a.p;
    let s = a.scan.as_ref()?;
    let items: Vec<&scan::Item> = s.items.iter().filter(|i| i.group == g).collect();
    if items.is_empty() {
        return None;
    }
    let n_on = items.iter().filter(|i| a.picked.contains(&i.id)).count();
    let state = if n_on == 0 { 0 } else if n_on == items.len() { 2 } else { 1 };
    let total: u64 = items.iter().map(|i| i.size).sum();
    let tagw: E<'a, Msg> = match g {
        Group::Caches => k::tag(&p, "Safe", Tag::Ok),
        Group::Left => k::tag(&p, "Check", Tag::Dk),
        _ => Space::new().into(),
    };
    let size: E<'a, Msg> = if g == Group::Bigger { tb("…", 13.0, p.text).into() } else { tb(gb(total), 13.0, p.text).into() };
    let mut c = Column::new().push(line_row(&p, row![tickbox(&p, state, Msg::TickGroup(g)), tb(g.title(), 14.0, p.text), tagw, k::fill(), size].spacing(10.0).align_y(iced::Center)));
    for it in items {
        c = c.push(item_row(a, it));
    }
    if g == Group::Bigger {
        c = c.push(container(k::mu(&p, "Never picked by itself: these can't be made again without downloading them.", 12.0)).padding(k::pad(6.0, 0.0, 6.0, 0.0)));
    }
    Some(container(c).padding(k::pad(2.0, 14.0, 2.0, 14.0)).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, p.panel2, p.r(12.0), Some((p.line, 1.0)))).into())
}

fn clean_page(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let picked = a.picked_size();
    let head = row![
        k::h1::<Msg>(&p, if a.looking && a.scan.is_none() { "Looking…".to_string() } else { format!("{} can go", gb(a.safe_size())) }),
        k::fill(),
        k::mu1::<Msg>(&p, format!("Picked: {} of {}", gb(picked), gb(a.all_size())), 12.0),
        k::chip(&p, if a.busy { "Cleaning up…".to_string() } else { format!("Clean up {}", gb(picked)) }, Ch::Acc, Sz::Lg, (!a.busy && picked > 0).then_some(Msg::Clean)),
    ]
    .spacing(14.0)
    .align_y(iced::Center);
    let left = column![group_card(a, Group::Caches).unwrap_or_else(|| k::gap(1.0, 1.0)), group_card(a, Group::Trash).unwrap_or_else(|| k::gap(1.0, 1.0))].spacing(12.0);
    let rightc = column![group_card(a, Group::Left).unwrap_or_else(|| k::gap(1.0, 1.0)), group_card(a, Group::Bigger).unwrap_or_else(|| k::gap(1.0, 1.0))].spacing(12.0);
    let days = a.set_u64("trashDays", 7);
    let mut how = Column::new().push(k::h2::<Msg>(&p, "How it cleans")).push(k::gap(1.0, 6.0));
    for l in [
        format!("Your things go to the Trash first and stay {}; caches are removed straight away", if days == 0 { "until you empty it".to_string() } else { format!("{days} days") }),
        "Saves found inside a prefix are offered to keep before anything goes".into(),
        "Nothing an open app or running game is using".into(),
        "System parts (Debian packages, logs) with the admin password, through pkexec".into(),
    ] {
        how = how.push(line_row(&p, row![dot(k::GREEN), k::para(p.text, l, 12.0)].spacing(10.0).align_y(iced::Center)));
    }
    how = how.push(cap(&p, "Never"));
    how = how.push(k::para(p.muted, "The Hearth OS version you can go back to, saves, settings and their .bak copies, Steam's own files, anything in your folders you didn't pick, or a Store part's built-in copy.", 12.0));
    how = how.push(cap(&p, "Last time"));
    if let Some(l) = a.scan.as_ref().and_then(|s| s.last.clone()) {
        let still = if l.trashed.is_empty() { "Nothing of it in the Trash".to_string() } else { format!("{} item{} still in the Trash until {}", l.trashed.len(), if l.trashed.len() == 1 { "" } else { "s" }, scan::day(l.trash_until)) };
        how = how.push(k::card_fit(&p, column![tb(format!("{} · {} freed", scan::day(l.when), gb(l.freed)), 12.0, p.text), k::mu(&p, still, 11.0), k::chip(&p, "Put them back", Ch::Plain, Sz::Sm, (!l.trashed.is_empty()).then_some(Msg::PutBack))].spacing(6.0)));
    } else {
        how = how.push(k::mu(&p, "Not cleaned with Hearth Cleanup yet.", 12.0));
    }
    hearth_ui::arrange::parts(
        &a.describe,
        &p,
        "clean",
        vec![("head", head.into()), ("left", left.into()), ("right", rightc.into()), ("how", container(scrollable(how)).padding(k::pad(16.0, 18.0, 16.0, 18.0)).width(Length::Fixed(400.0)).height(Length::Fill).into()), ("said", k::said(&p, &a.said))],
        |ps| {
            let mid = column![ps.take("head"), scrollable(row![container(ps.take("left")).width(Length::FillPortion(1)), container(ps.take("right")).width(Length::FillPortion(1))].spacing(16.0)).height(Length::Fill), ps.take("said")].spacing(14.0).padding(k::pad(18.0, 24.0, 16.0, 24.0));
            row![container(mid).width(Length::Fill).height(Length::Fill), ui::vline(p.line), ps.take("how")].height(Length::Fill).into()
        },
        Msg::Describe,
    )
}

// ------------------------------------------------------------------ Big and old files (board 03)

fn other_drives(a: &App) -> Vec<scan::Drive> {
    a.scan.as_ref().map(|s| s.drives.iter().filter(|d| d.name != "This PC" && d.writable).cloned().collect()).unwrap_or_default()
}

fn big_page(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let tabs = k::seg(&p, vec![("Not opened in a year".into(), a.big_tab == 0, Msg::BigTab(0)), ("Biggest".into(), a.big_tab == 1, Msg::BigTab(1)), ("Downloads".into(), a.big_tab == 2, Msg::BigTab(2))]);
    let head = row![k::h1::<Msg>(&p, ["Big files not opened in a year", "The biggest files and folders", "Big things in Downloads"][a.big_tab as usize]), k::fill(), tabs].spacing(12.0).align_y(iced::Center);
    let home = scan::home();
    let drives = other_drives(a);
    let hdr = |s: &'static str, w: Length| container(k::cap::<Msg>(&p, s)).width(w);
    let mut table = Column::new().push(line_row(&p, row![Space::new().width(Length::Fixed(18.0)), hdr("File", Length::FillPortion(4)), hdr("Where", Length::FillPortion(3)), hdr("Size", Length::FillPortion(1)), hdr("Last opened", Length::FillPortion(1)), Space::new().width(Length::Fixed(170.0))].spacing(10.0)));
    let shown = a.shown_big();
    for b in &shown {
        let path = std::path::Path::new(&b.path);
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let name = if b.is_dir { format!("{name}/ ({} files)", k::commas(b.files)) } else { name };
        let wher = path.parent().and_then(|x| x.strip_prefix(&home).ok()).map(|x| x.to_string_lossy().replace('/', " › ")).unwrap_or_default();
        // a folder or a recording that's yours to keep: Move to the biggest other drive; others: Show
        let action: E<'_, Msg> = match (drives.first(), b.is_dir || b.path.contains("/Videos/")) {
            (Some(d), true) => k::chip(&p, format!("Move to {}", d.name.trim_start_matches("USB · ")), Ch::Plain, Sz::Sm, Some(Msg::MoveTo(vec![b.path.clone()], d.mount.clone()))),
            _ => k::chip(&p, "Show", Ch::Plain, Sz::Sm, Some(Msg::Show(b.path.clone()))),
        };
        table = table.push(line_row(
            &p,
            row![
                tickbox(&p, if a.big_picked.contains(&b.path) { 2 } else { 0 }, Msg::BigTick(b.path.clone())),
                container(t(name, 13.0, p.text).wrapping(Wrapping::None)).width(Length::FillPortion(4)).clip(true),
                container(t(wher, 12.0, p.muted).wrapping(Wrapping::None)).width(Length::FillPortion(3)).clip(true),
                container(t(gb(b.size), 12.0, p.text)).width(Length::FillPortion(1)),
                container(t(scan::day(b.opened), 12.0, p.muted)).width(Length::FillPortion(1)),
                container(action).width(Length::Fixed(170.0)),
            ]
            .spacing(10.0)
            .align_y(iced::Center),
        ));
    }
    if shown.is_empty() {
        table = table.push(k::mu(&p, if a.looking { "Looking…" } else { "Nothing here." }, 12.0));
    }
    let picked: u64 = a.scan.as_ref().map(|s| s.big.iter().filter(|b| a.big_picked.contains(&b.path)).map(|b| b.size).sum()).unwrap_or(0);
    let days = a.set_u64("trashDays", 7);
    let foot = row![k::mu1::<Msg>(&p, format!("Picked {} · goes to the Trash for {days} days", gb(picked)), 12.0), k::fill(), k::chip(&p, "Move picked…", Ch::Plain, Sz::Md, (picked > 0).then_some(Msg::MovePicked)), k::chip(&p, "Put picked in the Trash", Ch::Acc, Sz::Md, (picked > 0).then_some(Msg::TrashPicked))].spacing(10.0).align_y(iced::Center);
    let s = a.scan.clone().unwrap_or_default();
    let dup_total: u64 = s.dups.iter().map(|d| d.size * d.others.len() as u64).sum();
    let mut dups = Column::new().spacing(10.0).push(column![k::h2::<Msg>(&p, format!("Copies of the same file · {}", gb(dup_total))), k::mu(&p, "Same bytes, checked byte for byte. One copy is always kept.", 12.0)].spacing(4.0));
    let mut pair = Row::new().spacing(12.0);
    let mut n = 0;
    for (i, d) in s.dups.iter().enumerate().take(8) {
        let rel = |x: &str| std::path::Path::new(x).parent().and_then(|y| y.strip_prefix(&home).ok()).map(|y| y.to_string_lossy().replace('/', " › ")).unwrap_or_default();
        let frees = d.size * d.others.len() as u64;
        let second = if d.link { format!("Keep: {} · Link the other{} instead of removing {} (both apps still work)", rel(&d.keep), if d.others.len() == 1 { "" } else { "s" }, if d.others.len() == 1 { "it" } else { "them" }) } else { format!("Keep: {}\nRemove: {}", rel(&d.keep), d.others.iter().map(|o| rel(o)).collect::<Vec<_>>().join(" · ")) };
        let card = column![
            row![tb(d.name.clone(), 13.0, p.text), t(format!("  · {} copies", d.others.len() + 1), 12.0, p.muted), k::fill(), t(format!("frees {}", gb(frees)), 12.0, p.muted)].align_y(iced::Center),
            k::para(p.muted, second, 12.0),
            row![k::fill(), k::chip(&p, if d.link { "Link them" } else { "Remove the copies" }, Ch::Plain, Sz::Sm, Some(Msg::Dup(i)))],
        ]
        .spacing(6.0);
        pair = pair.push(container(card).padding(12.0).width(Length::FillPortion(1)).style(hearth_oss_kit_a::glass_box(&p, p.text, p.panel2, p.r(10.0), Some((p.line, 1.0)))));
        n += 1;
        if n % 2 == 0 {
            dups = dups.push(std::mem::replace(&mut pair, Row::new().spacing(12.0)));
        }
    }
    if n % 2 == 1 {
        dups = dups.push(pair.push(Space::new().width(Length::FillPortion(1))));
    }
    if s.dups.is_empty() {
        dups = dups.push(k::mu(&p, "No copies found.", 12.0));
    }
    hearth_ui::arrange::parts(
        &a.describe,
        &p,
        "big",
        vec![("head", head.into()), ("table", table.into()), ("foot", foot.into()), ("dups", dups.into()), ("settings", container(scrollable(settings_column(a))).padding(k::pad(16.0, 18.0, 16.0, 18.0)).width(Length::Fixed(400.0)).height(Length::Fill).into()), ("said", k::said(&p, &a.said))],
        |ps| {
            let mid = scrollable(column![ps.take("head"), ps.take("table"), ps.take("foot"), k::gap(1.0, 12.0), ps.take("dups"), ps.take("said")].spacing(12.0).padding(k::pad(18.0, 24.0, 16.0, 24.0)));
            row![container(mid).width(Length::Fill).height(Length::Fill), ui::vline(p.line), ps.take("settings")].height(Length::Fill).into()
        },
        Msg::Describe,
    )
}

// ------------------------------------------------------------------ Settings (board 03's right, and its own page)

pub const OFTEN: [(&str, &str); 2] = [("weekly", "Weekly"), ("low", "When space runs low")];
pub const LOW: [u64; 3] = [10, 15, 20];
pub const TRASH: [(u64, &str); 3] = [(7, "7 days"), (30, "30 days"), (0, "Never")];

fn settings_column(a: &App) -> Column<'_, Msg> {
    let p = a.p;
    let auto = a.set_bool("auto", false);
    let often = a.set_str("often", "low");
    let low = a.set_u64("lowPct", 15);
    let days = a.set_u64("trashDays", 7);
    let safe = a.safe_size();
    let mut c = Column::new()
        .spacing(2.0)
        .push(k::h2::<Msg>(&p, "Clean up by itself"))
        .push(k::kv(&p, "Clean caches and the Trash", k::switch(&p, auto, Some(Msg::Set("auto", json!(!auto))))))
        .push(k::kv(&p, "How often", k::seg(&p, OFTEN.iter().map(|(v, l)| (l.to_string(), often == *v, Msg::Set("often", json!(v)))).collect())))
        .push(k::kv(&p, "Low means less than", k::seg(&p, LOW.iter().map(|v| (format!("{v}%"), low == *v, Msg::Set("lowPct", json!(v)))).collect())))
        .push(k::kv(&p, "Empty the Trash after", k::seg(&p, TRASH.iter().map(|(v, l)| (l.to_string(), days == *v, Msg::Set("trashDays", json!(v)))).collect())))
        .push(k::kv(&p, "Never while a game runs", k::switch(&p, a.set_bool("notGaming", true), Some(Msg::Set("notGaming", json!(!a.set_bool("notGaming", true)))))))
        .push(container(k::para(p.muted, "By itself it only cleans what rebuilds itself and the Trash. It tells you what it freed, and it never picks big or old files, copies, or anything left behind with saves.", 12.0)).padding(k::pad(6.0, 0.0, 0.0, 0.0)));
    c = c.push(cap(&p, "Also in"));
    for (w, x) in [("Game Mode › Quick settings › Storage", "Clean up".to_string()), ("Settings › Storage", "Open Hearth Cleanup".to_string()), ("The low space notice", format!("Clean up {}", gb(safe)))] {
        c = c.push(line_row(&p, row![t(w, 12.0, p.text), k::fill(), t(x, 11.0, p.muted)].align_y(iced::Center)));
    }
    c = c.push(cap(&p, "Leave out"));
    let leave: Vec<String> = a.set.get("leaveOut").and_then(|v| v.as_array()).map(|v| v.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
    for l in leave {
        c = c.push(line_row(&p, row![t(l.clone(), 12.0, p.text), k::fill(), k::click(t("✕", 12.0, p.muted), Some(Msg::Unleave(l)))].align_y(iced::Center)));
    }
    c.push(container(k::chip(&p, "＋ Leave a folder out", Ch::Plain, Sz::Sm, Some(Msg::LeaveOut))).padding(k::pad(8.0, 0.0, 0.0, 0.0)))
}

fn settings_page(a: &App) -> E<'_, Msg> {
    let p = a.p;
    hearth_ui::arrange::parts(&a.describe, &p, "settings", vec![("settings", container(settings_column(a)).max_width(620.0).into()), ("said", k::said(&p, &a.said))], |ps| scrollable(column![ps.take("settings"), ps.take("said")].spacing(12.0).padding(k::pad(20.0, 28.0, 20.0, 28.0))).height(Length::Fill).into(), Msg::Describe)
}

// ------------------------------------------------------------------ the controller view (board 04)

/// The rows the controller moves between on each page.
fn targets(a: &App) -> Vec<Msg> {
    match a.page {
        Page::Overview => (0..a.scan.as_ref().map(|s| s.drives.len()).unwrap_or(0)).map(Msg::Drive).chain(a.scan.as_ref().map(|s| (0..s.ideas.len()).map(Msg::Idea).collect::<Vec<_>>()).unwrap_or_default()).collect(),
        Page::Clean => a.scan.as_ref().map(|s| s.items.iter().map(|i| Msg::Tick(i.id.clone())).collect()).unwrap_or_default(),
        Page::Big => a.shown_big().iter().map(|b| Msg::BigTick(b.path.clone())).collect(),
        Page::Settings => vec![
            Msg::Set("auto", json!(!a.set_bool("auto", false))),
            Msg::Set("often", json!("")),
            Msg::Set("lowPct", json!(0)),
            Msg::Set("trashDays", json!(1)),
            Msg::Set("notGaming", json!(!a.set_bool("notGaming", true))),
        ],
    }
}

pub fn pad_press(a: &mut App, b: crate::pad::Button) -> Task<Msg> {
    use crate::pad::Button as P;
    crate::pad::ctrl_used();
    let mut t = Task::none();
    if !a.pad && !a.pad_fixed {
        t = crate::set_look(a, true);
    }
    if !a.pad {
        return t;
    }
    let n = targets(a).len();
    let r = match b {
        P::Up => {
            a.focus = a.focus.saturating_sub(1);
            hearth_ui::follow::follow()
        }
        P::Down => {
            if n > 0 {
                a.focus = (a.focus + 1).min(n - 1);
            }
            hearth_ui::follow::follow()
        }
        P::Lb | P::Rb => {
            let i = PAGES.iter().position(|x| x.0 == a.page).unwrap_or(0) as i32 + if b == P::Rb { 1 } else { -1 };
            let next = PAGES[i.rem_euclid(PAGES.len() as i32) as usize].0;
            crate::update(a, Msg::Go(next))
        }
        P::B => {
            if a.pop.is_some() {
                a.pop = None;
                Task::none()
            } else {
                crate::update(a, Msg::Go(Page::Overview))
            }
        }
        P::A => match targets(a).get(a.focus).cloned() {
            Some(Msg::Set(k, _)) if a.page == Page::Settings && k != "auto" && k != "notGaming" => step_setting(a, k, 1),
            Some(m) => crate::update(a, m),
            None => Task::none(),
        },
        P::Left | P::Right if a.page == Page::Settings => match targets(a).get(a.focus).cloned() {
            Some(Msg::Set(k, _)) if k != "auto" && k != "notGaming" => step_setting(a, k, if b == P::Right { 1 } else { -1 }),
            _ => Task::none(),
        },
        // ⧉ closes the app from its controller view (the owner, Dec 1: "need a button that closes them")
        P::View => crate::update(a, Msg::WClose),
        P::X => match a.page {
            Page::Clean => {
                let it = a.scan.as_ref().and_then(|s| s.items.get(a.focus).cloned());
                match it {
                    Some(i) if !i.saves.is_empty() => crate::update(a, Msg::KeepSaves(i.id)),
                    Some(i) if i.how == How::EmptyTrash => crate::update(a, Msg::LookInside),
                    _ => Task::none(),
                }
            }
            Page::Big => match a.shown_big().get(a.focus).cloned() {
                Some(b) => crate::update(a, Msg::Show(b.path)),
                None => Task::none(),
            },
            _ => Task::none(),
        },
        P::Y => match a.page {
            Page::Overview => crate::update(a, Msg::Go(Page::Clean)),
            Page::Clean => crate::update(a, Msg::Clean),
            Page::Big => crate::update(a, Msg::TrashPicked),
            Page::Settings => Task::none(),
        },
        _ => Task::none(),
    };
    Task::batch([t, r])
}

fn step_setting(a: &mut App, k: &'static str, by: i32) -> Task<Msg> {
    let v = match k {
        "often" => {
            let i = OFTEN.iter().position(|x| x.0 == a.set_str("often", "low")).unwrap_or(1) as i32;
            json!(OFTEN[(i + by).rem_euclid(2) as usize].0)
        }
        "lowPct" => {
            let i = LOW.iter().position(|x| *x == a.set_u64("lowPct", 15)).unwrap_or(1) as i32;
            json!(LOW[(i + by).rem_euclid(3) as usize])
        }
        _ => {
            let i = TRASH.iter().position(|x| x.0 == a.set_u64("trashDays", 7)).unwrap_or(0) as i32;
            json!(TRASH[(i + by).rem_euclid(3) as usize].0)
        }
    };
    crate::update(a, Msg::Set(k, v))
}

fn big_row<'a>(p: &Pal, sel: bool, inner: impl Into<E<'a, Msg>>) -> E<'a, Msg> {
    let bg = if sel { Pal::mix(p.panel, p.accent, 0.16) } else { Pal::mix(p.panel, Color::BLACK, 0.12) };
    let line = if sel { Some((p.accent, 2.5)) } else { None };
    let r: E<'a, Msg> = container(inner).padding(k::pad(0.0, 20.0, 0.0, 20.0)).center_y(Length::Fixed(58.0)).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, bg, p.r(12.0), line)).into();
    // the page scrolls to the item the controller is on (hearth_ui::follow)
    if sel { hearth_ui::follow::focused(r) } else { r }
}

/// The controller view's page, which scrolls with the controller.
pub const PAD_PAGE: &str = "cleanup-pad-page";

fn sep<'a>(p: &Pal, s: String) -> E<'a, Msg> {
    container(tb(s.to_uppercase(), 13.0, p.accent)).padding(k::pad(10.0, 4.0, 4.0, 4.0)).into()
}

fn tile<'a>(p: &Pal, lit: bool, inner: impl Into<E<'a, Msg>>) -> E<'a, Msg> {
    let bg = if lit { Pal::mix(p.panel, p.accent, 0.14) } else { p.panel };
    container(inner).padding(22.0).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, bg, p.r(18.0), Some((if lit { p.accent } else { p.line }, 1.0)))).into()
}

fn lbl<'a>(p: &Pal, s: &str) -> E<'a, Msg> {
    tb(s.to_uppercase(), 13.0, p.muted).into()
}

fn btn_hint<'a>(p: &Pal, b: &str, w: &str, acc: bool) -> E<'a, Msg> {
    let bg = if acc { p.accent } else { k::rgb("#f1e9e2") };
    let d = if b.len() > 1 { container(tb(b.to_string(), 12.0, p.ink)).padding(k::pad(4.0, 8.0, 4.0, 8.0)).style(hearth_oss_kit_a::glass_box(&p, p.text, bg, 7.0, None)) } else { container(tb(b.to_string(), 13.0, p.ink)).center_x(Length::Fixed(28.0)).center_y(Length::Fixed(28.0)).style(hearth_oss_kit_a::glass_box(&p, p.ink, bg, 14.0, None)) };
    row![d, t(w.to_string(), 15.0, p.text)].spacing(8.0).align_y(iced::Center).into()
}

fn pad_view(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let d = this_drive(a).unwrap_or_default();
    let s = a.scan.clone().unwrap_or_default();
    let mut tabs = Row::new().spacing(4.0).align_y(iced::Center).push(btn_hint(&p, "LB", "", false));
    for (pg, name) in PAGES {
        let on = pg == a.page;
        tabs = tabs.push(container(if on { tb(name, 17.0, p.ink) } else { t(name, 17.0, p.muted) }).padding(k::pad(9.0, 18.0, 9.0, 18.0)).style(hearth_oss_kit_a::glass_box(&p, p.ink, if on { p.accent } else { Color::TRANSPARENT }, p.r(12.0), None)));
    }
    tabs = tabs.push(btn_hint(&p, "RB", "", false));
    let head = row![
        k::mark::<Msg>("CL", k::rgb("#6ad1b5"), k::rgb("#2a8f7a"), 44.0),
        column![tb("Hearth Cleanup", 30.0, p.text), t(format!("{} · {} {} · {}% full", s.device, d.kind, if d.kind.contains("NVMe") || d.kind.contains("SSD") { "" } else { "drive" }, d.pct()).replace("  ", " "), 15.0, p.muted)].spacing(2.0),
        k::fill(),
        tabs,
    ]
    .spacing(16.0)
    .align_y(iced::Center);
    let toast: E<'_, Msg> = if a.toast {
        container(row![btn_hint(&p, "A", "", true), t("A controller was found: Hearth Cleanup switched to its controller view · the mouse or touch switches back", 15.0, p.text)].spacing(4.0).align_y(iced::Center)).padding(k::pad(12.0, 18.0, 12.0, 18.0)).style(hearth_oss_kit_a::glass_box(&p, p.text, Pal::mix(p.panel, p.accent, 0.12), p.r(14.0), Some((Pal::mix(p.line, p.accent, 0.4), 1.0)))).into()
    } else {
        Space::new().height(Length::Fixed(1.0)).into()
    };
    let picked = a.picked_size();
    let (left, right, hints): (E<'_, Msg>, E<'_, Msg>, Vec<(&str, &str, bool)>) = match a.page {
        Page::Clean => {
            let mut c = Column::new().spacing(6.0);
            let mut i = 0usize;
            for g in [Group::Caches, Group::Trash, Group::Left, Group::Bigger] {
                let items: Vec<&scan::Item> = s.items.iter().filter(|x| x.group == g).collect();
                if items.is_empty() {
                    continue;
                }
                let total: u64 = items.iter().map(|x| x.size).sum();
                let word = match g {
                    Group::Left => "Left behind by removed games · check".to_string(),
                    Group::Bigger => "Bigger things you decide on".to_string(),
                    _ => format!("{} · {}", g.title(), gb(total)),
                };
                c = c.push(sep(&p, word));
                for it in items {
                    let on = a.picked.contains(&it.id);
                    let extra = if !it.saves.is_empty() { format!("{} · X keeps the saves", gb(it.size)) } else { gb(it.size) };
                    let label = it.label.replace("Proton prefix of ", "").replace(" (last used", " · last used").replace(") ·", " ·");
                    let label = if it.saves.is_empty() { it.label.clone() } else { label };
                    c = c.push(big_row(&p, a.focus == i, row![k::switch::<Msg>(&p, on, None), t(label, 19.0, p.text).wrapping(Wrapping::None), k::fill(), t(extra, 16.0, p.muted)].spacing(16.0).align_y(iced::Center)));
                    i += 1;
                }
            }
            let after = if d.total > 0 { 100 * d.used().saturating_sub(picked) / d.total } else { 0 };
            let r = column![
                tile(&p, true, column![lbl(&p, "Picked"), tb(gb(picked), 44.0, p.text), t(format!("{}% full → {}% · caches go now, your things to the Trash for {} days", d.pct(), after, a.set_u64("trashDays", 7)), 15.0, p.muted), big_button(&p, &format!("Clean up {}", gb(picked)))].spacing(8.0)),
                tile(&p, false, column![lbl(&p, "This drive"), drive_stack(&p, &s, 46.0), t(s.ideas.first().map(|i| format!("{} · frees {}", i.title, gb(i.frees))).unwrap_or_default(), 15.0, p.muted)].spacing(10.0)),
                container(tile(&p, false, column![lbl(&p, "Never touched"), safe_lines(&p, &["Saves and settings", "The Hearth OS you can go back to", "Your files unless you pick them", "Never while a game runs"])].spacing(12.0))).height(Length::Fill),
            ]
            .spacing(18.0);
            (scrollable(c).id(iced::widget::Id::new(PAD_PAGE)).into(), r.into(), vec![("A", "On / off", true), ("B", "Back", false), ("X", "Look inside", false), ("Y", "Clean up", false), ("LB RB", "Pages", false), ("⧉", "Close", false)])
        }
        Page::Overview => {
            let mut c = Column::new().spacing(6.0);
            c = c.push(tile(&p, false, column![lbl(&p, &format!("{} · {}% full", d.name, d.pct())), drive_stack(&p, &s, 46.0), t(format!("{} free of {}", gb(d.free), gb(d.total)), 15.0, p.muted)].spacing(10.0)));
            c = c.push(sep(&p, "Drives".into()));
            let mut i = 0;
            for (j, dr) in s.drives.iter().enumerate() {
                c = c.push(big_row(&p, a.focus == i, row![t(dr.name.clone(), 19.0, p.text), k::fill(), t(format!("{}% full · {} free", dr.pct(), gb(dr.free)), 16.0, if j == a.drive { p.accent } else { p.muted })].spacing(16.0).align_y(iced::Center)));
                i += 1;
            }
            if !s.ideas.is_empty() {
                c = c.push(sep(&p, "Ideas".into()));
            }
            for idea in &s.ideas {
                c = c.push(big_row(&p, a.focus == i, row![t(idea.title.clone(), 19.0, p.text), k::fill(), t(format!("frees {}", gb(idea.frees)), 16.0, p.muted)].spacing(16.0).align_y(iced::Center)));
                i += 1;
            }
            let mut lately = Column::new().spacing(6.0).push(lbl(&p, "What filled up lately"));
            for l in s.lately.iter().take(4) {
                lately = lately.push(row![t(l.name.clone(), 17.0, p.text), k::fill(), tb(format!("+{}", gb(l.grew)), 17.0, p.text)]);
            }
            let r = column![tile(&p, true, column![lbl(&p, "Can go safely"), tb(gb(a.safe_size()), 44.0, p.text), big_button(&p, "See the list")].spacing(8.0)), container(tile(&p, false, lately)).height(Length::Fill)].spacing(18.0);
            (scrollable(c).id(iced::widget::Id::new(PAD_PAGE)).into(), r.into(), vec![("A", "Select", true), ("B", "Back", false), ("Y", "Clean up", false), ("LB RB", "Pages", false), ("⧉", "Close", false)])
        }
        Page::Big => {
            let mut c = Column::new().spacing(6.0);
            for (i, b) in a.shown_big().iter().enumerate() {
                let name = std::path::Path::new(&b.path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                c = c.push(big_row(&p, a.focus == i, row![k::switch::<Msg>(&p, a.big_picked.contains(&b.path), None), t(name, 19.0, p.text).wrapping(Wrapping::None), k::fill(), t(format!("{} · {}", gb(b.size), scan::day(b.opened)), 16.0, p.muted)].spacing(16.0).align_y(iced::Center)));
            }
            let pk: u64 = s.big.iter().filter(|b| a.big_picked.contains(&b.path)).map(|b| b.size).sum();
            let r = column![tile(&p, true, column![lbl(&p, "Picked"), tb(gb(pk), 44.0, p.text), t(format!("to the Trash for {} days", a.set_u64("trashDays", 7)), 15.0, p.muted), big_button(&p, "Put picked in the Trash")].spacing(8.0))].spacing(18.0);
            (scrollable(c).id(iced::widget::Id::new(PAD_PAGE)).into(), r.into(), vec![("A", "On / off", true), ("B", "Back", false), ("X", "Show", false), ("Y", "To the Trash", false), ("LB RB", "Pages", false), ("⧉", "Close", false)])
        }
        Page::Settings => {
            let rows: Vec<(String, String)> = vec![
                ("Clean caches and the Trash by itself".into(), if a.set_bool("auto", false) { "On".into() } else { "Off".into() }),
                ("How often".into(), OFTEN.iter().find(|x| x.0 == a.set_str("often", "low")).map(|x| x.1).unwrap_or("When space runs low").into()),
                ("Low means less than".into(), format!("{}%", a.set_u64("lowPct", 15))),
                ("Empty the Trash after".into(), TRASH.iter().find(|x| x.0 == a.set_u64("trashDays", 7)).map(|x| x.1).unwrap_or("7 days").into()),
                ("Never while a game runs".into(), if a.set_bool("notGaming", true) { "On".into() } else { "Off".into() }),
            ];
            let mut c = Column::new().spacing(6.0);
            for (i, (l, v)) in rows.into_iter().enumerate() {
                c = c.push(big_row(&p, a.focus == i, row![t(l, 19.0, p.text), k::fill(), t(if i == 0 || i == 4 { v } else { format!("◀ {v} ▶") }, 17.0, p.accent)].spacing(16.0).align_y(iced::Center)));
            }
            let r = column![tile(&p, false, column![lbl(&p, "By itself"), t("It only cleans what rebuilds itself and the Trash, and tells you what it freed.", 16.0, p.muted)].spacing(10.0))].spacing(18.0);
            (scrollable(c).id(iced::widget::Id::new(PAD_PAGE)).into(), r.into(), vec![("A", "Change", true), ("B", "Back", false), ("◀ ▶", "Change", false), ("LB RB", "Pages", false), ("⧉", "Close", false)])
        }
    };
    let mut hint_row = Row::new().spacing(22.0).align_y(iced::Center);
    for (b, w, acc) in hints {
        hint_row = hint_row.push(btn_hint(&p, b, w, acc));
    }
    let foot = container(hint_row).padding(k::pad(0.0, 40.0, 0.0, 40.0)).center_y(Length::Fixed(64.0)).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, Pal::mix(p.bg, Color::BLACK, 0.5), 0.0, None));
    let credit = container(row![k::fill(), t("Hearth Cleanup · ", 10.0, p.muted), tb("the controller view, on a handheld or a TV: switches by itself when a controller is used", 10.0, p.muted), t(" · in Game Mode too", 10.0, p.muted)]).padding(k::pad(0.0, 24.0, 4.0, 24.0));
    let body = column![
        container(head).padding(k::pad(30.0, 48.0, 0.0, 48.0)),
        container(row![k::fill(), toast]).padding(k::pad(12.0, 48.0, 0.0, 48.0)),
        row![container(left).width(Length::FillPortion(11)).height(Length::Fill), container(right).width(Length::FillPortion(7)).height(Length::Fill)].spacing(32.0).padding(k::pad(16.0, 48.0, 12.0, 48.0)).height(Length::Fill),
        credit,
        foot,
    ];
    let said: E<'_, Msg> = if a.said.is_empty() { Space::new().height(Length::Fixed(0.0)).into() } else { container(k::said(&p, &a.said)).padding(k::pad(0.0, 48.0, 8.0, 48.0)).into() };
    container(column![container(body).height(Length::Fill), said]).width(Length::Fill).height(Length::Fill).style(ui::boxed(p.bg, 0.0, None)).into()
}

fn big_button<'a>(p: &Pal, label: &str) -> E<'a, Msg> {
    container(row![btn_hint(p, "Y", "", false), tb(label.to_string(), 18.0, p.ink)].spacing(4.0).align_y(iced::Center)).center_x(Length::Fill).center_y(Length::Fixed(54.0)).style(hearth_oss_kit_a::glass_box(&p, p.ink, p.accent, p.r(12.0), None)).into()
}

fn safe_lines<'a>(p: &Pal, lines: &[&str]) -> E<'a, Msg> {
    let mut c = Column::new().spacing(8.0);
    for l in lines {
        c = c.push(row![dot(k::GREEN), t(l.to_string(), 17.0, p.text)].spacing(10.0).align_y(iced::Center));
    }
    c.into()
}

/// The drive as a labelled bar: games, your files, caches, other.
fn drive_stack<'a>(p: &Pal, s: &scan::Scan, h: f32) -> E<'a, Msg> {
    let d = s.drives.first().cloned().unwrap_or_default();
    let get = |id: &str| s.blocks.iter().find(|b| b.id == id).map(|b| b.size).unwrap_or(0);
    let (g, f, c) = (get("games"), get("files"), get("caches") + get("trash"));
    let other = d.used().saturating_sub(g + f + c);
    stack_bar(p, vec![(format!("Games {}", gb(g)), g, k::PINK), ("Files".into(), f, k::GREEN), (String::new(), c, k::YELLOW), ("Other".into(), other, k::rgb("#9a8f86"))], d.total, h)
}

// ------------------------------------------------------------------ the window

fn pop_box(a: &App) -> Option<E<'_, Msg>> {
    let p = a.p;
    Some(match a.pop.clone()? {
        Pop::MoveTo(paths) => {
            let drives = other_drives(a);
            let size: u64 = paths.iter().map(|x| a.scan.as_ref().and_then(|s| s.big.iter().find(|b| &b.path == x)).map(|b| b.size).unwrap_or(0)).sum();
            let mut opts: Vec<(String, bool, Msg)> = drives.iter().filter(|d| d.free > size).map(|d| (format!("{} · {} free", d.name, gb(d.free)), false, Msg::MoveTo(paths.clone(), d.mount.clone()))).collect();
            if opts.is_empty() {
                opts.push(("No other drive has room".into(), false, Msg::Close));
            }
            k::chooser(&p, format!("Move {} thing{} to", paths.len(), if paths.len() == 1 { "" } else { "s" }), opts, Msg::Close)
        }
        Pop::Sure => ui::dialog_box(&p, 420.0, column![k::h2::<Msg>(&p, format!("Clean up {}?", gb(a.picked_size()))), row![k::fill(), k::chip(&p, "Cancel", Ch::Plain, Sz::Md, Some(Msg::Close)), k::chip(&p, "Clean up", Ch::Acc, Sz::Md, Some(Msg::Clean))].spacing(8.0)].spacing(12.0)),
    })
}

pub fn view(a: &App) -> E<'_, Msg> {
    let p = a.p;
    studio_values(a);
    if a.pad {
        let v = pad_view(a);
        return match pop_box(a) {
            Some(d) => ui::dialog(v, d, Some(Msg::Close)),
            None => v,
        };
    }
    let body = match a.page {
        Page::Overview => overview(a),
        Page::Clean => clean_page(a),
        Page::Big => big_page(a),
        Page::Settings => settings_page(a),
    };
    let mut body = hearth_ui::arrange::parts(&a.describe, &p, "window", vec![("body", body)], |ps| ps.take("body"), Msg::Describe);
    if let Some(d) = pop_box(a) {
        body = ui::dialog(body, d, Some(Msg::Close));
    }
    let tabs = k::seg(&p, PAGES.iter().map(|(pg, n)| (n.to_string(), *pg == a.page, Msg::Go(*pg))).collect());
    let line = match a.page {
        Page::Overview => "· What's filling your drives, and what can safely go",
        Page::Clean | Page::Big | Page::Settings => "",
    };
    let line = if line.is_empty() { format!("· {}", this_drive(a).map(|d| d.name).unwrap_or_else(|| "This PC".into())) } else { line.to_string() };
    let bar = k::Bar {
        letters: "CL",
        from: k::rgb("#6ad1b5"),
        to: k::rgb("#2a8f7a"),
        title: "Hearth Cleanup",
        line,
        middle: None,
        right: vec![tabs],
        msgs: TitleMsgs { drag: Msg::Drag, maximize: Msg::Max, minimize: Some(Msg::Min), close: Msg::WClose },
        open: Msg::Describe(hearth_ui::describe::DMsg::Open),
    };
    let credit = match a.page {
        Page::Overview => ("Hearth Cleanup", "see what's filling every drive and free space safely · a Hearth Store app"),
        Page::Clean => ("Hearth Cleanup", "a list first, safe things picked, the rest yours to decide · nothing that can't be undone without asking"),
        _ => ("Hearth Cleanup", "big and old files, copies of the same file, and cleaning by itself when space runs low · a Hearth Store app"),
    };
    k::window(&p, &a.describe, bar, body, credit, Msg::Resize, Msg::Describe)
}

// ------------------------------------------------------------------ made of blocks

use hearth_ui::blocks::{bl, bls, PageDef};
pub const BLOCKS: &[PageDef] = &[
    PageDef { id: "window", title: "Hearth Cleanup", blocks: &[bls("body", "The page", 0, 0, 12, 12)] },
    PageDef {
        id: "overview",
        title: "Overview",
        blocks: &[bl("drives", "Drives, last cleaned, never touched", 0, 0, 3, 12), bl("head", "How full and Clean up", 3, 0, 6, 1), bl("map", "What fills it", 3, 1, 6, 8), bl("totals", "What can go", 3, 9, 6, 2), bl("right", "Lately, at this rate, ideas", 9, 0, 3, 12), bl("said", "What happened", 3, 11, 6, 1)],
    },
    PageDef { id: "clean", title: "Clean up", blocks: &[bl("head", "How much and Clean up", 0, 0, 8, 1), bl("left", "Caches and the Trash", 0, 1, 4, 10), bl("right", "Left behind and bigger things", 4, 1, 4, 10), bl("how", "How it cleans, never, last time", 8, 0, 4, 12), bl("said", "What happened", 0, 11, 8, 1)] },
    PageDef { id: "big", title: "Big and old files", blocks: &[bl("head", "Tabs", 0, 0, 8, 1), bl("table", "Big files", 0, 1, 8, 5), bl("foot", "Move and Trash", 0, 6, 8, 1), bl("dups", "Copies of the same file", 0, 7, 8, 4), bl("settings", "Clean up by itself, also in, leave out", 8, 0, 4, 12), bl("said", "What happened", 0, 11, 8, 1)] },
    PageDef { id: "settings", title: "Settings", blocks: &[bl("settings", "Settings", 0, 0, 12, 11), bl("said", "What happened", 0, 11, 12, 1)] },
];

use hearth_ui::studio::{tile as stile, Kit};
pub const KIT: Kit = Kit {
    name: "Hearth Cleanup",
    buttons: &[stile("clean", "Clean up", G::Check), stile("look", "Look again", G::Search), stile("trash", "Put picked in the Trash", G::Close), stile("put-back", "Put them back", G::Update), stile("overview", "Overview", G::Grid), stile("list", "The list", G::List)],
    panes: &[],
    info: &[stile("free", "Free on This PC", G::Pulse), stile("can-go", "Can go safely", G::Check), stile("picked", "Picked", G::List)],
    pane_page: "window",
    bars: &[],
    menus: &[],
};

pub fn block_action(id: &str) -> Option<Msg> {
    Some(match id {
        "clean" => Msg::Clean,
        "look" => Msg::Look,
        "trash" => Msg::TrashPicked,
        "put-back" => Msg::PutBack,
        "overview" => Msg::Go(Page::Overview),
        "list" => Msg::Go(Page::Clean),
        _ => return None,
    })
}

fn studio_values(a: &App) {
    let free = this_drive(a).map(|d| gb(d.free)).unwrap_or_default();
    a.describe.values(vec![("free", free), ("can-go", gb(a.safe_size())), ("picked", gb(a.picked_size()))]);
}

#[test]
fn cleanup_card_stays_solid_when_glass_is_off() {
    let mut p = hearth_ui::theme::load();
    p.bg.a = 1.0;
    p.panel.a = 1.0;
    let style = hearth_oss_kit_a::glass_box(&p, p.text, p.panel, 12.0, Some((p.line, 1.0)))(&iced::Theme::Dark);
    assert_eq!(style.background, Some(iced::Background::Color(p.panel)));
    assert_eq!(style.border.color, p.line);
    assert_eq!(style.border.width, 1.0);
}
