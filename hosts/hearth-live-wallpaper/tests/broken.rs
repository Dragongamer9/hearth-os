//! Broken and hostile files: thousands of damaged packages, textures, models and lists, each read as a player would.
//! Nothing may panic, take long, or ask for more memory than its limit.
use frame_pkg::{MdlFile, MdlVertex, PkgArchive, TexFile, build_synthetic_pkg, build_synthetic_puppet_mdl, build_synthetic_tex_v3};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// Counts what's held, so a file that asks for gigabytes is caught.
struct Counting;
static HELD: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(0);
// SAFETY: every call is passed on to the system's allocator unchanged.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { MOST.fetch_max(HELD.fetch_add(l.size(), Relaxed) + l.size(), Relaxed); unsafe { System.alloc(l) } }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { HELD.fetch_sub(l.size(), Relaxed); unsafe { System.dealloc(p, l) } }
}
#[global_allocator]
static A: Counting = Counting;

struct Rng(u64);
impl Rng {
    fn n(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 }
    fn to(&mut self, n: usize) -> usize { (self.n() % n.max(1) as u64) as usize }
}
/// Damages a file the ways files get damaged, and the ways somebody would on purpose.
fn damage(r: &mut Rng, good: &[u8]) -> Vec<u8> {
    let mut b = good.to_vec();
    for _ in 0..=r.to(4) {
        if b.is_empty() { break; }
        // most of what matters is at the start: counts, sizes, places
        let near = if r.to(3) > 0 { b.len().min(256) } else { b.len() };
        let i = r.to(near);
        match r.to(6) {
            0 => b.truncate(i),
            1 => b[i] = r.n() as u8,
            2 => for (k, x) in [0xffu8, 0xff, 0xff, [0xff, 0x7f, 0][r.to(3)]].into_iter().enumerate() { if let Some(p) = b.get_mut(i + k) { *p = x; } },
            3 => { let n = r.to(16); let x = vec![r.n() as u8; n]; b.splice(i..i, x); }
            4 => { let e = (i + r.to(32)).min(b.len()); b.drain(i..e); }
            _ => { let v = (r.n() as u32 % 70_000).to_le_bytes(); for (k, x) in v.into_iter().enumerate() { if let Some(p) = b.get_mut(i + k) { *p = x; } } }
        }
    }
    b
}
fn try_all(name: &str, good: &[u8], times: usize, memory: usize, read: impl Fn(&[u8]) + std::panic::RefUnwindSafe) {
    read(good);
    let mut r = Rng(0x9E37_79B9_7F4A_7C15);
    let mut worst = Duration::ZERO;
    for k in 0..times {
        let b = damage(&mut r, good);
        let held = HELD.load(Relaxed);
        MOST.store(held, Relaxed);
        let t = Instant::now();
        let ok = std::panic::catch_unwind(|| read(&b)).is_ok();
        worst = worst.max(t.elapsed());
        let used = MOST.load(Relaxed).saturating_sub(held);
        assert!(ok, "{name}: damaged file {k} made it panic");
        assert!(used <= memory, "{name}: damaged file {k} took {used} bytes (limit {memory})");
        assert!(t.elapsed() < Duration::from_secs(5), "{name}: damaged file {k} took {:?}", t.elapsed());
    }
    println!("{name}: {times} damaged files, slowest {worst:?}");
}
// One test, so the memory counted is one reader's.
#[test]
fn damaged_files_are_refused_not_fatal() {
    let tex = build_synthetic_tex_v3(0, 0, 32, 32, 32, 32, -1, true, &[7u8; 32 * 32 * 4]);
    let pkg = build_synthetic_pkg("PKGV0020", &[("scene.json", br#"{"objects":[]}"#), ("materials/a.tex", &tex), ("../../escape", b"no")]);
    // (the list of files in a package may hold 250,000 names; reading one can't take more than that list and the file)
    try_all("package", &pkg, 40_000, 64 << 20, |b| {
        if let Ok(p) = PkgArchive::from_bytes(b.to_vec()) { for e in p.entries() { let _ = (p.entry_bytes(e).len(), e.safe_relative_path()); } let _ = p.get_bytes("scene.json"); }
    });
    try_all("texture", &tex, 40_000, 1100 << 20, |b| { if let Ok(t) = TexFile::from_bytes_capped(b, 64 << 20) && t.decoded_rgba_bytes(0).is_some_and(|n| n < 64 << 20) { let _ = t.decode_image_to_rgba(0); } });
    let mdl = puppet();
    try_all("model", &mdl, 40_000, 256 << 20, |b| { let _ = MdlFile::from_bytes(b); });
    let project = br#"{"title":"T","type":"scene","file":"scene.json","general":{"properties":{"a":{"order":1,"type":"slider","min":0,"max":1,"value":0.5,"options":[{"label":"x","value":1}]}}},"preset":{"a":1}}"#;
    try_all("project.json", project, 20_000, 32 << 20, |b| { if let Ok(p) = frame_scene::WallpaperProject::parse_str(&String::from_utf8_lossy(b)) { let _ = (p.wallpaper_type(), p.preset_overrides(), p.all_properties().len()); } });
    let scene = br#"{"general":{"orthogonalprojection":{"width":1920,"height":1080},"cameraparallax":true},"objects":[{"id":1,"name":"a","image":"m.json","origin":"1 2 3","size":"4 5","effects":[{"file":"e.json","passes":[{}]}]},{"particle":"p.json","visible":{"user":"x","value":true}}]}"#;
    try_all("scene.json", scene, 20_000, 32 << 20, |b| { let _ = frame_scene::SceneDocument::parse_str(&String::from_utf8_lossy(b)); });
    let vdf = b"\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"/a/b\"\n\t}\n}\n";
    try_all("libraryfolders.vdf", vdf, 20_000, 8 << 20, |b| { let _ = frame_scene::parse_steam_library_paths(&String::from_utf8_lossy(b)); });
    // Lists inside lists, deeper than any stack: refused, not a crash.
    let deep = format!("{}{}", "[".repeat(200_000), "]".repeat(200_000));
    assert!(frame_scene::WallpaperProject::parse_str(&deep).is_err());
    // A package that says a file in it leads out of it.
    let p = PkgArchive::from_bytes(pkg).unwrap();
    assert!(p.entries().iter().find(|e| e.raw_path.contains("escape")).unwrap().safe_relative_path().is_err());
}
/// A small puppet: a triangle, two bones, one animation.
fn puppet() -> Vec<u8> {
    let v = |x: f32, y: f32| MdlVertex { position: [x, y, 0.0], normal: [0.0, 0.0, 1.0], tangent: [1.0, 0.0, 0.0, 1.0], tex_coord: [0.0; 2], tex_coord_extra: [0.0; 2], blend_indices: [0, 1, 0, 0], blend_weights: [0.5, 0.5, 0.0, 0.0] };
    let mut m = [0.0f32; 16];
    for i in 0..4 { m[i * 5] = 1.0; }
    build_synthetic_puppet_mdl("materials/p.json", &[v(0.0, 0.0), v(9.0, 0.0), v(0.0, 9.0)], &[0, 1, 2], &[(-1, m, m), (0, m, m)], &[])
}
