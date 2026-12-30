//! What the page remembers of its folds and its scroll positions: by a key that has the session or the
//! task in it, so each of them has its own. It is in the memory of the page only: a reload forgets it, and
//! what was not on the screen for `KEEP` seconds is dropped.

use eframe::egui::{self, scroll_area::ScrollAreaOutput, WidgetText};
use std::collections::HashMap;

/// How long a fold or a position that nobody sees is kept: a day.
const KEEP: f64 = 24.0 * 3600.0;

#[derive(Clone, Default)]
struct Memory {
    /// Whether it is open, and when it was drawn last (the time of the page).
    folds: HashMap<String, (bool, f64)>,
    scrolls: HashMap<String, Place>,
}

#[derive(Clone, Copy, Default)]
struct Place {
    /// None at the end of an area that stays there.
    offset: Option<f32>,
    at: f64,
    /// The frame it was drawn in last: after a gap the position is set again.
    frame: u64,
}

fn with<T>(ctx: &egui::Context, f: impl FnOnce(&mut Memory) -> T) -> T {
    let id = egui::Id::unique("the folds and the scroll positions");
    ctx.data_mut(|d| f(d.get_temp_mut_or_default::<Memory>(id)))
}

impl Memory {
    /// Drops what was not on the screen for a day.
    fn clean(&mut self, now: f64) {
        self.folds.retain(|_, f| now - f.1 < KEEP);
        self.scrolls.retain(|_, p| now - p.at < KEEP);
    }
}

/// A block that folds under its title, `open` until a click says otherwise.
pub fn fold(
    ui: &mut egui::Ui,
    key: &str,
    title: impl Into<WidgetText>,
    open: bool,
    body: impl FnOnce(&mut egui::Ui),
) {
    folds(ui, key, title, open, true, body);
}

/// `fold`, with the body as wide as the title.
pub fn fold_wide(
    ui: &mut egui::Ui,
    key: &str,
    title: impl Into<WidgetText>,
    open: bool,
    body: impl FnOnce(&mut egui::Ui),
) {
    folds(ui, key, title, open, false, body);
}

fn folds(
    ui: &mut egui::Ui,
    key: &str,
    title: impl Into<WidgetText>,
    open: bool,
    indent: bool,
    body: impl FnOnce(&mut egui::Ui),
) {
    let (ctx, now) = (ui.ctx().clone(), ui.input(|i| i.time));
    let open = with(&ctx, |m| {
        if !m.folds.contains_key(key) {
            m.clean(now);
        }
        let of = m.folds.entry(key.into()).or_insert((open, now));
        of.1 = now;
        of.0
    });
    let header = egui::CollapsingHeader::new(title)
        .id_salt(key)
        .open(Some(open));
    let clicked = match indent {
        true => header.show(ui, body).header_response.clicked(),
        false => header.show_unindented(ui, body).header_response.clicked(),
    };
    if clicked {
        with(&ctx, |m| m.folds.insert(key.into(), (!open, now)));
    }
}

/// Shows the vertical `area` where it was when `key` was on the screen last.
pub fn scroll<R>(
    ui: &mut egui::Ui,
    key: &str,
    area: egui::ScrollArea,
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    scrolls(ui, key, area, false, body)
}

/// `scroll` for an area that grows at its end, and stays there until the owner scrolls up.
pub fn scroll_end<R>(
    ui: &mut egui::Ui,
    key: &str,
    area: egui::ScrollArea,
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    scrolls(ui, key, area.stick_to_bottom(true), true, body)
}

fn scrolls<R>(
    ui: &mut egui::Ui,
    key: &str,
    area: egui::ScrollArea,
    sticks: bool,
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let (ctx, now) = (ui.ctx().clone(), ui.input(|i| i.time));
    let frame = ctx.cumulative_frame_nr();
    let was = with(&ctx, |m| {
        if !m.scrolls.contains_key(key) {
            m.clean(now);
        }
        m.scrolls.get(key).copied()
    });
    let mut area = area.id_salt(key);
    let back = was.filter(|w| w.frame + 1 < frame);
    if let Some(offset) = back.and_then(|w| w.offset) {
        area = area.vertical_scroll_offset(offset);
    }
    let ScrollAreaOutput {
        inner,
        state,
        content_size,
        inner_rect,
        ..
    } = area.show(ui, body);
    let end = (content_size.y - inner_rect.height()).max(0.0);
    let offset = state.clamped_offset().y;
    let at_end = sticks && offset >= end - 1.0;
    let place = Place {
        offset: (!at_end).then_some(offset),
        at: now,
        frame,
    };
    with(&ctx, |m| m.scrolls.insert(key.into(), place));
    inner
}

/// Opens or folds the block of the key.
#[cfg(test)]
pub fn set(ctx: &egui::Context, key: &str, open: bool) {
    with(ctx, |m| m.folds.insert(key.into(), (open, 0.0)));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws an area of 100 rows under the key at the time `at`, scrolled by `by`; returns its first
    /// row on the screen.
    fn first(ctx: &egui::Context, key: &str, at: f64, by: f32) -> usize {
        let size = egui::vec2(200.0, 200.0);
        let pos = egui::pos2(20.0, 50.0);
        let mut events = vec![egui::Event::PointerMoved(pos)];
        if by != 0.0 {
            events.push(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, by),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: Default::default(),
            });
        }
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            time: Some(at),
            events,
            ..Default::default()
        };
        let mut seen = usize::MAX;
        let mut out = ctx.run_ui(input, |ui| {
            scroll(ui, key, egui::ScrollArea::vertical(), |ui| {
                for i in 0..100 {
                    let r = ui.label(format!("row {i}"));
                    if r.rect.top() >= -1.0 && ui.is_rect_visible(r.rect) {
                        seen = seen.min(i);
                    }
                }
            });
        });
        out.textures_delta.clear();
        seen
    }

    #[test]
    fn every_key_keeps_its_own_place_for_a_day() {
        let ctx = egui::Context::default();
        let mut at = 0.0;
        let mut many = |key: &str, by: f32, from: f64| {
            at += from;
            let mut row = first(&ctx, key, at, by);
            for _ in 0..60 {
                at += 0.02;
                row = first(&ctx, key, at, 0.0);
            }
            row
        };
        assert_eq!(many("a", 0.0, 0.0), 0);
        let there = many("a", -400.0, 0.1);
        assert!(there > 5, "{there}");
        // another one starts at its top, and the first is where it was
        assert_eq!(many("b", 0.0, 0.1), 0);
        assert_eq!(many("a", 0.0, 0.1), there);
        // after a day it is forgotten
        assert_eq!(many("b", 0.0, 0.1), 0);
        many("c", 0.0, KEEP + 1.0);
        with(&ctx, |m| {
            assert!(!m.scrolls.contains_key("a") && m.scrolls.contains_key("c"))
        });
    }
}
