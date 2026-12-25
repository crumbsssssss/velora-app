//! The AIs Velora can open: which ones there are, where their programs are, and what they all have in common.
//! Every AI is a program you installed and signed in to yourself. Velora starts it, writes lines of JSON to
//! it and reads lines of JSON back. How those lines look is different for each kind: see claude.rs, codex.rs
//! and acp.rs. They all turn them into the same `Event`s, so the rest of Velora never has to know.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};

use eframe::egui::Color32;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// How Velora talks to an AI's program.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Speaks {
    Claude,
    Codex,
    Acp, // the Agent Client Protocol, which many AI programs share
}

/// One AI you can open.
#[derive(Clone, Debug)]
pub struct Ai {
    pub key: String,
    pub name: String,
    pub speaks: Speaks,
    pub programs: Vec<String>, // the names its program can have
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub color: Color32,
    pub site: String, // where to get it
}

/// key, name, program names, arguments, settings, colour, where to get it.
type Row = (&'static str, &'static str, &'static str, &'static str, &'static [(&'static str, &'static str)], [u8; 3], &'static str);

/// OpenCode changes files without asking unless you tell it to ask. Goose too.
const OPENCODE_ASKS: &str = r#"{"permission":{"edit":"ask","bash":"ask"}}"#;

const MORE: [Row; 16] = [
    ("gemini", "Gemini", "gemini", "--acp", &[], [126, 200, 170], "https://geminicli.com"),
    ("opencode", "OpenCode", "opencode", "acp", &[("OPENCODE_CONFIG_CONTENT", OPENCODE_ASKS)], [214, 206, 190], "https://opencode.ai"),
    ("copilot", "Copilot", "copilot", "--acp", &[], [178, 156, 235], "https://github.com/features/copilot/cli"),
    ("cursor", "Cursor", "cursor-agent", "acp", &[], [205, 205, 212], "https://cursor.com/cli"),
    ("qwen", "Qwen Code", "qwen", "--acp", &[], [150, 140, 245], "https://github.com/QwenLM/qwen-code"),
    ("kimi", "Kimi", "kimi", "acp", &[], [120, 205, 215], "https://www.kimi.com/code"),
    ("grok", "Grok", "grok", "agent stdio", &[], [230, 225, 220], "https://x.ai/cli"),
    ("vibe", "Mistral Vibe", "vibe-acp", "", &[], [240, 190, 90], "https://github.com/mistralai/mistral-vibe"),
    ("goose", "Goose", "goose", "acp", &[("GOOSE_MODE", "approve")], [190, 210, 140], "https://goose-docs.ai"),
    ("auggie", "Auggie", "auggie", "--acp", &[], [140, 215, 150], "https://www.augmentcode.com/product/CLI"),
    ("junie", "Junie", "junie", "--acp=true", &[], [160, 225, 110], "https://junie.jetbrains.com"),
    ("kiro", "Kiro", "kiro-cli", "acp", &[], [200, 150, 230], "https://kiro.dev/cli"),
    ("cline", "Cline", "cline", "--acp", &[], [225, 170, 190], "https://cline.bot"),
    ("qoder", "Qoder", "qodercli", "--acp", &[], [130, 220, 190], "https://qoder.com/cli"),
    ("antigravity", "Antigravity", "agy", "acp", &[], [120, 170, 235], "https://antigravity.google"),
    ("hermes", "Hermes", "hermes", "acp", &[], [235, 200, 120], "https://hermes-agent.nousresearch.com"),
];

pub const CLAUDE: Color32 = Color32::from_rgb(216, 119, 87); // Claude is always orange
pub const CODEX: Color32 = Color32::from_rgb(140, 170, 255); // and Codex always blue

/// Not offered any more. Who has one on this computer, or a chat with it, keeps it.
pub const QUIET: [&str; 7] = ["opencode", "auggie", "junie", "kiro", "cline", "qoder", "antigravity"];

/// Every AI Velora knows, and the ones you added yourself (addons.rs).
pub fn all() -> Vec<Ai> {
    let ai = |key: &str, name: &str, speaks, programs: &str, args: &str, env: &[(&str, &str)], color, site: &str| Ai {
        key: key.into(),
        name: name.into(),
        speaks,
        programs: vec![programs.into()],
        args: args.split_whitespace().map(str::to_string).collect(),
        env: env.iter().map(|(name, value)| (name.to_string(), value.to_string())).collect(),
        color,
        site: site.into(),
    };
    let mut all = vec![
        ai("claude", "Claude", Speaks::Claude, "claude", "", &[], CLAUDE, "https://claude.com/claude-code"),
        ai("codex", "Codex", Speaks::Codex, "codex", "", &[], CODEX, "https://openai.com/codex"),
    ];
    all.extend(MORE.map(|(key, name, program, args, env, [r, g, b], site)| ai(key, name, Speaks::Acp, program, args, env, Color32::from_rgb(r, g, b), site)));
    all.extend(crate::addons::own_ais());
    all
}

impl Ai {
    /// Where its program is. None: not installed.
    pub fn program(&self) -> Option<PathBuf> {
        let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default();
        self.programs.iter().find_map(|program| find(program)).or_else(|| match self.speaks {
            // Their installers don't always put them on the PATH.
            Speaks::Claude => Some(home().join(".local/bin").join(if cfg!(windows) { "claude.exe" } else { "claude" })).filter(|file| file.is_file()),
            Speaks::Codex => Some(local.join(r"Programs\OpenAI\Codex\bin\codex.exe")).filter(|file| file.is_file()).or_else(|| {
                // The Codex app keeps each version in its own folder; take the newest.
                let all = std::fs::read_dir(local.join(r"OpenAI\Codex\bin")).ok()?.flatten().map(|dir| dir.path().join("codex.exe"));
                all.filter(|file| file.is_file()).max_by_key(|file| file.metadata().and_then(|data| data.modified()).ok())
            }),
            Speaks::Acp => None,
        })
    }
}

pub fn home() -> PathBuf {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default()
}

/// Looks for a program on the PATH.
pub fn find(program: &str) -> Option<PathBuf> {
    if Path::new(program).is_absolute() {
        return Some(PathBuf::from(program)).filter(|file| file.is_file());
    }
    let endings: &[&str] = if cfg!(windows) { &[".exe", ".cmd"] } else { &[""] };
    let path = std::env::var_os("PATH")?;
    // (VS Code puts a stand-in for Copilot there, which only offers to install the real one.)
    let folders = std::env::split_paths(&path).filter(|folder| !folder.to_string_lossy().contains("copilot-shim"));
    folders.flat_map(|folder| endings.iter().map(move |end| folder.join(format!("{program}{end}")))).find(|file| file.is_file())
}

/// A model you can pick.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Model {
    pub id: String,
    pub name: String,
    pub efforts: Vec<String>,
}

/// The family of a model and how new it is: "Opus 5.6" is ("opus", [5, 6]).
fn family(name: &str) -> (String, Vec<u32>) {
    let (mut words, mut version) = (Vec::new(), Vec::new());
    for part in name.to_lowercase().split(|c: char| !c.is_alphanumeric() && c != '.') {
        let numbers: Option<Vec<u32>> = part.trim_start_matches('v').split('.').map(|number| number.parse().ok()).collect();
        match numbers {
            // (A number like 20251001 is a day, not a version.)
            Some(numbers) if version.is_empty() && numbers[0] < 1000 => version = numbers,
            Some(_) => {}
            None if part.is_empty() || ["preview", "latest"].contains(&part) => {}
            None => words.push(part.to_string()),
        }
    }
    (words.join(" "), version)
}

/// The models you most likely want: the newest of each family, four at most. The others are the second list.
pub fn newest(models: &[Model]) -> (Vec<&Model>, Vec<&Model>) {
    let families: Vec<_> = models.iter().map(|model| family(&model.name)).collect();
    let mut main = Vec::new();
    let mut other = Vec::new();
    for (model, (name, version)) in models.iter().zip(&families) {
        let old = families.iter().any(|(other, newer)| other == name && newer > version);
        if old || main.len() == 4 { other.push(model) } else { main.push(model) }
    }
    (main, other)
}

#[test]
fn newest_models_first() {
    let models: Vec<Model> = ["Opus 5.6", "Sonnet 5.6", "Fable 5.2", "Haiku 5.5", "Opus 5.5", "Haiku 4.5", "Opus 5", "Opus 4.10"].map(|name| Model { name: name.into(), ..Default::default() }).to_vec();
    let names = |list: Vec<&Model>| list.iter().map(|model| model.name.clone()).collect::<Vec<_>>();
    let (main, old) = newest(&models);
    assert_eq!((names(main), old.len()), (vec!["Opus 5.6".to_string(), "Sonnet 5.6".into(), "Fable 5.2".into(), "Haiku 5.5".into()], 4));
    // The same for the others, however they write their names.
    let models: Vec<Model> = ["6 Luna", "5.6 Luna", "gemini-3.5-pro", "gemini-2.5-pro", "Flash", "a", "b"].map(|name| Model { name: name.into(), ..Default::default() }).to_vec();
    let (main, old) = newest(&models);
    assert_eq!((names(main), names(old)), (vec!["6 Luna".to_string(), "gemini-3.5-pro".into(), "Flash".into(), "a".into()], vec!["5.6 Luna".to_string(), "gemini-2.5-pro".into(), "b".into()]));
}

/// Something an AI wants to do and may not do before you say yes.
#[derive(Clone, Debug, Default)]
pub struct Approval {
    pub id: String,   // the AI's own name for this question
    pub call: String, // the tool call it is about
    pub who: String,  // the agent that asks; empty: the AI itself
    pub tool: String,
    pub input: Value,
}

/// A question with answers to pick from.
#[derive(Clone, Debug, Default)]
pub struct Question {
    pub id: String,
    pub input: Value,
    pub asks: Vec<Ask>,
}

#[derive(Clone, Debug, Default)]
pub struct Ask {
    pub key: String,
    pub text: String,
    pub options: Vec<(String, String)>, // the answer, and what it means
    pub many: bool,
    pub picked: Vec<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Step {
    #[default]
    Waiting,
    Doing,
    Done,
    Failed,
}

/// One thing on an AI's own to-do list.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub text: String,
    pub step: Step,
}

/// What an AI did, in Velora's words. `who` is the agent it is about; empty means the AI itself.
#[derive(Clone, Debug)]
pub enum Event {
    Send(String), // a line Velora has to send back to the program
    Text { who: String, text: String },
    NewMessage { who: String },
    Thought { who: String, text: String },
    Tool { who: String, id: String, title: String, detail: String },
    ToolDone { who: String, id: String, output: String, ok: bool },
    Approve(Approval),
    Question(Question),
    AgentStarts { id: String, call: String, name: String, from: String, task: String },
    AgentDoes { id: String, doing: String, tokens: u64 },
    AgentEnds { id: String, ok: bool, report: String },
    AgentSays { from: String, to: String, text: String },
    Tasks(Vec<Task>),
    Commands(Vec<(String, String)>),
    Models(Vec<Model>, String), // and the one it uses now
    Session(String),
    Tokens(u64),
    Limits(Vec<crate::usage::Window>),
    Failed(String),
    Done,
}

/// Everything an AI needs to know to start an answer.
#[derive(Clone, Debug, Default)]
pub struct Order {
    pub name: String, // the chat's name is the AI's name
    pub text: String,
    pub model: String,
    pub effort: String,
    pub ultra: bool, // Claude's Ultracode, next to any effort
    pub folder: PathBuf,
    pub session: Option<String>, // the chat to carry on
    pub copy: bool,              // leave the old chat how it is
    pub about: String,           // what Velora tells it about the canvas, your skills and its neighbours
    pub tools: Vec<Server>,      // the team chat, and your connections
    pub more: Vec<PathBuf>,      // other folders you allowed
    pub reads_all: bool,         // may it read outside its folders without asking?
    pub closed: Vec<String>,     // files it may never read, like .env
}

/// A tool server (MCP) an AI can use.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Server {
    pub name: String,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub url: String, // for one on the internet; it has no command then
}

/// One AI's language: from Velora's orders to lines of JSON, and back. No windows, files or programs in here,
/// so the tests can play recorded lines.
pub trait Brain {
    /// The program's arguments, and lines to send first.
    fn start(&mut self, order: &Order) -> Vec<String>;
    /// The next question, for a program that is still open.
    fn ask(&mut self, order: &Order) -> Vec<String>;
    fn read(&mut self, line: &Value) -> Vec<Event>;
    fn answer(&mut self, approval: &Approval, yes: bool) -> String;
    fn answer_question(&mut self, _question: &Question) -> String {
        String::new()
    }
    /// Lines that ask it to stop. Empty: its program has to be ended.
    fn stop(&mut self) -> Vec<String> {
        Vec::new()
    }
    /// Does its program stay open between answers?
    fn stays(&self) -> bool {
        false
    }
}

/// A program that is running, and the lines it wrote.
pub struct Link {
    child: Child,
    input: Option<ChildStdin>,
    lines: Receiver<(String, bool)>,
    pub errors: Vec<String>, // the last things it said on its error output
}

/// Keeps a program from opening a black window of its own.
pub fn quiet(command: &mut Command) -> &mut Command {
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(command, 0x0800_0000); // CREATE_NO_WINDOW
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(command, 0); // so everything it starts can be stopped with it
    command
}

impl Link {
    pub fn open(mut command: Command, wake: impl Fn() + Send + Clone + 'static) -> std::io::Result<Link> {
        let mut child = quiet(&mut command).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
        let (send, lines) = channel();
        let out: [(Box<dyn std::io::Read + Send>, bool); 2] =
            [(Box::new(child.stdout.take().expect("piped")), false), (Box::new(child.stderr.take().expect("piped")), true)];
        for (pipe, error) in out {
            let (send, wake) = (send.clone(), wake.clone());
            std::thread::spawn(move || {
                let mut pipe = BufReader::new(pipe);
                let mut bytes = Vec::new();
                while pipe.read_until(b'\n', &mut bytes).is_ok_and(|size| size > 0) {
                    let line = String::from_utf8_lossy(&bytes).trim_end_matches(['\r', '\n']).to_string();
                    bytes.clear();
                    if send.send((line, error)).is_err() {
                        break;
                    }
                    wake();
                }
                drop(send);
                wake();
            });
        }
        Ok(Link { input: child.stdin.take(), child, lines, errors: Vec::new() })
    }

    /// The lines since the last look. The second one is true once the program has ended.
    pub fn read(&mut self) -> (Vec<String>, bool) {
        let mut lines = Vec::new();
        // (Not endless: a program that never stops writing may not freeze the window.)
        while lines.len() < 2000 {
            match self.lines.try_recv() {
                Ok((line, false)) => lines.push(line),
                Ok((line, true)) => {
                    self.errors.push(line);
                    if self.errors.len() > 40 {
                        self.errors.remove(0);
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => return (lines, false),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => return (lines, true),
            }
        }
        (lines, false)
    }

    pub fn send(&mut self, line: &str) {
        if let Some(input) = &mut self.input {
            let _ = writeln!(input, "{line}").and_then(|()| input.flush());
        }
    }

    /// Nothing more to say: most programs end by themselves then.
    pub fn close(&mut self) {
        self.input = None;
    }

    /// Ends the program and everything it started.
    pub fn stop(&mut self) {
        let id = self.child.id().to_string();
        let mut kill = if cfg!(windows) { Command::new("taskkill") } else { Command::new("kill") };
        if cfg!(windows) { kill.args(["/PID", &id, "/T", "/F"]) } else { kill.args(["-TERM", &format!("-{id}")]) };
        let _ = quiet(&mut kill).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
        let _ = self.child.kill();
    }

    pub fn code(&mut self) -> Option<i32> {
        self.child.wait().ok()?.code()
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        if !matches!(self.child.try_wait(), Ok(Some(_))) {
            self.stop();
        }
        let _ = self.child.wait();
    }
}

/// Starts an AI's program and gives it its first question.
pub fn open(ai: &Ai, order: &Order, wake: impl Fn() + Send + Clone + 'static) -> Result<(Link, Box<dyn Brain>), String> {
    let program = ai.program().ok_or_else(|| format!("{} isn't on this computer yet. Get it from {}, sign in once, then try again.", ai.name, ai.site))?;
    let mut brain: Box<dyn Brain> = match ai.speaks {
        Speaks::Claude => Box::new(crate::claude::Claude::default()),
        Speaks::Codex => Box::new(crate::codex::Codex::default()),
        Speaks::Acp => Box::new(crate::acp::Acp::new(&ai.name)),
    };
    let mut command = Command::new(program);
    command.args(&ai.args).current_dir(&order.folder).env("FORCE_COLOR", "0").env("NO_COLOR", "1");
    command.envs(ai.env.iter().map(|(name, value)| (name, value)));
    match ai.speaks {
        Speaks::Claude => crate::claude::arguments(&mut command, order)?,
        Speaks::Codex => _ = command.arg("app-server"),
        Speaks::Acp => {}
    }
    let lines = brain.start(order);
    let mut link = Link::open(command, wake).map_err(|e| format!("Could not start {}: {e}", ai.name))?;
    lines.iter().for_each(|line| link.send(line));
    Ok((link, brain))
}

/// The text of a JSON value, or nothing.
pub fn text(value: &Value) -> String {
    value.as_str().unwrap_or("").to_string()
}

/// A path the way people read it: "~\hello\src\main.rs".
pub fn short(path: &str) -> String {
    let home = home().display().to_string();
    match path.strip_prefix(&home) {
        Some(rest) if !home.is_empty() => format!("~{rest}"),
        _ => path.to_string(),
    }
}

/// The first line of a text, cut off when it is long.
pub fn first_line(text: &str, most: usize) -> String {
    let line = text.trim().lines().next().unwrap_or("");
    if line.chars().count() > most { line.chars().take(most).collect::<String>() + "…" } else { line.to_string() }
}

/// What a tool call does, in a few words: ("Edit", "~\hello\src\main.rs").
pub fn tool_words(name: &str, input: &Value) -> (String, String) {
    let path = || short(input["file_path"].as_str().or(input["notebook_path"].as_str()).or(input["path"].as_str()).unwrap_or(""));
    let pick = |key: &str| first_line(input[key].as_str().unwrap_or(""), 160);
    match name {
        "Read" => ("Read".into(), path()),
        "Write" => ("Write".into(), path()),
        "Edit" | "MultiEdit" | "NotebookEdit" => ("Edit".into(), path()),
        "Bash" | "PowerShell" => ("Run".into(), pick("command")),
        "Glob" | "Grep" => ("Search".into(), pick("pattern")),
        "WebSearch" => ("Search the web".into(), pick("query")),
        "WebFetch" => ("Open".into(), pick("url")),
        "Skill" => ("Use skill".into(), pick("skill")),
        "Agent" | "Task" => ("Start agent".into(), pick("description")),
        "mcp__velora__team_chat" => ("Team chat".into(), pick("message")),
        "mcp__velora__show_image" => ("Show a picture".into(), path()),
        "mcp__velora__ask_access" => ("Ask for access".into(), pick("why")),
        "mcp__velora__vault_search" => ("Search the vault".into(), pick("words")),
        "mcp__velora__vault_read" => ("Read a note".into(), pick("name")),
        "mcp__velora__vault_write" => ("Write a note".into(), pick("name")),
        "mcp__velora__project_note" => ("Save for this project".into(), pick("text")),
        "mcp__velora__start_helper" => ("Start a helper".into(), pick("name")),
        "mcp__velora__name_helper" => ("Name a helper".into(), pick("name")),
        "mcp__velora__live_card" => ("Live card".into(), pick("title")),
        "mcp__velora__remember" => ("Remember".into(), pick("text")),
        other => {
            let input = if input.as_object().is_none_or(|map| map.is_empty()) { String::new() } else { first_line(&input.to_string(), 160) };
            (other.trim_start_matches("mcp__").replace("__", ": ").replace('_', " "), input)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn says_what_a_tool_does() {
        assert_eq!(tool_words("Bash", &json!({"command": "cargo test\nsecond line"})), ("Run".into(), "cargo test".into()));
        assert_eq!(tool_words("mcp__github__list_issues", &json!({})).0, "github: list issues");
        assert_eq!(first_line("abcdef", 3), "abc…");
    }

    #[test]
    fn every_ai_has_its_own_key() {
        let all = all();
        let keys: std::collections::BTreeSet<_> = all.iter().map(|ai| &ai.key).collect();
        assert_eq!(keys.len(), all.len());
        assert_eq!((all[0].color, all[1].color), (CLAUDE, CODEX));
    }
}
