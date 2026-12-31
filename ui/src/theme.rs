//! The two themes of the page. egui holds which one is on and the look of its widgets in each; the
//! colours egui has no place for are here. Every colour of the page is here, by what it is for; the rest of the
//! page asks `colors()` and never names a colour. The test holds both themes to the contrast of
//! WCAG AA: 4.5 for a text on what is under it, 3 for a border and a line.
//!
//! A colour that names something (a state, a tag, a project) is a text on the panel in one place
//! and the fill of a chip in another. So it is far from the panel in both themes, and `ink`, the
//! text on such a fill, is on the side of the panel: near black in the dark theme, white in the
//! light one.
//!
//! The bars are quiet: while one is drawn (`quiet`) the same names give neutral colours in three
//! strengths, and only the mark of tf, a link, a danger and a failure keep a hue. So what is added to
//! a bar is quiet by itself.

use crate::areas;
use eframe::egui::{self, ecolor::Hsva, Color32, FontFamily, RichText, Theme};
use std::{cell::Cell, sync::Arc};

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

/// The colours of a theme in the bars.
fn quiet_of(theme: Theme) -> &'static Colors {
    match theme {
        Theme::Dark => &QUIET_DARK,
        Theme::Light => &QUIET_LIGHT,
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
    /// What may do harm or went wrong, and what is worse: they keep their hue in the bars.
    pub warn: Color32,
    pub fail: Color32,
    /// A link, and one to a task that is closed or waits in the backlog.
    pub link: Color32,
    pub link_faded: Color32,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

const DARK: Colors = Colors {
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
    warn: rgb(251, 146, 60),
    fail: rgb(248, 113, 113),
    // the one of egui
    link: rgb(90, 170, 255),
    link_faded: rgb(140, 170, 205),
};

const LIGHT: Colors = Colors {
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
    warn: rgb(176, 72, 8),
    fail: rgb(200, 32, 32),
    link: rgb(32, 92, 220),
    link_faded: rgb(76, 96, 140),
};

/// The colours `of` with no hue: what is active as the text, what is beside it grey, the rest muted.
const fn quieted(of: Colors) -> Colors {
    Colors {
        green: of.text,
        blue: of.text,
        magenta: of.text,
        gold: of.text,
        red: of.text,
        question: of.text,
        orange: of.grey,
        pink: of.grey,
        sky: of.grey,
        lime: of.grey,
        teal: of.muted,
        violet: of.muted,
        rip: of.muted,
        ..of
    }
}

const QUIET_DARK: Colors = quieted(DARK);

const QUIET_LIGHT: Colors = Colors {
    // the fill of what is active is seen on the panel, which a hovered card has no need of
    paper_hot: rgb(225, 229, 237),
    ..quieted(LIGHT)
};

thread_local! {
    /// A copy of the theme of the egui context, for the code that has no context at hand (the
    /// colour of a state, of a tag). Only `follow` writes it.
    static NOW: Cell<Theme> = const { Cell::new(DEFAULT) };
    /// Whether a bar is drawn now. Only `quiet` writes it.
    static QUIET: Cell<bool> = const { Cell::new(false) };
}

/// The colours of the theme of the page now, the quiet ones while a bar is drawn.
pub fn colors() -> &'static Colors {
    match is_quiet() {
        true => quiet_of(NOW.get()),
        false => colors_of(NOW.get()),
    }
}

pub fn is_quiet() -> bool {
    QUIET.get()
}

/// The switch of the quiet colours, which goes back when this is dropped.
struct Back(bool);

impl Drop for Back {
    fn drop(&mut self) {
        QUIET.set(self.0);
    }
}

/// Runs `content` in the full colours, also inside of a bar: a card of the graph that is shown there.
pub fn full<R>(content: impl FnOnce() -> R) -> R {
    let _back = Back(QUIET.replace(false));
    content()
}

/// Draws `content` in the quiet colours, the widgets of egui on this `ui` too.
pub fn quiet<R>(ui: &mut egui::Ui, content: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let _back = Back(QUIET.replace(true));
    let c = colors();
    let v = ui.visuals_mut();
    v.selection.bg_fill = c.paper_hot;
    v.selection.stroke.color = c.text;
    content(ui)
}

/// One of several names, of which `on` is the one that is picked: it has the colours of the text the other way round,
/// so it is seen on every ground, also on the card of the session in focus. egui's own fill of what is selected is
/// left alone, for a marked text has it too.
pub fn choice(ui: &mut egui::Ui, on: bool, text: impl Into<RichText>) -> egui::Response {
    let c = colors();
    let text = text.into();
    ui.add(match on {
        true => egui::Button::selectable(true, text.color(c.ink)).fill(c.text),
        false => egui::Button::selectable(false, text),
    })
}

/// The fill of a chip of the colour `color`, and the text on it.
pub fn chip_look(color: Color32) -> (Color32, Color32) {
    let c = colors();
    match is_quiet() {
        true => (c.paper_hot, c.text),
        false => (color, c.ink),
    }
}

/// The name of the font with more weight, and of its family.
const MEDIUM: &str = "Ubuntu-Medium";

/// The fonts of egui, which has no weight but a light one, and Ubuntu Medium.
fn fonts() -> egui::FontDefinitions {
    let mut all = egui::FontDefinitions::default();
    let font = egui::FontData::from_static(include_bytes!("../assets/Ubuntu-Medium.ttf"));
    all.font_data.insert(MEDIUM.into(), Arc::new(font));
    // the symbols it does not have come from the others
    let others = all.families.get(&FontFamily::Proportional);
    let mut names = vec![MEDIUM.to_string()];
    names.extend(others.into_iter().flatten().cloned());
    all.families.insert(FontFamily::Name(MEDIUM.into()), names);
    all
}

/// The family with more weight; the plain one in a context that has no such font (a test), for
/// egui panics on a family it does not know.
fn medium(ctx: &egui::Context) -> FontFamily {
    let family = FontFamily::Name(MEDIUM.into());
    match ctx.fonts(|f| f.definitions().families.contains_key(&family)) {
        true => family,
        false => FontFamily::Proportional,
    }
}

/// `text` with more weight and the strong colour: a heading, or what is active.
pub fn heavy(ui: &egui::Ui, text: impl Into<RichText>) -> RichText {
    text.into().strong().family(medium(ui.ctx()))
}

/// Gives egui the look of its widgets in both themes; once, at the start.
pub fn register(ctx: &egui::Context) {
    for theme in ALL {
        ctx.set_visuals_of(theme, visuals(theme));
    }
    ctx.set_fonts(fonts());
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
    v.hyperlink_color = c.link;
    if of == Theme::Light {
        v.widgets.noninteractive.fg_stroke.color = c.text;
    }
    // egui gives a button a border on the hover only, and one with a border of its own (a chip) then moves by a pixel
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, Color32::TRANSPARENT);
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
    if is_quiet() {
        return colors().grey;
    }
    named(areas::hue(name), TAG, NOW.get())
}

/// The colour of a project, from its name: the hues of the tags, paler, so that the two kinds of
/// area are told apart.
pub fn project(name: &str) -> Color32 {
    if is_quiet() {
        return colors().grey;
    }
    named(areas::hue(name), PROJECT, NOW.get())
}

/// The saturation and the value a tag and a project start from.
const TAG: (f32, f32) = (0.55, 0.85);
const PROJECT: (f32, f32) = (0.35, 0.9);

/// How far a colour is from grey, and how far one may be and still count as neutral.
#[cfg(test)]
pub fn hue_of(c: Color32) -> u8 {
    let [r, g, b, _] = c.to_array();
    r.max(g).max(b) - r.min(g).min(b)
}

#[cfg(test)]
pub const QUIET_HUE: u8 = 26;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_colour_can_be_read_in_both_themes() {
        let mut bad = Vec::new();
        let looks = [("", colors_of as fn(Theme) -> _), ("quiet ", quiet_of)];
        for (theme, (look, of)) in ALL.into_iter().flat_map(|t| looks.map(|l| (t, l))) {
            let c: &Colors = of(theme);
            let v = visuals(theme);
            let mut check = |what: &str, a: Color32, b: Color32, least: f32| {
                let has = contrast(a, b);
                if has < least {
                    bad.push(format!("{look}{} {what}: {has:.2} < {least}", name(theme)));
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
                ("warn", c.warn),
                ("fail", c.fail),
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
            // a choice that is picked, and its fill on what is under it
            for (what, c) in [("a choice", c), ("a quiet choice", quiet_of(theme))] {
                check(what, c.ink, c.text, 7.0);
                for under in [c.panel, c.paper, c.paper_hot] {
                    check(&format!("the fill of {what}"), c.text, under, 7.0);
                }
            }
            // on the panel and on the card of the session in focus
            for (what, x) in [("link", c.link), ("faded link", c.link_faded)] {
                check(what, x, c.panel, 4.5);
                check(&format!("{what} on a hot card"), x, c.paper_hot, 4.5);
            }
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
    fn a_quiet_palette_has_a_hue_only_for_the_mark_a_link_and_a_danger() {
        for theme in ALL {
            // a new field is no pattern here: it has to be put on one side or the other
            let Colors {
                panel,
                paper,
                paper_hot,
                input,
                text,
                muted,
                ink,
                grey,
                green,
                blue,
                orange,
                lime,
                red,
                violet,
                teal,
                sky,
                pink,
                magenta,
                question,
                rip,
                gold,
                selected,
                wire,
                shadow,
                logo,
                warn,
                fail,
                link,
                link_faded,
            } = *quiet_of(theme);
            let quiet = [
                panel, paper, paper_hot, input, text, muted, ink, grey, green, blue, orange, lime,
                red, violet, teal, sky, pink, magenta, question, rip, gold, selected, wire, shadow,
            ];
            for (i, c) in quiet.into_iter().enumerate() {
                assert!(hue_of(c) <= QUIET_HUE, "{theme:?} {i}: {c:?}");
            }
            for c in [logo, warn, fail, link, link_faded] {
                assert!(hue_of(c) > QUIET_HUE, "{theme:?}: {c:?}");
            }
        }
    }

    #[test]
    fn the_quiet_colours_end_with_the_bar() {
        let mut out = egui::Context::default().run_ui(Default::default(), |ui| {
            assert_eq!(colors().green, DARK.green);
            let in_the_bar = quiet(ui, |ui| {
                quiet(ui, |_| ());
                assert!(is_quiet(), "an inner one does not end the outer");
                assert_eq!(full(|| colors().green), DARK.green);
                assert!(is_quiet());
                (colors().green, tag("ui"), project("/tf"))
            });
            assert_eq!(in_the_bar, (DARK.text, DARK.grey, DARK.grey));
            assert!(!is_quiet());
            assert_eq!(colors().green, DARK.green);
            assert!(hue_of(tag("ui")) > QUIET_HUE);
        });
        out.textures_delta.clear();
    }

    #[test]
    fn the_medium_font_is_there_and_a_context_without_it_draws_the_plain_one() {
        let ctx = egui::Context::default();
        register(&ctx);
        for (ctx, want) in [
            (ctx, FontFamily::Name(MEDIUM.into())),
            (egui::Context::default(), FontFamily::Proportional),
        ] {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                assert_eq!(medium(ui.ctx()), want);
                ui.label(heavy(ui, "✔ done ▶"));
            });
            out.textures_delta.clear();
        }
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
