//! The few of Windows' calls straight to the graphics card's driver (D3DKMT) that have a meaning here. The card itself is reached through Vulkan only, so
//! whoever asks for it this way hears that it can't be: DXVK and vkd3d-proton then do without (it's for sharing pictures between programs).

use std::sync::Arc;

use super::{draw::Bits, give, select, Obj};
use crate::{com::{place, set_word, word}, facts};

pub const NO: i32 = facts::STATUS_NOT_SUPPORTED as i32;

/// Draws into a picture's memory as into a window: what Direct3D 9's GetDC gives a program.
pub unsafe fn draw_into(p: usize) -> i32 {
    let at = |n: &str| p + place("D3DKMT_CREATEDCFROMMEMORY", n);
    let d = |n: &str| *(at(n) as *const u32);
    let (from, w, h, colors) = (word(at("pMemory")), d("Width"), d("Height"), word(at("pColorTable")));
    let bpp = match d("Format") { facts::D3DDDIFMT_A8R8G8B8 | facts::D3DDDIFMT_X8R8G8B8 => 32, facts::D3DDDIFMT_R8G8B8 => 24, facts::D3DDDIFMT_R5G6B5 | facts::D3DDDIFMT_X1R5G5B5 | facts::D3DDDIFMT_A1R5G5B5 => 16, facts::D3DDDIFMT_P8 => 8, _ => return facts::STATUS_INVALID_PARAMETER as i32 };
    if from == 0 || w == 0 || h == 0 || w > 32767 || h > 32767 || (d("Pitch") as u64) < (w as u64 * bpp as u64).div_ceil(8) { return facts::STATUS_INVALID_PARAMETER as i32 }
    // (PALETTEENTRY: red, green, blue, and something nobody uses)
    let colors = if bpp == 8 && colors != 0 { (0..256).map(|i| { let c = (colors + i * 4) as *const u8; (*c as u32) << 16 | (*c.add(1) as u32) << 8 | *c.add(2) as u32 }).collect() } else { Vec::new() };
    let mut b = Bits::theirs(from, w as i32, h as i32, bpp, true, colors);
    b.step = d("Pitch") as isize;
    b.five_six_five = d("Format") == facts::D3DDDIFMT_R5G6B5;
    let (dc, b) = (super::CreateCompatibleDC(0), give(Obj::Bitmap(Arc::new(b))));
    select(dc, b);
    set_word(at("hDc"), dc);
    set_word(at("hBitmap"), b);
    0
}
pub unsafe fn done(p: usize) -> i32 {
    let at = |n: &str| word(p + place("D3DKMT_DESTROYDCFROMMEMORY", n));
    if super::DeleteDC(at("hDc")) == 0 { return facts::STATUS_INVALID_PARAMETER as i32 }
    super::DeleteObject(at("hBitmap"));
    0
}
