//! `tf hook`: what Claude Code tells the live by itself. Claude Code runs it as a hook, with the
//! event as JSON on stdin; the command tells the live that a session plans, hands it the questions
//! of the model (`AskUserQuestion`) and the plan that waits for its approval (`ExitPlanMode`), and
//! for those two waits for what the owner does on the page. What it prints is the decision of the
//! hook. With nothing to say (no live view, no page open, `answer in terminal`, no answer in time)
//! it prints nothing, and Claude Code asks in the terminal as it does without tf.
//!
//! A plan approved on the page always goes on in the auto mode. The hook that waits (`PreToolUse`)
//! cannot name a mode: a plan it allowed would go on in the mode from before the planning, often the
//! manual one. So it stays silent on an approval, and the hook of the permission request that
//! follows (`PermissionRequest`) allows the plan and sets the mode.
//!
//! When the model ends its turn in plan mode, the hook sends it back once (`sent_back`): a plan that
//! is only text in the chat cannot be approved, on the page or in the terminal.
//!
//! `tf hook --install` writes the hooks into `~/.claude/settings.json`; the installer and `tf
//! update` run it. Everything else in that file stays.

use crate::index;
use crate::plan::{self, Choice, Question};
use crate::session::{self, Request};
use crate::tfmd::{self, parser::is_session_id};
use serde_json::{json, Map, Value};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub const USAGE: &str = "usage: tf hook
       tf hook --install
  Claude Code runs `tf hook` by itself, with the event as JSON on stdin. It tells the running tf
  live that a session is in plan mode (its card shows at once), and hands it the questions of the
  model and the plan that waits for its approval: the owner answers on the page, and the command
  gives the answer to Claude Code. With no live view, with no page open, after `answer in terminal`
  on the page and after 10 minutes with no answer it prints nothing: the question is asked in the
  terminal, as without tf. A plan approved on the page goes on in the auto mode; one approved in
  the terminal goes on in the mode chosen there. Questions outside plan mode go to the page only for a session it shows.
  A turn that ends in plan mode with no approval asked is sent back to the model, once.
  --install  write the hooks into ~/.claude/settings.json; everything else in the file stays";

/// How long the live waits for the owner, in seconds.
pub const WAIT: u64 = 600;
/// The time Claude Code gives the hook: longer than the wait, so that the wait ends by itself.
const TIMEOUT: u64 = WAIT + 20;

/// What happened in a Claude Code session.
#[derive(Debug, PartialEq)]
pub enum Event {
    /// The owner sent a prompt, in plan mode or not.
    Prompt { plan: bool },
    /// The model enters plan mode.
    Enter,
    /// The model asks: the live may answer.
    Ask {
        plan: bool,
        questions: Vec<Question>,
    },
    /// The plan is ready and waits for its approval: the live may give it.
    Exit { text: String },
    /// Claude Code is about to ask in the terminal for the approval of the plan: the owner may have
    /// given it on the page already.
    Permit,
    /// Questions were answered, wherever: the text of each and its answer.
    Answered(Vec<(String, String)>),
    /// The plan was approved, wherever.
    Approved,
    /// The turn ended in plan mode, and nothing waits for the owner.
    Rest,
    /// The session ended.
    Over,
}

fn text(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or_default().to_string()
}

impl Event {
    /// The event of the JSON of a hook; None for one the live has no use for, and for the events of
    /// a subagent, which carry the session of the agent that started it.
    pub fn read(v: &Value) -> Option<Event> {
        if v["agent_id"].is_string() {
            return None;
        }
        let plan = v["permission_mode"] == "plan";
        let input = &v["tool_input"];
        let event = v["hook_event_name"].as_str()?;
        Some(match (event, v["tool_name"].as_str().unwrap_or("")) {
            ("UserPromptSubmit", _) => Event::Prompt { plan },
            ("SessionEnd", _) => Event::Over,
            ("Stop", _) if plan => Event::Rest,
            ("PreToolUse", "EnterPlanMode") => Event::Enter,
            ("PreToolUse", "ExitPlanMode") => Event::Exit {
                text: text(input, "plan"),
            },
            ("PreToolUse", "AskUserQuestion") => Event::Ask {
                plan,
                questions: input["questions"]
                    .as_array()?
                    .iter()
                    .map(question)
                    .collect(),
            },
            ("PermissionRequest", "ExitPlanMode") => Event::Permit,
            ("PostToolUse", "ExitPlanMode") => Event::Approved,
            ("PostToolUse", "AskUserQuestion") => {
                let said = [&v["tool_response"]["answers"], &input["answers"]];
                let said = said.into_iter().find_map(Value::as_object)?;
                Event::Answered(
                    said.iter()
                        .filter_map(|(q, a)| Some((q.clone(), a.as_str()?.to_string())))
                        .collect(),
                )
            }
            _ => return None,
        })
    }

    /// Whether the hook waits for the owner.
    fn waits(&self) -> bool {
        matches!(self, Event::Ask { .. } | Event::Exit { .. })
    }
}

fn question(q: &Value) -> Question {
    let options = q["options"].as_array().into_iter().flatten();
    Question {
        text: text(q, "question"),
        header: text(q, "header"),
        multi: q["multiSelect"] == true,
        options: options
            .map(|o| Choice {
                label: text(o, "label"),
                desc: text(o, "description"),
            })
            .collect(),
        ..Question::default()
    }
}

/// What the live says to a hook that waited.
#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    /// Nothing: Claude Code asks in the terminal.
    Terminal,
    /// The plan is approved.
    Start,
    /// The plan is approved for later: it is kept, and nothing is implemented now. The process that
    /// gets it writes the tasks of the plan (`plan::save`).
    Save,
    /// `Save` went wrong, and why: never said by the live, only by that process to the model.
    Unsaved(String),
    /// The plan is not approved, with what the owner says.
    Keep(String),
    /// A question of a plan names no task that left its case open: it goes back to the model.
    NoCause,
    /// A plan whose planning never asked how the session ends: it goes back to the model.
    NoEnd,
    /// The text of each question and its answer.
    Answers(Vec<(String, String)>),
    /// The owner changed the answers of these questions since the model got them: what it asks now
    /// goes back to it.
    Changed(Vec<(String, String)>),
    /// The owner added these tasks to the planning, each with its title: what it asks now goes back to it, with the
    /// answers the owner had given to a part of these questions.
    Added(Vec<(u64, String)>, Vec<(String, String)>),
}

/// The text of each question and its answer, as a JSON object.
fn answers(list: &[(String, String)]) -> Value {
    let pairs = list.iter().map(|(q, a)| (q.clone(), a.clone().into()));
    Value::Object(pairs.collect::<Map<String, Value>>())
}

/// The pairs `answers` wrote.
fn pairs(map: &Map<String, Value>) -> Vec<(String, String)> {
    let said = map.iter();
    said.filter_map(|(q, a)| Some((q.clone(), a.as_str()?.to_string())))
        .collect()
}

impl Reply {
    pub fn json(&self) -> Value {
        match self {
            Reply::Terminal => Value::Null,
            Reply::Start => json!({"start": true}),
            Reply::Save => json!({"save": true}),
            Reply::Unsaved(why) => json!({ "unsaved": why }),
            Reply::Keep(text) => json!({ "keep": text }),
            Reply::NoCause => json!({"cause": "missing"}),
            Reply::NoEnd => json!({"end": "missing"}),
            Reply::Answers(list) => json!({ "answers": answers(list) }),
            Reply::Changed(list) => json!({ "changed": answers(list) }),
            Reply::Added(tasks, given) => json!({ "added": tasks, "given": answers(given) }),
        }
    }

    pub fn encode(&self) -> String {
        self.json().to_string()
    }

    /// The reply `encode` wrote; anything else is no answer.
    pub fn decode(text: &str) -> Reply {
        let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
        if v["start"] == true {
            Reply::Start
        } else if v["save"] == true {
            Reply::Save
        } else if v["cause"] == "missing" {
            Reply::NoCause
        } else if v["end"] == "missing" {
            Reply::NoEnd
        } else if let Some(said) = v["keep"].as_str() {
            Reply::Keep(said.into())
        } else if let Some(map) = v["answers"].as_object() {
            Reply::Answers(pairs(map))
        } else if let Some(map) = v["changed"].as_object() {
            Reply::Changed(pairs(map))
        } else if let Some(tasks) = v["added"].as_array() {
            let task = |t: &Value| Some((t[0].as_u64()?, t[1].as_str()?.to_string()));
            let given = v["given"].as_object().map(pairs);
            Reply::Added(
                tasks.iter().filter_map(task).collect(),
                given.unwrap_or_default(),
            )
        } else {
            Reply::Terminal
        }
    }
}

/// What stands before the words of an owner who does not approve a plan; the log finds them by it.
pub const KEEP_WORDS: &str = "Their words, from the tf live page:\n";

/// What the model is told when the owner saves the plan. The turn is stopped as well; a model that
/// goes on all the same has nothing to do. The owner reads it too: Claude Code shows the reason of a
/// deny as an error of the hook, so it starts with the outcome.
pub const SAVED: &str = "The plan is saved, nothing failed: its tasks are in tf.md. The owner starts and follows it on the tf live page, where another agent implements it in the background, not in this terminal. Do nothing more for it, and end the turn.";

/// What the terminal of the owner shows as the reason of the stop.
const SAVED_STOP: &str = "tf: the plan is saved. Start and follow it on the live page: it runs in the background, not in this terminal";

/// What the model is told when a question of its plan names no cause. The owner reads it too, as the
/// reason of a deny, so it starts with the outcome.
pub const NO_CAUSE: &str = "tf: the owner has not seen the questions yet, ask them again with their cause. Name in each question the earlier task that left its case open, as `^<id>` at its end: `... (from ^1790000001)`. Find it with `tf context <id>` and `tf list --state all --search <words of the question>`. When no earlier task did, name the task you plan: its id, or the key of your proposal (`^p1`). An id or a key that does not exist is refused.";

/// What the model is told when its plan never asked how the session ends.
pub const NO_END: &str = "tf: the owner has not seen the plan yet, ask first how the session ends. Ask it with AskUserQuestion and the header `End session`, with the options the skill tf-followup says (rule 8), write the answer into the plan as the section `## End` before `## Steps`, and call ExitPlanMode again. The implementation then does that end and does not ask.";

/// What stands before the changed answers of an owner; the log finds them by it.
pub const CHANGED_WORDS: &str = "The new answers, from the tf live page:\n";

/// What the model is told when the owner changed answers it has already.
pub fn changed(list: &[(String, String)]) -> String {
    let lines = list.iter().map(|(q, a)| format!("{q}\n-> {a}"));
    let lines: Vec<String> = lines.collect();
    format!("The owner changed an answer you already have, so this call is not decided: plan again with the new answer, which replaces the old one. Correct the proposals and the text of the plan, then ask what is still open or call ExitPlanMode again. {CHANGED_WORDS}{}", lines.join("\n\n"))
}

/// What stands before the tasks an owner added to a planning; the log finds them by it.
pub const ADDED_WORDS: &str = "The new tasks, from the tf live page:\n";

/// What the model is told when the owner added tasks to its planning, and had answered a part of what it asked.
pub fn added(tasks: &[(u64, String)], given: &[(String, String)]) -> String {
    let lines = tasks.iter().map(|(id, title)| format!("{id}  {title}"));
    let lines: Vec<String> = lines.collect();
    let given = match given.is_empty() {
        true => String::new(),
        false => {
            let all = given.iter().map(|(q, a)| format!("{q}\n-> {a}"));
            let all: Vec<String> = all.collect();
            format!(
                "They answered a part of this call already, do not ask it again:\n{}\n\n",
                all.join("\n\n")
            )
        }
    };
    format!("The owner added tasks to this planning, so this call is not decided: plan again, with one plan for the old and the new tasks. They are in your session already. Read each with `tf list --full --id <id>`, what blocks it with `tf deps <id>`, and what the grooming made of a new draft with `tf plan groomed -`. Keep what still holds, then ask what is open or call ExitPlanMode again. {given}{ADDED_WORDS}{}", lines.join("\n"))
}

/// What the model is told when the plan was not saved.
pub fn unsaved(why: &str) -> String {
    format!("The owner chose to save this plan for later, and it could not be saved: {why}. Tell them, and call ExitPlanMode again once it is solved.")
}

/// The reply with what it asks this process to do done: `Save` writes the tasks of the plan of the
/// session `claude` to the `tf.md` at `path` and has the live keep the plan.
pub fn act(reply: Reply, port: u16, path: &Path, claude: &str) -> Reply {
    match reply {
        Reply::Save => match plan::save(port, path, claude) {
            Ok(()) => Reply::Save,
            Err(e) => Reply::Unsaved(e),
        },
        other => other,
    }
}

/// What the model is told when the owner does not approve the plan and says `text`.
pub fn keep(text: &str) -> String {
    match text.trim() {
        "" => "The owner does not approve the plan yet and keeps planning (said on the tf live page, with no words): ask what to change.".to_string(),
        t => format!("The owner does not approve the plan yet and keeps planning. {KEEP_WORDS}{t}"),
    }
}

/// The change of the permission mode that comes with an approval: the auto mode, for this session.
pub fn auto_mode() -> Value {
    json!([{"type": "setMode", "mode": "auto", "destination": "session"}])
}

/// The decision on the permission request of the plan `input`: allowed, in the auto mode, when the
/// owner approved it on the page; None when the terminal has to ask.
fn permit(input: &Value, reply: &Reply) -> Option<Value> {
    (*reply == Reply::Start).then(|| {
        json!({"hookSpecificOutput": {
            "hookEventName": "PermissionRequest",
            "decision": {
                "behavior": "allow",
                "updatedInput": input,
                "updatedPermissions": auto_mode(),
            },
        }})
    })
}

/// The decision of the hook for the tool call `input`, from the reply of the live; None when the
/// hook has nothing to say. An approved plan is allowed by `permit`, which can set the mode. The input goes back whole: Claude Code takes the decision only with it.
fn decision(input: &Value, reply: &Reply) -> Option<Value> {
    let allow = |input: Value| json!({"permissionDecision": "allow", "updatedInput": input});
    let deny = |why: &str| json!({"permissionDecision": "deny", "permissionDecisionReason": why});
    let mut out = match reply {
        Reply::Terminal | Reply::Start => return None,
        Reply::Keep(said) => deny(&keep(said)),
        Reply::Save => deny(SAVED),
        Reply::NoCause => deny(NO_CAUSE),
        Reply::NoEnd => deny(NO_END),
        Reply::Unsaved(why) => deny(&unsaved(why)),
        Reply::Changed(list) => deny(&changed(list)),
        Reply::Added(tasks, given) => deny(&added(tasks, given)),
        Reply::Answers(_) => {
            let mut input = input.clone();
            input["answers"] = reply.json()["answers"].clone();
            allow(input)
        }
    };
    out["hookEventName"] = "PreToolUse".into();
    let mut out = json!({ "hookSpecificOutput": out });
    // a plan that is saved ends the turn here: the model has nothing left to say. The deny has to
    // stay, for `continue: false` alone does not hold the call back; a `PermissionRequest` hook shows
    // no error, but Claude Code drops its words and calls the plan rejected
    if *reply == Reply::Save {
        out["continue"] = false.into();
        out["stopReason"] = SAVED_STOP.into();
    }
    Some(out)
}

/// What the model is told when it ends its turn in plan mode.
const ASK_FOR_IT: &str = "The turn ends in plan mode, and nothing waits for the owner's answer. If the plan is ready, call ExitPlanMode now: it gives the owner the plan with the option to start the implementation, and text in the chat does not. If you need an answer of the owner, ask with AskUserQuestion, with options. If you only answered the owner, or work in the background goes on and the plan waits for it, end the turn again.";

/// Whether something the model started in the background works on after its turn.
fn works_on(v: &Value) -> bool {
    let tasks = v["background_tasks"].as_array();
    tasks.is_some_and(|t| !t.is_empty())
}

/// Whether the end of the turn is sent back to the model: in plan mode, once a turn, and not while
/// something it started in the background works for the plan.
fn sent_back(v: &Value) -> bool {
    v["hook_event_name"] == "Stop"
        && v["permission_mode"] == "plan"
        && v["stop_hook_active"] != true
        && !v["agent_id"].is_string()
        && !works_on(v)
}

/// What of the event the live gets: nothing of the prompt, of the transcript and of the paths.
fn sent(v: &Value) -> Value {
    let mut out = json!({});
    for key in [
        "hook_event_name",
        "permission_mode",
        "tool_name",
        "tool_input",
    ] {
        if !v[key].is_null() {
            out[key] = v[key].clone();
        }
    }
    if v["tool_response"]["answers"].is_object() {
        out["tool_response"] = json!({"answers": v["tool_response"]["answers"]});
    }
    out
}

/// One event: tells the live and returns what the hook prints. A hook never fails: what goes wrong
/// is a hook with nothing to say.
fn tell(v: &Value) -> Option<String> {
    if sent_back(v) {
        return Some(json!({"decision": "block", "reason": ASK_FOR_IT}).to_string());
    }
    let event = Event::read(v)?;
    // the plan waits for that work: the turn is no rest
    if event == Event::Rest && works_on(v) {
        return None;
    }
    // for an agent the live started `tf host` asks: it waits as long as the owner needs
    if (event.waits() || event == Event::Permit) && std::env::var_os("TF_AGENT").is_some() {
        return None;
    }
    let claude = v["session_id"].as_str().filter(|s| is_session_id(s))?;
    let port = session::port()?;
    let tf_md = tfmd::find_tf_md(Path::new(v["cwd"].as_str()?)).ok()?;
    let request = Request {
        method: "POST",
        path: "/hook".into(),
        body: sent(v).to_string(),
        wait: if event.waits() { WAIT } else { 0 },
    };
    let root = tf_md.parent()?.parent()?;
    let (code, reply) = session::send_as(port, &request, root, Some(claude)).ok()??;
    if code != 200 {
        return None;
    }
    let reply = act(Reply::decode(&reply), port, &tf_md, claude);
    let said = match v["hook_event_name"].as_str() {
        Some("PermissionRequest") => permit(&v["tool_input"], &reply),
        _ => decision(&v["tool_input"], &reply),
    };
    said.map(|d| d.to_string())
}

/// The command of the hooks, as the shell of Claude Code runs it.
const COMMAND: &str = "\"$HOME/.tf/bin/tf\" hook";

/// The hooks tf needs: the event, the matcher of the tools, the timeout and what the terminal says
/// while the hook waits.
const HOOKS: [(&str, &str, u64, &str); 6] = [
    ("UserPromptSubmit", "", 10, ""),
    (
        "PreToolUse",
        "EnterPlanMode|ExitPlanMode|AskUserQuestion",
        TIMEOUT,
        "tf live: waits for you on the page (`answer in terminal` there asks here)",
    ),
    ("PermissionRequest", "ExitPlanMode", 10, ""),
    ("PostToolUse", "ExitPlanMode|AskUserQuestion", 10, ""),
    ("Stop", "", 10, ""),
    ("SessionEnd", "", 1, ""),
];

/// The settings with the hooks of tf in them, whatever else they hold; the ones of tf that are
/// there already are replaced. An error when the file is not what Claude Code reads.
fn with_hooks(settings: &Value) -> Result<Value, &'static str> {
    let mut out = settings.clone();
    let top = out.as_object_mut().ok_or("it is not a JSON object")?;
    let hooks = top.entry("hooks").or_insert_with(|| json!({}));
    let hooks = hooks.as_object_mut().ok_or("`hooks` is not an object")?;
    for (event, matcher, timeout, status) in HOOKS {
        let mut hook = json!({"type": "command", "command": COMMAND, "timeout": timeout});
        if !status.is_empty() {
            hook["statusMessage"] = status.into();
        }
        let mut entry = json!({});
        if !matcher.is_empty() {
            entry["matcher"] = matcher.into();
        }
        entry["hooks"] = json!([hook]);
        let list = hooks.entry(event).or_insert_with(|| json!([]));
        let list = list.as_array_mut().ok_or("an event is not a list")?;
        let ours = |e: &Value| {
            let mut of = e["hooks"].as_array().into_iter().flatten();
            of.any(|h| h["command"] == COMMAND)
        };
        if list.iter().filter(|e| ours(e)).eq([&entry]) {
            continue;
        }
        list.retain(|e| !ours(e));
        list.push(entry);
    }
    Ok(out)
}

/// The settings file of Claude Code of the home `home`.
fn settings(home: &Path) -> PathBuf {
    home.join(".claude/settings.json")
}

/// Writes the hooks into the settings of `home`; whether the file changed. It is replaced by a
/// rename, with its permissions; a link is followed.
pub fn install(home: &Path) -> Result<bool, String> {
    let path = settings(home);
    let path = std::fs::canonicalize(&path).unwrap_or(path);
    let said = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let old = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(said(&e)),
    };
    let before: Value = if old.trim().is_empty() {
        json!({})
    } else {
        serde_json::from_str(&old).map_err(|e| said(&e))?
    };
    let after = with_hooks(&before).map_err(|e| said(&e))?;
    if after == before {
        return Ok(false);
    }
    let mut text = serde_json::to_string_pretty(&after).map_err(|e| said(&e))?;
    text.push('\n');
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| said(&e))?;
    }
    let new = path.with_extension("json.tf-new");
    std::fs::write(&new, text).map_err(|e| said(&e))?;
    if let Ok(m) = std::fs::metadata(&path) {
        std::fs::set_permissions(&new, m.permissions()).map_err(|e| said(&e))?;
    }
    std::fs::rename(&new, &path).map_err(|e| said(&e))?;
    Ok(true)
}

pub fn run(args: &[String]) -> ExitCode {
    match args {
        [] => {
            let mut text = String::new();
            let read = std::io::stdin().read_to_string(&mut text);
            let event = read.ok().and_then(|_| serde_json::from_str(&text).ok());
            if let Some(out) = event.and_then(|v| tell(&v)) {
                println!("{out}");
            }
            ExitCode::SUCCESS
        }
        [a] if a == "--install" => {
            let Some(home) = index::home() else {
                eprintln!("tf hook: $HOME is not set");
                return ExitCode::FAILURE;
            };
            match install(&home) {
                Ok(changed) => {
                    let what = if changed {
                        "hooks written"
                    } else {
                        "unchanged"
                    };
                    println!("  {}: {what}", settings(&home).display());
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("tf hook: the hooks are not installed: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        _ => {
            eprintln!("tf hook: bad arguments\n{USAGE}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask() -> Value {
        json!({"session_id": "s", "prompt": "secret", "permission_mode": "plan",
            "hook_event_name": "PreToolUse", "tool_name": "AskUserQuestion",
            "tool_input": {"questions": [{"question": "Which?", "header": "Pick",
                "options": [{"label": "A", "description": "first"}, {"label": "B"}],
                "multiSelect": true}]}})
    }

    #[test]
    fn the_events_of_claude_code_are_read() {
        let of = |v: Value| Event::read(&v);
        let prompt = json!({"hook_event_name": "UserPromptSubmit", "permission_mode": "plan"});
        assert_eq!(of(prompt), Some(Event::Prompt { plan: true }));
        let prompt = json!({"hook_event_name": "UserPromptSubmit", "permission_mode": "default"});
        assert_eq!(of(prompt), Some(Event::Prompt { plan: false }));
        let Some(Event::Ask { plan, questions }) = of(ask()) else {
            panic!()
        };
        assert!(plan && questions[0].multi);
        assert_eq!(questions[0].text, "Which?");
        assert_eq!(questions[0].options[0].desc, "first");
        assert_eq!(questions[0].options[1].label, "B");
        // a subagent speaks with the session of the agent that started it
        let mut sub = ask();
        sub["agent_id"] = "a1".into();
        assert_eq!(of(sub), None);
        let exit = json!({"hook_event_name": "PreToolUse", "tool_name": "ExitPlanMode",
            "tool_input": {"plan": "do it"}});
        let text = "do it".to_string();
        assert_eq!(of(exit), Some(Event::Exit { text }));
        let permit =
            |tool: &str| of(json!({"hook_event_name": "PermissionRequest", "tool_name": tool}));
        assert_eq!(permit("ExitPlanMode"), Some(Event::Permit));
        assert_eq!(permit("Bash"), None);
        let done = json!({"hook_event_name": "PostToolUse", "tool_name": "AskUserQuestion",
            "tool_input": {}, "tool_response": {"answers": {"Which?": "A"}}});
        let said = vec![("Which?".to_string(), "A".to_string())];
        assert_eq!(of(done), Some(Event::Answered(said)));
        let other = json!({"hook_event_name": "PreToolUse", "tool_name": "Bash"});
        assert_eq!(of(other), None);
    }

    #[test]
    fn a_turn_that_ends_in_plan_mode_is_sent_back_once() {
        let stop = json!({"hook_event_name": "Stop", "permission_mode": "plan",
            "stop_hook_active": false, "background_tasks": []});
        let with = |key: &str, value: Value| {
            let mut v = stop.clone();
            v[key] = value;
            v
        };
        assert!(sent_back(&stop));
        let said: Value = serde_json::from_str(&tell(&stop).unwrap()).unwrap();
        assert_eq!(said["decision"], "block");
        assert!(said["reason"].as_str().unwrap().contains("ExitPlanMode"));
        assert!(!sent_back(&with("permission_mode", "auto".into())));
        assert!(!sent_back(&with("stop_hook_active", true.into())));
        assert!(!sent_back(&with("hook_event_name", "SessionEnd".into())));
        // work in the background holds the plan
        let task = |command: &str| json!([{"type": "shell", "command": command}]);
        assert!(!sent_back(&with("background_tasks", task("make test"))));
        assert!(!sent_back(&with(
            "background_tasks",
            json!([{"type": "subagent"}])
        )));
    }

    #[test]
    fn a_turn_that_ends_in_plan_mode_is_a_rest() {
        let stop = json!({"hook_event_name": "Stop", "permission_mode": "plan",
            "stop_hook_active": true, "background_tasks": []});
        assert_eq!(Event::read(&stop), Some(Event::Rest));
        // the live reads it from what it gets
        assert_eq!(Event::read(&sent(&stop)), Some(Event::Rest));
        assert!(!sent_back(&stop) && !works_on(&stop));
        let mut busy = stop.clone();
        busy["background_tasks"] = json!([{"type": "shell", "command": "make test"}]);
        assert!(works_on(&busy) && tell(&busy).is_none());
        for (key, value) in [("permission_mode", "auto"), ("agent_id", "a1")] {
            let mut other = stop.clone();
            other[key] = value.into();
            assert_eq!(Event::read(&other), None, "{key}");
        }
    }

    #[test]
    fn the_live_gets_no_prompt() {
        let v = sent(&ask());
        assert!(v.get("prompt").is_none() && v.get("session_id").is_none());
        assert_eq!(Event::read(&v), Event::read(&ask()));
    }

    #[test]
    fn a_reply_becomes_the_decision_of_the_hook() {
        let input = ask()["tool_input"].clone();
        let of = |r: Reply| decision(&input, &r).map(|v| v["hookSpecificOutput"].clone());
        assert_eq!(of(Reply::Terminal), None);
        // a saved plan stops the turn, one that could not be saved does not
        let saved = decision(&input, &Reply::Save).unwrap();
        assert_eq!(saved["continue"], false);
        assert_eq!(saved["hookSpecificOutput"]["permissionDecision"], "deny");
        // the terminal shows both texts: each says that it is saved and where it goes on
        let why = &saved["hookSpecificOutput"]["permissionDecisionReason"];
        for said in [why, &saved["stopReason"]] {
            let said = said.as_str().unwrap();
            assert!(said.contains("plan is saved") && said.contains("live page"));
        }
        let not = decision(&input, &Reply::Unsaved("no disk".into())).unwrap();
        assert_eq!(not["continue"], Value::Null);
        let why = not["hookSpecificOutput"]["permissionDecisionReason"].clone();
        assert!(why.as_str().unwrap().contains("no disk"));
        assert_eq!(decision(&input, &Reply::Terminal), None);
        // an approval is said to the permission request that follows: only there the mode is set
        assert_eq!(of(Reply::Start), None);
        let start = permit(&input, &Reply::Start).unwrap()["hookSpecificOutput"].clone();
        assert_eq!(start["hookEventName"], "PermissionRequest");
        assert_eq!(start["decision"]["behavior"], "allow");
        assert_eq!(start["decision"]["updatedInput"], input);
        let mode = &start["decision"]["updatedPermissions"][0];
        assert_eq!(
            (&mode["type"], &mode["mode"]),
            (&"setMode".into(), &"auto".into())
        );
        assert_eq!(permit(&input, &Reply::Terminal), None);
        let keep = of(Reply::Keep("smaller".into())).unwrap();
        assert_eq!(keep["permissionDecision"], "deny");
        let why = keep["permissionDecisionReason"].as_str().unwrap();
        assert!(why.ends_with("\nsmaller"), "{why}");
        let new = Reply::Changed(vec![("Which?".into(), "that".into())]);
        assert_eq!(Reply::decode(&new.encode()), new);
        let said = of(new).unwrap();
        assert_eq!(said["permissionDecision"], "deny");
        let why = said["permissionDecisionReason"].as_str().unwrap();
        assert!(
            why.ends_with(&format!("{CHANGED_WORDS}Which?\n-> that")),
            "{why}"
        );
        let back = of(Reply::decode(&Reply::NoCause.encode())).unwrap();
        assert_eq!(back["permissionDecision"], "deny");
        assert_eq!(back["permissionDecisionReason"], NO_CAUSE);
        let back = of(Reply::decode(&Reply::NoEnd.encode())).unwrap();
        assert_eq!(back["permissionDecision"], "deny");
        assert_eq!(back["permissionDecisionReason"], NO_END);
        let said = of(Reply::Answers(vec![("Which?".into(), "A, my own".into())])).unwrap();
        assert_eq!(said["permissionDecision"], "allow");
        assert_eq!(said["updatedInput"]["questions"], input["questions"]);
        assert_eq!(said["updatedInput"]["answers"]["Which?"], "A, my own");
    }

    #[test]
    fn the_hooks_join_the_settings_and_nothing_else_changes() {
        let dir = std::env::temp_dir().join(format!("tf-hook-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // no file: it is made
        assert_eq!(install(&dir), Ok(true));
        assert_eq!(install(&dir), Ok(false));
        let mine = r#"{
  "theme": "dark",
  "hooks": {
    "SessionStart": [{"hooks": [{"type": "command", "command": "mine"}]}],
    "PreToolUse": [{"matcher": "Bash", "hooks": [{"type": "command", "command": "guard"}]}]
  },
  "model": "x"
}"#;
        std::fs::write(settings(&dir), mine).unwrap();
        assert_eq!(install(&dir), Ok(true));
        let text = std::fs::read_to_string(settings(&dir)).unwrap();
        let v: Value = serde_json::from_str(&text).unwrap();
        let keys: Vec<&String> = v.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["theme", "hooks", "model"]);
        assert_eq!(v["hooks"]["SessionStart"][0]["hooks"][0]["command"], "mine");
        let pre = v["hooks"]["PreToolUse"].as_array().unwrap();
        assert_eq!(pre.len(), 2);
        assert_eq!(pre[0]["matcher"], "Bash");
        assert_eq!(pre[1]["hooks"][0]["command"], COMMAND);
        assert_eq!(install(&dir), Ok(false));
        // an older entry of tf is replaced, not doubled
        let old = text.replace("ExitPlanMode|AskUserQuestion", "ExitPlanMode");
        std::fs::write(settings(&dir), old).unwrap();
        assert_eq!(install(&dir), Ok(true));
        assert_eq!(std::fs::read_to_string(settings(&dir)).unwrap(), text);
        // a file that cannot be read as settings is left alone
        std::fs::write(settings(&dir), "{ // mine").unwrap();
        assert!(install(&dir).is_err());
        let left = std::fs::read_to_string(settings(&dir)).unwrap();
        assert_eq!(left, "{ // mine");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
