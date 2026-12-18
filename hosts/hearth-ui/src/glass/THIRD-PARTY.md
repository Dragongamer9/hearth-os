# Third-party code in hearth_ui::glass

Hearth's Liquid Glass for its Rust apps adapts code from **rust-glass**:

- Project: https://github.com/MasterKPG/rust-glass (read at commit 92ca11a5902f4804cac4dda4d287b0f44c18914d, Nov 28, 2026)
- Author: Mohammad Amara
- License: MIT OR Apache-2.0 (dual licensed). Hearth uses it under the **MIT License**, reproduced below.
- The crate is not a dependency: its technique was adapted into these files (each says what it took):
  - `glass.wgsl`: from `crates/rust-glass/src/gpu/glass.wgsl` and `common.wgsl` (the squircle outline, the smooth
    union of shapes, the bevel lens with its inner, outer and pinch bends, colour dispersion, the face, the tint, the
    directional light, the dark edge, the specular rim, the press light and the light-tinted shadow). The backdrop is
    drawn by the shader itself instead of read from a texture (see the comment at its top).
  - `engine.rs`: the material presets and corner shapes from `crates/rust-glass/src/material.rs`.
  - `widgets.rs`: the thumb's lift and stretch from `widgets/thumb.rs`, the blob from `widgets/tab_bar.rs`, the drops
    from `widgets/button.rs` (SplitButton), the rubber band from `widgets/press.rs`.
  - `../motion.rs` (`Spring`, `Tuning`, `rubber_band`): from `crates/rust-glass/src/animation.rs`.

rust-glass's author doesn't take contributions; nothing is sent back.

## MIT License (rust-glass)

MIT License

Copyright (c) 2026 Mohammad Amara

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
