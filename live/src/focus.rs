//! The focus: a click on a task named in a bar (of a session card, or in the details of a task or
//! of a multiselect), or a click of the middle button on a card, flies the view to the task, in
//! two phases.
//!
//! 1. `Out`: the view zooms out where it stands, until the card of the task is on the screen. A
//!    task that is there already leaves nothing to do.
//! 2. `Cones`: the view is fitted to the task and its cones, up to some generations (the layer
//!    they are lifted to, `lift`): it zooms in
//!    or out, and pans to their middle, so that they take the room of the screen.
//!
//! This module is the maths of it, with no page: the frame of the view is a function of the
//! frame the flight started on, the frames it goes to and the time. The page gives the places of
//! its cards, from which the frames are counted, and writes the result (`App::step_flight`).

use eframe::egui::{Pos2, Rect, Vec2};

/// How long a phase takes, in seconds.
pub const PHASE_SECS: f64 = 0.5;
/// How many generations on each side of the task a focus lifts and the last phase zooms in on, by
/// default.
pub const GENERATIONS: usize = 3;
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

/// How far a move is at the part `t` of its time, 0 to 1: slow at the two ends.
pub fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The frame on the way from `from` (`t` 0) to `to` (`t` 1): the point in the middle of the graph
/// moves along a line of the canvas and the zoom by equal factors, both slow at the two ends.
pub fn blend(from: Frame, to: Frame, t: f32, size: Vec2) -> Frame {
    let t = ease(t);
    let (a, b) = (from.middle(size), to.middle(size));
    let zoom = from.zoom * (to.zoom / from.zoom).powf(t);
    centred(a + (b - a) * t, zoom, size)
}

/// The zoom at which the whole of `bounds` is on a graph of `size` whose middle shows the point
/// `on` of the canvas: what is furthest from `on`, on each axis, comes to the free room at the
/// side.
fn zoom_around(on: Pos2, bounds: Rect, size: Vec2) -> f32 {
    let room = (size - Vec2::splat(MARGIN)) / 2.0;
    let far = (on - bounds.min).max(bounds.max - on);
    (room.x / far.x).min(room.y / far.y)
}

/// The frames the two phases of a flight go to, in their order, in a graph of `size`: `start` is
/// the frame the flight started on, `task` the card of the task (the bounds of them all, for the
/// tasks of a session) and `close` the bounds of the task with its cones up to the generations asked for. The first keeps the middle of `start`
/// and zooms out as far as the card asks, not at all when it is on the screen, so it only zooms;
/// the second is the fit of `close`, zoomed in at most to `max_zoom`.
pub fn targets(start: Frame, task: Rect, close: Rect, size: Vec2, max_zoom: f32) -> [Frame; 2] {
    let middle = start.middle(size);
    let reach = zoom_around(middle, task, size).max(MIN_ZOOM);
    let out = if reach < start.zoom {
        centred(middle, reach, size)
    } else {
        start
    };
    [out, fit(close, size, max_zoom)]
}

/// The phases of a flight, in their order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Out,
    Cones,
}

impl Phase {
    fn next(self) -> Option<Phase> {
        match self {
            Phase::Out => Some(Phase::Cones),
            Phase::Cones => None,
        }
    }
}

/// A running flight to the focused tasks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    phase: Phase,
    /// The frame the flight started on; None until the page gives its view.
    start: Option<Frame>,
    /// The frame the phase started on; None until the first step gives the view of the page.
    from: Option<Frame>,
    /// The time of the page at which the phase started.
    since: f64,
}

impl Flight {
    /// A flight that starts at the time `now` of the page.
    pub fn new(now: f64) -> Self {
        Flight {
            phase: Phase::Out,
            start: None,
            from: None,
            since: now,
        }
    }

    /// Since when the flight is in its last phase, the fit; None while it zooms out.
    pub fn fits_since(&self) -> Option<f64> {
        (self.phase == Phase::Cones).then_some(self.since)
    }

    /// The frame the flight started on: `view`, the frame the page has, the first time it is
    /// asked, and that one ever after. The frames the flight goes to are counted from it
    /// (`targets`), so they do not move while the view does.
    pub fn start(&mut self, view: Frame) -> Frame {
        *self.start.get_or_insert(view)
    }

    /// The frame of the view at the time `now`, and whether the flight is over with it. `view`
    /// is the frame the page has, used once, as the start; `targets` are the frames the two
    /// phases go to, in their order. A phase with nothing to move takes no time.
    pub fn step(
        &mut self,
        now: f64,
        view: Frame,
        targets: [Frame; 2],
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

    /// A card of the real size with its middle at `at`.
    fn card(at: Pos2) -> Rect {
        Rect::from_center_size(at, vec2(240.0, 96.0))
    }

    /// Where the frame draws the point `p` of the canvas, counted from the corner of the graph.
    fn drawn(f: Frame, p: Pos2) -> Pos2 {
        (p.to_vec2() * f.zoom + f.pan).to_pos2()
    }

    #[test]
    fn the_first_phase_zooms_out_until_the_task_is_on_the_screen() {
        // the view is close up on the origin and the task is far to the right and a bit down
        let start = centred(pos2(0.0, 0.0), 1.0, SIZE);
        let task = card(pos2(4880.0, 300.0));
        let [out, _] = targets(start, task, task, SIZE, 1.0);
        // no pan: the middle of the view is where it was
        assert!((out.middle(SIZE) - pos2(0.0, 0.0)).length() < 1e-2);
        // the far side of the card, 5000 from the middle, comes to the free room at the side
        assert!((out.zoom - 0.1).abs() < 1e-4);
        assert!((drawn(out, task.right_bottom()).x - (SIZE.x - MARGIN / 2.0)).abs() < 1e-2);
        assert!(drawn(out, task.right_bottom()).y < SIZE.y - MARGIN / 2.0);
        // the height decides for a task that is below
        let below = card(pos2(0.0, 2952.0));
        let [out, _] = targets(start, below, below, SIZE, 1.0);
        assert!((out.zoom - 0.1).abs() < 1e-4);
        // a task further than any zoom reaches: the view goes out as far as it may
        let nowhere = card(pos2(9.0e6, 0.0));
        assert_eq!(
            targets(start, nowhere, nowhere, SIZE, 1.0)[0].zoom,
            MIN_ZOOM
        );
    }

    #[test]
    fn a_task_on_the_screen_leaves_the_first_phase_nothing_to_do() {
        // off the middle, and all of it inside the free room: the view stays as it is
        let start = centred(pos2(100.0, 50.0), 0.5, SIZE);
        let task = card(pos2(700.0, -300.0));
        assert_eq!(targets(start, task, task, SIZE, 1.0)[0], start);
        // a card that the side of the screen cuts is not on it: the view goes out a little
        let cut = card(pos2(1100.0, 50.0));
        let [out, _] = targets(start, cut, cut, SIZE, 1.0);
        assert!(out.zoom < 0.5 && out.zoom > 0.4);
    }

    #[test]
    fn the_second_phase_fits_the_task_and_its_cones() {
        let start = centred(pos2(0.0, 0.0), 1.0, SIZE);
        let task = card(pos2(4880.0, 300.0));
        // the cones are all to the left of the task
        let close = Rect::from_min_max(pos2(3000.0, 200.0), pos2(5000.0, 400.0));
        let [_, cones] = targets(start, task, close, SIZE, 1.0);
        // the cones take the room of the screen: their middle is its middle, not the task
        assert_eq!(cones, fit(close, SIZE, 1.0));
        assert!((cones.middle(SIZE) - close.center()).length() < 1e-2);
        assert!((cones.zoom - 0.5).abs() < 1e-4);
        assert!((drawn(cones, close.left_top()).x - MARGIN / 2.0).abs() < 1e-2);
        assert!((drawn(cones, close.right_bottom()).x - (SIZE.x - MARGIN / 2.0)).abs() < 1e-2);
    }

    #[test]
    fn the_second_phase_zooms_out_for_wide_cones_and_never_in_beyond_the_cap() {
        // the task is on the screen, close up, and its cones are far wider than the screen
        let start = centred(pos2(0.0, 0.0), 1.0, SIZE);
        let task = card(pos2(0.0, 0.0));
        let wide = Rect::from_min_max(pos2(-16000.0, -100.0), pos2(4000.0, 100.0));
        let [out, cones] = targets(start, task, wide, SIZE, 1.0);
        assert_eq!(out, start);
        assert!((cones.zoom - 0.05).abs() < 1e-4);
        // a task with no cones: the zoom stops at the real size of a card
        let far = centred(pos2(0.0, 0.0), 0.1, SIZE);
        assert_eq!(
            targets(far, task, task, SIZE, 1.0)[1],
            centred(pos2(0.0, 0.0), 1.0, SIZE)
        );
    }

    #[test]
    fn a_flight_keeps_the_frame_it_started_on() {
        let view = centred(pos2(900.0, 900.0), 1.0, SIZE);
        let later = centred(pos2(0.0, 0.0), 0.1, SIZE);
        let mut flight = Flight::new(10.0);
        assert_eq!(flight.start(view), view);
        assert_eq!(flight.start(later), view);
    }

    #[test]
    fn a_flight_goes_through_the_two_phases_one_after_another() {
        let view = centred(pos2(900.0, 900.0), 1.0, SIZE);
        let out = centred(pos2(900.0, 900.0), 0.1, SIZE);
        let cones = centred(pos2(450.0, 30.0), 0.8, SIZE);
        let targets = [out, cones];
        let mut flight = Flight::new(10.0);
        // the first step is the view the page has
        let (at, done) = flight.step(10.0, view, targets, SIZE);
        assert!(!done && close(at, view));
        let (mid, done) = flight.step(10.25, view, targets, SIZE);
        assert!(!done && close(mid, blend(view, out, 0.5, SIZE)));
        assert!(
            (mid.middle(SIZE) - pos2(900.0, 900.0)).length() < 1e-2,
            "the zoom out keeps the middle"
        );
        // the second phase starts where the first ended, whatever the view is said to be
        let (at, done) = flight.step(10.5, cones, targets, SIZE);
        assert!(!done && close(at, out));
        let (mid, done) = flight.step(10.75, view, targets, SIZE);
        assert!(!done && close(mid, blend(out, cones, 0.5, SIZE)));
        assert_eq!(flight.step(11.0, view, targets, SIZE), (cones, true));
    }

    #[test]
    fn a_phase_with_nothing_to_move_takes_no_time() {
        // the task is on the screen already: the fit starts at once
        let out = centred(pos2(0.0, 0.0), 0.1, SIZE);
        let cones = centred(pos2(40.0, 0.0), 0.8, SIZE);
        let mut flight = Flight::new(3.0);
        let (at, done) = flight.step(3.25, out, [out, cones], SIZE);
        assert!(!done && close(at, blend(out, cones, 0.5, SIZE)));
        assert_eq!(flight.step(3.5, out, [out, cones], SIZE), (cones, true));
        // nothing to do at all: over in its first step
        let mut flight = Flight::new(3.0);
        assert_eq!(flight.step(3.0, cones, [cones, cones], SIZE), (cones, true));
    }

    #[test]
    fn a_late_frame_lands_in_the_phase_of_its_time() {
        let view = centred(pos2(900.0, 900.0), 1.0, SIZE);
        let out = centred(pos2(900.0, 900.0), 0.1, SIZE);
        let cones = centred(pos2(450.0, 30.0), 0.8, SIZE);
        // the page slept through the first phase and half of the second
        let mut flight = Flight::new(0.0);
        let (at, done) = flight.step(0.75, view, [out, cones], SIZE);
        assert!(!done && close(at, blend(out, cones, 0.5, SIZE)));
        // and through all of it
        let mut flight = Flight::new(0.0);
        assert_eq!(flight.step(60.0, view, [out, cones], SIZE), (cones, true));
    }
}
