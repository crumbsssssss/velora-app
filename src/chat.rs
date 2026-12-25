//! What happens in the chats: your messages go to the AI's program, and what it says and does comes back to its card.

use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use eframe::egui;
use serde_json::Value;

use crate::ai::{self, Approval, Event, Link, Order, Step, first_line, short};
use crate::app::Velora;
use crate::card::Act;
use crate::space::{Card, Kind, Part};
use crate::usage::News;

/// Velora's own tools don't need a yes from here: the ones that matter ask you themselves.
fn harmless(card: &Card, approval: &Approval) -> bool {
    let own = approval.tool.starts_with("mcp__velora__") || approval.input["server"] == "velora";
    // Reading in a folder you already allowed.
    let path = ["file_path", "path"].iter().find_map(|key| approval.input[*key].as_str());
    own || (["Read", "Glob", "Grep"].contains(&approval.tool.as_str()) && path.is_some_and(|path| crate::know::may_read(card, std::path::Path::new(path))))
}

/// Access to your screen or to another folder is asked for every single time.
fn always_asks(approval: &Approval) -> bool {
    ["Folder", "Screen", "Helper"].contains(&approval.tool.as_str())
}

impl Velora {
    pub fn card(&mut self, id: u64) -> Option<&mut Card> {
        self.saved.canvases.iter_mut().find_map(|canvas| canvas.card_mut(id))
    }

    pub fn chat_act(&mut self, id: u64, act: Act, ctx: &egui::Context) {
        match act {
            Act::Send => {
                let Some(card) = self.card(id) else { return };
                let words = std::mem::take(&mut card.text).trim().to_string();
                let images = std::mem::take(&mut card.live.images);
                self.you_say(id, words, images, ctx);
            }
            Act::Ask(words) => self.you_say(id, words, Vec::new(), ctx),
            Act::Again => {
                let last = self.card(id).and_then(|card| card.parts.iter().rev().find_map(|part| if let Part::You { text, images, .. } = part { Some((text.clone(), images.clone())) } else { None }));
                if let Some((words, images)) = last {
                    self.you_say(id, words, images, ctx);
                }
            }
            Act::Edit(words) => {
                let Some(card) = self.card(id) else { return };
                card.text = words;
                ctx.memory_mut(|memory| memory.request_focus(eframe::egui::Id::unique(("input", id))));
            }
            Act::Branch => _ = self.branch(id),
            Act::Share => self.share_chat(id),
            Act::Export => {
                let Some(card) = self.card(id) else { return };
                let (words, name) = (card.as_text(), format!("{}.md", card.name.replace(|sign: char| !sign.is_alphanumeric() && sign != ' ', "")));
                self.dialog(ctx, move || {
                    if let Some(file) = rfd::FileDialog::new().set_file_name(name).add_filter("Text", &["md", "txt"]).save_file() {
                        let _ = std::fs::write(file, words);
                    }
                    None
                });
            }
            Act::Stop => self.stop(id),
            Act::Allow(which) => self.answer(id, &which, true),
            Act::Refuse(which) => self.answer(id, &which, false),
            Act::AllowAll(_) => {
                let Some(card) = self.card(id) else { return };
                card.live.yes_to_all = true;
                let all: Vec<String> = card.live.approvals.iter().filter(|approval| !always_asks(approval)).map(|approval| approval.id.clone()).collect();
                all.iter().for_each(|which| self.answer(id, which, true));
            }
            Act::Answered => {
                let Some(card) = self.card(id) else { return };
                if let (Some(question), Some(brain), Some(link)) = (card.live.questions.pop_front(), &mut card.live.brain, &mut card.live.link) {
                    link.send(&brain.answer_question(&question));
                }
            }
            Act::PickModel(model) => self.change(id, crate::change::To::Model(model), ctx),
            Act::PickAi(key) => self.change(id, crate::change::To::Ai(key), ctx),
            Act::Media(path) => self.open_media(id, &path),
            Act::Preview(page) => self.open_preview(id, &page),
            Act::GoOn(key) => self.go_on_with(id, &key, ctx),
            Act::Flow(true) => self.start_flow(id),
            Act::Flow(false) => self.stop_flow(id, ""),
            Act::PickEffort(effort) => {
                self.card(id).into_iter().for_each(|card| card.effort = effort.clone());
                self.remember_pick(id);
            }
            Act::Ultra(on) => _ = self.card(id).map(|card| card.ultra = on),
            Act::PickRights(crate::rights::Rights::Free) => self.changing = Some((id, crate::change::To::Free)),
            Act::PickRights(rights) => self.set_rights(id, rights),
            Act::PickFolder => {
                let start = self.card(id).map(|card| card.folder.clone()).unwrap_or_default();
                self.dialog(ctx, move || rfd::FileDialog::new().set_directory(start).set_title("The folder this chat works in").pick_folder().map(|folder| News::Folder(id, folder)));
            }
            Act::SendNow(at) => self.send_now(id, at, ctx),
            Act::Unqueue(at) => _ = self.card(id).map(|card| card.live.queue.remove(at)),
            Act::Undo(back) => {
                let Some(card) = self.card(id) else { return };
                if let Some(lines) = card.live.undo.swap(back) {
                    let news = lines.into_iter().map(|(line, good)| if good { Part::Note(line) } else { Part::Error(line) });
                    card.parts.extend(news);
                }
            }
            Act::NewChat => self.fresh(id),
            act @ (Act::Later(..) | Act::AgainLater(_) | Act::LaterNow(_) | Act::LaterOff(_)) => self.later_act(id, act, ctx),
            Act::Open(place) => open_outside(&place),
            Act::Close | Act::Grow | Act::Rename | Act::Renamed(_) | Act::Menu(_) | Act::ChangeTo(_) | Act::TakeOld(_) | Act::CutAll | Act::Plans | Act::MoreAis => {}
        }
    }

    /// Windows of your system wait for you, so they run next to the app.
    /// A second chat that knows everything this one does. What you say there changes nothing here.
    pub fn branch(&mut self, id: u64) -> Option<u64> {
        let card = self.card(id)?;
        let (ai, name, parts, session, folder, model, effort) = (card.ai.clone(), card.name.clone(), card.parts.clone(), card.session.clone()?, card.folder.clone(), card.model.clone(), card.effort.clone());
        let place = card.rect().center() + eframe::egui::vec2(card.w + 60.0, 0.0);
        let new = self.add(Kind::Chat, &ai, place);
        let name = self.canvas().free_name(&name);
        let card = self.card(new)?;
        (card.name, card.parts, card.session, card.copy, card.folder, card.model, card.effort) = (name, parts, Some(session), true, folder, model, effort);
        Some(new)
    }

    pub fn dialog(&self, ctx: &egui::Context, ask: impl FnOnce() -> Option<News> + Send + 'static) {
        let (send, ctx) = (self.desk.send.clone(), ctx.clone());
        let run = move || {
            ask().map(|news| send.send(news));
            ctx.request_repaint();
        };
        // (macOS only allows them in the main thread.)
        if cfg!(target_os = "macos") { run() } else { _ = std::thread::spawn(run) }
    }

    pub fn set_model(&mut self, id: u64, model: String) {
        let Some(card) = self.card(id) else { return };
        card.model = model;
        let efforts = card.live.models.iter().find(|model| model.id == card.model).map(|model| model.efforts.clone()).unwrap_or_default();
        if !efforts.contains(&card.effort) && (efforts.is_empty() || card.effort != crate::card::AUTO) {
            card.effort.clear();
        }
        self.remember_pick(id);
    }

    /// What waits for your yes right now follows the new rule too.
    pub fn set_rights(&mut self, id: u64, rights: crate::rights::Rights) {
        let closed = self.saved.closed.clone();
        let Some(card) = self.card(id) else { return };
        card.rights = rights;
        let now: Vec<_> = card.live.approvals.iter().filter_map(|approval| Some((approval.id.clone(), crate::rights::decide(card, approval, &closed)?))).collect();
        now.iter().for_each(|(which, yes)| self.answer(id, which, *yes));
        self.save();
    }

    pub fn set_ai(&mut self, id: u64, key: &str) {
        let models = self.models.get(key).cloned().unwrap_or_else(|| if key == "claude" { crate::claude::models() } else { Vec::new() });
        let (mut model, effort) = self.saved.models.get(key).cloned().unwrap_or_default();
        if model.is_empty() && key == "claude" {
            model = crate::claude::USUAL.into();
        }
        let (old, new) = (self.card(id).map(|card| card.ai.clone()).and_then(|key| self.ai(&key)).map(|ai| ai.name), self.ai(key).map(|ai| ai.name));
        let name = new.map(|new| self.canvas().free_name(&new));
        if let Some(card) = self.card(id) {
            // A chat that is named after its AI gets the new name; one you named keeps it.
            if let Some(name) = name.filter(|_| old.is_some_and(|old| card.name.starts_with(&old))) {
                card.name = name;
            }
            (card.live.link, card.live.brain, card.live.commands) = (None, None, Vec::new());
            (card.ai, card.live.models, card.model, card.effort) = (key.into(), models, model, effort);
        }
    }

    pub fn new_folder(&mut self, id: u64, folder: PathBuf) {
        let Some(card) = self.card(id) else { return };
        if card.folder != folder {
            card.folder = folder;
            // A conversation belongs to its folder. What was said stays on the card.
            if card.session.take().is_some() {
                card.parts.push(Part::Note(format!("Now in {}. A new conversation starts with your next message.", short(&card.folder.display().to_string()))));
            }
            card.live.link = None;
            card.live.brain = None;
        }
        self.save();
    }

    fn remember_pick(&mut self, id: u64) {
        if let Some((ai, pick)) = self.card(id).map(|card| (card.ai.clone(), (card.model.clone(), card.effort.clone()))) {
            self.saved.models.insert(ai, pick);
        }
    }

    /// Empties a chat and starts a new conversation.
    fn fresh(&mut self, id: u64) {
        self.stop(id);
        if let Some(card) = self.card(id) {
            card.parts.clear();
            card.tasks.clear();
            (card.session, card.copy) = (None, false);
            card.tokens = 0;
            card.reads_first = false;
            let live = std::mem::take(&mut card.live);
            (card.live.models, card.live.commands) = (live.models, live.commands);
        }
    }

    pub fn you_say(&mut self, id: u64, words: String, images: Vec<PathBuf>, ctx: &egui::Context) {
        let Some(card) = self.card(id) else { return };
        if words.is_empty() && images.is_empty() {
            return;
        }
        if card.kind == Kind::Command {
            return self.run(id, words, ctx);
        }
        match words.as_str() {
            "/clear" | "/new" => return self.fresh(id),
            "/undo" => return self.chat_act(id, Act::Undo(true), ctx),
            "/redo" => return self.chat_act(id, Act::Undo(false), ctx),
            _ => {}
        }
        if card.live.since.is_some() {
            card.live.queue.push_back((words, images));
            return;
        }
        self.talk.you_asked();
        self.flow_again(id);
        // A new chat is called after your first message.
        if card_is_unnamed(self.card(id)) && !words.starts_with('/') {
            self.set_name(id, first_line(&words, 34));
        }
        self.begin(id, words, images, true, ctx);
    }

    /// Gives a message to the AI. `yours`: you wrote it; else it is mail from another card, which is already shown.
    pub fn begin(&mut self, id: u64, words: String, images: Vec<PathBuf>, yours: bool, ctx: &egui::Context) {
        if self.must_wait(id) || self.guard.waiting.iter().any(|wait| wait.id == id) {
            if yours && let Some(card) = self.card(id) {
                card.parts.push(Part::You { text: words.clone(), images: images.clone(), at: chrono::Utc::now().timestamp() });
            }
            return self.wait_in_line(id, words, images);
        }
        self.start(id, words, images, yours, ctx);
    }

    /// The same without looking whether there is room.
    pub fn start(&mut self, id: u64, words: String, images: Vec<PathBuf>, yours: bool, ctx: &egui::Context) {
        let Some(canvas) = self.saved.canvases.iter().find(|canvas| canvas.card(id).is_some()) else { return };
        let Some(card) = canvas.card(id) else { return };
        let Some(ai) = self.ais.iter().find(|ai| ai.key == card.ai).cloned() else { return };
        let neighbours: Vec<String> = canvas.neighbours(id).into_iter().filter_map(|other| canvas.card(other)).map(|card| card.name.clone()).collect();
        let mut text = words.clone();
        if !words.starts_with('/') {
            text = Velora::read_first(card).unwrap_or_default() + &text;
            text += &crate::things::about(canvas, id, &self.limits);
            if card.rights == crate::rights::Rights::Plan {
                text += crate::rights::PLAN;
            }
        }
        let mut about = format!("{}\n\nThis chat is called \"{}\". That is your name here, for the user and for other AIs.", self.about_you(), card.name);
        if !neighbours.is_empty() {
            about = format!("{about}\n\n{}", crate::talk::how(&card.name, &neighbours));
        }
        about += &self.about_project(&card.folder);
        about += &self.about_skills();
        about += &self.about_wishes(&card.ai);
        if !images.is_empty() {
            let paths: Vec<String> = images.iter().map(|path| path.display().to_string()).collect();
            text += &format!("\n\nThe user added these pictures. Look at them first:\n{}", paths.join("\n"));
        }
        let order = Order {
            name: card.name.clone(),
            text,
            model: card.model.clone(),
            effort: Some(card.effort()).filter(|effort| effort != crate::card::AUTO).unwrap_or_default(),
            ultra: card.ultra,
            folder: card.folder.clone(),
            session: card.session.clone(),
            copy: card.copy,
            about,
            tools: self.talk.server(id).into_iter().chain(self.saved.servers.iter().filter(|other| other.on).map(|other| other.server.clone())).collect(),
            more: card.more_folders.iter().cloned().chain(self.skills_folder()).collect(),
            reads_all: self.saved.reads_all,
            closed: self.saved.closed.clone(),
        };
        self.post(ctx, true);
        let slash = words.starts_with('/');
        let Some(card) = self.card(id) else { return };
        if yours {
            card.parts.push(Part::You { text: words, images, at: chrono::Utc::now().timestamp() });
        }
        card.live.since = Some(Instant::now());
        card.live.new_message = true;
        let first = std::mem::take(&mut card.reads_first) && slash;
        card.reads_first = first; // (a command goes alone)
        card.live.yes_to_all = false;
        card.live.doing.clear();
        if !card.folder.is_dir() {
            card.parts.push(Part::Error(format!("The folder {} isn't there. Pick another one at the top right of this chat.", short(&card.folder.display().to_string()))));
            card.live.since = None;
            return;
        }
        // A program that stays open gets the next question, as long as nothing about it changed.
        let started = format!("{}{:?}{:?}{:?}{}{}", order.about, order.tools, order.more, order.closed, order.reads_all, card.folder.display());
        let same = card.live.started == started;
        if let (Some(link), Some(brain), true) = (&mut card.live.link, &mut card.live.brain, same)
            && brain.stays()
        {
            brain.ask(&order).iter().for_each(|line| link.send(line));
            return;
        }
        card.live.link = None;
        card.live.started = started;
        let wake = ctx.clone();
        match ai::open(&ai, &order, move || wake.request_repaint()) {
            Ok((link, brain)) => (card.live.link, card.live.brain) = (Some(link), Some(brain)),
            Err(why) => {
                card.parts.push(Part::Error(why));
                card.live.since = None;
            }
        }
    }

    /// An AI wants to do something. Most of it waits for your yes.
    pub fn wants(&mut self, id: u64, approval: Approval) {
        let closed = self.saved.closed.clone();
        let Some(card) = self.card(id) else { return };
        let which = approval.id.clone();
        let picked = crate::rights::decide(card, &approval, &closed);
        let yes = harmless(card, &approval) || (card.live.yes_to_all && !always_asks(&approval) && picked != Some(false));
        card.live.approvals.push_back(approval);
        if let Some(yes) = if yes { Some(true) } else { picked } {
            self.answer(id, &which, yes);
        } else {
            self.tell(id, "Needs a yes from you");
        }
    }

    /// Yes or no to something an AI wants to do.
    fn answer(&mut self, id: u64, which: &str, yes: bool) {
        let busy_terminal = self.saved.canvases.iter().flat_map(|canvas| &canvas.cards).any(|card| card.kind == Kind::Command && card.busy());
        let Some(card) = self.card(id) else { return };
        let Some(at) = card.live.approvals.iter().position(|approval| approval.id == which) else { return };
        let Some(approval) = card.live.approvals.remove(at) else { return };
        if let Some(ask) = approval.id.strip_prefix("velora:") {
            if yes && approval.tool == "Vault" {
                let as_write = Approval { tool: "Write".into(), ..approval.clone() };
                card.live.undo.before_change(&as_write, &card.folder, false);
            }
            let ctx = self.ctx.clone();
            return self.grant(id, ask, &approval, yes, &ctx);
        }
        if yes {
            // How the files are now, so you can go back.
            card.live.undo.before_change(&approval, &card.folder, busy_terminal);
        }
        if let (Some(brain), Some(link)) = (&mut card.live.brain, &mut card.live.link) {
            link.send(&brain.answer(&approval, yes));
        }
    }

    /// Stops the answer that is running, and goes on with this message. The others keep waiting.
    fn send_now(&mut self, id: u64, at: usize, ctx: &egui::Context) {
        let Some(card) = self.card(id) else { return };
        let mut queue = std::mem::take(&mut card.live.queue);
        if let Some(first) = queue.remove(at) {
            queue.push_front(first);
        }
        self.stop(id);
        let Some(card) = self.card(id) else { return };
        card.live.queue = queue;
        if card.live.since.is_none() {
            self.next(id, ctx);
        }
    }

    pub fn stop(&mut self, id: u64) {
        let Some(card) = self.card(id) else { return };
        if card.live.since.is_none() {
            return;
        }
        let left: Vec<String> = card.live.approvals.drain(..).filter_map(|approval| approval.id.strip_prefix("velora:").map(String::from)).collect();
        card.live.questions.clear();
        // Your waiting messages come back into the box, so nothing you wrote is lost or sent by surprise.
        for (words, images) in std::mem::take(&mut card.live.queue) {
            if !card.text.is_empty() {
                card.text.push('\n');
            }
            card.text.push_str(&words);
            card.live.images.extend(images);
        }
        let lines = card.live.brain.as_mut().map(|brain| brain.stop()).unwrap_or_default();
        left.iter().for_each(|ask| self.talk.answer(ask, "The user stopped you.", None));
        let Some(card) = self.card(id) else { return };
        match &mut card.live.link {
            // It says by itself when it has stopped. If it doesn't, its program is ended.
            Some(link) if !lines.is_empty() && card.live.stopping.is_none() => {
                lines.iter().for_each(|line| link.send(line));
                card.live.stopping = Some(Instant::now());
                card.live.doing = "Stopping".into();
            }
            _ => {
                card.live.link = None;
                card.live.brain = None;
                card.parts.push(Part::Note("Stopped".into()));
                self.done(id);
                self.stop_flow(id, "");
            }
        }
    }

    /// Esc twice stops the chat you are in.
    pub fn escape(&mut self) {
        let Some(id) = self.in_chat() else { return };
        let Some(card) = self.card(id).filter(|card| card.live.since.is_some()) else { return };
        if card.live.esc.is_some_and(|at| at.elapsed() < Duration::from_millis(1500)) {
            card.live.esc = None;
            self.stop(id);
        } else {
            card.live.esc = Some(Instant::now());
            card.live.doing = "Press Esc again to stop".into();
        }
    }

    /// Looks what the programs wrote since the last time. Called for every picture of the window.
    pub fn poll(&mut self, ctx: &egui::Context) {
        let busy: Vec<u64> = self.saved.canvases.iter().flat_map(|canvas| &canvas.cards).filter(|card| card.live.link.is_some()).map(|card| card.id).collect();
        for id in busy {
            let Some(card) = self.card(id) else { continue };
            if card.kind == Kind::Command {
                self.poll_command(id);
                continue;
            }
            let Some(link) = &mut card.live.link else { continue };
            let (lines, ended) = link.read();
            for line in lines {
                let Ok(line) = serde_json::from_str::<Value>(&line) else { continue };
                let Some(events) = self.card(id).and_then(|card| card.live.brain.as_mut()).map(|brain| brain.read(&line)) else { break };
                events.into_iter().for_each(|event| self.happens(id, event, ctx));
            }
            let Some(card) = self.card(id) else { continue };
            let late = card.live.stopping.is_some_and(|at| at.elapsed() > Duration::from_secs(4));
            if !ended && !late {
                continue;
            }
            let link = card.live.link.take();
            card.live.brain = None;
            if card.live.since.is_some() {
                if late {
                    card.parts.push(Part::Note("Stopped".into()));
                } else if let Some(mut link) = link {
                    let why = link.errors.iter().rev().find(|line| !line.trim().is_empty()).cloned();
                    let code = link.code().map(|code| format!(" (code {code})")).unwrap_or_default();
                    card.parts.push(Part::Error(why.map_or(format!("Its program ended before the answer was done{code}."), |why| format!("Its program ended before the answer was done: {}", first_line(&why, 400)))));
                }
                if !late {
                    self.tell(id, "Stopped because of a problem");
                }
                self.done(id);
                self.next(id, ctx);
                self.stop_flow(id, "The flow stopped, because this answer didn't end well.");
            }
        }
        self.flow_post(ctx);
        self.watch_guard(ctx);
        self.post(ctx, false);
        if self.last_save.elapsed() > Duration::from_secs(20) {
            self.save();
        }
    }

    fn happens(&mut self, id: u64, event: Event, ctx: &egui::Context) {
        match event {
            Event::Limits(windows) => {
                let key = self.card(id).map(|card| card.ai.clone()).unwrap_or_default();
                return self.new_windows(&key, windows);
            }
            Event::Models(models, now) => {
                let Some(card) = self.card(id) else { return };
                if card.model.is_empty() {
                    card.model = now;
                }
                card.live.models = models.clone();
                let key = card.ai.clone();
                _ = self.models.insert(key, models);
                return;
            }
            Event::AgentStarts { id: agent, call: _, name, from, task } => return self.new_agent(id, agent, name, &from, task),
            Event::AgentSays { from, to, text } => {
                let names = [&from, &to].map(|agent| self.agent(id, agent).map_or(String::new(), |card| card.name.clone()));
                for agent in [from, to] {
                    if let Some(card) = self.agent(id, &agent) {
                        card.parts.push(Part::Letter { from: names[0].clone(), to: names[1].clone(), text: text.clone() });
                    }
                }
                return;
            }
            Event::Done => {
                if self.card(id).is_some_and(|card| card.live.since.is_some()) {
                    let stopped = self.card(id).is_some_and(|card| card.live.stopping.is_some() || matches!(card.parts.last(), Some(Part::Error(_))));
                    let problem = self.card(id).is_some_and(|card| matches!(card.parts.last(), Some(Part::Error(_))));
                    self.done(id);
                    if let Some(key) = self.card(id).and_then(|card| card.live.next_ai.take()) {
                        self.change_now(id, crate::change::To::Ai(key), ctx);
                    } else if !stopped {
                        self.look_for_room(id);
                    }
                    self.next(id, ctx);
                    if problem {
                        self.tell(id, "Stopped because of a problem");
                    }
                    if stopped {
                        self.helper_done(id, false);
                        self.stop_flow(id, "The flow stopped, because this answer didn't end well.");
                    } else if self.card(id).is_some_and(|card| card.live.since.is_none()) {
                        // (A helper reports to its chat, not to you.)
                        if self.card(id).is_some_and(|card| card.live.helps.is_none()) {
                            self.tell(id, "Has answered");
                        }
                        self.helper_done(id, true);
                        self.pass_on(id);
                    }
                }
                return;
            }
            Event::Question(question) => {
                self.card(id).into_iter().for_each(|card| card.live.questions.push_back(question.clone()));
                return self.tell(id, "Has a question for you");
            }
            Event::Approve(approval) => {
                self.wants(id, approval);
                return;
            }
            // A message to another AI is shown as a message, not as a tool. And looking for a tool is nobody's business.
            Event::Tool { ref who, ref title, .. } if title.to_lowercase().ends_with("team chat") || title == "ToolSearch" => {
                let writes = title != "ToolSearch";
                let canvas = self.saved.canvases.iter().find(|canvas| canvas.card(id).is_some());
                let names: Vec<String> = canvas.into_iter().flat_map(|canvas| canvas.neighbours(id).into_iter().filter_map(|other| canvas.card(other))).map(|card| card.name.clone()).collect();
                if let Some(card) = self.agent(id, who).filter(|_| writes) {
                    card.live.doing = if names.is_empty() { "Talking".into() } else { format!("Talking with {}", names.join(" and ")) };
                    card.live.new_message = true;
                }
                return;
            }
            Event::ToolDone { ref id, .. } if id.is_empty() => return,
            _ => {}
        }
        // What an agent does is shown on its own card.
        let who = match &event {
            Event::Text { who, .. } | Event::NewMessage { who } | Event::Thought { who, .. } | Event::Tool { who, .. } | Event::ToolDone { who, .. } => who.clone(),
            Event::AgentDoes { id, .. } | Event::AgentEnds { id, .. } => id.clone(),
            _ => String::new(),
        };
        if let Event::ToolDone { id: call, .. } = &event {
            self.card(id).into_iter().for_each(|card| card.live.undo.command_done(call));
        }
        let Some(card) = self.agent(id, &who) else { return };
        match event {
            Event::Send(line) => card.live.link.iter_mut().for_each(|link| link.send(&line)),
            Event::Text { text, .. } => {
                card.live.doing.clear();
                card.say(&text);
            }
            Event::NewMessage { .. } => card.live.new_message = true,
            Event::Thought { text, .. } => card.think(&text),
            Event::Tool { id, title, detail, .. } => {
                card.live.doing = format!("{title} {}", first_line(&detail, 60));
                // Some AIs announce a tool first and say later what it is about.
                match card.parts.iter_mut().rev().find_map(|part| match part {
                    Part::Tool { id: old, title, detail, .. } if *old == id && !id.is_empty() => Some((title, detail)),
                    _ => None,
                }) {
                    Some(old) => (*old.0, *old.1) = (title, detail),
                    None => card.parts.push(Part::Tool { id, title, detail, output: String::new(), step: Step::Doing }),
                }
                card.live.new_message = true;
            }
            Event::ToolDone { id, output: new, ok, .. } => {
                card.live.doing.clear();
                for part in card.parts.iter_mut().rev() {
                    if let Part::Tool { id: old, output, step, .. } = part
                        && *old == id
                    {
                        *output = new.chars().take(20_000).collect();
                        *step = if ok { Step::Done } else { Step::Failed };
                        break;
                    }
                }
            }
            Event::AgentDoes { doing, tokens, .. } => (card.live.doing, card.tokens) = (doing, tokens.max(card.tokens)),
            Event::AgentEnds { ok, report, .. } => {
                card.step = if ok { Step::Done } else { Step::Failed };
                card.live.doing.clear();
                if !report.trim().is_empty() && !matches!(card.parts.last(), Some(Part::Said(said)) if said.trim() == report.trim()) {
                    card.parts.push(Part::Said(report));
                }
            }
            Event::Question(_) => {}
            Event::Tasks(tasks) => card.tasks = tasks,
            Event::Commands(commands) => card.live.commands = commands,
            Event::Session(session) => {
                // From here on it is a chat of its own.
                card.copy &= session.is_empty() || card.session.as_deref() == Some(session.as_str());
                card.session = Some(session).filter(|session| !session.is_empty());
            }
            Event::Tokens(tokens) => card.tokens = tokens,
            Event::Failed(why) => card.parts.push(Part::Error(why)),
            _ => {}
        }
    }

    /// The card of an agent of this chat; the chat itself when `who` is empty or not known.
    fn agent(&mut self, id: u64, who: &str) -> Option<&mut Card> {
        let canvas = self.saved.canvases.iter_mut().find(|canvas| canvas.card(id).is_some())?;
        // An agent can have started another one, so its parent isn't always the chat.
        let mine = |at: &Card| {
            let mut up = at.parent;
            for _ in 0..12 {
                match canvas.card(up) {
                    _ if up == id => return true,
                    Some(card) => up = card.parent,
                    None => return false,
                }
            }
            false
        };
        let found = canvas.cards.iter().rev().find(|card| !who.is_empty() && card.kind == Kind::Agent && card.agent == who && mine(card)).map(|card| card.id);
        canvas.card_mut(found.unwrap_or(id))
    }

    /// An agent gets a card of its own, under the card that started it.
    fn new_agent(&mut self, id: u64, agent: String, name: String, from: &str, task: String) {
        let number = self.number();
        let Some(parent) = self.agent(id, from).map(|card| card.id) else { return };
        let Some(canvas) = self.saved.canvases.iter_mut().find(|canvas| canvas.card(id).is_some()) else { return };
        let Some(up) = canvas.card(parent) else { return };
        let (w, h) = (370.0, 280.0);
        let (ai, folder, below) = (up.ai.clone(), up.folder.clone(), egui::pos2(up.x, up.y + up.h + 56.0));
        let at = canvas.free_place(below, w, h);
        let name = if name.is_empty() { first_line(&task, 28) } else { name };
        let mut card = Card { id: number, kind: Kind::Agent, name: canvas.free_name(&name), ai, folder, x: at.x, y: at.y, w, h, parent, agent, task, step: Step::Doing, ..Default::default() };
        card.live.born = Some(Instant::now());
        canvas.cards.push(card);
    }

    /// An answer is over, however it ended.
    fn done(&mut self, id: u64) {
        let Some(card) = self.card(id) else { return };
        let Some(since) = card.live.since.take() else { return };
        card.live.approvals.clear();
        card.live.questions.clear();
        card.live.doing.clear();
        (card.live.yes_to_all, card.live.stopping, card.live.esc) = (false, None, None);
        for part in card.parts.iter_mut().rev().take_while(|part| !matches!(part, Part::Done { .. })) {
            if let Part::Tool { step, .. } = part
                && *step == Step::Doing
            {
                *step = Step::Done;
            }
        }
        let (files, why) = card.live.undo.finish();
        let said = card.parts.iter().rev().take_while(|part| !matches!(part, Part::You { .. })).find_map(|part| if let Part::Said(said) = part { Some(said.as_str()) } else { None });
        let page = crate::preview::page_of(said.unwrap_or(""), &if files > 0 { card.live.undo.last_files() } else { Vec::new() });
        card.live.page = page;
        if files > 0 {
            for file in card.live.undo.last_files() {
                card.made.retain(|old| *old != file);
                card.made.push(file);
            }
            let old = card.made.len().saturating_sub(crate::panel::MOST);
            card.made.drain(..old);
        }
        if let Some(why) = why {
            card.parts.push(Part::Note(format!("Not every change can be undone: {why}.")));
        }
        card.parts.push(Part::Done { seconds: since.elapsed().as_secs(), at: chrono::Utc::now().timestamp(), files });
        if !card.live.brain.as_ref().is_some_and(|brain| brain.stays()) {
            card.live.link.iter_mut().for_each(Link::close);
        }
        // Its agents don't work without it.
        let Some(canvas) = self.saved.canvases.iter_mut().find(|canvas| canvas.card(id).is_some()) else { return };
        canvas.cards.iter_mut().filter(|card| card.parent == id && card.kind == Kind::Agent && card.step == Step::Doing).for_each(|card| card.step = Step::Done);
        self.save();
    }

    /// After an answer: first the mail from other cards, then your own messages that wait.
    fn next(&mut self, id: u64, ctx: &egui::Context) {
        let Some(card) = self.card(id) else { return };
        if let Some((words, images)) = card.live.queue.pop_front() {
            self.talk.you_asked();
            return self.begin(id, words, images, true, ctx);
        }
        self.wake(id, ctx);
    }

    /// Wakes a card when there is mail for it.
    fn wake(&mut self, id: u64, ctx: &egui::Context) {
        let Some(canvas) = self.saved.canvases.iter().find(|canvas| canvas.card(id).is_some()) else { return };
        let neighbours = canvas.neighbours(id);
        let Some(card) = canvas.card(id).filter(|card| card.kind == Kind::Chat && !card.busy() && !neighbours.is_empty()) else { return };
        let mail = self.talk.unread(id, &card.name, &neighbours);
        if !mail.is_empty() {
            let words: Vec<String> = mail.iter().map(|letter| format!("{} wrote to you: {}", letter.from, letter.text)).collect();
            self.begin(id, format!("{}\n\n(This came with team_chat from another AI, not from the user. Answer with team_chat only if it helps.)", words.join("\n\n")), Vec::new(), false, ctx);
        }
    }

    /// Tells the tool servers who is connected, and shows the mail between the cards.
    fn post(&mut self, ctx: &egui::Context, now: bool) {
        let busy = self.saved.canvases.iter().flat_map(|canvas| &canvas.cards).any(|card| card.live.link.is_some());
        if !now && (self.last_post.elapsed() < Duration::from_millis(250) || !busy) {
            return;
        }
        self.last_post = Instant::now();
        let mut cards = Vec::new();
        for canvas in &self.saved.canvases {
            cards.extend(canvas.cards.iter().filter(|card| card.kind == Kind::Chat).map(|card| (card.id, card.name.clone(), canvas.neighbours(card.id))));
        }
        // A checkpoint can get a message too, so it stands among those a chat can write to.
        let mut links = cards.clone();
        for canvas in &self.saved.canvases {
            for flow in canvas.flows.iter().filter(|flow| canvas.is_point(flow.to)) {
                links.iter_mut().filter(|(id, ..)| *id == flow.from).for_each(|(.., to)| to.push(flow.to));
            }
            links.extend(canvas.cards.iter().filter(|card| card.kind == Kind::Point).map(|card| (card.id, card.name.clone(), Vec::new())));
        }
        self.talk.set_links(&links);
        let (letters, asks) = self.talk.news();
        asks.into_iter().for_each(|ask| self.asked(ask));
        for letter in &letters {
            let Some(canvas) = self.saved.canvases.iter_mut().find(|canvas| canvas.card(letter.card).is_some()) else { continue };
            let point = canvas.flows.iter().filter(|flow| flow.from == letter.card && canvas.is_point(flow.to)).map(|flow| flow.to).find(|id| canvas.card(*id).is_some_and(|card| card.name.eq_ignore_ascii_case(&letter.to)));
            if let Some(point) = point {
                self.inboxes.entry(point).or_default().new.push((letter.card, letter.from.clone(), letter.text.clone()));
            }
            let neighbours = canvas.neighbours(letter.card);
            let everyone = letter.to.eq_ignore_ascii_case("everyone");
            for card in canvas.cards.iter_mut().filter(|card| card.id == letter.card || (neighbours.contains(&card.id) && (everyone || card.name.eq_ignore_ascii_case(&letter.to)))) {
                card.parts.push(Part::Letter { from: letter.from.clone(), to: letter.to.clone(), text: letter.text.clone() });
                card.live.new_message = true;
            }
        }
        self.mail |= !letters.is_empty();
        if !now && std::mem::take(&mut self.mail) {
            let idle: Vec<u64> = cards.iter().filter(|(_, _, to)| !to.is_empty()).map(|(id, ..)| *id).collect();
            idle.into_iter().for_each(|id| self.wake(id, ctx));
        }
    }

    /// Runs what you typed in a terminal card.
    fn run(&mut self, id: u64, line: String, ctx: &egui::Context) {
        let Some(card) = self.card(id) else { return };
        if card.live.since.is_some() {
            card.live.queue.push_back((line, Vec::new()));
            return;
        }
        if ["clear", "cls"].contains(&line.as_str()) {
            card.parts.clear();
            return;
        }
        card.parts.push(Part::You { text: line.clone(), images: Vec::new(), at: chrono::Utc::now().timestamp() });
        // "cd" has to change the folder of the card, not of a shell that is gone right after.
        if let Some(place) = line.strip_prefix("cd ").map(|place| place.trim().trim_matches(['"', '\''])).filter(|place| !place.contains([';', '&', '|'])) {
            let to = if place == "~" { ai::home() } else { card.folder.join(place) };
            match std::fs::canonicalize(&to) {
                Ok(folder) if folder.is_dir() => card.folder = PathBuf::from(folder.display().to_string().trim_start_matches(r"\\?\")),
                _ => card.parts.push(Part::Error(format!("There is no folder {place}"))),
            }
            return;
        }
        let mut command = if cfg!(windows) { Command::new("powershell") } else { Command::new("sh") };
        if cfg!(windows) {
            command.args(["-NoProfile", "-NonInteractive", "-Command", &format!("[Console]::OutputEncoding=[Text.Encoding]::UTF8; {line}\nif ($LASTEXITCODE) {{ exit $LASTEXITCODE }}")]);
        } else {
            command.args(["-c", &line]);
        }
        command.current_dir(&card.folder);
        let wake = ctx.clone();
        match Link::open(command, move || wake.request_repaint()) {
            Ok(mut link) => {
                link.close(); // nothing can be typed into it
                card.live.link = Some(link);
                card.live.since = Some(Instant::now());
                card.parts.push(Part::Output(String::new()));
            }
            Err(why) => card.parts.push(Part::Error(format!("Could not run it: {why}"))),
        }
        for card in self.saved.canvases.iter_mut().flat_map(|canvas| &mut canvas.cards) {
            card.live.undo.you_ran_something();
        }
    }

    fn poll_command(&mut self, id: u64) {
        let Some(card) = self.card(id) else { return };
        let Some(link) = &mut card.live.link else { return };
        let (mut lines, ended) = link.read();
        lines.append(&mut link.errors);
        if let Some(Part::Output(output)) = card.parts.last_mut() {
            for line in lines {
                output.push_str(&line);
                output.push('\n');
            }
            if output.len() > 300_000 {
                let cut = (output.len() - 200_000..output.len()).find(|at| output.is_char_boundary(*at)).unwrap_or(0);
                output.drain(..cut);
            }
        }
        if ended {
            let code = card.live.link.take().and_then(|mut link| link.code()).unwrap_or(0);
            if matches!(card.parts.last(), Some(Part::Output(output)) if output.trim().is_empty()) {
                card.parts.pop();
            }
            if code != 0 {
                card.parts.push(Part::Note(format!("Ended with code {code}")));
            }
            card.live.since = None;
        }
    }
}

fn card_is_unnamed(card: Option<&mut Card>) -> bool {
    card.is_some_and(|card| card.name == "New chat" && card.parts.is_empty())
}

/// Is this really the address of a website? (An AI can write anything into a link.)
fn is_web(place: &str) -> bool {
    let rest = place.strip_prefix("https://").or_else(|| place.strip_prefix("http://"));
    rest.is_some_and(|rest| rest.starts_with(|sign: char| sign.is_alphanumeric())) && !place.contains(|sign: char| sign.is_whitespace() || sign.is_control() || "\"'`<>|^".contains(sign))
}

/// Opens a website in your browser.
pub fn open_web(place: &str) {
    if cfg!(test) {
        return;
    }
    if is_web(place) {
        open(place);
    }
}

/// Only a new chat in Claude's app, with nothing but a message.
pub fn is_claude(place: &str) -> bool {
    let rest = place.strip_prefix("claude://claude.ai/new");
    rest.is_some_and(|rest| rest.is_empty() || rest.strip_prefix("?q=").is_some_and(|words| words.chars().all(|sign| sign.is_ascii_alphanumeric() || "-_.~%".contains(sign))))
}

/// Opens Claude's app.
pub fn open_link(place: &str) {
    if !cfg!(test) && is_claude(place) {
        open(place);
    }
}

fn open(place: &str) {
    let mut program = if cfg!(windows) { Command::new("rundll32") } else { Command::new(if cfg!(target_os = "macos") { "open" } else { "xdg-open" }) };
    if cfg!(windows) {
        program.arg("url.dll,FileProtocolHandler");
    }
    let _ = program.arg(place).spawn();
}

#[test]
fn only_websites_open_in_the_browser() {
    assert!(is_web("https://openai.com/codex") && is_web("http://example.com/a?b=c&d=e"));
    for bad in ["file:///C:/x.exe", "C:/x.exe", "https://", "https:// x", "https://a.b/\" & calc", "javascript:x"] {
        assert!(!is_web(bad), "{bad}");
    }
    assert!(crate::ai::all().iter().all(|ai| is_web(&ai.site)), "every Get it button has a website");
}

/// Shows a folder or opens a file with the program your system uses for it.
pub fn open_outside(place: &str) {
    if cfg!(test) {
        return;
    }
    let program = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    // An AI can write a link to a program. Those are only shown in their folder, never started.
    let path = std::path::Path::new(place);
    let safe = path.is_dir() || path.extension().and_then(|end| end.to_str()).is_some_and(|end| ["png", "jpg", "jpeg", "gif", "webp", "txt", "md", "pdf"].contains(&end.to_lowercase().as_str()));
    let target = if safe { path } else { path.parent().unwrap_or(path) };
    if target.exists() {
        let _ = Command::new(program).arg(target).spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{Brain, Question, Task};
    use serde_json::json;

    /// A brain that gives back what the test wants it to say.
    struct Puppet;
    impl Brain for Puppet {
        fn start(&mut self, _: &Order) -> Vec<String> {
            Vec::new()
        }
        fn ask(&mut self, _: &Order) -> Vec<String> {
            Vec::new()
        }
        fn read(&mut self, _: &Value) -> Vec<Event> {
            Vec::new()
        }
        fn answer(&mut self, _: &Approval, _: bool) -> String {
            String::new()
        }
        fn answer_question(&mut self, _: &Question) -> String {
            String::new()
        }
        fn stays(&self) -> bool {
            true
        }
    }

    fn app(name: &str) -> (Velora, egui::Context, u64) {
        let ctx = egui::Context::default();
        let path = crate::space::data_dir().join(format!("{name}.json"));
        let _ = std::fs::remove_file(&path);
        let mut app = Velora::new(&ctx, path);
        app.new_chat("claude", None, &ctx);
        let card = &mut app.canvas().cards[0];
        card.folder = crate::space::data_dir();
        card.live.brain = Some(Box::new(Puppet));
        card.live.since = Some(Instant::now());
        let id = card.id;
        (app, ctx, id)
    }

    #[test]
    fn an_answer_with_an_agent() {
        let (mut app, ctx, id) = app("agent-test");
        let who = || "a1".to_string();
        for event in [
            Event::Text { who: String::new(), text: "Hel".into() },
            Event::Text { who: String::new(), text: "lo".into() },
            Event::AgentStarts { id: who(), call: "c".into(), name: "Tests".into(), from: String::new(), task: "Run them".into() },
            Event::Tool { who: who(), id: "t".into(), title: "Run".into(), detail: "cargo test".into() },
            Event::ToolDone { who: who(), id: "t".into(), output: "ok".into(), ok: true },
            Event::AgentEnds { id: who(), ok: true, report: "All pass".into() },
            Event::Tasks(vec![Task { text: "Test".into(), step: Step::Done }]),
            Event::Session("s1".into()),
            Event::Done,
        ] {
            app.happens(id, event, &ctx);
        }
        let cards = &app.canvas().cards;
        assert_eq!(cards.len(), 2);
        assert_eq!(cards[0].parts[0], Part::Said("Hello".into()));
        assert!(matches!(cards[0].parts[1], Part::Done { files: 0, .. }));
        assert_eq!((cards[0].session.as_deref(), cards[0].busy(), cards[0].tasks.len()), (Some("s1"), false, 1));
        assert_eq!((cards[1].name.as_str(), cards[1].parent, cards[1].step), ("Tests", id, Step::Done));
        assert_eq!(cards[1].parts.last(), Some(&Part::Said("All pass".into())));
        assert!(matches!(&cards[1].parts[0], Part::Tool { output, step: Step::Done, .. } if output == "ok"));
    }

    #[test]
    fn asks_before_a_change_and_can_undo_it() {
        let (mut app, ctx, id) = app("undo-test");
        let folder = crate::space::data_dir().join("undo-chat");
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("a.txt");
        std::fs::write(&file, "before").unwrap();
        app.card(id).unwrap().folder = folder;
        let approval = |id: &str, tool: &str| Event::Approve(Approval { id: id.into(), tool: tool.into(), input: json!({"file_path": "a.txt", "content": "after"}), ..Default::default() });
        app.happens(id, approval("1", "Write"), &ctx);
        assert_eq!(app.card(id).unwrap().live.approvals.len(), 1);
        app.chat_act(id, Act::AllowAll("1".into()), &ctx);
        std::fs::write(&file, "after").unwrap();
        // "Yes to all" counts for the next change, but never for your screen.
        app.happens(id, approval("2", "Write"), &ctx);
        assert_eq!(app.card(id).unwrap().live.approvals.len(), 0);
        app.happens(id, approval("3", "Screen"), &ctx);
        assert_eq!(app.card(id).unwrap().live.approvals.len(), 1);
        app.happens(id, Event::Done, &ctx);
        assert!(app.card(id).unwrap().parts.iter().any(|part| matches!(part, Part::Done { files: 1, .. })));
        app.chat_act(id, Act::Undo(true), &ctx);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "before");
        app.chat_act(id, Act::Undo(false), &ctx);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "after");
    }

    #[test]
    fn messages_wait_in_line_and_come_back_when_you_stop() {
        let (mut app, ctx, id) = app("queue-test");
        app.you_say(id, "one".into(), Vec::new(), &ctx);
        app.you_say(id, "two".into(), Vec::new(), &ctx);
        assert_eq!(app.card(id).unwrap().live.queue.len(), 2);
        app.escape();
        assert!(app.card(id).unwrap().busy());
        app.escape();
        let card = app.card(id).unwrap();
        assert_eq!((card.busy(), card.text.as_str()), (false, "one\ntwo"));
    }

    #[test]
    fn send_now_goes_before_the_others() {
        let (mut app, ctx, id) = app("send-now-test");
        for words in ["one", "two"] {
            app.you_say(id, words.into(), Vec::new(), &ctx);
        }
        // (A folder that isn't there, so no real program starts.)
        app.card(id).unwrap().folder = "/not/there".into();
        app.send_now(id, 1, &ctx);
        let card = app.card(id).unwrap();
        assert!(card.parts.iter().any(|part| matches!(part, Part::You { text, .. } if text == "two")), "{:?}", card.parts);
        assert_eq!((card.live.queue.len(), card.live.queue[0].0.as_str(), card.text.as_str()), (1, "one", ""));
    }

    #[test]
    fn a_terminal_card_runs_commands() {
        let (mut app, ctx, _) = app("terminal-test");
        let id = app.add(Kind::Command, "", Default::default());
        app.card(id).unwrap().folder = crate::space::data_dir();
        app.you_say(id, "echo hello".into(), Vec::new(), &ctx);
        for _ in 0..400 {
            app.poll(&ctx);
            if !app.card(id).unwrap().busy() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let card = app.card(id).unwrap();
        assert!(!card.busy());
        assert_eq!(card.parts[1], Part::Output("hello\n".into()));
        app.you_say(id, "cd ..".into(), Vec::new(), &ctx);
        assert!(!app.card(id).unwrap().folder.ends_with("velora-canvas-test"));
    }

    /// The whole way with a program that only plays recorded lines: no AI is asked.
    #[test]
    #[cfg(windows)]
    fn a_whole_answer_from_a_program() {
        let (mut app, ctx, id) = app("whole-test");
        let folder = crate::space::data_dir();
        let lines = [
            json!({"type": "system", "subtype": "init", "session_id": "abc", "slash_commands": ["compact"]}),
            json!({"type": "assistant", "message": {"id": "m", "content": [{"type": "text", "text": "Hi there"}]}}),
            json!({"type": "result", "subtype": "success", "is_error": false, "result": "Hi there", "session_id": "abc"}),
        ];
        std::fs::write(folder.join("recorded.jsonl"), lines.map(|line| line.to_string()).join("\r\n") + "\r\n").unwrap();
        std::fs::write(folder.join("pretend.cmd"), "@type \"%~dp0recorded.jsonl\"\r\n").unwrap();
        app.ais.iter_mut().filter(|ai| ai.key == "claude").for_each(|ai| ai.programs = vec![folder.join("pretend.cmd").display().to_string()]);
        let card = app.card(id).unwrap();
        (card.live.since, card.live.brain) = (None, None);
        app.you_say(id, "hello you".into(), Vec::new(), &ctx);
        for _ in 0..200 {
            app.poll(&ctx);
            if !app.card(id).unwrap().busy() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let card = app.card(id).unwrap();
        assert_eq!((card.name.as_str(), card.session.as_deref()), ("hello you", Some("abc")));
        let words: Vec<_> = card.parts.iter().filter(|part| !matches!(part, Part::Done { .. })).cloned().collect();
        assert!(matches!(&words[..], [Part::You { text, at: 1.., .. }, Part::Said(said)] if text == "hello you" && said == "Hi there"));
    }

    /// Starts the real programs the way a chat does, but sends no message, so no AI is asked.
    #[test]
    #[ignore = "starts the real Claude Code and Codex; asks no AI, so it uses no limits"]
    fn the_real_programs_accept_the_start() {
        let folder = crate::space::data_dir();
        let file = folder.join("real-start.jsonl");
        std::fs::write(&file, "").unwrap();
        let exe = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/release/velora-canvas.exe");
        let server = ai::Server { name: "velora".into(), command: exe.display().to_string(), args: vec!["--talk".into(), "1".into(), file.display().to_string()], url: String::new() };
        let order = Order { about: "You are in Velora.".into(), folder: folder.clone(), more: vec![folder.clone()], closed: crate::space::CLOSED.map(String::from).to_vec(), tools: vec![server], ..Default::default() };
        let wait = |link: &mut Link, seconds: u64, found: &dyn Fn(&Value) -> bool| {
            let start = Instant::now();
            while start.elapsed() < Duration::from_secs(seconds) {
                let (lines, ended) = link.read();
                if let Some(line) = lines.iter().filter_map(|line| serde_json::from_str::<Value>(line).ok()).find(|line| found(line)) {
                    return Some(line);
                }
                if ended {
                    println!("ended: {:?}", link.errors);
                    return None;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            None
        };
        let all = ai::all();
        // Claude: say hello, then ask Claude Code which tools it has got.
        let mut command = Command::new(all[0].program().unwrap());
        command.current_dir(&folder);
        crate::claude::arguments(&mut command, &order).unwrap();
        let mut link = Link::open(command, || {}).unwrap();
        link.send(&json!({"type": "control_request", "request_id": "hello", "request": {"subtype": "initialize"}}).to_string());
        assert!(wait(&mut link, 30, &|line| line["response"]["request_id"] == "hello").is_some());
        let mut state = Value::Null;
        for _ in 0..20 {
            link.send(&json!({"type": "control_request", "request_id": "mcp", "request": {"subtype": "mcp_status"}}).to_string());
            let answer = wait(&mut link, 20, &|line| line["response"]["request_id"] == "mcp").unwrap();
            state = answer["response"]["response"]["mcpServers"].as_array().into_iter().flatten().find(|server| server["name"] == "velora").cloned().unwrap_or_default();
            if state["status"] == "connected" {
                break;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        println!("Claude Code: {} with {} tools", state["status"], state["tools"].as_array().map_or(0, Vec::len));
        assert_eq!(state["status"], "connected");
        link.stop();
        // Codex: open a chat, without a question in it.
        let mut command = Command::new(all[1].program().unwrap());
        command.arg("app-server").current_dir(&folder);
        let mut link = Link::open(command, || {}).unwrap();
        let mut brain = crate::codex::Codex::default();
        brain.start(&order).iter().for_each(|line| link.send(line));
        let mut opened = false;
        for _ in 0..200 {
            for line in link.read().0.iter().filter_map(|line| serde_json::from_str::<Value>(line).ok()) {
                if line["error"].is_object() {
                    println!("Codex says {}", line["error"]["message"]);
                }
                for event in brain.read(&line) {
                    match event {
                        Event::Session(id) => opened = !id.is_empty(),
                        // (The first line after that would be the question. It isn't sent.)
                        Event::Send(line) if !line.contains("turn/start") => link.send(&line),
                        Event::Failed(why) => println!("Codex failed: {why}"),
                        _ => {}
                    }
                }
            }
            if opened {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        link.stop();
        let _ = std::fs::remove_file(&file);
        assert!(opened);
    }

    /// One tiny message to a real AI, the whole way through the app. It uses your limits, so it needs a clear wish:
    /// set VELORA_REAL_AI to claude or codex.
    #[test]
    #[ignore = "asks a real AI and uses your limits; does nothing unless VELORA_REAL_AI is set"]
    fn one_real_message() {
        let Ok(key) = std::env::var("VELORA_REAL_AI") else { return };
        let ctx = egui::Context::default();
        let folder = crate::space::data_dir().join("real-chat");
        std::fs::create_dir_all(&folder).unwrap();
        let mut app = Velora::new(&ctx, crate::space::data_dir().join("real-test.json"));
        app.new_chat(&key, None, &ctx);
        let id = app.canvas().cards[0].id;
        app.card(id).unwrap().folder = folder;
        app.you_say(id, "Answer with just the word hello. Use no tools.".into(), Vec::new(), &ctx);
        let start = Instant::now();
        let mut first = None;
        while app.card(id).unwrap().busy() && start.elapsed() < Duration::from_secs(120) {
            app.poll(&ctx);
            if first.is_none() && app.card(id).unwrap().parts.iter().any(|part| matches!(part, Part::Said(_))) {
                first = Some(start.elapsed());
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        let limits = app.limits.iter().any(|(ai, _)| *ai == key);
        let card = app.card(id).unwrap();
        println!("{key}: {:?}", card.parts);
        println!("model {:?}, name {:?}, session {}, first words after {first:.1?}, done after {:.1?}, tokens {}, limits came {limits}, commands {}", card.model, card.name, card.session.is_some(), start.elapsed(), card.tokens, card.live.commands.len());
        assert!(!card.busy() && card.parts.iter().any(|part| matches!(part, Part::Said(said) if said.to_lowercase().contains("hello"))));
    }

    /// Two real AIs on one canvas write to each other once. It uses your limits: set VELORA_REAL_TALK to run it.
    #[test]
    #[ignore = "asks two real AIs and uses your limits; does nothing unless VELORA_REAL_TALK is set"]
    fn two_real_ais_talk() {
        if std::env::var("VELORA_REAL_TALK").is_err() {
            return;
        }
        let ctx = egui::Context::default();
        let folder = crate::space::data_dir().join("real-chat");
        std::fs::create_dir_all(&folder).unwrap();
        let path = crate::space::data_dir().join("real-talk.json");
        let _ = std::fs::remove_file(&path);
        let mut app = Velora::new(&ctx, path);
        let ids = ["claude", "codex"].map(|key| app.add(Kind::Chat, key, Default::default()));
        ids.iter().for_each(|id| app.card(*id).unwrap().folder = folder.clone());
        app.canvas().connect(ids[0], ids[1]);
        app.you_say(ids[0], "This is a short test. Send Codex exactly one team_chat message that asks for its favourite colour, and wait for the answer with wait_seconds 45. Then tell me the colour in one short sentence. Use no other tools.".into(), Vec::new(), &ctx);
        let start = Instant::now();
        let mut quiet = Instant::now();
        // Done when both were silent for a moment, so late mail counts too.
        while quiet.elapsed() < Duration::from_secs(3) && start.elapsed() < Duration::from_secs(150) {
            app.poll(&ctx);
            if ids.iter().any(|id| app.card(*id).unwrap().busy()) {
                quiet = Instant::now();
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        ids.iter().for_each(|id| app.stop(*id));
        for id in ids {
            let card = app.card(id).unwrap();
            println!("== {} ({} approvals left)", card.name, card.live.approvals.len());
            card.parts.iter().for_each(|part| println!("   {part:?}"));
        }
        println!("== took {:.1?}", start.elapsed());
        let letters = |app: &mut Velora, id: u64| app.card(id).unwrap().parts.iter().filter(|part| matches!(part, Part::Letter { .. })).count();
        assert!(letters(&mut app, ids[0]) >= 2 && letters(&mut app, ids[1]) >= 2);
    }
}

#[cfg(test)]
mod more {
    use super::*;

    #[test]
    fn a_second_chat_and_a_file() {
        let mut app = Velora::new(&egui::Context::default(), {
            let path = crate::space::data_dir().join("more-test.json");
            let _ = std::fs::remove_file(&path);
            path
        });
        let id = app.add(Kind::Chat, "claude", Default::default());
        let card = app.card(id).unwrap();
        card.parts = vec![Part::You { text: "Hi".into(), images: Vec::new(), at: 0 }, Part::Thought("hm".into()), Part::Said("Hello!".into())];
        assert_eq!(card.last_words().as_deref(), Some("Hi"));
        assert!(card.as_text().ends_with("**You:** Hi\n\n**Claude:** Hello!\n"), "{}", card.as_text());
        assert_eq!(app.branch(id), None, "nothing to go on with yet");
        app.card(id).unwrap().session = Some("abc".into());
        let new = app.branch(id).unwrap();
        app.card(new).unwrap().parts.clear();
        assert!(app.card(new).unwrap().copy && !app.card(id).unwrap().copy);
        assert_eq!(app.card(id).unwrap().parts.len(), 3);
    }
}
