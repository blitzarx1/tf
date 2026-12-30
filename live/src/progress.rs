//! How far a session or a task is, drawn in one way everywhere: the four stages of the life of a task, a
//! row for each in the views (`list`), one short row on a card (`short`), and the steps of the plan under
//! the implementation. The live says the looks (`cli/src/progress.rs`); here is nothing decided.

use crate::model::{self, How};
use crate::theme::{self, colors};
use eframe::egui::{self, Color32, RichText};

/// The stages, in the order the live sends them.
pub const STAGES: [&str; 4] = ["groom", "plan", "implement", "finalize"];

/// The place of the stage that has the steps.
const IMPLEMENT: usize = 2;

/// A stage as it is drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub name: &'static str,
    pub look: How,
    /// How many steps are done of how many, and the time the work took.
    pub detail: String,
    /// What the hover adds: when it was.
    pub hint: String,
    /// The sessions that were in the stage with a task, the newest first.
    pub sessions: Vec<Past>,
    /// The steps of the plan, each with its number.
    pub steps: Vec<(usize, model::Step)>,
}

/// A session that was in a stage with a task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Past {
    pub id: u64,
    pub title: String,
    /// How long ago it left the stage; `now` while it is there.
    pub age: String,
    /// When it was.
    pub hint: String,
}

/// What a click asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Task(u64),
    Session(u64),
}

fn word(look: How) -> &'static str {
    match look {
        How::Done => "done",
        How::Now => "goes on now",
        How::Waits => "waits for you",
        How::Todo => "to come",
        How::Skipped => "skipped",
        How::Failed => "failed",
    }
}

fn color(look: How) -> Color32 {
    let c = colors();
    match look {
        How::Done => c.green,
        How::Now => c.magenta,
        How::Waits => c.orange,
        How::Todo | How::Skipped => c.muted,
        How::Failed => c.fail,
    }
}

/// The lines of a session; none for one of a version that kept no stages.
pub fn of_session(s: &model::Session, now: u64) -> Vec<Line> {
    let Some(p) = &s.progress else {
        return Vec::new();
    };
    let used = |i: usize| {
        let all = s.stats.as_ref().map(|all| model::sum(&all[i]).secs);
        all.unwrap_or(0)
    };
    let line = |(i, name): (usize, &'static str)| {
        let at = p.stages.get(i).copied().unwrap_or_default();
        let secs = match i {
            1 => used(0),
            2 => used(1),
            _ => at.secs,
        };
        let steps: Vec<(usize, model::Step)> = match i == IMPLEMENT {
            true => (1..).zip(p.steps.iter().cloned()).collect(),
            false => Vec::new(),
        };
        let mut detail = Vec::new();
        if !steps.is_empty() {
            let done = steps.iter().filter(|s| s.1.state == How::Done).count();
            detail.push(format!("{done}/{}", steps.len()));
        }
        if secs > 0 && at.at > 0 {
            detail.push(model::short_time(secs));
        }
        let mut hint = word(at.look).to_string();
        if at.at > 0 {
            hint.push_str(&format!(" · began {}", crate::app::clock(at.at, now)));
        }
        if at.end > 0 {
            hint.push_str(&format!(" · ended {}", crate::app::clock(at.end, now)));
        }
        Line {
            name,
            look: at.look,
            detail: detail.join(" · "),
            hint,
            sessions: Vec::new(),
            steps,
        }
    };
    STAGES.into_iter().enumerate().map(line).collect()
}

/// The lines of a task: each names the sessions that were in the stage with it, and the
/// implementation has the steps that belong to the task, of the newest session that has some.
pub fn of_task(input: &model::Input, t: &model::Task, now: u64) -> Vec<Line> {
    if t.progress.is_empty() {
        return Vec::new();
    }
    let title = |s: &model::Session| {
        let goal = || input.nodes.iter().find(|t| t.id == s.goal());
        match s.title.is_empty() {
            true => goal().map_or(s.goal().to_string(), |t| t.title.clone()),
            false => s.title.clone(),
        }
    };
    let past = |v: &model::Visit| {
        let model::Visit(id, at, end) = *v;
        let s = input.all_sessions().find(|s| s.id == id)?;
        let clock = |at| crate::app::clock(at, now);
        let (age, hint) = match end {
            0 => ("now".into(), format!("began {}", clock(at))),
            _ => (
                format!("{} ago", crate::app::ago(now.saturating_sub(end))),
                format!("{} to {}", clock(at), clock(end)),
            ),
        };
        let title = title(s);
        Some(Past {
            id,
            title,
            age,
            hint,
        })
    };
    let line = |(i, name): (usize, &'static str)| {
        let (look, visits) = t.progress.get(i).cloned().unwrap_or_default();
        let steps = |v: &model::Visit| -> Vec<(usize, model::Step)> {
            let s = input.all_sessions().find(|s| s.id == v.0);
            let steps = s.and_then(|s| s.progress.as_ref()).map(|p| &p.steps);
            let mine = (1..).zip(steps.into_iter().flatten());
            let mine = mine.filter(|(_, x)| x.tasks.contains(&t.id));
            mine.map(|(n, x)| (n, x.clone())).collect()
        };
        let mut all = visits.iter().filter(|_| i == IMPLEMENT).map(steps);
        let mine = all.find(|x| !x.is_empty()).unwrap_or_default();
        // a step that is the whole task says nothing more
        let whole = mine.len() == 1 && mine[0].1.text == t.title;
        let done = mine.iter().filter(|s| s.1.state == How::Done).count();
        Line {
            name,
            look,
            detail: match mine.is_empty() || whole {
                true => String::new(),
                false => format!("{done}/{}", mine.len()),
            },
            hint: word(look).into(),
            sessions: visits.iter().filter_map(past).collect(),
            steps: if whole { Vec::new() } else { mine },
        }
    };
    STAGES.into_iter().enumerate().map(line).collect()
}

/// The sign of a look: a check, a full circle, a half one, an empty one, a dash, a cross.
pub fn sign(ui: &mut egui::Ui, look: How, side: f32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(side), egui::Sense::hover());
    let (c, r, color) = (rect.center(), side * 0.36, color(look));
    let stroke = egui::Stroke::new((side * 0.14).max(1.2), color);
    let p = ui.painter();
    let at = |x: f32, y: f32| c + egui::vec2(x, y) * r;
    match look {
        How::Done => {
            p.line_segment([at(-1.0, 0.1), at(-0.25, 0.8)], stroke);
            p.line_segment([at(-0.25, 0.8), at(1.0, -0.8)], stroke);
        }
        How::Now => {
            p.circle_filled(c, r, color);
        }
        How::Waits => {
            half_circle(p, c, r, stroke);
        }
        How::Todo => {
            p.circle_stroke(c, r, egui::Stroke::new(1.2, color));
        }
        How::Skipped => {
            p.line_segment([at(-0.7, 0.0), at(0.7, 0.0)], stroke);
        }
        How::Failed => {
            p.line_segment([at(-0.7, -0.7), at(0.7, 0.7)], stroke);
            p.line_segment([at(-0.7, 0.7), at(0.7, -0.7)], stroke);
        }
    }
    response.on_hover_text(word(look))
}

/// A circle whose left half is filled.
fn half_circle(p: &egui::Painter, c: egui::Pos2, r: f32, line: egui::Stroke) {
    let arc = |i: u32| {
        let a = std::f32::consts::PI * (0.5 + i as f32 / 12.0);
        c + egui::vec2(a.cos(), a.sin()) * r
    };
    let half = (0..=12).map(arc).collect();
    p.add(egui::Shape::convex_polygon(
        half,
        line.color,
        egui::Stroke::NONE,
    ));
    p.circle_stroke(c, r, line);
}

/// The sign of a phase of a session, fuller the further it is: a ring, a half circle, a ring with a
/// dot, a full circle. So the phases are told apart with no colour.
pub fn phase_sign(p: &egui::Painter, phase: model::Phase, c: egui::Pos2, r: f32, color: Color32) {
    use model::Phase::*;
    let line = egui::Stroke::new(1.2, color);
    match phase {
        Grooming => drop(p.circle_stroke(c, r, line)),
        Planning => half_circle(p, c, r, line),
        Planned => {
            p.circle_stroke(c, r, line);
            p.circle_filled(c, r * 0.4, color);
        }
        Implementing => drop(p.circle_filled(c, r, color)),
    }
}

/// The name of a stage: strong while it is the turn of somebody, weak before and beside it.
fn name(ui: &egui::Ui, line: &Line) -> RichText {
    let text = RichText::new(line.name);
    match line.look {
        How::Now | How::Waits | How::Failed => theme::heavy(ui, text).color(color(line.look)),
        How::Done => text,
        How::Todo | How::Skipped => text.color(colors().muted),
    }
}

/// The stages under each other, with the steps under the implementation. `link` draws the link of a task.
pub fn list(
    ui: &mut egui::Ui,
    lines: &[Line],
    link: &dyn Fn(&mut egui::Ui, RichText, u64) -> egui::Response,
) -> Option<Click> {
    let muted = colors().muted;
    let mut click = None;
    for line in lines {
        ui.horizontal(|ui| {
            sign(ui, line.look, 14.0);
            ui.label(name(ui, line)).on_hover_text(&line.hint);
            if !line.detail.is_empty() {
                ui.label(RichText::new(&line.detail).small().color(muted));
            }
        });
        for past in &line.sessions {
            ui.horizontal(|ui| {
                ui.add_space(18.0);
                ui.label(RichText::new(&past.age).small().color(muted));
                let text = egui::Link::new(RichText::new(&past.title).small());
                let text = ui.scope(|ui| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                    ui.add(text)
                });
                let hint = format!(
                    "{}\n{}\n\nthe session: a click focuses it",
                    past.title, past.hint
                );
                if text.inner.on_hover_text(hint).clicked() {
                    click = Some(Click::Session(past.id));
                }
            });
        }
        for (n, step) in &line.steps {
            ui.horizontal_top(|ui| {
                ui.add_space(18.0);
                sign(ui, step.state, 12.0);
                let text = RichText::new(format!("{n}  {}", step.text)).small();
                let text = match step.state {
                    How::Now => theme::heavy(ui, text).color(color(How::Now)),
                    How::Done => text,
                    _ => text.color(muted),
                };
                match step.tasks.first() {
                    Some(id) => {
                        if link(ui, text, *id).clicked() {
                            click = Some(Click::Task(*id));
                        }
                    }
                    None => {
                        ui.add(egui::Label::new(text).wrap());
                    }
                }
            });
        }
    }
    click
}

/// The stages in one row, for a card.
pub fn short(ui: &mut egui::Ui, lines: &[Line]) {
    ui.horizontal_wrapped(|ui| {
        // the row fits a card of the bar at its first width, with one name heavier
        ui.spacing_mut().item_spacing.x = 3.0;
        for (i, line) in lines.iter().enumerate() {
            if i > 0 {
                ui.label(RichText::new("─").small().color(colors().muted));
            }
            sign(ui, line.look, 12.0);
            let text = name(ui, line).small();
            ui.label(text).on_hover_text(&line.hint);
            let count = line.steps.iter().filter(|s| s.1.state == How::Done);
            if !line.steps.is_empty() {
                let text = format!("{}/{}", count.count(), line.steps.len());
                ui.label(RichText::new(text).small().color(colors().muted));
            }
        }
    });
}

/// The looks of a task as four small signs, beside its name in a list.
pub fn signs(ui: &mut egui::Ui, t: &model::Task) {
    ui.spacing_mut().item_spacing.x = 2.0;
    for ((look, _), stage) in t.progress.iter().zip(STAGES) {
        sign(ui, *look, 10.0).on_hover_text(stage);
    }
    if !t.progress.is_empty() {
        ui.add_space(4.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INPUT: &str = r#"{"nodes":[{"id":5,"title":"five","state":"todo",
        "progress":[["skipped",[]],["done",[[2,100,200],[9,40,60]]],["now",[[2,200,0]]],["todo",[]]]}],"edges":[],
        "history":[{"id":9,"goal":5,"tasks":[{"id":5}]}],
        "sessions":[{"id":2,"title":"the work","tasks":[{"id":5}],
        "stats":[[["m",60,1,1,1,1,0]],[["m",120,1,1,1,1,0]]],
        "progress":{"stages":[["skipped",0,0,0],["done",100,200,0],["now",200,0,0],["todo",0,0,0]],
        "steps":[{"text":"a","tasks":[2],"state":"done"},{"text":"b","tasks":[5],"state":"now"}]}}]}"#;

    #[test]
    fn a_session_and_its_task_show_the_same_stages() {
        let input: model::Input = serde_json::from_str(INPUT).unwrap();
        let s = of_session(&input.sessions[0], 300);
        let t = of_task(&input, &input.nodes[0], 300);
        let looks = |all: &[Line]| all.iter().map(|l| (l.name, l.look)).collect::<Vec<_>>();
        assert_eq!(looks(&s), looks(&t));
        assert_eq!(
            (s[1].detail.as_str(), s[2].detail.as_str()),
            ("1m", "1/2 · 2m")
        );
        assert!(s[1].hint.starts_with("done · began ") && s[1].hint.ends_with("UTC"));
        // the task has its own steps, by their numbers in the plan, and the links of all its sessions
        assert_eq!((t[2].steps.len(), t[2].steps[0].0), (1, 2));
        let links = |l: &Line| -> Vec<(u64, String, String)> {
            let all = l.sessions.iter().cloned();
            all.map(|p| (p.id, p.title, p.age)).collect()
        };
        assert_eq!(links(&t[2]), [(2, "the work".into(), "now".into())]);
        // one with no title has the one of its goal
        let old = (9, "five".into(), "4m ago".into());
        let new = (2, "the work".into(), "1m ago".into());
        assert_eq!(links(&t[1]), [new, old]);
        assert!(links(&t[3]).is_empty() && s[2].sessions.is_empty());
    }

    #[test]
    fn a_session_that_kept_no_stages_draws_nothing() {
        let s: model::Session = serde_json::from_str(r#"{"id":2,"tasks":[]}"#).unwrap();
        assert_eq!(of_session(&s, 1), []);
    }
}
