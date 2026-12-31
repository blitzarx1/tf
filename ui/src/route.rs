//! The wires of the page: an orthogonal route for every link, like the tracks of a scheme. Pure
//! geometry in canvas units, no egui types, so it is tested without a window.
//!
//! A wire leaves the right side of the blocking card and enters the left side of the blocked one (the
//! layout reads left to right). It is built, not searched: out to the gap right of its first card,
//! along a free row, down the gap left of its last card, in. The free rows are the strips above and
//! below the cards in its way; the nearest one that no card touches wins. Where nothing is free the
//! wire is the straight line: speed is worth more than a perfect route. A route depends on the cards
//! and the edge only, never on an earlier route: the same cards give the same wires.

use std::collections::{HashMap, HashSet};

/// The free space between a wire and a card.
const PAD: f32 = 6.0;
/// The distance from a card to the column of its wire, and between parallel wires.
const GAP: f32 = 24.0;
const TRACK: f32 = 5.0;
const TRACKS: usize = 5;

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
    /// No link joins the two: the first blocks the second through tasks that are folded away.
    pub bridge: bool,
}

/// Names the wires of `bridges` as such.
pub fn mark(wires: &mut [Wire], bridges: &[(u64, u64)]) {
    let bridges: HashSet<&(u64, u64)> = bridges.iter().collect();
    for w in wires {
        w.bridge = bridges.contains(&(w.from, w.to));
    }
}

/// How far the point `p` is from the line through `points`.
pub fn distance(points: &[(f32, f32)], p: (f32, f32)) -> f32 {
    let to = |w: &[(f32, f32)]| {
        let (a, b) = (w[0], w[1]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = dx * dx + dy * dy;
        let t = ((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len.max(f32::MIN_POSITIVE);
        let t = t.clamp(0.0, 1.0);
        (a.0 + dx * t - p.0).hypot(a.1 + dy * t - p.1)
    };
    points.windows(2).map(to).fold(f32::INFINITY, f32::min)
}

/// Does the segment touch the card, padded?
fn hits(c: &Card, a: (f32, f32), b: (f32, f32)) -> bool {
    a.0.max(b.0) > c.x0 - PAD
        && a.0.min(b.0) < c.x1 + PAD
        && a.1.max(b.1) > c.y0 - PAD
        && a.1.min(b.1) < c.y1 + PAD
}

/// The wires of `edges` (from the blocking card to the blocked one) between `cards`. An edge with
/// an unknown end gets no wire; an edge that finds no free row gets the straight line.
pub fn route(cards: &[Card], edges: &[(u64, u64)]) -> Vec<Wire> {
    lanes(cards, edges, (0.0, 1.0), 0.0)
}

/// The wires of a graph with loops. A wire to a card on the right is as in `route`; one to a card on
/// the left goes the other way, from the left side of its first card to the right side of its last.
/// The first kind meets the upper half of a side and the second the lower half, so the two wires
/// between a pair of cards do not run over each other. Between two cards of one column it goes round
/// the cards between them: out of the left side and back into it, at the middle of the height.
pub fn both_ways(cards: &[Card], edges: &[(u64, u64)]) -> Vec<Wire> {
    let by_id: HashMap<u64, &Card> = cards.iter().map(|c| (c.id, c)).collect();
    let (mut right, mut left, mut rest) = (Vec::new(), Vec::new(), Vec::new());
    for (a, b) in edges {
        let (Some(ca), Some(cb)) = (by_id.get(a), by_id.get(b)) else {
            continue;
        };
        if cb.x0 > ca.x1 {
            right.push((*a, *b));
        } else if cb.x1 < ca.x0 {
            left.push((*a, *b));
        } else {
            rest.push((*a, *b));
        }
    }
    let mirror = |c: &Card| Card {
        x0: -c.x1,
        x1: -c.x0,
        ..*c
    };
    let mirrored: Vec<Card> = cards.iter().map(mirror).collect();
    let mut wires = lanes(cards, &right, (0.0, 0.5), 0.0);
    let mut back = lanes(&mirrored, &left, (0.5, 1.0), TRACK / 2.0);
    for p in back.iter_mut().flat_map(|w| &mut w.points) {
        p.0 = -p.0;
    }
    wires.append(&mut back);
    rest.sort_unstable();
    for (n, (a, b)) in rest.into_iter().enumerate() {
        let (ca, cb) = (by_id[&a], by_id[&b]);
        let x = ca.x0.min(cb.x0) - GAP / 2.0 - (n % TRACKS) as f32 * TRACK;
        let (ya, yb) = ((ca.y0 + ca.y1) / 2.0, (cb.y0 + cb.y1) / 2.0);
        wires.push(Wire {
            from: a,
            to: b,
            points: vec![(ca.x0, ya), (x, ya), (x, yb), (cb.x0, yb)],
            bridge: false,
        });
    }
    wires
}

/// The wires of `route`. They meet the sides of the cards in the part `band` of the height (0 is the
/// top, 1 the bottom), and their columns are `shift` further from the cards.
fn lanes(cards: &[Card], edges: &[(u64, u64)], band: (f32, f32), shift: f32) -> Vec<Wire> {
    let by_id: HashMap<u64, &Card> = cards.iter().map(|c| (c.id, c)).collect();
    let mut edges: Vec<(u64, u64)> = edges
        .iter()
        .copied()
        .filter(|(a, b)| by_id.contains_key(a) && by_id.contains_key(b))
        .collect();
    edges.sort_unstable();
    edges.dedup();
    // the wires that share a side of a card meet it at different heights
    let mut outs: HashMap<u64, Vec<u64>> = HashMap::new();
    let mut ins: HashMap<u64, Vec<u64>> = HashMap::new();
    for (a, b) in &edges {
        outs.entry(*a).or_default().push(*b);
        ins.entry(*b).or_default().push(*a);
    }
    let slot = |all: &HashMap<u64, Vec<u64>>, card: u64, mine: u64| -> f32 {
        let v = &all[&card];
        let i = v.iter().position(|o| *o == mine).unwrap_or(0);
        band.0 + (band.1 - band.0) * (i as f32 + 1.0) / (v.len() as f32 + 1.0)
    };
    edges
        .iter()
        .enumerate()
        .map(|(n, (a, b))| {
            let (ca, cb) = (by_id[a], by_id[b]);
            let ya = ca.y0 + (ca.y1 - ca.y0) * slot(&outs, *a, *b);
            let yb = cb.y0 + (cb.y1 - cb.y0) * slot(&ins, *b, *a);
            let points = build(cards, ca, cb, ya, yb, (n % TRACKS) as f32 * TRACK + shift)
                .unwrap_or_else(|| vec![(ca.x1, ya), (cb.x0, yb)]);
            Wire {
                from: *a,
                to: *b,
                points,
                bridge: false,
            }
        })
        .collect()
}

/// The wires of a free layout of circles, each as wide as its `Card`: a curve from the edge of the blocking
/// one to the edge of the blocked one. It is bowed to its left, so the two wires of a pair that is linked
/// both ways bow apart. Its last piece is as long as an arrowhead needs.
pub fn curved(cards: &[Card], edges: &[(u64, u64)]) -> Vec<Wire> {
    const BOW: f32 = 0.16;
    const MOST: f32 = 90.0;
    const STEPS: usize = 14;
    const HEAD: f32 = 14.0;
    let by_id: HashMap<u64, &Card> = cards.iter().map(|c| (c.id, c)).collect();
    let circle = |c: &Card| {
        let middle = ((c.x0 + c.x1) / 2.0, (c.y0 + c.y1) / 2.0);
        (middle, (c.x1 - c.x0) / 2.0)
    };
    // `far` from `a` on the way to `b`
    let toward = |a: (f32, f32), b: (f32, f32), far: f32| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = dx.hypot(dy).max(f32::MIN_POSITIVE);
        (a.0 + dx / len * far, a.1 + dy / len * far)
    };
    let mut edges: Vec<(u64, u64)> = edges.to_vec();
    edges.sort_unstable();
    edges.dedup();
    let wire = |(from, to): &(u64, u64)| {
        let ((a, ra), (b, rb)) = (circle(by_id.get(from)?), circle(by_id.get(to)?));
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = dx.hypot(dy);
        let points = if len <= ra + rb {
            // they touch: there is no room for a curve
            vec![a, b]
        } else {
            let bow = (len * BOW).min(MOST) / len;
            let (nx, ny) = (dy * bow, -dx * bow);
            let c1 = (a.0 + dx * 0.3 + nx, a.1 + dy * 0.3 + ny);
            let c2 = (a.0 + dx * 0.7 + nx, a.1 + dy * 0.7 + ny);
            let (p, q) = (toward(a, c1, ra), toward(b, c2, rb));
            let at = |i: usize| {
                let t = i as f32 / STEPS as f32;
                let u = 1.0 - t;
                let k = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
                (
                    k[0] * p.0 + k[1] * c1.0 + k[2] * c2.0 + k[3] * q.0,
                    k[0] * p.1 + k[1] * c1.1 + k[2] * c2.1 + k[3] * q.1,
                )
            };
            let mut points = vec![p];
            points.extend(
                (1..STEPS)
                    .map(at)
                    .filter(|m| (m.0 - q.0).hypot(m.1 - q.1) >= HEAD),
            );
            points.push(q);
            points
        };
        Some(Wire {
            from: *from,
            to: *to,
            points,
            bridge: false,
        })
    };
    edges.iter().filter_map(wire).collect()
}

/// The corners of one wire, or None when no row is free.
fn build(
    cards: &[Card],
    a: &Card,
    b: &Card,
    ya: f32,
    yb: f32,
    off: f32,
) -> Option<Vec<(f32, f32)>> {
    let (xa, xb) = (a.x1 + GAP + off, b.x0 - GAP - off);
    if xa >= xb {
        // the cards are too close, or the wrong way round: no room for a column each
        let xm = (a.x1 + b.x0) / 2.0;
        return (b.x0 > a.x1).then(|| vec![(a.x1, ya), (xm, ya), (xm, yb), (b.x0, yb)]);
    }
    // only the cards between the two ends can be in the way
    let near: Vec<&Card> = cards
        .iter()
        .filter(|c| c.id != a.id && c.id != b.id && c.x1 > a.x0 && c.x0 < b.x1)
        .collect();
    let free = |p: (f32, f32), q: (f32, f32)| !near.iter().any(|c| hits(c, p, q));
    // the rows to try: the heights of the two ends, then the strips above and below the cards
    let mut rows: Vec<f32> = vec![ya, yb];
    for c in &near {
        rows.push(c.y1 + PAD + 2.0 + off);
        rows.push(c.y0 - PAD - 2.0 - off);
    }
    rows.sort_by(|p, q| {
        let cost = |y: f32| (y - ya).abs() + (y - yb).abs();
        cost(*p).total_cmp(&cost(*q)).then(p.total_cmp(q))
    });
    let ym = rows.into_iter().find(|&ym| {
        free((xa, ya), (xa, ym))
            && free((xa, ym), (xb, ym))
            && free((xb, ym), (xb, yb))
            && free((a.x1, ya), (xa, ya))
            && free((xb, yb), (b.x0, yb))
    })?;
    let mut points = vec![
        (a.x1, ya),
        (xa, ya),
        (xa, ym),
        (xb, ym),
        (xb, yb),
        (b.x0, yb),
    ];
    // a corner on a straight run is not a corner
    let mut i = 1;
    while i + 1 < points.len() {
        let (p, c, n) = (points[i - 1], points[i], points[i + 1]);
        if (p.0 == c.0 && c.0 == n.0) || (p.1 == c.1 && c.1 == n.1) || p == c {
            points.remove(i);
        } else {
            i += 1;
        }
    }
    Some(points)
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
        // a point of a curve is no corner
        let turn = (din.0 * dout.0 + din.1 * dout.1) / (lin * lout);
        if r <= 0.0 || turn > 0.9 {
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
    fn a_wire_to_the_left_goes_from_the_left_side_to_the_right_side() {
        let cards = [card(1, 0.0, 0.0), card(2, 1.0, 0.0), card(3, 2.0, 0.0)];
        let wires = both_ways(&cards, &[(1, 3), (3, 1), (1, 9)]);
        assert_eq!(wires.len(), 2, "an unknown end gets no wire");
        let (there, back) = (&wires[0].points, &wires[1].points);
        assert_eq!((wires[1].from, wires[1].to), (3, 1));
        assert_eq!(there[0].0, cards[0].x1);
        assert_eq!(there.last().unwrap().0, cards[2].x0);
        assert_eq!(back[0].0, cards[2].x0);
        assert_eq!(back.last().unwrap().0, cards[0].x1);
        for w in &wires {
            for s in w.points.windows(2) {
                assert!(!crosses(&cards[1], s[0], s[1]), "through the card: {s:?}");
            }
        }
        // they meet the cards in two halves
        let middle = (cards[0].y0 + cards[0].y1) / 2.0;
        assert!(there[0].1 < middle && back.last().unwrap().1 > middle);
        // one column: round the card between them
        let column = [card(1, 0.0, 0.0), card(2, 0.0, 1.0), card(3, 0.0, 2.0)];
        let round = &both_ways(&column, &[(3, 1)])[0].points;
        assert_eq!((round[0].0, round[3].0), (column[2].x0, column[0].x0));
        for s in round.windows(2) {
            assert!(!crosses(&column[1], s[0], s[1]), "through the card: {s:?}");
        }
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
            let orthogonal = w
                .points
                .windows(2)
                .all(|s| s[0].0 == s[1].0 || s[0].1 == s[1].1);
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
    fn two_curves_of_a_pair_do_not_meet_and_run_from_circle_to_circle() {
        let circle = |id, x: f32, y: f32| Card {
            id,
            x0: x - 14.0,
            y0: y - 14.0,
            x1: x + 14.0,
            y1: y + 14.0,
        };
        for (x, y) in [(200.0, 0.0), (-80.0, 300.0), (0.0, -900.0), (50.0, 20.0)] {
            let cards = [circle(1, 0.0, 0.0), circle(2, x, y)];
            let w = curved(&cards, &[(1, 2), (2, 1), (1, 9)]);
            assert_eq!(w.len(), 2, "one end is not there");
            let far = |p: (f32, f32), q: (f32, f32)| (p.0 - q.0).hypot(p.1 - q.1);
            for (w, a, b) in [(&w[0], (0.0, 0.0), (x, y)), (&w[1], (x, y), (0.0, 0.0))] {
                let last = w.points.len() - 1;
                assert!((far(w.points[0], a) - 14.0).abs() < 0.1);
                assert!((far(w.points[last], b) - 14.0).abs() < 0.1);
                assert!(far(w.points[last - 1], w.points[last]) >= 14.0, "the head");
            }
            let apart = w[0].points.iter().map(|p| distance(&w[1].points, *p));
            assert!(apart.fold(f32::MAX, f32::min) > 3.0, "{x} {y}");
        }
        // two that lie on each other have a wire all the same
        let cards = [circle(1, 0.0, 0.0), circle(2, 0.0, 0.0)];
        assert_eq!(curved(&cards, &[(1, 2)])[0].points.len(), 2);
    }

    #[test]
    fn a_curve_is_not_rounded_again() {
        let curve: Vec<(f32, f32)> = (0..12)
            .map(|i| i as f32 / 12.0)
            .map(|t| (100.0 * t.cos(), 100.0 * t.sin()))
            .collect();
        assert_eq!(rounded(&curve, 10.0), curve);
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
