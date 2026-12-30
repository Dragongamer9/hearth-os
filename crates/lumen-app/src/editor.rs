//! Small UTF-8-safe text field for locations and searches. Cursor and anchor are byte boundaries.
use crate::{Align, AppPalette, Canvas, Fonts, Keysym, Weight};

#[derive(Debug, Clone, PartialEq)]
pub struct Editor {
    pub text: String,
    cursor: usize,
    anchor: usize,
}

impl Editor {
    pub fn new(text: String) -> Self {
        let cursor = text.len();
        Self { text, cursor, anchor: 0 }
    }

    /// The whole text is unselected and the caret follows it.
    pub fn at_end(text: String) -> Self {
        let cursor = text.len();
        Self { text, cursor, anchor: cursor }
    }

    /// A file name with its stem selected, so typing keeps the extension.
    pub fn stem_selected(text: String) -> Self {
        let cursor = text.rfind('.').filter(|i| *i > 0).unwrap_or(text.len());
        Self { text, cursor, anchor: 0 }
    }

    pub fn selection(&self) -> std::ops::Range<usize> {
        self.cursor.min(self.anchor)..self.cursor.max(self.anchor)
    }

    pub fn selected_text(&self) -> &str { &self.text[self.selection()] }

    /// The caret's byte offset.
    pub fn cursor(&self) -> usize { self.cursor }

    pub fn insert(&mut self, text: &str) {
        let text: String = text.chars().filter(|c| !c.is_control()).collect();
        let range = self.selection();
        self.cursor = range.start + text.len();
        self.text.replace_range(range, &text);
        self.anchor = self.cursor;
    }

    fn previous(&self) -> usize {
        self.text[..self.cursor].char_indices().next_back().map_or(0, |(i, _)| i)
    }

    fn next(&self) -> usize {
        self.text[self.cursor..].chars().next().map_or(self.cursor, |c| self.cursor + c.len_utf8())
    }

    pub fn key(&mut self, key: Keysym, ctrl: bool, shift: bool) {
        match key {
            Keysym::a | Keysym::A if ctrl => { self.anchor = 0; self.cursor = self.text.len(); }
            Keysym::BackSpace | Keysym::Delete => {
                if self.cursor == self.anchor {
                    self.anchor = if key == Keysym::BackSpace { self.previous() } else { self.next() };
                }
                self.insert("");
            }
            Keysym::Left | Keysym::Right | Keysym::Home | Keysym::End => {
                self.cursor = match key {
                    Keysym::Home => 0,
                    Keysym::End => self.text.len(),
                    Keysym::Left if !shift && self.cursor != self.anchor => self.selection().start,
                    Keysym::Right if !shift && self.cursor != self.anchor => self.selection().end,
                    Keysym::Left => self.previous(),
                    _ => self.next(),
                };
                if !shift { self.anchor = self.cursor; }
            }
            _ => {}
        }
    }

    /// Draw a bounded field, horizontally following the caret on long paths.
    pub fn draw(&self, c: &mut Canvas, f: &Fonts, p: &AppPalette, x: f32, w: f32) {
        self.draw_at(c, f, p, x, 8.0, w);
    }

    /// `draw` for a field that isn't in the toolbar row.
    pub fn draw_at(&self, c: &mut Canvas, f: &Fonts, p: &AppPalette, x: f32, y: f32, w: f32) {
        { c.rounded_rect(x, y, w, 36.0, 18.0, p.surface_container_highest); c.rounded_rect_outline(x, y, w, 36.0, 18.0, 1.0, p.outline_variant) };
        c.rounded_rect_outline(x, y, w, 36.0, 18.0, 2.0, p.primary);
        let (band, line) = (y + 8.0, y + 18.0);
        let available = (w - 32.0).max(1.0);
        let width = |s: &str| Canvas::text_width(f, s, 13.0, Weight::Regular);
        let mut start = 0;
        while start < self.cursor && width(&self.text[start..self.cursor]) > available - 2.0 {
            start += self.text[start..].chars().next().unwrap().len_utf8();
        }
        let mut end = start;
        for (i, ch) in self.text[start..].char_indices() {
            let next = start + i + ch.len_utf8();
            if width(&self.text[start..next]) > available { break; }
            end = next;
        }
        let selection = self.selection();
        let a = selection.start.max(start).min(end);
        let b = selection.end.max(start).min(end);
        if a < b {
            c.rounded_rect(x + 16.0 + width(&self.text[start..a]), band, width(&self.text[a..b]), 20.0, 2.0, p.secondary_container);
        }
        if a < b {
            c.text(f, &self.text[start..a], x + 16.0, line, 13.0, Weight::Regular, Align::Start, p.on_surface);
            c.text(f, &self.text[a..b], x + 16.0 + width(&self.text[start..a]), line, 13.0, Weight::Regular, Align::Start, p.on_secondary_container);
            c.text(f, &self.text[b..end], x + 16.0 + width(&self.text[start..b]), line, 13.0, Weight::Regular, Align::Start, p.on_surface);
        } else {
            c.text(f, &self.text[start..end], x + 16.0, line, 13.0, Weight::Regular, Align::Start, p.on_surface);
        }
        let caret = width(&self.text[start..self.cursor]);
        c.rounded_rect(x + 16.0 + caret, band, 1.5, 20.0, 0.0, p.primary);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn select_replace_move_delete_unicode_and_paste() {
        let mut e = Editor::new("/old/path".into());
        e.insert("/tmp/é猫");
        e.key(Keysym::Left, false, false);
        e.key(Keysym::BackSpace, false, false);
        assert_eq!(e.text, "/tmp/猫");
        e.key(Keysym::Delete, false, false);
        assert_eq!(e.text, "/tmp/");
        e.insert("new\n\r\0");
        assert_eq!(e.text, "/tmp/new");
        e.key(Keysym::Home, false, false);
        e.key(Keysym::Right, false, true);
        assert_eq!(e.selected_text(), "/");
        e.key(Keysym::a, true, false);
        e.key(Keysym::BackSpace, false, false);
        assert_eq!(e.text, "");
    }

    #[test]
    fn at_end_keeps_typing_after_the_text() {
        let mut e = Editor::at_end("ab".into());
        e.insert("c");
        assert_eq!(e.text, "abc");
    }
}
