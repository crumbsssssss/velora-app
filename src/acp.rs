//! Every other AI: Gemini, OpenCode, Copilot and more speak the same language, the Agent Client Protocol
//! (https://agentclientprotocol.com): JSON-RPC, one message per line. So one file is enough for all of them.

use serde_json::{Value, json};

use crate::ai::{Approval, Brain, Event, Model, Order, Step, Task, first_line, short, text};

#[derive(Default)]
pub struct Acp {
    name: String,
    order: Order,
    chat: String,
    can_load: bool,  // can it open an old chat again?
    loading: bool,   // it repeats the old chat; that is already on the screen
    told: bool,      // does it know about the canvas?
    models: Vec<Model>,
    model_setting: Option<String>, // the setting that picks its model, if it has one
    calls: Vec<(String, Value)>,   // what it said about its tool calls, for the Yes/No card
    asked: u64,      // the number of the question it is answering
}

const NEW: u64 = 2;
const LOAD: u64 = 3;
const FIRST: u64 = 100;

impl Acp {
    pub fn new(name: &str) -> Acp {
        Acp { name: name.into(), asked: FIRST, ..Default::default() }
    }

    fn call(id: u64, method: &str, params: Value) -> String {
        json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string()
    }

    fn open_chat(&mut self) -> String {
        let tools: Vec<_> = self.order.tools.iter().map(|server| if server.url.is_empty() { json!({"name": server.name, "command": server.command, "args": server.args, "env": []}) } else { json!({"type": "http", "name": server.name, "url": server.url, "headers": []}) }).collect();
        let mut params = json!({"cwd": self.order.folder, "mcpServers": tools});
        match self.order.session.clone().filter(|_| self.can_load) {
            Some(chat) => {
                self.chat = chat.clone();
                self.loading = true;
                self.told = true;
                params["sessionId"] = json!(chat);
                Acp::call(LOAD, "session/load", params)
            }
            None => Acp::call(NEW, "session/new", params),
        }
    }

    /// The question, after picking the model.
    fn prompt(&mut self) -> Vec<String> {
        let mut lines = Vec::new();
        let model = &self.order.model;
        if self.models.iter().any(|known| known.id == *model) {
            lines.push(match &self.model_setting {
                Some(setting) => Acp::call(4, "session/set_config_option", json!({"sessionId": self.chat, "configId": setting, "value": model})),
                None => Acp::call(4, "session/set_model", json!({"sessionId": self.chat, "modelId": model})),
            });
        }
        let mut text = self.order.text.clone();
        if !std::mem::replace(&mut self.told, true) && !text.starts_with('/') {
            text = format!("(About where you are:\n{}\n)\n\n{text}", self.order.about);
        }
        self.asked += 1;
        lines.push(Acp::call(self.asked, "session/prompt", json!({"sessionId": self.chat, "prompt": [{"type": "text", "text": text}]})));
        lines
    }

    fn read_models(&mut self, result: &Value) -> Option<Event> {
        let setting = result["configOptions"].as_array().into_iter().flatten().find(|option| option["category"] == "model" || option["id"] == "model");
        let now;
        if let Some(setting) = setting {
            self.model_setting = Some(text(&setting["id"]));
            now = text(&setting["currentValue"]);
            // The choices can be in groups.
            let choices = setting["options"].as_array().into_iter().flatten().flat_map(|option| option["options"].as_array().cloned().unwrap_or(vec![option.clone()]));
            self.models = choices.map(|option| Model { id: text(&option["value"]), name: text(&option["name"]), efforts: Vec::new() }).collect();
        } else {
            now = text(&result["models"]["currentModelId"]);
            let choices = result["models"]["availableModels"].as_array().into_iter().flatten();
            self.models = choices.map(|model| Model { id: text(&model["modelId"]), name: text(&model["name"]), efforts: Vec::new() }).collect();
        }
        (!self.models.is_empty()).then(|| Event::Models(self.models.clone(), now))
    }

    fn failed(&self, error: &Value) -> Vec<Event> {
        let why = error["message"].as_str().unwrap_or("It stopped with an error.");
        let sign_in = error["code"] == -32000 || why.to_lowercase().contains("auth");
        let why = if sign_in {
            format!("You aren't signed in to {}. Open a terminal, start it there and sign in once, then try again here. ({why})", self.name)
        } else {
            format!("{}: {why}", self.name)
        };
        vec![Event::Failed(why), Event::Done]
    }

    fn update(&mut self, update: &Value) -> Vec<Event> {
        let who = String::new();
        let id = text(&update["toolCallId"]);
        match update["sessionUpdate"].as_str() {
            Some("available_commands_update") => {
                let commands = update["availableCommands"].as_array().into_iter().flatten();
                vec![Event::Commands(commands.map(|command| (text(&command["name"]), first_line(&text(&command["description"]), 90))).collect())]
            }
            _ if self.loading => Vec::new(),
            Some("agent_message_chunk") => vec![Event::Text { who, text: text(&update["content"]["text"]) }],
            Some("agent_thought_chunk") => vec![Event::Thought { who, text: text(&update["content"]["text"]) }],
            Some("tool_call") => {
                self.remember(update);
                let place = short(update["locations"][0]["path"].as_str().unwrap_or(""));
                let command = update["rawInput"]["command"].as_str().unwrap_or("");
                let detail = if command.is_empty() { place } else { first_line(command, 160) };
                let mut events = vec![Event::Tool { who: who.clone(), id: id.clone(), title: text(&update["title"]), detail }];
                events.extend(done(who, id, update));
                events
            }
            Some("tool_call_update") => {
                self.remember(update);
                done(who, id, update).into_iter().collect()
            }
            Some("plan") => {
                let steps = update["entries"].as_array().into_iter().flatten().map(|entry| Task {
                    text: text(&entry["content"]),
                    step: match entry["status"].as_str() {
                        Some("completed") => Step::Done,
                        Some("in_progress") => Step::Doing,
                        _ => Step::Waiting,
                    },
                });
                vec![Event::Tasks(steps.collect())]
            }
            _ => Vec::new(),
        }
    }

    /// Keeps the newest things it said about a tool call.
    fn remember(&mut self, update: &Value) {
        let id = text(&update["toolCallId"]);
        let at = self.calls.iter().position(|(call, _)| *call == id).unwrap_or_else(|| {
            self.calls.push((id, json!({})));
            self.calls.len() - 1
        });
        for (key, value) in update.as_object().into_iter().flatten().filter(|(_, value)| !value.is_null()) {
            self.calls[at].1[key] = value.clone();
        }
    }
}

/// The end of a tool call, with what came out of it.
fn done(who: String, id: String, update: &Value) -> Option<Event> {
    let ok = match update["status"].as_str() {
        Some("completed") => true,
        Some("failed") => false,
        _ => return None,
    };
    let output = update["content"].as_array().into_iter().flatten().filter_map(|part| part["content"]["text"].as_str()).collect::<Vec<_>>().join("\n");
    Some(Event::ToolDone { who, id, output, ok })
}

impl Brain for Acp {
    fn start(&mut self, order: &Order) -> Vec<String> {
        self.order = order.clone();
        // Velora doesn't change files for it: the AI does that itself, after you say yes.
        let can = json!({"fs": {"readTextFile": false, "writeTextFile": false}, "terminal": false});
        let me = json!({"name": "velora", "title": "Velora", "version": env!("CARGO_PKG_VERSION")});
        vec![Acp::call(1, "initialize", json!({"protocolVersion": 1, "clientCapabilities": can, "clientInfo": me}))]
    }

    fn ask(&mut self, order: &Order) -> Vec<String> {
        self.order = order.clone();
        self.prompt()
    }

    fn read(&mut self, line: &Value) -> Vec<Event> {
        let params = &line["params"];
        match line["method"].as_str() {
            Some("session/update") => return self.update(&params["update"]),
            Some("session/request_permission") => {
                self.remember(&params["toolCall"]);
                let call = text(&params["toolCall"]["toolCallId"]);
                let mut input = self.calls.iter().find(|(id, _)| *id == call).map(|(_, input)| input.clone()).unwrap_or_default();
                input["answers"] = params["options"].clone();
                return vec![Event::Approve(Approval { id: line["id"].to_string(), call, who: String::new(), tool: "Acp".into(), input })];
            }
            Some(_) if !line["id"].is_null() => {
                return vec![Event::Send(json!({"jsonrpc": "2.0", "id": line["id"], "error": {"code": -32601, "message": "Velora can't do this"}}).to_string())];
            }
            Some(_) => return Vec::new(),
            None => {}
        }
        let result = &line["result"];
        match line["id"].as_u64() {
            Some(LOAD) if line["error"].is_object() => {
                // The old chat is gone: start a new one.
                (self.loading, self.told, self.order.session) = (false, false, None);
                vec![Event::Send(self.open_chat())]
            }
            Some(4) if line["error"].is_object() => Vec::new(), // it keeps its own model
            _ if line["error"].is_object() => self.failed(&line["error"]),
            Some(1) => {
                self.can_load = result["agentCapabilities"]["loadSession"] == true;
                vec![Event::Send(self.open_chat())]
            }
            Some(NEW | LOAD) => {
                self.loading = false;
                if let Some(chat) = result["sessionId"].as_str() {
                    self.chat = chat.into();
                }
                let models = self.read_models(result);
                [Event::Session(self.chat.clone())].into_iter().chain(models).chain(self.prompt().into_iter().map(Event::Send)).collect()
            }
            Some(id) if id == self.asked => match result["stopReason"].as_str() {
                Some("refusal") => vec![Event::Failed(format!("{} didn't want to answer this.", self.name)), Event::Done],
                _ => vec![Event::Done],
            },
            _ => Vec::new(),
        }
    }

    fn answer(&mut self, approval: &Approval, yes: bool) -> String {
        let id: Value = serde_json::from_str(&approval.id).unwrap_or_default();
        // "Always" is never picked: Velora asks every time.
        let kind = if yes { "allow_once" } else { "reject_once" };
        let options = approval.input["answers"].as_array();
        let pick = options.into_iter().flatten().find(|option| option["kind"] == kind).map(|option| option["optionId"].clone());
        let outcome = pick.map_or(json!({"outcome": "cancelled"}), |option| json!({"outcome": "selected", "optionId": option}));
        json!({"jsonrpc": "2.0", "id": id, "result": {"outcome": outcome}}).to_string()
    }

    fn stop(&mut self) -> Vec<String> {
        if self.chat.is_empty() {
            return Vec::new();
        }
        vec![json!({"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": self.chat}}).to_string()]
    }

    fn stays(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_a_chat_and_answers() {
        let mut acp = Acp::new("Gemini");
        acp.start(&Order { text: "hi".into(), model: "pro".into(), about: "canvas".into(), ..Default::default() });
        let events = acp.read(&json!({"id": 1, "result": {"agentCapabilities": {}}}));
        assert!(matches!(&events[0], Event::Send(line) if line.contains("session/new")));
        let events = acp.read(&json!({"id": 2, "result": {"sessionId": "s", "models": {"currentModelId": "flash", "availableModels": [{"modelId": "flash", "name": "Flash"}, {"modelId": "pro", "name": "Pro"}]}}}));
        assert!(matches!(&events[1], Event::Models(models, now) if models.len() == 2 && now == "flash"));
        assert!(matches!(&events[2], Event::Send(line) if line.contains("set_model") && line.contains("pro")));
        assert!(matches!(&events[3], Event::Send(line) if line.contains("canvas") && line.contains("hi")));
        let events = acp.read(&json!({"method": "session/update", "params": {"update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "Hello"}}}}));
        assert!(matches!(&events[0], Event::Text { text, .. } if text == "Hello"));
        assert!(matches!(&acp.read(&json!({"id": 101, "result": {"stopReason": "end_turn"}}))[..], [Event::Done]));
        // It already knows about the canvas now.
        assert!(!acp.ask(&Order { text: "more".into(), about: "canvas".into(), ..Default::default() }).concat().contains("canvas"));
    }

    #[test]
    fn asks_and_never_says_always() {
        let mut acp = Acp::new("Gemini");
        acp.read(&json!({"method": "session/update", "params": {"update": {"sessionUpdate": "tool_call", "toolCallId": "c", "title": "Write a.txt", "content": [{"type": "diff", "path": "a.txt", "newText": "hi"}]}}}));
        let options = json!([{"optionId": "always", "kind": "allow_always"}, {"optionId": "once", "kind": "allow_once"}, {"optionId": "no", "kind": "reject_once"}]);
        let events = acp.read(&json!({"id": 5, "method": "session/request_permission", "params": {"toolCall": {"toolCallId": "c"}, "options": options}}));
        let Event::Approve(approval) = &events[0] else { panic!("no question") };
        assert_eq!(approval.input["content"][0]["path"], "a.txt");
        assert!(acp.answer(approval, true).contains("\"once\""));
        assert!(acp.answer(approval, false).contains("\"no\""));
    }

    #[test]
    fn says_when_you_are_not_signed_in() {
        let mut acp = Acp::new("Gemini");
        let events = acp.read(&json!({"id": 2, "error": {"code": -32000, "message": "Authentication required"}}));
        assert!(matches!(&events[0], Event::Failed(why) if why.contains("signed in to Gemini")));
    }
}
