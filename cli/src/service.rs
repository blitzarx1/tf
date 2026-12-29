//! The service model: a small model tf asks by itself, with a prompt of its own, for what no rule can say
//! (the title of a session, how big a task is). Every such prompt goes through `call`, so that they all
//! run in one way, and what each used is counted beside the agent (`Session::service`).
//!
//! The call is `claude -p` with no tools, no hooks and no transcript: it reads its input on stdin, answers
//! with a text and changes nothing.

use crate::{live, price};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// The model a service prompt asks when it names no other one: an alias of Claude Code.
pub const MODEL: &str = "haiku";

/// The most characters of an answer that are kept.
const MOST_ANSWER: usize = 12_000;

/// How long a call may take before it is killed.
pub const LIMIT: Duration = Duration::from_secs(120);

/// The first `most` characters of `s`; a mark says that it was cut.
pub fn cut(s: &str, most: usize) -> String {
    match s.char_indices().nth(most) {
        None => s.to_string(),
        Some(_) => {
            let kept: String = s.chars().take(most.saturating_sub(1)).collect();
            format!("{}…", kept.trim_end())
        }
    }
}

/// The arguments of `claude` for a call: no tools, no customizations (so no hook of tf either) and no
/// transcript. With `live` the answer comes in pieces, as it is written.
fn arguments(prompt: &str, model: &str, live: bool) -> Vec<String> {
    let fixed = [
        "-p",
        "--safe-mode",
        "--tools",
        "",
        "--no-session-persistence",
    ];
    let mut args: Vec<String> = fixed.map(String::from).into();
    let format: &[&str] = match live {
        true => &["stream-json", "--include-partial-messages", "--verbose"],
        false => &["json"],
    };
    args.push("--output-format".into());
    args.extend(format.iter().map(|a| a.to_string()));
    args.extend(["--model", model].map(String::from));
    args.extend(["--system-prompt".to_string(), prompt.to_string()]);
    args
}

/// What a call gave: the answer, and what it used.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Said {
    pub text: String,
    /// The tokens as in `transcript::Usage`: the new input, the input from the cache, the output.
    pub tokens: [u64; 3],
    pub model: String,
    pub cost: Option<u64>,
    /// The seconds the call took.
    pub secs: u64,
}

/// The piece of the answer in a line of `claude --output-format stream-json`.
fn piece(line: &str) -> Option<String> {
    let v: Value = serde_json::from_str(line).ok()?;
    let delta = &v["event"]["delta"];
    (delta["type"] == "text_delta").then(|| delta["text"].as_str().map(String::from))?
}

/// The answer in what `claude --output-format json` printed: the last line, also of a stream.
fn answer(out: &str) -> Result<Said, String> {
    let line = out.trim().lines().last().unwrap_or("");
    let v: Value = serde_json::from_str(line)
        .or_else(|_| serde_json::from_str(out.trim()))
        .map_err(|_| "claude gave no answer")?;
    let text = v["result"].as_str().unwrap_or("").trim();
    if v["is_error"] == true || text.is_empty() {
        let why = if text.is_empty() {
            "an empty answer"
        } else {
            text
        };
        return Err(cut(why, 200));
    }
    let u = &v["usage"];
    let n = |key: &str| u[key].as_u64().unwrap_or(0);
    let model = v["modelUsage"].as_object().and_then(|m| m.keys().next());
    let model = model.map_or("", String::as_str);
    Ok(Said {
        text: cut(text, MOST_ANSWER),
        tokens: [
            n("input_tokens") + n("cache_creation_input_tokens"),
            n("cache_read_input_tokens"),
            n("output_tokens"),
        ],
        model: price::name(model).to_string(),
        cost: price::cost(&json!({"model": model, "usage": u})),
        secs: 0,
    })
}

/// Who hears the answer while it is written: the whole text so far, after each piece.
pub type Heard = Box<dyn FnMut(&str) + Send>;

/// Asks the model `model` with the prompt `prompt` about `input` in the folder `dir`, with the `PATH` `path` (None: the one of this
/// process); an error says why there is no answer. After `limit` the call is killed.
pub fn call(
    prompt: (&str, &str),
    input: String,
    dir: &Path,
    path: Option<&str>,
    limit: Duration,
) -> Result<Said, String> {
    call_live(prompt, input, dir, path, limit, None)
}

/// `call`, with `heard` for the answer while it is written.
pub fn call_live(
    (prompt, model): (&str, &str),
    input: String,
    dir: &Path,
    path: Option<&str>,
    limit: Duration,
    heard: Option<Heard>,
) -> Result<Said, String> {
    let mut cmd = Command::new("claude");
    cmd.args(arguments(prompt, model, heard.is_some()))
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    live::clean_env(&mut cmd, path);
    // it and what it starts are one group, which is killed as one
    std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("cannot start `claude`: {e}"))?;
    let (stdin, stdout) = (child.stdin.take(), child.stdout.take());
    // neither side waits for the other: the input may be longer than a pipe holds
    thread::spawn(move || stdin.map(|mut s| s.write_all(input.as_bytes())));
    let read = thread::spawn(move || {
        let mut out = String::new();
        let Some(mut stdout) = stdout else { return out };
        let Some(mut heard) = heard else {
            let _ = stdout.read_to_string(&mut out);
            return out;
        };
        let mut said = String::new();
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            match piece(&line) {
                Some(text) => {
                    said.push_str(&text);
                    heard(&said);
                }
                // the last line has the answer and what it used
                None if !line.trim().is_empty() => out = line,
                None => {}
            }
        }
        out
    });
    let began = Instant::now();
    let until = began + limit;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < until => thread::sleep(Duration::from_millis(50)),
            _ => {
                live::signal_group("-KILL", child.id());
                let _ = child.wait();
                return Err(format!("no answer in {} s", limit.as_secs_f32()));
            }
        }
    };
    let out = read.join().unwrap_or_default();
    match answer(&out) {
        Err(_) if !status.success() && out.trim().is_empty() => {
            Err(format!("`claude` ended with {status}"))
        }
        said => said.map(|s| Said {
            secs: began.elapsed().as_secs_f32().round() as u64,
            ..s
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_is_read_with_what_it_used() {
        let out = r#"{"is_error":false,"result":" hi \n","usage":{"input_tokens":2,"cache_creation_input_tokens":600,"cache_read_input_tokens":5,"output_tokens":10},"modelUsage":{"claude-haiku-5-5":{}}}"#;
        let said = answer(out).unwrap();
        assert_eq!((said.text.as_str(), said.tokens), ("hi", [602, 5, 10]));
        assert_eq!(said.model, "haiku-5-5");
        assert_eq!(said.cost, Some(2 * 100 + 600 * 125 + 5 * 10 + 10 * 500));
        let bad = r#"{"is_error":true,"result":"no credit"}"#;
        assert_eq!(answer(bad).unwrap_err(), "no credit");
        assert!(answer("").is_err() && answer("{}").is_err());
    }

    #[test]
    fn an_answer_that_comes_in_pieces_is_read_piece_by_piece() {
        let line = r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"{\"a"}}}"#;
        assert_eq!(piece(line).as_deref(), Some("{\"a"));
        for other in [
            "",
            "no json",
            r#"{"type":"assistant"}"#,
            r#"{"result":"x"}"#,
        ] {
            assert_eq!(piece(other), None, "{other}");
        }
        assert_eq!(answer("{}\n{\"result\":\"x\"}\n").unwrap().text, "x");
        let args = arguments("p", "haiku", true).join(" ");
        assert!(args.contains("stream-json --include-partial-messages --verbose --model haiku"));
    }

    #[test]
    fn a_text_is_cut_at_a_character() {
        assert_eq!(cut("ééé", 3), "ééé");
        assert_eq!(cut("éééé", 3), "éé…");
        assert_eq!(cut("a bcd", 3), "a…");
    }
}
