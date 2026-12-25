//! Claude: talks to Claude Code (`claude -p`) in lines of JSON ("stream-json").

use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};

use crate::ai::{Approval, Ask, Brain, Event, Model, Order, Question, Step, Task, first_line, text, tool_words};

/// The models Claude Code could use when this was made: (id for --model, name). It tells the real list itself a moment later.
const MODELS: [(&str, &str); 8] = [
    ("claude-opus-5-6", "Opus 5.6"),
    ("claude-sonnet-5-6", "Sonnet 5.6"),
    ("claude-fable-5-2", "Fable 5.2"),
    ("claude-haiku-5-5", "Haiku 5.5"),
    ("claude-opus-5-5", "Opus 5.5"),
    ("claude-sonnet-5-5", "Sonnet 5.5"),
    ("claude-fable-5-1", "Fable 5.1"),
    ("claude-haiku-4-5-20251001", "Haiku 4.5"),
];
pub const USUAL: &str = "claude-sonnet-5-6";

pub fn models() -> Vec<Model> {
    let efforts = || ["low", "medium", "high", "xhigh", "max"].map(String::from).to_vec();
    MODELS.map(|(id, name)| Model { id: id.into(), name: name.into(), efforts: efforts() }).to_vec()
}

/// The models in Claude Code's answer to "initialize". "Default" is one of the others under a second name.
pub fn read_models(answer: &Value) -> Vec<Model> {
    let all = answer["models"].as_array().into_iter().flatten().filter(|model| model["value"] != "default");
    let all = all.map(|model| Model {
        id: text(if model["resolvedModel"].is_string() { &model["resolvedModel"] } else { &model["value"] }),
        name: text(&model["displayName"]),
        efforts: model["supportedEffortLevels"].as_array().into_iter().flatten().map(text).collect(),
    });
    all.filter(|model| !model.id.is_empty() && !model.name.is_empty()).collect()
}

#[test]
fn reads_the_list_of_models() {
    let models = read_models(&json!({"models": [{"value": "default", "displayName": "Default"}, {"value": "opus", "resolvedModel": "claude-opus-5-6", "displayName": "Opus 5.6", "supportedEffortLevels": ["low", "high"]}, {"value": "claude-haiku-4-5", "displayName": "Haiku 4.5"}]}));
    assert_eq!(models.iter().map(|model| (model.id.as_str(), model.efforts.len())).collect::<Vec<_>>(), [("claude-opus-5-6", 2), ("claude-haiku-4-5", 0)]);
}

/// These always ask first, even when Claude Code's own settings allow them without asking.
const ASK: [&str; 6] = ["Bash", "PowerShell", "Write", "Edit", "MultiEdit", "NotebookEdit"];

#[derive(Default)]
pub struct Claude {
    agents: Vec<(String, String, String)>, // id, the tool call that started it, name
    todo: Vec<(String, Task)>,             // its to-do list, by the number Claude gives a task
    calls: Vec<(String, Value)>,           // tasks it is making, until Claude Code says their number
    waiting: bool,                         // the answer is there, but its agents still work
    spoke: bool, // did any words of this answer come in?
}

/// Rules that keep files closed, wherever they are.
fn closed(names: &[String]) -> Vec<String> {
    names.iter().map(|name| name.trim().replace('\\', "/")).filter(|name| !name.is_empty()).flat_map(|name| ["Read", "Edit"].map(|tool| format!("{tool}(//**/{})", name.trim_start_matches('/')))).collect()
}

/// The arguments `claude` starts with.
pub fn arguments(command: &mut Command, order: &Order) -> Result<(), String> {
    command.args(["-p", "--output-format", "stream-json", "--verbose", "--include-partial-messages"]);
    command.args(["--input-format", "stream-json", "--permission-prompt-tool", "stdio", "--permission-mode", "default"]);
    command.args(["--model", if order.model.is_empty() { USUAL } else { &order.model }]);
    if !order.effort.is_empty() {
        command.args(["--effort", &order.effort]);
    }
    let mut settings = json!({"permissions": {"ask": ASK, "deny": closed(&order.closed).into_iter().chain(["ListAgents".to_string()]).collect::<Vec<_>>()}});
    if order.ultra {
        settings["ultracode"] = json!(true);
    }
    command.args(["--settings", &settings.to_string()]);
    // (ListAgents shows Claude's other programs on this computer. Chats in Velora are no part of that: they have the team chat.)
    // It reads its own folder without asking. Anything else on your computer only if you want that.
    command.args(["--allowedTools", crate::talk::TOOLS]);
    if order.reads_all {
        command.args(["Read", "Glob", "Grep"]);
    }
    if !order.more.is_empty() {
        command.arg("--add-dir").args(&order.more);
    }
    if !order.tools.is_empty() {
        let servers: serde_json::Map<String, Value> =
            order.tools.iter().map(|server| (server.name.clone(), if server.url.is_empty() { json!({"type": "stdio", "command": server.command, "args": server.args}) } else { json!({"type": "http", "url": server.url}) })).collect();
        command.args(["--mcp-config", &json!({"mcpServers": servers}).to_string()]);
    }
    // (A program that is a .cmd file, like the one npm makes, can't get text with line breaks.)
    let script = Path::new(command.get_program()).extension().is_some_and(|end| end.eq_ignore_ascii_case("cmd") || end.eq_ignore_ascii_case("bat"));
    let about = if script { order.about.lines().collect::<Vec<_>>().join(" ") } else { order.about.clone() };
    command.args(["--append-system-prompt", &about]);
    if !order.name.is_empty() {
        command.args(["--name", &order.name]);
    }
    if let Some(session) = &order.session {
        command.args(["--resume", session]);
        if order.copy {
            command.arg("--fork-session");
        }
    }
    command.env("CLAUDE_CODE_FORWARD_SUBAGENT_TEXT", "1"); // its agents' own messages too, for their cards
    Ok(())
}

impl Claude {
    /// The agent a message belongs to; empty for Claude itself.
    fn who(&self, line: &Value) -> String {
        let call = text(&line["parent_tool_use_id"]);
        self.agents.iter().find(|(_, start, _)| !call.is_empty() && *start == call).map_or(call.clone(), |(id, ..)| id.clone())
    }

    fn name(&self, id: &str) -> String {
        self.agents.iter().find(|(agent, _, _)| agent == id).map(|(_, _, name)| name.clone()).unwrap_or_default()
    }

    fn tasks(&self) -> Event {
        Event::Tasks(self.todo.iter().map(|(_, task)| task.clone()).collect())
    }

    /// The to-do list of a chat, from the lines Claude Code keeps of it.
    pub fn list(lines: &[Value]) -> Vec<Task> {
        let mut claude = Claude::default();
        for line in lines.iter().filter(|line| line["isSidechain"] != true) {
            for part in line["message"]["content"].as_array().into_iter().flatten().filter(|part| part["type"] == "tool_use") {
                claude.todo_tool(part);
            }
            claude.results(line);
        }
        claude.todo.into_iter().map(|(_, task)| task).collect()
    }

    /// Claude changes its to-do list with tools of its own.
    fn todo_tool(&mut self, part: &Value) -> Option<Event> {
        let step = |state: &Value| match state.as_str() {
            Some("in_progress") => Step::Doing,
            Some("completed") => Step::Done,
            _ => Step::Waiting,
        };
        let input = &part["input"];
        match part["name"].as_str()? {
            // The list in Claude's own app: a new one, or a step further.
            name if name.ends_with("update_plan") => {
                if let Some(list) = input["items"].as_array() {
                    self.todo = list.iter().map(|one| (String::new(), Task { text: text(&one["content"]), step: step(&one["status"]) })).collect();
                }
                if input["advance"] == true {
                    self.todo.iter_mut().filter(|(_, task)| task.step == Step::Doing).for_each(|(_, task)| task.step = Step::Done);
                    if let Some((_, task)) = self.todo.iter_mut().find(|(_, task)| task.step == Step::Waiting) {
                        task.step = Step::Doing;
                    }
                }
                let at = |number: &Value| number.as_u64().and_then(|number| (number as usize).checked_sub(1));
                let changes = input["done"].as_array().into_iter().flatten().map(|number| (at(number), Step::Done)).chain([(at(&input["start"]), Step::Doing)]);
                for (number, step) in changes.collect::<Vec<_>>() {
                    if let Some((_, task)) = number.and_then(|number| self.todo.get_mut(number)) {
                        task.step = step;
                    }
                }
            }
            name if name.ends_with("ccd_turn__wrap_up") => self.todo.iter_mut().filter(|(_, task)| task.step == Step::Doing).for_each(|(_, task)| task.step = Step::Done),
            "TodoWrite" => {
                let list = input["todos"].as_array()?.iter();
                self.todo = list.map(|todo| (String::new(), Task { text: text(&todo["content"]), step: step(&todo["status"]) })).collect();
            }
            "TaskCreate" => {
                self.calls.push((text(&part["id"]), input.clone()));
                return None;
            }
            "TaskUpdate" => {
                let id = text(&input["taskId"]);
                if input["status"] == "deleted" {
                    self.todo.retain(|(number, _)| *number != id);
                } else if let Some((_, task)) = self.todo.iter_mut().find(|(number, _)| *number == id) {
                    if input["status"].is_string() {
                        task.step = step(&input["status"]);
                    }
                    if let Some(subject) = input["subject"].as_str() {
                        task.text = subject.into();
                    }
                }
            }
            _ => return None,
        }
        Some(self.tasks())
    }

    fn results(&mut self, line: &Value) -> Vec<Event> {
        let who = self.who(line);
        let mut events = Vec::new();
        for part in line["message"]["content"].as_array().into_iter().flatten().filter(|part| part["type"] == "tool_result") {
            let id = text(&part["tool_use_id"]);
            let output = part["content"].as_str().map(String::from).unwrap_or_else(|| {
                part["content"].as_array().into_iter().flatten().filter_map(|part| part["text"].as_str()).collect::<Vec<_>>().join("\n")
            });
            if let Some(at) = self.calls.iter().position(|(call, _)| *call == id) {
                // "Task #3 created successfully: ..."
                let (_, input) = self.calls.remove(at);
                let number: String = output.split_once('#').map(|(_, rest)| rest.chars().take_while(char::is_ascii_digit).collect()).unwrap_or_default();
                self.todo.push((number, Task { text: text(&input["subject"]), step: Step::Waiting }));
                events.push(self.tasks());
            }
            events.push(Event::ToolDone { who: who.clone(), id, output, ok: part["is_error"] != true });
        }
        events
    }

    fn says(&mut self, line: &Value) -> Vec<Event> {
        let who = self.who(line);
        let mut events = Vec::new();
        for part in line["message"]["content"].as_array().into_iter().flatten() {
            match part["type"].as_str() {
                // Claude's own text already came in small pieces; an agent's only comes whole.
                Some("text") if !who.is_empty() => {
                    events.push(Event::NewMessage { who: who.clone() });
                    events.push(Event::Text { who: who.clone(), text: text(&part["text"]) });
                }
                Some("thinking") if !who.is_empty() => events.push(Event::Thought { who: who.clone(), text: text(&part["thinking"]) }),
                Some("tool_use") => {
                    if part["name"] == "SendMessage" {
                        let to = text(&part["input"]["to"]);
                        let to = Some(self.name(&to)).filter(|name| !name.is_empty()).unwrap_or(if to == "main" { String::new() } else { to });
                        events.push(Event::AgentSays { from: self.name(&who), to, text: text(&part["input"]["message"]) });
                    }
                    if who.is_empty() {
                        events.extend(self.todo_tool(part));
                    }
                    let (title, detail) = tool_words(part["name"].as_str().unwrap_or(""), &part["input"]);
                    events.push(Event::Tool { who: who.clone(), id: text(&part["id"]), title, detail });
                }
                _ => {}
            }
        }
        events
    }

    fn system(&mut self, line: &Value) -> Vec<Event> {
        let id = text(&line["task_id"]);
        match line["subtype"].as_str() {
            Some("init") => {
                let names = line["slash_commands"].as_array().into_iter().flatten().filter_map(Value::as_str);
                vec![Event::Session(text(&line["session_id"])), Event::Commands(names.map(|name| (name.to_string(), String::new())).collect())]
            }
            // (Commands that go on in the background are "tasks" too, but not agents.)
            Some("task_started") if line["subagent_type"].is_string() => {
                let (call, name) = (text(&line["tool_use_id"]), text(&line["description"]));
                self.agents.push((id.clone(), call.clone(), name.clone()));
                vec![Event::AgentStarts { id, call, name, from: String::new(), task: text(&line["prompt"]) }]
            }
            Some("task_progress") => vec![Event::AgentDoes { id, doing: text(&line["description"]), tokens: line["usage"]["total_tokens"].as_u64().unwrap_or(0) }],
            Some("task_notification") if self.agents.iter().any(|(agent, ..)| *agent == id) => {
                self.agents.retain(|(agent, ..)| *agent != id);
                vec![Event::AgentEnds { id, ok: line["status"] == "completed", report: text(&line["summary"]) }]
            }
            _ => Vec::new(),
        }
    }

    fn result(&mut self, line: &Value) -> Vec<Event> {
        if line["is_error"] == true {
            let why = line["result"].as_str().map(String::from).unwrap_or_else(|| {
                line["errors"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join("\n")
            });
            return vec![Event::Failed(explain(&why)), Event::Done];
        }
        let kinds = ["input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens", "output_tokens"];
        let tokens = kinds.iter().filter_map(|kind| line["usage"][*kind].as_u64()).sum();
        // Not done while its agents work: they report back, and then Claude answers again.
        self.waiting = !self.agents.is_empty();
        let mut events = vec![Event::Tokens(tokens)];
        // Commands like /cost are answered by Claude Code itself: their words only come here, all at once.
        if !std::mem::take(&mut self.spoke) && line["result"].as_str().is_some_and(|words| !words.trim().is_empty()) {
            events.insert(0, Event::Text { who: String::new(), text: text(&line["result"]) });
        }
        if !self.waiting {
            events.push(Event::Done);
        }
        events
    }
}

/// Claude Code's errors, in words that say what to do.
fn explain(why: &str) -> String {
    let low = why.to_lowercase();
    if low.contains("/login") || low.contains("not logged in") || low.contains("authentication") {
        return "You aren't signed in to Claude. Open a terminal, type claude, sign in once, then try again here.".into();
    }
    if why.trim().is_empty() { "Claude stopped with an error.".into() } else { why.into() }
}

/// Claude's questions with answers to pick from (its AskUserQuestion tool).
fn questions(id: &str, input: &Value) -> Question {
    let asks = input["questions"].as_array().into_iter().flatten().map(|ask| Ask {
        key: text(&ask["question"]),
        text: text(&ask["question"]),
        options: ask["options"].as_array().into_iter().flatten().map(|option| (text(&option["label"]), text(&option["description"]))).collect(),
        many: ask["multiSelect"] == true,
        picked: Vec::new(),
    });
    Question { id: id.into(), input: input.clone(), asks: asks.collect() }
}

fn control(id: &str, response: Value) -> String {
    json!({"type": "control_response", "response": {"subtype": "success", "request_id": id, "response": response}}).to_string()
}

impl Brain for Claude {
    fn start(&mut self, order: &Order) -> Vec<String> {
        // Say hello (so Claude asks before changes), then the question.
        let hello = json!({"type": "control_request", "request_id": "hello", "request": {"subtype": "initialize"}}).to_string();
        [vec![hello], self.ask(order)].concat()
    }

    fn ask(&mut self, order: &Order) -> Vec<String> {
        vec![json!({"type": "user", "message": {"role": "user", "content": order.text}}).to_string()]
    }

    fn read(&mut self, line: &Value) -> Vec<Event> {
        let event = &line["event"];
        match line["type"].as_str() {
            Some("stream_event") if line["parent_tool_use_id"].is_string() => Vec::new(), // an agent: it comes whole, later
            Some("stream_event") => {
                let who = String::new();
                match event["type"].as_str() {
                    Some("message_start") => vec![Event::NewMessage { who }],
                    Some("content_block_start") if event["content_block"]["type"] == "text" => vec![Event::NewMessage { who }],
                    Some("content_block_delta") => match (event["delta"]["text"].as_str(), event["delta"]["thinking"].as_str()) {
                        (Some(text), _) => {
                            self.spoke = true;
                            vec![Event::Text { who, text: text.into() }]
                        }
                        (_, Some(thought)) => vec![Event::Thought { who, text: thought.into() }],
                        _ => Vec::new(),
                    },
                    _ => Vec::new(),
                }
            }
            Some("control_request") if line["request"]["subtype"] == "can_use_tool" => {
                let (id, request) = (text(&line["request_id"]), &line["request"]);
                if request["tool_name"] == "AskUserQuestion" {
                    return vec![Event::Question(questions(&id, &request["input"]))];
                }
                vec![Event::Approve(Approval {
                    id,
                    call: text(&request["tool_use_id"]),
                    who: text(&request["agent_id"]),
                    tool: text(&request["tool_name"]),
                    input: request["input"].clone(),
                })]
            }
            // The answer to "hello": the commands and skills you can use.
            Some("control_response") => {
                let commands = line["response"]["response"]["commands"].as_array().into_iter().flatten();
                let commands: Vec<_> = commands.map(|command| (text(&command["name"]), first_line(&text(&command["description"]), 90))).collect();
                if commands.is_empty() { Vec::new() } else { vec![Event::Commands(commands)] }
            }
            Some("system") => self.system(line),
            Some("assistant") => self.says(line),
            Some("user") => self.results(line),
            Some("result") => self.result(line),
            Some("rate_limit_event") => {
                let windows = crate::usage::read_claude_event(&line["rate_limit_info"]);
                if windows.is_empty() { Vec::new() } else { vec![Event::Limits(windows)] }
            }
            _ => Vec::new(),
        }
    }

    fn answer(&mut self, approval: &Approval, yes: bool) -> String {
        let answer = if yes {
            json!({"behavior": "allow", "updatedInput": approval.input})
        } else {
            json!({"behavior": "deny", "message": "The user said no to this. Ask them what they would like instead."})
        };
        control(&approval.id, answer)
    }

    fn answer_question(&mut self, question: &Question) -> String {
        let mut input = question.input.clone();
        let answers = question.asks.iter().map(|ask| {
            let picked: Vec<_> = ask.picked.iter().filter_map(|at| ask.options.get(*at)).map(|(answer, _)| answer.as_str()).collect();
            (ask.key.clone(), json!(picked.join(", ")))
        });
        input["answers"] = Value::Object(answers.collect());
        control(&question.id, json!({"behavior": "allow", "updatedInput": input}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(lines: &[Value]) -> Vec<Event> {
        let mut claude = Claude::default();
        lines.iter().flat_map(|line| claude.read(line)).collect()
    }

    #[test]
    fn reads_an_answer() {
        let events = play(&[
            json!({"type": "system", "subtype": "init", "session_id": "abc", "slash_commands": ["review"]}),
            json!({"type": "stream_event", "event": {"type": "content_block_delta", "delta": {"type": "text_delta", "text": "Hi"}}}),
            json!({"type": "result", "is_error": false, "usage": {"input_tokens": 10, "output_tokens": 5}}),
        ]);
        assert!(matches!(&events[0], Event::Session(id) if id == "abc"));
        assert!(matches!(&events[1], Event::Commands(all) if all[0].0 == "review"));
        assert!(matches!(&events[2], Event::Text { text, .. } if text == "Hi"));
        assert!(matches!(&events[3], Event::Tokens(15)));
        assert!(matches!(&events[4], Event::Done));
    }

    #[test]
    fn waits_for_its_agents() {
        let start = json!({"type": "system", "subtype": "task_started", "task_id": "a1", "tool_use_id": "t1", "subagent_type": "Explore", "description": "Read one.rs", "prompt": "Read it"});
        let said = json!({"type": "assistant", "parent_tool_use_id": "t1", "message": {"content": [{"type": "text", "text": "It prints hi."}]}});
        let result = json!({"type": "result", "is_error": false});
        let end = json!({"type": "system", "subtype": "task_notification", "task_id": "a1", "status": "completed", "summary": "Done reading"});
        let events = play(&[start, said, result.clone(), end, result]);
        assert!(matches!(&events[0], Event::AgentStarts { name, .. } if name == "Read one.rs"));
        assert!(matches!(&events[2], Event::Text { who, .. } if who == "a1"));
        assert_eq!(events.iter().filter(|event| matches!(event, Event::Done)).count(), 1);
        assert!(matches!(events.last(), Some(Event::Done)));
    }

    #[test]
    fn keeps_the_to_do_list() {
        let tool = |id: &str, name: &str, input: Value| json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": id, "name": name, "input": input}]}});
        let events = play(&[
            tool("1", "TaskCreate", json!({"subject": "Write tests"})),
            json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "1", "content": "Task #7 created successfully: Write tests"}]}}),
            tool("2", "TaskUpdate", json!({"taskId": "7", "status": "in_progress"})),
        ]);
        let last = events.iter().rev().find_map(|event| if let Event::Tasks(tasks) = event { Some(tasks.clone()) } else { None });
        assert_eq!(last, Some(vec![Task { text: "Write tests".into(), step: Step::Doing }]));
    }

    #[test]
    fn asks_and_answers() {
        let mut claude = Claude::default();
        let events = claude.read(&json!({"type": "control_request", "request_id": "r1", "request": {"subtype": "can_use_tool", "tool_name": "Write", "input": {"file_path": "a.txt", "content": "hi"}}}));
        let Event::Approve(approval) = &events[0] else { panic!("no question") };
        let yes: Value = serde_json::from_str(&claude.answer(approval, true)).unwrap();
        assert_eq!(yes["response"]["response"]["updatedInput"]["content"], "hi");
        assert!(claude.answer(approval, false).contains("deny"));
        let events = claude.read(&json!({"type": "control_request", "request_id": "r2", "request": {"subtype": "can_use_tool", "tool_name": "AskUserQuestion", "input": {"questions": [{"question": "Which?", "options": [{"label": "A", "description": ""}, {"label": "B", "description": ""}]}]}}}));
        let Event::Question(mut question) = events[0].clone() else { panic!("no question") };
        question.asks[0].picked = vec![1];
        let answer: Value = serde_json::from_str(&claude.answer_question(&question)).unwrap();
        assert_eq!(answer["response"]["response"]["updatedInput"]["answers"]["Which?"], "B");
    }

    #[test]
    fn says_when_you_are_not_signed_in() {
        assert!(explain("Not logged in · Please run /login").contains("sign in once"));
    }
}

#[test]
fn ultracode_goes_with_any_effort() {
    let all = |ultra| {
        let mut command = Command::new("claude");
        arguments(&mut command, &Order { effort: "low".into(), ultra, ..Default::default() }).unwrap();
        command.get_args().map(|arg| arg.to_string_lossy().to_string()).collect::<Vec<_>>().join(" ")
    };
    assert!(all(true).contains("--effort low") && all(true).contains("\"ultracode\":true"));
    assert!(!all(false).contains("ultracode"));
}
