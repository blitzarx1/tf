//! The log of a Claude Code session: what the owner and the agent said, taken from the transcript
//! Claude Code writes of the session, `~/.claude/projects/<folder>/<session id>.jsonl`, a JSON on
//! each line. Only what was said is taken, and the `tf` commands the agent ran with their output: no
//! other tool call, no thinking, no subagents, nothing the program says by itself. Beside the log it
//! gives what the session used (`Usage`): the tokens, their cost and the time the agent worked. The format of
//! the file is Claude Code's own and not documented: a line that is not understood is no part of it.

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
    /// A shell command of the agent that runs `tf` (`head`) and its output as the model got it.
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
        json!({
            "pos": self.pos,
            "at": self.at,
            "kind": self.kind.name(),
            "head": self.head,
            "text": self.text,
        })
    }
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
            ..Usage::default()
        })
    }
}

/// Whether the shell line `cmd` runs `tf`: the first word of one of its simple commands is `tf` or a
/// path that ends in `/tf`. What stands in quotes and in a here-document is no command, but `$(...)`
/// is one, in double quotes too.
pub fn runs_tf(cmd: &str) -> bool {
    /// Words that stand before a command.
    const BEFORE: [&str; 12] = [
        "do", "then", "else", "if", "elif", "while", "until", "!", "{", "time", "exec", "nohup",
    ];
    let is_tf = |simple: &str| {
        let assigns = |w: &str| {
            let name = w.split_once('=').map_or("", |(n, _)| n);
            !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_')
        };
        let mut words = simple.split_whitespace();
        let first = words.find(|w| !BEFORE.contains(w) && !assigns(w));
        first.is_some_and(|w| w == "tf" || w.trim_matches(['"', '\'']).ends_with("/tf"))
    };
    // the here-documents go first: their lines are text
    let mut lines = Vec::new();
    let mut until: Option<String> = None;
    for l in cmd.lines() {
        if let Some(end) = &until {
            if l.trim() == end {
                until = None;
            }
            continue;
        }
        let doc = l.split_once("<<").filter(|(_, r)| !r.starts_with('<'));
        until = doc.and_then(|(_, r)| {
            let word = r.trim_start_matches('-').split_whitespace().next()?;
            let word = word.trim_matches(|c: char| !c.is_alphanumeric() && c != '_');
            (!word.is_empty()).then(|| word.to_string())
        });
        lines.push(l);
    }
    // the open quotes and substitutions, the innermost last
    let mut inside: Vec<char> = Vec::new();
    let mut simple = String::new();
    let text = lines.join("\n");
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let quote = inside.last().copied().filter(|q| *q != '(');
        let mut ends = false;
        match (quote, c) {
            (Some('\''), '\'') | (Some('"'), '"') => drop(inside.pop()),
            (Some('\''), _) => {}
            (_, '\\') => {
                chars.next();
                simple.push('_');
                continue;
            }
            (_, '$') if chars.peek() == Some(&'(') => {
                chars.next();
                inside.push('(');
                ends = true;
            }
            (Some(_), _) => {}
            (None, '\'' | '"') => inside.push(c),
            (None, '(') => {
                inside.push('(');
                ends = true;
            }
            (None, ')') => {
                inside.pop();
                ends = true;
            }
            (None, ';' | '&' | '|' | '\n' | '`') => ends = true,
            _ => {}
        }
        if ends {
            if is_tf(&simple) {
                return true;
            }
            simple.clear();
            // what follows in the quotes a substitution stood in is the rest of a word
            if inside.last() == Some(&'"') {
                simple.push('_');
            }
        } else {
            // a space in quotes parts no words
            let quoted = inside.last().is_some_and(|q| *q != '(');
            simple.push(if quoted && c.is_whitespace() { '_' } else { c });
        }
    }
    is_tf(&simple)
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
    /// The `tf` commands that wait for their output, by the id of the tool call.
    calls: HashMap<String, String>,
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
                    if b["type"] == "tool_use" && b["name"] == "Bash" && runs_tf(command) {
                        let id = b["id"].as_str().unwrap_or("").to_string();
                        self.calls.insert(id, command.to_string());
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
        if let Some(command) = self.calls.remove(id) {
            // what the model got, not what the command wrote: this is what costs tokens
            let output = texts(&block["content"]).join("\n");
            return vec![(Kind::Tf, command, output)];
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
        let words = [crate::hook::KEEP_WORDS, "the user said:\n"]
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
    fn read(&mut self) -> std::io::Result<(Vec<Entry>, Vec<Usage>)> {
        let len = fs::metadata(&self.path)?.len();
        if len < self.offset {
            *self = Tail::of(std::mem::take(&mut self.path));
        }
        if len == self.offset {
            return Ok((Vec::new(), Vec::new()));
        }
        let (mut out, mut used) = (Vec::new(), Vec::new());
        for (start, end, v) in lines_after(&self.path, self.offset)? {
            self.offset = end;
            let at = v["timestamp"].as_str().and_then(unix).unwrap_or(0);
            let said = self.said(&v);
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
        Ok((out, used))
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

/// The unix time the session `claude` was used last: when its transcript was written.
pub fn used(home: &Path, claude: &str) -> Option<u64> {
    let at = fs::metadata(find(&home.join(PROJECTS), claude)?).ok()?;
    let at = at.modified().ok()?.duration_since(std::time::UNIX_EPOCH);
    at.ok().map(|d| d.as_secs())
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

    /// What the session `claude` said and used since the last reading; `last` is the place of the last
    /// entry that is kept of it. The first reading of this reader is of the whole transcript, and so
    /// is the one after its log was dropped: the places are the same at every reading, so what is
    /// kept already is only written again.
    pub fn read(&mut self, claude: &str, last: Option<u64>) -> (Vec<Entry>, Vec<Usage>) {
        if self.tails.get(claude).is_none_or(|t| last < t.last) {
            let Some(path) = find(&self.projects, claude) else {
                return (Vec::new(), Vec::new());
            };
            self.tails.insert(claude.to_string(), Tail::of(path));
        }
        let read = self.tails.get_mut(claude).map(Tail::read);
        match read {
            Some(Ok(read)) => read,
            // the file is gone, or cannot be read: it is looked for again
            _ => {
                self.tails.remove(claude);
                (Vec::new(), Vec::new())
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

    fn brief(entries: &[Entry]) -> Vec<String> {
        let of = entries.iter();
        of.map(|e| format!("{}|{}|{}", e.kind.name(), e.head, e.text))
            .collect()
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
    fn a_command_line_runs_tf_when_a_command_of_it_is_tf() {
        for yes in [
            "tf live --no-open",
            "cd /p && tf skills",
            "git status; tf list --all | head",
            "for i in 1 2; do tf deps $i; done",
            "A=1 B='x y' tf plan list 1",
            "\"$HOME/.tf/bin/tf\" roots",
            "echo \"now $(tf roots)\"",
            "ids=$(tf list -i)",
            "cat <<'EOF' | sort\nx\nEOF\ntf tags",
            "tf plan add 1 'a; b' -d - <<'EOF'\ntext\nEOF",
        ] {
            assert!(runs_tf(yes), "{yes}");
        }
        for no in [
            "",
            "ls tf",
            "grep -n 'x; tf live' a.md",
            "echo \"a; tf live\"",
            "cat > a <<EOF\ntf live\nEOF",
            "cargo run -- tf",
            "git log # x",
            "tfx; ./tf.sh",
        ] {
            assert!(!runs_tf(no), "{no}");
        }
    }

    #[test]
    fn the_tf_commands_are_in_the_log_with_what_the_model_got() {
        let h = Home::new("tf");
        let call = |id: &str, command: &str| {
            line(json!({"type": "assistant", "message": {"content": [
                {"type": "tool_use", "id": id, "name": "Bash", "input": {"command": command}}]}}))
        };
        let result = |id: &str, text: &str| {
            line(
                json!({"type": "user", "toolUseResult": {"stdout": "all of it"}, "message":
                {"content": [{"type": "tool_result", "tool_use_id": id, "content": text}]}}),
            )
        };
        h.add(&(call("t1", "cd p; tf skills") + &call("t2", "ls")));
        h.add(&(result("t2", "secret") + &result("t1", "a skill")));
        let got = Reader::new(&h.0).read(ID, None).0;
        assert_eq!(brief(&got), ["tf|cd p; tf skills|a skill"]);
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
        let (said, used) = reader.read(ID, None);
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
