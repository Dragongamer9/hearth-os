use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT: AtomicUsize = AtomicUsize::new(0);
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("lumen-picker-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir_all(path.join("Documents")).unwrap();
        fs::write(path.join("a.txt"), "hello").unwrap();
        fs::write(path.join("b.txt"), "world").unwrap();
        fs::write(path.join(".hidden.txt"), "hidden").unwrap();
        Self(path)
    }
    fn picker(&self, multiple: bool, directory: bool) -> Picker {
        Picker::new(Request { folder: self.0.as_os_str().as_bytes().to_vec(), multiple, directory, ..Request::default() })
    }
}
impl Drop for Fixture { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

#[test]
fn glob_matches_chromium_filters() {
    assert!(glob("*.[pP][nN][gG]", b"photo.PNG", true));
    assert!(!glob("*.png", b"photo.jpg", true));
    assert!(!glob("*.png", b"photo.PNG", true));
    assert!(glob("*.png", b"photo.PNG", false));
}

#[test]
fn filters_keep_navigable_directories_and_return_active_filter() {
    let fixture = Fixture::new();
    fs::write(fixture.0.join("photo.PNG"), "image").unwrap();
    let mut p = fixture.picker(false, false);
    p.request.filters = vec![("Text".into(), vec![(0, "*.txt".into())]), ("Images".into(), vec![(0, "*.[pP][nN][gG]".into())])];
    p.request.filter = 1;
    p.reload(false);
    assert_eq!(p.entries.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["Documents", "photo.PNG"]);
    p.select(1, false, false);
    assert_eq!(p.response().unwrap().filter, 1);
    p.request.filter = 0;
    p.reload(true);
    assert!(p.selected.is_empty());
    assert_eq!(p.entries.len(), 3);
}

#[test]
fn mime_filters_honor_wildcards_and_case_sensitive_globs() {
    let fixture = Fixture::new();
    let mut p = fixture.picker(false, false);
    p.mime_globs = vec![("image/png".into(), "*.png".into(), false), ("text/x-special".into(), "README".into(), true)];
    p.request.filters = vec![("Images".into(), vec![(1, "image/*".into())])];
    assert!(p.matches(Path::new("picture.PNG")));
    assert!(!p.matches(Path::new("picture.txt")));
    p.request.filters[0].1 = vec![(1, "text/x-special".into())];
    assert!(p.matches(Path::new("README")));
    assert!(!p.matches(Path::new("readme")));
    p.request.filters[0].1 = vec![(1, "application/octet-stream".into())];
    assert!(p.matches(Path::new("anything")));
}

#[test]
fn initial_arrows_and_multiselect_focus_do_not_lose_selection() {
    let fixture = Fixture::new();
    let mut p = fixture.picker(false, false);
    p.move_focus(Keysym::Right, false, 1060.0, 720.0);
    assert_eq!(p.focus, Some(0));
    assert!(p.entries[0].is_dir);
    p.move_focus(Keysym::Right, false, 1060.0, 720.0);
    assert_eq!(p.focus, Some(1));
    assert_eq!(p.response().unwrap().paths, vec![fixture.0.join("a.txt").as_os_str().as_bytes()]);
    p.request.multiple = true;
    p.move_focus(Keysym::Right, false, 1060.0, 720.0);
    assert_eq!(p.selected, BTreeSet::from([1]));
    p.select(2, true, false);
    assert_eq!(p.response().unwrap().paths.len(), 2);
    p.select(1, true, false);
    assert_eq!(p.selected, BTreeSet::from([2]));
}

#[test]
fn shift_selection_and_sort_preserve_path_identity() {
    let fixture = Fixture::new();
    let mut p = fixture.picker(true, false);
    p.select(1, false, false);
    p.move_focus(Keysym::Right, true, 1060.0, 720.0);
    assert_eq!(p.selected, BTreeSet::from([1, 2]));
    let paths = p.response().unwrap().paths;
    p.sort = SortBy::Size;
    p.reload(true);
    assert_eq!(p.response().unwrap().paths.into_iter().collect::<BTreeSet<_>>(), paths.into_iter().collect());
    p.hidden = true;
    p.reload(true);
    assert_eq!(p.selected.len(), 2);
    assert_eq!(p.entries[p.focus.unwrap()].name, "b.txt");
}

#[test]
fn directory_selection_and_missing_files_are_validated() {
    let fixture = Fixture::new();
    let mut p = fixture.picker(true, true);
    assert_eq!(p.entries.len(), 1);
    assert_eq!(p.response().unwrap().paths, vec![fixture.0.as_os_str().as_bytes()]);
    p.select(0, false, false);
    assert_eq!(p.response().unwrap().paths, vec![fixture.0.join("Documents").as_os_str().as_bytes()]);
    fs::remove_dir(fixture.0.join("Documents")).unwrap();
    assert!(p.response().is_err());
    let mut p = fixture.picker(false, false);
    p.select(0, false, false);
    fs::remove_file(fixture.0.join("a.txt")).unwrap();
    assert!(p.response().is_err());
}

#[test]
fn location_replacement_relative_paths_history_and_failures() {
    let fixture = Fixture::new();
    let mut p = fixture.picker(false, false);
    p.select(1, false, false);
    p.begin_location();
    p.location.as_mut().unwrap().insert("missing");
    p.submit_location();
    assert_eq!(p.folder, fixture.0);
    assert_eq!(p.selected, BTreeSet::from([1]));
    assert!(p.location.is_some());
    p.begin_location();
    p.location.as_mut().unwrap().insert("Documents");
    p.submit_location();
    assert_eq!(p.folder, fixture.0.join("Documents"));
    assert!(p.location.is_none());
    assert!(p.selected.is_empty());
    p.history(false);
    assert_eq!(p.folder, fixture.0);
    p.history(true);
    assert_eq!(p.folder, fixture.0.join("Documents"));
    p.begin_location();
    p.location.as_mut().unwrap().insert(&fixture.0.to_string_lossy());
    p.submit_location();
    assert_eq!(p.folder, fixture.0);
}

#[test]
fn raw_filename_bytes_round_trip_through_response_and_location() {
    let fixture = Fixture::new();
    let raw = std::ffi::OsStr::from_bytes(b"invalid-\xff.txt");
    fs::write(fixture.0.join(raw), "raw").unwrap();
    let mut p = fixture.picker(false, false);
    let i = p.entries.iter().position(|e| e.path.file_name() == Some(raw)).unwrap();
    p.select(i, false, false);
    let response = p.response().unwrap();
    let json = serde_json::to_vec(&response).unwrap();
    assert_eq!(serde_json::from_slice::<Response>(&json).unwrap().paths[0], fixture.0.join(raw).as_os_str().as_bytes());
    let dir = fixture.0.join(std::ffi::OsStr::from_bytes(b"dir-\xff"));
    fs::create_dir(&dir).unwrap();
    assert!(p.navigate(dir.clone(), true));
    p.begin_location();
    p.submit_location();
    assert_eq!(p.folder, dir);
    assert!(p.location.is_none());
}

#[test]
fn grid_and_list_hit_testing_excludes_chrome_and_tracks_scroll() {
    let fixture = Fixture::new();
    let mut p = fixture.picker(false, false);
    for mode in [ViewMode::Grid, ViewMode::List] {
        p.mode = mode;
        let (x, y, w, h) = p.view(1060.0, 720.0).item_rect(0);
        assert_eq!(p.hit(x + w / 2.0, y + h / 2.0, 1060.0, 720.0), Some(Hit::Item(0)));
        for (x, y) in [(-1.0, y), (1060.0, y), (x, 719.0), (x, 640.0)] {
            assert_eq!(p.hit(x, y, 1060.0, 720.0), None);
        }
        assert!(!matches!(p.hit(20.0, 100.0, 1060.0, 720.0), Some(Hit::Item(_))));
        assert!(!matches!(p.hit(240.0, 24.0, 1060.0, 720.0), Some(Hit::Item(_))));
    }
    for i in 0..90 { fs::write(fixture.0.join(format!("file{i}.txt")), "test").unwrap(); }
    p.reload(false);
    for mode in [ViewMode::Grid, ViewMode::List] {
        p.mode = mode;
        p.move_focus(Keysym::End, false, 720.0, 460.0);
        let i = p.focus.unwrap();
        let (x, y, w, h) = p.view(720.0, 460.0).item_rect(i);
        assert!(p.scroll > 0.0);
        assert!(y >= ui::TOOLBAR_H && y + h <= 460.0 - FOOTER_H - ui::STATUS_H);
        assert_eq!(p.hit(x + w / 2.0, y + h / 2.0, 720.0, 460.0), Some(Hit::Item(i)));
    }
}

#[test]
fn shared_thumbnail_worker_preserves_aspect_and_premultiplies() {
    let fixture = Fixture::new();
    let path = fixture.0.join("portrait.png");
    image::RgbaImage::from_pixel(40, 160, image::Rgba([200, 100, 50, 128])).save(&path).unwrap();
    let (tx, rx) = channel::channel();
    let worker = thumbs::Thumbnailer::new(tx);
    worker.request(vec![thumbs::Job { path, kind: kind::Kind::Image, mtime: 1, size: 128 }]);
    let result = rx.recv().unwrap();
    let thumb = result.image.unwrap();
    assert_eq!((thumb.width(), thumb.height()), (32, 128));
    assert_eq!(&thumb.data()[..4], &[100, 50, 25, 128]);
}

#[test]
fn search_filters_selection_without_selecting_replacement_indices() {
    let fixture = Fixture::new();
    let mut p = fixture.picker(true, false);
    p.select(1, false, false);
    p.search = Some(Editor::new("b.txt".into()));
    p.update_search();
    assert_eq!(p.entries.len(), 1);
    assert_eq!(p.entries[0].name, "b.txt");
    assert!(p.selected.is_empty());
    assert!(p.focus.is_none());
}

impl Fixture {
    fn saving(&self, name: &str) -> Picker {
        Picker::new(Request { folder: self.0.as_os_str().as_bytes().to_vec(), save: true, name: name.as_bytes().to_vec(), ..Request::default() })
    }
}

fn typed(p: &mut Picker, text: &str) {
    p.name.as_mut().unwrap().key(Keysym::a, true, false);
    p.name.as_mut().unwrap().insert(text);
    p.name_edited();
}

#[test]
fn new_save_returns_the_path_without_creating_it() {
    let fixture = Fixture::new();
    let mut p = fixture.saving("report.pdf");
    assert_eq!(p.name.as_ref().unwrap().selected_text(), "report");
    assert_eq!(p.resolve_save().unwrap().paths, vec![fixture.0.join("report.pdf").as_os_str().as_bytes()]);
    assert!(!fixture.0.join("report.pdf").exists());
    typed(&mut p, "  ");
    assert!(p.resolve_save().is_none());
    assert!(!p.error.is_empty());
}

#[test]
fn replacing_a_file_needs_a_second_accept_for_that_name() {
    let fixture = Fixture::new();
    let mut p = fixture.saving("a.txt");
    assert!(p.resolve_save().is_none());
    assert!(p.confirm.is_some() && p.error.contains("a.txt"));
    assert_eq!(p.resolve_save().unwrap().paths, vec![fixture.0.join("a.txt").as_os_str().as_bytes()]);
    typed(&mut p, "b.txt");
    assert!(p.confirm.is_none());
    assert!(p.resolve_save().is_none(), "the confirmation must not carry over to another name");
    assert_eq!(fs::read_to_string(fixture.0.join("a.txt")).unwrap(), "hello");
}

#[test]
fn save_navigates_for_folders_and_keeps_the_suggested_name() {
    let fixture = Fixture::new();
    let mut p = fixture.saving("new.txt");
    typed(&mut p, "Documents");
    assert!(p.resolve_save().is_none());
    assert_eq!(p.folder, fixture.0.join("Documents"));
    assert_eq!(p.name.as_ref().unwrap().text, "new.txt");
    p.history(false);
    let i = p.entries.iter().position(|e| e.is_dir).unwrap();
    p.select(i, false, false);
    p.sync_name();
    assert_eq!(p.name.as_ref().unwrap().text, "new.txt", "a folder must not replace the name");
    assert!(p.resolve_save().is_none());
    assert_eq!(p.folder, fixture.0.join("Documents"));
    typed(&mut p, "sub/x.txt");
    assert!(p.resolve_save().is_none());
    assert_eq!(p.error, "That folder is unavailable");
}

#[test]
fn choosing_an_existing_file_adopts_its_exact_name() {
    let fixture = Fixture::new();
    let raw = std::ffi::OsStr::from_bytes(b"odd-\xff.txt");
    fs::write(fixture.0.join(raw), "raw").unwrap();
    let mut p = fixture.saving("new.txt");
    let i = p.entries.iter().position(|e| e.path.file_name() == Some(raw)).unwrap();
    p.select(i, false, false);
    p.sync_name();
    p.selected.clear();
    assert!(p.resolve_save().is_none());
    assert_eq!(p.resolve_save().unwrap().paths, vec![fixture.0.join(raw).as_os_str().as_bytes()]);
}

#[test]
fn new_folder_creates_validates_and_opens() {
    let fixture = Fixture::new();
    let mut p = fixture.saving("new.txt");
    p.begin_new_folder();
    p.location.as_mut().unwrap().insert("Documents");
    p.submit_location();
    assert_eq!((p.folder.as_path(), p.error.as_str()), (fixture.0.as_path(), "That name is already taken"));
    p.begin_new_folder();
    p.location.as_mut().unwrap().insert("a/b");
    p.submit_location();
    assert!(p.location.is_some() && !fixture.0.join("a").exists());
    p.begin_new_folder();
    p.location.as_mut().unwrap().insert("Saved");
    p.submit_location();
    assert_eq!(p.folder, fixture.0.join("Saved"));
    assert!(p.location.is_none() && p.folder.is_dir());
    p.begin_location();
    assert!(!p.creating);
}

#[test]
fn folder_save_answers_with_the_open_folder() {
    let fixture = Fixture::new();
    let p = Picker::new(Request { folder: fixture.0.as_os_str().as_bytes().to_vec(), save: true, directory: true, ..Request::default() });
    assert!(p.name.is_none());
    assert_eq!(p.response().unwrap().paths, vec![fixture.0.as_os_str().as_bytes()]);
}

#[test]
fn blit_clips_and_blends_premultiplied() {
    let mut tile = Pixmap::new(2, 1).unwrap();
    tile.data_mut().copy_from_slice(&[255, 0, 0, 255, 0, 128, 0, 128]);
    let mut c = Canvas::new(3.0, 1.0, 1.0);
    c.pixmap.fill(tiny_skia::Color::from_rgba8(0, 0, 255, 255));
    c.blit(&tile, 1, 0);
    assert_eq!(&c.pixmap.data()[4..8], &[255, 0, 0, 255]);
    assert_eq!(&c.pixmap.data()[8..12], &[0, 128, 127, 255]);
    let before = c.pixmap.data().to_vec();
    for (x, y) in [(-5, 0), (9, 0), (0, -1), (0, 7)] { c.blit(&tile, x, y); }
    assert_eq!(c.pixmap.data(), &before[..]);
    c.blit(&tile, -1, 0);
    assert_eq!(&c.pixmap.data()[..4], &[0, 128, 127, 255]);
}

/// Explicit opt-in: render the actual shared Files UI without a display server
/// or input injection. Output is only written to the requested directory.
#[test]
#[ignore]
fn offscreen_visual_review() {
    let output = PathBuf::from(std::env::var_os("LUMEN_PICKER_SHOTS").expect("set LUMEN_PICKER_SHOTS"));
    fs::create_dir_all(&output).unwrap();
    let fixture = Fixture::new();
    for name in ["Downloads", "Music", "Pictures", "Videos"] { fs::create_dir(fixture.0.join(name)).unwrap(); }
    fs::write(fixture.0.join("Archive.zip"), "archive").unwrap();
    fs::write(fixture.0.join("Report.pdf"), "pdf").unwrap();
    fs::write(fixture.0.join("Design notes.txt"), "Lumen\n\nA calm place for your files.\nShared icons and thumbnails.\n").unwrap();
    let path = fixture.0.join("Landscape.png");
    image::RgbaImage::from_fn(240, 160, |x, y| image::Rgba([40 + (x / 2) as u8, 80 + (y / 2) as u8, 150, 255])).save(&path).unwrap();
    let mut p = fixture.picker(true, false);
    p.request.filters = vec![("All files".into(), vec![]), ("Images".into(), vec![(1, "image/*".into())])];
    let (tx, rx) = channel::channel();
    let worker = thumbs::Thumbnailer::new(tx);
    let jobs: Vec<_> = p.entries.iter().filter(|e| matches!(e.kind, kind::Kind::Image | kind::Kind::Text)).map(|e| Picker::thumb_job(e, 1.0)).collect();
    worker.request(jobs.clone());
    for _ in jobs { let result = rx.recv().unwrap(); p.thumbnails.insert(result.job, result.image); }
    p.select(5, false, false);
    for (name, mode, width, height, scale) in [("picker-grid.png", ViewMode::Grid, 1060.0, 720.0, 1.0), ("picker-list.png", ViewMode::List, 1060.0, 720.0, 1.0), ("picker-small.png", ViewMode::Grid, 720.0, 460.0, 1.0), ("picker-hidpi.png", ViewMode::Grid, 1060.0, 720.0, 2.0)] {
        p.mode = mode;
        let mut canvas = Canvas::new(width, height, scale);
        p.render(&mut canvas, width, height, 1.0);
        canvas.pixmap.save_png(output.join(name)).unwrap();
    }
    p.begin_location();
    p.location.as_mut().unwrap().insert("/a/very/long/path/with/unicode/日本語/and/a/folder/to/visit");
    let mut canvas = Canvas::new(720.0, 460.0, 1.0);
    p.render(&mut canvas, 720.0, 460.0, 1.0);
    canvas.pixmap.save_png(output.join("picker-location.png")).unwrap();
    let mut p = fixture.saving("Quarterly report.pdf");
    p.request.title = "Save File".into();
    p.request.accept_label = "Save".into();
    p.request.filters = vec![("PDF".into(), vec![(0, "*.pdf".into())]), ("All files".into(), vec![(0, "*".into())])];
    p.request.filter = 1;
    p.reload(false);
    let mut canvas = Canvas::new(1060.0, 720.0, 2.0);
    p.render(&mut canvas, 1060.0, 720.0, 2.0);
    canvas.pixmap.save_png(output.join("picker-save.png")).unwrap();
    typed(&mut p, "Report.pdf");
    assert!(p.resolve_save().is_none());
    let mut canvas = Canvas::new(720.0, 460.0, 1.0);
    p.render(&mut canvas, 720.0, 460.0, 1.0);
    canvas.pixmap.save_png(output.join("picker-save-confirm.png")).unwrap();
}
