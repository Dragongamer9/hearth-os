//! OpenGL's functions with lists of addresses, for a 32 bit program. Made by tools/opengl.py from Khronos' gl.xml
//! (Copyright 2013-2026 The Khronos Group Inc., Apache-2.0): not changed by hand.

use crate::vulkan::small::{Call as C, Many::*, Takes::*};

pub static CALLS: &[C] = &[
    C { name: "glBindBuffersRange", takes: &[Word, Word, Word, Word, Words(A(2)), Words(A(2))], gives: None, slots: 6 },
    C { name: "glBindVertexBuffers", takes: &[Word, Word, Word, Words(A(1)), Word], gives: None, slots: 5 },
    C { name: "glColorPointervINTEL", takes: &[Word, Word, Words(N(4))], gives: None, slots: 3 },
    C { name: "glCompileShaderIncludeARB", takes: &[Word, Word, Words(A(1)), Word], gives: None, slots: 4 },
    C { name: "glCreateShaderProgramv", takes: &[Word, Word, Words(A(1))], gives: Four, slots: 3 },
    C { name: "glGetBufferPointerv", takes: &[Word, Word, OutWords(N(1))], gives: None, slots: 3 },
    C { name: "glGetBufferPointervARB", takes: &[Word, Word, OutWords(N(1))], gives: None, slots: 3 },
    C { name: "glGetNamedBufferPointerv", takes: &[Word, Word, OutWords(N(1))], gives: None, slots: 3 },
    C { name: "glGetNamedBufferPointervEXT", takes: &[Word, Word, OutWords(N(1))], gives: None, slots: 3 },
    C { name: "glGetPointerIndexedvEXT", takes: &[Word, Word, OutWords(N(1))], gives: None, slots: 3 },
    C { name: "glGetPointeri_vEXT", takes: &[Word, Word, OutWords(N(1))], gives: None, slots: 3 },
    C { name: "glGetPointerv", takes: &[Word, OutWords(N(1))], gives: None, slots: 2 },
    C { name: "glGetPointervEXT", takes: &[Word, OutWords(N(1))], gives: None, slots: 2 },
    C { name: "glGetTexParameterPointervAPPLE", takes: &[Word, Word, OutWords(N(1))], gives: None, slots: 3 },
    C { name: "glGetUniformIndices", takes: &[Word, Word, Words(A(1)), Word], gives: None, slots: 4 },
    C { name: "glGetVertexArrayPointeri_vEXT", takes: &[Word, Word, Word, OutWords(N(1))], gives: None, slots: 4 },
    C { name: "glGetVertexArrayPointervEXT", takes: &[Word, Word, OutWords(N(1))], gives: None, slots: 3 },
    C { name: "glGetVertexAttribPointerv", takes: &[Word, Word, OutWords(N(1))], gives: None, slots: 3 },
    C { name: "glGetVertexAttribPointervARB", takes: &[Word, Word, OutWords(N(1))], gives: None, slots: 3 },
    C { name: "glGetVertexAttribPointervNV", takes: &[Word, Word, OutWords(N(1))], gives: None, slots: 3 },
    C { name: "glListDrawCommandsStatesClientNV", takes: &[Word, Word, Words(A(6)), Word, Word, Word, Word], gives: None, slots: 7 },
    C { name: "glMultiDrawElements", takes: &[Word, Word, Word, Words(A(4)), Word], gives: None, slots: 5 },
    C { name: "glMultiDrawElementsBaseVertex", takes: &[Word, Word, Word, Words(A(4)), Word, Word], gives: None, slots: 6 },
    C { name: "glMultiDrawElementsEXT", takes: &[Word, Word, Word, Words(A(4)), Word], gives: None, slots: 5 },
    C { name: "glMultiModeDrawElementsIBM", takes: &[Word, Word, Word, Words(A(4)), Word, Word], gives: None, slots: 6 },
    C { name: "glNormalPointervINTEL", takes: &[Word, Words(N(4))], gives: None, slots: 2 },
    C { name: "glShaderSource", takes: &[Word, Word, Words(A(1)), Word], gives: None, slots: 4 },
    C { name: "glShaderSourceARB", takes: &[Word, Word, Words(A(1)), Word], gives: None, slots: 4 },
    C { name: "glTexCoordPointervINTEL", takes: &[Word, Word, Words(N(4))], gives: None, slots: 3 },
    C { name: "glTransformFeedbackVaryings", takes: &[Word, Word, Words(A(1)), Word], gives: None, slots: 4 },
    C { name: "glTransformFeedbackVaryingsEXT", takes: &[Word, Word, Words(A(1)), Word], gives: None, slots: 4 },
    C { name: "glVDPAUMapSurfacesNV", takes: &[Word, Words(A(0))], gives: None, slots: 2 },
    C { name: "glVDPAUUnmapSurfacesNV", takes: &[Word, Words(A(0))], gives: None, slots: 2 },
    C { name: "glVertexArrayVertexBuffers", takes: &[Word, Word, Word, Word, Words(A(2)), Word], gives: None, slots: 6 },
    C { name: "glVertexPointervINTEL", takes: &[Word, Word, Words(N(4))], gives: None, slots: 3 },
];
/// Ones with a list we can't know the length of.
pub const NOT_HERE: &[&str] = &["glColorPointerListIBM", "glDrawCommandsNV", "glDrawCommandsStatesNV", "glEdgeFlagPointerListIBM", "glFogCoordPointerListIBM", "glGetVariantPointervEXT", "glIndexPointerListIBM", "glNormalPointerListIBM", "glReleaseClientPointerRangeMESA", "glReplacementCodePointerSUN", "glSecondaryColorPointerListIBM", "glTexCoordPointerListIBM", "glVertexPointerListIBM"];
