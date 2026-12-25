//! Changing to another chat inside a chat: to one in Velora, or to one you had with Claude Code or Codex before.
//! Both keep their chats as files on this computer. Velora only reads them, and goes on with a copy.

use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::ai::{Step, Task, first_line};
use crate::app::Velora;
use crate::space::{Canvas, Card, Kind, Part, Saved};
use crate::usage::News;

/// A chat you had with Claude Code or Codex.
#[derive(Clone, Debug, PartialEq)]
pub struct Old {
    pub ai: &'static str,
    pub session: String,
    pub name: String,
    pub folder: PathBuf,
    pub at: i64, // when it was last used, in seconds since 1970
    pub file: PathBuf,
    pub group: (usize, String), // the folder you put it in, in Claude's app: its place and its name
}

/// Some of these files are huge, so only their start or their end is read.
fn piece(file: &Path, most: u64, end: bool) -> Vec<Value> {
    let Ok(mut open) = std::fs::File::open(file) else { return Vec::new() };
    let long = open.metadata().map_or(0, |data| data.len());
    if end && open.seek(SeekFrom::Start(long.saturating_sub(most))).is_err() {
        return Vec::new();
    }
    let mut bytes = Vec::new();
    let _ = open.take(most).read_to_end(&mut bytes);
    String::from_utf8_lossy(&bytes).lines().filter_map(|line| serde_json::from_str(line).ok()).collect()
}

/// What you or Claude wrote in this line. Everything a program added is left out.
fn said(line: &Value) -> Option<Part> {
    if line["isMeta"] == true || line["isSidechain"] == true || line["isCompactSummary"] == true {
        return None;
    }
    let content = &line["message"]["content"];
    let blocks = content.as_array().into_iter().flatten().filter(|block| block["type"] == "text").filter_map(|block| block["text"].as_str());
    let words = content.as_str().into_iter().chain(blocks).map(str::trim).filter(|words| !words.is_empty() && !words.starts_with('<')).collect::<Vec<_>>().join("\n\n");
    match line["type"].as_str() {
        _ if words.is_empty() => None,
        Some("user") => {
            let at = line["timestamp"].as_str().and_then(|at| chrono::DateTime::parse_from_rfc3339(at).ok()).map_or(0, |at| at.timestamp());
            Some(Part::You { text: words, images: Vec::new(), at })
        },
        Some("assistant") => Some(Part::Said(words)),
        _ => None,
    }
}

fn read(file: &Path) -> Option<Old> {
    let at = file.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64;
    let (start, end) = (piece(file, 200_000, false), piece(file, 200_000, true));
    let folder = start.iter().chain(&end).find_map(|line| line["cwd"].as_str())?;
    let last = |kind: &str, key: &str| end.iter().chain(&start).filter(|line| line["type"] == kind).filter_map(|line| line[key].as_str()).next_back().map(String::from);
    let first = || start.iter().find_map(|line| if let Some(Part::You { text, .. }) = said(line) { Some(text) } else { None });
    let name = last("custom-title", "customTitle").or_else(|| last("ai-title", "aiTitle")).or_else(first)?;
    Some(Old { ai: "claude", session: file.file_stem()?.to_str()?.into(), name: first_line(&name, 60), folder: folder.into(), at, file: file.into(), group: Default::default() })
}

/// Where Claude's app keeps its settings. (The one from the Microsoft Store has a place of its own.)
fn app_places() -> Vec<PathBuf> {
    let under = |folder: PathBuf| -> Vec<PathBuf> { std::fs::read_dir(folder).into_iter().flatten().flatten().map(|one| one.path()).collect() };
    let mut places = Vec::new();
    if cfg!(windows) {
        let of = |name: &str| std::env::var_os(name).map(PathBuf::from).unwrap_or_default();
        places.push(of("APPDATA").join("Claude"));
        places.extend(under(of("LOCALAPPDATA").join("Claude-Data")));
        let store = under(of("LOCALAPPDATA").join("Packages")).into_iter().filter(|place| place.file_name().is_some_and(|name| name.to_string_lossy().starts_with("Claude")));
        for place in store {
            places.push(place.join("LocalCache/Roaming/Claude"));
            places.extend(under(place.join("LocalCache/Local/Claude-Data")));
        }
    } else {
        places.extend(["Library/Application Support/Claude", ".config/Claude"].map(|place| crate::ai::home().join(place)));
    }
    places.retain(|place| place.join("claude-code-sessions").is_dir());
    places
}

/// The folder (its place and its name) of every chat that you put in one in Claude's app, and the name you gave the chat.
/// Only these names are read, nothing else of the settings is used.
fn filed(place: &Path) -> HashMap<String, ((usize, String), String)> {
    let mut found = HashMap::new();
    let json = |file: &Path| std::fs::read(file).ok().and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok()).unwrap_or_default();
    let all = json(&place.join("claude_desktop_config.json"));
    for (who, scope) in all["preferences"]["epitaxyPrefs"]["dframe-group-scopes"].as_object().into_iter().flatten() {
        if who.contains("..") {
            continue;
        }
        let groups: Vec<_> = scope["groups"].as_array().into_iter().flatten().filter_map(|group| Some((group["id"].as_str()?, group["name"].as_str()?))).collect();
        // The chats themselves: every one is a small file with its name.
        let folder = std::fs::read_dir(place.join("claude-code-sessions").join(who)).into_iter().flatten().flatten().map(|one| one.path());
        let mut chats: Vec<(String, Value)> = folder.filter_map(|file| Some((file.file_stem()?.to_str()?.to_string(), file))).filter(|(name, _)| name.starts_with("local_")).map(|(name, file)| (name, json(&file))).collect();
        let mut put: HashMap<String, usize> = scope["assignments"].as_object().into_iter().flatten().filter_map(|(chat, group)| Some((chat.strip_prefix("code:")?.to_string(), groups.iter().position(|(id, _)| group == id)?))).collect();
        // A side chat stands under the chat that started it, so it is in the same folder.
        loop {
            let more: Vec<_> = chats.iter().filter(|(name, about)| !put.contains_key(name) && about["spawnedFrom"]["sideSession"] == true).filter_map(|(name, about)| Some((name.clone(), *put.get(about["spawnedFrom"]["sessionId"].as_str()?)?))).collect();
            if more.is_empty() {
                break;
            }
            put.extend(more);
        }
        for (name, about) in chats.drain(..) {
            if let (Some(at), Some(session)) = (put.get(&name), about["cliSessionId"].as_str()) {
                found.insert(session.to_string(), ((*at, groups[*at].1.to_string()), about["title"].as_str().unwrap_or_default().to_string()));
            }
        }
    }
    found
}

/// Your last chats with Claude Code, the newest first, and all that you put in a folder.
fn all(home: &Path, filed: &HashMap<String, ((usize, String), String)>) -> Vec<Old> {
    let folders = std::fs::read_dir(home.join("projects")).into_iter().flatten().flatten();
    let mut files: Vec<_> = folders.filter_map(|folder| std::fs::read_dir(folder.path()).ok()).flatten().flatten().filter(|file| file.path().extension().is_some_and(|end| end == "jsonl")).collect();
    files.sort_by_key(|file| std::cmp::Reverse(file.metadata().and_then(|data| data.modified()).ok()));
    let group = |file: &std::fs::DirEntry| file.path().file_stem().and_then(|name| filed.get(name.to_str()?)).cloned();
    let mut chats = Vec::new();
    let mut free = 0;
    for (at, file) in files.iter().enumerate() {
        let group = group(file);
        if group.is_none() && (at >= 120 || free >= 60) {
            continue;
        }
        let Some(mut old) = read(&file.path()) else { continue };
        match group {
            Some((group, name)) => {
                old.group = group;
                if !name.is_empty() {
                    old.name = first_line(&name, 60);
                }
            }
            None => free += 1,
        }
        chats.push(old);
    }
    chats
}

/// The same for a line of Codex.
fn codex_said(line: &Value) -> Option<Part> {
    let what = &line["payload"];
    if what["type"] != "message" {
        return None;
    }
    // (What the program itself added starts with a tag, a bracket or the project's AGENTS.md.)
    let words = what["content"].as_array()?.iter().filter_map(|block| block["text"].as_str()).map(str::trim).filter(|words| !words.is_empty() && !words.starts_with(['<', '[']) && !words.starts_with("# AGENTS.md")).collect::<Vec<_>>().join("\n\n");
    match what["role"].as_str() {
        _ if words.is_empty() => None,
        Some("user") => {
            let at = line["timestamp"].as_str().and_then(|at| chrono::DateTime::parse_from_rfc3339(at).ok()).map_or(0, |at| at.timestamp());
            Some(Part::You { text: words, images: Vec::new(), at })
        }
        Some("assistant") => Some(Part::Said(words)),
        _ => None,
    }
}

fn read_codex(file: &Path) -> Option<Old> {
    let at = file.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64;
    let start = piece(file, 600_000, false);
    let about = &start.iter().find(|line| line["type"] == "session_meta")?["payload"];
    // (A helper of another chat says so in its source; it is no chat of yours.)
    if about["source"].is_object() {
        return None;
    }
    let name = start.iter().find_map(|line| if let Some(Part::You { text, .. }) = codex_said(line) { Some(text) } else { None })?;
    Some(Old { ai: "codex", session: about["id"].as_str()?.into(), name: first_line(name.trim_start_matches(['#', ' ']), 60), folder: about["cwd"].as_str()?.into(), at, file: file.into(), group: Default::default() })
}

/// Your last chats with Codex. It keeps them in folders for the year, the month and the day.
fn all_codex(home: &Path) -> Vec<Old> {
    let inside = |folders: Vec<PathBuf>| -> Vec<PathBuf> { folders.iter().filter_map(|folder| std::fs::read_dir(folder).ok()).flatten().flatten().map(|one| one.path()).collect() };
    let mut files = inside(inside(inside(inside(vec![home.join("sessions")]))));
    files.retain(|file| file.extension().is_some_and(|end| end == "jsonl"));
    files.sort_by_key(|file| std::cmp::Reverse(file.metadata().and_then(|data| data.modified()).ok()));
    files.iter().take(80).filter_map(|file| read_codex(file)).take(40).collect()
}

/// Its to-do list, how it was at the end.
fn list(old: &Old) -> Vec<Task> {
    let lines = piece(&old.file, 3_000_000, true);
    if old.ai != "codex" {
        return crate::claude::Claude::list(&lines);
    }
    let last = lines.iter().rev().map(|line| &line["payload"]).find(|what| what["name"] == "update_plan").and_then(|what| serde_json::from_str::<Value>(what["arguments"].as_str()?).ok()).unwrap_or_default();
    let step = |state: &Value| match state.as_str() {
        Some("completed") => Step::Done,
        Some("in_progress") => Step::Doing,
        _ => Step::Waiting,
    };
    last["plan"].as_array().into_iter().flatten().filter_map(|one| Some(Task { text: one["step"].as_str()?.into(), step: step(&one["status"]) })).collect()
}

/// The end of what was said, for your eyes. The AI itself knows the whole chat.
fn words(old: &Old) -> Vec<Part> {
    let all: Vec<Part> = piece(&old.file, 3_000_000, true).iter().filter_map(if old.ai == "codex" { codex_said } else { said }).collect();
    let mut parts: Vec<Part> = all[all.len().saturating_sub(60)..].to_vec();
    parts.push(Part::Note(format!("From {}. It goes on here as a copy, the old chat stays how it is. A long chat uses more of your limits.", if old.ai == "codex" { "Codex" } else { "Claude Code" })));
    parts
}

impl Saved {
    /// Two chats change places. Their agents come along, and the lines stay where they are.
    fn swap(&mut self, a: u64, b: u64) {
        let place = |saved: &Saved, id: u64| saved.canvases.iter().position(|canvas| canvas.card(id).is_some());
        let (Some(at_a), Some(at_b)) = (place(self, a), place(self, b)) else { return };
        if a == b {
            return;
        }
        let look = |card: &Card| (card.x, card.y, card.w, card.h, card.thin, card.size, card.tint);
        let (Some(one), Some(two)) = (self.canvases[at_a].card(a).map(look), self.canvases[at_b].card(b).map(look)) else { return };
        for (at, id, new) in [(at_a, a, two), (at_b, b, one)] {
            if let Some(card) = self.canvases[at].card_mut(id) {
                (card.x, card.y, card.w, card.h, card.thin, card.size, card.tint) = new;
            }
        }
        for at in if at_a == at_b { vec![at_a] } else { vec![at_a, at_b] } {
            self.canvases[at].joints.iter_mut().flat_map(|(.., cards)| cards).for_each(|card| *card = if *card == a { b } else if *card == b { a } else { *card });
            self.canvases[at].flows.iter_mut().flat_map(|flow| [&mut flow.from, &mut flow.to]).for_each(|card| *card = if *card == a { b } else if *card == b { a } else { *card });
            self.canvases[at].loose.iter_mut().for_each(|(card, ..)| *card = if *card == a { b } else if *card == b { a } else { *card });
            for look in &mut self.canvases[at].looks {
                let new = |end: u64| if end == a { b } else if end == b { a } else { end };
                let (one, two) = (new(look.ends.0), new(look.ends.1));
                look.ends = (one.min(two), one.max(two));
            }
            for (from, to) in &mut self.canvases[at].links {
                for end in [from, to] {
                    *end = if *end == a { b } else if *end == b { a } else { *end };
                }
            }
        }
        if at_a != at_b {
            let mut take = |at: usize, id: u64| {
                let canvas: &mut Canvas = &mut self.canvases[at];
                let (go, stay): (Vec<Card>, Vec<Card>) = std::mem::take(&mut canvas.cards).into_iter().partition(|card| card.id == id || (card.kind == Kind::Agent && card.parent == id));
                canvas.cards = stay;
                go
            };
            let (one, two) = (take(at_a, a), take(at_b, b));
            self.canvases[at_a].cards.extend(two);
            self.canvases[at_b].cards.extend(one);
        }
    }
}

impl Velora {
    /// Looks for your Claude Code and Codex chats, next to the app.
    pub fn find_old(&self) {
        let (send, ctx) = (self.desk.send.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let home = std::env::var_os("CLAUDE_CONFIG_DIR").map_or_else(|| crate::ai::home().join(".claude"), PathBuf::from);
            let codex = std::env::var_os("CODEX_HOME").map_or_else(|| crate::ai::home().join(".codex"), PathBuf::from);
            let filed = app_places().iter().flat_map(|place| filed(place)).collect();
            let mut old = all(&home, &filed);
            old.extend(all_codex(&codex));
            old.sort_by_key(|old| std::cmp::Reverse(old.at));
            let _ = send.send(News::Old(old));
            ctx.request_repaint();
        });
    }

    /// The other chats in Velora, for the menu at the name of a chat.
    pub fn chat_list(&self) -> Vec<(u64, String, eframe::egui::Color32)> {
        let mut chats: Vec<_> = self.saved.canvases.iter().flat_map(|canvas| canvas.cards.iter().map(move |card| (canvas.used, card))).filter(|(_, card)| card.kind == Kind::Chat && !card.parts.is_empty()).collect();
        chats.sort_by_key(|(used, card)| (std::cmp::Reverse(*used), card.id));
        chats.into_iter().map(|(_, card)| (card.id, card.name.clone(), self.color(card))).collect()
    }

    /// This place now shows another chat.
    pub fn change_to(&mut self, id: u64, other: u64) {
        let place = |app: &Velora, id: u64| app.saved.canvases.iter().find(|canvas| canvas.card(id).is_some()).map(|canvas| (canvas.id, canvas.solo));
        let (Some((_, solo)), Some((there, _))) = (place(self, id), place(self, other)) else { return };
        if solo {
            // A chat that fills the window: just go to the other one.
            self.open_tab(there);
            if !self.canvas().solo {
                self.focus = Some(other);
            }
            return;
        }
        self.saved.swap(id, other);
        if self.focus == Some(id) {
            self.focus = Some(other);
        }
        self.picked = Some(other);
        // The chat that was here now has the other one's own tab. If it was empty, there is nothing to keep.
        let empty = self.card(id).is_some_and(|card| card.parts.is_empty() && card.text.trim().is_empty() && !card.busy());
        let name = self.card(id).map(|card| card.name.clone()).unwrap_or_default();
        if let Some(at) = self.saved.canvases.iter().position(|canvas| canvas.id == there && canvas.solo) {
            self.saved.canvases[at].name = name;
            if empty {
                let open = self.canvas().id;
                self.saved.canvases.remove(at);
                self.saved.tabs.retain(|tab| *tab != there);
                self.saved.open = self.saved.canvases.iter().position(|canvas| canvas.id == open).unwrap_or(0);
            }
        }
        self.save();
    }

    /// Goes on with a chat you had with Claude Code or Codex.
    pub fn take_old(&mut self, id: u64, session: &str) {
        let Some(old) = self.old.iter().find(|old| old.session == session).cloned() else { return };
        let (canvas, number) = (self.number(), self.number());
        let mut card = Card { id: number, name: old.name.clone(), ai: old.ai.into(), w: 460.0, h: 580.0, session: Some(old.session.clone()), copy: true, ..Default::default() };
        card.folder = if old.folder.is_dir() { old.folder.clone() } else { crate::ai::home() };
        (card.model, card.effort) = self.saved.models.get(old.ai).cloned().unwrap_or((if old.ai == "claude" { crate::claude::USUAL.into() } else { String::new() }, String::new()));
        card.live.models = self.models.get(old.ai).cloned().unwrap_or_else(|| if old.ai == "claude" { crate::claude::models() } else { Vec::new() });
        card.parts = words(&old);
        card.tasks = list(&old);
        self.saved.canvases.push(Canvas { id: canvas, name: old.name, zoom: 1.0, solo: true, cards: vec![card], used: chrono::Utc::now().timestamp(), ..Default::default() });
        self.change_to(id, number);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_a_chat_of_claude_code() {
        let home = crate::space::data_dir().join("claude-home");
        let folder = home.join("projects").join("some-place");
        std::fs::create_dir_all(&folder).unwrap();
        let lines = [
            json!({"type": "user", "cwd": "/games", "isMeta": true, "message": {"content": "hidden"}}),
            json!({"type": "user", "cwd": "/games", "message": {"content": "<system>not mine</system>"}}),
            json!({"type": "user", "cwd": "/games", "message": {"content": "make a snake game"}}),
            json!({"type": "assistant", "message": {"content": [{"type": "thinking", "thinking": "hm"}, {"type": "text", "text": "Here it is."}]}}),
            json!({"type": "user", "message": {"content": [{"type": "tool_result", "content": "ok"}]}}),
            json!({"type": "custom-title", "customTitle": "Snake"}),
        ];
        std::fs::write(folder.join("abc.jsonl"), lines.map(|line| line.to_string()).join("\n")).unwrap();
        let found = all(&home, &HashMap::new());
        assert_eq!((found.len(), found[0].name.as_str(), found[0].session.as_str()), (1, "Snake", "abc"));
        let parts = words(&found[0]);
        assert_eq!(parts.len(), 3);
        assert_eq!((&parts[0], &parts[1]), (&Part::You { text: "make a snake game".into(), images: Vec::new(), at: 0 }, &Part::Said("Here it is.".into())));
    }

    #[test]
    fn goes_on_with_an_old_chat() {
        let home = crate::space::data_dir().join("claude-home-two");
        std::fs::create_dir_all(home.join("projects/place")).unwrap();
        std::fs::write(home.join("projects/place/old-one.jsonl"), json!({"type": "user", "cwd": "/games", "message": {"content": "hello there"}}).to_string()).unwrap();
        let path = crate::space::data_dir().join("old-chat-test.json");
        let _ = std::fs::remove_file(&path);
        let mut app = Velora::new(&eframe::egui::Context::default(), path);
        let place = Card { id: app.number(), x: 70.0, kind: Kind::Chat, parts: vec![Part::Said("mine".into())], ..Default::default() };
        let id = place.id;
        let canvas = Canvas { id: app.number(), zoom: 1.0, cards: vec![place], ..Default::default() };
        app.saved.canvases.push(canvas);
        app.saved.open = app.saved.canvases.len() - 1;
        app.old = all(&home, &HashMap::new());
        app.take_old(id, "old-one");
        // The old chat is in its place now, as a copy, and yours is still there in a tab of its own.
        let card = &app.canvas().cards[0];
        assert_eq!((card.x, card.session.as_deref(), card.copy, card.name.as_str()), (70.0, Some("old-one"), true, "hello there"));
        assert!(app.saved.canvases.iter().any(|canvas| canvas.solo && canvas.card(id).is_some()));
    }

    #[test]
    fn chats_change_places() {
        let card = |id: u64, x: f32| Card { id, x, parts: vec![Part::Said(id.to_string())], ..Default::default() };
        let agent = Card { id: 9, kind: Kind::Agent, parent: 1, ..Default::default() };
        let mut saved = Saved { canvases: vec![Canvas { id: 100, cards: vec![card(1, 10.0), agent, card(2, 500.0)], links: vec![(1, 2)], ..Default::default() }, Canvas { id: 200, solo: true, cards: vec![card(3, 0.0)], ..Default::default() }], ..Default::default() };
        saved.swap(1, 3);
        let (canvas, solo) = (&saved.canvases[0], &saved.canvases[1]);
        assert_eq!((canvas.card(3).unwrap().x, canvas.links.clone()), (10.0, vec![(3, 2)]));
        assert!(canvas.card(1).is_none() && solo.card(1).is_some() && solo.card(9).is_some());
        // On the same canvas only their places change.
        saved.swap(2, 3);
        assert_eq!((saved.canvases[0].card(2).unwrap().x, saved.canvases[0].card(3).unwrap().x, saved.canvases[0].links.clone()), (10.0, 500.0, vec![(2, 3)]));
    }
}

#[test]
fn a_codex_chat_is_read() {
    let home = crate::space::data_dir().join("codex-chats-test");
    let day = home.join("sessions/2026/12/24");
    std::fs::create_dir_all(&day).unwrap();
    let line = |role: &str, text: &str| serde_json::json!({"type": "response_item", "payload": {"type": "message", "role": role, "content": [{"type": "text", "text": text}]}}).to_string();
    let about = |id: &str, source: Value| serde_json::json!({"type": "session_meta", "payload": {"id": id, "cwd": "/snake", "source": source}}).to_string();
    std::fs::write(day.join("a.jsonl"), [about("one", "cli".into()), line("user", "<environment>x</environment>"), line("user", "Fix the snake"), line("assistant", "Done!")].join("\n")).unwrap();
    std::fs::write(day.join("b.jsonl"), [about("two", serde_json::json!({"subagent": "review"})), line("user", "Look at it")].join("\n")).unwrap();
    let old = all_codex(&home);
    assert_eq!(old.iter().map(|old| (old.session.as_str(), old.name.as_str(), old.ai)).collect::<Vec<_>>(), [("one", "Fix the snake", "codex")]);
    let parts = words(&old[0]);
    assert!(parts.len() == 3 && matches!(&parts[1], Part::Said(said) if said == "Done!"));
}

#[test]
fn folders_and_lists_come_along() {
    let place = crate::space::data_dir().join("claude-app-test");
    let sessions = place.join("claude-code-sessions/me/here");
    std::fs::create_dir_all(&sessions).unwrap();
    std::fs::create_dir_all(place.join("projects/snake")).unwrap();
    let settings = serde_json::json!({"preferences": {"epitaxyPrefs": {"dframe-group-scopes": {"me/here": {"groups": [{"id": "g1", "name": "Games"}, {"id": "g2", "name": "School"}], "assignments": {"code:local_1": "g2", "code:../../bad": "g1"}}}}}});
    std::fs::write(place.join("claude_desktop_config.json"), settings.to_string()).unwrap();
    std::fs::write(sessions.join("local_1.json"), r#"{"cliSessionId": "abc", "title": "Homework"}"#).unwrap();
    std::fs::write(sessions.join("local_2.json"), r#"{"cliSessionId": "def", "title": "Its side chat", "spawnedFrom": {"sessionId": "local_1", "sideSession": true}}"#).unwrap();
    let tool = |name: &str, input: Value| serde_json::json!({"type": "assistant", "cwd": "/x", "message": {"content": [{"type": "tool_use", "id": "1", "name": name, "input": input}]}}).to_string();
    let plan = serde_json::json!({"items": [{"content": "Read", "status": "in_progress"}, {"content": "Write", "status": "pending"}, {"content": "Send", "status": "pending"}]});
    let lines = [serde_json::json!({"type": "user", "cwd": "/x", "message": {"content": "help me"}}).to_string(), tool("mcp__ccd_turn__update_plan", plan), tool("mcp__ccd_turn__update_plan", serde_json::json!({"advance": true}))];
    std::fs::write(place.join("projects/snake/abc.jsonl"), lines.join("\n")).unwrap();
    let filed = filed(&place);
    assert_eq!((filed.len(), filed["def"].0.clone()), (2, (1, "School".to_string())));
    let old = all(&place, &filed);
    assert_eq!((old[0].name.as_str(), old[0].group.clone()), ("Homework", (1, "School".to_string())));
    assert_eq!(list(&old[0]).iter().map(|task| task.step.clone()).collect::<Vec<_>>(), [Step::Done, Step::Doing, Step::Waiting]);
}

#[test]
#[ignore = "counts the real folders on this computer, prints no names"]
fn the_real_folders() {
    let start = std::time::Instant::now();
    let filed: HashMap<_, _> = app_places().iter().flat_map(|place| filed(place)).collect();
    let old = all(&crate::ai::home().join(".claude"), &filed);
    let mut groups: Vec<_> = old.iter().map(|old| old.group.0).filter(|_| true).collect();
    groups.sort();
    groups.dedup();
    println!("{} places, {} chats in folders, {} found, {} in a folder, {} with a list, {:?}", app_places().len(), filed.len(), old.len(), old.iter().filter(|old| !old.group.1.is_empty()).count(), old.iter().filter(|old| !list(old).is_empty()).count(), start.elapsed());
}
