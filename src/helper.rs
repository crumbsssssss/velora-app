//! AIs that work for each other: a chat can start a chat of another AI as its helper, what one finds out about a
//! project is known to all, and a chat whose limit is used up can go on with another AI.

use std::path::{Path, PathBuf};

use eframe::egui::{self, pos2};
use sha2::{Digest, Sha256};

use crate::ai::first_line;
use crate::app::Velora;
use crate::know::MOST_MEMORY;
use crate::space::{Kind, Part, data_dir};

const MOST: usize = 4; // helpers of one chat at the same time

/// The shared memory of a project is a text file of Velora, one for each folder. Nothing is put in the project itself.
pub fn project_file(folder: &Path) -> PathBuf {
    let sum: String = Sha256::digest(folder.to_string_lossy().to_lowercase().as_bytes()).iter().take(8).map(|byte| format!("{byte:02x}")).collect();
    crate::accounts::own("projects").join(format!("{sum}.md"))
}

pub fn project_memory(folder: &Path) -> String {
    let all = std::fs::read_to_string(project_file(folder)).unwrap_or_default();
    all.chars().take(MOST_MEMORY).collect()
}

pub fn project_note(folder: &Path, who: &str, fact: &str) -> Result<(), String> {
    let (fact, file) = (first_line(&fact.replace('\n', " "), 400), project_file(folder));
    let old = std::fs::read_to_string(&file).unwrap_or_default();
    if fact.trim().is_empty() || old.contains(fact.trim()) {
        return Ok(());
    }
    if old.chars().count() + fact.chars().count() > MOST_MEMORY {
        return Err("the memory of this project is full".into());
    }
    let written = std::fs::create_dir_all(crate::accounts::own("projects")).and_then(|()| std::fs::write(&file, format!("{old}- {} (from {who})\n", fact.trim())));
    written.map_err(|error| error.to_string())
}

impl Velora {
    /// Can this chat start a helper of this AI? The words are for the AI that asks.
    pub fn helper_fits(&mut self, id: u64, ai: &str) -> Result<String, String> {
        let ready: Vec<String> = self.others.iter().map(|(key, ..)| key.clone()).collect();
        let Some(key) = ready.iter().find(|key| key.eq_ignore_ascii_case(ai)) else {
            return Err(format!("Not started: pick one of these AIs: {}.", ready.join(", ")));
        };
        if self.card(id).is_some_and(|card| card.live.helps.is_some()) {
            return Err("Not started: a helper can't start helpers of its own.".into());
        }
        if self.saved.canvases.iter().flat_map(|canvas| &canvas.cards).filter(|card| card.live.helps == Some(id)).count() >= MOST {
            return Err(format!("Not started: you already have {MOST} helpers at work. Wait for their answers."));
        }
        Ok(key.clone())
    }

    /// You said yes: the helper gets its own chat next to the one that asked, and starts.
    pub fn start_helper(&mut self, id: u64, ai: &str, name: &str, task: &str, ctx: &egui::Context) -> String {
        let key = match self.helper_fits(id, ai) {
            Ok(key) => key,
            Err(why) => return why,
        };
        let Some(helper) = self.new_beside(id, &key, name) else { return "Not started: this chat is closed.".into() };
        let boss = self.card(id).map(|card| card.name.clone()).unwrap_or_default();
        let Some(card) = self.card(helper) else { return "Not started.".into() };
        (card.live.helps, card.live.works_for) = (Some(id), boss.clone());
        let name = card.name.clone();
        card.parts.push(Part::Letter { from: boss.clone(), to: name.clone(), text: task.into() });
        self.begin(helper, format!("You help the AI \"{boss}\". Do this task, and end with a short report of what you found or changed: your last message goes back to it by itself.\n\n{task}"), Vec::new(), false, ctx);
        format!("Started as \"{name}\". Go on with your own work or end your answer: its report comes to you by itself.")
    }

    /// A chat of another AI, right of this one and in the same folder.
    fn new_beside(&mut self, id: u64, ai: &str, name: &str) -> Option<u64> {
        let at = self.saved.canvases.iter().position(|canvas| canvas.card(id).is_some())?;
        let card = self.saved.canvases[at].card(id)?;
        let (rect, folder) = (card.rect(), card.folder.clone());
        let (open, picked) = (std::mem::replace(&mut self.saved.open, at), self.picked);
        let new = self.add(Kind::Chat, ai, pos2(rect.right() + 290.0, rect.center().y));
        let name = first_line(name.trim(), 34);
        let name = (!name.is_empty()).then(|| self.canvas().free_name(&name));
        (self.saved.open, self.picked) = (open, picked);
        let card = self.card(new)?;
        card.folder = folder;
        if let Some(name) = name {
            card.name = name;
        }
        Some(new)
    }

    /// A helper is done: its report goes to the chat that started it, once.
    pub fn helper_done(&mut self, id: u64, fine: bool) {
        let Some(card) = self.card(id) else { return };
        let Some(boss) = card.live.helps.take() else { return };
        let said = card.parts.iter().rev().take_while(|part| !matches!(part, Part::Letter { .. })).find_map(|part| if let Part::Said(said) = part { Some(said.clone()) } else { None });
        let words = match said {
            Some(said) if fine => said,
            Some(said) => format!("(It stopped before the end.)\n\n{said}"),
            None => "It stopped without a report.".into(),
        };
        let name = card.name.clone();
        self.flow_mail.push((boss, name, words));
    }

    /// An AI gives a helper a name that says what it does.
    pub fn name_helper(&mut self, id: u64, old: &str, new: &str) -> String {
        let new = first_line(new.trim(), 40);
        let Some(canvas) = self.saved.canvases.iter_mut().find(|canvas| canvas.card(id).is_some()) else { return "This chat is closed.".into() };
        let mine = canvas.cards.iter().find(|card| card.name.eq_ignore_ascii_case(old) && (card.live.helps == Some(id) || (card.kind == Kind::Agent && card.parent == id))).map(|card| card.id);
        let (Some(helper), false) = (mine, new.is_empty()) else { return "Not renamed: you have no helper with this name.".into() };
        let new = canvas.free_name(&new);
        canvas.card_mut(helper).into_iter().for_each(|card| card.name = new.clone());
        format!("It is called \"{new}\" now.")
    }

    /// Another AI takes over: it gets the end of this chat, in a chat of its own.
    pub fn go_on_with(&mut self, id: u64, ai: &str, ctx: &egui::Context) {
        let Some(card) = self.card(id) else { return };
        let (name, talk) = (card.name.clone(), crate::change::talk_so_far(card, 12_000));
        let Some(new) = self.new_beside(id, ai, &name) else { return };
        if let Some(card) = self.card(new) {
            card.parts.push(Part::Note(format!("Goes on with the chat \"{name}\". This AI got the end of it to read.")));
        }
        self.begin(new, format!("You take over a chat from another AI that had to stop. This is the end of it:\n\n{}\n\nLook at the folder to see what is done already, then go on with what the user asked last.", talk), Vec::new(), false, ctx);
        self.see_all = true;
    }
}

#[test]
fn a_project_has_one_memory_for_all_ais() {
    let (one, other) = (Path::new("/projects/snake-memory-test"), Path::new("/projects/other-memory-test"));
    let _ = std::fs::remove_file(project_file(one));
    project_note(one, "Claude", "The tests need the time zone UTC").unwrap();
    project_note(one, "Codex", "The tests need the time zone UTC").unwrap();
    assert_eq!(project_memory(one), "- The tests need the time zone UTC (from Claude)\n");
    assert!(project_memory(other).is_empty());
}

#[test]
fn a_helper_reports_once_and_gets_a_name() {
    let path = data_dir().join("helper-test.json");
    let _ = std::fs::remove_file(&path);
    let ctx = egui::Context::default();
    let mut app = Velora::new(&ctx, path);
    app.others = vec![("codex".into(), "Codex".into(), crate::ai::CODEX)];
    let boss = app.add(Kind::Chat, "claude", pos2(0.0, 0.0));
    app.card(boss).unwrap().folder = "/not/there".into();
    assert!(app.start_helper(boss, "nobody", "x", "y", &ctx).starts_with("Not started"));
    assert!(app.start_helper(boss, "Codex", "Tests of the login", "Test the login", &ctx).contains("Tests of the login"));
    let helper = app.canvas().cards.iter().find(|card| card.live.helps == Some(boss)).unwrap().id;
    assert!(app.start_helper(helper, "codex", "x", "y", &ctx).contains("can't start helpers"));
    assert!(app.name_helper(boss, "tests of the login", "Login tests").contains("Login tests"));
    assert!(app.name_helper(helper, "Claude", "Hacked").starts_with("Not renamed"));
    app.card(helper).unwrap().parts.push(Part::Said("All green".into()));
    app.helper_done(helper, true);
    app.helper_done(helper, true);
    assert_eq!(app.flow_mail, [(boss, "Login tests".to_string(), "All green".to_string())]);
}
