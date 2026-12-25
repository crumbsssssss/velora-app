//! What an AI wants to do, in words and lines you can read before you say yes.

use serde_json::Value;

use crate::ai::{Approval, short, text, tool_words};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mark {
    Added,
    Removed,
    Same,
    File,
    Command,
}

/// The title and what it is about: "Create file", "~\hello\src\main.rs".
pub fn title(approval: &Approval) -> (String, String) {
    let input = &approval.input;
    let path = short(input["file_path"].as_str().unwrap_or(""));
    match approval.tool.as_str() {
        "Write" => ("Create or replace a file".into(), path),
        "Edit" | "MultiEdit" => ("Edit a file".into(), path),
        "Bash" | "PowerShell" => ("Run a command".into(), text(&input["description"])),
        // Codex: one change can cover a few files.
        "FileChange" => {
            let changes = input["changes"].as_array().map_or(&[][..], Vec::as_slice);
            let what = match changes.first().map(|change| change["kind"]["type"].as_str().unwrap_or("")) {
                _ if changes.len() > 1 => "Change files",
                Some("add") => "Create a file",
                Some("delete") => "Delete a file",
                _ => "Edit a file",
            };
            (what.into(), changes.iter().map(|change| short(change["path"].as_str().unwrap_or(""))).collect::<Vec<_>>().join(", "))
        }
        "Acp" => (Some(text(&input["title"])).filter(|title| !title.is_empty()).unwrap_or("Use a tool".into()), short(input["locations"][0]["path"].as_str().unwrap_or(""))),
        "Vault" => ("Write a note in your vault".into(), text(&input["name"])),
        "Helper" => (format!("Start {} as a helper: {}. It uses that AI's plan", text(&input["ai"]), text(&input["name"])), String::new()),
        "Widget" => {
            let name = text(&input["name"]);
            let what = match input["action"].as_str().unwrap_or("") {
                "new" => return (format!("Put a new widget on the canvas: {name}"), String::new()),
                "read" => "Read",
                "add" => "Add to",
                "tick" => "Tick off on",
                "untick" => "Open again on",
                "remove" => "Remove from",
                _ => "Set",
            };
            (format!("{what} your widget \"{name}\""), String::new())
        }
        "Memory" => ("Remember this for every chat".into(), String::new()),
        "Folder" => ("Use another folder".into(), text(&input["what"])),
        "Screen" => ("Look at your screen, once".into(), String::new()),
        other => (format!("Use {}", tool_words(other, &Value::Null).0), path),
    }
}

/// The change itself, line by line.
pub fn rows(approval: &Approval) -> Vec<(Mark, String)> {
    let input = &approval.input;
    let lines = |value: &Value, mark: Mark| value.as_str().unwrap_or("").lines().map(|line| (mark, line.to_string())).collect::<Vec<_>>();
    match approval.tool.as_str() {
        "Write" => lines(&input["content"], Mark::Added),
        "Edit" => difference(input["old_string"].as_str().unwrap_or(""), input["new_string"].as_str().unwrap_or("")),
        "MultiEdit" => {
            let edits = input["edits"].as_array().into_iter().flatten();
            edits.flat_map(|edit| difference(edit["old_string"].as_str().unwrap_or(""), edit["new_string"].as_str().unwrap_or(""))).collect()
        }
        "Widget" => lines(&input["text"], match input["action"].as_str().unwrap_or("") {
            "remove" => Mark::Removed,
            "add" | "new" => Mark::Added,
            _ => Mark::Same,
        }),
        "Bash" | "PowerShell" => lines(&input["command"], Mark::Command),
        "FileChange" => {
            let changes = input["changes"].as_array().map_or(&[][..], Vec::as_slice);
            let one = |change: &Value| {
                let mut rows = Vec::new();
                if changes.len() > 1 {
                    rows.push((Mark::File, short(change["path"].as_str().unwrap_or(""))));
                }
                // A new file comes as its text; an edit comes as a diff, with + and - already there.
                let (new, gone) = (change["kind"]["type"] == "add", change["kind"]["type"] == "delete");
                rows.extend(change["diff"].as_str().unwrap_or("").lines().filter(|line| new || !line.starts_with("@@")).map(|line| match line.chars().next() {
                    _ if new => (Mark::Added, line.to_string()),
                    _ if gone => (Mark::Removed, line.to_string()),
                    Some('+') => (Mark::Added, line[1..].to_string()),
                    Some('-') => (Mark::Removed, line[1..].to_string()),
                    _ => (Mark::Same, line.strip_prefix(' ').unwrap_or(line).to_string()),
                }));
                rows
            };
            changes.iter().flat_map(one).collect()
        }
        "Acp" => {
            let mut rows = lines(&input["rawInput"]["command"], Mark::Command);
            for part in input["content"].as_array().into_iter().flatten() {
                if part["type"] == "diff" {
                    rows.push((Mark::File, short(part["path"].as_str().unwrap_or(""))));
                    rows.extend(difference(part["oldText"].as_str().unwrap_or(""), part["newText"].as_str().unwrap_or("")));
                } else {
                    rows.extend(lines(&part["content"]["text"], Mark::Same));
                }
            }
            if rows.is_empty() && !input["rawInput"].is_null() {
                rows = pretty(&input["rawInput"]);
            }
            rows
        }
        "Vault" => difference(input["old"].as_str().unwrap_or(""), input["new"].as_str().unwrap_or("")),
        "Memory" => lines(&input["new"], Mark::Added),
        "Folder" | "Screen" => lines(&input["why"], Mark::Same),
        "Helper" => lines(&input["task"], Mark::Same),
        _ => pretty(input),
    }
}

fn pretty(value: &Value) -> Vec<(Mark, String)> {
    serde_json::to_string_pretty(value).unwrap_or_default().lines().map(|line| (Mark::Same, line.to_string())).collect()
}

/// What changed between two texts: the lines around the change stay, with three of them shown.
fn difference(old: &str, new: &str) -> Vec<(Mark, String)> {
    let (old, new): (Vec<_>, Vec<_>) = (old.lines().collect(), new.lines().collect());
    let start = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let end = old[start..].iter().rev().zip(new[start..].iter().rev()).take_while(|(a, b)| a == b).count();
    let mark = |mark: Mark, lines: &[&str]| lines.iter().map(|line| (mark, line.to_string())).collect::<Vec<_>>();
    [
        mark(Mark::Same, &old[start.saturating_sub(3)..start]),
        mark(Mark::Removed, &old[start..old.len() - end]),
        mark(Mark::Added, &new[start..new.len() - end]),
        mark(Mark::Same, &old[old.len() - end..(old.len() - end + 3).min(old.len())]),
    ]
    .concat()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn shows_only_what_changes() {
        let approval = Approval { tool: "Edit".into(), input: json!({"file_path": "a.rs", "old_string": "one\ntwo\nthree", "new_string": "one\n2\nthree"}), ..Default::default() };
        let rows = rows(&approval);
        assert_eq!(rows, [(Mark::Same, "one".into()), (Mark::Removed, "two".into()), (Mark::Added, "2".into()), (Mark::Same, "three".into())]);
        assert_eq!(title(&approval), ("Edit a file".into(), "a.rs".into()));
    }

    #[test]
    fn reads_a_codex_diff() {
        let input = json!({"changes": [{"path": "a.rs", "kind": {"type": "update"}, "diff": "@@ -1 +1 @@\n-old\n+new\n same"}]});
        let rows = rows(&Approval { tool: "FileChange".into(), input, ..Default::default() });
        assert_eq!(rows, [(Mark::Removed, "old".into()), (Mark::Added, "new".into()), (Mark::Same, "same".into())]);
    }
}
