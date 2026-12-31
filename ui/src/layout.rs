//! The layout the owner made: for each view (`tasks`, `areas`) the place of every card, the zoom and
//! the pan; for `tags` the zoom and the pan only, its places follow from the tasks. The page keeps it as the owner leaves it, sends its changes to the server, which
//! stores them, and gets it back when it loads; so it is the same after a reload and after the
//! server stopped and started.
//!
//! The page and the server speak in lines of text, applied in order:
//!
//! ```text
//! view <view> <zoom> <pan x> <pan y>
//! card <view> <task id> <x> <y>
//! reset <view>
//! theme <dark|light>
//! base <id> <opened> <json>
//! nobase <id>
//! ```
//!
//! `reset` forgets the layout of a view: its zoom, its pan and every place. A place is the centre
//! of a card in the units of the canvas; the pan is where the zero of the canvas is on the page,
//! in points from the corner of the page, so a bar that is open or closed does not move it.
//! `base` is a custom base layer (`levels::Record`): its number, when it was opened last, and its name
//! and steps as JSON, which are the rest of the line. `nobase` deletes it.

use crate::levels::Record;
use crate::model::{transient, View};
use crate::theme;
use eframe::egui::Theme;
use std::collections::{BTreeMap, HashMap};

/// A change is sent when no other came for this long: a drag, a zoom or the force layout in
/// motion changes the layout many times a second, and is one write.
pub const DEBOUNCE_MS: f64 = 500.0;

/// The zoom, the pan x and the pan y of a view.
pub type Frame = (f32, f32, f32);

/// The layout of one view as the owner left it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kept {
    /// None until the view was shown once: its first picture is fitted to the screen.
    pub frame: Option<Frame>,
    /// The place of every card that was ever drawn in the view, a hidden one too: it comes back
    /// where it was.
    pub at: HashMap<u64, (f32, f32)>,
}

/// A place as it is kept: a tenth of a canvas unit is finer than the eye.
pub fn place(x: f32, y: f32) -> (f32, f32) {
    ((x * 10.0).round() / 10.0, (y * 10.0).round() / 10.0)
}

/// A zoom and a pan as they are kept.
pub fn frame(zoom: f32, pan_x: f32, pan_y: f32) -> Frame {
    let (x, y) = place(pan_x, pan_y);
    ((zoom * 1000.0).round() / 1000.0, x, y)
}

/// The kept layout of the views, and the theme.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    /// The choice of the owner; none when they never made one.
    pub theme: Option<Theme>,
    /// The custom base layers, by their number.
    pub bases: BTreeMap<u64, Record>,
    tasks: Kept,
    areas: Kept,
    tags: Kept,
}

impl Layout {
    pub fn of(&self, view: View) -> &Kept {
        match view {
            View::Tasks => &self.tasks,
            View::Areas => &self.areas,
            View::Tags => &self.tags,
        }
    }

    fn of_mut(&mut self, view: View) -> &mut Kept {
        match view {
            View::Tasks => &mut self.tasks,
            View::Areas => &mut self.areas,
            View::Tags => &mut self.tags,
        }
    }

    /// The layout the lines of `text` make, as the server gives them. A line that is not one of
    /// the format is skipped.
    pub fn parse(text: &str) -> Layout {
        let mut layout = Layout::default();
        for line in text.lines() {
            let w: Vec<&str> = line.split_whitespace().collect();
            let num = |s: &str| s.parse::<f32>().ok().filter(|n| n.is_finite());
            match w.as_slice() {
                ["view", view, zoom, x, y] => {
                    if let (Some(v), Some(zoom), Some(x), Some(y)) =
                        (View::named(view), num(zoom), num(x), num(y))
                    {
                        layout.of_mut(v).frame = Some((zoom, x, y));
                    }
                }
                ["card", view, id, x, y] => {
                    if let (Some(v), Ok(id), Some(x), Some(y)) =
                        (View::named(view), id.parse::<u64>(), num(x), num(y))
                    {
                        layout.of_mut(v).at.insert(id, (x, y));
                    }
                }
                ["reset", view] => {
                    if let Some(v) = View::named(view) {
                        *layout.of_mut(v) = Kept::default();
                    }
                }
                ["theme", name] => {
                    layout.theme = theme::by_name(name).or(layout.theme);
                }
                ["base", id, opened, ..] => {
                    let body = line.splitn(4, ' ').nth(3);
                    let body = body.and_then(|b| serde_json::from_str(b).ok());
                    if let (Ok(id), Ok(opened), Some(body)) = (id.parse(), opened.parse(), body) {
                        layout.bases.insert(id, Record { id, opened, body });
                    }
                }
                ["nobase", id] => {
                    if let Ok(id) = id.parse::<u64>() {
                        layout.bases.remove(&id);
                    }
                }
                _ => {}
            }
        }
        layout
    }

    /// The owner chose the theme.
    pub fn set_theme(&mut self, theme: Theme, out: &mut Outbox, now: f64) {
        self.theme = Some(theme);
        out.theme = Some(theme);
        out.changed_at = now;
    }

    /// Takes the custom base layers that changed; None is a deleted one.
    pub fn set_bases(&mut self, changed: Vec<(u64, Option<Record>)>, out: &mut Outbox, now: f64) {
        for (id, base) in changed {
            match &base {
                Some(r) => self.bases.insert(id, r.clone()),
                None => self.bases.remove(&id),
            };
            out.bases.insert(id, base);
            out.changed_at = now;
        }
    }

    /// Takes what the page shows in `view` now: its zoom and pan, and the places of the drawn
    /// cards. What differs from the kept layout is kept and put into `out`, at the time `now`.
    pub fn keep(
        &mut self,
        view: View,
        shown: Frame,
        cards: impl Iterator<Item = (u64, (f32, f32))>,
        out: &mut Outbox,
        now: f64,
    ) {
        let kept = self.of_mut(view);
        if kept.frame != Some(shown) {
            kept.frame = Some(shown);
            out.of_mut(view).frame = Some(shown);
            out.changed_at = now;
        }
        for (id, at) in cards {
            if kept.at.get(&id) != Some(&at) {
                kept.at.insert(id, at);
                // a card of a plan has a place as long as the page is open, and is not stored
                if transient(id) {
                    continue;
                }
                out.of_mut(view).cards.insert(id, at);
                out.changed_at = now;
            }
        }
    }

    /// Forgets the places of the cards of `view`, and with `whole` its zoom and pan too: the view
    /// is laid out again, and fitted again when it has no zoom of its own.
    pub fn reset(&mut self, view: View, whole: bool, out: &mut Outbox, now: f64) {
        let kept = self.of_mut(view);
        kept.at.clear();
        if whole {
            kept.frame = None;
        }
        *out.of_mut(view) = Pending {
            reset: true,
            frame: kept.frame,
            cards: BTreeMap::new(),
        };
        out.changed_at = now;
    }
}

/// The changes of a view that are not sent yet.
#[derive(Debug, Default, PartialEq)]
struct Pending {
    reset: bool,
    frame: Option<Frame>,
    cards: BTreeMap<u64, (f32, f32)>,
}

impl Pending {
    fn is_empty(&self) -> bool {
        !self.reset && self.frame.is_none() && self.cards.is_empty()
    }
}

/// The changes of the layout that wait to be sent to the server, and when the last one came.
#[derive(Debug, Default)]
pub struct Outbox {
    tasks: Pending,
    areas: Pending,
    tags: Pending,
    theme: Option<Theme>,
    bases: BTreeMap<u64, Option<Record>>,
    changed_at: f64,
}

impl Outbox {
    fn of_mut(&mut self, view: View) -> &mut Pending {
        match view {
            View::Tasks => &mut self.tasks,
            View::Areas => &mut self.areas,
            View::Tags => &mut self.tags,
        }
    }

    /// The lines of the changes, once nothing changed for `DEBOUNCE_MS` (`now` and the time of a
    /// change are milliseconds of one clock) or at once with `force`; None when there is nothing
    /// to send or the layout is still changing. What it gives is sent: it is not given again.
    pub fn take(&mut self, now: f64, force: bool) -> Option<String> {
        let views = [&self.tasks, &self.areas, &self.tags];
        let rest = self.theme.is_none() && self.bases.is_empty();
        if views.iter().all(|p| p.is_empty()) && rest {
            return None;
        }
        if !force && now - self.changed_at < DEBOUNCE_MS {
            return None;
        }
        let mut text = String::new();
        if let Some(chosen) = self.theme.take() {
            text.push_str(&format!("theme {}\n", theme::name(chosen)));
        }
        for (id, base) in std::mem::take(&mut self.bases) {
            let body = base.map(|r| (r.opened, serde_json::to_string(&r.body)));
            match body {
                Some((opened, Ok(body))) => text.push_str(&format!("base {id} {opened} {body}\n")),
                Some((_, Err(_))) => {}
                None => text.push_str(&format!("nobase {id}\n")),
            }
        }
        for view in View::ALL {
            let (name, p) = (view.name(), std::mem::take(self.of_mut(view)));
            if p.reset {
                text.push_str(&format!("reset {name}\n"));
            }
            if let Some((zoom, x, y)) = p.frame {
                text.push_str(&format!("view {name} {zoom} {x} {y}\n"));
            }
            for (id, (x, y)) in &p.cards {
                text.push_str(&format!("card {name} {id} {x} {y}\n"));
            }
        }
        Some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lines_make_a_layout_and_a_bad_line_is_skipped() {
        let l = Layout::parse(
            "view tasks 0.5 10 -20.5\ncard tasks 7 100 200\ncard areas 7 -1.5 2\n\
             card tasks x 1 2\ncard nowhere 8 1 2\nview areas NaN 0 0\nwhat is this\n\
             card tasks 8 3 4\n",
        );
        assert_eq!(l.of(View::Tasks).frame, Some((0.5, 10.0, -20.5)));
        assert_eq!(
            l.of(View::Tasks).at,
            HashMap::from([(7, (100.0, 200.0)), (8, (3.0, 4.0))])
        );
        assert_eq!(l.of(View::Areas).frame, None);
        assert_eq!(l.of(View::Areas).at, HashMap::from([(7, (-1.5, 2.0))]));
        // the lines apply in order: a reset forgets what stands before it
        let l =
            Layout::parse("card tasks 7 1 2\nview tasks 2 0 0\nreset tasks\ncard tasks 8 3 4\n");
        assert_eq!(
            l.of(View::Tasks),
            &Kept {
                frame: None,
                at: HashMap::from([(8, (3.0, 4.0))])
            }
        );
    }

    #[test]
    fn only_what_differs_is_sent_and_only_when_the_layout_rests() {
        let (mut l, mut out) = (Layout::default(), Outbox::default());
        assert_eq!(out.take(10_000.0, true), None, "nothing to send");
        let cards = |x: f32| [(2, (x, 5.0)), (1, (0.0, 0.0))].into_iter();
        l.keep(View::Tasks, (1.0, 0.0, 0.0), cards(10.0), &mut out, 1000.0);
        // a drag: the card 2 moves in every frame, the last place is the one that is sent
        l.keep(View::Tasks, (1.0, 0.0, 0.0), cards(20.0), &mut out, 1100.0);
        l.keep(View::Tasks, (1.0, 0.0, 0.0), cards(30.5), &mut out, 1200.0);
        assert_eq!(out.take(1300.0, false), None, "it still moves");
        assert_eq!(out.take(1699.0, false), None);
        assert_eq!(
            out.take(1700.0, false).as_deref(),
            Some("view tasks 1 0 0\ncard tasks 1 0 0\ncard tasks 2 30.5 5\n")
        );
        assert_eq!(out.take(9000.0, false), None, "it is sent once");
        // the same picture again is no change
        l.keep(View::Tasks, (1.0, 0.0, 0.0), cards(30.5), &mut out, 9000.0);
        assert_eq!(out.take(99_000.0, true), None);
        // a zoom in the other view; the page closes before the layout rests
        l.keep(View::Areas, (0.25, 3.0, 4.0), cards(30.5), &mut out, 9100.0);
        assert_eq!(
            out.take(9101.0, true).as_deref(),
            Some("view areas 0.25 3 4\ncard areas 1 0 0\ncard areas 2 30.5 5\n")
        );
        // what was sent is what a page that loads gets back
        let sent = "view tasks 1 0 0\ncard tasks 1 0 0\ncard tasks 2 30.5 5\n\
                    view areas 0.25 3 4\ncard areas 1 0 0\ncard areas 2 30.5 5\n";
        assert_eq!(Layout::parse(sent), l);
    }

    #[test]
    fn a_reset_forgets_the_places_and_the_frame_only_when_asked() {
        let (mut l, mut out) = (Layout::default(), Outbox::default());
        let cards = || [(1, (1.0, 2.0))].into_iter();
        l.keep(View::Tasks, (2.0, 0.0, 0.0), cards(), &mut out, 0.0);
        l.keep(View::Areas, (3.0, 0.0, 0.0), cards(), &mut out, 0.0);
        out.take(0.0, true);
        // the geometry of the tree changed: the places go, the zoom and the pan stay
        l.reset(View::Tasks, false, &mut out, 0.0);
        assert_eq!(l.of(View::Tasks).frame, Some((2.0, 0.0, 0.0)));
        assert!(l.of(View::Tasks).at.is_empty());
        assert_eq!(
            l.of(View::Areas).at.len(),
            1,
            "the other view is not touched"
        );
        // the new places come after the reset in what is sent
        l.keep(View::Tasks, (2.0, 0.0, 0.0), cards(), &mut out, 0.0);
        let sent = out.take(0.0, true).unwrap();
        assert_eq!(sent, "reset tasks\nview tasks 2 0 0\ncard tasks 1 1 2\n");
        // `r`: the view is as if it was never shown
        l.reset(View::Tasks, true, &mut out, 0.0);
        assert_eq!(l.of(View::Tasks), &Kept::default());
        assert_eq!(out.take(0.0, true).as_deref(), Some("reset tasks\n"));
    }

    #[test]
    fn the_tags_keep_their_zoom_and_pan() {
        let (mut l, mut out) = (Layout::default(), Outbox::default());
        l.keep(
            View::Tags,
            (0.5, 7.0, 8.0),
            std::iter::empty(),
            &mut out,
            0.0,
        );
        let sent = out.take(0.0, true).unwrap();
        assert_eq!(sent, "view tags 0.5 7 8\n");
        assert_eq!(out.take(0.0, true), None);
        assert_eq!(Layout::parse(&sent), l);
        l.reset(View::Tags, true, &mut out, 0.0);
        assert_eq!(out.take(0.0, true).as_deref(), Some("reset tags\n"));
    }

    #[test]
    fn a_custom_base_layer_is_one_line_and_comes_back_as_it_was() {
        use crate::levels::{Body, By, Cut, Recipe};
        let (mut l, mut out) = (Layout::default(), Outbox::default());
        let cut = Cut {
            texts: crate::model::Values::texts(["two  words"].into_iter(), false),
            ..Default::default()
        };
        let ids = [3, 4].into();
        let step = |by, unfolded: &[u64]| Recipe {
            by,
            unfolded: unfolded.iter().copied().collect(),
        };
        let steps = vec![
            step(By::Focus { ids, session: None }, &[5]),
            step(By::Filter(cut), &[]),
        ];
        let name = Some("a name\nof  two lines".to_string());
        let record = |id| Record {
            id,
            opened: 2,
            body: Body {
                name: name.clone(),
                steps: steps.clone(),
            },
        };
        let both = vec![(8, Some(record(8))), (9, Some(record(9)))];
        l.set_bases(both, &mut out, 0.0);
        let mut sent = out.take(0.0, true).unwrap();
        assert_eq!(sent.lines().count(), 2, "{sent}");
        assert_eq!(Layout::parse(&sent), l);
        l.set_bases(vec![(9, None)], &mut out, 0.0);
        let gone = out.take(0.0, true).unwrap();
        assert_eq!(gone, "nobase 9\n");
        sent.push_str(&gone);
        assert_eq!(Layout::parse(&sent), l);
        assert_eq!(l.bases.into_keys().collect::<Vec<_>>(), [8]);
        // one that the page cannot read is skipped
        assert!(Layout::parse("base 1 1 {}\nbase 1 1\n").bases.is_empty());
    }

    #[test]
    fn what_is_kept_is_rounded() {
        assert_eq!(place(1.04, -2.06), (1.0, -2.1));
        assert_eq!(frame(0.12345, 9.99, 0.04), (0.123, 10.0, 0.0));
    }
}
