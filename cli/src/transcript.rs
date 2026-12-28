//! The log of a Claude Code session: what the owner and the agent said, taken from the transcript
//! Claude Code writes of the session, `~/.claude/projects/<folder>/<session id>.jsonl`, a JSON on
//! each line. Only what was said is taken: no tool calls and no output of them, no thinking, no
//! subagents, nothing the program says by itself. The format of the file is Claude Code's own and
//! not documented: a line that is not understood is no part of the log.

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
}

impl Kind {
    const ALL: [Kind; 4] = [Kind::Owner, Kind::Agent, Kind::Answer, Kind::Plan];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Owner => "owner",
            Kind::Agent => "agent",
            Kind::Answer => "answer",
            Kind::Plan => "plan",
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
}

impl Tail {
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

    /// The result of a tool, when it is an answer or a decision of the owner.
    fn decided(&mut self, v: &Value, block: &Value) -> Vec<(Kind, String, String)> {
        if let Some(answers) = v["toolUseResult"]["answers"].as_object() {
            let said = answers.iter().filter_map(|(q, a)| Some((q, a.as_str()?)));
            return said
                .map(|(q, a)| (Kind::Answer, q.clone(), a.to_string()))
                .collect();
        }
        let id = block["tool_use_id"].as_str().unwrap_or("");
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

    /// The entries of the whole lines that were added since the last reading. A file that got
    /// shorter is another file: it is read from the start.
    fn read(&mut self) -> std::io::Result<Vec<Entry>> {
        let len = fs::metadata(&self.path)?.len();
        if len < self.offset {
            (self.offset, self.last) = (0, None);
            self.plans.clear();
        }
        if len == self.offset {
            return Ok(Vec::new());
        }
        let mut file = File::open(&self.path)?;
        file.seek(SeekFrom::Start(self.offset))?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        // the last line may be half written
        let whole = bytes.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
        let mut out = Vec::new();
        for line in bytes[..whole].split_inclusive(|b| *b == b'\n') {
            let at_line = self.offset;
            self.offset += line.len() as u64;
            let Ok(v) = serde_json::from_slice::<Value>(line) else {
                continue;
            };
            let at = v["timestamp"].as_str().and_then(unix).unwrap_or(0);
            let said = self.said(&v).into_iter().take(PER_LINE as usize);
            out.extend(said.enumerate().map(|(i, (kind, head, text))| Entry {
                pos: at_line * PER_LINE + i as u64,
                at,
                kind,
                head,
                text,
            }));
        }
        self.last = out.last().map(|e| e.pos).or(self.last);
        Ok(out)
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

    /// What the session `claude` said since the last reading; `last` is the place of the last entry
    /// that is kept of it. When that is not the last one this reader gave (the server started
    /// again, the log was dropped) it reads on from there.
    pub fn read(&mut self, claude: &str, last: Option<u64>) -> Vec<Entry> {
        if self.tails.get(claude).is_none_or(|t| t.last != last) {
            let Some(path) = find(&self.projects, claude) else {
                return Vec::new();
            };
            let tail = Tail {
                path,
                offset: last.map_or(0, |p| p / PER_LINE),
                last,
                plans: HashMap::new(),
            };
            self.tails.insert(claude.to_string(), tail);
        }
        let read = self.tails.get_mut(claude).map(Tail::read);
        match read {
            Some(Ok(entries)) => entries,
            // the file is gone, or cannot be read: it is looked for again
            _ => {
                self.tails.remove(claude);
                Vec::new()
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
        let got = Reader::new(&h.0).read(ID, None);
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
        let mut r = Reader::new(&h.0);
        // no transcript yet
        assert!(r.read(ID, None).is_empty());
        h.add(&owner("one"));
        let one = r.read(ID, None);
        assert_eq!(brief(&one), ["owner||one"]);
        let last = one.last().map(|e| e.pos);
        assert!(r.read(ID, last).is_empty());
        let two = owner("two");
        let (a, b) = two.split_at(20);
        h.add(a);
        assert!(r.read(ID, last).is_empty());
        h.add(b);
        let more = r.read(ID, last);
        assert_eq!(brief(&more), ["owner||two"]);
        // a new reader goes on at the last entry that is kept, with the same places
        let again = Reader::new(&h.0).read(ID, last);
        assert_eq!(again, [one, more.clone()].concat());
        // the log was dropped: from the start
        assert_eq!(r.read(ID, None), again);
    }
}
