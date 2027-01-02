//! The newer way to ask which file (IFileOpenDialog and IFileSaveDialog), and what it gives back: files and folders as the shell's objects (IShellItem). The window is the
//! desktop's own, the same as GetOpenFileName's. What a program adds to it (a box to tick, a list to pick one of) goes to the desktop as well.

use std::{path::PathBuf, sync::Mutex};

use crate::{com::{self, bad, long, word, Guid, Hr, Maker, Own, Theirs, ARGUMENT, FAIL, NO, NOT_DONE, NO_FACE, OK, POINTER}, facts::{FileOpenDialog, FileSaveDialog, IID_IFileDialog, IID_IFileDialogCustomize, IID_IFileOpenDialog, IID_IFileSaveDialog, IID_IModalWindow, IID_IShellItem, IID_IShellItemArray}, links, path, shell::{self, Ask, Choice}, win::*};

/// "The person called it off", "there's no such file".
const OFF: Hr = bad(0x8007_04c7);
const NOT_THERE: Hr = bad(0x8007_0002);
const UNEXPECTED: Hr = bad(0x8000_ffff);

// ---- a file or a folder
struct Item(String);
unsafe fn item(t: &str) -> usize { com::make(Item(t.into()), [&ITEM]).given(0) }
/// What an object of the shell's is called: its path.
unsafe fn path_in(p: usize) -> Option<String> {
    if p == 0 { return None }
    let room = com::Low::room(8);
    if ask!(p, 5, (u32, usize) -> Hr, 0x8005_8000, room.at()) < 0 { return None }
    let t = word(room.at());
    let s = wide(t as _);
    com::CoTaskMemFree(t);
    Some(s)
}
fn name_of(t: &str) -> String { let n = t.trim_end_matches('\\').rsplit('\\').next().unwrap_or(""); if n.ends_with(':') { format!("Local Disk ({n})") } else { n.into() } }
/// What's so about it: 0x40000000 it's in a file system, 0x20000000 a folder, 0x10000000 folders are in there, 0x20 it can be deleted, 1 copied, 2 moved, 0x10 renamed.
fn marks(t: &str) -> u32 { 0x4000_0033 | if path::real(t).is_dir() { 0x3000_0000 } else { 0x40_0000 } }
face! { ITEM for Item: [IID_IShellItem] {
    fn BindToHandler(me, with: usize, what: *const Guid, iid: *const Guid, out: *mut usize) -> Hr { *out = 0; NOT_DONE }
    fn GetParent(me, out: *mut usize) -> Hr { match me.0.trim_end_matches('\\').rsplit_once('\\') { Some((d, _)) => { *out = item(&if d.ends_with(':') { format!("{d}\\") } else { d.into() }); OK } None => { *out = 0; FAIL } } }
    fn GetDisplayName(me, how: u32, out: *mut usize) -> Hr {
        let t = match how { 0 | 0x8000_1001 | 0x8003_1001 | 0x8008_0001 | 0x8001_8001 => name_of(&me.0), 0x8006_8000 => format!("file:///{}", me.0.replace('\\', "/").replace(' ', "%20")), _ => me.0.clone() };
        *out = com::keep_text(&t);
        OK
    }
    fn GetAttributes(me, which: u32, out: *mut u32) -> Hr { let m = marks(&me.0) & which; *out = m; if m == which { OK } else { NO } }
    fn Compare(me, other: usize, how: u32, out: *mut i32) -> Hr { let o = path_in(other).unwrap_or_default(); let c = me.0.to_lowercase().cmp(&o.to_lowercase()) as i32; *out = c; if c == 0 { OK } else { NO } }
} }

struct Items(Vec<String>);
face! { ITEMS for Items: [IID_IShellItemArray] {
    fn BindToHandler(me, with: usize, what: *const Guid, iid: *const Guid, out: *mut usize) -> Hr { *out = 0; NOT_DONE }
    fn GetPropertyStore(me, how: u32, iid: *const Guid, out: *mut usize) -> Hr { *out = 0; NOT_DONE }
    fn GetPropertyDescriptionList(me, key: usize, iid: *const Guid, out: *mut usize) -> Hr { *out = 0; NOT_DONE }
    fn GetAttributes(me, how: u32, which: u32, out: *mut u32) -> Hr { let (a, o) = me.0.iter().map(|t| marks(t)).fold((u32::MAX, 0), |(a, o), m| (a & m, o | m)); let m = if how & 2 != 0 { o } else { a } & which; *out = m; if m == which { OK } else { NO } }
    fn GetCount(me, n: *mut u32) -> Hr { *n = me.0.len() as u32; OK }
    fn GetItemAt(me, i: u32, out: *mut usize) -> Hr { match me.0.get(i as usize) { Some(t) => { *out = item(t); OK } None => { *out = 0; ARGUMENT } } }
    fn EnumItems(me, out: *mut usize) -> Hr { *out = 0; NOT_DONE }
} }

// ---- the window
#[derive(Default)]
struct Is { kinds: Vec<(String, Vec<String>)>, kind: u32, options: u32, folder: Option<String>, first: Option<String>, name: String, title: String, end: String, got: Vec<String>, said: Vec<(u32, Theirs)>, more: Vec<Choice> }
struct Window { save: bool, is: Mutex<Is> }
const FOLDERS: u32 = 0x20; const MANY: u32 = 0x200;

impl Window {
    fn change<T>(&self, f: impl FnOnce(&mut Is) -> T) -> T { f(&mut self.is.lock().unwrap()) }
    fn more<T>(&self, id: u32, f: impl FnOnce(&mut Choice) -> T) -> Result<T, Hr> { self.change(|i| i.more.iter_mut().find(|c| c.id == id).map(f).ok_or(ARGUMENT)) }
    fn add(&self, id: u32, text: String, ticked: Option<bool>, list: bool) -> Hr { self.change(|i| { if i.more.iter().any(|c| c.id == id) { return ARGUMENT } i.more.push(Choice { id, text, ticked, list, rows: Vec::new(), on: 0, state: 3 }); OK }) }
    unsafe fn show(&self, me: usize, owner: usize) -> Hr {
        loop {
            let (a, ends, end) = self.change(|i| {
                let there = |t: &Option<String>| t.as_ref().map(|t| path::real(t)).filter(|p| p.is_dir());
                let whole = i.name.contains(['\\', ':']).then(|| path::real(&i.name));
                let name = whole.as_ref().and_then(|w| w.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| i.name.clone());
                let folder = i.options & FOLDERS != 0;
                (Ask { save: self.save, folder, many: i.options & MANY != 0 && !self.save, title: if !i.title.is_empty() { i.title.clone() } else if self.save { "Save as".into() } else if folder { "Choose a folder".into() } else { "Open".into() }, name, at: there(&i.folder).or_else(|| whole.as_ref().and_then(|w| w.parent().map(PathBuf::from)).filter(|p| p.is_dir())).or_else(|| there(&i.first)), kinds: i.kinds.clone(), kind: i.kind.max(1) as usize - 1, more: i.more.clone() }, i.kinds.iter().map(|k| k.1.clone()).collect::<Vec<_>>(), i.end.clone())
            });
            let Some(g) = shell::ask_for(owner, a).filter(|g| !g.files.is_empty()) else { return OFF };
            let mut names: Vec<String> = g.files.iter().map(|f| path::show(f)).collect();
            if self.save && !end.is_empty() && !names[0].rsplit('\\').next().unwrap_or("").contains('.') {
                let e = g.kind.and_then(|k| ends.get(k)).and_then(|p| p.first()).and_then(|p| p.strip_prefix("*.")).filter(|e| !e.contains('*')).map(String::from).unwrap_or(end);
                names[0] = format!("{}.{e}", names[0]);
            }
            let said: Vec<Theirs> = self.change(|i| { i.got = names; if let Some(k) = g.kind { i.kind = k as u32 + 1; } for (id, v) in &g.more { if let Some(c) = i.more.iter_mut().find(|c| c.id == *id) { if c.ticked.is_some() { c.ticked = Some(v == "true"); } else if let Ok(n) = v.parse() { c.on = n; } } } i.said.iter().map(|s| s.1.clone()).collect() });
            // (who listens is told it's picked, and may say no: then it's asked again)
            let mut good = true;
            for s in said { good &= ask!(s.at(), 3, (usize) -> Hr, me) != NO; }
            if good { return OK }
        }
    }
}
unsafe fn first_of(w: &Window) -> Hr { if w.change(|i| i.got.is_empty()) { UNEXPECTED } else { OK } }

macro_rules! window_face { ($name:ident, $id:ident { $($more:tt)* }) => { face! { $name for Window: [$id, IID_IFileDialog, IID_IModalWindow] {
    fn Show(me, owner: usize) -> Hr { let keep = me.hold(); let at = keep.at(0); keep.show(at, owner) }
    fn SetFileTypes(me, n: u32, p: usize) -> Hr { if p == 0 { return ARGUMENT } let k = (0..n as usize).map(|i| { let at = p + i * 2 * long(); (wide(word(at) as _), wide(word(at + long()) as _).split(';').map(|s| s.trim()).filter(|s| !s.is_empty()).map(|s| if s == "*.*" { "*".into() } else { s.to_string() }).collect()) }).collect(); me.change(|i| i.kinds = k); OK }
    fn SetFileTypeIndex(me, n: u32) -> Hr { me.change(|i| i.kind = n); OK }
    fn GetFileTypeIndex(me, n: *mut u32) -> Hr { *n = me.change(|i| i.kind.max(1)); OK }
    fn Advise(me, who: usize, n: *mut u32) -> Hr { let Some(t) = Theirs::keep(who) else { return ARGUMENT }; *n = me.change(|i| { let k = i.said.last().map_or(1, |s| s.0 + 1); i.said.push((k, t)); k }); OK }
    fn Unadvise(me, n: u32) -> Hr { let gone = me.change(|i| i.said.iter().position(|s| s.0 == n).map(|k| i.said.remove(k))); if gone.is_some() { OK } else { ARGUMENT } }
    fn SetOptions(me, n: u32) -> Hr { me.change(|i| i.options = n); OK }
    fn GetOptions(me, n: *mut u32) -> Hr { *n = me.change(|i| i.options); OK }
    fn SetDefaultFolder(me, p: usize) -> Hr { let t = path_in(p); me.change(|i| i.first = t); OK }
    fn SetFolder(me, p: usize) -> Hr { let t = path_in(p); me.change(|i| i.folder = t); OK }
    fn GetFolder(me, out: *mut usize) -> Hr { match me.change(|i| i.got.first().and_then(|g| g.rsplit_once('\\').map(|x| x.0.to_string())).or(i.folder.clone()).or(i.first.clone())) { Some(t) => { *out = item(&t); OK } None => { *out = 0; FAIL } } }
    fn GetCurrentSelection(me, out: *mut usize) -> Hr { match me.change(|i| i.got.first().cloned()) { Some(t) => { *out = item(&t); OK } None => { *out = 0; FAIL } } }
    fn SetFileName(me, t: *const u16) -> Hr { let t = wide(t); me.change(|i| i.name = t); OK }
    fn GetFileName(me, out: *mut usize) -> Hr { *out = com::keep_text(&me.change(|i| i.got.first().map_or(i.name.clone(), |g| name_of(g)))); OK }
    fn SetTitle(me, t: *const u16) -> Hr { let t = wide(t); me.change(|i| i.title = t); OK }
    fn SetOkButtonLabel(me, t: *const u16) -> Hr { OK }
    fn SetFileNameLabel(me, t: *const u16) -> Hr { OK }
    fn GetResult(me, out: *mut usize) -> Hr { *out = 0; let r = first_of(me); if r == OK { *out = item(&me.change(|i| i.got[0].clone())); } r }
    fn AddPlace(me, p: usize, how: u32) -> Hr { OK }
    fn SetDefaultExtension(me, t: *const u16) -> Hr { let t = wide(t).trim_start_matches('.').split(';').next().unwrap_or("").to_string(); me.change(|i| i.end = t); OK }
    fn Close(me, how: Hr) -> Hr { OK }
    fn SetClientGuid(me, id: *const Guid) -> Hr { OK }
    fn ClearClientData(me) -> Hr { OK }
    fn SetFilter(me, p: usize) -> Hr { OK }
    $($more)*
} } } }
window_face!(OPEN, IID_IFileOpenDialog {
    fn GetResults(me, out: *mut usize) -> Hr { *out = 0; let r = first_of(me); if r == OK { *out = com::make(Items(me.change(|i| i.got.clone())), [&ITEMS]).given(0); } r }
    fn GetSelectedItems(me, out: *mut usize) -> Hr { *out = com::make(Items(me.change(|i| i.got.clone())), [&ITEMS]).given(0); OK }
});
window_face!(SAVE, IID_IFileSaveDialog {
    fn SetSaveAsItem(me, p: usize) -> Hr { let t = path_in(p); me.change(|i| if let Some(t) = t { i.name = t; }); OK }
    fn SetProperties(me, p: usize) -> Hr { NOT_DONE }
    fn SetCollectedProperties(me, p: usize, all: i32) -> Hr { NOT_DONE }
    fn GetProperties(me, out: *mut usize) -> Hr { *out = 0; NOT_DONE }
    fn ApplyProperties(me, p: usize, s: usize, h: usize, sink: usize) -> Hr { NOT_DONE }
});
fn came(r: Result<(), Hr>) -> Hr { r.err().unwrap_or(OK) }
face! { MORE for Window: [IID_IFileDialogCustomize] {
    fn EnableOpenDropDown(me, id: u32) -> Hr { me.add(id, String::new(), None, true) }
    fn AddMenu(me, id: u32, t: *const u16) -> Hr { NOT_DONE }
    fn AddPushButton(me, id: u32, t: *const u16) -> Hr { NOT_DONE }
    fn AddComboBox(me, id: u32) -> Hr { me.add(id, String::new(), None, true) }
    fn AddRadioButtonList(me, id: u32) -> Hr { me.add(id, String::new(), None, true) }
    fn AddCheckButton(me, id: u32, t: *const u16, on: i32) -> Hr { me.add(id, wide(t), Some(on != 0), false) }
    fn AddEditBox(me, id: u32, t: *const u16) -> Hr { NOT_DONE }
    fn AddSeparator(me, id: u32) -> Hr { OK }
    fn AddText(me, id: u32, t: *const u16) -> Hr { me.add(id, wide(t), None, false) }
    fn SetControlLabel(me, id: u32, t: *const u16) -> Hr { let t = wide(t); came(me.more(id, |c| c.text = t)) }
    fn GetControlState(me, id: u32, out: *mut u32) -> Hr { came(me.more(id, |c| *out = c.state)) }
    fn SetControlState(me, id: u32, s: u32) -> Hr { came(me.more(id, |c| c.state = s)) }
    fn GetEditBoxText(me, id: u32, out: *mut usize) -> Hr { *out = 0; ARGUMENT }
    fn SetEditBoxText(me, id: u32, t: *const u16) -> Hr { ARGUMENT }
    fn GetCheckButtonState(me, id: u32, out: *mut i32) -> Hr { came(me.more(id, |c| *out = c.ticked.unwrap_or(false) as i32)) }
    fn SetCheckButtonState(me, id: u32, on: i32) -> Hr { came(me.more(id, |c| c.ticked = Some(on != 0))) }
    fn AddControlItem(me, id: u32, row: u32, t: *const u16) -> Hr { let t = wide(t); came(me.more(id, |c| { if c.rows.is_empty() { c.on = row; } c.rows.push((row, t)); })) }
    fn RemoveControlItem(me, id: u32, row: u32) -> Hr { came(me.more(id, |c| c.rows.retain(|r| r.0 != row))) }
    fn RemoveAllControlItems(me, id: u32) -> Hr { came(me.more(id, |c| c.rows.clear())) }
    fn GetControlItemState(me, id: u32, row: u32, out: *mut u32) -> Hr { *out = 3; came(me.more(id, |_| ())) }
    fn SetControlItemState(me, id: u32, row: u32, s: u32) -> Hr { came(me.more(id, |_| ())) }
    fn GetSelectedControlItem(me, id: u32, out: *mut u32) -> Hr { came(me.more(id, |c| *out = c.on)) }
    fn SetSelectedControlItem(me, id: u32, row: u32) -> Hr { came(me.more(id, |c| c.on = row)) }
    // (what's before a group is what the next one in it is called)
    fn StartVisualGroup(me, id: u32, t: *const u16) -> Hr { me.add(id, wide(t), None, false) }
    fn EndVisualGroup(me) -> Hr { OK }
    fn MakeProminent(me, id: u32) -> Hr { OK }
    fn SetControlItemText(me, id: u32, row: u32, t: *const u16) -> Hr { let t = wide(t); came(me.more(id, |c| if let Some(r) = c.rows.iter_mut().find(|r| r.0 == row) { r.1 = t; })) }
} }
fn fresh(save: bool) -> Window { Window { save, is: Mutex::new(Is { options: if save { 0x80e } else { 0x1808 }, ..Is::default() }) } }
unsafe fn to_open(iid: *const Guid, out: *mut usize) -> Hr { com::hand(fresh(false), [&OPEN, &MORE], iid, out) }
unsafe fn to_save(iid: *const Guid, out: *mut usize) -> Hr { com::hand(fresh(true), [&SAVE, &MORE], iid, out) }
pub fn class(c: &Guid) -> Option<Maker> { if *c == FileOpenDialog { Some(to_open) } else if *c == FileSaveDialog { Some(to_save) } else { None } }
#[cfg(test)]
pub fn tables() -> Vec<(&'static [&'static str], &'static com::Table)> { [&ITEM, &ITEMS, &OPEN, &SAVE, &MORE].into_iter().map(|t| (&[][..], t)).collect() }

unsafe fn given(t: &str, iid: *const Guid, out: *mut usize) -> Hr {
    if out.is_null() { return POINTER }
    *out = 0;
    let t = path::whole(t);
    if !path::real(&t).exists() { return NOT_THERE }
    let o: Own<Item> = com::make(Item(t), [&ITEM]);
    com::query(o.at(0) as _, iid, out)
}
win! {
    fn SHCreateItemFromParsingName(t: *const u16, with: usize, iid: *const Guid, out: *mut usize) -> Hr { given(&wide(t), iid, out) }
    fn SHCreateItemFromIDList(p: usize, iid: *const Guid, out: *mut usize) -> Hr { match links::path_of(p) { Some(t) => given(&t, iid, out), None => ARGUMENT } }
    fn SHCreateShellItem(parent: usize, folder: usize, p: usize, out: *mut usize) -> Hr { match links::path_of(p) { Some(t) => given(&t, &IID_IShellItem, out), None => ARGUMENT } }
    fn SHCreateItemInKnownFolder(id: *const u32, f: u32, n: *const u16, iid: *const Guid, out: *mut usize) -> Hr { let Some(d) = crate::last::folder(u32::MAX, *id) else { return NOT_THERE }; given(&if n.is_null() { d } else { format!("{d}\\{}", wide(n)) }, iid, out) }
    fn SHGetNameFromIDList(p: usize, how: u32, out: *mut usize) -> Hr { match links::path_of(p) { Some(t) => { *out = com::keep_text(&if how == 0 { name_of(&t) } else { t }); OK } None => { *out = 0; ARGUMENT } } }
    fn SHParseDisplayName(t: *const u16, with: usize, out: *mut usize, want: u32, has: *mut u32) -> Hr { if out.is_null() { return POINTER } let t = path::whole(&wide(t)); *out = 0; if !path::real(&t).exists() { return NOT_THERE } *out = links::ids(&t); if !has.is_null() { *has = marks(&t) & want; } OK }
    fn SHBindToParent(p: usize, iid: *const Guid, out: *mut usize, last: *mut usize) -> Hr { *out = 0; if !last.is_null() { *last = 0; } NO_FACE }
    fn SHGetPropertyStoreFromParsingName(t: *const u16, with: usize, how: u32, iid: *const Guid, out: *mut usize) -> Hr { *out = 0; NOT_DONE }
    fn SHGetDataFromIDListW(folder: usize, p: usize, k: i32, to: usize, n: i32) -> Hr { ARGUMENT }
}
