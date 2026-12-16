//! The wires of the page: an orthogonal route for every link, round the cards, like the tracks of a
//! scheme. Pure geometry in canvas units, no egui types, so it is tested without a window.
//!
//! The canvas is cut into a grid. The cards (a little padded) are walls. A wire leaves the right side
//! of the blocking card and enters the left side of the blocked one (the layout reads left to
//! right); the search is A* over (cell, direction) with a cost for every turn, and for a cell that
//! another wire already uses, so the wires keep apart and cross as little as they can. Nothing
//! is random: the edges are routed in the order of their ids and the ties are broken by the cell.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

/// The size of a cell; also the distance between two parallel wires.
const CELL: f32 = 8.0;
/// The free space round a card.
const PAD: f32 = 8.0;
/// The free space round a card on the second try, when the first finds no way.
const TIGHT: f32 = 2.0;
const TURN: u32 = 4;
const SHARED: u32 = 8;
const CROSSING: u32 = 4;
const MAX_CELLS: usize = 4_000_000;

#[derive(Debug, Clone, Copy)]
pub struct Card {
    pub id: u64,
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Wire {
    pub from: u64,
    pub to: u64,
    /// The corners of the wire, from the blocking card to the blocked one.
    pub points: Vec<(f32, f32)>,
}

type Cell = (i32, i32);
const DIRS: [Cell; 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
const EAST: usize = 0;

struct Grid {
    min: (f32, f32),
    cols: i32,
    rows: i32,
    wall: Vec<bool>,
    horizontal: Vec<bool>,
    vertical: Vec<bool>,
}

impl Grid {
    fn new(cards: &[Card], pad: f32) -> Option<Grid> {
        let margin = 6.0 * CELL;
        let min = (
            cards.iter().map(|c| c.x0).fold(f32::MAX, f32::min) - margin,
            cards.iter().map(|c| c.y0).fold(f32::MAX, f32::min) - margin,
        );
        let max = (
            cards.iter().map(|c| c.x1).fold(f32::MIN, f32::max) + margin,
            cards.iter().map(|c| c.y1).fold(f32::MIN, f32::max) + margin,
        );
        let cols = ((max.0 - min.0) / CELL).ceil() as i32 + 1;
        let rows = ((max.1 - min.1) / CELL).ceil() as i32 + 1;
        let n = (cols as usize).checked_mul(rows as usize)?;
        if n > MAX_CELLS {
            return None;
        }
        let mut g = Grid {
            min,
            cols,
            rows,
            wall: vec![false; n],
            horizontal: vec![false; n],
            vertical: vec![false; n],
        };
        for c in cards {
            let (a, b) = (
                g.cell(c.x0 - pad, c.y0 - pad),
                g.cell(c.x1 + pad, c.y1 + pad),
            );
            for y in a.1..=b.1 {
                for x in a.0..=b.0 {
                    let (cx, cy) = g.centre((x, y));
                    if cx > c.x0 - pad && cx < c.x1 + pad && cy > c.y0 - pad && cy < c.y1 + pad {
                        if let Some(i) = g.at((x, y)) {
                            g.wall[i] = true;
                        }
                    }
                }
            }
        }
        Some(g)
    }

    fn cell(&self, x: f32, y: f32) -> Cell {
        (
            ((x - self.min.0) / CELL).floor() as i32,
            ((y - self.min.1) / CELL).floor() as i32,
        )
    }

    fn centre(&self, c: Cell) -> (f32, f32) {
        (
            self.min.0 + (c.0 as f32 + 0.5) * CELL,
            self.min.1 + (c.1 as f32 + 0.5) * CELL,
        )
    }

    fn at(&self, c: Cell) -> Option<usize> {
        (c.0 >= 0 && c.1 >= 0 && c.0 < self.cols && c.1 < self.rows)
            .then(|| (c.1 * self.cols + c.0) as usize)
    }
}

/// The cell, and its centre, where a wire meets a card: a cell outside the free space of the card,
/// on the side (`east`: right, else left), at the height `y`.
fn port(g: &mut Grid, c: &Card, y: f32, east: bool, pad: f32) -> Cell {
    let (edge, step) = if east { (c.x1, CELL) } else { (c.x0, -CELL) };
    let cell = g.cell(edge + step + step.signum() * pad, y);
    // the whole run from the card to the port is free, not only the port
    let from = g.cell(edge + step.signum() * 0.5, y);
    for x in cell.0.min(from.0)..=cell.0.max(from.0) {
        if let Some(i) = g.at((x, cell.1)) {
            g.wall[i] = false;
        }
    }
    cell
}

/// A* from `start` heading east to `goal` heading east.
fn search(g: &Grid, start: Cell, goal: Cell) -> Option<Vec<Cell>> {
    let h = |c: Cell| ((c.0 - goal.0).abs() + (c.1 - goal.1).abs()) as u32;
    let key = |c: Cell, d: usize| ((c.1 * g.cols + c.0) as usize) * 4 + d;
    let mut best: HashMap<usize, (u32, usize)> = HashMap::new();
    let mut open = BinaryHeap::new();
    best.insert(key(start, EAST), (0, usize::MAX));
    open.push(Reverse((h(start), 0u32, start.1, start.0, EAST)));
    let mut steps = 0;
    while let Some(Reverse((_, cost, cy, cx, dir))) = open.pop() {
        let at = (cx, cy);
        if best.get(&key(at, dir)).is_some_and(|b| b.0 < cost) {
            continue;
        }
        if at == goal && dir == EAST {
            let mut path = vec![at];
            let (mut k, mut prev) = (key(at, dir), best[&key(at, dir)].1);
            while prev != usize::MAX {
                let cell = (((prev / 4) as i32) % g.cols, ((prev / 4) as i32) / g.cols);
                path.push(cell);
                k = prev;
                prev = best[&k].1;
            }
            path.reverse();
            return Some(path);
        }
        steps += 1;
        if steps > g.wall.len() * 4 {
            return None;
        }
        for (nd, (dx, dy)) in DIRS.iter().enumerate() {
            if nd == (dir + 2) % 4 {
                continue;
            }
            let next = (cx + dx, cy + dy);
            let Some(i) = g.at(next) else { continue };
            if g.wall[i] {
                continue;
            }
            let mut step = 1;
            if nd != dir {
                step += TURN;
            }
            let same = if nd % 2 == 0 {
                g.horizontal[i]
            } else {
                g.vertical[i]
            };
            let cross = if nd % 2 == 0 {
                g.vertical[i]
            } else {
                g.horizontal[i]
            };
            step += if same { SHARED } else { 0 } + if cross { CROSSING } else { 0 };
            let (nc, nk) = (cost + step, key(next, nd));
            if best.get(&nk).is_none_or(|b| nc < b.0) {
                best.insert(nk, (nc, key(at, dir)));
                open.push(Reverse((nc + h(next), nc, next.1, next.0, nd)));
            }
        }
    }
    None
}

/// The corners of a path of cells: the cells where the direction changes, in canvas units.
fn corners(g: &Grid, path: &[Cell]) -> Vec<(f32, f32)> {
    let mut out: Vec<(f32, f32)> = vec![];
    for (i, c) in path.iter().enumerate() {
        let turn = i == 0
            || i + 1 == path.len()
            || (c.0 - path[i - 1].0, c.1 - path[i - 1].1)
                != (path[i + 1].0 - c.0, path[i + 1].1 - c.1);
        if turn {
            out.push(g.centre(*c));
        }
    }
    out
}

/// The wires of `edges` (from the blocking card to the blocked one) round `cards`. An edge with an
/// unknown end gets no wire; an edge the search cannot route gets the straight line.
pub fn route(cards: &[Card], edges: &[(u64, u64)]) -> Vec<Wire> {
    let by_id: HashMap<u64, &Card> = cards.iter().map(|c| (c.id, c)).collect();
    let mut edges: Vec<(u64, u64)> = edges
        .iter()
        .copied()
        .filter(|(a, b)| by_id.contains_key(a) && by_id.contains_key(b))
        .collect();
    edges.sort_unstable();
    edges.dedup();
    let pads = [PAD, TIGHT];
    let mut grids: Vec<Option<Grid>> = pads.iter().map(|p| Grid::new(cards, *p)).collect();
    if grids[0].is_none() {
        return edges.iter().map(|e| straight(&by_id, *e)).collect();
    }
    // the wires that share a side of a card meet it at different heights
    let slot = |card: u64, mine: u64, out: bool| -> f32 {
        let mut others: Vec<u64> = edges
            .iter()
            .filter(|(a, b)| if out { *a == card } else { *b == card })
            .map(|(a, b)| if out { *b } else { *a })
            .collect();
        others.sort_unstable();
        let i = others.iter().position(|o| *o == mine).unwrap_or(0);
        (i as f32 + 1.0) / (others.len() as f32 + 1.0)
    };
    let mut wires = vec![];
    for (a, b) in edges.clone() {
        let (ca, cb) = (by_id[&a], by_id[&b]);
        let ya = ca.y0 + (ca.y1 - ca.y0) * slot(a, b, true);
        let yb = cb.y0 + (cb.y1 - cb.y0) * slot(b, a, false);
        // the free space round the cards first, a tighter one when it finds no way
        let mut found = None;
        for (gi, pad) in pads.iter().enumerate() {
            let Some(g) = grids[gi].as_mut() else { continue };
            let (s, e) = (port(g, ca, ya, true, *pad), port(g, cb, yb, false, *pad));
            if let Some(path) = search(g, s, e) {
                found = Some((gi, path));
                break;
            }
        }
        let Some((gi, path)) = found else {
            wires.push(straight(&by_id, (a, b)));
            continue;
        };
        let g = grids[gi].as_mut().unwrap();
        for w in path.windows(2) {
            let horizontal = w[0].1 == w[1].1;
            for c in [w[0], w[1]] {
                if let Some(i) = g.at(c) {
                    if horizontal {
                        g.horizontal[i] = true
                    } else {
                        g.vertical[i] = true
                    }
                }
            }
        }
        let mut points = corners(g, &path);
        let (first, last) = (points[0], *points.last().unwrap());
        points.insert(0, (ca.x1, first.1));
        points.push((cb.x0, last.1));
        // the ends of a wire that goes straight are not corners
        let mut i = 1;
        while i + 1 < points.len() {
            let (p, c, n) = (points[i - 1], points[i], points[i + 1]);
            if (p.0 == c.0 && c.0 == n.0) || (p.1 == c.1 && c.1 == n.1) {
                points.remove(i);
            } else {
                i += 1;
            }
        }
        wires.push(Wire {
            from: a,
            to: b,
            points,
        });
    }
    wires
}

fn straight(by_id: &HashMap<u64, &Card>, (a, b): (u64, u64)) -> Wire {
    let (ca, cb) = (by_id[&a], by_id[&b]);
    Wire {
        from: a,
        to: b,
        points: vec![
            (ca.x1, (ca.y0 + ca.y1) / 2.0),
            (cb.x0, (cb.y0 + cb.y1) / 2.0),
        ],
    }
}

/// The wire with its corners rounded by the radius `r`: every corner becomes a few points of a curve.
pub fn rounded(points: &[(f32, f32)], r: f32) -> Vec<(f32, f32)> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut out = vec![points[0]];
    for w in points.windows(3) {
        let (p, c, n) = (w[0], w[1], w[2]);
        let (din, dout) = ((c.0 - p.0, c.1 - p.1), (n.0 - c.0, n.1 - c.1));
        let (lin, lout) = (
            (din.0 * din.0 + din.1 * din.1).sqrt(),
            (dout.0 * dout.0 + dout.1 * dout.1).sqrt(),
        );
        let r = r.min(lin / 2.0).min(lout / 2.0);
        if r <= 0.0 {
            out.push(c);
            continue;
        }
        let a = (c.0 - din.0 / lin * r, c.1 - din.1 / lin * r);
        let b = (c.0 + dout.0 / lout * r, c.1 + dout.1 / lout * r);
        for i in 0..=4 {
            let t = i as f32 / 4.0;
            let u = 1.0 - t;
            out.push((
                u * u * a.0 + 2.0 * u * t * c.0 + t * t * b.0,
                u * u * a.1 + 2.0 * u * t * c.1 + t * t * b.1,
            ));
        }
    }
    out.push(*points.last().unwrap());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(id: u64, col: f32, row: f32) -> Card {
        let (x, y) = (col * 350.0, row * 120.0);
        Card {
            id,
            x0: x,
            y0: y,
            x1: x + 240.0,
            y1: y + 80.0,
        }
    }

    fn crosses(c: &Card, a: (f32, f32), b: (f32, f32)) -> bool {
        let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
        let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
        x1 > c.x0 && x0 < c.x1 && y1 > c.y0 && y0 < c.y1
    }

    #[test]
    fn a_wire_goes_round_the_card_in_its_way() {
        let cards = [card(1, 0.0, 0.0), card(2, 1.0, 0.0), card(3, 2.0, 0.0)];
        let w = &route(&cards, &[(1, 3)])[0];
        assert!(w.points.len() > 2, "{:?}", w.points);
        for s in w.points.windows(2) {
            assert!(
                s[0].0 == s[1].0 || s[0].1 == s[1].1,
                "not orthogonal: {s:?}"
            );
            assert!(
                !crosses(&cards[1], s[0], s[1]),
                "goes through the card: {s:?}"
            );
        }
        assert_eq!(w.points[0].0, cards[0].x1);
        assert_eq!(w.points.last().unwrap().0, cards[2].x0);
    }

    #[test]
    fn a_free_way_is_a_straight_line() {
        let cards = [card(1, 0.0, 0.0), card(2, 1.0, 0.0)];
        let w = &route(&cards, &[(1, 2)])[0];
        assert_eq!(w.points.len(), 2);
        assert_eq!(w.points[0].1, w.points[1].1);
    }

    #[test]
    fn the_routes_are_the_same_every_time_and_unknown_ends_are_skipped() {
        let cards = [
            card(1, 0.0, 0.0),
            card(2, 1.0, 1.0),
            card(3, 2.0, 0.0),
            card(4, 1.0, 0.0),
        ];
        let edges = [(1, 3), (4, 3), (1, 2), (2, 3), (1, 99)];
        let (a, b) = (route(&cards, &edges), route(&cards, &edges));
        assert_eq!(a, b);
        assert_eq!(a.len(), 4);
    }

    /// Cards placed like the layered layout of the app: columns `W + 110` apart, rows `H + 40`.
    fn layered(cols: u64, rows: u64) -> Vec<Card> {
        let mut v = vec![];
        for c in 0..cols {
            for r in 0..rows {
                let (x, y) = (c as f32 * 350.0, r as f32 * 120.0);
                v.push(Card {
                    id: c * 100 + r + 1,
                    x0: x,
                    y0: y,
                    x1: x + 240.0,
                    y1: y + 80.0,
                });
            }
        }
        v
    }

    #[test]
    fn links_across_a_dense_layered_graph_are_routed_not_straight() {
        let cards = layered(8, 8);
        let mut edges = vec![];
        for c in 0..6u64 {
            for r in 0..8u64 {
                let jump = 1 + (r + c) % 4;
                edges.push((c * 100 + r + 1, (c + jump) * 100 + (r * 3 + 1) % 8 + 1));
            }
        }
        // several links end in one card
        for r in 0..6u64 {
            edges.push((r * 100 + 1, 700 + 4));
        }
        let wires = route(&cards, &edges);
        let by_id: HashMap<u64, &Card> = cards.iter().map(|c| (c.id, c)).collect();
        let mut bad = vec![];
        for w in &wires {
            let (a, b) = (by_id[&w.from], by_id[&w.to]);
            let orthogonal = w.points.windows(2).all(|s| s[0].0 == s[1].0 || s[0].1 == s[1].1);
            let through = cards.iter().any(|c| {
                c.id != w.from
                    && c.id != w.to
                    && w.points.windows(2).any(|s| crosses(c, s[0], s[1]))
            });
            let ends = w.points[0].0 == a.x1 && w.points.last().unwrap().0 == b.x0;
            if !orthogonal || through || !ends {
                bad.push((w.from, w.to));
            }
        }
        assert!(bad.is_empty(), "{} of {}: {bad:?}", bad.len(), wires.len());
        // the wires that end in one card meet it at different heights
        let mut ys: Vec<i32> = wires
            .iter()
            .filter(|w| w.to == 704)
            .map(|w| w.points.last().unwrap().1 as i32)
            .collect();
        let n = ys.len();
        ys.sort_unstable();
        ys.dedup();
        assert_eq!(ys.len(), n, "wires clump into one point");
    }

    #[test]
    fn a_big_graph_has_no_wire_through_a_card() {
        let cards = layered(25, 14);
        let mut edges = vec![];
        for c in 0..22u64 {
            for r in 0..14u64 {
                let jump = 1 + (r * 7 + c) % 3;
                edges.push((c * 100 + r + 1, (c + jump) * 100 + (r * 5 + c) % 14 + 1));
            }
        }
        let wires = route(&cards, &edges);
        let through = wires
            .iter()
            .filter(|w| {
                cards.iter().any(|c| {
                    c.id != w.from
                        && c.id != w.to
                        && w.points.windows(2).any(|s| crosses(c, s[0], s[1]))
                })
            })
            .count();
        assert_eq!(through, 0, "of {}", wires.len());
    }

    #[test]
    fn corners_are_rounded_inside_the_segments() {
        let r = rounded(&[(0.0, 0.0), (100.0, 0.0), (100.0, 100.0)], 10.0);
        assert_eq!(r[0], (0.0, 0.0));
        assert_eq!(*r.last().unwrap(), (100.0, 100.0));
        assert!(r.iter().all(|p| p.0 <= 100.0 && p.1 >= 0.0));
        assert!(!r.contains(&(100.0, 0.0)));
    }
}
