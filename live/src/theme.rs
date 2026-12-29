//! The two themes of the page. egui holds which one is on and the look of its widgets in each; the
//! colours egui has no place for are here. Every colour of the page is here, by what it is for; the rest of the
//! page asks `colors()` and never names a colour. The test holds both themes to the contrast of
//! WCAG AA: 4.5 for a text on what is under it, 3 for a border and a line.
//!
//! A colour that names something (a state, a tag, a project) is a text on the panel in one place
//! and the fill of a chip in another. So it is far from the panel in both themes, and `ink`, the
//! text on such a fill, is on the side of the panel: near black in the dark theme, white in the
//! light one.

use crate::areas;
use eframe::egui::{self, ecolor::Hsva, Color32, Theme};
use std::cell::Cell;

/// The theme of a page with no stored choice.
pub const DEFAULT: Theme = Theme::Dark;

pub const ALL: [Theme; 2] = [Theme::Dark, Theme::Light];

/// The name of a theme, also in the stored layout.
pub fn name(of: Theme) -> &'static str {
    egui::ThemePreference::from(of).name()
}

pub fn by_name(text: &str) -> Option<Theme> {
    ALL.into_iter().find(|t| name(*t) == text)
}

pub fn other(than: Theme) -> Theme {
    match than {
        Theme::Dark => Theme::Light,
        Theme::Light => Theme::Dark,
    }
}

fn colors_of(theme: Theme) -> &'static Colors {
    match theme {
        Theme::Dark => &DARK,
        Theme::Light => &LIGHT,
    }
}

/// The colours of a theme.
#[derive(Debug)]
pub struct Colors {
    /// Under the bars and the graph.
    pub panel: Color32,
    /// A card, and one that is hovered or selected.
    pub paper: Color32,
    pub paper_hot: Color32,
    /// Under the text of a text box and of the search.
    pub input: Color32,
    pub text: Color32,
    pub muted: Color32,
    /// The text on a fill of any colour below.
    pub ink: Color32,
    pub grey: Color32,
    pub green: Color32,
    pub blue: Color32,
    pub orange: Color32,
    pub lime: Color32,
    pub red: Color32,
    pub violet: Color32,
    pub teal: Color32,
    pub sky: Color32,
    /// A saved plan: ready, and nobody works it.
    pub pink: Color32,
    /// The work that runs: far from the gold of the focus, which is a border of the same card.
    pub magenta: Color32,
    /// A question: as neutral as the text.
    pub question: Color32,
    pub rip: Color32,
    /// The border of the focused card; no state and no mode has it.
    pub gold: Color32,
    /// The border of a selected card.
    pub selected: Color32,
    pub wire: Color32,
    /// What a lifted card casts on the ground.
    pub shadow: Color32,
    pub logo: Color32,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

static DARK: Colors = Colors {
    panel: rgb(27, 27, 27),
    paper: rgb(38, 43, 51),
    paper_hot: rgb(52, 59, 70),
    input: rgb(34, 36, 40),
    text: rgb(232, 235, 240),
    muted: rgb(160, 168, 180),
    ink: rgb(20, 22, 26),
    grey: rgb(190, 190, 200),
    green: rgb(94, 190, 120),
    blue: rgb(96, 165, 250),
    orange: rgb(251, 146, 60),
    lime: rgb(163, 230, 53),
    red: rgb(248, 113, 113),
    violet: rgb(167, 139, 250),
    teal: rgb(45, 212, 191),
    sky: rgb(125, 211, 252),
    pink: rgb(249, 168, 212),
    magenta: rgb(232, 70, 239),
    question: rgb(232, 235, 240),
    rip: rgb(140, 140, 140),
    gold: rgb(250, 204, 21),
    selected: rgb(255, 255, 255),
    wire: rgb(176, 184, 196),
    shadow: Color32::from_black_alpha(130),
    // the yellow of the gruber-darker theme
    logo: rgb(0xff, 0xdd, 0x33),
};

static LIGHT: Colors = Colors {
    panel: rgb(246, 247, 249),
    paper: rgb(255, 255, 255),
    paper_hot: rgb(232, 238, 248),
    input: rgb(255, 255, 255),
    text: rgb(24, 28, 36),
    muted: rgb(88, 96, 110),
    ink: rgb(255, 255, 255),
    grey: rgb(82, 86, 98),
    green: rgb(18, 118, 56),
    blue: rgb(32, 92, 220),
    orange: rgb(176, 72, 8),
    lime: rgb(74, 114, 12),
    red: rgb(200, 32, 32),
    violet: rgb(112, 60, 220),
    teal: rgb(12, 114, 106),
    sky: rgb(4, 106, 160),
    pink: rgb(178, 30, 96),
    magenta: rgb(170, 24, 180),
    question: rgb(56, 64, 80),
    rip: rgb(106, 106, 106),
    gold: rgb(190, 130, 0),
    selected: rgb(16, 20, 28),
    wire: rgb(104, 114, 130),
    shadow: Color32::from_black_alpha(60),
    logo: rgb(176, 128, 0),
};

thread_local! {
    /// A copy of the theme of the egui context, for the code that has no context at hand (the
    /// colour of a state, of a tag). Only `follow` writes it.
    static NOW: Cell<Theme> = const { Cell::new(DEFAULT) };
}

/// The colours of the theme of the page now.
pub fn colors() -> &'static Colors {
    colors_of(NOW.get())
}

/// Gives egui the look of its widgets in both themes; once, at the start.
pub fn register(ctx: &egui::Context) {
    for theme in ALL {
        ctx.set_visuals_of(theme, visuals(theme));
    }
    ctx.set_theme(DEFAULT);
}

/// Makes `to` the theme of egui and of `colors`; at the start of every frame.
pub fn follow(ui: &mut egui::Ui, to: Theme) {
    if ui.ctx().theme() != to {
        ui.ctx().set_theme(to);
        // the ui of this frame was made with the style of the theme before
        let style = ui.ctx().global_style();
        ui.set_style(style);
    }
    NOW.set(to);
}

fn visuals(of: Theme) -> egui::Visuals {
    let mut v = of.default_visuals();
    let c = colors_of(of);
    v.panel_fill = c.panel;
    v.weak_text_color = Some(c.muted);
    if of == Theme::Light {
        v.widgets.noninteractive.fg_stroke.color = c.text;
        v.hyperlink_color = c.blue;
    }
    v
}

/// The luminance of WCAG, 0 to 1.
fn luminance(c: Color32) -> f32 {
    let c = egui::Rgba::from(c);
    0.2126 * c.r() + 0.7152 * c.g() + 0.0722 * c.b()
}

/// The contrast of WCAG between two opaque colours, 1 to 21.
fn contrast(a: Color32, b: Color32) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// The least contrast of a text; a little over the 4.5 of WCAG AA, for the rounding.
const TEXT: f32 = 4.6;

/// The colour of a name: its hue is kept, and it is moved away from what is under it until it can
/// be read there, and `ink` on it. In the dark theme it gets paler, in the light one darker.
fn named(name_hue: f32, (saturation, value): (f32, f32), theme: Theme) -> Color32 {
    const STEPS: usize = 50;
    let c = colors_of(theme);
    let at = |k: usize| -> Color32 {
        let far = k as f32 / STEPS as f32;
        match theme {
            Theme::Dark => Hsva::new(
                name_hue,
                saturation * (1.0 - far),
                value + (1.0 - value) * far,
                1.0,
            ),
            // a dark colour needs more saturation than a pale one to show its hue
            Theme::Light => Hsva::new(
                name_hue,
                (saturation + 0.25).min(1.0),
                value * (1.0 - far),
                1.0,
            ),
        }
        .into()
    };
    let reads = |x: &Color32| {
        [c.panel, c.paper, c.paper_hot, c.ink]
            .iter()
            .all(|under| contrast(*x, *under) >= TEXT)
    };
    (0..STEPS).map(at).find(reads).unwrap_or_else(|| at(STEPS))
}

/// The colour of a tag, from its name; the same in the chips and in the areas.
pub fn tag(name: &str) -> Color32 {
    named(areas::hue(name), TAG, NOW.get())
}

/// The colour of a project, from its name: the hues of the tags, paler, so that the two kinds of
/// area are told apart.
pub fn project(name: &str) -> Color32 {
    named(areas::hue(name), PROJECT, NOW.get())
}

/// The saturation and the value a tag and a project start from.
const TAG: (f32, f32) = (0.55, 0.85);
const PROJECT: (f32, f32) = (0.35, 0.9);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_colour_can_be_read_in_both_themes() {
        let mut bad = Vec::new();
        for theme in ALL {
            let c = colors_of(theme);
            let v = visuals(theme);
            let mut check = |what: &str, a: Color32, b: Color32, least: f32| {
                let has = contrast(a, b);
                if has < least {
                    bad.push(format!("{} {what}: {has:.2} < {least}", name(theme)));
                }
            };
            for (what, x) in [
                ("green", c.green),
                ("blue", c.blue),
                ("orange", c.orange),
                ("lime", c.lime),
                ("red", c.red),
                ("violet", c.violet),
                ("teal", c.teal),
                ("sky", c.sky),
                ("pink", c.pink),
                ("magenta", c.magenta),
                ("question", c.question),
                ("rip", c.rip),
                ("grey", c.grey),
            ] {
                // the text of a link, of a state, of a chip that is off
                check(what, x, c.panel, 4.5);
                // a chip that is on
                check(&format!("ink on {what}"), c.ink, x, 4.5);
                // the bar and the border of a card
                check(&format!("{what} on a card"), x, c.paper, 3.0);
            }
            for (what, under) in [
                ("panel", c.panel),
                ("card", c.paper),
                ("hot card", c.paper_hot),
                ("input", c.input),
            ] {
                check(&format!("text on {what}"), c.text, under, 7.0);
                check(&format!("muted on {what}"), c.muted, under, 4.5);
            }
            check("ink on muted", c.ink, c.muted, 4.5);
            for (what, line) in [
                ("wire", c.wire),
                ("gold", c.gold),
                ("selected", c.selected),
                ("logo", c.logo),
            ] {
                check(what, line, c.panel, 3.0);
                check(what, line, c.paper, 3.0);
            }
            // the widgets of egui
            check("widget text", v.text_color(), c.panel, 4.5);
            let b = v.widgets.inactive;
            check("button", b.fg_stroke.color, b.weak_bg_fill, 4.5);
            for hue in 0..360 {
                for (what, from) in [("tag", TAG), ("project", PROJECT)] {
                    let x = named(hue as f32 / 360.0, from, theme);
                    let what = format!("{what} of hue {hue}");
                    check(&what, x, c.panel, 4.5);
                    check(&what, x, c.paper, 4.5);
                    check(&format!("ink on {what}"), c.ink, x, 4.5);
                }
            }
        }
        assert!(bad.is_empty(), "{} of them: {bad:#?}", bad.len());
    }

    #[test]
    fn a_name_keeps_its_hue_in_both_themes() {
        for theme in ALL {
            for hue in (0..360).step_by(30) {
                let want = hue as f32 / 360.0;
                let has = Hsva::from(named(want, TAG, theme));
                let d = (has.h - want).abs();
                assert!(d.min(1.0 - d) < 0.02, "{theme:?} {hue}: {has:?}");
                assert!(has.s > 0.1, "{theme:?} {hue} is grey: {has:?}");
            }
        }
    }
}
