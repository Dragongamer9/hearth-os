//! Shared control colors and geometry for the desktop and native applications.
use crate::Color;

#[derive(Clone, Copy)]
pub struct ControlStyle {
    pub accent: Color,
    pub on_accent: Color,
    pub secondary: Color,
    pub on_secondary: Color,
    pub surface_highest: Color,
    pub outline: Color,
    pub text: Color,
}
impl ControlStyle {
    pub fn slider(self, enabled: bool) -> (Color, Color, Color) {
        // Unfilled track is the same neutral grey as the volume OSD.
        if enabled { (self.accent, self.text.with_alpha(0.25), self.accent) }
        else { (self.text.with_alpha(0.38), self.text.with_alpha(0.12), self.text.with_alpha(0.38)) }
    }
    pub fn button(self, enabled: bool, highlighted: bool) -> (Color, Color) {
        if !enabled { (self.text.with_alpha(0.12), self.text.with_alpha(0.38)) }
        else if highlighted { (self.accent, self.on_accent) }
        else { (self.secondary, self.on_secondary) }
    }
}
