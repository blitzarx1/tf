//! The force layout of the areas view: the cards repel each other, the cards that share a tag are
//! pulled together, and the links may pull too. Plain numbers, no egui types, so it is tested without
//! a window. The same tasks give the same start and the same steps: nothing is random.

use crate::model::Input;
use std::collections::{HashMap, HashSet};

/// The knobs of the forces, changed live by the owner.
#[derive(Clone, Debug, PartialEq)]
pub struct Params {
    /// Whether the areas are drawn and the shared tags pull at all.
    pub areas: bool,
    /// The pull between two cards for each tag they share.
    pub tag_pull: f32,
    /// The push of a card out of the area of a tag it does not carry (an alien); it works only
    /// while the areas are on.
    pub alien_push: f32,
    /// The pull along a dependency link.
    pub link_pull: f32,
    /// Whether the dependency links are drawn and pull at all.
    pub links: bool,
    /// The push between all the cards.
    pub repulsion: f32,
    /// The pull of every card to the centre.
    pub gravity: f32,
    /// The part of the speed that is kept each step, 0..1.
    pub damping: f32,
    /// The part of the heat that is lost each step: the bigger, the sooner it settles.
    pub cooling: f32,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            areas: true,
            tag_pull: 0.5,
            alien_push: 0.5,
            link_pull: 0.15,
            links: true,
            repulsion: 1.0,
            gravity: 0.05,
            damping: 0.6,
            cooling: 0.01,
        }
    }
}

/// The pad of the box of an area round its cards, in canvas units; `draw_areas` draws the same.
pub const AREA_PAD: f32 = 30.0;

/// Below this heat the picture is at rest and nothing is redrawn for it.
pub const REST: f32 = 0.02;

#[derive(Clone, Debug)]
pub struct Body {
    pub id: u64,
    pub pos: (f32, f32),
    vel: (f32, f32),
    tags: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Sim {
    pub bodies: Vec<Body>,
    /// The heat: it scales the moves and falls each step; a change of the setup raises it.
    pub alpha: f32,
}

impl Sim {
    /// The bodies of the tasks of `input`, in the order of their ids, on a spiral round the centre
    /// that spaces them by `spacing`.
    pub fn new(input: &Input, spacing: f32) -> Self {
        let mut tasks: Vec<_> = input.nodes.iter().collect();
        tasks.sort_by_key(|t| t.id);
        let bodies = tasks
            .iter()
            .enumerate()
            .map(|(i, t)| {
                // the golden angle: the points never line up
                let r = spacing * (i as f32 + 0.5).sqrt();
                let a = i as f32 * 2.399_963;
                Body {
                    id: t.id,
                    pos: (r * a.cos(), r * a.sin()),
                    vel: (0.0, 0.0),
                    tags: t.tags.clone(),
                }
            })
            .collect();
        Self { bodies, alpha: 1.0 }
    }

    /// Adds the body of a task at `pos`; the others stay where they are.
    pub fn add(&mut self, id: u64, tags: Vec<String>, pos: (f32, f32)) {
        self.bodies.push(Body {
            id,
            pos,
            vel: (0.0, 0.0),
            tags,
        });
        self.reheat();
    }

    /// Drops the body of a task that left; the others stay where they are.
    pub fn remove(&mut self, id: u64) {
        self.bodies.retain(|b| b.id != id);
    }

    /// Heats the picture up again.
    pub fn reheat(&mut self) {
        self.alpha = self.alpha.max(0.7);
    }

    pub fn at_rest(&self) -> bool {
        self.alpha < REST
    }

    /// One step. `size` is the size of a card, `edges` the links between the bodies, `pinned` the
    /// bodies that stay where they are (a card in the hand).
    pub fn step(
        &mut self,
        p: &Params,
        size: (f32, f32),
        edges: &[(u64, u64)],
        pinned: &HashSet<u64>,
    ) {
        let n = self.bodies.len();
        let (w, h) = size;
        let rest = w * 1.4;
        let mut force = vec![(0.0f32, 0.0f32); n];
        let index: HashMap<u64, usize> = self
            .bodies
            .iter()
            .enumerate()
            .map(|(i, b)| (b.id, i))
            .collect();
        for i in 0..n {
            for j in i + 1..n {
                let (a, b) = (&self.bodies[i], &self.bodies[j]);
                let (dx, dy) = (b.pos.0 - a.pos.0, b.pos.1 - a.pos.1);
                // two cards in one place are pushed apart on a fixed line, by the order of the ids
                let (dx, dy) = if dx == 0.0 && dy == 0.0 {
                    (1.0, 0.0)
                } else {
                    (dx, dy)
                };
                let dist = (dx * dx + dy * dy).sqrt();
                let (ux, uy) = (dx / dist, dy / dist);
                // the push falls with the distance; the boxes of two cards never overlap
                let mut push = p.repulsion * 600_000.0 / (dist * dist + 1.0);
                let (ox, oy) = (w + 20.0 - dx.abs(), h + 20.0 - dy.abs());
                if ox > 0.0 && oy > 0.0 {
                    push += ox.min(oy) * 0.5 + 5.0;
                }
                force[i].0 -= ux * push;
                force[i].1 -= uy * push;
                force[j].0 += ux * push;
                force[j].1 += uy * push;
                let shared = a.tags.iter().filter(|t| b.tags.contains(t)).count();
                if p.areas && shared > 0 && dist > rest {
                    let pull = p.tag_pull * shared as f32 * (dist - rest) * 0.05;
                    force[i].0 += ux * pull;
                    force[i].1 += uy * pull;
                    force[j].0 -= ux * pull;
                    force[j].1 -= uy * pull;
                }
            }
        }
        if p.areas && p.alien_push > 0.0 {
            // the box of an area is the one the view draws: its cards, grown by half a card and a pad
            let (gx, gy) = (w / 2.0 + AREA_PAD, h / 2.0 + AREA_PAD);
            let mut tags: Vec<&str> = self
                .bodies
                .iter()
                .flat_map(|b| b.tags.iter().map(String::as_str))
                .collect();
            tags.sort_unstable();
            tags.dedup();
            for tag in tags {
                let members: Vec<_> = self
                    .bodies
                    .iter()
                    .filter(|b| b.tags.iter().any(|t| t == tag))
                    .collect();
                if members.len() < 2 {
                    continue;
                }
                let fold = |f: fn(f32, f32) -> f32, g: fn(&Body) -> f32, from: f32| {
                    members.iter().fold(from, |m, b| f(m, g(b)))
                };
                let lo = (
                    fold(f32::min, |b| b.pos.0, f32::MAX) - gx,
                    fold(f32::min, |b| b.pos.1, f32::MAX) - gy,
                );
                let hi = (
                    fold(f32::max, |b| b.pos.0, f32::MIN) + gx,
                    fold(f32::max, |b| b.pos.1, f32::MIN) + gy,
                );
                for (i, b) in self.bodies.iter().enumerate() {
                    if b.tags.iter().any(|t| t == tag) {
                        continue;
                    }
                    let (x, y) = b.pos;
                    if x <= lo.0 || x >= hi.0 || y <= lo.1 || y >= hi.1 {
                        continue;
                    }
                    // out through the nearest edge; a tie goes left, right, top, bottom
                    let sides = [
                        (x - lo.0, (-1.0, 0.0)),
                        (hi.0 - x, (1.0, 0.0)),
                        (y - lo.1, (0.0, -1.0)),
                        (hi.1 - y, (0.0, 1.0)),
                    ];
                    let (depth, (ux, uy)) = sides
                        .iter()
                        .copied()
                        .reduce(|a, c| if c.0 < a.0 { c } else { a })
                        .unwrap();
                    let push = p.alien_push * depth * 0.5;
                    force[i].0 += ux * push;
                    force[i].1 += uy * push;
                }
            }
        }
        if p.links {
            for (a, b) in edges {
                let (Some(&i), Some(&j)) = (index.get(a), index.get(b)) else {
                    continue;
                };
                let (dx, dy) = (
                    self.bodies[j].pos.0 - self.bodies[i].pos.0,
                    self.bodies[j].pos.1 - self.bodies[i].pos.1,
                );
                let dist = (dx * dx + dy * dy).sqrt().max(1.0);
                let pull = p.link_pull * (dist - rest).max(0.0) * 0.05;
                let (ux, uy) = (dx / dist, dy / dist);
                force[i].0 += ux * pull;
                force[i].1 += uy * pull;
                force[j].0 -= ux * pull;
                force[j].1 -= uy * pull;
            }
        }
        for (b, f) in self.bodies.iter_mut().zip(&force) {
            let (gx, gy) = (-b.pos.0 * p.gravity * 0.05, -b.pos.1 * p.gravity * 0.05);
            if pinned.contains(&b.id) {
                b.vel = (0.0, 0.0);
                continue;
            }
            // a step never moves a card by more than its own width
            let cap = |v: f32| v.clamp(-w, w);
            b.vel = (
                cap((b.vel.0 + f.0 + gx) * p.damping),
                cap((b.vel.1 + f.1 + gy) * p.damping),
            );
            b.pos.0 += b.vel.0 * self.alpha;
            b.pos.1 += b.vel.1 * self.alpha;
        }
        self.alpha *= 1.0 - p.cooling;
    }
}

/// The hue, 0..1, of a tag: from its name, so the same on every run.
pub fn tag_hue(tag: &str) -> f32 {
    let hash = tag
        .bytes()
        .fold(2166136261u32, |h, b| (h ^ b as u32).wrapping_mul(16777619));
    (hash % 360) as f32 / 360.0
}

/// The tags that make an area: those of at least two of the tasks, sorted.
pub fn area_tags(input: &Input) -> Vec<String> {
    let mut count: HashMap<&str, usize> = HashMap::new();
    for t in &input.nodes {
        for g in &t.tags {
            *count.entry(g).or_default() += 1;
        }
    }
    let mut v: Vec<String> = count
        .into_iter()
        .filter(|(_, n)| *n >= 2)
        .map(|(t, _)| t.to_string())
        .collect();
    v.sort();
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(tags: &[&[&str]]) -> Input {
        let nodes: Vec<String> = tags
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let t: Vec<String> = t.iter().map(|g| format!("{g:?}")).collect();
                format!(
                    r#"{{"id":{},"title":"t","state":"todo","tags":[{}]}}"#,
                    i + 1,
                    t.join(",")
                )
            })
            .collect();
        serde_json::from_str(&format!(r#"{{"nodes":[{}]}}"#, nodes.join(","))).unwrap()
    }

    fn run(sim: &mut Sim, p: &Params, edges: &[(u64, u64)], pinned: &HashSet<u64>) {
        for _ in 0..600 {
            sim.step(p, (240.0, 80.0), edges, pinned);
        }
    }

    fn dist(sim: &Sim, a: u64, b: u64) -> f32 {
        let p = |id| sim.bodies.iter().find(|b| b.id == id).unwrap().pos;
        let (p, q) = (p(a), p(b));
        ((p.0 - q.0).powi(2) + (p.1 - q.1).powi(2)).sqrt()
    }

    #[test]
    fn tasks_with_a_shared_tag_end_closer_than_those_without() {
        let i = input(&[&["a"], &["a"], &["b"], &["c"]]);
        let mut sim = Sim::new(&i, 400.0);
        run(&mut sim, &Params::default(), &[], &HashSet::new());
        assert!(dist(&sim, 1, 2) < dist(&sim, 3, 4), "{sim:?}");
        assert!(dist(&sim, 1, 2) < dist(&sim, 1, 3));
    }

    #[test]
    fn the_same_input_gives_the_same_picture() {
        let i = input(&[&["a"], &["a", "b"], &["b"], &[]]);
        let (mut x, mut y) = (Sim::new(&i, 400.0), Sim::new(&i, 400.0));
        let edges = [(1, 3)];
        run(&mut x, &Params::default(), &edges, &HashSet::new());
        run(&mut y, &Params::default(), &edges, &HashSet::new());
        let pos = |s: &Sim| s.bodies.iter().map(|b| b.pos).collect::<Vec<_>>();
        assert_eq!(pos(&x), pos(&y));
    }

    #[test]
    fn the_tags_pull_only_when_the_areas_are_on() {
        let i = input(&[&["a"], &["a"]]);
        let strong = Params {
            tag_pull: 3.0,
            gravity: 0.0,
            ..Params::default()
        };
        let mut on = Sim::new(&i, 900.0);
        let mut off = on.clone();
        run(&mut on, &strong, &[], &HashSet::new());
        let no_areas = Params {
            areas: false,
            ..strong
        };
        run(&mut off, &no_areas, &[], &HashSet::new());
        assert!(dist(&on, 1, 2) < dist(&off, 1, 2));
    }

    #[test]
    fn the_links_pull_only_when_they_are_on() {
        let i = input(&[&[], &[]]);
        let edges = [(1, 2)];
        let strong = Params {
            link_pull: 3.0,
            gravity: 0.0,
            ..Params::default()
        };
        let mut on = Sim::new(&i, 900.0);
        let mut off = on.clone();
        run(&mut on, &strong, &edges, &HashSet::new());
        let no_links = Params {
            links: false,
            ..strong
        };
        run(&mut off, &no_links, &edges, &HashSet::new());
        assert!(dist(&on, 1, 2) < dist(&off, 1, 2));
    }

    #[test]
    fn a_pinned_card_does_not_move_and_the_picture_cools() {
        let i = input(&[&["a"], &["a"]]);
        let mut sim = Sim::new(&i, 900.0);
        let at = sim.bodies[0].pos;
        run(&mut sim, &Params::default(), &[], &HashSet::from([1]));
        assert_eq!(sim.bodies[0].pos, at);
        assert!(sim.at_rest());
        sim.reheat();
        assert!(!sim.at_rest());
    }

    #[test]
    fn an_alien_is_pushed_out_of_an_area() {
        // cards 1 and 2 carry `a`, card 3 does not
        let i = input(&[&["a"], &["a"], &[]]);
        let strong = Params {
            gravity: 0.0,
            tag_pull: 0.0,
            repulsion: 0.1,
            ..Params::default()
        };
        let start = |sim: &mut Sim| {
            let at = [(-300.0, 0.0), (300.0, 0.0), (0.0, 10.0)];
            for (b, p) in sim.bodies.iter_mut().zip(at) {
                b.pos = p;
            }
        };
        let inside = |sim: &Sim| {
            sim.bodies[2].pos.0.abs() < 300.0 + 120.0 + AREA_PAD
                && sim.bodies[2].pos.1.abs() < 40.0 + AREA_PAD
        };
        let mut on = Sim::new(&i, 400.0);
        start(&mut on);
        let mut off = on.clone();
        run(&mut on, &strong, &[], &HashSet::new());
        assert!(!inside(&on), "{on:?}");
        let calm = Params {
            alien_push: 0.0,
            ..strong.clone()
        };
        run(&mut off, &calm, &[], &HashSet::new());
        assert!(inside(&off), "{off:?}");
        // the areas switched off: no push either
        let mut none = Sim::new(&i, 400.0);
        start(&mut none);
        let no_areas = Params {
            areas: false,
            ..strong
        };
        run(&mut none, &no_areas, &[], &HashSet::new());
        assert!(inside(&none), "{none:?}");
    }

    #[test]
    fn an_area_needs_two_tasks_with_the_tag() {
        assert_eq!(area_tags(&input(&[&["a", "b"], &["a"], &["c"]])), ["a"]);
    }
}
