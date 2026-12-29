//! The parser of `tf.md`: a file is a preamble and a flat list of tasks. Every task keeps its
//! source lines, so a file is written back as it was read, except for the edits of a command.

use super::lexer::{lex, Kind as Line};

/// The status of a task, the word in brackets that starts its heading: how far the task is. What it
/// is, its type, is a property of its own (`Kind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pic {
    /// A task of the owner that is not prepared yet: it has no tags, the agent proposes them.
    Draft,
    Todo,
    Done,
    Rip,
    Backlog,
}

impl Pic {
    pub fn mark(self) -> &'static str {
        match self {
            Pic::Draft => "[draft]",
            Pic::Todo => "[todo]",
            Pic::Done => "[done]",
            Pic::Rip => "[rip]",
            Pic::Backlog => "[backlog]",
        }
    }

    /// The word of the state, as the cli commands name it.
    pub fn name(self) -> &'static str {
        match self {
            Pic::Draft => "draft",
            Pic::Todo => "todo",
            Pic::Done => "done",
            Pic::Rip => "rip",
            Pic::Backlog => "backlog",
        }
    }

    pub fn from_mark(s: &str) -> Option<Pic> {
        [Pic::Draft, Pic::Todo, Pic::Done, Pic::Rip, Pic::Backlog]
            .into_iter()
            .find(|p| p.mark() == s)
    }

    /// The group of the file order: open, backlog, closed. The jobs come after them
    /// (`Task::group`).
    pub fn group(self) -> u8 {
        match self {
            Pic::Draft | Pic::Todo => 0,
            Pic::Backlog => 1,
            Pic::Done | Pic::Rip => 2,
        }
    }
}

/// The type of a task, the chip `!<type>` after its id: what the task is. No status changes it. A
/// plain task has no chip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    Task,
    /// Something that works wrong: worked as a task, the root cause first.
    Bug,
    /// It is answered, not implemented.
    Question,
    /// Work that is done many times: it is always `[todo]`, and never one of the open tasks.
    Job,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Task, Kind::Bug, Kind::Question, Kind::Job];

    /// The word of the type, as the cli names it.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Task => "task",
            Kind::Bug => "bug",
            Kind::Question => "question",
            Kind::Job => "job",
        }
    }

    pub fn named(name: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.name() == name)
    }

    /// The chip of the type, without its backticks; None for a plain task.
    pub fn chip(self) -> Option<String> {
        (self != Kind::Task).then(|| format!("!{}", self.name()))
    }

    /// The group of a task of this type with the status `pic`: a job has one of its own, the last.
    pub fn group(self, pic: Pic) -> u8 {
        match self {
            Kind::Job => 3,
            _ => pic.group(),
        }
    }
}

/// How much the owner wants a task, the chip `+<level>` after its type. A task with no chip has none
/// set, and stands where a medium one does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Priority {
    High,
    Medium,
    Low,
}

impl Priority {
    pub const ALL: [Priority; 3] = [Priority::High, Priority::Medium, Priority::Low];

    pub fn name(self) -> &'static str {
        match self {
            Priority::High => "high",
            Priority::Medium => "medium",
            Priority::Low => "low",
        }
    }

    pub fn named(name: &str) -> Option<Priority> {
        Priority::ALL.into_iter().find(|p| p.name() == name)
    }

    /// The chip, without its backticks.
    pub fn chip(self) -> String {
        format!("+{}", self.name())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// 1-based line in the source.
    pub line: usize,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct Task {
    /// 1-based line of the heading in the source it was parsed from.
    pub line: usize,
    /// The lines of the task, from the heading, without trailing blank lines.
    pub lines: Vec<String>,
    pub pic: Option<Pic>,
    pub kind: Kind,
    /// None when it is not set: it counts as medium (`level`).
    pub priority: Option<Priority>,
    pub title: String,
    pub id: Option<u64>,
    pub runs: Option<u64>,
    pub tags: Vec<String>,
    pub projects: Vec<String>,
    /// The `<` chips: the tasks this one is blocked by.
    pub blocked_by: Vec<u64>,
    /// The `>` chips: the tasks this one blocks.
    pub blocking: Vec<u64>,
    /// The `^` chips: the tasks this one came from (`caused by`). They order nothing.
    pub causes: Vec<u64>,
    pub has_fold: bool,
    /// The session chip: the UUID of the agent session that closed the task, the last header line.
    pub session: Option<String>,
    /// The commit chips beside it, without their `@`: the commits of the work of a done task.
    pub commits: Vec<String>,
}

/// The hash of a commit chip: `@` and 4 to 40 hexadecimal digits, as git prints a hash.
pub fn commit_of(chip: &str) -> Option<&str> {
    let hash = chip.strip_prefix('@')?;
    let ok = (4..=40).contains(&hash.len()) && hash.bytes().all(|b| b.is_ascii_hexdigit());
    ok.then_some(hash)
}

/// Whether `s` is the shape of a session id: a UUID, `8-4-4-4-12` hexadecimal digits.
pub fn is_session_id(s: &str) -> bool {
    let parts: Vec<&str> = s.split('-').collect();
    parts.len() == 5
        && parts
            .iter()
            .zip([8, 4, 4, 4, 12])
            .all(|(p, n)| p.len() == n && p.bytes().all(|b| b.is_ascii_hexdigit()))
}

#[derive(Debug, Clone, Default)]
pub struct Document {
    /// The lines before the first heading, without trailing blank lines.
    pub preamble: Vec<String>,
    pub tasks: Vec<Task>,
    pub diagnostics: Vec<Diagnostic>,
}

impl Task {
    /// The priority it counts with.
    pub fn level(&self) -> Priority {
        self.priority.unwrap_or(Priority::Medium)
    }

    /// A mark of the whole entry as it is written: another one means that the task was changed
    /// (FNV-1a, the same in every version of the cli).
    pub fn mark(&self) -> String {
        let step = |h: u64, b: u8| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        let bytes = self.lines.iter().flat_map(|l| l.bytes().chain([b'\n']));
        format!("{:016x}", bytes.fold(0xcbf2_9ce4_8422_2325, step))
    }

    /// Parses the lines of one task; `line` is the 1-based line of its heading.
    pub fn parse(line: usize, mut lines: Vec<String>, diags: &mut Vec<Diagnostic>) -> Task {
        while lines.last().is_some_and(|l| l.trim().is_empty()) {
            lines.pop();
        }
        let heading = lines
            .first()
            .map(|l| l.trim_start_matches("## "))
            .unwrap_or("");
        let (glyph, rest) = heading.split_once(' ').unwrap_or((heading, ""));
        let pic = Pic::from_mark(glyph);
        if pic.is_none() {
            diags.push(Diagnostic {
                line,
                message: format!("unknown pic `{glyph}`"),
            });
        }
        let mut task = Task {
            line,
            pic,
            kind: Kind::Task,
            priority: None,
            title: if pic.is_some() {
                rest.to_string()
            } else {
                heading.to_string()
            },
            id: None,
            runs: None,
            tags: vec![],
            projects: vec![],
            blocked_by: vec![],
            blocking: vec![],
            causes: vec![],
            has_fold: false,
            session: None,
            commits: Vec::new(),
            lines: vec![],
        };
        // The header: the lines right under the heading that start with a backtick.
        for text in lines.iter().skip(1).take_while(|l| l.starts_with('`')) {
            for chip in text.split('`').skip(1).step_by(2) {
                task.add_chip(chip, line, diags);
            }
        }
        if task.kind == Kind::Job && pic.is_some_and(|p| p != Pic::Todo) {
            diags.push(Diagnostic {
                line,
                message: "a job is always `[todo]`".into(),
            });
        }
        if task.id.is_none() {
            diags.push(Diagnostic {
                line,
                message: "the task has no id".into(),
            });
        }
        let tokens = lex(&lines);
        let opens = tokens
            .iter()
            .filter(|t| t.kind == Line::DetailsOpen)
            .count();
        let closes = tokens
            .iter()
            .filter(|t| t.kind == Line::DetailsClose)
            .count();
        if opens != closes {
            diags.push(Diagnostic {
                line,
                message: "unbalanced `<details>`".into(),
            });
        }
        task.has_fold = opens > 0;
        task.lines = lines;
        task
    }

    /// The group of the file order: open, backlog, closed, jobs.
    pub fn group(&self) -> u8 {
        self.pic.map_or(0, |p| self.kind.group(p))
    }

    /// Todo or backlog: it holds back the tasks it blocks. A job never does.
    pub fn is_open(&self) -> bool {
        self.pic.is_some() && self.group() <= 1
    }

    pub fn header(&self) -> &[String] {
        let chips = self
            .lines
            .iter()
            .skip(1)
            .take_while(|l| l.starts_with('`'))
            .count();
        &self.lines[..(1 + chips).min(self.lines.len())]
    }

    /// The lines of the body: after the header (the lines under the heading that start with a
    /// backtick) and the blank line.
    fn body_lines(&self) -> &[String] {
        &self.lines[self.header().len()..]
    }

    /// The description: the body text up to the fold, as markdown. A code block of the format has
    /// its lines 4 columns deeper than the fence; they are moved back to the fence.
    pub fn description(&self) -> String {
        let tokens = lex(self.body_lines());
        let end = tokens
            .iter()
            .find(|t| t.kind == Line::DetailsOpen)
            .map_or(tokens.len(), |t| t.line);
        let mut out = vec![];
        let mut fence = false;
        for l in &self.body_lines()[..end] {
            if l.trim_start().starts_with("```") {
                fence = !fence;
                out.push(l.trim_start().to_string());
            } else if fence {
                out.push(l.strip_prefix("    ").unwrap_or(l).to_string());
            } else {
                out.push(l.clone());
            }
        }
        out.join("\n").trim().to_string()
    }

    /// The fields of the fold, in order: the letter (`C` or `A`) and the text with the hang of 3
    /// columns taken off.
    pub fn notes(&self) -> Vec<(char, String)> {
        let body = self.body_lines();
        let mut notes: Vec<(char, Vec<String>)> = vec![];
        let mut inside = false;
        for t in lex(body) {
            match t.kind {
                Line::DetailsOpen => inside = true,
                Line::DetailsClose => inside = false,
                _ if !inside => {}
                _ => {
                    let letter = match t.text.as_bytes() {
                        [c @ (b'C' | b'A'), b':', b' ', ..] => Some(*c as char),
                        _ => None,
                    };
                    if let Some(c) = letter {
                        notes.push((c, vec![t.text[3..].to_string()]));
                    } else if t.text.starts_with("<summary") || t.text.contains("</summary>") {
                    } else if let Some((_, text)) = notes.last_mut() {
                        text.push(t.text.strip_prefix("   ").unwrap_or(t.text).to_string());
                    }
                }
            }
        }
        notes
            .into_iter()
            .map(|(c, t)| (c, t.join("\n").trim().to_string()))
            .collect()
    }

    fn add_chip(&mut self, chip: &str, line: usize, diags: &mut Vec<Diagnostic>) {
        let number = |s: &str| s.parse::<u64>().ok();
        if let Some(id) = number(chip) {
            if self.id.is_none() {
                self.id = Some(id);
            }
        } else if let Some(n) = chip.strip_prefix('#').and_then(number) {
            self.runs = Some(n);
        } else if let Some(name) = chip.strip_prefix('!') {
            // a plain task has no chip, so `!task` is none either
            match Kind::named(name).filter(|k| *k != Kind::Task) {
                Some(k) if self.kind == Kind::Task => self.kind = k,
                Some(_) => diags.push(Diagnostic {
                    line,
                    message: format!("a second type `{chip}`"),
                }),
                None => diags.push(Diagnostic {
                    line,
                    message: format!("unknown type `{chip}`"),
                }),
            }
        } else if let Some(name) = chip.strip_prefix('+') {
            match Priority::named(name) {
                Some(p) if self.priority.is_none() => self.priority = Some(p),
                Some(_) => diags.push(Diagnostic {
                    line,
                    message: format!("a second priority `{chip}`"),
                }),
                None => diags.push(Diagnostic {
                    line,
                    message: format!("unknown priority `{chip}`"),
                }),
            }
        } else if chip.starts_with('/') {
            self.projects.push(chip.to_string());
        } else if let Some(rest) = chip.strip_prefix('<') {
            match number(rest) {
                Some(id) => self.blocked_by.push(id),
                None => diags.push(Diagnostic {
                    line,
                    message: format!("bad link `{chip}`"),
                }),
            }
        } else if let Some(rest) = chip.strip_prefix('>') {
            match number(rest) {
                Some(id) => self.blocking.push(id),
                None => diags.push(Diagnostic {
                    line,
                    message: format!("bad link `{chip}`"),
                }),
            }
        } else if let Some(rest) = chip.strip_prefix('^') {
            match number(rest) {
                Some(id) => self.causes.push(id),
                None => diags.push(Diagnostic {
                    line,
                    message: format!("bad link `{chip}`"),
                }),
            }
        } else if is_session_id(chip) {
            self.session = Some(chip.to_string());
        } else if let Some(hash) = commit_of(chip) {
            self.commits.push(hash.to_string());
        } else if chip.starts_with('@') {
            diags.push(Diagnostic {
                line,
                message: format!("bad commit `{chip}`"),
            });
        } else {
            self.tags.push(chip.to_string());
        }
    }
}

impl Document {
    pub fn parse(src: &str) -> Document {
        let all: Vec<String> = src.lines().map(str::to_string).collect();
        let tokens = lex(&all);
        let starts: Vec<usize> = tokens
            .iter()
            .filter(|t| t.kind == Line::Heading)
            .map(|t| t.line)
            .collect();
        let mut doc = Document::default();
        let first = starts.first().copied().unwrap_or(all.len());
        doc.preamble = all[..first].to_vec();
        while doc.preamble.last().is_some_and(|l| l.trim().is_empty()) {
            doc.preamble.pop();
        }
        if !doc.preamble.is_empty() {
            doc.diagnostics.push(Diagnostic {
                line: 1,
                message: "text before the first task".into(),
            });
        }
        let mut diags = vec![];
        for (i, &start) in starts.iter().enumerate() {
            let end = starts.get(i + 1).copied().unwrap_or(all.len());
            doc.tasks
                .push(Task::parse(start + 1, all[start..end].to_vec(), &mut diags));
        }
        doc.diagnostics.extend(diags);
        let mut seen = std::collections::HashSet::new();
        for t in &doc.tasks {
            if let Some(id) = t.id {
                if !seen.insert(id) {
                    doc.diagnostics.push(Diagnostic {
                        line: t.line,
                        message: format!("duplicate id {id}"),
                    });
                }
            }
        }
        doc
    }

    pub fn render(&self) -> String {
        let mut blocks: Vec<String> = vec![];
        if !self.preamble.is_empty() {
            blocks.push(self.preamble.join("\n"));
        }
        blocks.extend(self.tasks.iter().map(|t| t.lines.join("\n")));
        let mut s = blocks.join("\n\n");
        s.push('\n');
        s
    }

    pub fn find(&self, id: u64) -> Option<usize> {
        self.tasks.iter().position(|t| t.id == Some(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "## [todo] deploy the new schema\n`1790000003` `db`\\\n`/backend`\\\n`<1790000002` `>1790000004`\n\nApply it.\n\n```\n## [todo] not a task\n```\n\n## [rip] ~~old~~\n`1790000001`\n\nx\n";

    #[test]
    fn parses_header_chips() {
        let d = Document::parse(SAMPLE);
        assert!(d.diagnostics.is_empty(), "{:?}", d.diagnostics);
        assert_eq!(d.tasks.len(), 2);
        let t = &d.tasks[0];
        assert_eq!(t.pic, Some(Pic::Todo));
        assert_eq!(t.title, "deploy the new schema");
        assert_eq!(t.id, Some(1790000003));
        assert_eq!(t.tags, ["db"]);
        assert_eq!(t.projects, ["/backend"]);
        assert_eq!(t.blocked_by, [1790000002]);
        assert_eq!(t.blocking, [1790000004]);
        assert_eq!(d.tasks[1].pic, Some(Pic::Rip));
    }

    #[test]
    fn the_type_is_a_chip_beside_every_status_and_no_tag() {
        for pic in ["draft", "todo", "backlog", "done", "rip"] {
            let src = format!("## [{pic}] a\n`1` `!bug` `x`\n");
            let d = Document::parse(&src);
            assert!(d.diagnostics.is_empty(), "{:?}", d.diagnostics);
            let t = &d.tasks[0];
            assert_eq!((t.kind, t.pic.unwrap().name()), (Kind::Bug, pic));
            assert_eq!(t.tags, ["x"]);
            assert_eq!(d.render(), src);
        }
        assert_eq!(
            Document::parse("## [todo] a\n`1`\n").tasks[0].kind,
            Kind::Task
        );
        // a job stands after the closed tasks and holds nothing back
        let d = Document::parse("## [todo] j\n`1` `!job` `#2`\n");
        let t = &d.tasks[0];
        assert!(d.diagnostics.is_empty());
        assert_eq!((t.group(), t.is_open(), t.runs), (3, false, Some(2)));
        for (src, says) in [
            ("## [todo] a\n`1` `!bgu`\n", "unknown type `!bgu`"),
            ("## [todo] a\n`1` `!task`\n", "unknown type `!task`"),
            ("## [todo] a\n`1` `!bug` `!question`\n", "a second type"),
            ("## [done] a\n`1` `!job`\n", "a job is always `[todo]`"),
            // the type is no status any more
            ("## [bug] a\n`1`\n", "unknown pic `[bug]`"),
        ] {
            let d = Document::parse(src);
            assert_eq!(d.diagnostics.len(), 1, "{src}");
            assert!(d.diagnostics[0].message.contains(says), "{src}");
        }
    }

    #[test]
    fn the_commit_chips_are_hashes_and_no_tags_nor_ids() {
        let d = Document::parse(
            "## [done] a\n`1` `x`\\\n`d746a8bc-01a1-4548-94b5-e74de1e25e00` `@5fb9daf` `@1234567`\n",
        );
        let t = &d.tasks[0];
        assert_eq!((t.id, t.tags.len()), (Some(1), 1));
        assert_eq!(t.commits, ["5fb9daf", "1234567"]);
        assert!(t.session.is_some() && d.diagnostics.is_empty());
        let d = Document::parse("## [done] a\n`1` `@main`\n");
        assert!(d.tasks[0].commits.is_empty() && d.diagnostics.len() == 1);
    }

    #[test]
    fn the_session_chip_is_a_uuid_and_no_tag() {
        let u = "d746a8bc-01a1-4548-94b5-e74de1e25e00";
        let src = format!("## [done] t\n`1` `x`\\\n`<2`\\\n`{u}`\n\nBody.\n");
        let d = Document::parse(&src);
        assert!(d.diagnostics.is_empty(), "{:?}", d.diagnostics);
        let t = &d.tasks[0];
        assert_eq!(
            (t.session.as_deref(), t.tags.as_slice()),
            (Some(u), &["x".to_string()][..])
        );
        assert_eq!(t.blocked_by, [2]);
        assert_eq!(d.render(), src);
        assert!(is_session_id(u) && !is_session_id("d746a8bc-01a1-4548-94b5-e74de1e25e0"));
        assert!(!is_session_id("g746a8bc-01a1-4548-94b5-e74de1e25e00") && !is_session_id("cli"));
    }

    #[test]
    fn description_and_notes() {
        let src = "## [todo] t\n`1` `x`\\\n`<2`\n\nFirst *line*.\n\n```\n    code\n```\n\n<details><summary>C · A</summary>\n\nC: owner says\n   more\n\nA: agent\n\n   ```\n       cmd\n   ```\n\n</details>\n";
        let t = &Document::parse(src).tasks[0];
        assert_eq!(t.description(), "First *line*.\n\n```\ncode\n```");
        let n = t.notes();
        assert_eq!(n[0], ('C', "owner says\nmore".to_string()));
        assert_eq!(n[1].0, 'A');
        assert!(n[1].1.starts_with("agent\n\n```"));
        let bare = &Document::parse("## [todo] b\n`1`\n").tasks[0];
        assert_eq!((bare.description().as_str(), bare.notes().len()), ("", 0));
    }

    #[test]
    fn round_trips() {
        assert_eq!(Document::parse(SAMPLE).render(), SAMPLE);
    }

    #[test]
    fn reports_problems() {
        let d = Document::parse("## ? a\n`1`\n\n## [todo] b\n\n## [todo] c\n`1`\n");
        let msgs: Vec<&str> = d.diagnostics.iter().map(|x| x.message.as_str()).collect();
        assert!(msgs.iter().any(|m| m.contains("unknown pic")));
        assert!(msgs.iter().any(|m| m.contains("no id")));
        assert!(msgs.iter().any(|m| m.contains("duplicate id 1")));
    }
}
