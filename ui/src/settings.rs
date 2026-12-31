//! The window `project settings`: how the sessions of one project work and end (`tf config`). The server reads
//! and writes the file; the window shows its path, sends only what was changed, and closes when it is written.
//! It has one size: what comes in, and why something was refused, has its place before it is there.

use crate::app::flat_text;
use crate::model::Input;
use crate::new_task::{keep_keys, quiet};
use crate::theme::{self, colors};
use eframe::egui::{self, Key, RichText};

/// How far the window is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Stage {
    #[default]
    Closed,
    /// It was asked for: it is drawn once the canvas is measured for the project.
    Asked,
    /// The server reads the settings.
    Reads,
    Open,
    /// The server writes them.
    Writes,
}

/// The home folder: its `.tf` has the shipped skills only, and no settings.
const HOME: &str = "~";
const WIDTH: f32 = 560.0;

/// A setting of a fixed choice: its key, its two values as the page says them, and what they do.
type Choice = (
    &'static str,
    [(&'static str, &'static str); 2],
    &'static str,
);

const CHOICES: [Choice; 4] = [
    (
        "branch",
        [
            ("session", "a new one for each session"),
            ("current", "the one checked out"),
        ],
        "where a session commits its work",
    ),
    (
        "push",
        [("offer", "offer"), ("never", "never")],
        "the push of the branch at the end of a session: you choose it there each time, or it is in no option",
    ),
    (
        "merge",
        [("offer", "offer"), ("never", "never")],
        "the merge into the default branch at the end of a session: you choose it there each time, or it is in no option. \
         Only a plan whose end merges may be queued: with `never` the project has no queue, unless its branch is the one checked out",
    ),
    (
        "deploy",
        [("offer", "offer"), ("never", "never")],
        "the deploy at the end of a session: you choose it there each time, or it is in no option",
    ),
];
const COMMANDS: &str = "deploy-commands";
const OWN: &str = "instructions";

/// The values, by the order of `CHOICES`.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Values {
    choices: [String; 4],
    commands: String,
    own: String,
}

impl Values {
    /// The settings of a JSON object of the server.
    pub(crate) fn of(v: &serde_json::Value) -> Values {
        let text = |key: &str| v[key].as_str().unwrap_or_default().to_string();
        Values {
            choices: CHOICES.map(|(key, ..)| text(key)),
            commands: text(COMMANDS),
            own: text(OWN),
        }
    }

    /// The rows of the settings, in the window whose inputs have ids of `window`.
    pub(crate) fn ui(&mut self, ui: &mut egui::Ui, window: &str) {
        for ((key, of, hint), now) in CHOICES.iter().zip(&mut self.choices) {
            ui.horizontal(|ui| {
                let size = egui::vec2(64.0, ui.spacing().interact_size.y);
                let left = egui::Layout::left_to_right(egui::Align::Center);
                ui.allocate_ui_with_layout(size, left, |ui| {
                    ui.set_min_width(size.x);
                    ui.label(*key).on_hover_text(*hint);
                });
                for (value, says) in of {
                    let b = theme::choice(ui, now == value, *says);
                    if b.on_hover_text(*hint).clicked() {
                        *now = value.to_string();
                    }
                }
            });
        }
        let hint = "empty: the agent looks in the project how it is deployed";
        let says = "deploy commands, in their order";
        text_ui(ui, (window, COMMANDS), says, hint, 4, &mut self.commands);
        let hint = "how a session of this project works and ends, in your words";
        text_ui(
            ui,
            (window, OWN),
            "own instructions",
            hint,
            6,
            &mut self.own,
        );
    }

    /// The settings that are not as in `was`, by their keys.
    pub(crate) fn changed(&self, was: &Values) -> serde_json::Map<String, serde_json::Value> {
        let of = |v: &Values| {
            let keys = CHOICES.iter().map(|(key, ..)| *key);
            let all = keys.zip(v.choices.clone());
            let texts = [(COMMANDS, v.commands.clone()), (OWN, v.own.clone())];
            all.chain(texts).collect::<Vec<_>>()
        };
        let both = of(self).into_iter().zip(of(was));
        both.filter(|(now, was)| now != was)
            .map(|((key, value), _)| (key.to_string(), value.into()))
            .collect()
    }
}

/// What the server is asked: the number of the request, the project, and the body of `POST /config`, empty to
/// read the settings.
pub type Request = (u64, String, String);

#[derive(Default)]
pub struct ProjectSettings {
    pub stage: Stage,
    pub root: String,
    /// The file, and whether it is there already.
    path: String,
    written: bool,
    was: Values,
    now: Values,
    /// Why the server did not read or write them.
    why: String,
    /// The number of the last request: an answer to an older one is dropped.
    round: u64,
    asks: Option<Request>,
}

/// A text of several lines under its name, with a room that does not grow: a long one scrolls. `id` is the
/// window and the name of the input.
pub(crate) fn text_ui(
    ui: &mut egui::Ui,
    id: (&str, &str),
    says: &str,
    hint: &str,
    rows: usize,
    of: &mut String,
) {
    ui.add_space(8.0);
    ui.label(quiet(says));
    let line = ui.text_style_height(&egui::TextStyle::Body);
    let height = rows as f32 * line + 16.0;
    let room = egui::vec2(ui.available_width(), height);
    ui.allocate_ui(room, |ui| {
        ui.set_min_size(room);
        let area = egui::ScrollArea::vertical()
            .id_salt(id)
            .max_height(height)
            .auto_shrink([false, false]);
        area.show(ui, |ui| flat_text(ui, of, hint, egui::Id::unique(id), rows));
    });
}

impl ProjectSettings {
    pub fn is_open(&self) -> bool {
        self.stage != Stage::Closed
    }

    /// Asks for the window; it stays as it is when it is there.
    pub fn ask(&mut self) {
        if self.stage == Stage::Closed {
            self.stage = Stage::Asked;
        }
    }

    /// Opens the window on the project `root`, or on the first of `roots` when that one has no settings.
    pub fn open(&mut self, root: String, roots: &[String]) {
        let has = |r: &&String| *r != HOME;
        let root = Some(root).filter(|r| has(&r) && !r.is_empty());
        let root = root.or_else(|| roots.iter().find(has).cloned());
        match root {
            Some(root) => self.read(root),
            None => {
                self.close();
                self.stage = Stage::Open;
                self.why = "no project is registered: `tf init` in one makes it known".into();
            }
        }
    }

    fn close(&mut self) {
        *self = ProjectSettings {
            round: self.round,
            ..ProjectSettings::default()
        };
    }

    fn read(&mut self, root: String) {
        self.close();
        self.round += 1;
        self.stage = Stage::Reads;
        self.asks = Some((self.round, root.clone(), String::new()));
        self.root = root;
    }

    /// The request the page has to send, once.
    pub fn take(&mut self) -> Option<Request> {
        self.asks.take()
    }

    /// The server answered the request `round`: the settings as they are now, or why not.
    pub fn answered(&mut self, round: u64, said: Result<String, String>) {
        if round != self.round || !matches!(self.stage, Stage::Reads | Stage::Writes) {
            return;
        }
        let read = said.and_then(|json| {
            serde_json::from_str::<serde_json::Value>(&json).map_err(|e| e.to_string())
        });
        match read {
            Err(why) => {
                self.why = why.trim().to_string();
                self.stage = Stage::Open;
            }
            Ok(_) if self.stage == Stage::Writes => self.close(),
            Ok(v) => {
                let text = |key: &str| v[key].as_str().unwrap_or_default().to_string();
                self.was = Values::of(&v);
                self.now = self.was.clone();
                (self.path, self.written) = (text("path"), v["written"] == true);
                self.stage = Stage::Open;
            }
        }
    }

    /// The settings were read: a file that is broken is not written over.
    fn known(&self) -> bool {
        !self.path.is_empty()
    }

    /// Draws the window while it is there; esc and `cancel` close it, and nothing is written then.
    pub fn ui(&mut self, ctx: &egui::Context, input: &Input) {
        if matches!(self.stage, Stage::Closed | Stage::Asked) {
            return;
        }
        let writes = self.stage == Stage::Writes;
        let esc = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
        let mut cancel = esc && !writes;
        let mut save = false;
        let mut other = None;
        let page = ctx.content_rect();
        let width = (page.width() - 48.0).clamp(200.0, WIDTH);
        let frame = egui::Frame::popup(&ctx.global_style()).inner_margin(14.0);
        let modal = egui::Modal::new(egui::Id::unique("settings")).frame(frame);
        modal.show(ctx, |ui| {
            ui.set_width(width);
            let line = ui.text_style_height(&egui::TextStyle::Body);
            let changed = self.now.changed(&self.was);
            ui.label(RichText::new("project settings").strong());
            ui.separator();
            // the head and the foot stand still: on a low page the middle scrolls
            let most = (page.height() - 200.0).max(80.0);
            let scroll = egui::ScrollArea::vertical().max_height(most);
            scroll.show(ui, |ui| {
                ui.add_enabled_ui(!writes && changed.is_empty(), |ui| {
                    let list = egui::ComboBox::from_id_salt("project")
                        .selected_text(&self.root)
                        .width(width * 0.5);
                    let list = list.show_ui(ui, |ui| {
                        for root in input.roots.iter().filter(|r| *r != HOME) {
                            if theme::choice(ui, *root == self.root, root).clicked() {
                                other = Some(root.clone());
                            }
                        }
                    });
                    let first = "save or cancel what is changed first";
                    list.response.on_disabled_hover_text(first);
                });
                let file = match (self.known(), self.written) {
                    (false, _) => " ".to_string(),
                    (_, true) => self.path.clone(),
                    (_, false) => format!("{} (made when you save)", self.path),
                };
                ui.add(egui::Label::new(quiet(&file)).truncate());
                let says =
                    "a custom skill of the project, which every agent reads: tf does not commit it";
                ui.add(egui::Label::new(quiet(says)).truncate());
                ui.add_space(8.0);
                ui.add_enabled_ui(self.stage == Stage::Open && self.known(), |ui| {
                    self.now.ui(ui, "settings");
                });
            });
            ui.add_space(4.0);
            // two lines for what was refused, there before it is
            let (why, color) = match self.stage {
                Stage::Reads => ("is read …", colors().muted),
                Stage::Writes => ("is written …", colors().muted),
                _ => (self.why.as_str(), colors().orange),
            };
            let size = egui::vec2(ui.available_width(), 2.0 * line + 4.0);
            let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            let mut part = ui.new_child(egui::UiBuilder::new().id_salt("why").max_rect(rect));
            let area = egui::ScrollArea::vertical()
                .id_salt("why")
                .max_height(size.y);
            area.show(&mut part, |ui| {
                ui.add(egui::Label::new(RichText::new(why).color(color)).wrap());
            });
            ui.horizontal(|ui| {
                let text = RichText::new("save").color(colors().ink).strong();
                let b = egui::Button::new(text).fill(colors().green);
                let may = self.stage == Stage::Open && !changed.is_empty();
                let b = ui.add_enabled(may, b);
                let b = b.on_hover_text("the sessions that start from now on follow it");
                save = b.on_disabled_hover_text("nothing is changed").clicked();
                let b = ui.add_enabled(!writes, egui::Button::new("cancel"));
                cancel |= b.on_hover_text("esc").clicked();
            });
        });
        keep_keys(ctx);
        if cancel {
            self.close();
        } else if save {
            let set = self.now.changed(&self.was);
            let body = serde_json::json!({"root": self.root, "set": set}).to_string();
            self.round += 1;
            self.asks = Some((self.round, self.root.clone(), body));
            (self.stage, self.why) = (Stage::Writes, String::new());
        } else if let Some(root) = other.filter(|r| *r != self.root) {
            self.read(root);
        } else {
            return;
        }
        ctx.request_repaint();
    }
}
