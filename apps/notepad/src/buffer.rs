//! The text being edited, without any drawing: UTF-8 safe editing with undo,
//! word wrapping, and reading and writing files.
use std::{fs, io::{self, Write}, ops::Range, path::Path};

const UNDO_LIMIT: usize = 5000;

/// Runs of the same kind of edit undo together.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind { Typing, Backspace, Delete, Other }

struct Edit {
    at: usize,
    removed: String,
    inserted: String,
    kind: Kind,
    before: (usize, usize),
    after: (usize, usize),
}

pub struct Buffer {
    pub text: String,
    pub cursor: usize,
    pub anchor: usize,
    undo: Vec<Edit>,
    redo: Vec<Edit>,
}

pub fn prev_char(text: &str, pos: usize) -> usize {
    text[..pos].char_indices().next_back().map_or(0, |(i, _)| i)
}

pub fn next_char(text: &str, pos: usize) -> usize {
    text[pos..].chars().next().map_or(pos, |c| pos + c.len_utf8())
}

fn is_word(c: char) -> bool { c.is_alphanumeric() || c == '_' }

pub fn prev_word(text: &str, mut pos: usize) -> usize {
    for wanted in [false, true] {
        while pos > 0 {
            let before = prev_char(text, pos);
            if text[before..pos].chars().all(is_word) != wanted { break; }
            pos = before;
        }
    }
    pos
}

pub fn next_word(text: &str, mut pos: usize) -> usize {
    for wanted in [true, false] {
        while pos < text.len() {
            let after = next_char(text, pos);
            if text[pos..after].chars().all(is_word) != wanted { break; }
            pos = after;
        }
    }
    pos
}

/// The word under `pos`, or the single character there when it isn't a word.
pub fn word_at(text: &str, pos: usize) -> Range<usize> {
    let word_after = text[pos..].chars().next().is_some_and(is_word);
    let word_before = text[..pos].chars().next_back().is_some_and(is_word);
    if !word_after && !word_before { return pos..next_char(text, pos); }
    let (mut start, mut end) = (pos, pos);
    while start > 0 && text[..start].chars().next_back().is_some_and(is_word) { start = prev_char(text, start); }
    while end < text.len() && text[end..].chars().next().is_some_and(is_word) { end = next_char(text, end); }
    start..end
}

/// Folds `kind` into the previous edit if it continues it.
fn merge(last: &mut Edit, range: &Range<usize>, removed: &str, text: &str, kind: Kind) -> bool {
    if last.kind != kind { return false; }
    match kind {
        Kind::Typing if range.is_empty() && last.at + last.inserted.len() == range.start => {
            // Each word is its own undo step.
            if text.starts_with(char::is_whitespace) && !last.inserted.ends_with(char::is_whitespace) { return false; }
            last.inserted.push_str(text);
            true
        }
        Kind::Backspace if last.inserted.is_empty() && last.at == range.end => {
            last.removed.insert_str(0, removed);
            last.at = range.start;
            true
        }
        Kind::Delete if last.inserted.is_empty() && last.at == range.start => {
            last.removed.push_str(removed);
            true
        }
        _ => false,
    }
}

impl Buffer {
    pub fn new(text: String) -> Self {
        Self { text, cursor: 0, anchor: 0, undo: Vec::new(), redo: Vec::new() }
    }

    pub fn selection(&self) -> Range<usize> {
        self.cursor.min(self.anchor)..self.cursor.max(self.anchor)
    }

    pub fn has_selection(&self) -> bool { self.cursor != self.anchor }

    pub fn selected(&self) -> &str { &self.text[self.selection()] }

    pub fn set_cursor(&mut self, pos: usize, extend: bool) {
        self.cursor = pos;
        if !extend { self.anchor = pos; }
    }

    pub fn select(&mut self, range: Range<usize>) {
        self.anchor = range.start;
        self.cursor = range.end;
    }

    fn edit(&mut self, range: Range<usize>, text: &str, kind: Kind) {
        let before = (self.cursor, self.anchor);
        let removed = self.text[range.clone()].to_string();
        self.text.replace_range(range.clone(), text);
        let pos = range.start + text.len();
        self.cursor = pos;
        self.anchor = pos;
        self.redo.clear();
        if let Some(last) = self.undo.last_mut() && merge(last, &range, &removed, text, kind) {
            last.after = (pos, pos);
            return;
        }
        self.undo.push(Edit { at: range.start, removed, inserted: text.to_string(), kind, before, after: (pos, pos) });
        if self.undo.len() > UNDO_LIMIT { self.undo.remove(0); }
    }

    pub fn replace_selection(&mut self, text: &str, kind: Kind) {
        let range = self.selection();
        if !range.is_empty() || !text.is_empty() { self.edit(range, text, kind); }
    }

    pub fn backspace(&mut self, word: bool) {
        if self.has_selection() { return self.replace_selection("", Kind::Other); }
        let start = if word { prev_word(&self.text, self.cursor) } else { prev_char(&self.text, self.cursor) };
        if start < self.cursor { self.edit(start..self.cursor, "", Kind::Backspace); }
    }

    pub fn delete_forward(&mut self, word: bool) {
        if self.has_selection() { return self.replace_selection("", Kind::Other); }
        let end = if word { next_word(&self.text, self.cursor) } else { next_char(&self.text, self.cursor) };
        if end > self.cursor { self.edit(self.cursor..end, "", Kind::Delete); }
    }

    pub fn undo(&mut self) -> bool {
        let Some(edit) = self.undo.pop() else { return false };
        self.text.replace_range(edit.at..edit.at + edit.inserted.len(), &edit.removed);
        (self.cursor, self.anchor) = edit.before;
        self.redo.push(edit);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(edit) = self.redo.pop() else { return false };
        self.text.replace_range(edit.at..edit.at + edit.removed.len(), &edit.inserted);
        (self.cursor, self.anchor) = edit.after;
        self.undo.push(edit);
        true
    }
}

/// Splits `text` into display rows no wider than `max`, breaking after
/// whitespace where it can. Rows exclude the newline that ends them.
pub fn wrap(text: &str, max: f32, mut advance: impl FnMut(char) -> f32) -> Vec<Range<usize>> {
    let mut rows = Vec::new();
    let mut line_start = 0;
    for line in text.split('\n') {
        let mut row_start = line_start;
        let mut x = 0.0;
        let mut last_break = None;
        for (i, ch) in line.char_indices() {
            let at = line_start + i;
            let width = advance(ch);
            if x + width > max && at > row_start {
                let cut = last_break.filter(|b| *b > row_start).unwrap_or(at);
                rows.push(row_start..cut);
                row_start = cut;
                x = text[cut..at].chars().map(&mut advance).sum();
                last_break = None;
            }
            x += width;
            if ch.is_whitespace() { last_break = Some(at + ch.len_utf8()); }
        }
        rows.push(row_start..line_start + line.len());
        line_start += line.len() + 1;
    }
    rows
}

/// Pasted text with line endings unified and other control characters removed.
pub fn clean_paste(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n").chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect()
}

/// A file's text, plus what's needed to write it back the same way.
pub struct Decoded { pub text: String, pub crlf: bool, pub bom: bool }

pub fn decode(bytes: Vec<u8>) -> Result<Decoded, &'static str> {
    let mut text = String::from_utf8(bytes).map_err(|_| "it isn't UTF-8 text")?;
    if text.contains('\0') { return Err("it looks like a binary file"); }
    let bom = text.starts_with('\u{feff}');
    if bom { text.drain(..'\u{feff}'.len_utf8()); }
    let crlf = text.contains("\r\n");
    if crlf { text = text.replace("\r\n", "\n"); }
    Ok(Decoded { text, crlf, bom })
}

pub fn encode(text: &str, crlf: bool, bom: bool) -> Vec<u8> {
    let body = if crlf { text.replace('\n', "\r\n") } else { text.to_string() };
    if bom { format!("\u{feff}{body}").into_bytes() } else { body.into_bytes() }
}

/// Writes through a temporary file so a failed save can't damage the original.
/// Folders that don't allow new files fall back to writing in place.
pub fn write_atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let name = target.file_name().ok_or(io::ErrorKind::InvalidInput)?.to_string_lossy().into_owned();
    let temp = target.with_file_name(format!(".{name}.notepad-{}.tmp", std::process::id()));
    let mut file = match fs::File::create_new(&temp) {
        Ok(file) => file,
        Err(_) if target.is_file() => return fs::write(&target, data),
        Err(error) => return Err(error),
    };
    let written = (|| {
        file.write_all(data)?;
        if let Ok(meta) = fs::metadata(&target) { file.set_permissions(meta.permissions())?; }
        file.sync_all()?;
        fs::rename(&temp, &target)
    })();
    if written.is_err() { let _ = fs::remove_file(&temp); }
    written
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(b: &mut Buffer, s: &str) {
        for ch in s.chars() { b.replace_selection(&ch.to_string(), Kind::Typing); }
    }

    #[test]
    fn typing_undoes_word_by_word_and_redoes() {
        let mut b = Buffer::new(String::new());
        typed(&mut b, "hello world");
        assert!(b.undo());
        assert_eq!(b.text, "hello");
        assert!(b.undo());
        assert_eq!(b.text, "");
        assert!(!b.undo());
        assert!(b.redo());
        assert!(b.redo());
        assert_eq!(b.text, "hello world");
        assert_eq!(b.cursor, 11);
    }

    #[test]
    fn typing_over_a_selection_restores_it_on_undo() {
        let mut b = Buffer::new("abc".into());
        b.select(0..3);
        typed(&mut b, "xy");
        assert_eq!(b.text, "xy");
        b.undo();
        assert_eq!(b.text, "abc");
        assert_eq!(b.selection(), 0..3);
    }

    #[test]
    fn held_backspace_is_one_undo_and_respects_unicode() {
        let mut b = Buffer::new("é猫b".into());
        b.set_cursor(b.text.len(), false);
        b.backspace(false);
        b.backspace(false);
        assert_eq!(b.text, "é");
        b.undo();
        assert_eq!(b.text, "é猫b");
    }

    #[test]
    fn a_new_edit_clears_redo() {
        let mut b = Buffer::new(String::new());
        typed(&mut b, "a");
        b.undo();
        typed(&mut b, "b");
        assert!(!b.redo());
        assert_eq!(b.text, "b");
    }

    #[test]
    fn word_motion() {
        let t = "one, two";
        assert_eq!(next_word(t, 0), 5);
        assert_eq!(prev_word(t, 8), 5);
        assert_eq!(prev_word(t, 5), 0);
        assert_eq!(word_at(t, 6), 5..8);
        assert_eq!(word_at(t, 3), 0..3);
    }

    fn slices<'a>(text: &'a str, rows: &[Range<usize>]) -> Vec<&'a str> {
        rows.iter().map(|r| &text[r.clone()]).collect()
    }

    #[test]
    fn wrap_breaks_at_spaces_newlines_and_inside_long_words() {
        let t = "aaa bbb\n\nccccccccc";
        assert_eq!(slices(t, &wrap(t, 4.0, |_| 1.0)), ["aaa ", "bbb", "", "cccc", "cccc", "c"]);
        assert_eq!(wrap("", 4.0, |_| 1.0), [0..0]);
        assert_eq!(wrap("ab\n", 4.0, |_| 1.0), [0..2, 3..3]);
    }

    #[test]
    fn wrap_survives_a_window_narrower_than_a_character() {
        let t = "é猫";
        assert_eq!(slices(t, &wrap(t, 0.1, |_| 1.0)), ["é", "猫"]);
    }

    #[test]
    fn files_keep_their_line_endings_and_bom() {
        let original = b"\xEF\xBB\xBFa\r\nb".to_vec();
        let d = decode(original.clone()).unwrap();
        assert_eq!(d.text, "a\nb");
        assert_eq!(encode(&d.text, d.crlf, d.bom), original);
        assert!(decode(vec![0xff, 0xfe]).is_err());
        assert!(decode(b"a\0b".to_vec()).is_err());
    }

    #[test]
    fn paste_keeps_tabs_and_newlines_only() {
        assert_eq!(clean_paste("a\r\nb\rc\t\u{7}"), "a\nb\nc\t");
    }

    #[test]
    fn saving_replaces_contents_keeps_mode_and_leaves_no_temp() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("lumen-notepad-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("note.txt");
        fs::write(&path, "old").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
        let link = dir.join("link.txt");
        std::os::unix::fs::symlink(&path, &link).unwrap();
        write_atomic(&link, b"new").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
        assert!(fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o640);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        assert!(write_atomic(&dir.join("missing/note.txt"), b"x").is_err());
        fs::remove_dir_all(&dir).unwrap();
    }
}
