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
    closer_than(GAP, a, b)
}

fn closer_than(gap: f32, a: &Rect, b: &Rect) -> bool {
    a.x < b.x + b.w + gap && b.x < a.x + a.w + gap && a.y < b.y + b.h + gap && b.y < a.y + a.h + gap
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

/// Space between the edge of the screen and the widgets Tara places, and between those widgets.
const MARGIN: f32 = 28.0;
const COLUMN_GAP: f32 = 16.0;

/// A widget that needs a place.
#[derive(Clone)]
pub struct Item {
    pub id: &'static str,
    /// S, M and L at zoom 1. All the same for a widget with one size.
    pub sizes: [(f32, f32); 3],
    pub size: usize,
    pub zoom: f32,
    /// The user chose the size, so it stays.
    pub own_size: bool,
    /// Where the user put it. None: Tara finds a place.
    pub spot: Option<(f32, f32)>,
}

impl Item {
    fn wh(&self) -> (f32, f32) {
        let (w, h) = self.sizes[self.size];
        (w * self.zoom, h * self.zoom)
    }
}

/// Top to bottom in each column, and the column each belongs to.
const HOMES: [(&str, Home); 10] = [
    ("clock", Home::Left),
    ("cal", Home::Left),
    ("screen", Home::Left),
    ("note", Home::Second),
    ("now", Home::Second),
    ("arc", Home::Second),
    ("favs", Home::Right),
    ("used", Home::Right),
    ("folders", Home::Right),
    ("csage", Home::BesideRight),
];
/// When there isn't room for everything, the first of these gets smaller first.
const SHRINK: [&str; 9] = ["csage", "arc", "now", "note", "screen", "used", "cal", "favs", "clock"];

#[derive(Clone, Copy, PartialEq)]
enum Home {
    Left,
    Second,
    BesideRight,
    Right,
}

/// A column: widgets share its left edge, or its right edge on the right half of the screen.
#[derive(Clone, Copy, Debug)]
pub struct Column {
    x: f32,
    from_right: bool,
}

/// The highest free place for a `w` by `h` widget in a column.
fn in_column(c: Column, (w, h): (f32, f32), taken: &[Rect], sw: f32, sh: f32) -> Option<Rect> {
    let x = if c.from_right { c.x - w } else { c.x };
    if x < MARGIN - 0.5 || x + w > sw - MARGIN + 0.5 {
        return None;
    }
    let mut tops: Vec<f32> = taken.iter().map(|t| t.y + t.h + COLUMN_GAP).collect();
    tops.push(MARGIN);
    tops.sort_by(f32::total_cmp);
    tops.into_iter()
        .map(|y| Rect { x, y, w, h })
        .find(|r| r.y >= MARGIN && r.y + h <= sh - MARGIN + 0.5 && !taken.iter().any(|t| closer_than(COLUMN_GAP - 0.5, r, t)))
}

/// The columns in the order a widget tries them: its own first, then the next ones along.
fn columns_for(home: Home, items: &[Item], sw: f32) -> Vec<Column> {
    let widest = |is: &dyn Fn(Home) -> bool| {
        items
            .iter()
            .filter(|i| HOMES.iter().any(|(id, h)| *id == i.id && is(*h)))
            .map(|i| i.wh().0)
            .fold(0.0, f32::max)
    };
    let (mut start, mut end) = (MARGIN, sw - MARGIN);
    let (mut left, mut right) = (None, None);
    let w = widest(&|h| h == Home::Left);
    if w > 0.0 {
        left = Some(Column { x: start, from_right: false });
        start += w + COLUMN_GAP;
    }
    let w = widest(&|h| h == Home::Right);
    if w > 0.0 {
        right = Some(Column { x: end, from_right: true });
        end -= w + COLUMN_GAP;
    }
    // As many columns as fit in between. The last one hangs off the right-hand column.
    let mid = match widest(&|h| h == Home::Second || h == Home::BesideRight) {
        w if w > 0.0 => w,
        _ => 300.0,
    };
    let n = ((end - start + COLUMN_GAP) / (mid + COLUMN_GAP)).floor().max(0.0) as usize;
    let mut between: Vec<Column> = (0..n).map(|i| Column { x: start + i as f32 * (mid + COLUMN_GAP), from_right: false }).collect();
    if n >= 2 {
        between[n - 1] = Column { x: end, from_right: true };
    }
    match home {
        Home::Left => left.into_iter().chain(between).chain(right).collect(),
        Home::Second => between.into_iter().chain(left).chain(right).collect(),
        Home::BesideRight => between.into_iter().rev().chain(right).chain(left).collect(),
        Home::Right => right.into_iter().chain(between.into_iter().rev()).chain(left).collect(),
    }
}

fn home_of(id: &str) -> Home {
    HOMES.iter().find(|(h, _)| *h == id).map_or(Home::Second, |(_, h)| *h)
}

/// Every widget's place in the columns as if the user had moved none of them.
/// None for one that doesn't fit. The search bar is always at the bottom centre.
fn slots(items: &[Item], sw: f32, sh: f32) -> Vec<Option<Rect>> {
    let mut out: Vec<Option<Rect>> = vec![None; items.len()];
    let mut taken = Vec::new();
    if let Some(i) = items.iter().position(|i| i.id == "find") {
        let (w, h) = items[i].wh();
        let r = Rect { x: ((sw - w) / 2.0).max(0.0), y: (sh - MARGIN - h).max(0.0), w, h };
        out[i] = Some(r);
        taken.push(r);
    }
    let mut left_over = Vec::new();
    // everyone gets a go at their own column before anyone moves to another
    for (id, home) in HOMES {
        let Some(i) = items.iter().position(|i| i.id == id) else { continue };
        match columns_for(home, items, sw).first().and_then(|c| in_column(*c, items[i].wh(), &taken, sw, sh)) {
            Some(r) => {
                out[i] = Some(r);
                taken.push(r);
            }
            None => left_over.push((i, home)),
        }
    }
    for (i, home) in left_over {
        out[i] = columns_for(home, items, sw).into_iter().find_map(|c| in_column(c, items[i].wh(), &taken, sw, sh));
        taken.extend(out[i]);
    }
    out
}

/// Gives every widget a place, and makes the ones the user hasn't sized smaller if that is
/// what it takes. Returns each item's rectangle; its size and zoom are changed in place.
/// A spot the user chose only gives way to the edge of the screen, or to a placed widget before it.
pub fn arrange(items: &mut [Item], sw: f32, sh: f32) -> Vec<Rect> {
    let wanted = items.to_vec();
    let mut best = slots(items, sw, sh);
    // one more widget at S each time, then everything scaled down
    for step in 1..=SHRINK.len() + 3 {
        if best.iter().all(Option::is_some) {
            break;
        }
        let mut smaller = wanted.clone();
        let zoom = 1.0 - 0.1 * step.saturating_sub(SHRINK.len()) as f32;
        for i in smaller.iter_mut().filter(|i| !i.own_size && i.id != "find") {
            if SHRINK.iter().take(step).any(|s| *s == i.id) {
                i.size = 0;
            }
            i.zoom *= zoom;
        }
        best = slots(&smaller, sw, sh);
        items.clone_from_slice(&smaller);
    }

    let mut out = vec![Rect { x: 0.0, y: 0.0, w: 0.0, h: 0.0 }; items.len()];
    let mut taken = Vec::new();
    for (i, item) in items.iter_mut().enumerate() {
        if let Some((x, y)) = item.spot {
            let place = |(w, h): (f32, f32)| nearest_free(Rect { x, y, w, h }, &taken, sw, sh);
            let mut at = place(item.wh());
            // Folders grow when more are chosen, so they may have to get smaller to fit.
            while item.id == "folders" && item.zoom > ZOOM.0 + 0.05 && (at.h > sh || taken.iter().any(|t| overlaps(&at, t))) {
                item.zoom = (item.zoom - 0.1).max(ZOOM.0);
                at = place(item.wh());
            }
            out[i] = at;
            taken.push(at);
        }
    }
    for (i, item) in items.iter().enumerate().filter(|(_, i)| i.spot.is_none()) {
        let clear = |r: &Rect, taken: &[Rect]| !taken.iter().any(|t| overlaps(r, t));
        let (w, h) = item.wh();
        // the others' slots are spoken for as well
        let mut busy = taken.clone();
        busy.extend(items.iter().zip(&best).skip(i + 1).filter(|(o, _)| o.spot.is_none()).filter_map(|(_, r)| *r));
        out[i] = best[i]
            .filter(|r| clear(r, &taken))
            .or_else(|| columns_for(home_of(item.id), items, sw).into_iter().find_map(|c| in_column(c, (w, h), &busy, sw, sh)))
            .unwrap_or_else(|| {
                let (x, y) = best[i].map_or((MARGIN, MARGIN), |r| (r.x, r.y));
                nearest_free(Rect { x, y, w, h }, &busy, sw, sh)
            });
        taken.push(out[i]);
    }
    out
}

/// The smallest and largest a widget can be scaled.
pub const ZOOM: (f32, f32) = (0.7, 1.6);

/// Which of a widget's sizes (S, M, L, each given at zoom 1) and what zoom come closest to
/// the `want` the user pulled the corner to, without growing past `room`.
pub fn pick_size(sizes: [(f32, f32); 3], want: (f32, f32), room: (f32, f32)) -> (usize, f32) {
    let mut best = (f32::MAX, 1, ZOOM.0);
    // M first, so a widget with one size stays M
    for i in [1, 0, 2] {
        let (w, h) = sizes[i];
        let most = ZOOM.1.min(room.0 / w).min(room.1 / h);
        if most < ZOOM.0 {
            continue; // doesn't fit even at its smallest
        }
        let mut z = ((want.0 * w + want.1 * h) / (w * w + h * h)).clamp(ZOOM.0, most);
        if (z - 1.0).abs() < 0.08 && most >= 1.0 {
            z = 1.0;
        }
        // how far its corner lands from the pointer, and a little for being scaled at all
        let miss = (w * z - want.0).hypot(h * z - want.1) / want.0.hypot(want.1).max(1.0) + 0.25 * z.ln().abs();
        if miss < best.0 {
            best = (miss, i, z);
        }
    }
    (best.1, best.2)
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

    const ALL: [&str; 10] = ["find", "clock", "favs", "used", "cal", "screen", "note", "csage", "now", "arc"];
    const SCREENS: [(f32, f32); 5] = [(2048.0, 1280.0), (1920.0, 1032.0), (1536.0, 816.0), (1366.0, 720.0), (1280.0, 672.0)];

    fn item(id: &'static str) -> Item {
        let sizes = match id {
            "find" => [(460.0, 58.0); 3],
            "clock" => [(220.0, 124.0), (372.0, 210.0), (460.0, 250.0)],
            "favs" => [(196.0, 126.0), (372.0, 222.0), (460.0, 318.0)],
            "used" => [(220.0, 192.0), (372.0, 284.0), (460.0, 422.0)],
            "cal" => [(220.0, 124.0), (300.0, 300.0), (372.0, 372.0)],
            "screen" => [(220.0, 140.0), (300.0, 354.0), (372.0, 424.0)],
            "note" => [(300.0, 220.0); 3],
            "csage" => [(220.0, 124.0), (300.0, 196.0), (372.0, 250.0)],
            "now" => [(220.0, 100.0), (300.0, 140.0), (372.0, 220.0)],
            _ => [(220.0, 142.0), (300.0, 180.0), (372.0, 258.0)],
        };
        Item { id, sizes, size: 1, zoom: 1.0, own_size: false, spot: None }
    }

    fn check(items: &[Item], out: &[Rect], sw: f32, sh: f32) {
        let what = format!("{sw}x{sh} {:?}", items.iter().zip(out).map(|(i, r)| (i.id, i.size, i.zoom, *r)).collect::<Vec<_>>());
        for (i, a) in out.iter().enumerate() {
            assert!(a.x >= 0.0 && a.y >= 0.0 && a.x + a.w <= sw && a.y + a.h <= sh, "{} is off screen: {what}", items[i].id);
            for (j, b) in out.iter().enumerate().skip(i + 1) {
                assert!(!overlaps(a, b), "{} is on {}: {what}", items[i].id, items[j].id);
            }
        }
    }

    #[test]
    fn every_screen_gets_tidy_columns() {
        let defaults = ["find", "clock", "favs", "used", "cal"];
        let with_new = ["find", "clock", "favs", "used", "cal", "now", "arc"];
        for (sw, sh) in SCREENS {
            for set in [&defaults[..], &with_new[..], &ALL[..]] {
                let mut items: Vec<Item> = set.iter().map(|id| item(id)).collect();
                let out = arrange(&mut items, sw, sh);
                check(&items, &out, sw, sh);
                for (i, r) in items.iter().zip(&out).filter(|(i, _)| i.id != "find") {
                    let on_edge = columns_for(home_of(i.id), &items, sw)
                        .iter()
                        .any(|c| (if c.from_right { r.x + r.w } else { r.x } - c.x).abs() < 0.5);
                    assert!(on_edge, "{} at {sw}x{sh} is on no column edge: {r:?}", i.id);
                }
            }
        }
    }

    #[test]
    fn app_folders_fit_beside_the_usual_widgets() {
        for (sw, sh) in SCREENS {
            for rows in [1.0, 2.0, 3.0] {
                let mut items: Vec<Item> = ["find", "clock", "favs", "used", "cal", "folders"].iter().map(|id| item(id)).collect();
                items[5].sizes = [(372.0, rows * 216.0 - 12.0); 3]; // two folders, four, six
                let out = arrange(&mut items, sw, sh);
                check(&items, &out, sw, sh);
            }
        }
    }

    #[test]
    fn app_folders_fit_beside_widgets_the_user_placed() {
        for (sw, sh) in SCREENS {
            let mut items: Vec<Item> = ["find", "clock", "favs", "used", "cal"].iter().map(|id| item(id)).collect();
            let home = arrange(&mut items, sw, sh);
            for (i, r) in items.iter_mut().zip(&home) {
                i.spot = Some((r.x, r.y));
                i.own_size = true;
            }
            items.push(item("folders"));
            for rows in [1.0, 2.0, 3.0] {
                items[5].sizes = [(372.0, rows * 216.0 - 12.0); 3];
                let mut now = items.clone();
                let out = arrange(&mut now, sw, sh);
                check(&now, &out, sw, sh);
                assert_eq!(out[..5], home[..], "the others stay where the user put them");
            }
        }
    }

    #[test]
    fn placed_folders_get_smaller_when_more_are_chosen() {
        for (sw, sh) in [(1920.0, 1032.0), (1536.0, 816.0), (1366.0, 720.0), (1280.0, 672.0), (1093.0, 566.0)] {
            let mut items: Vec<Item> = ["find", "clock", "favs", "used", "cal", "folders"].iter().map(|id| item(id)).collect();
            items[5].sizes = [(372.0, 204.0); 3]; // two folders
            let home = arrange(&mut items, sw, sh);
            for (i, r) in items.iter_mut().zip(&home) {
                i.spot = Some((r.x, r.y));
                i.own_size = true;
            }
            for count in 2..=6 {
                let rows = (count as f32 / 2.0).ceil();
                items[5].sizes = [(372.0, rows * 216.0 - 12.0); 3];
                let mut more = items.clone();
                let out = arrange(&mut more, sw, sh);
                check(&more, &out, sw, sh);
                assert_eq!(out[..5], home[..5], "the others stay where the user put them");
            }
            // back to two, and they are as big as before
            items[5].sizes = [(372.0, 204.0); 3];
            assert_eq!(arrange(&mut items, sw, sh), home);
        }
    }

    #[test]
    fn a_big_screen_keeps_the_places_it_always_had() {
        let mut items: Vec<Item> = ALL.iter().map(|id| item(id)).collect();
        let out = arrange(&mut items, 2048.0, 1280.0);
        let at = |id: &str| items.iter().zip(&out).find(|(i, _)| i.id == id).map(|(_, r)| (r.x, r.y)).unwrap();
        assert!(items.iter().all(|i| i.size == 1 && i.zoom == 1.0));
        assert_eq!(at("clock"), (28.0, 28.0));
        assert_eq!(at("cal"), (28.0, 254.0));
        assert_eq!(at("screen"), (28.0, 570.0));
        assert_eq!(at("note"), (416.0, 28.0));
        assert_eq!(at("now"), (416.0, 264.0));
        assert_eq!(at("arc"), (416.0, 420.0));
        assert_eq!(at("favs"), (1648.0, 28.0));
        assert_eq!(at("used"), (1648.0, 266.0));
        assert_eq!(at("csage"), (1332.0, 28.0));
        assert_eq!(at("find"), (794.0, 1194.0));
    }

    #[test]
    fn moving_one_widget_moves_no_other() {
        for (sw, sh) in SCREENS {
            let mut items: Vec<Item> = ALL.iter().map(|id| item(id)).collect();
            let before = arrange(&mut items, sw, sh);
            // the clock is dragged somewhere, and is where the user left it
            let free = nearest_free(Rect { x: 600.0, y: 300.0, ..before[1] }, &before, sw, sh);
            items[1].spot = Some((free.x, free.y));
            items[1].own_size = true;
            let after = arrange(&mut items, sw, sh);
            assert_eq!((after[1].x, after[1].y), (free.x, free.y));
            if !before.iter().enumerate().any(|(i, b)| i != 1 && overlaps(b, &free)) {
                for i in (0..items.len()).filter(|i| *i != 1) {
                    assert_eq!(after[i], before[i], "{} at {sw}x{sh}", items[i].id);
                }
            }
        }
    }

    #[test]
    fn a_users_spot_wins_over_a_default_one() {
        let mut items: Vec<Item> = ALL.iter().map(|id| item(id)).collect();
        items[9].spot = Some((40.0, 40.0)); // the day arc, dropped where the clock goes
        let out = arrange(&mut items, 2048.0, 1280.0);
        assert_eq!((out[9].x, out[9].y), (40.0, 40.0));
        check(&items, &out, 2048.0, 1280.0);
        // one left off a screen that is now smaller comes back onto it
        items[9].spot = Some((3000.0, 40.0));
        let out = arrange(&mut items, 2048.0, 1280.0);
        assert!(out[9].x + out[9].w <= 2048.0);
    }

    /// A spot after being saved and read back: it is stored as a fraction of the screen.
    fn saved((x, y): (f32, f32), from: (f32, f32), to: (f32, f32)) -> Option<(f32, f32)> {
        Some((x / from.0 * to.0, y / from.1 * to.1))
    }

    #[test]
    fn a_placed_widget_that_grows_pushes_the_next_one_aside() {
        for (sw, sh) in [(1920.0, 1032.0), (1536.0, 816.0), (1366.0, 720.0)] {
            let mut items = vec![item("favs"), item("used")];
            items[0].sizes = [(372.0, 126.0); 3]; // one row of favorites
            items[0].spot = Some((600.0, 40.0));
            items[1].spot = Some((600.0, 184.0));
            let out = arrange(&mut items, sw, sh);
            assert_eq!((out[1].x, out[1].y), (600.0, 184.0));
            items[0].sizes = [(372.0, 222.0); 3]; // a fifth favorite starts a second row
            let out = arrange(&mut items, sw, sh);
            assert_eq!((out[0].x, out[0].y), (600.0, 40.0));
            check(&items, &out, sw, sh);
        }
    }

    #[test]
    fn a_placed_layout_survives_a_smaller_screen_and_comes_back() {
        let big = (1920.0, 1032.0);
        let mut items: Vec<Item> = ["find", "clock", "favs", "used", "cal"].iter().map(|id| item(id)).collect();
        let home = arrange(&mut items, big.0, big.1);
        for small in [(1536.0, 816.0), (1366.0, 720.0), (1280.0, 672.0)] {
            for (i, r) in items.iter_mut().zip(&home) {
                i.spot = saved((r.x, r.y), big, small);
                i.own_size = true;
            }
            let out = arrange(&mut items, small.0, small.1);
            check(&items, &out, small.0, small.1);
            // the spot itself is left alone, so the big screen gets its layout back
            for (i, r) in items.iter_mut().zip(&home) {
                assert_eq!(i.spot, saved((r.x, r.y), big, small));
                i.spot = saved((r.x, r.y), big, big);
            }
            for (a, b) in arrange(&mut items, big.0, big.1).iter().zip(&home) {
                assert!((a.x - b.x).abs() < 0.1 && (a.y - b.y).abs() < 0.1, "{a:?} was {b:?}");
            }
        }
    }

    #[test]
    fn resizing_picks_the_size_that_fits_the_drag() {
        let arc = [(220.0, 130.0), (300.0, 180.0), (372.0, 258.0)];
        let big = (2000.0, 1000.0);
        for (i, want) in arc.iter().enumerate() {
            assert_eq!(pick_size(arc, *want, big), (i, 1.0));
        }
        assert_eq!(pick_size(arc, (10.0, 10.0), big).0, 0);
        assert_eq!(pick_size(arc, (900.0, 900.0), big), (2, 1.6));
        // no room for L at the edge of the screen
        let (i, z) = pick_size(arc, (900.0, 900.0), (240.0, 1000.0));
        assert!(arc[i].0 * z <= 240.1, "{i} {z}");
        // a widget with one size only scales
        let (i, z) = pick_size([(460.0, 58.0); 3], (600.0, 70.0), big);
        assert!(i == 1 && z > 1.2 && z < 1.4, "{i} {z}");
    }

    #[test]
    fn impossible_fit_still_returns_something_on_screen() {
        let taken = [r(0.0, 0.0, 400.0, 300.0)];
        let p = nearest_free(r(50.0, 50.0, 340.0, 200.0), &taken, 400.0, 300.0);
        assert!(p.x + p.w <= 400.0 && p.y + p.h <= 300.0);
    }
}
