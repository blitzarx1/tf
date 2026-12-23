//! The focus: a click on a task named in a bar (of a session card, or in the details of a task or
//! of a multiselect) flies the view to it, in three phases.
//!
//! 1. `Bird`: the view is fitted to every drawn card.
//! 2. `Find`: at that zoom, the view is panned to the task and its cones, up to some
//!    generations: their middle comes to the middle of the graph. All the panning is here.
//! 3. `Close`: the view is fitted to them: it zooms in where it stands, with no pan.
//!
//! This module is the maths of it, with no page: the frame of the view is a function of the
//! frame the flight started on, the frames it goes to and the time. The page gives the targets
//! of each frame from the places of its cards, and writes the result (`App::step_flight`).

use eframe::egui::{Pos2, Rect, Vec2};

/// How long a phase takes, in seconds.
pub const PHASE_SECS: f64 = 0.5;
/// How many links away from the task the last phase zooms in on, by default.
pub const GENERATIONS: usize = 10;
/// The free room a fit leaves around the cards, both sides together, in points.
const MARGIN: f32 = 80.0;
/// A fit never zooms out further than this.
const MIN_ZOOM: f32 = 0.02;

/// The zoom and the pan of the graph: the point `p` of the canvas is drawn at `p * zoom + pan`,
/// counted from the corner of the graph on the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub zoom: f32,
    pub pan: Vec2,
}

impl Frame {
    /// The point of the canvas that is in the middle of a graph of `size`.
    fn middle(self, size: Vec2) -> Pos2 {
        ((size / 2.0 - self.pan) / self.zoom).to_pos2()
    }

    /// The same view, to the eye: a move from one to the other would not be seen.
    fn same(self, other: Frame) -> bool {
        (self.zoom / other.zoom - 1.0).abs() < 0.005 && (self.pan - other.pan).length() < 0.5
    }
}

/// The frame that shows the whole of `bounds` in the middle of a graph of `size`, zoomed in at
/// most to `max_zoom`.
pub fn fit(bounds: Rect, size: Vec2, max_zoom: f32) -> Frame {
    let room = size - Vec2::splat(MARGIN);
    let zoom = (room.x / bounds.width())
        .min(room.y / bounds.height())
        .clamp(MIN_ZOOM, max_zoom);
    centred(bounds.center(), zoom, size)
}

/// The frame of the zoom `zoom` with the point `on` of the canvas in the middle of a graph of
/// `size`.
pub fn centred(on: Pos2, zoom: f32, size: Vec2) -> Frame {
    Frame {
        zoom,
        pan: size / 2.0 - on.to_vec2() * zoom,
    }
}

/// The frame on the way from `from` (`t` 0) to `to` (`t` 1): the point in the middle of the graph
/// moves along a line of the canvas and the zoom by equal factors, both slow at the two ends.
pub fn blend(from: Frame, to: Frame, t: f32, size: Vec2) -> Frame {
    let t = t.clamp(0.0, 1.0);
    let t = t * t * (3.0 - 2.0 * t);
    let (a, b) = (from.middle(size), to.middle(size));
    let zoom = from.zoom * (to.zoom / from.zoom).powf(t);
    centred(a + (b - a) * t, zoom, size)
}

/// The frames the three phases of a flight go to, in their order, in a graph of `size`: `all` is
/// the bounds of every drawn card, `close` the bounds of the task with its cones up to the
/// generations asked for. The second has the zoom of the first and the middle of the third, so
/// the second phase only pans and the third only zooms.
pub fn targets(all: Rect, close: Rect, size: Vec2, max_zoom: f32) -> [Frame; 3] {
    let bird = fit(all, size, max_zoom);
    [
        bird,
        centred(close.center(), bird.zoom, size),
        fit(close, size, max_zoom),
    ]
}

/// The phases of a flight, in their order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Bird,
    Find,
    Close,
}

impl Phase {
    fn next(self) -> Option<Phase> {
        match self {
            Phase::Bird => Some(Phase::Find),
            Phase::Find => Some(Phase::Close),
            Phase::Close => None,
        }
    }
}

/// A running flight to the task `id`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    pub id: u64,
    phase: Phase,
    /// The frame the phase started on; None until the first step gives the view of the page.
    from: Option<Frame>,
    /// The time of the page at which the phase started.
    since: f64,
}

impl Flight {
    /// A flight to the task `id` that starts at the time `now` of the page.
    pub fn new(id: u64, now: f64) -> Self {
        Flight {
            id,
            phase: Phase::Bird,
            from: None,
            since: now,
        }
    }

    /// The frame of the view at the time `now`, and whether the flight is over with it. `view`
    /// is the frame the page has, used once, as the start; `targets` are the frames the three
    /// phases go to, in their order. A phase with nothing to move takes no time.
    pub fn step(
        &mut self,
        now: f64,
        view: Frame,
        targets: [Frame; 3],
        size: Vec2,
    ) -> (Frame, bool) {
        loop {
            let from = *self.from.get_or_insert(view);
            let to = targets[self.phase as usize];
            let moves = !from.same(to);
            let t = (now - self.since) / PHASE_SECS;
            if moves && t < 1.0 {
                return (blend(from, to, t as f32, size), false);
            }
            let Some(next) = self.phase.next() else {
                return (to, true);
            };
            self.phase = next;
            self.from = Some(to);
            if moves {
                self.since += PHASE_SECS;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{pos2, vec2};

    const SIZE: Vec2 = vec2(1080.0, 680.0);

    fn close(a: Frame, b: Frame) -> bool {
        (a.zoom - b.zoom).abs() < 1e-4 && (a.pan - b.pan).length() < 1e-2
    }

    #[test]
    fn a_fit_shows_the_bounds_in_the_middle_and_never_zooms_in_beyond_the_cap() {
        // 2000 x 600 in a room of 1000 x 600: the width decides, half the size
        let bounds = Rect::from_min_max(pos2(0.0, 0.0), pos2(2000.0, 600.0));
        let f = fit(bounds, SIZE, 1.0);
        assert_eq!(f.zoom, 0.5);
        assert_eq!(f.middle(SIZE), bounds.center());
        // one card would fill the page: the cap holds
        let card = Rect::from_center_size(pos2(50.0, 70.0), vec2(240.0, 96.0));
        let f = fit(card, SIZE, 1.0);
        assert_eq!(f.zoom, 1.0);
        assert_eq!(f.pan, SIZE / 2.0 - vec2(50.0, 70.0));
    }

    #[test]
    fn centred_puts_the_point_in_the_middle_at_the_zoom_it_is_given() {
        let f = centred(pos2(300.0, -40.0), 0.25, SIZE);
        assert_eq!(f.zoom, 0.25);
        assert_eq!(f.middle(SIZE), pos2(300.0, -40.0));
    }

    #[test]
    fn a_blend_starts_and_ends_on_its_frames_and_is_half_way_in_the_middle() {
        let from = centred(pos2(0.0, 0.0), 0.25, SIZE);
        let to = centred(pos2(400.0, 200.0), 1.0, SIZE);
        assert!(close(blend(from, to, 0.0, SIZE), from));
        assert!(close(blend(from, to, 1.0, SIZE), to));
        let half = blend(from, to, 0.5, SIZE);
        // the zoom goes by equal factors: 0.25 -> 0.5 -> 1
        assert!((half.zoom - 0.5).abs() < 1e-4);
        assert!((half.middle(SIZE) - pos2(200.0, 100.0)).length() < 1e-2);
        // slow at the ends: a tenth of the time is less than a tenth of the way
        let early = blend(from, to, 0.1, SIZE).middle(SIZE);
        assert!(early.x < 40.0);
        // a time outside the phase is its end
        assert!(close(blend(from, to, 7.0, SIZE), to));
    }

    #[test]
    fn the_second_phase_only_pans_and_the_third_only_zooms() {
        let all = Rect::from_min_max(pos2(0.0, 0.0), pos2(4000.0, 3000.0));
        let near = Rect::from_min_max(pos2(3000.0, 200.0), pos2(3900.0, 500.0));
        let [bird, find, close_up] = targets(all, near, SIZE, 1.0);
        assert_eq!(bird, fit(all, SIZE, 1.0));
        // the pan: the zoom of the bird eye, the middle of what the last phase shows
        assert_eq!(find.zoom, bird.zoom);
        assert!((find.middle(SIZE) - near.center()).length() < 1e-2);
        // the zoom: the same middle, so no pan is left for it
        assert_eq!(close_up, fit(near, SIZE, 1.0));
        assert!((close_up.middle(SIZE) - find.middle(SIZE)).length() < 1e-2);
        assert!(close_up.zoom > find.zoom);
        // half way through the last phase the middle has not moved
        let half = blend(find, close_up, 0.5, SIZE);
        assert!((half.middle(SIZE) - near.center()).length() < 1e-2);
    }

    #[test]
    fn a_flight_goes_through_the_three_phases_one_after_another() {
        let view = centred(pos2(900.0, 900.0), 1.0, SIZE);
        let bird = centred(pos2(0.0, 0.0), 0.1, SIZE);
        let find = centred(pos2(500.0, 0.0), 0.1, SIZE);
        let near = centred(pos2(450.0, 30.0), 0.8, SIZE);
        let targets = [bird, find, near];
        let mut flight = Flight::new(7, 10.0);
        // the first step is the view the page has
        let (at, done) = flight.step(10.0, view, targets, SIZE);
        assert!(!done && close(at, view));
        let (mid, done) = flight.step(10.25, view, targets, SIZE);
        assert!(!done && close(mid, blend(view, bird, 0.5, SIZE)));
        // the second phase starts where the first ended, whatever the view is said to be
        let (at, done) = flight.step(10.5, near, targets, SIZE);
        assert!(!done && close(at, bird));
        let (mid, done) = flight.step(10.75, near, targets, SIZE);
        assert!(!done && close(mid, blend(bird, find, 0.5, SIZE)));
        assert!((mid.zoom - 0.1).abs() < 1e-4, "the pan keeps the zoom");
        let (mid, done) = flight.step(11.25, view, targets, SIZE);
        assert!(!done && close(mid, blend(find, near, 0.5, SIZE)));
        assert_eq!(flight.step(11.5, view, targets, SIZE), (near, true));
    }

    #[test]
    fn a_phase_with_nothing_to_move_takes_no_time() {
        // the view is the bird eye already, and the task is in its middle
        let bird = centred(pos2(0.0, 0.0), 0.1, SIZE);
        let near = centred(pos2(40.0, 0.0), 0.8, SIZE);
        let mut flight = Flight::new(7, 3.0);
        let (at, done) = flight.step(3.25, bird, [bird, bird, near], SIZE);
        assert!(!done && close(at, blend(bird, near, 0.5, SIZE)));
        assert_eq!(
            flight.step(3.5, bird, [bird, bird, near], SIZE),
            (near, true)
        );
        // nothing to do at all: over in its first step
        let mut flight = Flight::new(7, 3.0);
        assert_eq!(
            flight.step(3.0, near, [near, near, near], SIZE),
            (near, true)
        );
    }

    #[test]
    fn a_late_frame_lands_in_the_phase_of_its_time() {
        let view = centred(pos2(900.0, 900.0), 1.0, SIZE);
        let bird = centred(pos2(0.0, 0.0), 0.1, SIZE);
        let find = centred(pos2(500.0, 0.0), 0.1, SIZE);
        let near = centred(pos2(450.0, 30.0), 0.8, SIZE);
        // the page slept through the first phase and half of the second
        let mut flight = Flight::new(7, 0.0);
        let (at, done) = flight.step(0.75, view, [bird, find, near], SIZE);
        assert!(!done && close(at, blend(bird, find, 0.5, SIZE)));
        // and through all of it
        let mut flight = Flight::new(7, 0.0);
        assert_eq!(
            flight.step(60.0, view, [bird, find, near], SIZE),
            (near, true)
        );
    }
}
