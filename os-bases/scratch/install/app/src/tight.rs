//! The big titles, their letters a little closer together (the page's letter-spacing, which iced's own text doesn't have): the line is
//! shaped whole first, so each letter is where the font puts it, and then moved by its share.

use crate::Msg;
use iced::advanced::layout::{self, Layout};
use iced::advanced::text::{self, Paragraph as _, Renderer as _};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer};
use iced::{Color, Element, Font, Length, Pixels, Point, Rectangle, Renderer, Size, Theme};

type Paragraph = <Renderer as text::Renderer>::Paragraph;

pub struct Title {
    words: String,
    size: f32,
    font: Font,
    color: Color,
    line: f32,
    /// Added after each letter, in parts of the size (-0.015: the page's -.015em).
    space: f32,
    middle: bool,
}

pub fn title<'a>(words: impl Into<String>, size: f32, font: Font, color: Color, line: f32, space: f32, middle: bool) -> Element<'a, Msg> {
    Element::new(Title { words: words.into(), size, font, color, line, space, middle })
}

impl Title {
    fn text<'t>(&self, s: &'t str) -> text::Text<&'t str, Font> {
        text::Text { content: s, bounds: Size::INFINITE, size: Pixels(self.size), line_height: text::LineHeight::Relative(self.line), font: self.font, align_x: text::Alignment::Left, align_y: iced::alignment::Vertical::Top, shaping: text::Shaping::Advanced, wrapping: text::Wrapping::None }
    }

    /// Where each letter of one line goes, and how wide it is altogether.
    fn letters(&self, line: &str) -> (Vec<(String, f32)>, f32) {
        let p = Paragraph::with_text(self.text(line));
        let step = self.space * self.size;
        let at: Vec<(String, f32)> = line.chars().enumerate().map(|(i, c)| (c.to_string(), p.grapheme_position(0, i).map(|q| q.x).unwrap_or(0.0) + i as f32 * step)).collect();
        // (letters that make one sign together, or are written the other way, are left as the font has them)
        let whole = p.min_bounds().width;
        if !line.is_ascii() || at.windows(2).any(|w| w[1].1 < w[0].1) {
            return (vec![(line.to_string(), 0.0)], whole);
        }
        (at, (whole + (line.chars().count().max(1) - 1) as f32 * step).max(0.0))
    }

    /// The lines as they fit in `room`: broken where the words say so, and between words.
    fn lines(&self, room: f32) -> Vec<(Vec<(String, f32)>, f32)> {
        let mut out = Vec::new();
        for part in self.words.split('\n') {
            let mut now = String::new();
            for w in part.split_whitespace() {
                let more = if now.is_empty() { w.to_string() } else { format!("{now} {w}") };
                if !now.is_empty() && self.letters(&more).1 > room {
                    out.push(self.letters(&now));
                    now = w.to_string();
                } else {
                    now = more;
                }
            }
            out.push(self.letters(&now));
        }
        out
    }
}

#[derive(Default)]
struct Laid {
    key: String,
    /// Each letter, and where.
    at: Vec<(String, Point)>,
    size: Size,
}

impl Widget<Msg, Theme, Renderer> for Title {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Laid>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Laid::default())
    }
    fn layout(&mut self, tree: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        let laid = tree.state.downcast_mut::<Laid>();
        let room = limits.max().width;
        let key = format!("{}|{}|{:?}|{}|{}|{room}", self.words, self.size, self.font, self.line, self.space);
        if laid.key != key {
            let lines = self.lines(room);
            let wide = lines.iter().map(|l| l.1).fold(0.0, f32::max).ceil();
            let high = self.size * self.line;
            laid.at = lines.iter().enumerate().flat_map(|(n, (l, w))| {
                let left = if self.middle { (wide - w) / 2.0 } else { 0.0 };
                l.iter().map(move |(c, x)| (c.clone(), Point::new(left + x, n as f32 * high)))
            }).collect();
            laid.size = Size::new(wide, high * lines.len() as f32);
            laid.key = key;
        }
        layout::Node::new(limits.resolve(Length::Shrink, Length::Shrink, laid.size))
    }
    fn draw(&self, tree: &Tree, renderer: &mut Renderer, _: &Theme, _: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, viewport: &Rectangle) {
        let b = layout.bounds();
        for (c, p) in &tree.state.downcast_ref::<Laid>().at {
            if c != " " {
                let t = self.text(c);
                let t = text::Text { content: c.clone(), bounds: Size::new(b.width.max(self.size * 2.0), self.size * self.line), size: t.size, line_height: t.line_height, font: t.font, align_x: t.align_x, align_y: t.align_y, shaping: t.shaping, wrapping: t.wrapping };
                renderer.fill_text(t, Point::new(b.x + p.x, b.y + p.y), self.color, *viewport);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_title(words: &str, space: f32) -> Title {
        Title { words: words.into(), size: 46.0, font: hearth_ui::ui::weight(iced::font::Weight::ExtraBold), color: Color::WHITE, line: 1.05, space, middle: false }
    }

    #[test]
    fn a_titles_letters_are_closer_together_by_the_pages_measure() {
        let words = "Choose a drive";
        let (plain, w0) = a_title(words, 0.0).letters(words);
        let (close, w1) = a_title(words, -0.015).letters(words);
        let n = words.len() as f32 - 1.0;
        assert_eq!(plain.len(), words.len());
        assert!((w0 - w1 - n * 0.69).abs() < 0.01, "{w0} {w1}");
        assert!((plain[5].1 - close[5].1 - 5.0 * 0.69).abs() < 0.01);
    }

    #[test]
    fn a_long_title_goes_on_the_next_line_between_words() {
        let t = a_title("Erase Samsung SSD 980 PRO 1TB?", -0.015);
        assert_eq!(t.lines(2000.0).len(), 1);
        let l = t.lines(400.0);
        assert!(l.len() > 1 && l.iter().all(|x| x.1 <= 400.0), "{:?}", l.iter().map(|x| x.1).collect::<Vec<_>>());
        assert_eq!(a_title("Your PC,\nready to play.", -0.025).lines(2000.0).len(), 2);
        assert_eq!(a_title("Привет", -0.015).letters("Привет").0.len(), 1, "left as the font has it");
    }
}
