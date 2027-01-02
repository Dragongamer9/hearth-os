//! Structs as they are in a 64 and in a 32 bit program, and which message carries which. Written by tools/shapes.py from Microsoft's own `windows` crate
//! 0.101.0 (MIT OR Apache-2.0), which Microsoft makes from its metadata of Windows. Don't change it by hand.
#![allow(dead_code)]

use super::user::Shape;

// (a part: where it is in 64 bit, where in 32, and how many bytes; 0xfffe is an address or a number as long as one, 0xffff a function of the program's)
pub static WNDCLASSW: Shape = Shape { name: "WNDCLASSW", long: 72, short: 40, parts: &[(0, 0, 4), (8, 4, 0xffff), (16, 8, 8), (24, 16, 0xfffe), (32, 20, 0xfffe), (40, 24, 0xfffe), (48, 28, 0xfffe), (56, 32, 0xfffe), (64, 36, 0xfffe)] };
pub static WNDCLASSEXW: Shape = Shape { name: "WNDCLASSEXW", long: 80, short: 48, parts: &[(0, 0, 8), (8, 8, 0xffff), (16, 12, 8), (24, 20, 0xfffe), (32, 24, 0xfffe), (40, 28, 0xfffe), (48, 32, 0xfffe), (56, 36, 0xfffe), (64, 40, 0xfffe), (72, 44, 0xfffe)] };
pub static MSG: Shape = Shape { name: "MSG", long: 48, short: 28, parts: &[(0, 0, 0xfffe), (8, 4, 4), (16, 8, 0xfffe), (24, 12, 0xfffe), (32, 16, 12)] };
pub static PAINTSTRUCT: Shape = Shape { name: "PAINTSTRUCT", long: 72, short: 64, parts: &[(0, 0, 0xfffe), (8, 4, 60)] };
pub static MENUITEMINFOW: Shape = Shape { name: "MENUITEMINFOW", long: 80, short: 48, parts: &[(0, 0, 20), (24, 20, 0xfffe), (32, 24, 0xfffe), (40, 28, 0xfffe), (48, 32, 0xfffe), (56, 36, 0xfffe), (64, 40, 4), (72, 44, 0xfffe)] };
pub static MENUINFO: Shape = Shape { name: "MENUINFO", long: 40, short: 28, parts: &[(0, 0, 16), (16, 16, 0xfffe), (24, 20, 4), (32, 24, 0xfffe)] };
pub static TRACKMOUSEEVENT: Shape = Shape { name: "TRACKMOUSEEVENT", long: 24, short: 16, parts: &[(0, 0, 8), (8, 8, 0xfffe), (16, 12, 4)] };
pub static CURSORINFO: Shape = Shape { name: "CURSORINFO", long: 24, short: 20, parts: &[(0, 0, 8), (8, 8, 0xfffe), (16, 12, 8)] };
pub static FLASHWINFO: Shape = Shape { name: "FLASHWINFO", long: 32, short: 20, parts: &[(0, 0, 4), (8, 4, 0xfffe), (16, 8, 12)] };
pub static GUITHREADINFO: Shape = Shape { name: "GUITHREADINFO", long: 72, short: 48, parts: &[(0, 0, 8), (8, 8, 0xfffe), (16, 12, 0xfffe), (24, 16, 0xfffe), (32, 20, 0xfffe), (40, 24, 0xfffe), (48, 28, 0xfffe), (56, 32, 16)] };
pub static COMBOBOXINFO: Shape = Shape { name: "COMBOBOXINFO", long: 64, short: 52, parts: &[(0, 0, 40), (40, 40, 0xfffe), (48, 44, 0xfffe), (56, 48, 0xfffe)] };
pub static ICONINFO: Shape = Shape { name: "ICONINFO", long: 32, short: 20, parts: &[(0, 0, 12), (16, 12, 0xfffe), (24, 16, 0xfffe)] };
pub static MSGBOXPARAMSW: Shape = Shape { name: "MSGBOXPARAMSW", long: 80, short: 40, parts: &[(0, 0, 4), (8, 4, 0xfffe), (16, 8, 0xfffe), (24, 12, 0xfffe), (32, 16, 0xfffe), (40, 20, 4), (48, 24, 0xfffe), (56, 28, 0xfffe), (64, 32, 0xffff), (72, 36, 4)] };
pub static IMAGEINFO: Shape = Shape { name: "IMAGEINFO", long: 40, short: 32, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 24)] };
pub static LOGBRUSH: Shape = Shape { name: "LOGBRUSH", long: 16, short: 12, parts: &[(0, 0, 8), (8, 8, 0xfffe)] };
pub static BITMAP: Shape = Shape { name: "BITMAP", long: 32, short: 24, parts: &[(0, 0, 20), (24, 20, 0xfffe)] };
pub static DIBSECTION: Shape = Shape { name: "DIBSECTION", long: 104, short: 84, parts: &[(0, 0, 20), (24, 20, 0xfffe), (32, 24, 52), (88, 76, 0xfffe), (96, 80, 4)] };
pub static GCP_RESULTSW: Shape = Shape { name: "GCP_RESULTSW", long: 64, short: 36, parts: &[(0, 0, 4), (8, 4, 0xfffe), (16, 8, 0xfffe), (24, 12, 0xfffe), (32, 16, 0xfffe), (40, 20, 0xfffe), (48, 24, 0xfffe), (56, 28, 8)] };
pub static POLYTEXTW: Shape = Shape { name: "POLYTEXTW", long: 56, short: 40, parts: &[(0, 0, 12), (16, 12, 0xfffe), (24, 16, 20), (48, 36, 0xfffe)] };
pub static OPENFILENAMEW: Shape = Shape { name: "OPENFILENAMEW", long: 152, short: 88, parts: &[(0, 0, 4), (8, 4, 0xfffe), (16, 8, 0xfffe), (24, 12, 0xfffe), (32, 16, 0xfffe), (40, 20, 8), (48, 28, 0xfffe), (56, 32, 4), (64, 36, 0xfffe), (72, 40, 4), (80, 44, 0xfffe), (88, 48, 0xfffe), (96, 52, 8), (104, 60, 0xfffe), (112, 64, 0xfffe), (120, 68, 0xffff), (128, 72, 0xfffe), (136, 76, 0xfffe), (144, 80, 8)] };
pub static BROWSEINFOW: Shape = Shape { name: "BROWSEINFOW", long: 64, short: 32, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 0xfffe), (24, 12, 0xfffe), (32, 16, 4), (40, 20, 0xffff), (48, 24, 0xfffe), (56, 28, 4)] };
pub static SHELLEXECUTEINFOW: Shape = Shape { name: "SHELLEXECUTEINFOW", long: 112, short: 60, parts: &[(0, 0, 8), (8, 8, 0xfffe), (16, 12, 0xfffe), (24, 16, 0xfffe), (32, 20, 0xfffe), (40, 24, 0xfffe), (48, 28, 4), (56, 32, 0xfffe), (64, 36, 0xfffe), (72, 40, 0xfffe), (80, 44, 0xfffe), (88, 48, 4), (96, 52, 0xfffe), (104, 56, 0xfffe)] };
pub static CWPSTRUCT: Shape = Shape { name: "CWPSTRUCT", long: 32, short: 16, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 4), (24, 12, 0xfffe)] };
pub static CBT_CREATEWNDW: Shape = Shape { name: "CBT_CREATEWNDW", long: 16, short: 8, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe)] };
pub static CBTACTIVATESTRUCT: Shape = Shape { name: "CBTACTIVATESTRUCT", long: 16, short: 8, parts: &[(0, 0, 4), (8, 4, 0xfffe)] };
pub static HIGHCONTRASTW: Shape = Shape { name: "HIGHCONTRASTW", long: 16, short: 12, parts: &[(0, 0, 8), (8, 8, 0xfffe)] };
pub static CREATESTRUCTW: Shape = Shape { name: "CREATESTRUCTW", long: 80, short: 48, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 0xfffe), (24, 12, 0xfffe), (32, 16, 20), (56, 36, 0xfffe), (64, 40, 0xfffe), (72, 44, 4)] };
pub static WINDOWPOS: Shape = Shape { name: "WINDOWPOS", long: 40, short: 28, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 20)] };
pub static IMAGELISTDRAWPARAMS: Shape = Shape { name: "IMAGELISTDRAWPARAMS", long: 88, short: 68, parts: &[(0, 0, 4), (8, 4, 0xfffe), (16, 8, 4), (24, 12, 0xfffe), (32, 16, 52)] };
pub static SHFILEOPSTRUCTW: Shape = Shape { name: "SHFILEOPSTRUCTW", long: 56, short: 30, parts: &[(0, 0, 0xfffe), (8, 4, 4), (16, 8, 0xfffe), (24, 12, 0xfffe), (32, 16, 2), (36, 18, 4), (40, 22, 0xfffe), (48, 26, 0xfffe)] };
pub static SHFILEINFOW: Shape = Shape { name: "SHFILEINFOW", long: 696, short: 692, parts: &[(0, 0, 0xfffe), (8, 4, 688)] };
pub static SHFILEINFOA: Shape = Shape { name: "SHFILEINFOA", long: 360, short: 352, parts: &[(0, 0, 0xfffe), (8, 4, 348)] };
pub static DRAWITEMSTRUCT: Shape = Shape { name: "DRAWITEMSTRUCT", long: 64, short: 48, parts: &[(0, 0, 20), (24, 20, 0xfffe), (32, 24, 0xfffe), (40, 28, 16), (56, 44, 0xfffe)] };
pub static MEASUREITEMSTRUCT: Shape = Shape { name: "MEASUREITEMSTRUCT", long: 32, short: 24, parts: &[(0, 0, 20), (24, 20, 0xfffe)] };
pub static DELETEITEMSTRUCT: Shape = Shape { name: "DELETEITEMSTRUCT", long: 32, short: 20, parts: &[(0, 0, 12), (16, 12, 0xfffe), (24, 16, 0xfffe)] };
pub static COMPAREITEMSTRUCT: Shape = Shape { name: "COMPAREITEMSTRUCT", long: 56, short: 32, parts: &[(0, 0, 8), (8, 8, 0xfffe), (16, 12, 4), (24, 16, 0xfffe), (32, 20, 4), (40, 24, 0xfffe), (48, 28, 4)] };
pub static COPYDATASTRUCT: Shape = Shape { name: "COPYDATASTRUCT", long: 24, short: 12, parts: &[(0, 0, 0xfffe), (8, 4, 4), (16, 8, 0xfffe)] };
pub static HELPINFO: Shape = Shape { name: "HELPINFO", long: 40, short: 28, parts: &[(0, 0, 12), (16, 12, 0xfffe), (24, 16, 0xfffe), (32, 20, 8)] };
pub static MDINEXTMENU: Shape = Shape { name: "MDINEXTMENU", long: 24, short: 12, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 0xfffe)] };
pub static BUTTON_IMAGELIST: Shape = Shape { name: "BUTTON_IMAGELIST", long: 32, short: 24, parts: &[(0, 0, 0xfffe), (8, 4, 20)] };
pub static BUTTON_SPLITINFO: Shape = Shape { name: "BUTTON_SPLITINFO", long: 32, short: 20, parts: &[(0, 0, 4), (8, 4, 0xfffe), (16, 8, 12)] };
pub static TVINSERTSTRUCTW: Shape = Shape { name: "TVINSERTSTRUCTW", long: 72, short: 48, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 4), (24, 12, 0xfffe), (32, 16, 8), (40, 24, 0xfffe), (48, 28, 16), (64, 44, 0xfffe)] };
pub static TVITEMW: Shape = Shape { name: "TVITEMW", long: 56, short: 40, parts: &[(0, 0, 4), (8, 4, 0xfffe), (16, 8, 8), (24, 16, 0xfffe), (32, 20, 16), (48, 36, 0xfffe)] };
pub static TVHITTESTINFO: Shape = Shape { name: "TVHITTESTINFO", long: 24, short: 16, parts: &[(0, 0, 12), (16, 12, 0xfffe)] };
pub static TVSORTCB: Shape = Shape { name: "TVSORTCB", long: 24, short: 12, parts: &[(0, 0, 0xfffe), (8, 4, 0xffff), (16, 8, 0xfffe)] };
pub static LVITEMW: Shape = Shape { name: "LVITEMW", long: 88, short: 60, parts: &[(0, 0, 20), (24, 20, 0xfffe), (32, 24, 8), (40, 32, 0xfffe), (48, 36, 12), (64, 48, 0xfffe), (72, 52, 0xfffe), (80, 56, 4)] };
pub static LVCOLUMNW: Shape = Shape { name: "LVCOLUMNW", long: 56, short: 44, parts: &[(0, 0, 12), (16, 12, 0xfffe), (24, 16, 28)] };
pub static LVFINDINFOW: Shape = Shape { name: "LVFINDINFOW", long: 40, short: 24, parts: &[(0, 0, 4), (8, 4, 0xfffe), (16, 8, 0xfffe), (24, 12, 12)] };
pub static LVBKIMAGEW: Shape = Shape { name: "LVBKIMAGEW", long: 40, short: 24, parts: &[(0, 0, 4), (8, 4, 0xfffe), (16, 8, 0xfffe), (24, 12, 12)] };
pub static LVGROUP: Shape = Shape { name: "LVGROUP", long: 152, short: 96, parts: &[(0, 0, 8), (8, 8, 0xfffe), (16, 12, 4), (24, 16, 0xfffe), (32, 20, 20), (56, 40, 0xfffe), (64, 44, 4), (72, 48, 0xfffe), (80, 52, 4), (88, 56, 0xfffe), (96, 60, 4), (104, 64, 0xfffe), (112, 68, 20), (136, 88, 0xfffe), (144, 92, 4)] };
pub static TCITEMW: Shape = Shape { name: "TCITEMW", long: 40, short: 28, parts: &[(0, 0, 12), (16, 12, 0xfffe), (24, 16, 8), (32, 24, 0xfffe)] };
pub static HDITEMW: Shape = Shape { name: "HDITEMW", long: 64, short: 44, parts: &[(0, 0, 8), (8, 8, 0xfffe), (16, 12, 0xfffe), (24, 16, 8), (32, 24, 0xfffe), (40, 28, 8), (48, 36, 0xfffe), (56, 40, 4)] };
pub static HDLAYOUT: Shape = Shape { name: "HDLAYOUT", long: 16, short: 8, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe)] };
pub static TTTOOLINFOW: Shape = Shape { name: "TTTOOLINFOW", long: 72, short: 48, parts: &[(0, 0, 8), (8, 8, 0xfffe), (16, 12, 0xfffe), (24, 16, 16), (40, 32, 0xfffe), (48, 36, 0xfffe), (56, 40, 0xfffe), (64, 44, 0xfffe)] };
pub static TTHITTESTINFOW: Shape = Shape { name: "TTHITTESTINFOW", long: 88, short: 60, parts: &[(0, 0, 0xfffe), (8, 4, 16), (24, 20, 0xfffe), (32, 24, 0xfffe), (40, 28, 16), (56, 44, 0xfffe), (64, 48, 0xfffe), (72, 52, 0xfffe), (80, 56, 0xfffe)] };
pub static TBBUTTON: Shape = Shape { name: "TBBUTTON", long: 32, short: 20, parts: &[(0, 0, 12), (16, 12, 0xfffe), (24, 16, 0xfffe)] };
pub static TBBUTTONINFOW: Shape = Shape { name: "TBBUTTONINFOW", long: 48, short: 32, parts: &[(0, 0, 20), (24, 20, 0xfffe), (32, 24, 0xfffe), (40, 28, 4)] };
pub static TBADDBITMAP: Shape = Shape { name: "TBADDBITMAP", long: 16, short: 8, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe)] };
pub static TBREPLACEBITMAP: Shape = Shape { name: "TBREPLACEBITMAP", long: 40, short: 20, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 0xfffe), (24, 12, 0xfffe), (32, 16, 4)] };
pub static EDITSTREAM: Shape = Shape { name: "EDITSTREAM", long: 20, short: 12, parts: &[(0, 0, 0xfffe), (8, 4, 4), (12, 8, 0xffff)] };
pub static TEXTRANGEW: Shape = Shape { name: "TEXTRANGEW", long: 16, short: 12, parts: &[(0, 0, 8), (8, 8, 0xfffe)] };
pub static FINDTEXTEXW: Shape = Shape { name: "FINDTEXTEXW", long: 24, short: 20, parts: &[(0, 0, 8), (8, 8, 0xfffe), (16, 12, 8)] };
pub static FINDTEXTW: Shape = Shape { name: "FINDTEXTW", long: 16, short: 12, parts: &[(0, 0, 8), (8, 8, 0xfffe)] };
pub static REBARBANDINFOW: Shape = Shape { name: "REBARBANDINFOW", long: 128, short: 100, parts: &[(0, 0, 20), (24, 20, 0xfffe), (32, 24, 8), (40, 32, 0xfffe), (48, 36, 12), (64, 48, 0xfffe), (72, 52, 20), (96, 72, 0xfffe), (104, 76, 24)] };
pub static REBARINFO: Shape = Shape { name: "REBARINFO", long: 16, short: 12, parts: &[(0, 0, 8), (8, 8, 0xfffe)] };
pub static NMTREEVIEWW: Shape = Shape { name: "NMTREEVIEWW", long: 152, short: 104, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 4), (24, 12, 4), (32, 16, 4), (40, 20, 0xfffe), (48, 24, 8), (56, 32, 0xfffe), (64, 36, 16), (80, 52, 0xfffe), (88, 56, 4), (96, 60, 0xfffe), (104, 64, 8), (112, 72, 0xfffe), (120, 76, 16), (136, 92, 0xfffe), (144, 96, 8)] };
pub static NMTVDISPINFOW: Shape = Shape { name: "NMTVDISPINFOW", long: 80, short: 52, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 4), (24, 12, 4), (32, 16, 0xfffe), (40, 20, 8), (48, 28, 0xfffe), (56, 32, 16), (72, 48, 0xfffe)] };
pub static NMTVKEYDOWN: Shape = Shape { name: "NMTVKEYDOWN", long: 30, short: 18, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 4), (24, 12, 6)] };
pub static SELCHANGE: Shape = Shape { name: "SELCHANGE", long: 36, short: 24, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 4), (24, 12, 10)] };
pub static NMTVGETINFOTIPW: Shape = Shape { name: "NMTVGETINFOTIPW", long: 56, short: 28, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 4), (24, 12, 0xfffe), (32, 16, 4), (40, 20, 0xfffe), (48, 24, 0xfffe)] };
pub static NMTTDISPINFOA: Shape = Shape { name: "NMTTDISPINFOA", long: 136, short: 108, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 4), (24, 12, 0xfffe), (32, 16, 80), (112, 96, 0xfffe), (120, 100, 4), (128, 104, 0xfffe)] };
pub static NMTTDISPINFOW: Shape = Shape { name: "NMTTDISPINFOW", long: 216, short: 188, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 4), (24, 12, 0xfffe), (32, 16, 160), (192, 176, 0xfffe), (200, 180, 4), (208, 184, 0xfffe)] };
pub static NMLISTVIEW: Shape = Shape { name: "NMLISTVIEW", long: 64, short: 44, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 4), (24, 12, 28), (56, 40, 0xfffe)] };
pub static NMITEMACTIVATE: Shape = Shape { name: "NMITEMACTIVATE", long: 72, short: 48, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 4), (24, 12, 28), (56, 40, 0xfffe), (64, 44, 4)] };
pub static NMLVDISPINFOW: Shape = Shape { name: "NMLVDISPINFOW", long: 112, short: 72, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 4), (24, 12, 20), (48, 32, 0xfffe), (56, 36, 8), (64, 44, 0xfffe), (72, 48, 12), (88, 60, 0xfffe), (96, 64, 0xfffe), (104, 68, 4)] };
pub static NMLVKEYDOWN: Shape = Shape { name: "NMLVKEYDOWN", long: 30, short: 18, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 4), (24, 12, 6)] };
pub static NMLVFINDITEMW: Shape = Shape { name: "NMLVFINDITEMW", long: 72, short: 40, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 4), (24, 12, 4), (32, 16, 4), (40, 20, 0xfffe), (48, 24, 0xfffe), (56, 28, 12)] };
pub static NMLVCACHEHINT: Shape = Shape { name: "NMLVCACHEHINT", long: 32, short: 20, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 4), (24, 12, 8)] };
pub static NMLVODSTATECHANGE: Shape = Shape { name: "NMLVODSTATECHANGE", long: 40, short: 28, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 4), (24, 12, 16)] };
pub static NMLVGETINFOTIPW: Shape = Shape { name: "NMLVGETINFOTIPW", long: 64, short: 36, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 4), (24, 12, 4), (32, 16, 0xfffe), (40, 20, 12), (56, 32, 0xfffe)] };
pub static NMHEADERW: Shape = Shape { name: "NMHEADERW", long: 40, short: 24, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 4), (24, 12, 8), (32, 20, 0xfffe)] };
pub static NMUPDOWN: Shape = Shape { name: "NMUPDOWN", long: 32, short: 20, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 4), (24, 12, 8)] };
pub static NMTCKEYDOWN: Shape = Shape { name: "NMTCKEYDOWN", long: 30, short: 18, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 4), (24, 12, 6)] };
pub static NMTOOLBARW: Shape = Shape { name: "NMTOOLBARW", long: 96, short: 60, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 4), (24, 12, 4), (32, 16, 12), (48, 28, 0xfffe), (56, 32, 0xfffe), (64, 36, 4), (72, 40, 0xfffe), (80, 44, 16)] };
pub static NMTBGETINFOTIPW: Shape = Shape { name: "NMTBGETINFOTIPW", long: 48, short: 28, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 4), (24, 12, 0xfffe), (32, 16, 8), (40, 24, 0xfffe)] };
pub static NMTBDISPINFOW: Shape = Shape { name: "NMTBDISPINFOW", long: 64, short: 36, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 4), (24, 12, 8), (32, 20, 0xfffe), (40, 24, 4), (48, 28, 0xfffe), (56, 32, 4)] };
pub static NMTBHOTITEM: Shape = Shape { name: "NMTBHOTITEM", long: 40, short: 24, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 4), (24, 12, 12)] };
pub static NMREBARCHILDSIZE: Shape = Shape { name: "NMREBARCHILDSIZE", long: 64, short: 52, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 4), (24, 12, 40)] };
pub static PSHNOTIFY: Shape = Shape { name: "PSHNOTIFY", long: 32, short: 16, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 4), (24, 12, 0xfffe)] };
pub static NMTVCUSTOMDRAW: Shape = Shape { name: "NMTVCUSTOMDRAW", long: 96, short: 60, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 4), (24, 12, 4), (32, 16, 0xfffe), (40, 20, 16), (56, 36, 0xfffe), (64, 40, 4), (72, 44, 0xfffe), (80, 48, 12)] };
pub static NMLVCUSTOMDRAW: Shape = Shape { name: "NMLVCUSTOMDRAW", long: 136, short: 104, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 4), (24, 12, 4), (32, 16, 0xfffe), (40, 20, 16), (56, 36, 0xfffe), (64, 40, 4), (72, 44, 0xfffe), (80, 48, 56)] };
pub static NMTBCUSTOMDRAW: Shape = Shape { name: "NMTBCUSTOMDRAW", long: 160, short: 112, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 4), (24, 12, 4), (32, 16, 0xfffe), (40, 20, 16), (56, 36, 0xfffe), (64, 40, 4), (72, 44, 0xfffe), (80, 48, 0xfffe), (88, 52, 0xfffe), (96, 56, 0xfffe), (104, 60, 52)] };
pub static NMTTCUSTOMDRAW: Shape = Shape { name: "NMTTCUSTOMDRAW", long: 88, short: 52, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 4), (24, 12, 4), (32, 16, 0xfffe), (40, 20, 16), (56, 36, 0xfffe), (64, 40, 4), (72, 44, 0xfffe), (80, 48, 4)] };
pub static NMCUSTOMDRAW: Shape = Shape { name: "NMCUSTOMDRAW", long: 80, short: 48, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 4), (24, 12, 4), (32, 16, 0xfffe), (40, 20, 16), (56, 36, 0xfffe), (64, 40, 4), (72, 44, 0xfffe)] };
pub static NMMOUSE: Shape = Shape { name: "NMMOUSE", long: 56, short: 32, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 4), (24, 12, 0xfffe), (32, 16, 0xfffe), (40, 20, 8), (48, 28, 0xfffe)] };
pub static NMHDR: Shape = Shape { name: "NMHDR", long: 24, short: 12, parts: &[(0, 0, 0xfffe), (8, 4, 0xfffe), (16, 8, 4)] };

/// What a message has behind lParam in a window of that kind, and whether there are as many as wParam says.
pub fn carried(m: u32, class: &str) -> Option<(&'static Shape, bool)> {
    Some(match (m, class) {
        (0x81 | 0x1, _) => (&CREATESTRUCTW, false),
        (0x46 | 0x47, _) => (&WINDOWPOS, false),
        (0x2b, _) => (&DRAWITEMSTRUCT, false),
        (0x2c, _) => (&MEASUREITEMSTRUCT, false),
        (0x2d, _) => (&DELETEITEMSTRUCT, false),
        (0x39, _) => (&COMPAREITEMSTRUCT, false),
        (0x4a, _) => (&COPYDATASTRUCT, false),
        (0x53, _) => (&HELPINFO, false),
        (0x87, _) => (&MSG, false),
        (0x213, _) => (&MDINEXTMENU, false),
        (0x164, _) => (&COMBOBOXINFO, false),
        (0x1602 | 0x1603, _) => (&BUTTON_IMAGELIST, false),
        (0x1607 | 0x1608, _) => (&BUTTON_SPLITINFO, false),
        (0x1100 | 0x1132, _) => (&TVINSERTSTRUCTW, false),
        (0x110c | 0x113e | 0x110d | 0x113f, _) => (&TVITEMW, false),
        (0x1111, _) => (&TVHITTESTINFO, false),
        (0x1115, _) => (&TVSORTCB, false),
        (0x1005 | 0x104b | 0x1006 | 0x104c | 0x1007 | 0x104d | 0x102d | 0x1073 | 0x102e | 0x1074 | 0x102b, _) => (&LVITEMW, false),
        (0x1019 | 0x105f | 0x101a | 0x1060 | 0x101b | 0x1061, _) => (&LVCOLUMNW, false),
        (0x100d | 0x1053, _) => (&LVFINDINFOW, false),
        (0x1044 | 0x108a | 0x1045 | 0x108b, _) => (&LVBKIMAGEW, false),
        (0x1091 | 0x1093 | 0x1095, _) => (&LVGROUP, false),
        (0x1305 | 0x133c | 0x1306 | 0x133d | 0x1307 | 0x133e, _) => (&TCITEMW, false),
        (0x1203 | 0x120b | 0x1204 | 0x120c | 0x1201 | 0x120a, _) => (&HDITEMW, false),
        (0x1205, _) => (&HDLAYOUT, false),
        (0x404 | 0x432 | 0x405 | 0x433 | 0x406 | 0x434 | 0x408 | 0x435 | 0x409 | 0x436 | 0x40b | 0x438 | 0x40c | 0x439 | 0x40e | 0x43a | 0x40f | 0x43b | 0x411 | 0x41e, "tooltips_class32") => (&TTTOOLINFOW, false),
        (0x40a | 0x437, "tooltips_class32") => (&TTHITTESTINFOW, false),
        (0x407, "tooltips_class32") => (&MSG, false),
        (0x414 | 0x444, "ToolbarWindow32") => (&TBBUTTON, true),
        (0x415 | 0x443 | 0x417, "ToolbarWindow32") => (&TBBUTTON, false),
        (0x441 | 0x43f | 0x442 | 0x440, "ToolbarWindow32") => (&TBBUTTONINFOW, false),
        (0x413, "ToolbarWindow32") => (&TBADDBITMAP, false),
        (0x42e, "ToolbarWindow32") => (&TBREPLACEBITMAP, false),
        (0x449 | 0x44a, "RichEdit20W") => (&EDITSTREAM, false),
        (0x44b, "RichEdit20W") => (&TEXTRANGEW, false),
        (0x47c, "RichEdit20W") => (&FINDTEXTEXW, false),
        (0x47b, "RichEdit20W") => (&FINDTEXTW, false),
        (0x401 | 0x40a | 0x406 | 0x40b | 0x41d | 0x41c, "ReBarWindow32") => (&REBARBANDINFOW, false),
        (0x403 | 0x404, "ReBarWindow32") => (&REBARINFO, false),
        _ => return None,
    })
}

/// What comes with a notice (WM_NOTIFY): by its code, and by which kind of window tells.
pub fn noticed(code: u32, who: &str) -> &'static Shape {
    match (code, who) {
        (0xfffffff4, "SysTreeView32") => &NMTVCUSTOMDRAW,
        (0xfffffff4, "SysListView32") => &NMLVCUSTOMDRAW,
        (0xfffffff4, "ToolbarWindow32") => &NMTBCUSTOMDRAW,
        (0xfffffff4, "tooltips_class32") => &NMTTCUSTOMDRAW,
        (0xfffffff4, _) => &NMCUSTOMDRAW,
        (0xfffffffe, "SysListView32") => &NMITEMACTIVATE,
        (0xfffffffe, "msctls_statusbar32") => &NMMOUSE,
        (0xfffffffe, "ToolbarWindow32") => &NMMOUSE,
        (0xfffffffd, "SysListView32") => &NMITEMACTIVATE,
        (0xfffffffd, "msctls_statusbar32") => &NMMOUSE,
        (0xfffffffd, "ToolbarWindow32") => &NMMOUSE,
        (0xfffffffb, "SysListView32") => &NMITEMACTIVATE,
        (0xfffffffb, "msctls_statusbar32") => &NMMOUSE,
        (0xfffffffb, "ToolbarWindow32") => &NMMOUSE,
        (0xfffffffa, "SysListView32") => &NMITEMACTIVATE,
        (0xfffffffa, "msctls_statusbar32") => &NMMOUSE,
        (0xfffffffa, "ToolbarWindow32") => &NMMOUSE,
        (0xfffffe6f | 0xfffffe3e | 0xfffffe6e | 0xfffffe3d | 0xfffffe6b | 0xfffffe3a | 0xfffffe6a | 0xfffffe39 | 0xfffffe67 | 0xfffffe36 | 0xfffffe69 | 0xfffffe38 | 0xfffffe68 | 0xfffffe37, _) => &NMTREEVIEWW,
        (0xfffffe6d | 0xfffffe3c | 0xfffffe6c | 0xfffffe3b | 0xfffffe66 | 0xfffffe35 | 0xfffffe65 | 0xfffffe34, _) => &NMTVDISPINFOW,
        (0xfffffe64, _) => &NMTVKEYDOWN,
        (0x702, _) => &SELCHANGE,
        (0xfffffe63 | 0xfffffe62, _) => &NMTVGETINFOTIPW,
        (0xfffffdf8, _) => &NMTTDISPINFOA,
        (0xfffffdee, _) => &NMTTDISPINFOW,
        (0xffffff9c | 0xffffff9b | 0xffffff9a | 0xffffff99 | 0xffffff98 | 0xffffff94 | 0xffffff93 | 0xffffff91, _) => &NMLISTVIEW,
        (0xffffff8e, _) => &NMITEMACTIVATE,
        (0xffffff6a | 0xffffff4f | 0xffffff69 | 0xffffff4e | 0xffffff97 | 0xffffff51 | 0xffffff96 | 0xffffff50, _) => &NMLVDISPINFOW,
        (0xffffff65, _) => &NMLVKEYDOWN,
        (0xffffff68 | 0xffffff4d, _) => &NMLVFINDITEMW,
        (0xffffff8f, _) => &NMLVCACHEHINT,
        (0xffffff8d, _) => &NMLVODSTATECHANGE,
        (0xffffff63 | 0xffffff62, _) => &NMLVGETINFOTIPW,
        (0xfffffed4 | 0xfffffec0 | 0xfffffed3 | 0xfffffebf | 0xfffffed2 | 0xfffffebe | 0xfffffed1 | 0xfffffebd | 0xfffffecf | 0xfffffebb | 0xfffffece | 0xfffffeba | 0xfffffecd | 0xfffffeb9 | 0xfffffecc | 0xfffffeb8 | 0xfffffeca | 0xfffffec9, _) => &NMHEADERW,
        (0xfffffd2e, _) => &NMUPDOWN,
        (0xfffffdda, _) => &NMTCKEYDOWN,
        (0xfffffd44 | 0xfffffd30 | 0xfffffd3e | 0xfffffd3d | 0xfffffd3a, _) => &NMTOOLBARW,
        (0xfffffd32 | 0xfffffd31, _) => &NMTBGETINFOTIPW,
        (0xfffffd33, _) => &NMTBDISPINFOW,
        (0xfffffd37, _) => &NMTBHOTITEM,
        (0xfffffcb9, _) => &NMREBARCHILDSIZE,
        (0xffffff38 | 0xffffff37 | 0xffffff36 | 0xffffff35 | 0xffffff33 | 0xffffff32 | 0xffffff31 | 0xffffff30 | 0xffffff2f, _) => &PSHNOTIFY,
        _ => &NMHDR,
    }
}
