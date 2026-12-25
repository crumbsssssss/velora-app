//! Codex (ChatGPT's coding program): talks to `codex app-server`, one line of JSON per message, both ways.

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

use serde_json::{Value, json};

use crate::usage::{Usage, read_codex};
use crate::ai::{Ai, Approval, Ask, Brain, Event, Model, Order, Question, Step, Task, first_line, text};

fn hello() -> [Value; 2] {
    let me = json!({"name": "velora", "title": "Velora", "version": env!("CARGO_PKG_VERSION")});
    let can = json!({"experimentalApi": true});
    [json!({"id": 1, "method": "initialize", "params": {"clientInfo": me, "capabilities": can}}), json!({"method": "initialized"})]
}

/// Names the way people say them: "GPT-6-Luna" is "6 Luna".
fn read_models(list: &Value) -> Vec<Model> {
    let mut models: Vec<Model> = list
        .as_array()
        .into_iter()
        .flatten()
        .filter(|model| model["hidden"] != true && model["id"].is_string())
        .map(|model| Model {
            id: text(&model["id"]),
            name: model["displayName"].as_str().or(model["id"].as_str()).unwrap_or("").trim_start_matches("GPT-").trim_start_matches("gpt-").replace('-', " "),
            efforts: model["supportedReasoningEfforts"].as_array().into_iter().flatten().map(|effort| text(&effort["reasoningEffort"])).collect(),
        })
        .collect();
    // The one your account uses until you pick comes first.
    let usual = list.as_array().into_iter().flatten().find(|model| model["isDefault"] == true).map(|model| text(&model["id"]));
    models.sort_by_key(|model| Some(&model.id) != usual.as_ref());
    models
}

/// Asks Codex which models your account can use. This is not a question to an AI and uses none of your limits.
pub fn look(ai: &Ai) -> Result<(Vec<Model>, Usage), String> {
    let program = ai.program().ok_or("not installed")?;
    let mut command = Command::new(program);
    let mut codex = crate::ai::quiet(command.arg("app-server")).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    let mut input = codex.stdin.take().ok_or("no input")?;
    let asks = [("account/read", 2), ("model/list", 3), ("account/rateLimits/read", 4)].map(|(method, id)| json!({"id": id, "method": method, "params": {}}));
    for message in hello().into_iter().chain(asks) {
        writeln!(input, "{message}").map_err(|e| e.to_string())?;
    }
    let (mut signed_in, mut models, mut usage) = (None, None, None);
    let mut plan = String::new();
    for line in BufReader::new(codex.stdout.take().ok_or("no output")?).lines().map_while(Result::ok) {
        let line: Value = serde_json::from_str(&line).unwrap_or_default();
        match line["id"].as_u64() {
            Some(2) => {
                signed_in = Some(line["result"]["account"].is_object());
                plan = text(&line["result"]["account"]["planType"]);
                if let Some(first) = plan.get(..1).map(str::to_uppercase) {
                    plan.replace_range(..1, &first);
                }
            }
            Some(3) => models = Some(read_models(&line["result"]["data"])),
            Some(4) => usage = Some(read_codex(&line["result"]["rateLimits"])),
            _ => {}
        }
        if signed_in == Some(false) || (models.is_some() && usage.is_some()) {
            break;
        }
    }
    drop(input); // it ends when its input closes
    let _ = codex.kill();
    let _ = codex.wait();
    match (signed_in, models) {
        (Some(true), Some(models)) => {
            let windows = usage.unwrap_or_default();
            let problem = windows.is_empty().then(|| "Codex didn't say".to_string());
            Ok((models, Usage { plan, windows, problem, checked: Some(std::time::Instant::now()), ..Default::default() }))
        }
        (Some(false), _) => Err("Sign in to Codex to see this".into()),
        _ => Err("no answer".into()),
    }
}

#[derive(Default)]
pub struct Codex {
    order: Order,
    chat: String,                  // the chat it is in; its agents have others
    changes: Vec<(String, Value)>, // the file changes it announced, by their id, for the Yes/No card
    agents: Vec<(String, String)>, // the agents' chats and names
    said: Vec<(String, String)>,   // the last thing each agent said
}

impl Codex {
    fn open_chat(&self) -> String {
        let order = &self.order;
        let mut params = json!({"cwd": order.folder, "sandbox": "read-only", "approvalPolicy": "on-request", "approvalsReviewer": "user", "developerInstructions": order.about});
        if !order.model.is_empty() {
            params["model"] = json!(order.model);
        }
        let mut config = serde_json::Map::new();
        for server in &order.tools {
            let mut entry = if server.url.is_empty() { json!({"command": server.command, "args": server.args}) } else { json!({"url": server.url}) };
            if server.name == "velora" {
                entry["default_tools_approval_mode"] = json!("approve"); // these ask you themselves, in Velora
                entry["tool_timeout_sec"] = json!(1200); // and you may take your time
            }
            config.insert(format!("mcp_servers.{}", server.name), entry);
        }
        params["config"] = Value::Object(config);
        if let Some(chat) = &order.session {
            params["threadId"] = json!(chat);
            params["excludeTurns"] = json!(true);
        }
        json!({"id": 2, "method": if order.session.is_some() && order.copy { "thread/fork" } else if order.session.is_some() { "thread/resume" } else { "thread/start" }, "params": params}).to_string()
    }

    fn turn(&self) -> String {
        let mut params = json!({"threadId": self.chat, "input": [{"type": "text", "text": self.order.text, "text_elements": []}]});
        if !self.order.model.is_empty() {
            params["model"] = json!(self.order.model);
        }
        if !self.order.effort.is_empty() {
            params["effort"] = json!(self.order.effort);
        }
        json!({"id": 3, "method": "turn/start", "params": params}).to_string()
    }

    fn starts(&mut self, id: &str, name: String, from: &str, task: String) -> Vec<Event> {
        if self.agents.iter().any(|(agent, _)| agent == id) {
            return Vec::new();
        }
        let name = if name.is_empty() { Some(first_line(&task, 40)).filter(|task| !task.is_empty()).unwrap_or(format!("Agent {}", self.agents.len() + 1)) } else { name };
        self.agents.push((id.into(), name.clone()));
        vec![Event::AgentStarts { id: id.into(), call: String::new(), name, from: from.into(), task }]
    }

    fn ends(&self, id: &str, ok: bool, report: String) -> Event {
        let said = || self.said.iter().rev().find(|(agent, _)| agent == id).map(|(_, said)| said.clone()).unwrap_or_default();
        Event::AgentEnds { id: id.into(), ok, report: if report.trim().is_empty() { said() } else { report } }
    }

    fn name(&self, id: &str) -> String {
        self.agents.iter().find(|(agent, _)| agent == id).map(|(_, name)| name.clone()).unwrap_or_default()
    }

    /// Something that is about its agents.
    fn about_agents(&mut self, item: &Value, completed: bool) -> Vec<Event> {
        if item["type"] == "subAgentActivity" {
            let id = text(&item["agentThreadId"]);
            return match item["kind"].as_str() {
                Some("started") => {
                    let name = text(&item["agentPath"]).rsplit('/').next().unwrap_or("").replace('_', " ");
                    self.starts(&id, name, "", String::new())
                }
                Some(kind @ ("completed" | "interrupted")) => vec![self.ends(&id, kind == "completed", String::new())],
                _ => Vec::new(),
            };
        }
        if !completed {
            return Vec::new();
        }
        let mut events = Vec::new();
        let (from, prompt) = (self.name(&text(&item["senderThreadId"])), text(&item["prompt"]));
        for id in item["receiverThreadIds"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            match item["tool"].as_str() {
                Some("spawnAgent") => events.extend(self.starts(id, String::new(), &from, prompt.clone())),
                Some("sendInput" | "sendMessage" | "followupTask") => {
                    events.extend(self.starts(id, String::new(), &from, prompt.clone()));
                    events.push(Event::AgentSays { from: from.clone(), to: self.name(id), text: prompt.clone() });
                }
                _ => {}
            }
        }
        for (id, state) in item["agentsStates"].as_object().into_iter().flatten() {
            if let Some(status @ ("completed" | "interrupted" | "errored" | "shutdown")) = state["status"].as_str() {
                events.push(self.ends(id, status == "completed", text(&state["message"])));
            }
        }
        events
    }

    fn item(&mut self, who: String, item: &Value, completed: bool) -> Vec<Event> {
        let id = text(&item["id"]);
        let ok = !matches!(item["status"].as_str(), Some("failed" | "declined"));
        let step = |title: &str, detail: String, output: String| {
            if completed {
                // (Sent twice on purpose: a chat that opens in the middle of a step still shows it.)
                vec![Event::ToolDone { who: who.clone(), id: id.clone(), output, ok }]
            } else {
                vec![Event::Tool { who: who.clone(), id: id.clone(), title: title.into(), detail }]
            }
        };
        match item["type"].as_str() {
            Some("fileChange") => {
                self.changes.retain(|(old, _)| *old != id);
                self.changes.push((id.clone(), item["changes"].clone()));
                let files = item["changes"].as_array().into_iter().flatten().map(|change| crate::ai::short(change["path"].as_str().unwrap_or("")));
                step("Edit", files.collect::<Vec<_>>().join(", "), String::new())
            }
            Some("commandExecution") => step("Run", first_line(&text(&item["command"]), 160), text(&item["aggregatedOutput"])),
            Some("webSearch") => step("Search the web", text(&item["query"]), String::new()),
            // Velora's own tools have simple names.
            Some("mcpToolCall") if item["server"] == "velora" => {
                let (title, detail) = crate::ai::tool_words(&format!("mcp__velora__{}", text(&item["tool"])), &item["arguments"]);
                step(&title, detail, String::new())
            }
            Some("mcpToolCall") => {
                let output = item["result"]["content"].as_array().into_iter().flatten().filter_map(|part| part["text"].as_str()).collect::<Vec<_>>().join("\n");
                step(&format!("{}: {}", text(&item["server"]), text(&item["tool"]).replace('_', " ")), first_line(&item["arguments"].to_string(), 160), output)
            }
            Some("reasoning") if completed => {
                let parts = item["summary"].as_array().into_iter().flatten().filter_map(|part| part.as_str().or(part["text"].as_str()));
                let thought = parts.collect::<Vec<_>>().join("\n");
                if thought.is_empty() { Vec::new() } else { vec![Event::Thought { who, text: thought }] }
            }
            Some("agentMessage") if !completed && who.is_empty() => vec![Event::NewMessage { who }],
            // An agent's message is shown whole.
            Some("agentMessage") if completed && !who.is_empty() => {
                self.said.push((who.clone(), text(&item["text"])));
                vec![Event::NewMessage { who: who.clone() }, Event::Text { who, text: text(&item["text"]) }]
            }
            Some("collabAgentToolCall" | "subAgentActivity") => self.about_agents(item, completed),
            _ => Vec::new(),
        }
    }

    fn failed(&self, why: &Value) -> Vec<Event> {
        // Some errors are JSON inside the text; show only their message.
        let why = why.as_str().unwrap_or("Codex stopped with an error.");
        let inner = serde_json::from_str::<Value>(why).ok().and_then(|json| json["error"]["message"].as_str().or(json["detail"].as_str()).map(String::from));
        let why = inner.unwrap_or(why.into());
        let low = why.to_lowercase();
        let why = if low.contains("401") || low.contains("not logged in") || low.contains("sign in") {
            "You aren't signed in to Codex. Open the Codex app or type codex in a terminal, sign in once, then try again here.".into()
        } else {
            why
        };
        vec![Event::Failed(why), Event::Done]
    }
}

impl Brain for Codex {
    fn start(&mut self, order: &Order) -> Vec<String> {
        self.order = order.clone();
        hello().iter().map(Value::to_string).chain([self.open_chat()]).collect()
    }

    fn ask(&mut self, order: &Order) -> Vec<String> {
        self.order = order.clone();
        vec![self.turn()]
    }

    fn read(&mut self, line: &Value) -> Vec<Event> {
        let params = &line["params"];
        let Some(method) = line["method"].as_str() else {
            // An answer to something Velora sent.
            let result = &line["result"];
            return match line["id"].as_u64() {
                Some(2) if line["error"].is_object() && self.order.session.is_some() => {
                    self.order.session = None; // the old chat is gone: start a new one
                    vec![Event::Send(self.open_chat())]
                }
                Some(2) if result.is_object() => {
                    self.chat = text(&result["thread"]["id"]);
                    vec![Event::Session(self.chat.clone()), Event::Send(self.turn())]
                }
                Some(4) => vec![Event::Limits(read_codex(&result["rateLimits"]))],
                _ if line["error"].is_object() => self.failed(&line["error"]["message"]),
                _ => Vec::new(),
            };
        };
        // An agent has a chat of its own.
        let chat = text(&params["threadId"]);
        let main = self.chat.is_empty() || chat.is_empty() || chat == self.chat;
        let who = if main { String::new() } else { chat };
        match method {
            "item/agentMessage/delta" if main => vec![Event::Text { who, text: text(&params["delta"]) }],
            "item/reasoning/summaryTextDelta" => vec![Event::Thought { who, text: text(&params["delta"]) }],
            "item/started" | "item/completed" => self.item(who, &params["item"], method == "item/completed"),
            "turn/plan/updated" if main => {
                let steps = params["plan"].as_array().into_iter().flatten().map(|step| Task {
                    text: text(&step["step"]),
                    step: match step["status"].as_str() {
                        Some("completed") => Step::Done,
                        Some("inProgress" | "in_progress") => Step::Doing,
                        _ => Step::Waiting,
                    },
                });
                vec![Event::Tasks(steps.collect())]
            }
            "thread/tokenUsage/updated" if main => vec![Event::Tokens(params["tokenUsage"]["last"]["totalTokens"].as_u64().unwrap_or(0))],
            "thread/tokenUsage/updated" => vec![Event::AgentDoes { id: who, doing: String::new(), tokens: params["tokenUsage"]["total"]["totalTokens"].as_u64().unwrap_or(0) }],
            "account/rateLimits/updated" => vec![Event::Limits(read_codex(&params["rateLimits"]))],
            "turn/completed" if !main => vec![self.ends(&who, params["turn"]["status"] == "completed", String::new())],
            "turn/completed" if params["turn"]["status"] == "failed" => self.failed(&params["turn"]["error"]["message"]),
            "turn/completed" => vec![Event::Done],
            "item/fileChange/requestApproval" => {
                let changes = self.changes.iter().find(|(id, _)| params["itemId"] == id.as_str()).map(|(_, changes)| changes.clone()).unwrap_or_default();
                vec![Event::Approve(Approval { id: line["id"].to_string(), call: text(&params["itemId"]), who, tool: "FileChange".into(), input: json!({"changes": changes}) })]
            }
            "item/commandExecution/requestApproval" => {
                let input = json!({"command": params["command"], "description": params["reason"]});
                vec![Event::Approve(Approval { id: line["id"].to_string(), call: text(&params["itemId"]), who, tool: "Bash".into(), input })]
            }
            "item/tool/requestUserInput" => {
                let asks = params["questions"].as_array().into_iter().flatten().map(|ask| Ask {
                    key: text(&ask["id"]),
                    text: text(&ask["question"]),
                    options: ask["options"].as_array().into_iter().flatten().map(|option| (text(&option["label"]), text(&option["description"]))).collect(),
                    many: false,
                    picked: Vec::new(),
                });
                vec![Event::Question(Question { id: line["id"].to_string(), input: Value::Null, asks: asks.collect() })]
            }
            // Codex wants something Velora has no card for: say so, so it goes on without it.
            _ if !line["id"].is_null() => vec![Event::Send(json!({"id": line["id"], "error": {"code": -32601, "message": "Velora can't do this"}}).to_string())],
            _ => Vec::new(),
        }
    }

    fn answer(&mut self, approval: &Approval, yes: bool) -> String {
        let id: Value = serde_json::from_str(&approval.id).unwrap_or_default();
        json!({"id": id, "result": {"decision": if yes { "accept" } else { "decline" }}}).to_string()
    }

    fn answer_question(&mut self, question: &Question) -> String {
        let id: Value = serde_json::from_str(&question.id).unwrap_or_default();
        let answers = question.asks.iter().map(|ask| {
            let picked: Vec<_> = ask.picked.iter().filter_map(|at| ask.options.get(*at)).map(|(answer, _)| answer.clone()).collect();
            (ask.key.clone(), json!({"answers": picked}))
        });
        json!({"id": id, "result": {"answers": Value::Object(answers.collect())}}).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn started() -> Codex {
        let mut codex = Codex::default();
        codex.start(&Order { text: "hi".into(), ..Default::default() });
        codex.read(&json!({"id": 2, "result": {"thread": {"id": "main"}}}));
        codex
    }

    #[test]
    fn asks_once_the_chat_is_open() {
        let mut codex = Codex::default();
        codex.start(&Order { text: "hi".into(), session: Some("old".into()), ..Default::default() });
        let events = codex.read(&json!({"id": 2, "error": {"message": "gone"}}));
        assert!(matches!(&events[0], Event::Send(line) if line.contains("thread/start")));
        let events = codex.read(&json!({"id": 2, "result": {"thread": {"id": "new"}}}));
        assert!(matches!(&events[1], Event::Send(line) if line.contains("turn/start") && line.contains("\"hi\"")));
    }

    #[test]
    fn an_agent_never_ends_the_answer() {
        let mut codex = started();
        let item = json!({"type": "collabAgentToolCall", "tool": "spawnAgent", "senderThreadId": "main", "receiverThreadIds": ["a"], "prompt": "Check the tests"});
        let events = codex.read(&json!({"method": "item/completed", "params": {"threadId": "main", "item": item}}));
        assert!(matches!(&events[0], Event::AgentStarts { name, .. } if name == "Check the tests"));
        codex.read(&json!({"method": "item/completed", "params": {"threadId": "a", "item": {"type": "agentMessage", "text": "All good"}}}));
        let events = codex.read(&json!({"method": "turn/completed", "params": {"threadId": "a", "turn": {"status": "completed"}}}));
        assert!(matches!(&events[..], [Event::AgentEnds { ok: true, report, .. }] if report == "All good"));
        assert!(matches!(&codex.read(&json!({"method": "turn/completed", "params": {"threadId": "main", "turn": {"status": "completed"}}}))[..], [Event::Done]));
    }

    #[test]
    fn asks_before_it_changes_files() {
        let mut codex = started();
        let item = json!({"type": "fileChange", "id": "c1", "changes": [{"path": "a.rs", "kind": {"type": "add"}, "diff": "fn main() {}"}]});
        codex.read(&json!({"method": "item/started", "params": {"threadId": "main", "item": item}}));
        let events = codex.read(&json!({"id": 9, "method": "item/fileChange/requestApproval", "params": {"threadId": "main", "itemId": "c1"}}));
        let Event::Approve(approval) = &events[0] else { panic!("no question") };
        assert_eq!(approval.input["changes"][0]["path"], "a.rs");
        assert_eq!(codex.answer(approval, true), r#"{"id":9,"result":{"decision":"accept"}}"#);
    }

    #[test]
    fn short_model_names_and_limits() {
        let models = read_models(&json!([{"id": "a", "displayName": "GPT-6-Sol"}, {"id": "gpt-6-luna", "displayName": "GPT-6-Luna", "isDefault": true, "supportedReasoningEfforts": [{"reasoningEffort": "low"}]}]));
        assert_eq!((models[0].name.as_str(), models[0].efforts.len()), ("6 Luna", 1));
    }
}
