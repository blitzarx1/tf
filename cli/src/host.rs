//! `tf host`: the permission host of an agent the live started. Claude Code gives a `claude -p` the
//! tools that need a person (`AskUserQuestion`, `ExitPlanMode`) only when somebody answers for that
//! person; the start line (`claude::start_line`) names this command as the one who does. It is an
//! MCP server on stdin and stdout with one tool, `permission`: Claude Code calls it with the tool
//! call that waits, and it returns the decision.
//!
//! A question and a plan go to the live (`POST /host`), which holds them until the owner answers on
//! the page, however long it takes. Every other call is denied: there is nobody to ask.

use crate::hook::{self, Reply};
use crate::index;
use crate::session::{self, Request};
use crate::tfmd::parser::is_session_id;
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::process::ExitCode;

pub const USAGE: &str = "usage: tf host <session>
  Claude Code runs `tf host` by itself, for an agent the live started: an MCP server on stdin and
  stdout whose tool `permission` answers for the owner. The questions and the plan of the Claude
  Code session <session> (a UUID) wait on the live page until the owner answers them there; any
  other call that asks for a permission is denied";

/// The name of the server and of its tool, as Claude Code writes them in one word.
pub const TOOL: &str = "mcp__tf__permission";
/// The longest time a call may wait, in milliseconds: the largest a timer of Claude Code takes,
/// about 24 days. Its own limits are far shorter than the time an owner may be away.
pub const LONGEST: u64 = i32::MAX as u64;

/// What the agent is told when the page does not answer: the owner goes on in a terminal, or the
/// live is gone.
const OVER: &str = "Nobody answers here any more: the owner goes on with this session in a terminal. End the turn.";
/// What it is told of a call that would ask for a permission.
const NOBODY: &str = "This needs a permission, and an agent in the background has nobody to ask. Do not try it again: go on without it, or ask the owner what to do with AskUserQuestion.";

/// The decision on the tool call `input`, from the reply of the live.
fn decision(input: &Value, reply: &Reply) -> Value {
    let mut out = json!({"behavior": "allow", "updatedInput": input});
    match reply {
        // nobody is there to approve each edit: the auto mode of Claude Code reviews them
        Reply::Start => {
            out["updatedPermissions"] = hook::auto_mode();
        }
        Reply::Answers(_) => out["updatedInput"]["answers"] = reply.json()["answers"].clone(),
        Reply::Save => {
            return json!({"behavior": "deny", "message": hook::SAVED, "interrupt": true});
        }
        Reply::Unsaved(why) => {
            return json!({"behavior": "deny", "message": hook::unsaved(why)});
        }
        Reply::NoCause => {
            return json!({"behavior": "deny", "message": hook::NO_CAUSE});
        }
        Reply::NoEnd => {
            return json!({"behavior": "deny", "message": hook::NO_END});
        }
        Reply::Changed(list) => {
            return json!({"behavior": "deny", "message": hook::changed(list)});
        }
        Reply::Added(tasks, given) => {
            return json!({"behavior": "deny", "message": hook::added(tasks, given)});
        }
        Reply::Keep(text) => return json!({"behavior": "deny", "message": hook::keep(text)}),
        Reply::Terminal => {
            return json!({"behavior": "deny", "message": OVER, "interrupt": true});
        }
    }
    out
}

/// Asks the live what the owner says to the call; it holds the request until they say it.
fn ask(session: &str, call: &Value) -> Option<Reply> {
    let request = Request {
        method: "POST",
        path: "/host".into(),
        body: json!({
            "hook_event_name": "PreToolUse",
            // the live reads it for a question only: one asked in plan mode starts a session
            "permission_mode": "default",
            "tool_name": call["tool_name"],
            "tool_input": call["input"],
        })
        .to_string(),
        wait: LONGEST / 1000,
    };
    let root = session::root().ok()?;
    let port = session::port()?;
    let (code, reply) = session::send_as(port, &request, &root, Some(session)).ok()??;
    let reply = (code == 200).then(|| Reply::decode(&reply))?;
    Some(hook::act(reply, port, &index::tf_md(&root), session))
}

/// The answer to one message of Claude Code; None for a notification, which has none. `ask` gives
/// the reply of the owner to a call.
fn answer(message: &Value, ask: &dyn Fn(&Value) -> Option<Reply>) -> Option<Value> {
    let id = message.get("id")?;
    let params = &message["params"];
    let result = match message["method"].as_str()? {
        "initialize" => json!({
            "protocolVersion": params["protocolVersion"],
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "tf", "version": env!("CARGO_PKG_VERSION")},
        }),
        "ping" => json!({}),
        "tools/list" => json!({"tools": [{
            "name": "permission",
            "description": "Answers for the owner on the tf live page. Only Claude Code calls it.",
            "inputSchema": {"type": "object"},
        }]}),
        "tools/call" => {
            let call = &params["arguments"];
            let said = match call["tool_name"].as_str() {
                Some("AskUserQuestion" | "ExitPlanMode") => {
                    decision(&call["input"], &ask(call).unwrap_or(Reply::Terminal))
                }
                _ => json!({"behavior": "deny", "message": NOBODY}),
            };
            json!({"content": [{"type": "text", "text": said.to_string()}]})
        }
        _ => {
            let error = json!({"code": -32601, "message": "no such method"});
            return Some(json!({"jsonrpc": "2.0", "id": id, "error": error}));
        }
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

pub fn run(args: &[String]) -> ExitCode {
    let [session] = args else {
        eprintln!("tf host: bad arguments\n{USAGE}");
        return ExitCode::from(2);
    };
    if !is_session_id(session) {
        eprintln!("tf host: `{session}` is not the id of a session\n{USAGE}");
        return ExitCode::from(2);
    }
    // a call that waits holds no other message: Claude Code may ask for several at once
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let Ok(message) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let session = session.clone();
        std::thread::spawn(move || {
            if let Some(out) = answer(&message, &|call| ask(&session, call)) {
                let mut stdout = std::io::stdout().lock();
                let _ = writeln!(stdout, "{out}").and_then(|()| stdout.flush());
            }
        });
    }
    // Claude Code is gone: so are the calls that wait
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(tool: &str, input: Value, reply: Option<Reply>) -> Value {
        let message = json!({"jsonrpc": "2.0", "id": 7, "method": "tools/call",
            "params": {"name": "permission", "arguments": {"tool_name": tool, "input": input}}});
        let out = answer(&message, &|_| reply.clone()).unwrap();
        assert_eq!(out["id"], 7);
        let text = out["result"]["content"][0]["text"].as_str().unwrap();
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn the_server_says_what_it_is() {
        let ask = |m: Value| answer(&m, &|_| None);
        let hello = json!({"id": 0, "method": "initialize", "params": {"protocolVersion": "x"}});
        assert_eq!(ask(hello).unwrap()["result"]["protocolVersion"], "x");
        let list = ask(json!({"id": 1, "method": "tools/list"})).unwrap();
        let name = list["result"]["tools"][0]["name"].as_str().unwrap();
        assert_eq!(format!("mcp__tf__{name}"), TOOL);
        assert_eq!(ask(json!({"method": "notifications/initialized"})), None);
        assert!(ask(json!({"id": 2, "method": "nope"})).unwrap()["error"].is_object());
    }

    #[test]
    fn the_owner_decides_on_questions_and_plans_and_nothing_else_is_allowed() {
        let plan = json!({"plan": "do it"});
        let start = call("ExitPlanMode", plan.clone(), Some(Reply::Start));
        assert_eq!(start["behavior"], "allow");
        assert_eq!(start["updatedInput"], plan);
        assert_eq!(start["updatedPermissions"][0]["mode"], "auto");
        let keep = call(
            "ExitPlanMode",
            plan.clone(),
            Some(Reply::Keep("smaller".into())),
        );
        assert_eq!(keep["behavior"], "deny");
        assert!(keep["message"].as_str().unwrap().ends_with("\nsmaller"));
        assert_eq!(keep["interrupt"], Value::Null);
        let back = call("AskUserQuestion", json!({}), Some(Reply::NoCause));
        assert_eq!(back["message"], hook::NO_CAUSE);
        let back = call("ExitPlanMode", plan.clone(), Some(Reply::NoEnd));
        assert_eq!(back["message"], hook::NO_END);
        assert_eq!(back["interrupt"], Value::Null);
        // a saved plan ends the turn, one that could not be saved does not
        let saved = call("ExitPlanMode", plan.clone(), Some(Reply::Save));
        assert_eq!(saved["interrupt"], true);
        assert_eq!(saved["message"], hook::SAVED);
        let not = call(
            "ExitPlanMode",
            plan.clone(),
            Some(Reply::Unsaved("no disk".into())),
        );
        assert_eq!(not["interrupt"], Value::Null);
        // the owner goes on in a terminal, or the live is gone: the turn ends
        for reply in [Some(Reply::Terminal), None] {
            let over = call("ExitPlanMode", plan.clone(), reply);
            assert_eq!(
                (&over["behavior"], &over["interrupt"]),
                (&json!("deny"), &json!(true))
            );
        }
        let input = json!({"questions": [{"question": "Which?"}]});
        let said = Reply::Answers(vec![("Which?".into(), "my own".into())]);
        let said = call("AskUserQuestion", input.clone(), Some(said));
        assert_eq!(said["updatedInput"]["answers"]["Which?"], "my own");
        assert_eq!(said["updatedInput"]["questions"], input["questions"]);
        assert_eq!(said["updatedPermissions"], Value::Null);
        // no reply of the live opens another tool
        let bash = call("Bash", json!({"command": "ls"}), Some(Reply::Start));
        assert_eq!(bash["behavior"], "deny");
    }
}
