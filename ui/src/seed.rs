//! The window `seed a project`: a folder becomes a project of tf (`tf init`), set up as the owner chooses. The server
//! says which repositories and folders there are and what is in the one that is named, and writes; the window shows
//! what will be made, starts with defaults, and offers nothing the folder has already. It has one size.

use crate::app::flat_input;
use crate::new_task::{keep_keys, quiet};
use crate::settings::{text_ui, Values};
use crate::theme::{self, colors};
use eframe::egui::{self, Key, RichText};
use serde::Deserialize;

const WIDTH: f32 = 600.0;
/// The rows of the list of folders.
const ROWS: f32 = 6.0;
/// The name of the window in the ids of its inputs.
const WINDOW: &str = "seed";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Stage {
    #[default]
    Closed,
    Open,
    /// The server writes.
    Seeds,
    /// It is seeded, but the index was not made: `why` says so.
    Done,
}

/// What the server is asked: the number of the request, its url, and the body of a `POST`, empty for a `GET`.
pub type Request = (u64, String, String);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asks {
    Repos,
    Folders,
    Look,
    Seed,
}

/// What is in the folder that is named (`GET /seed`).
#[derive(Debug, Clone, Default, Deserialize)]
struct Place {
    root: String,
    exists: bool,
    git: bool,
    tf: bool,
    registered: bool,
    agents: bool,
    claude: bool,
    ignored: bool,
    agents_text: String,
    codegraph: bool,
    indexed: bool,
    install: String,
    set: serde_json::Value,
}

/// What the owner chooses.
#[derive(Debug, Clone, Default)]
struct Choice {
    git: bool,
    ignore: bool,
    agents: bool,
    agents_text: String,
    grow: bool,
    codegraph: bool,
    was: Values,
    set: Values,
}

impl Choice {
    /// The defaults for a folder.
    fn of(place: &Place) -> Choice {
        let set = Values::of(&place.set);
        Choice {
            agents: true,
            agents_text: place.agents_text.clone(),
            grow: true,
            was: set.clone(),
            set,
            ..Choice::default()
        }
    }

    /// The body of `POST /seed`: only what the folder can have.
    fn body(&self, place: &Place) -> String {
        let new = !place.tf;
        let git = new && !place.git && self.git;
        let agents = new && !place.claude && self.agents;
        let set = match new {
            true => self.set.changed(&self.was),
            false => serde_json::Map::new(),
        };
        serde_json::json!({
            "path": place.root,
            "git": git,
            "ignore": new && self.ignore && !place.ignored && (place.git || git),
            "codegraph": self.codegraph && place.codegraph && !place.indexed,
            "agents": agents.then_some(&self.agents_text),
            "grow": new && self.grow,
            "set": set,
        })
        .to_string()
    }
}

#[derive(Default)]
pub struct SeedProject {
    stage: Stage,
    /// It was just opened: its input takes the keyboard.
    opened: bool,
    typed: String,
    /// The repositories with no project; None while they are looked for.
    repos: Option<Vec<(String, String)>>,
    folders: Vec<(String, String)>,
    place: Option<Place>,
    choice: Choice,
    /// Why there is no place, or why the server did not seed.
    why: String,
    number: u64,
    /// The last request of each kind: an answer to an older one is dropped.
    waits: Vec<(u64, Asks)>,
    asks: Vec<Request>,
}

/// The path as a value of a query.
fn encoded(path: &str) -> String {
    let mut out = String::new();
    for b in path.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

impl SeedProject {
    pub fn is_open(&self) -> bool {
        self.stage != Stage::Closed
    }

    /// Opens the window and looks for the repositories; it stays as it is when it is there.
    pub fn open(&mut self) {
        if self.stage == Stage::Closed {
            self.close();
            (self.stage, self.opened) = (Stage::Open, true);
            self.request(Asks::Repos, "seed/repos".into(), String::new());
        }
    }

    fn close(&mut self) {
        *self = SeedProject {
            number: self.number,
            ..SeedProject::default()
        };
    }

    fn request(&mut self, kind: Asks, url: String, body: String) {
        self.number += 1;
        self.waits.retain(|w| w.1 != kind);
        self.waits.push((self.number, kind));
        self.asks.push((self.number, url, body));
    }

    /// The next request the page has to send, once.
    pub fn take(&mut self) -> Option<Request> {
        (!self.asks.is_empty()).then(|| self.asks.remove(0))
    }

    /// Another folder is named: what was known of the last one is gone.
    fn name(&mut self) {
        (self.place, self.why) = (None, String::new());
        self.waits.retain(|w| w.1 == Asks::Repos);
        let waits = &self.waits;
        self.asks.retain(|a| waits.iter().any(|w| w.0 == a.0));
        let path = encoded(self.typed.trim());
        if !path.is_empty() {
            self.request(
                Asks::Folders,
                format!("seed/folders?path={path}"),
                String::new(),
            );
            self.request(Asks::Look, format!("seed?path={path}"), String::new());
        } else {
            self.folders.clear();
        }
    }

    /// The server answered the request `number`. Returns the id of the task the new project starts with, for
    /// the view to go to.
    pub fn answered(&mut self, number: u64, said: Result<String, String>) -> Option<u64> {
        let at = self.waits.iter().position(|w| w.0 == number)?;
        let kind = self.waits.remove(at).1;
        let rows = |said: &Result<String, String>| {
            let json = said.as_deref().unwrap_or("[]");
            serde_json::from_str(json).unwrap_or_default()
        };
        match kind {
            Asks::Repos => self.repos = Some(rows(&said)),
            Asks::Folders => self.folders = rows(&said),
            Asks::Look => {
                let place = said.and_then(|json| {
                    serde_json::from_str::<Place>(&json).map_err(|e| e.to_string())
                });
                match place {
                    Ok(place) => {
                        self.choice = Choice::of(&place);
                        self.place = Some(place);
                    }
                    Err(why) => self.why = why.trim().to_string(),
                }
            }
            Asks::Seed => {
                let done = said.and_then(|json| {
                    serde_json::from_str::<serde_json::Value>(&json).map_err(|e| e.to_string())
                });
                match done {
                    Err(why) => {
                        self.stage = Stage::Open;
                        self.why = why.trim().to_string();
                    }
                    Ok(v) => {
                        match v["why"].as_str() {
                            Some(why) => {
                                self.stage = Stage::Done;
                                self.why =
                                    format!("the project is there, without the index: {why}");
                            }
                            None => self.close(),
                        }
                        return v["task"].as_u64();
                    }
                }
            }
        }
        None
    }

    /// The rows of the list: the repositories that were found and fit what is typed, then the other folders.
    fn rows(&self) -> Vec<(String, String)> {
        let typed = self.typed.trim().trim_start_matches("~/").to_lowercase();
        let found = self.repos.iter().flatten();
        let fits = found.filter(|r| r.0.to_lowercase().contains(&typed));
        let mut all: Vec<(String, String)> = fits.cloned().collect();
        let more = self.folders.iter().filter(|f| !all.contains(f));
        let more: Vec<(String, String)> = more.cloned().collect();
        all.extend(more);
        all
    }

    /// What the folder is, in a line, and whether something is to be done there.
    fn says(&self) -> (String, bool) {
        let Some(p) = &self.place else {
            let text = match (self.why.is_empty(), self.typed.trim().is_empty()) {
                (true, true) => "pick a repository, or type a folder below ~",
                (true, false) => "is looked at …",
                (false, _) => &self.why,
            };
            return (text.to_string(), false);
        };
        let index = self.choice.codegraph && p.codegraph && !p.indexed;
        let what = match (p.registered && p.tf, p.tf, p.exists, p.git) {
            (true, ..) if index => "is a project already: it gets the index",
            (true, ..) => "is a project already",
            (_, true, ..) => "has a .tf that this machine does not know: it is registered as it is",
            (_, _, false, _) => "is a new folder",
            (_, _, _, true) => "is a git repository",
            _ => "is a folder with no git repository",
        };
        (
            format!("{} {what}", p.root),
            !(p.registered && p.tf) || index,
        )
    }

    fn place_ui(&mut self, ui: &mut egui::Ui) {
        let rows = self.rows();
        let id = egui::Id::unique((WINDOW, "path"));
        let hint = "a folder below ~, as dev/app";
        let r = flat_input(ui, &mut self.typed, hint, id);
        if std::mem::take(&mut self.opened) {
            r.request_focus();
        }
        let mut named = r.changed();
        ui.add_space(4.0);
        let row = ui.spacing().interact_size.y + ui.spacing().item_spacing.y;
        let room = egui::vec2(ui.available_width(), ROWS * row);
        ui.allocate_ui(room, |ui| {
            ui.set_min_size(room);
            let area = egui::ScrollArea::vertical()
                .id_salt("folders")
                .max_height(room.y)
                .auto_shrink([false, false]);
            area.show(ui, |ui| {
                for (path, is) in &rows {
                    ui.horizontal(|ui| {
                        let here = self.place.as_ref().is_some_and(|p| p.root == *path);
                        if theme::choice(ui, here, path).clicked() {
                            self.typed = path.clone();
                            named = true;
                        }
                        ui.label(quiet(match is.as_str() {
                            "git" => "git repository",
                            "tf" => "has a .tf",
                            _ => "",
                        }));
                    });
                }
                if self.repos.is_none() {
                    ui.label(quiet("looks for the git repositories below ~ …"));
                } else if rows.is_empty() {
                    ui.label(quiet("no other folder fits"));
                }
            });
        });
        if named {
            self.name();
        }
    }

    fn choice_ui(&mut self, ui: &mut egui::Ui) {
        let none = Place::default();
        let known = self.place.is_some();
        let p = self.place.as_ref().unwrap_or(&none);
        let c = &mut self.choice;
        let new = known && !p.tf;
        // a box the folder has already is checked and locked
        let check = |ui: &mut egui::Ui, may: bool, there: bool, on: &mut bool, says: &str, hint| {
            let mut shown = there || (may && *on);
            let b = ui.add_enabled(may && !there, egui::Checkbox::new(&mut shown, says));
            if b.clicked() {
                *on = shown;
            }
            b.on_hover_text(hint).on_disabled_hover_text(hint);
        };
        let hint = "makes a git repository; with none there is no branch, commit, push or merge";
        check(ui, new, p.git, &mut c.git, "git repository", hint);
        let git = p.git || c.git;
        let hint = "off: the tasks are in the history of the project, for everybody who has it";
        let says = "add .tf to .gitignore";
        check(ui, new && git, p.ignored, &mut c.ignore, says, hint);
        let hint = "an agent reads the project and proposes its skills, its settings and a fuller AGENTS.md: \
             nothing starts before you play it";
        let says = "start with the draft `grow the seed`";
        check(ui, new, false, &mut c.grow, says, hint);
        let (says, hint) = match (p.claude, p.agents) {
            (true, _) => (
                "CLAUDE.md",
                "the project has a CLAUDE.md of its own: it stays as it is",
            ),
            (_, true) => (
                "CLAUDE.md that imports AGENTS.md",
                "AGENTS.md stays as it is; Claude Code reads CLAUDE.md only",
            ),
            _ => (
                "AGENTS.md, and CLAUDE.md that imports it",
                "what every agent reads in this project, with tf and without it",
            ),
        };
        check(ui, new, p.claude, &mut c.agents, says, hint);
        let hint = match (known, p.codegraph) {
            (true, false) => format!("codegraph is not installed: {}", p.install),
            _ => "agents ask the index with `tf code` in place of searching; it may take minutes to make".into(),
        };
        let may = known && p.codegraph;
        let says = match (known && !p.codegraph && !p.indexed, p.indexed) {
            (true, _) => "codegraph index (not installed)",
            _ => "codegraph index",
        };
        check(ui, may, p.indexed, &mut c.codegraph, says, &hint);
        ui.add_space(8.0);
        ui.label(quiet("how its sessions work and end"));
        ui.add_enabled_ui(new, |ui| c.set.ui(ui, WINDOW));
        ui.add_enabled_ui(new && !p.claude && !p.agents && c.agents, |ui| {
            let says = "the text of AGENTS.md: short rules that always hold";
            text_ui(ui, (WINDOW, "agents"), says, "", 6, &mut c.agents_text);
        });
    }

    /// Draws the window while it is there; esc and `cancel` close it, and nothing is written then.
    pub fn ui(&mut self, ctx: &egui::Context) {
        if self.stage == Stage::Closed {
            return;
        }
        let seeds = self.stage == Stage::Seeds;
        let esc = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
        let mut cancel = esc && !seeds;
        let mut seed = false;
        let page = ctx.content_rect();
        let width = (page.width() - 48.0).clamp(200.0, WIDTH);
        let frame = egui::Frame::popup(&ctx.global_style()).inner_margin(14.0);
        let modal = egui::Modal::new(egui::Id::unique("seed a project")).frame(frame);
        modal.show(ctx, |ui| {
            ui.set_width(width);
            let line = ui.text_style_height(&egui::TextStyle::Body);
            ui.label(RichText::new("seed a project").strong());
            ui.separator();
            let most = (page.height() - 180.0).clamp(80.0, 640.0);
            let scroll = egui::ScrollArea::vertical()
                .max_height(most)
                .auto_shrink([false, false]);
            scroll.show(ui, |ui| {
                ui.add_enabled_ui(self.stage == Stage::Open, |ui| {
                    self.place_ui(ui);
                    ui.separator();
                    self.choice_ui(ui);
                });
            });
            ui.add_space(4.0);
            let (says, may) = self.says();
            let bad = !self.why.is_empty();
            let says = match self.stage {
                Stage::Seeds if self.choice.codegraph => {
                    "is seeded … the index of a large project takes minutes".to_string()
                }
                Stage::Seeds => "is seeded …".to_string(),
                _ if bad => self.why.clone(),
                _ => says,
            };
            let color = if bad { colors().orange } else { colors().muted };
            // two lines, there before something is said
            let size = egui::vec2(ui.available_width(), 2.0 * line + 4.0);
            let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            let mut part = ui.new_child(egui::UiBuilder::new().id_salt("says").max_rect(rect));
            let area = egui::ScrollArea::vertical()
                .id_salt("says")
                .max_height(size.y);
            area.show(&mut part, |ui| {
                ui.add(egui::Label::new(RichText::new(says).color(color)).wrap());
            });
            ui.horizontal(|ui| {
                let name = match &self.place {
                    Some(p) if p.tf && p.registered => "make the index",
                    Some(p) if p.tf => "register",
                    _ => "seed",
                };
                let text = RichText::new(name).color(colors().ink).strong();
                let b = egui::Button::new(text).fill(colors().green);
                let b = ui.add_enabled(self.stage == Stage::Open && may, b);
                seed = b.clicked();
                let name = if self.stage == Stage::Done {
                    "close"
                } else {
                    "cancel"
                };
                let b = ui.add_enabled(!seeds, egui::Button::new(name));
                cancel |= b.on_hover_text("esc").clicked();
            });
        });
        keep_keys(ctx);
        if cancel {
            self.close();
        } else if let Some(place) = self.place.as_ref().filter(|_| seed) {
            let body = self.choice.body(place);
            self.request(Asks::Seed, "seed".into(), body);
            (self.stage, self.why) = (Stage::Seeds, String::new());
        } else {
            return;
        }
        ctx.request_repaint();
    }
}
