//! The pictures Windows has for everybody's rows of buttons (cut, copy, open, back…), in the desktop's own line style: a program asks for them by number.

use crate::{facts::ui::*, gdi::{draw::Surf, region::Rect}};

/// Each on a square of 16: lines through these points, `z` after one that goes back to where it began.
fn lines(set: u32, n: u32) -> &'static str {
    const SHEET: &str = "4 2 9.5 2 12.5 5 12.5 14 4 14 z|9.5 2 9.5 5 12.5 5";
    const LENS: &str = "9.5 9.5 14 14|6.5 2.5 9.3 3.7 10.5 6.5 9.3 9.3 6.5 10.5 3.7 9.3 2.5 6.5 3.7 3.7 z";
    const FOLDER: &str = "2 12.5 2 4 6 4 7.5 5.5 14 5.5 14 12.5 z";
    match (set, n) {
        (0, STD_CUT) => "4 2 10 11|12 2 6 11|5 11 6.6 12 6 14 4.2 14.3 3 13 3.4 11.4 z|11 11 9.4 12 10 14 11.8 14.3 13 13 12.6 11.4 z",
        (0, STD_COPY) => "6 2.5 13.5 2.5 13.5 10.5 6 10.5 z|10.5 10.5 10.5 13.5 2.5 13.5 2.5 5.5 6 5.5",
        (0, STD_PASTE) => "5.5 3 3.5 3 3.5 14 12.5 14 12.5 3 10.5 3|5.5 1.8 10.5 1.8 10.5 4.2 5.5 4.2 z|6 7.5 10 7.5|6 10.5 10 10.5",
        (0, STD_UNDO) => "5.5 3 2.5 6 5.5 9|2.5 6 10 6 12.6 7.2 13.5 9.5 12.6 11.8 10 13 7 13",
        (0, STD_REDOW) => "10.5 3 13.5 6 10.5 9|13.5 6 6 6 3.4 7.2 2.5 9.5 3.4 11.8 6 13 9 13",
        (0, STD_DELETE) => "2.5 4.5 13.5 4.5|6 4.5 6 2.5 10 2.5 10 4.5|4 4.5 4.7 13.5 11.3 13.5 12 4.5|6.8 7 6.8 11|9.2 7 9.2 11",
        (0, STD_FILENEW) => SHEET,
        (0, STD_FILEOPEN) => "2 12.5 2 4 6 4 7.5 5.5 12.5 5.5 12.5 7.5|2 12.5 4.5 7.5 15 7.5 12.5 12.5 z",
        (0, STD_FILESAVE) => "2.5 2.5 11 2.5 13.5 5 13.5 13.5 2.5 13.5 z|5 2.5 5 6 10 6 10 2.5|4.8 13.5 4.8 9 11.2 9 11.2 13.5",
        (0, STD_PRINTPRE) => "7 14 3 14 3 2 8 2 11 5 11 6|13 13 15 15|10.5 8 12.3 8.7 13 10.5 12.3 12.3 10.5 13 8.7 12.3 8 10.5 8.7 8.7 z",
        (0, STD_PROPERTIES) => "4 2 9.5 2 12.5 5 12.5 14 4 14 z|6 7 10.5 7|6 9.3 10.5 9.3|6 11.6 9 11.6",
        (0, STD_HELP) => "8 1.8 12.4 3.6 14.2 8 12.4 12.4 8 14.2 3.6 12.4 1.8 8 3.6 3.6 z|6 6.3 6.4 5 8 4.4 9.6 5 9.9 6.4 8 8 8 9.2|8 11 8 11.5",
        (0, STD_FIND) => LENS,
        (0, STD_REPLACE) => "2 5 10 5 8 3|10 5 8 7|14 11 6 11 8 9|6 11 8 13",
        (0, STD_PRINT) => "4.5 6 4.5 2 11.5 2 11.5 6|4.5 11.5 2 11.5 2 6 14 6 14 11.5 11.5 11.5|4.5 9 11.5 9 11.5 14 4.5 14 z",
        (4, VIEW_LARGEICONS) => "2.5 2.5 7 2.5 7 7 2.5 7 z|9 2.5 13.5 2.5 13.5 7 9 7 z|2.5 9 7 9 7 13.5 2.5 13.5 z|9 9 13.5 9 13.5 13.5 9 13.5 z",
        (4, VIEW_SMALLICONS) => "2.5 3 5 3 5 5.5 2.5 5.5 z|7 4.2 13.5 4.2|2.5 10 5 10 5 12.5 2.5 12.5 z|7 11.2 13.5 11.2",
        (4, VIEW_LIST) => "2.5 3.5 7 3.5|2.5 6.5 7 6.5|2.5 9.5 7 9.5|2.5 12.5 7 12.5|9 3.5 13.5 3.5|9 6.5 13.5 6.5|9 9.5 13.5 9.5|9 12.5 13.5 12.5",
        (4, VIEW_DETAILS) => "2.5 2.5 13.5 2.5 13.5 13.5 2.5 13.5 z|2.5 6 13.5 6|2.5 9.7 13.5 9.7|6.5 6 6.5 13.5",
        (4, VIEW_SORTNAME) => "3 13 3 3 1 5|3 3 5 5|7.5 4 10 11|12.5 11 10 4|8.3 8.7 11.7 8.7",
        (4, VIEW_SORTSIZE) => "3 13 3 3 1 5|3 3 5 5|7.5 4 9.5 4|7.5 8 11.5 8|7.5 12 14 12",
        (4, VIEW_SORTDATE) => "3 13 3 3 1 5|3 3 5 5|7.5 4 14 4 14 12 7.5 12 z|7.5 6.7 14 6.7|9.5 2.5 9.5 4|12 2.5 12 4",
        (4, VIEW_SORTTYPE) => "3 13 3 3 1 5|3 3 5 5|7.5 3 10 3 10 5.5 7.5 5.5 z|7.5 10 12 10|9.7 7.8 12 12.3 7.5 12.3 z",
        (4, VIEW_PARENTFOLDER) => "2 12.5 2 4 6 4 7.5 5.5 14 5.5 14 12.5 z|8 11 8 7.5 6.3 9.2|8 7.5 9.7 9.2",
        (4, VIEW_NETCONNECT) => "5.5 2.5 10.5 2.5 10.5 6 5.5 6 z|8 6 8 9|3 9 13 9|3 9 3 12|13 9 13 12|8 9 8 12|1.5 12 4.5 12|6.5 12 9.5 12|11.5 12 14.5 12",
        (4, VIEW_NETDISCONNECT) => "5.5 2.5 10.5 2.5 10.5 6 5.5 6 z|8 6 8 8|9.5 9.5 13.5 13.5|13.5 9.5 9.5 13.5|3 9 7 9|3 9 3 12",
        (4, VIEW_NEWFOLDER) => "2 12.5 2 4 6 4 7.5 5.5 14 5.5 14 12.5 z|8 7 8 11|6 9 10 9",
        (4, VIEW_VIEWMENU) => "2.5 4 13.5 4|2.5 8 13.5 8|2.5 12 13.5 12",
        (8, HIST_BACK) => "13 8 3 8 7 4|3 8 7 12",
        (8, HIST_FORWARD) => "3 8 13 8 9 4|13 8 9 12",
        (8, HIST_FAVORITES) | (8, HIST_ADDTOFAVORITES) => "8 2 9.8 6 14.2 6.4 10.9 9.3 11.9 13.6 8 11.3 4.1 13.6 5.1 9.3 1.8 6.4 6.2 6 z",
        (8, HIST_VIEWTREE) => "2.5 2.5 6.5 2.5 6.5 5 2.5 5 z|9 7 13.5 7 13.5 9.5 9 9.5 z|9 11.5 13.5 11.5 13.5 14 9 14 z|4.5 5 4.5 12.7 9 12.7|4.5 8.2 9 8.2",
        (4, _) => FOLDER,
        _ => "",
    }
}
/// How many there are of a set: Windows' number for it with its big pictures is one more.
pub fn many(set: u32) -> u32 { match set & !1 { 0 => 15, 4 => 13, 8 => 5, _ => 0 } }
pub fn draw(s: &Surf, r: Rect, set: u32, n: u32, c: u32) {
    let k = r.w().min(r.h()) as f64 / 16.0;
    let (x0, y0) = ((r.l + r.r) as f64 / 2.0 - 8.0 * k, (r.t + r.b) as f64 / 2.0 - 8.0 * k);
    for l in lines(set & !1, n).split('|').filter(|l| !l.is_empty()) {
        let (l, closed) = l.strip_suffix(" z").map_or((l, false), |l| (l, true));
        let v: Vec<f64> = l.split(' ').filter_map(|n| n.parse().ok()).collect();
        s.stroke(&vec![v.chunks_exact(2).map(|p| (x0 + p[0] * k, y0 + p[1] * k)).collect()], closed, 1.25 * k, c, 13);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_picture_is_there_and_on_its_square() {
        for set in [0, 4, 8] { for n in 0..many(set) {
            let t = lines(set, n);
            assert!(!t.is_empty(), "{set} {n}");
            for l in t.split('|') { let v: Vec<f64> = l.trim_end_matches(" z").split(' ').map(|n| n.parse().unwrap_or_else(|_| panic!("{set} {n}: {l}"))).collect(); assert!(v.len() >= 4 && v.len() % 2 == 0 && v.iter().all(|x| (0.5..=15.5).contains(x)), "{set} {n}: {l}"); }
        } }
    }
}
