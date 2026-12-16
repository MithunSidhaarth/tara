//! Where widgets go. A widget lands as close as possible to where it was asked to be,
//! but never off the screen and never on top of another widget.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

const GAP: f32 = 12.0;
const EDGE: f32 = 8.0;
const GRID: f32 = 8.0;

pub fn overlaps(a: &Rect, b: &Rect) -> bool {
    a.x < b.x + b.w + GAP && b.x < a.x + a.w + GAP && a.y < b.y + b.h + GAP && b.y < a.y + a.h + GAP
}

pub fn nearest_free(want: Rect, taken: &[Rect], screen_w: f32, screen_h: f32) -> Rect {
    let max_x = (screen_w - want.w - EDGE).max(0.0);
    let max_y = (screen_h - want.h - EDGE).max(0.0);
    let (min_x, min_y) = (EDGE.min(max_x), EDGE.min(max_y));
    let start = Rect { x: want.x.clamp(min_x, max_x), y: want.y.clamp(min_y, max_y), ..want };
    let free = |r: &Rect| !taken.iter().any(|t| overlaps(r, t));
    if free(&start) {
        return start;
    }
    let mut best: Option<(f32, Rect)> = None;
    let mut consider = |x: f32, y: f32| {
        let r = Rect { x, y, ..want };
        let d = (x - start.x).powi(2) + (y - start.y).powi(2);
        if best.map_or(true, |(bd, _)| d < bd) && free(&r) {
            best = Some((d, r));
        }
    };
    let mut y = min_y;
    loop {
        let mut x = min_x;
        loop {
            consider(x, y);
            if x >= max_x {
                break;
            }
            x = (x + GRID).min(max_x);
        }
        if y >= max_y {
            break;
        }
        y = (y + GRID).min(max_y);
    }
    // A screen too small to hold everything: overlapping beats disappearing.
    best.map(|(_, r)| r).unwrap_or(start)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }

    #[test]
    fn free_spot_is_kept() {
        assert_eq!(nearest_free(r(100.0, 100.0, 300.0, 200.0), &[], 1536.0, 816.0), r(100.0, 100.0, 300.0, 200.0));
    }

    #[test]
    fn stays_on_screen() {
        let p = nearest_free(r(5000.0, -90.0, 300.0, 200.0), &[], 1536.0, 816.0);
        assert_eq!(p, r(1228.0, 8.0, 300.0, 200.0));
    }

    #[test]
    fn never_overlaps_when_there_is_room() {
        let taken = [r(28.0, 28.0, 340.0, 198.0), r(1136.0, 28.0, 372.0, 260.0)];
        for (x, y) in [(28.0, 28.0), (100.0, 90.0), (1200.0, 200.0), (900.0, 100.0)] {
            let p = nearest_free(r(x, y, 340.0, 280.0), &taken, 1536.0, 816.0);
            assert!(taken.iter().all(|t| !overlaps(&p, t)), "{p:?} overlaps");
            assert!(p.x >= 0.0 && p.y >= 0.0 && p.x + p.w <= 1536.0 && p.y + p.h <= 816.0);
        }
    }

    #[test]
    fn impossible_fit_still_returns_something_on_screen() {
        let taken = [r(0.0, 0.0, 400.0, 300.0)];
        let p = nearest_free(r(50.0, 50.0, 340.0, 200.0), &taken, 400.0, 300.0);
        assert!(p.x + p.w <= 400.0 && p.y + p.h <= 300.0);
    }
}
