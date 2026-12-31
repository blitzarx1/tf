//! The log of a Claude Code session: what the owner and the agent said, taken from the transcript
//! Claude Code writes of the session, `~/.claude/projects/<folder>/<session id>.jsonl`, a JSON on
//! each line. Only what was said is taken, and the `tf` commands the agent ran with their output: no
//! other tool call, no thinking, no subagents, nothing the program says by itself. Beside the log it
//! gives what the session used (`Usage`): the tokens, their cost and the time the agent worked. The format of
//! the file is Claude Code's own and not documented: a line that is not understood is no part of it.

use crate::explain;
use crate::price;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// The entries a line may have at most: the place of an entry is the place of its line times this.
const PER_LINE: u64 = 64;

/// Who said an entry, or what it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Owner,
    Agent,
    /// A question of the agent (`head`) and the answer of the owner (`text`).
    Answer,
    /// A plan (`text`, markdown) and what the owner decided (`head`).
    Plan,
    /// The `tf` calls of one shell line of the agent: `head` is a JSON (`tf_head`), `text` the output
    /// as the model got it, empty when other commands wrote to it too.
    Tf,
}

impl Kind {
    const ALL: [Kind; 5] = [Kind::Owner, Kind::Agent, Kind::Answer, Kind::Plan, Kind::Tf];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Owner => "owner",
            Kind::Agent => "agent",
            Kind::Answer => "answer",
            Kind::Plan => "plan",
            Kind::Tf => "tf",
        }
    }

    pub fn named(s: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.name() == s)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Its place in the transcript: grows with every entry, and is the same at every reading.
    pub pos: u64,
    /// The unix time it was said.
    pub at: u64,
    pub kind: Kind,
    pub head: String,
    pub text: String,
}

impl Entry {
    pub fn json(&self) -> Value {
        let mut out = json!({
            "pos": self.pos,
            "at": self.at,
            "kind": self.kind.name(),
            "head": self.head,
            "text": self.text,
        });
        if self.kind == Kind::Tf {
            // what a call does is said here, not kept: better words need no new reading
            let mut head: Value = serde_json::from_str(&self.head).unwrap_or(Value::Null);
            let calls = head["calls"].as_array().cloned().unwrap_or_default();
            let calls = calls.iter().filter_map(Value::as_str);
            let calls: Vec<Value> = calls
                .map(|c| json!({"line": c, "what": explain::explain(c)}))
                .collect();
            head["calls"] = calls.into();
            out["head"] = "".into();
            out["tf"] = head;
        }
        out
    }
}

/// The head of an entry of `tf` calls: the goal of the agent (what it says the command is for), the
/// calls, whether the output is mixed, and its length in characters.
fn tf_head(goal: &str, of: &Calls, size: usize) -> String {
    json!({"goal": goal, "calls": of.calls, "mixed": of.mixed, "size": size}).to_string()
}

/// What one answer of the model used, and the time the agent worked from the answer before to it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Usage {
    /// The id of the answer: its lines, and a second reading, say the same one.
    pub id: String,
    /// The place in the transcript, as the one of an entry.
    pub pos: u64,
    /// In plan mode; else the agent implements.
    pub planning: bool,
    pub secs: u64,
    /// The input that was read for the first time.
    pub fresh: u64,
    /// The input that came from the cache.
    pub cached: u64,
    pub out: u64,
    /// The short name of the model (`price::name`); empty when the line does not say it.
    pub model: String,
    /// In nano-dollars; None when the price of the model is not known.
    pub cost: Option<u64>,
    /// The skill Claude Code marks the answer with, the one that was loaded last; empty for none.
    pub skill: String,
}

/// A skill was used: the agent called it, the owner typed it as a command, or its file was read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SkillUse {
    /// What names this use at every reading.
    pub id: String,
    pub pos: u64,
    pub skill: String,
}

/// A question of the agent to the index of the code (`tf code`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CodeUse {
    /// What names this use at every reading.
    pub id: String,
    pub pos: u64,
    /// `explore`, `callers`; `guide` for the call that prints how to ask.
    pub command: String,
    /// From the call to its output. Several questions on one shell line share the time and the output: the
    /// first of them has both.
    pub secs: u64,
    /// The characters of the output the model got.
    pub size: u64,
}

/// The command of a call of `tf code`; None for any other call of `tf`.
fn code_command(call: &str) -> Option<&str> {
    let mut words = call.split_whitespace().skip(1);
    let word = |w: Option<&'_ str>| w.is_some_and(|w| w == "code");
    word(words.next()).then_some(())?;
    let command = words.next().unwrap_or("");
    let named = !command.is_empty() && command.chars().all(|c| c.is_ascii_lowercase());
    Some(if named { command } else { "guide" })
}

/// The skill whose folder is `path`, as Claude Code names it.
fn folder_name(path: &str) -> &str {
    path.trim()
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or("")
}

/// The custom skill of tf whose `SKILL.md` is `path`; None for any other file.
fn custom_file(path: &str) -> Option<&str> {
    let folder = path.strip_suffix("/SKILL.md")?;
    let (above, name) = folder.rsplit_once('/')?;
    (above.ends_with("/.claude/skills") && name.starts_with("tf-")).then_some(name)
}

impl Usage {
    /// The tokens of an assistant line; None when it says none.
    fn of(v: &Value) -> Option<Usage> {
        let (m, u) = (&v["message"], &v["message"]["usage"]);
        let n = |key: &str| u[key].as_u64().unwrap_or(0);
        u.is_object().then_some(())?;
        Some(Usage {
            id: m["id"].as_str()?.to_string(),
            fresh: n("input_tokens") + n("cache_creation_input_tokens"),
            cached: n("cache_read_input_tokens"),
            out: n("output_tokens"),
            model: price::name(m["model"].as_str().unwrap_or("")).to_string(),
            cost: price::cost(m),
            skill: v["attributionSkill"].as_str().unwrap_or("").to_string(),
            ..Usage::default()
        })
    }
}

/// The `tf` calls of a shell line.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Calls {
    /// Each call on one line, with what it is piped into (`tf list | head -5`); its here-document is
    /// left out.
    pub calls: Vec<String>,
    /// Another command writes to the output too: what `tf` said cannot be told apart in it.
    pub mixed: bool,
}

/// The lines of `cmd` without its here-documents, which are text: neither their lines nor the `<<EOF`.
fn no_documents(cmd: &str) -> String {
    let all: Vec<&str> = cmd.lines().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < all.len() {
        let l = all[i];
        i += 1;
        let doc = l.split_once("<<").filter(|(_, r)| !r.starts_with('<'));
        let doc = doc.and_then(|(before, r)| {
            let r = r.trim_start_matches('-').trim_start();
            let named = |c: char| c.is_alphanumeric() || c == '_';
            let start = r.find(named).filter(|n| *n <= 1)?;
            let len = r[start..].find(|c| !named(c)).unwrap_or(r.len() - start);
            let word = &r[start..start + len];
            // with no line that ends it, it is no here-document
            let end = i + all[i..].iter().position(|x| x.trim() == word)?;
            Some((before, &r[2 * start + len..], end))
        });
        match doc {
            Some((before, after, end)) => {
                out.push_str(before);
                out.push_str(after);
                i = end + 1;
            }
            None => out.push_str(l),
        }
        out.push('\n');
    }
    out
}

/// A simple command of a shell line.
struct Simple {
    /// Where it starts in the line: the ones in a substitution end before the one around it.
    start: usize,
    raw: String,
    /// `raw` with every space in quotes and every substitution masked, a character for a character:
    /// its words are the ones of the shell.
    words: String,
    /// The command whose output it reads.
    after: Option<usize>,
    /// It stands in a `$(...)`: what it writes is no output.
    inner: bool,
}

/// What the scanner is in: the line itself, a `(...)`, a `$(...)` or a pair of backticks.
#[derive(Default)]
struct Frame {
    open: char,
    quote: Option<char>,
    start: usize,
    raw: String,
    words: String,
    after: Option<usize>,
}

/// The simple commands of a shell line, in the order they stand.
fn commands(cmd: &str) -> Vec<Simple> {
    /// Ends the command of the frame; its place among `out`, when there was one.
    fn end(f: &mut Frame, inner: bool, out: &mut Vec<Simple>) -> Option<usize> {
        let (raw, words) = (std::mem::take(&mut f.raw), std::mem::take(&mut f.words));
        let after = f.after.take();
        if words.trim().is_empty() {
            return None;
        }
        out.push(Simple {
            start: f.start,
            raw,
            words,
            after,
            inner,
        });
        Some(out.len() - 1)
    }
    let text: Vec<char> = no_documents(cmd).chars().collect();
    let mut out = Vec::new();
    let mut frames = vec![Frame::default()];
    let mut i = 0;
    while i < text.len() {
        let c = text[i];
        let next = text.get(i + 1).copied();
        let inner = frames.iter().any(|f| ['$', '`'].contains(&f.open));
        let deep = frames.len() > 1;
        let f = frames.last_mut().expect("the line itself is never closed");
        let opens = |open, start| Frame {
            open,
            start,
            ..Frame::default()
        };
        i += 1;
        if f.words.trim().is_empty() {
            f.start = i;
        }
        let add = |f: &mut Frame, raw: &str, words: &str| {
            f.raw.push_str(raw);
            f.words.push_str(words);
        };
        match (f.quote, c) {
            (Some('\''), '\'') | (Some('"'), '"') => {
                f.quote = None;
                add(f, &c.to_string(), &c.to_string());
            }
            (Some('\''), _) => {
                let masked = if c.is_whitespace() { '_' } else { c };
                add(f, &c.to_string(), &masked.to_string());
            }
            (_, '\\') => {
                i += 1;
                // a line that goes on
                if next == Some('\n') {
                    add(f, " ", " ");
                } else {
                    add(f, &format!("\\{}", next.unwrap_or(' ')), "__");
                }
            }
            (_, '$') if next == Some('(') => {
                i += 1;
                add(f, "$(", "__");
                frames.push(opens('$', i));
            }
            (_, '`') if f.open == '`' => {
                end(f, inner, &mut out);
                frames.pop();
            }
            (_, '`') => {
                add(f, "`…`", "___");
                frames.push(opens('`', i));
            }
            (Some(_), _) => {
                let masked = if c.is_whitespace() { '_' } else { c };
                add(f, &c.to_string(), &masked.to_string());
            }
            (None, '\'' | '"') => {
                f.quote = Some(c);
                add(f, &c.to_string(), &c.to_string());
            }
            (None, '#') if f.words.is_empty() || f.words.ends_with(char::is_whitespace) => {
                while text.get(i).is_some_and(|c| *c != '\n') {
                    i += 1;
                }
            }
            (None, '(') => {
                end(f, inner, &mut out);
                frames.push(opens('(', i));
            }
            (None, ')') => {
                end(f, inner, &mut out);
                if deep {
                    let closed = frames.pop().map(|f| f.open);
                    let f = frames.last_mut().expect("it was not the only one");
                    if closed == Some('$') {
                        f.raw.push_str("…)");
                        f.words.push_str("__");
                    }
                }
            }
            // `2>&1` and `&>` send an output elsewhere
            (None, '&') if f.raw.ends_with('>') || next == Some('>') => add(f, "&", "&"),
            (None, '|') if f.raw.ends_with('>') => add(f, "|", "|"),
            (None, '|') if next != Some('|') => {
                if next == Some('&') {
                    i += 1;
                }
                f.after = end(f, inner, &mut out);
            }
            (None, ';' | '&' | '|' | '\n') => {
                // a pipe goes on in the next line
                if c != '\n' || !f.words.trim().is_empty() {
                    end(f, inner, &mut out);
                }
            }
            _ => add(f, &c.to_string(), &c.to_string()),
        }
    }
    for f in &mut frames {
        let inner = ['$', '`'].contains(&f.open);
        end(f, inner, &mut out);
    }
    out
}

/// The words of a simple command from its name on: without the words of the shell and the assignments
/// that stand before it.
fn named(words: &str) -> Vec<&str> {
    const BEFORE: [&str; 13] = [
        "do", "then", "else", "if", "elif", "while", "until", "!", "{", "}", "time", "exec",
        "nohup",
    ];
    let assigns = |w: &str| {
        let name = w.split_once('=').map_or("", |(n, _)| n);
        !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_')
    };
    let before = |w: &&str| BEFORE.contains(w) || assigns(w);
    words.split_whitespace().skip_while(before).collect()
}

/// The `tf` calls of the shell line `cmd`: a simple command whose first word is `tf` or a path that
/// ends in `/tf`. What stands in quotes, in a comment and in a here-document is no command, but
/// `$(...)` is one, in double quotes too.
pub fn tf_calls(cmd: &str) -> Calls {
    /// Commands that say nothing, or only part what the others say.
    const QUIET: [&str; 14] = [
        "cd", "echo", "printf", "for", "done", "fi", "true", ":", "export", "set", "sleep", "wait",
        "mkdir", "read",
    ];
    let all = commands(cmd);
    let is_tf = |s: &Simple| {
        let first = named(&s.words).first().copied();
        let first = first.map(|w| w.trim_matches(['"', '\'']));
        first.is_some_and(|w| w == "tf" || w.ends_with("/tf"))
    };
    let to_file = |s: &Simple| {
        let mut words = s.words.split_whitespace();
        words.any(|w| w.trim_start_matches('1').starts_with('>') && !w.contains(">&"))
    };
    // the call each command is a part of: `tf` itself, and what reads its output
    let mut call: Vec<Option<usize>> = Vec::new();
    for (i, s) in all.iter().enumerate() {
        let of = s.after.and_then(|a| call[a]);
        call.push(of.or(is_tf(s).then_some(i)));
    }
    // what is piped on writes to the next command
    let piped: Vec<usize> = all.iter().filter_map(|s| s.after).collect();
    let mixed = all.iter().enumerate().any(|(i, s)| {
        let quiet = named(&s.words).first().is_none_or(|w| QUIET.contains(w));
        call[i].is_none() && !piped.contains(&i) && !s.inner && !quiet && !to_file(s)
    });
    let mut starts: Vec<usize> = (0..all.len()).filter(|i| call[*i] == Some(*i)).collect();
    starts.sort_by_key(|i| all[*i].start);
    let text = |of: usize| {
        let parts = (0..all.len()).filter(|i| call[*i] == Some(of));
        let parts = parts.map(|i| {
            // the words before the name are no part of the call
            let name = named(&all[i].words).first().copied().filter(|_| i == of);
            let skip = name.map_or(0, |n| n.as_ptr() as usize - all[i].words.as_ptr() as usize);
            let skip = all[i].words[..skip].chars().count();
            let raw: String = all[i].raw.chars().skip(skip).collect();
            raw.split_whitespace().collect::<Vec<_>>().join(" ")
        });
        parts.collect::<Vec<_>>().join(" | ")
    };
    Calls {
        calls: starts.into_iter().map(text).collect(),
        mixed,
    }
}

/// The unix time of `2026-10-18T11:00:01.123Z`.
fn unix(s: &str) -> Option<u64> {
    let n = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let (y, m, d) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    // the days since 1970-01-01 of a civil date; the year starts in march
    let y = if m <= 2 { y - 1 } else { y };
    let day = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let days = y * 365 + y / 4 - y / 100 + y / 400 + day - 719_468;
    let secs = days * 86_400 + n(11, 13)? * 3600 + n(14, 16)? * 60 + n(17, 19)?;
    u64::try_from(secs).ok()
}

/// What stands between `<name>` and `</name>`.
fn inside<'a>(s: &'a str, name: &str) -> Option<&'a str> {
    let rest = s.split_once(&format!("<{name}>"))?.1;
    Some(rest.split_once(&format!("</{name}>"))?.0)
}

/// A prompt as the owner typed it: a command comes as `<command-name>/tf</command-name>` with its
/// words beside it. None for what is no prompt.
fn typed(s: &str) -> Option<String> {
    let s = s.trim();
    if s.is_empty() || s.starts_with("<ide_") || s.starts_with("<local-command") {
        return None;
    }
    if s.starts_with("<command-") {
        let name = inside(s, "command-name")?.trim();
        let args = inside(s, "command-args").unwrap_or("").trim();
        return Some(format!("{name} {args}").trim().to_string());
    }
    Some(s.to_string())
}

/// The texts of a content: a string, or a list of blocks.
fn texts(content: &Value) -> Vec<&str> {
    match content {
        Value::String(s) => vec![s],
        Value::Array(blocks) => {
            let of = blocks.iter().filter(|b| b["type"] == "text");
            of.filter_map(|b| b["text"].as_str()).collect()
        }
        _ => Vec::new(),
    }
}

/// What a reading gives: what was said, what was used, the skills, and the questions to the index of the code.
pub type Reading = (Vec<Entry>, Vec<Usage>, Vec<SkillUse>, Vec<CodeUse>);

/// How far the transcript of a session was read.
#[derive(Default)]
struct Tail {
    path: PathBuf,
    /// The bytes that were read, up to the end of a line.
    offset: u64,
    /// The place of the last entry it gave.
    last: Option<u64>,
    /// The plans that wait for a decision: the id of the tool call and the text, if it has one.
    plans: HashMap<String, String>,
    /// The `tf` calls that wait for their output, each with the goal of the agent and its time, by the id
    /// of the tool call.
    calls: HashMap<String, (String, Calls, u64)>,
    /// The questions to the index of the code on the line that is read.
    code: Vec<CodeUse>,
    /// The command the owner typed last, until the text of its skill follows.
    command: String,
    planning: bool,
    /// The time of the last line, and whether the agent rests since: its turn is over.
    seen: u64,
    rests: bool,
    /// The answer of the model that was read last; its next line may say more of it.
    answer: Usage,
    /// The time the agent worked since that answer.
    secs: u64,
    /// The time, the place and the mode of every answer: a subagent works beside one of them.
    marks: Vec<(u64, u64, bool)>,
    /// How far the transcript of each subagent was read.
    subagents: HashMap<PathBuf, u64>,
}

/// The whole lines of the file `path` after `offset`, each with its place; the last line may be
/// half written.
fn lines_after(path: &Path, offset: u64) -> std::io::Result<Vec<(u64, u64, Value)>> {
    let mut file = File::open(path)?;
    file.seek(SeekFrom::Start(offset))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    let whole = bytes.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
    let mut at = offset;
    let lines = bytes[..whole].split_inclusive(|b| *b == b'\n').map(|l| {
        let start = at;
        at += l.len() as u64;
        (start, at, serde_json::from_slice(l).unwrap_or(Value::Null))
    });
    Ok(lines.collect())
}

/// Every file below `dir` that is a transcript.
fn transcripts(dir: &Path) -> Vec<PathBuf> {
    let all = fs::read_dir(dir).into_iter().flatten().flatten();
    let mut out: Vec<PathBuf> = Vec::new();
    for path in all.map(|d| d.path()) {
        if path.is_dir() {
            out.extend(transcripts(&path));
        } else if path.extension().is_some_and(|e| e == "jsonl") {
            out.push(path);
        }
    }
    out.sort();
    out
}

impl Tail {
    /// Follows what the line says of the work: the mode, the time, the tokens. `said` is what it
    /// gives to the log. Returns the answer of the model it is a line of, as far as it is known.
    fn used(
        &mut self,
        v: &Value,
        at: u64,
        pos: u64,
        said: &[(Kind, String, String)],
    ) -> Option<Usage> {
        // a subagent of an older Claude Code: its tokens, not its time
        if v["isSidechain"] == true {
            let of = Usage::of(v)?;
            let planning = self.planning;
            return Some(Usage {
                pos,
                planning,
                ..of
            });
        }
        let kind = v["type"].as_str().unwrap_or("");
        let owner = said
            .iter()
            .any(|(k, ..)| matches!(k, Kind::Owner | Kind::Answer | Kind::Plan));
        if at > 0 {
            // the time the owner needed, and the one between two turns, is no work
            if self.seen > 0 && !self.rests && !owner {
                self.secs += at.saturating_sub(self.seen);
            }
            self.seen = self.seen.max(at);
        }
        let content = &v["message"]["content"];
        if ["user", "assistant"].contains(&kind) {
            let stop = &v["message"]["stop_reason"];
            let stopped = texts(content)
                .iter()
                .any(|t| t.starts_with("[Request interrupted"));
            self.rests = stop == "end_turn" || stop == "stop_sequence" || stopped;
        }
        let usage = (kind == "assistant").then(|| Usage::of(v)).flatten();
        let usage = usage.map(|of| {
            if of.id != self.answer.id {
                self.answer = Usage::default();
                self.marks.push((at, pos, self.planning));
            }
            // the first line of an answer has its place and its mode
            let first = self.answer.id.is_empty();
            let (pos, planning) = match first {
                true => (pos, self.planning),
                false => (self.answer.pos, self.answer.planning),
            };
            let secs = self.answer.secs + std::mem::take(&mut self.secs);
            self.answer = Usage {
                pos,
                planning,
                secs,
                ..of
            };
            self.answer.clone()
        });
        let mode = v["attachment"]["type"]
            .as_str()
            .filter(|_| kind == "attachment");
        if let Some(mode) = mode.filter(|m| m.starts_with("plan_mode")) {
            self.planning = mode != "plan_mode_exit";
        }
        if said
            .iter()
            .any(|(k, head, _)| *k == Kind::Plan && head == "approved")
        {
            self.planning = false;
        }
        usage
    }

    /// The skills the line says were used. A command is one when the text of its skill follows; the text of a
    /// skill alone is none, for Claude Code repeats it after the conversation was made short.
    fn uses(&mut self, v: &Value, pos: u64) -> Vec<SkillUse> {
        if ["isSidechain", "isCompactSummary"]
            .iter()
            .any(|k| v[*k] == true)
        {
            return Vec::new();
        }
        let content = &v["message"]["content"];
        let one = |id: &str, skill: &str| SkillUse {
            id: id.into(),
            pos,
            skill: skill.into(),
        };
        match v["type"].as_str().unwrap_or("") {
            "assistant" => {
                self.command.clear();
                let blocks = content.as_array().into_iter().flatten();
                let calls = blocks.filter(|b| b["type"] == "tool_use");
                let of = |b: &Value| {
                    let input = &b["input"];
                    let skill = match b["name"].as_str()? {
                        "Skill" => input["skill"].as_str()?,
                        "Read" => custom_file(input["file_path"].as_str()?)?,
                        _ => return None,
                    };
                    Some(one(b["id"].as_str()?, skill.trim_start_matches('/')))
                };
                calls.filter_map(of).collect()
            }
            "user" => {
                let mut out = Vec::new();
                for text in texts(content) {
                    if let Some(name) = inside(text, "command-name") {
                        self.command = name.trim().trim_start_matches('/').to_string();
                    }
                    let from = text.trim_start();
                    let from = from.strip_prefix("Base directory for this skill:");
                    let from = from.and_then(|t| t.lines().next()).map(folder_name);
                    // the skill `<name>` of a plugin is typed as `<plugin>:<name>`
                    let own = self.command.rsplit(':').next();
                    if from.is_some() && from == own.filter(|n| !n.is_empty()) {
                        out.push(one(
                            &format!("typed {pos}"),
                            &std::mem::take(&mut self.command),
                        ));
                    }
                }
                out
            }
            _ => Vec::new(),
        }
    }

    /// What the subagents of the session used since the last reading, in the mode the session was in
    /// then. Their time is the one of the session, which waits for them or works beside them.
    fn used_by_subagents(&mut self) -> Vec<Usage> {
        let mut out = Vec::new();
        for path in transcripts(&self.path.with_extension("").join("subagents")) {
            let offset = self.subagents.get(&path).copied().unwrap_or(0);
            let len = fs::metadata(&path).map_or(0, |m| m.len());
            if len <= offset {
                continue;
            }
            let lines = lines_after(&path, offset).unwrap_or_default();
            for (_, _, v) in &lines {
                let of = Some(v)
                    .filter(|v| v["type"] == "assistant")
                    .and_then(Usage::of);
                let at = v["timestamp"].as_str().and_then(unix).unwrap_or(0);
                let beside = self.marks.partition_point(|m| m.0 <= at).max(1) - 1;
                if let (Some(of), Some(&(_, pos, planning))) = (of, self.marks.get(beside)) {
                    out.push(Usage {
                        pos,
                        planning,
                        ..of
                    });
                }
            }
            if let Some(l) = lines.last() {
                self.subagents.insert(path, l.1);
            }
        }
        out
    }

    /// The entries of one line: what kind, the head and the text of each.
    fn said(&mut self, v: &Value) -> Vec<(Kind, String, String)> {
        if ["isSidechain", "isMeta", "isCompactSummary"]
            .iter()
            .any(|k| v[*k] == true)
        {
            return Vec::new();
        }
        let content = &v["message"]["content"];
        let owner = |s: &str| typed(s).map(|t| (Kind::Owner, String::new(), t));
        match v["type"].as_str().unwrap_or("") {
            "assistant" if v["isApiErrorMessage"] != true => {
                for b in content.as_array().into_iter().flatten() {
                    if b["type"] == "tool_use" && b["name"] == "ExitPlanMode" {
                        let id = b["id"].as_str().unwrap_or("").to_string();
                        let plan = b["input"]["plan"].as_str().unwrap_or("").to_string();
                        self.plans.insert(id, plan);
                    }
                    let command = b["input"]["command"].as_str().unwrap_or("");
                    if b["type"] == "tool_use" && b["name"] == "Bash" {
                        let calls = tf_calls(command);
                        if !calls.calls.is_empty() {
                            let id = b["id"].as_str().unwrap_or("").to_string();
                            let goal = b["input"]["description"].as_str().unwrap_or("");
                            let at = v["timestamp"].as_str().and_then(unix).unwrap_or(0);
                            self.calls.insert(id, (goal.trim().to_string(), calls, at));
                        }
                    }
                }
                let said = texts(content).into_iter().map(str::trim);
                said.filter(|t| !t.is_empty())
                    .map(|t| (Kind::Agent, String::new(), t.to_string()))
                    .collect()
            }
            // a message the owner sent while the agent worked
            "attachment" => {
                let a = &v["attachment"];
                let own = a["type"] == "queued_command" && a["origin"]["kind"] == "human";
                let said = texts(&a["prompt"]).into_iter().filter(|_| own);
                said.filter_map(owner).collect()
            }
            "user" => {
                let results = content.as_array().into_iter().flatten();
                let mut results = results.filter(|b| b["type"] == "tool_result").peekable();
                if results.peek().is_some() {
                    return results.flat_map(|b| self.decided(v, b)).collect();
                }
                // the prompt of an agent the live started has no origin
                let own = v["origin"]["kind"] == "human"
                    || v["origin"].is_null() && v["entrypoint"] == "sdk-cli";
                let said = texts(content).into_iter().filter(|_| own);
                said.filter_map(owner).collect()
            }
            _ => Vec::new(),
        }
    }

    /// The result of a tool, when it is an answer or a decision of the owner, or the output of `tf`.
    fn decided(&mut self, v: &Value, block: &Value) -> Vec<(Kind, String, String)> {
        if let Some(answers) = v["toolUseResult"]["answers"].as_object() {
            let said = answers.iter().filter_map(|(q, a)| Some((q, a.as_str()?)));
            return said
                .map(|(q, a)| (Kind::Answer, q.clone(), a.to_string()))
                .collect();
        }
        let id = block["tool_use_id"].as_str().unwrap_or("");
        if let Some((goal, calls, asked)) = self.calls.remove(id) {
            // what the model got, not what the command wrote: this is what costs tokens
            let output = texts(&block["content"]).join("\n");
            let size = output.chars().count();
            let head = tf_head(&goal, &calls, size);
            let at = v["timestamp"].as_str().and_then(unix).unwrap_or(0);
            let secs = at.saturating_sub(asked);
            let code = calls.calls.iter().filter_map(|c| code_command(c));
            self.code
                .extend(code.enumerate().map(|(i, command)| CodeUse {
                    id: format!("{id} {i}"),
                    pos: 0,
                    command: command.into(),
                    secs: if i == 0 { secs } else { 0 },
                    size: if i == 0 { size as u64 } else { 0 },
                }));
            let output = if calls.mixed { String::new() } else { output };
            return vec![(Kind::Tf, head, output)];
        }
        let Some(text) = self.plans.remove(id) else {
            return Vec::new();
        };
        if block["is_error"] != true {
            let plan = v["toolUseResult"]["plan"].as_str().unwrap_or(&text);
            return vec![(Kind::Plan, "approved".into(), plan.to_string())];
        }
        // the words of the owner: from the page (`hook::decision`), or from the terminal
        let why = texts(&block["content"]).join("\n");
        let marks = [
            crate::hook::KEEP_WORDS,
            crate::hook::CHANGED_WORDS,
            crate::hook::ADDED_WORDS,
            "the user said:\n",
        ];
        let words = marks
            .iter()
            .find_map(|m| Some(why.split_once(m)?.1.trim().to_string()));
        let saved = why.contains(crate::hook::SAVED);
        let head = if saved { "saved" } else { "not approved" };
        let mut out = vec![(Kind::Plan, head.into(), text)];
        out.extend(words.map(|w| (Kind::Owner, String::new(), w)));
        out
    }

    /// What the whole lines that were added since the last reading say. A file that got shorter is
    /// another file: it is read from the start.
    fn read(&mut self) -> std::io::Result<Reading> {
        let len = fs::metadata(&self.path)?.len();
        if len < self.offset {
            *self = Tail::of(std::mem::take(&mut self.path));
        }
        if len == self.offset {
            return Ok(Reading::default());
        }
        let (mut out, mut used, mut skills, mut code) = Reading::default();
        for (start, end, v) in lines_after(&self.path, self.offset)? {
            self.offset = end;
            let at = v["timestamp"].as_str().and_then(unix).unwrap_or(0);
            let said = self.said(&v);
            skills.extend(self.uses(&v, start * PER_LINE));
            let pos = start * PER_LINE;
            code.extend(self.code.drain(..).map(|c| CodeUse { pos, ..c }));
            if let Some(u) = self.used(&v, at, start * PER_LINE, &said) {
                used.retain(|x: &Usage| x.id != u.id);
                used.push(u);
            }
            let said = said.into_iter().take(PER_LINE as usize);
            out.extend(said.enumerate().map(|(i, (kind, head, text))| Entry {
                pos: start * PER_LINE + i as u64,
                at,
                kind,
                head,
                text,
            }));
        }
        used.extend(self.used_by_subagents());
        self.last = out.last().map(|e| e.pos).or(self.last);
        Ok((out, used, skills, code))
    }

    fn of(path: PathBuf) -> Tail {
        Tail {
            path,
            ..Tail::default()
        }
    }
}

/// The transcript of the session `claude` below `projects`, whatever folder it was started in.
fn find(projects: &Path, claude: &str) -> Option<PathBuf> {
    let name = format!("{claude}.jsonl");
    let dirs = fs::read_dir(projects).ok()?.flatten();
    let mut found: Vec<PathBuf> = dirs
        .map(|d| d.path().join(&name))
        .filter(|p| p.is_file())
        .collect();
    found.sort();
    found.into_iter().next()
}

/// The folder the session `claude` was started in, as its transcript says; Claude Code finds a
/// session only from there. None when there is no transcript, or the folder is gone.
pub fn folder(home: &Path, claude: &str) -> Option<PathBuf> {
    let file = File::open(find(&home.join(PROJECTS), claude)?).ok()?;
    let lines = BufReader::new(file).lines().map_while(Result::ok);
    let mut said = lines.filter_map(|l| {
        let v: Value = serde_json::from_str(&l).ok()?;
        Some(PathBuf::from(v["cwd"].as_str()?))
    });
    said.next().filter(|p| p.is_dir())
}

/// The most of the end of a transcript that is read for its last answer.
const LAST: u64 = 512 * 1024;

/// The short name (`price::name`) of the model that gave the last answer of the session `claude`; None
/// when it gave none yet, or none near the end of its transcript. The words of a subagent are not its own.
pub fn model(home: &Path, claude: &str) -> Option<String> {
    let mut file = File::open(find(&home.join(PROJECTS), claude)?).ok()?;
    let long = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start(long.saturating_sub(LAST))).ok()?;
    let mut end = Vec::new();
    file.read_to_end(&mut end).ok()?;
    let mut lines = end.rsplit(|b| *b == b'\n');
    lines.find_map(|l| {
        let v: Value = serde_json::from_slice(l).ok()?;
        let own = v["type"] == "assistant" && v["isSidechain"] != true;
        let name = v["message"]["model"]
            .as_str()
            .filter(|m| own && !m.starts_with('<'))?;
        Some(price::name(name).to_string())
    })
}

/// Where Claude Code keeps the transcripts, below the home.
const PROJECTS: &str = ".claude/projects";

/// The reader of the transcripts of a home.
pub struct Reader {
    projects: PathBuf,
    tails: HashMap<String, Tail>,
}

impl Reader {
    pub fn new(home: &Path) -> Reader {
        Reader {
            projects: home.join(PROJECTS),
            tails: HashMap::new(),
        }
    }

    /// Whether there is a transcript of the session, as of the last reading.
    pub fn has(&self, claude: &str) -> bool {
        self.tails.contains_key(claude)
    }

    /// What the session `claude` said and used since the last reading; `last` is the place of the last
    /// entry that is kept of it. The first reading of this reader is of the whole transcript, and so
    /// is the one after its log was dropped: the places are the same at every reading, so what is
    /// kept already is only written again.
    pub fn read(&mut self, claude: &str, last: Option<u64>) -> Reading {
        if self.tails.get(claude).is_none_or(|t| last < t.last) {
            let Some(path) = find(&self.projects, claude) else {
                return Reading::default();
            };
            self.tails.insert(claude.to_string(), Tail::of(path));
        }
        let read = self.tails.get_mut(claude).map(Tail::read);
        match read {
            Some(Ok(read)) => read,
            // the file is gone, or cannot be read: it is looked for again
            _ => {
                self.tails.remove(claude);
                Reading::default()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    const ID: &str = "d746a8bc-01a1-4548-94b5-e74de1e25e00";

    struct Home(PathBuf);

    impl Home {
        fn new(name: &str) -> Home {
            let dir = std::env::temp_dir().join(format!("tf-log-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(dir.join(".claude/projects/-p")).unwrap();
            Home(dir)
        }

        fn add(&self, text: &str) {
            let file = self.0.join(format!(".claude/projects/-p/{ID}.jsonl"));
            let file = fs::OpenOptions::new().create(true).append(true).open(file);
            file.unwrap().write_all(text.as_bytes()).unwrap();
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn line(v: Value) -> String {
        let mut v = v;
        v["timestamp"] = "2026-10-18T11:00:01.500Z".into();
        format!("{v}\n")
    }

    fn owner(text: &str) -> String {
        line(json!({"type": "user", "origin": {"kind": "human"}, "message": {"content": text}}))
    }

    #[test]
    fn the_questions_to_the_index_are_counted_with_their_time_and_output() {
        let home = Home::new("code");
        let ask = |id: &str, command: &str, at: &str| {
            let input = json!({"command": command, "description": "x"});
            let call = json!({"type": "tool_use", "id": id, "name": "Bash", "input": input});
            format!(
                "{}\n",
                json!({"type": "assistant", "timestamp": at, "message": {"content": [call]}})
            )
        };
        home.add(&ask(
            "a",
            "tf code explore 'x' && tf code callers y | head; tf list",
            "2026-10-18T11:00:00Z",
        ));
        home.add(&ask("b", "tf code", "2026-10-18T11:00:00Z"));
        home.add(&ask("c", "tf skills", "2026-10-18T11:00:00Z"));
        let mut reader = Reader::new(&home.0);
        assert!(reader.read(ID, None).3.is_empty(), "no output yet");
        for id in ["a", "b", "c"] {
            let of = json!({"type": "tool_result", "tool_use_id": id, "content": "four"});
            home.add(&line(json!({"type": "user", "message": {"content": [of]}})));
        }
        let code = reader.read(ID, None).3;
        let of = code
            .iter()
            .map(|c| (c.id.as_str(), c.command.as_str(), c.secs, c.size));
        assert_eq!(
            of.collect::<Vec<_>>(),
            [
                ("a 0", "explore", 1, 4),
                ("a 1", "callers", 0, 0),
                ("b 0", "guide", 1, 4)
            ]
        );
        assert!(code[0].pos > 0 && code[0].pos < code[2].pos);
        // a new reader says the same ones again
        assert_eq!(Reader::new(&home.0).read(ID, None).3, code);
    }

    fn brief(entries: &[Entry]) -> Vec<String> {
        let of = entries.iter();
        of.map(|e| format!("{}|{}|{}", e.kind.name(), e.head, e.text))
            .collect()
    }

    #[test]
    fn a_skill_is_used_when_it_is_called_typed_or_read_and_not_when_its_text_is_repeated() {
        let h = Home::new("skills");
        let text = |t: &str| {
            line(
                json!({"type": "user", "isMeta": true, "message": {"content": [{"type": "text", "text": t}]}}),
            )
        };
        let call = |id: &str, name: &str, input: Value| {
            line(
                json!({"type": "assistant", "attributionSkill": "tf-task", "message": {"id": id, "usage": {"output_tokens": 1},
                "content": [{"type": "tool_use", "id": id, "name": name, "input": input}]}}),
            )
        };
        let typed = |name: &str| {
            owner(&format!(
                "<command-name>/{name}</command-name>\n<command-args>1</command-args>"
            ))
        };
        let base = |name: &str| {
            text(&format!(
                "Base directory for this skill: /h/.claude/skills/{name}\n\n# text"
            ))
        };
        h.add(&typed("tf"));
        h.add(&base("tf"));
        // a command that is no skill, and the texts of a conversation that was made short
        h.add(&typed("compact"));
        h.add(&base("tf"));
        h.add(&base("tf-task"));
        h.add(&call("a", "Skill", json!({"skill": "tf-task"})));
        h.add(&base("tf-task"));
        h.add(&typed("tools:run"));
        h.add(&base("run"));
        h.add(&call(
            "b",
            "Read",
            json!({"file_path": "/h/dev/.claude/skills/tf-dev-mr/SKILL.md"}),
        ));
        h.add(&call(
            "c",
            "Read",
            json!({"file_path": "/h/dev/.claude/skills/other/SKILL.md"}),
        ));
        let (_, used, skills, _) = Reader::new(&h.0).read(ID, None);
        let names: Vec<&str> = skills.iter().map(|s| s.skill.as_str()).collect();
        assert_eq!(names, ["tf", "tf-task", "tools:run", "tf-dev-mr"]);
        assert!(used.iter().all(|u| u.skill == "tf-task") && used.len() == 3);
    }

    #[test]
    fn the_model_of_a_session_is_the_one_of_its_own_last_answer() {
        let home = std::env::temp_dir().join(format!("tf-model-{}", std::process::id()));
        let dir = home.join(PROJECTS).join("-p");
        fs::create_dir_all(&dir).unwrap();
        let said = |model: &str, side: bool| {
            json!({"type": "assistant", "isSidechain": side, "message": {"model": model}})
                .to_string()
        };
        let runs = |lines: &[String]| {
            fs::write(dir.join("s.jsonl"), lines.join("\n") + "\n").unwrap();
            model(&home, "s")
        };
        let (opus, fable) = (
            said("claude-opus-5-6", false),
            said("claude-fable-5-2", false),
        );
        assert_eq!(model(&home, "s"), None);
        assert_eq!(runs(&[json!({"type": "user"}).to_string()]), None);
        let last = [
            opus.clone(),
            fable,
            said("claude-haiku-5-5", true),
            said("<synthetic>", false),
        ];
        assert_eq!(runs(&last).as_deref(), Some("fable-5-2"));
        // only the end of a long one is read
        let long = json!({"type": "user", "text": "x".repeat(LAST as usize)}).to_string();
        assert_eq!(runs(&[opus.clone(), long.clone()]), None);
        assert_eq!(runs(&[long, opus]).as_deref(), Some("opus-5-6"));
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_time_is_read_as_unix_seconds() {
        assert_eq!(unix("2026-10-18T11:00:01.500Z"), Some(1_792_321_201));
        assert_eq!(unix("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(unix("2028-02-29T00:00:00Z"), Some(1_835_395_200));
        assert_eq!(unix("soon"), None);
    }

    #[test]
    fn only_what_the_owner_and_the_agent_said_is_taken() {
        let h = Home::new("kinds");
        h.add("not json\n");
        h.add(&owner(
            "<command-message>tf</command-message>\n<command-name>/tf</command-name>\n<command-args>do it</command-args>",
        ));
        for v in [
            json!({"type": "user", "isMeta": true, "origin": {"kind": "human"}, "message": {"content": "a skill"}}),
            json!({"type": "user", "isCompactSummary": true, "origin": {"kind": "human"}, "message": {"content": "a summary"}}),
            json!({"type": "user", "origin": {"kind": "task-notification"}, "message": {"content": "<task-notification>"}}),
            json!({"type": "user", "rowSource": "local", "entrypoint": "cli", "message": {"content": "<command-name>/login</command-name>"}}),
            json!({"type": "assistant", "isSidechain": true, "message": {"content": [{"type": "text", "text": "a subagent"}]}}),
            json!({"type": "system", "content": "x"}),
        ] {
            h.add(&line(v));
        }
        h.add(&line(json!({"type": "assistant", "message": {"content": [
            {"type": "thinking", "thinking": "hm"}, {"type": "text", "text": "I look."},
            {"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": "ls"}}]}})));
        h.add(&line(
            json!({"type": "user", "toolUseResult": {"stdout": "secret"}, "message": {"content": [
            {"type": "tool_result", "tool_use_id": "t1", "content": "secret"}]}}),
        ));
        h.add(&line(json!({"type": "attachment", "attachment": {"type": "queued_command", "prompt": "one more", "origin": {"kind": "human"}}})));
        h.add(&line(json!({"type": "attachment", "attachment": {"type": "queued_command", "prompt": "an agent", "origin": {"kind": "peer"}}})));
        h.add(&line(json!({"type": "user", "toolUseResult": {"answers": {"Which?": "this", "Now?": "yes"}}, "message": {"content": [
            {"type": "tool_result", "tool_use_id": "t2", "content": "answered"}]}})));
        let exit = |id: &str| {
            line(json!({"type": "assistant", "message": {"content": [
                {"type": "tool_use", "id": id, "name": "ExitPlanMode", "input": {}}]}}))
        };
        h.add(&exit("t3"));
        let keep = format!("no.{}smaller", crate::hook::KEEP_WORDS);
        h.add(&line(
            json!({"type": "user", "toolUseResult": "Error", "message": {"content": [
            {"type": "tool_result", "is_error": true, "tool_use_id": "t3", "content": keep}]}}),
        ));
        h.add(&exit("t4"));
        h.add(&line(
            json!({"type": "user", "toolUseResult": {"plan": "# do"}, "message": {"content": [
            {"type": "tool_result", "tool_use_id": "t4", "content": "approved"}]}}),
        ));
        h.add(&line(
            json!({"type": "user", "entrypoint": "sdk-cli", "message": {"content": "a play"}}),
        ));
        let got = Reader::new(&h.0).read(ID, None).0;
        assert_eq!(
            brief(&got),
            [
                "owner||/tf do it",
                "agent||I look.",
                "owner||one more",
                "answer|Which?|this",
                "answer|Now?|yes",
                "plan|not approved|",
                "owner||smaller",
                "plan|approved|# do",
                "owner||a play",
            ]
        );
        assert!(got.iter().all(|e| e.at == 1_792_321_201));
        assert!(got.windows(2).all(|w| w[0].pos < w[1].pos));
    }

    #[test]
    fn it_reads_on_from_where_it_was_and_waits_for_the_end_of_a_line() {
        let h = Home::new("tail");
        let mut reader = Reader::new(&h.0);
        let mut read = |last| reader.read(ID, last).0;
        // no transcript yet
        assert!(read(None).is_empty());
        h.add(&owner("one"));
        let one = read(None);
        assert_eq!(brief(&one), ["owner||one"]);
        let last = one.last().map(|e| e.pos);
        assert!(read(last).is_empty());
        let two = owner("two");
        let (a, b) = two.split_at(20);
        h.add(a);
        assert!(read(last).is_empty());
        h.add(b);
        let more = read(last);
        assert_eq!(brief(&more), ["owner||two"]);
        // a new reader gives all of it again, with the same places
        let again = Reader::new(&h.0).read(ID, last).0;
        assert_eq!(again, [one, more.clone()].concat());
        // the log was dropped: from the start
        assert_eq!(read(None), again);
    }

    #[test]
    fn the_calls_of_tf_are_taken_out_of_a_shell_line() {
        // the line, its calls, whether another command wrote to the output
        let cases: [(&str, &[&str], bool); 22] = [
            ("tf live --no-open", &["tf live --no-open"], false),
            ("cd /p && tf skills", &["tf skills"], false),
            (
                "git status; tf list --all | head -5",
                &["tf list --all | head -5"],
                true,
            ),
            (
                "for i in 1 2; do echo \"== $i\"; tf deps $i; done",
                &["tf deps $i"],
                false,
            ),
            ("A=1 B='x y' tf plan list 1", &["tf plan list 1"], false),
            (
                "\"$HOME/.tf/bin/tf\" roots 2>&1",
                &["\"$HOME/.tf/bin/tf\" roots 2>&1"],
                false,
            ),
            ("echo \"now $(tf roots)\"", &["tf roots"], false),
            ("ids=$(tf list -i); git show $ids", &["tf list -i"], true),
            (
                "tf list --id $(cat x) --full",
                &["tf list --id $(…) --full"],
                false,
            ),
            ("cat <<'EOF' | sort\nx\nEOF\ntf tags", &["tf tags"], true),
            (
                "tf plan add 1 'a; b' -d - <<'EOF' | head -1\ntf x\nEOF",
                &["tf plan add 1 'a; b' -d - | head -1"],
                false,
            ),
            ("cat a.md | tf new x -d -", &["tf new x -d -"], false),
            (
                "# don't\ntf tags # it's here\ntf roots",
                &["tf tags", "tf roots"],
                false,
            ),
            (
                "cat > a <<EOF\ntf live\nEOF\ntf skills",
                &["tf skills"],
                false,
            ),
            (
                "(tf list 2>&1 | head -20); ls",
                &["tf list 2>&1 | head -20"],
                true,
            ),
            ("tf new a \\\n  -t b", &["tf new a -t b"], false),
            ("python3 - <<'E'\nx\nE\ntf done 1", &["tf done 1"], true),
            ("grep -n 'x; tf live' a.md", &[], true),
            ("echo \"a; tf live\"", &[], false),
            ("cargo run -- tf", &[], true),
            ("ls tf; tfx; ./tf.sh", &[], true),
            ("", &[], false),
        ];
        for (line, calls, mixed) in cases {
            let got = tf_calls(line);
            assert_eq!(got.calls, calls, "{line}");
            assert_eq!(got.mixed, mixed, "{line}");
        }
    }

    #[test]
    fn the_tf_calls_are_in_the_log_with_their_goal_and_what_the_model_got() {
        let h = Home::new("tf");
        let call = |id: &str, command: &str| {
            line(json!({"type": "assistant", "message": {"content": [
                {"type": "tool_use", "id": id, "name": "Bash",
                    "input": {"command": command, "description": "See what is there"}}]}}))
        };
        let result = |id: &str, text: &str| {
            line(
                json!({"type": "user", "toolUseResult": {"stdout": "all of it"}, "message":
                {"content": [{"type": "tool_result", "tool_use_id": id, "content": text}]}}),
            )
        };
        h.add(&(call("t1", "cd p; tf skills") + &call("t2", "ls") + &call("t3", "ls; tf roots")));
        h.add(&(result("t2", "secret") + &result("t1", "a skill") + &result("t3", "secret")));
        let got = Reader::new(&h.0).read(ID, None).0;
        let of: Vec<Value> = got.iter().map(Entry::json).collect();
        assert_eq!(of.len(), 2);
        assert_eq!(of[0]["text"], "a skill");
        let what = explain::explain("tf skills");
        assert_eq!(
            of[0]["tf"],
            json!({"goal": "See what is there", "mixed": false, "size": 7,
                "calls": [{"line": "tf skills", "what": what}]})
        );
        // the output of a mixed line is not kept, only how long it was
        assert_eq!(
            (&of[1]["text"], &of[1]["tf"]["size"]),
            (&"".into(), &6.into())
        );
        assert_eq!(of[1]["tf"]["mixed"], true);
    }

    #[test]
    fn the_tokens_and_the_time_of_the_agent_are_counted_by_mode() {
        let h = Home::new("usage");
        let at = |min: u64, sec: u64, v: Value| {
            let mut v = v;
            v["timestamp"] = format!("2026-10-18T11:{min:02}:{sec:02}.000Z").into();
            format!("{v}\n")
        };
        let said = |id: &str, stop: Option<&str>, out: u64, block: Value| {
            let model = if id == "s1" {
                "claude-new-model"
            } else {
                "claude-opus-5-6"
            };
            json!({"type": "assistant", "message": {"id": id, "model": model, "stop_reason": stop, "content": [block],
                "usage": {"input_tokens": 1, "cache_creation_input_tokens": 9,
                    "cache_read_input_tokens": 100, "output_tokens": out}}})
        };
        let text = || json!({"type": "text", "text": "x"});
        let tool = |id: &str, name: &str| json!({"type": "tool_use", "id": id, "name": name, "input": {"plan": "p"}});
        let result = |id: &str, more: Value| {
            json!({"type": "user", "toolUseResult": more, "message": {"content": [
                {"type": "tool_result", "tool_use_id": id, "content": "ok"}]}})
        };
        let prompt =
            || json!({"type": "user", "origin": {"kind": "human"}, "message": {"content": "do"}});
        h.add(&at(0, 0, prompt()));
        h.add(&at(
            0,
            0,
            json!({"type": "attachment", "attachment": {"type": "plan_mode"}}),
        ));
        // two lines of one answer are one answer, with the tokens of the last
        h.add(&at(0, 5, said("m1", None, 2, text())));
        h.add(&at(
            0,
            6,
            said("m1", Some("tool_use"), 7, tool("t1", "Read")),
        ));
        h.add(&at(0, 10, result("t1", json!({}))));
        h.add(&at(
            0,
            20,
            said("m2", Some("tool_use"), 3, tool("t2", "ExitPlanMode")),
        ));
        // the owner needs ten minutes: no work
        h.add(&at(10, 20, result("t2", json!({"plan": "p"}))));
        h.add(&at(10, 30, said("m3", Some("end_turn"), 4, text())));
        // the agent rests until something wakes it
        h.add(&at(40, 0, json!({"type": "user", "origin": {"kind": "task-notification"}, "message": {"content": "x"}})));
        h.add(&at(40, 3, said("m4", Some("end_turn"), 5, text())));
        let sub = h.0.join(format!(".claude/projects/-p/{ID}/subagents/deep"));
        fs::create_dir_all(&sub).unwrap();
        fs::write(
            sub.join("agent-1.jsonl"),
            at(0, 8, said("s1", None, 50, text())),
        )
        .unwrap();
        let mut reader = Reader::new(&h.0);
        let (said, used, _, _) = reader.read(ID, None);
        let brief: Vec<_> = used
            .iter()
            .map(|u| (u.id.as_str(), u.planning, u.secs, u.fresh, u.cached, u.out))
            .collect();
        assert_eq!(
            brief,
            [
                ("m1", true, 6, 10, 100, 7),
                ("m2", true, 14, 10, 100, 3),
                ("m3", false, 10, 10, 100, 4),
                ("m4", false, 3, 10, 100, 5),
                ("s1", true, 0, 10, 100, 50),
            ]
        );
        // the subagent has another model: each is counted under its own
        let cost: Vec<_> = used.iter().map(|u| (u.model.as_str(), u.cost)).collect();
        assert_eq!(
            cost[0],
            ("opus-5-6", Some(4_000 + 45_000 + 20_000 + 140_000))
        );
        assert_eq!(cost[4], ("new-model", None));
        assert_eq!(reader.read(ID, said.last().map(|e| e.pos)).1, []);
        // the same at every reading
        assert_eq!(Reader::new(&h.0).read(ID, None).1, used);
    }
}
