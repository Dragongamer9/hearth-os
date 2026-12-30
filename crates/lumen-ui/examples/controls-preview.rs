//! Render the shared desktop/app controls for a light/dark visual review.
use lumen_ui::{Color, canvas::{Canvas, Fonts, Weight, Align}, controls::ControlStyle};
fn main() {
    let out = std::env::args().nth(1).expect("output PNG path");
    let fonts = Fonts::load(None);
    let mut canvas = Canvas::new(960.0, 500.0, 1.5);
    for (column, dark) in [false, true].into_iter().enumerate() {
        let x = column as f32 * 480.0;
        let accent = Color::from_u8(0, 120, 215);
        let surface = if dark { Color::from_u8(30, 30, 30) } else { Color::from_u8(255, 255, 255) };
        let text = if dark { Color::from_u8(245, 245, 245) } else { Color::from_u8(32, 32, 32) };
        let style = ControlStyle { accent, on_accent: Color::from_u8(255, 255, 255),
            secondary: accent.with_alpha(0.28), on_secondary: text,
            surface_highest: if dark { Color::from_u8(62, 62, 62) } else { Color::from_u8(225, 225, 225) },
            outline: Color::from_u8(128, 128, 128), text };
        canvas.rounded_rect(x, 0.0, 480.0, 500.0, 0.0, surface);
        canvas.text(&fonts, if dark { "Dark" } else { "Light" }, x + 24.0, 30.0, 22.0, Weight::Medium, Align::Start, text);
        for (i, label) in ["Desktop sound", "Settings volume", "Videos volume", "Videos timeline"].iter().enumerate() {
            let y = 78.0 + i as f32 * 65.0;
            canvas.text(&fonts, label, x + 24.0, y, 13.0, Weight::Medium, Align::Start, text);
            canvas.control_slider(x + 190.0, y, 250.0, 0.6, style, true);
        }
        for (i, label) in ["Wi-Fi", "Bluetooth", "Settings"].iter().enumerate() {
            let sx = x + 30.0 + i as f32 * 150.0;
            canvas.text(&fonts, label, sx, 360.0, 13.0, Weight::Medium, Align::Start, text);
            canvas.toggle(sx, 382.0, true, true, false, style);
            canvas.toggle(sx + 64.0, 382.0, false, true, false, style);
        }
        canvas.control_slider(x + 30.0, 465.0, 250.0, 0.6, style, false);
        canvas.toggle(x + 360.0, 449.0, true, false, false, style);
    }
    canvas.pixmap.save_png(out).unwrap();
}
