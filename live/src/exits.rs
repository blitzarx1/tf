//! The exits: where the links of the opened task leave the screen, each with the place of its two
//! buttons, which scale the view to what is hidden there.
//!
//! This module is the maths of it, with no page: the point where a line leaves, and the places
//! along the sides. The same input gives the same places. The page finds the lines and draws the
//! buttons (`App::exits_ui`).

use eframe::egui::{pos2, vec2, Rect, Vec2};

/// The free room between two places, and between a place and the side of the screen.
const GAP: f32 = 6.0;
/// The free room at the top: the buttons of the bars are there.
const TOP: f32 = 40.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

const SIDES: [Side; 4] = [Side::Left, Side::Right, Side::Top, Side::Bottom];

/// A link that leaves the screen: from the opened task `near`, on it, to the hidden task `far`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Exit {
    pub near: u64,
    pub far: u64,
    pub side: Side,
    /// Where along the side: x at the top and the bottom, y at the left and the right.
    pub at: f32,
}

/// What stands at a place: the buttons of a link, or the number of the links that found no place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Link { near: u64, far: u64 },
    More(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub what: What,
    pub rect: Rect,
}

/// Where the line `points` first leaves `area`, from its start on: the side and the point along it.
/// None for a line that ends inside or never comes in.
pub fn leaves(points: &[(f32, f32)], area: Rect) -> Option<(Side, f32)> {
    points.windows(2).find_map(|w| leaves_on(w[0], w[1], area))
}

/// `leaves` for one straight piece, from `a` to `b`.
fn leaves_on(a: (f32, f32), b: (f32, f32), area: Rect) -> Option<(Side, f32)> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    // the part of the piece that is inside goes from `start` to `end`, in parts of its length
    let (mut start, mut end) = (0.0_f32, 1.0_f32);
    let mut out = None;
    for side in SIDES {
        // how far inside of the side the piece starts, and how much of it it loses on its way
        let (room, loss) = match side {
            Side::Left => (a.0 - area.left(), -dx),
            Side::Right => (area.right() - a.0, dx),
            Side::Top => (a.1 - area.top(), -dy),
            Side::Bottom => (area.bottom() - a.1, dy),
        };
        if loss == 0.0 {
            if room < 0.0 {
                return None;
            }
        } else if loss < 0.0 {
            start = start.max(room / loss);
        } else if room / loss < end {
            end = room / loss;
            out = Some(side);
        }
    }
    let side = out.filter(|_| start <= end)?;
    let at = match side {
        Side::Left | Side::Right => a.1 + dy * end,
        Side::Top | Side::Bottom => a.0 + dx * end,
    };
    Some((side, at))
}

/// The places of `exits` in the graph `area`, each `size` big: on their lines at the side, inside
/// the area, pushed apart where they would overlap. When a side has no room for all of them, its
/// last place says how many are left out.
pub fn place(exits: &[Exit], area: Rect, size: Vec2) -> Vec<Place> {
    let mut out = Vec::new();
    for side in SIDES {
        let upright = matches!(side, Side::Left | Side::Right);
        // the corners belong to the left and the right side
        let (from, to, long) = if upright {
            (area.top() + TOP, area.bottom() - GAP, size.y)
        } else {
            let corner = size.x + 2.0 * GAP;
            (area.left() + corner, area.right() - corner, size.x)
        };
        let step = long + GAP;
        let room = ((to - from + GAP) / step).floor().max(1.0) as usize;
        let mut own: Vec<Exit> = exits.iter().filter(|e| e.side == side).copied().collect();
        own.sort_by(|a, b| {
            let ids = (a.near, a.far).cmp(&(b.near, b.far));
            a.at.total_cmp(&b.at).then(ids)
        });
        let link = |e: &Exit| What::Link {
            near: e.near,
            far: e.far,
        };
        let mut places: Vec<(What, f32)> =
            own.iter().map(|e| (link(e), e.at - long / 2.0)).collect();
        if places.len() > room {
            let left = places.len() - (room - 1);
            places.truncate(room);
            places[room - 1].0 = What::More(left);
        }
        // on from the start, then what went over the end back
        let mut least = from;
        for (_, at) in &mut places {
            *at = at.max(least);
            least = *at + step;
        }
        let mut most = to - long;
        for (_, at) in places.iter_mut().rev() {
            *at = at.min(most);
            most = *at - step;
        }
        out.extend(places.into_iter().map(|(what, at)| {
            let corner = match side {
                Side::Left => pos2(area.left() + GAP, at),
                Side::Right => pos2(area.right() - GAP - size.x, at),
                Side::Top => pos2(at, area.top() + TOP),
                Side::Bottom => pos2(at, area.bottom() - GAP - size.y),
            };
            let rect = Rect::from_min_size(corner, vec2(size.x, size.y));
            Place { what, rect }
        }));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Vec2 = Vec2::new(46.0, 22.0);

    fn area() -> Rect {
        Rect::from_min_max(pos2(200.0, 0.0), pos2(1200.0, 400.0))
    }

    fn exit(far: u64, side: Side, at: f32) -> Exit {
        Exit {
            near: 1,
            far,
            side,
            at,
        }
    }

    #[test]
    fn a_line_leaves_at_the_side_it_crosses_first() {
        let from = (700.0, 100.0);
        let to = |x, y| leaves(&[from, (x, y)], area());
        assert_eq!(to(0.0, 100.0), Some((Side::Left, 100.0)));
        assert_eq!(to(9000.0, 100.0), Some((Side::Right, 100.0)));
        assert_eq!(to(700.0, -50.0), Some((Side::Top, 700.0)));
        assert_eq!(to(700.0, 5000.0), Some((Side::Bottom, 700.0)));
        assert_eq!(to(800.0, 200.0), None, "it ends inside");
        // out at the left, in again and out at the bottom: the first is the nearest to the start
        let line = [from, (100.0, 100.0), (100.0, 300.0), (600.0, 300.0)];
        let line = [&line[..], &[(600.0, 900.0)]].concat();
        assert_eq!(leaves(&line, area()), Some((Side::Left, 100.0)));
        // it starts out of the area, passes through and leaves
        let through = [(100.0, 50.0), (1500.0, 50.0)];
        assert_eq!(leaves(&through, area()), Some((Side::Right, 50.0)));
        assert_eq!(leaves(&[(0.0, 0.0), (0.0, 900.0)], area()), None);
    }

    #[test]
    fn the_places_are_on_their_lines_inside_and_apart() {
        let all = [
            exit(5, Side::Left, 200.0),
            exit(6, Side::Left, 205.0),
            exit(7, Side::Left, 9000.0),
            exit(8, Side::Right, 1.0),
            exit(9, Side::Top, 201.0),
            exit(10, Side::Bottom, 700.0),
        ];
        let got = place(&all, area(), SIZE);
        assert_eq!(got.len(), all.len());
        assert_eq!(got[0].rect.left_center(), pos2(206.0, 200.0));
        assert_eq!(got[5].rect.center_bottom(), pos2(700.0, 394.0));
        for (i, a) in got.iter().enumerate() {
            assert!(area().contains_rect(a.rect), "{a:?}");
            let apart = |b: &Place| !a.rect.intersects(b.rect);
            assert!(got[i + 1..].iter().all(apart), "{a:?}");
        }
        // the order they come in changes nothing
        let mut other = all;
        other.reverse();
        assert_eq!(place(&other, area(), SIZE), got);
    }

    #[test]
    fn a_side_with_no_room_for_all_says_how_many_are_left_out() {
        for side in SIDES {
            let all: Vec<Exit> = (1..=50).map(|i| exit(i, side, i as f32)).collect();
            let got = place(&all, area(), SIZE);
            let shown = got.len() - 1;
            assert_eq!(got[shown].what, What::More(50 - shown), "{side:?}");
            assert!(got.iter().all(|p| area().contains_rect(p.rect)));
        }
    }
}
