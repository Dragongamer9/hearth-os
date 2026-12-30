//! Export the original Lumen XCursor theme and an optional contact sheet.
//! cargo run --example cursor-theme -- OUTPUT_DIRECTORY [CONTACT_SHEET.png]
#[path = "../src/cursor/theme.rs"]
mod theme;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let directory = args.next().ok_or("usage: cursor-theme OUTPUT_DIRECTORY [CONTACT_SHEET.png]")?;
    theme::export(std::path::Path::new(&directory), theme::SIZES)?;
    if let Some(preview) = args.next() {
        contact_sheet(std::path::Path::new(&preview))?;
    }
    println!("Exported {} cursor theme to {}", theme::NAME, std::path::Path::new(&directory).display());
    Ok(())
}

fn contact_sheet(path: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    use resvg::{tiny_skia::{Pixmap, Transform}, usvg};
    let mut content = String::new();
    for (panel, (bg, fg)) in [("#eeeeee", "#202020"), ("#202020", "#eeeeee")].into_iter().enumerate() {
        let offset = panel * 500;
        content.push_str(&format!(r##"<rect x="0" y="{offset}" width="1008" height="500" fill="{bg}"/><text x="24" y="{}" fill="{fg}" font-size="19">Lumen — original rounded monochrome cursors · 24 / 48 px</text>"##, offset + 30));
        for (index, icon) in theme::ICONS.iter().enumerate() {
            let x = 18 + index % 6 * 166;
            let y = offset + 52 + index / 6 * 74;
            for (size, dx) in [(24, 12), (48, 60)] {
                content.push_str(&format!(r#"<g transform="translate({} {y}) scale({})">{}</g>"#, x + dx, size as f32 / 24., theme::svg(*icon, 0)));
            }
            content.push_str(&format!(r##"<text x="{x}" y="{}" fill="{fg}" font-size="12">{}</text>"##, y + 63, icon.name()));
        }
    }
    let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="1008" height="1000">{content}</svg>"#);
    let mut options = usvg::Options::default();
    options.font_family = "Inter".into();
    options.fontdb_mut().load_font_data(include_bytes!("../assets/fonts/Inter-Regular.ttf").to_vec());
    let tree = usvg::Tree::from_str(&svg, &options)?;
    let mut pixmap = Pixmap::new(1008, 1000).unwrap();
    resvg::render(&tree, Transform::identity(), &mut pixmap.as_mut());
    pixmap.save_png(path)?;
    Ok(())
}
