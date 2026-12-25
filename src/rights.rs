//! What an AI may do in a chat without asking you. You pick it for each chat; a new chat always asks first.
//! Every AI asks Velora, and Velora says yes or no for you. So undo works in all of them.

use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::ai::Approval;
use crate::look::Icon;
use crate::space::Card;

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub enum Rights {
    Free,
    Auto,
    Edits,
    #[default]
    Ask,
    Plan,
}

impl Rights {
    pub const ALL: [Rights; 5] = [Rights::Free, Rights::Auto, Rights::Edits, Rights::Ask, Rights::Plan];

    pub fn name(self) -> &'static str {
        match self {
            Rights::Free => "No guardrails",
            Rights::Auto => "Auto",
            Rights::Edits => "Accept edits",
            Rights::Ask => "Ask first",
            Rights::Plan => "Plan only",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Rights::Free => "It changes files and runs commands without asking. Only your closed files, your screen, other folders and helpers are still asked for.",
            Rights::Auto => "Changes in its folder and usual commands go through. It asks before risky ones, like deleting or installing.",
            Rights::Edits => "Changes to files in its folder go through. It asks before commands.",
            Rights::Ask => "It asks before every change and every command.",
            Rights::Plan => "It only reads and makes a plan. It can't change files or run commands.",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Rights::Free => Icon::Play,
            Rights::Auto => Icon::Again,
            Rights::Edits => Icon::Pencil,
            Rights::Ask => Icon::Lock,
            Rights::Plan => Icon::Note,
        }
    }
}

/// What goes along with each message in a chat that may only plan.
pub const PLAN: &str = "\n\n(The user picked \"Plan only\" for now: only read and answer with a plan. Changing files and running commands is switched off, so don't try it.)";

/// Commands with one of these words are asked for in "Auto".
const RISKY: [&str; 66] = [
    "rm", "rmdir", "rd", "del", "erase", "remove-item", "ri", "format", "diskpart", "shutdown", "restart-computer", "stop-computer", "reg", "regedit", "set-itemproperty", "sudo", "su", "runas", "takeown", "icacls", "chmod", "chown", "kill",
    "pkill", "taskkill", "stop-process", "curl", "wget", "invoke-webrequest", "iwr", "invoke-restmethod", "irm", "iex", "invoke-expression", "ssh", "scp", "sftp", "ftp", "publish", "push", "deploy", "reset", "clean", "install", "uninstall",
    "add-apppackage", "winget", "choco", "scoop", "dd", "mkfs", "encodedcommand", "enc", "crontab", "schtasks", "netsh", "gh", "docker", "start-process", "new-service", "sc", "force", "setx", "truncate", "eval", "move-item",
];

/// Yes, no, or None: you decide.
pub fn decide(card: &Card, approval: &Approval, closed: &[String]) -> Option<bool> {
    let tool = approval.tool.as_str();
    // Your screen, other folders and a helper on another plan are always yours to decide.
    if ["Folder", "Screen", "Helper"].contains(&tool) {
        return None;
    }
    let (files, command) = (files(approval), command(approval));
    let shut = files.iter().any(|file| is_closed(&file.to_string_lossy(), closed)) || command.as_ref().is_some_and(|words| is_closed(words, closed));
    let edits = !files.is_empty() && files.iter().all(|file| inside(card, file));
    match card.rights {
        Rights::Ask => None,
        Rights::Plan => (command.is_some() || !files.is_empty() || tool == "Acp" && approval.input["kind"] != "read").then_some(false),
        _ if shut => None,
        Rights::Free => Some(true),
        Rights::Auto => (edits || command.is_some_and(|words| !risky(&words))).then_some(true),
        Rights::Edits => edits.then_some(true),
    }
}

/// The files it wants to change.
fn files(approval: &Approval) -> Vec<PathBuf> {
    let input = &approval.input;
    let all = |list: &serde_json::Value| list.as_array().into_iter().flatten().filter_map(|one| one["path"].as_str()).map(PathBuf::from).collect();
    match approval.tool.as_str() {
        "Write" | "Edit" | "MultiEdit" | "NotebookEdit" => ["file_path", "notebook_path"].iter().filter_map(|key| input[*key].as_str()).map(PathBuf::from).collect(),
        "FileChange" => all(&input["changes"]),
        "Acp" if input["kind"] == "edit" => all(&input["locations"]),
        _ => Vec::new(),
    }
}

/// The command it wants to run.
fn command(approval: &Approval) -> Option<String> {
    let words = |value: &serde_json::Value| match value {
        serde_json::Value::Array(all) => all.iter().filter_map(|one| one.as_str()).collect::<Vec<_>>().join(" "),
        other => crate::ai::text(other),
    };
    match approval.tool.as_str() {
        "Bash" | "PowerShell" => Some(words(&approval.input["command"])),
        "Acp" if approval.input["kind"] == "execute" => Some(format!("{} {}", words(&approval.input["title"]), words(&approval.input["rawInput"]["command"]))),
        _ => None,
    }
}

/// In the folder of the chat, and not in a hidden folder there (.git can hold programs that start by themselves).
fn inside(card: &Card, file: &Path) -> bool {
    let file = if file.is_absolute() { file.to_path_buf() } else { card.folder.join(file) };
    if file.components().any(|part| part == Component::ParentDir) {
        return false;
    }
    // A new file isn't there yet: the nearest folder that is counts.
    let Some(there) = file.ancestors().find(|place| place.exists()) else { return false };
    let (Ok(real), Ok(folder)) = (there.canonicalize(), card.folder.canonicalize()) else { return false };
    let rest = file.strip_prefix(there).unwrap_or(Path::new(""));
    let whole = if rest.as_os_str().is_empty() { real } else { real.join(rest) };
    whole.strip_prefix(&folder).is_ok_and(|own| !own.components().any(|part| part.as_os_str().to_string_lossy().starts_with('.')))
}

fn risky(command: &str) -> bool {
    let command = command.to_lowercase();
    let word = |sign: char| !(sign.is_alphanumeric() || sign == '-' || sign == '_');
    command.trim().is_empty() || ["rmtree", "unlink", "os.remove", "/dev/"].iter().any(|part| command.contains(part)) || command.split(word).any(|word| RISKY.contains(&word.trim_start_matches('-')))
}

/// Is one of your closed files in these words?
fn is_closed(words: &str, closed: &[String]) -> bool {
    let words = words.to_lowercase();
    let parts: Vec<&str> = words.split(|sign: char| sign.is_whitespace() || "/\\'\"=();|&<>,`:".contains(sign)).filter(|part| !part.is_empty()).collect();
    closed.iter().flat_map(|name| name.split(['/', '\\'])).map(|name| name.trim().to_lowercase()).filter(|name| name.chars().any(|sign| sign != '*')).any(|name| parts.iter().any(|part| fits(part, &name)))
}

/// A star stands for anything.
fn fits(word: &str, pattern: &str) -> bool {
    let Some((start, rest)) = pattern.split_once('*') else { return word == pattern };
    word.strip_prefix(start).is_some_and(|word| rest.is_empty() || (0..=word.len()).filter(|at| word.is_char_boundary(*at)).any(|at| fits(&word[at..], rest)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    #[test]
    fn what_goes_through_without_asking() {
        let folder = crate::space::data_dir().join("rights");
        std::fs::create_dir_all(folder.join("src")).unwrap();
        let closed = [".env".to_string(), "*.pem".into()];
        let ask = |tool: &str, input: Value| Approval { id: "1".into(), call: String::new(), who: String::new(), tool: tool.into(), input };
        let edit = |path: PathBuf| ask("Write", json!({"file_path": path, "content": "x"}));
        let run = |words: &str| ask("Bash", json!({"command": words}));
        let with = |rights, approval: &Approval| decide(&Card { rights, folder: folder.clone(), ..Default::default() }, approval, &closed);
        let (new, away, secret, hook) = (edit(folder.join("src/new.rs")), edit(folder.join("../away.rs")), edit(folder.join("key.pem")), edit(folder.join(".git/hooks/pre-commit")));
        assert_eq!(Card::default().rights, Rights::Ask, "a new chat always asks");
        assert_eq!(with(Rights::Ask, &new), None);
        assert_eq!(with(Rights::Edits, &new), Some(true));
        assert_eq!(with(Rights::Edits, &ask("FileChange", json!({"changes": [{"path": folder.join("a.rs")}, {"path": folder.join("src/b.rs")}]}))), Some(true));
        assert_eq!(with(Rights::Edits, &ask("FileChange", json!({"changes": [{"path": folder.join("a.rs")}, {"path": "../b.rs"}]}))), None, "one of them is outside");
        for asks in [&away, &secret, &hook, &run("cargo test")] {
            assert_eq!(with(Rights::Edits, asks), None, "{asks:?}");
        }
        assert_eq!(with(Rights::Auto, &run("cargo test && git status")), Some(true));
        for risk in ["rm -rf src", "/bin/rm x", "git push --force", "npm install left-pad", "type .env", "cat keys/a.pem", "python -c \"import shutil; shutil.rmtree('x')\"", "powershell -EncodedCommand aaa", ""] {
            assert_eq!(with(Rights::Auto, &run(risk)), None, "{risk}");
        }
        assert_eq!(with(Rights::Free, &run("rm -rf build")), Some(true));
        assert_eq!(with(Rights::Free, &away), Some(true));
        assert_eq!((with(Rights::Free, &secret), with(Rights::Free, &run("cat .env"))), (None, None), "closed files stay closed");
        for always in ["Folder", "Screen", "Helper"] {
            assert_eq!(with(Rights::Free, &ask(always, json!({}))), None);
        }
        assert_eq!((with(Rights::Plan, &new), with(Rights::Plan, &run("cargo test"))), (Some(false), Some(false)));
        assert_eq!(with(Rights::Plan, &ask("Read", json!({"file_path": "x"}))), None, "reading somewhere else is still your choice");
    }
}
