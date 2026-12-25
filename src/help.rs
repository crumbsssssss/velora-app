//! The help page. The answers to the usual questions are built in and cost nothing.
//! You can also ask Claude Sonnet 5.6, but only with a second Claude account that you sign in to just for this.
//! Your main account is never used for it: Velora compares the two before every question.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use eframe::egui::{self, RichText, Ui};
use serde_json::Value;

use crate::ai::quiet;
use crate::app::Velora;
use crate::look::{self, RED, bold, now, text};
use crate::pages::small;
use crate::usage::News;

pub const TERMS: &str = include_str!("../TERMS.md");
pub const PRIVACY: &str = include_str!("../PRIVACY.md");

/// The Velora server, for questions and mistakes.
pub const DISCORD: &str = "https://discord.gg/VPt7yUs8gW";

pub const QUESTIONS: [(&str, &str); 67] = [
    ("Can I tell the AIs how to answer?", "Yes. Open Settings, Instructions. Write what every AI should do, or something for only one of them. New chats follow it."),
    ("Can I make my own theme?", "Yes. Open Settings, Look and pick Your own at the end of the colours. Then choose the background, the buttons and the outline. The letters turn dark or light by themselves, so you can always read them."),
    ("Can I change the colours of the mascot?", "Yes. Open Settings, Look. Under Mascot and logo you pick its colours, or mix your own two. The icon in the taskbar and on the desktop changes too."),
    ("Why can't I close the settings?", "You changed something and didn't save it yet. Click Save to keep it, or Undo changes to go back."),
    ("What does a wire to a widget do?", "The AI of that chat knows what is on the widget. It can add things to your to-do list and tick them off, write in a note, start a countdown or add a new widget. It asks you before it changes anything."),
    ("How do I find an old message?", "Press Ctrl+F and type a word. Velora looks in every message of every chat. Click a result to go there."),
    ("How do I move a chat into a folder or to another canvas?", "Right-click the top of the chat and pick Move to. There you can also copy it, give it a colour or delete it."),
    ("Can I save my own team?", "Yes. Join some chats with wires, right-click the top of one and pick Save as a team. You find it again under Start a team."),
    ("What is a group box?", "A frame with a name around chats that belong together. Hold Shift and drag on the canvas to draw one. Drag its name to move everything in it, right-click its name to change it."),
    ("Can a message wait until my limit resets?", "Yes. Type it, click the clock next to Send and pick When the limit resets. Velora has to be open at that time. If it was closed, nothing goes out by itself."),
    ("Can I go back to an older version?", "Yes. Open Settings, Updates and Discord. There you see every version, with a button to upgrade or to go back. Velora restarts by itself, and your chats stay."),
    ("How do I start?", "Press the plus next to the search box and pick an AI. Write what you want at the bottom of the chat and press Enter. At the top right of the chat you pick the folder it works in."),
    ("What is a canvas?", "A place without edges for many chats at once. Make one with the plus next to the search box. Double-click on it for a new chat, or right-click for a terminal, a note and the other AIs. Drag to move around, and scroll to zoom in and out. Over a chat, scrolling moves the chat; hold Ctrl to zoom there too. A chat stays at its newest words while you zoom."),
    ("How do two AIs talk to each other?", "Put both chats on one canvas. Move your mouse over the first one, and drag the small knob on its left or right side onto the other one. From their next message on they can write to each other, and you see every message. To stop it, click the small cross in the middle of the line."),
    ("What are the small cards under a chat?", "Helper agents. When an AI starts one, it gets a card of its own with its task, what it does and what it found."),
    ("Does it ask before it changes my files?", "Yes. You see the change and pick Yes, Yes to all or No. Yes to all counts for that one answer only. Access to your screen or to another folder is asked every single time."),
    ("How do I undo something?", "Under an answer that changed files there is an arrow. It puts the files back how they were. Files you changed yourself after that are left alone. You can also type /undo and /redo."),
    ("How do I change a wire?", "Right-click it. You can give it a name, a colour and a thickness, change what it does, turn an arrow around, or disconnect it."),
    ("How do I change a checkpoint?", "Right-click it. You can rename it, start or stop it, change what has to be done, copy it, give it a colour, take all its wires off, or remove it."),
    ("How do I change to another chat?", "Click the name of a chat. You see your other chats in Velora, and those you had with Claude Code or Codex on this computer. The folders you made in Claude's app are there too: click one to open it. An older chat brings its list along and goes on as a copy, so the old one stays how it is. Chats from the Claude website can't be opened: Claude doesn't share them with other programs."),
    ("How do I connect and disconnect chats?", "Drag the small circle at the left or right edge of a chat to another chat. A chat can have many wires. To disconnect one, take it near one of its ends and pull: that end comes off. In the middle it only bends. Drop it on another chat to connect it there, or let it hang. Pull off the other end too, and the wire is gone. Drop an end on another wire, and all these chats share one wire: everybody on it can talk to everybody. To cut all of them, right-click the name of the chat and pick Cut all wires."),
    ("How do I ask many AIs at once?", "On a canvas, click the arrow up at the right (Send one message to everyone). Tick who should get it, write your message and press Send. The answers come side by side, and you go on with the one you like best. Each AI that answers uses its own plan."),
    ("How do I start a team?", "On a canvas, click the three joined circles at the right, or right-click and pick A team of AIs. Pick what the team is for and which AI does which part, write the task and press Start. Each one gives its answer to the next, and the team stops by itself. The answers use your plans, and every chat still asks you before it changes something."),
    ("How do I share a canvas or a chat?", "Right-click it on the left, or the name of a chat, and pick Share with others. You see all that goes in the file before you save it. Then send the file to your friend, for example on Discord. They drop it on Velora or press the plus and pick Open a shared file. A shared canvas has the chats, wires and tasks, but not what was said. A shared chat has the messages of you and the AI, but no files and no pictures. Nothing starts by itself when you open one."),
    ("Do my AIs share a memory?", "Yes, one for each folder. When an AI finds out something about your project, it can save it, and every AI you use in that folder knows it from its next message on. You see a small line in the chat when that happens. You can turn the memory off on the Vault page."),
    ("Can Claude let Codex do a part?", "Yes. It asks you first and says which AI, for what. The helper gets its own chat next to it, with a name that says what it works on, and uses its own plan. Its report goes back by itself. One chat can have four helpers at a time."),
    ("What is the crash guard?", "When memory or processor of your computer stay very full, new answers wait. At the bottom you see how many wait and why. They start by themselves when there is room, and nothing that runs is stopped. You can turn it off in the settings, under General."),
    ("How do I see a website or game running?", "When an AI built one, click See it running under its answer. It runs in a card next to the chat. Click the card to play or type in it. It needs Edge or Chrome on your computer, and it only shows pages of this computer."),
    ("How do I download a photo or video?", "Click Download under a picture in a chat. Or put it on the canvas: the Results card shows it, plays videos and has a Download button too. You can add your own files with the plus."),
    ("What is the Results card?", "A card that collects what your AIs make. Right-click the canvas, pick Results, and pull a wire from a chat to it. It shows the last answer, what the AI did, the files it made, and its pictures and videos. You can wire many chats to one card."),
    ("What is the panel at the right?", "Click Tasks and approvals at the top right. It shows the tasks, the folder of the chat you are in, your connectors, what you gave the chat (Inputs) and what it made (Outputs). Click a file to open it."),
    ("How do I draw on the canvas?", "Click the pencil at the right side. Pick a pen, an arrow, a box or a circle and draw. Send it puts your drawing into a chat. Esc closes the tools."),
    ("Can I change the AI in the middle of a chat?", "Yes. Click the name of the model under the chat and pick another one. The new one has to read the whole chat first, which uses some of its limit, so Velora asks you before."),
    ("Can an AI work without asking me each time?", "Yes. Click the name of the model under a chat, then Permissions. Accept edits lets it change files in its folder, Auto also runs usual commands and asks before risky ones, and Plan only lets it read and plan. No guardrails turns the questions off, so use it only in a folder you can lose. Each new chat asks first."),
    ("How do I compare answers?", "Use Send to everyone and tick Compare the answers and pick the best. When they are ready, click Compare and then Keep this one."),
    ("Can I set my own time?", "Yes. In a countdown or under Send later, type what you want: 30 s, 10 min, 1h 30m or 18:30."),
    ("What is While you were away?", "When you come back after some minutes, a small card says which chats are done, which still work and which need you. Click a line to go there."),
    ("My limit is used up. What now?", "Before a limit is full, Velora offers to change to another AI. You can turn that off in Settings, General. Under the message about the limit you can pick another AI. It reads the end of the chat and goes on in a new chat, with its own plan."),
    ("What is a checkpoint?", "A small box on the canvas with a name and with what has to be done. Click its pencil to change both. Pull a wire from a chat to an empty spot, or right-click and pick Checkpoint. It waits for all chats that go in, adds your text, and sends everything to all chats that come out. Press Start in the box. When it is done, a small note in Velora says so, and you find all answers under the pencil. Each AI that answers uses its own plan, and a circle stops after three rounds."),
    ("What is a flow?", "An arrow from one chat to the next: when the first one has answered, its answer goes to the next one. Drag from the small knob of a chat to another chat and pick Send each answer on. With the pencil you write what the next one should do, and after how many rounds it stops. Then press Start. A flow uses your plans like normal messages, and every chat still asks you before it changes something."),
    ("Can I see several chats at once?", "Yes. In a chat that fills the window, press the plus at the top right to add another one beside it. Agents and helpers of the chat show up there by themselves while they work."),
    ("Where are my notifications?", "On your picture at the bottom left. It gets a blue dot when a chat you don't see has answered or needs you. Click it for the list. They never leave Velora."),
    ("What is a live card?", "A card that an AI fills for you: progress, numbers, a chart, a table or a list. It changes while the AI works. Just ask, like: show me the progress on a live card."),
    ("Can I copy and paste?", "Yes. Click a card and press Ctrl+C, then Ctrl+V to get a second one, also on another canvas. Words you paste go into the chat, note or to-do list you picked, or become a new note. A picture goes into the message of the chat you picked."),
    ("What are widgets?", "Small helpers that need no AI, like a clock, a to-do list, a calendar, music, the weather, GIFs or a small V you can pet. Put them on a canvas (double-click an empty place, then Widgets), at the left side (the plus next to the search box) or on the page of a new tab. To remove one, put the mouse on it and click the X."),
    ("How do Quick buttons work?", "Add your message, like \"check my code\", then pull a wire from a chat to the widget. One click sends the message to every chat that is wired to it."),
    ("Which widgets need the internet?", "Weather, GitHub, and GIFs from a link. The weather comes from open-meteo.com, which gets only the name of your city. The others stay on your computer."),
    ("How do I change the wallpaper?", "In the settings under Look. There are some made by Velora, and you can use a picture of your own."),
    ("What does my password protect?", "It keeps others from opening Velora on this computer. Your chats themselves are not encrypted on the disk. Velora has no server, so nobody can send you a new password: if you forget it, close Velora, open canvases.json in the folder .velora-canvas and empty the text after password. With a Claude account you don't need a password."),
    ("How do I get a new version?", "Velora shows a small note when there is one. Click Install, and its setup opens. Before that, Velora checks that the file is exactly the published one. Nothing is installed without your click. What changed is under Help, What's new."),
    ("What is the terminal card?", "A real terminal on the canvas. It runs the normal Command Prompt (cmd) of Windows, or the shell of your system. While you type in it, all keys go to the terminal; click next to it to use Velora's shortcuts again."),
    ("How do I copy text?", "Your own messages have a small copy button under them when the mouse is on them, or right-click them. Everything else you can mark with the mouse and copy with Ctrl+C."),
    ("How do I stop an AI?", "Press Esc twice, or click the square button in the chat. Messages that were still waiting come back into the box."),
    ("Can I write while it works?", "Yes. Your message waits in line and is sent when the answer is done. The cross next to it takes it back. Send now (or Ctrl+Enter) stops the answer and sends it at once."),
    ("It says Claude Code or Codex isn't here", "Velora uses the programs of the AIs. Get the program from its website, open it once and sign in. Then go to Settings, AIs, and press Look again."),
    ("It says I'm not signed in", "Open a terminal and start the program once (type claude or codex), sign in there, and send your message again. Velora itself never asks for a password."),
    ("What is signing in to Velora?", "You pick an AI that is on your computer, and give your account a name. Claude and Codex tell Velora whether you are signed in there, and your plan. There is no Velora server: the account is only on this computer. You can also make one with only a name and a password."),
    ("What is Ultracode?", "A switch under Effort, only for Claude. Claude then splits big work between many helpers. It works with any effort, and it uses much more of your limit."),
    ("Can I have more than one account?", "Yes. Click your name at the bottom left, then Add an account. Each account has its own chats, settings and memory. Change between them there, or log out. Your AIs stay signed in the way they are, so two accounts with Claude use the same Claude plan."),
    ("Does Velora cost something?", "No, all of it is free. The AIs use the plans you have with their companies, with the same limits as in their own apps."),
    ("What is the blue bar at the bottom left?", "How full your Claude limits are, and which plans you have. It turns yellow when a limit gets full, and red when almost nothing is left. Click it to see each limit, when it starts again, and what used your week. Looking uses none of it."),
    ("What is the vault?", "A folder with your notes, as normal Markdown files. Your AIs can look things up in it, and write a note when you say yes. You find it in the settings."),
    ("What is the memory?", "A few lines that every chat knows, like how you want things explained. You can read and change all of it in the vault, under Memory."),
    ("How do I add skills or plugins?", "Click the three layers at the bottom left or at the right of a canvas: a panel opens. Claude and OpenAI show their own lists. GitHub searches everything else, and Extensions are tools like a browser or a calendar. Nobody checked those two. You always see what is inside before you add it, and an extension starts switched off."),
    ("How do I sort my chats?", "Make a folder with the folder button next to the search box, and drag chats into it. Right-click anything to rename, move or delete it. A double-click on a name renames it too."),
    ("Where is my data?", "In the folder .velora-canvas in your user folder, only on this computer. The privacy page says what goes to the AI companies."),
    ("How do I remove Velora?", "In the Windows settings under Apps, pick Velora and Uninstall. You can choose there whether your chats and notes stay."),
];

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum State {
    #[default]
    Unknown,
    Checking,
    SignedOut,
    SigningIn,
    Ready,
    Asking,
}

#[derive(Default)]
pub struct Help {
    pub state: State,
    pub problem: String,
    pub talk: Vec<(bool, String)>, // yours?, and the words
    pub typed: String,
}

pub enum HelpNews {
    State(State, String),
    Answer(Result<String, String>),
}

/// A place of its own for the second sign-in. Claude Code keeps it there, Velora never reads it.
fn place() -> PathBuf {
    crate::space::data_dir().join("help-account")
}

pub fn claude(program: &Path, second: bool) -> Command {
    let mut command = Command::new(program);
    command.current_dir(std::env::temp_dir()).stdin(Stdio::null()).stderr(Stdio::null());
    if second {
        command.env("CLAUDE_CONFIG_DIR", place());
        // Nothing of your main sign-in may get in here.
        for name in ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "CLAUDE_CODE_OAUTH_TOKEN", "ANTHROPIC_BASE_URL"] {
            command.env_remove(name);
        }
    }
    quiet(&mut command);
    command
}

/// Which account is signed in, as a number Velora only uses to compare the two. Ok(None): nobody.
fn account(program: &Path, second: bool) -> Result<Option<String>, String> {
    let output = claude(program, second).args(["auth", "status", "--json"]).output().map_err(|error| error.to_string())?;
    let status: Value = serde_json::from_slice(&output.stdout).map_err(|_| "Claude Code didn't say who is signed in.")?;
    match (status["loggedIn"].as_bool(), status["orgId"].as_str()) {
        (Some(false), _) => Ok(None),
        (Some(true), Some(id)) if !id.is_empty() => Ok(Some(id.to_string())),
        _ => Err("Claude Code didn't say who is signed in.".into()),
    }
}

/// May the help page use the second sign-in? Only when it is surely not the main one.
fn allowed(main: Result<Option<String>, String>, second: Result<Option<String>, String>) -> Result<bool, String> {
    match (main?, second?) {
        (_, None) => Ok(false),
        (Some(main), Some(second)) if main == second => Err("That is your main account. Velora doesn't use it here, so it was signed out again. Sign in with a different one.".into()),
        _ => Ok(true),
    }
}

fn check(program: &Path) -> Result<bool, String> {
    let second = account(program, true);
    let same = allowed(account(program, false), second);
    if same.as_ref().is_err_and(|why| why.contains("main account")) {
        let _ = claude(program, true).args(["auth", "logout"]).stdout(Stdio::null()).status();
    }
    same
}

fn ask(program: &Path, talk: &[(bool, String)]) -> Result<String, String> {
    if !check(program)? {
        return Err("Sign in first.".into());
    }
    let answers: Vec<String> = QUESTIONS.iter().map(|(question, answer)| format!("{question}\n{answer}")).collect();
    let system = format!("You are the help page of Velora, a free desktop app. Answer only questions about Velora, in a few short and simple sentences, and only from the text below. If it isn't in there, say that you don't know.\n\n{}\n\n{TERMS}\n\n{PRIVACY}", answers.join("\n\n"));
    let said: Vec<String> = talk.iter().rev().take(9).rev().map(|(yours, words)| format!("{}: {words}", if *yours { "User" } else { "You" })).collect();
    let mut command = claude(program, true);
    command.args(["-p", "--model", crate::claude::USUAL, "--tools", "", "--strict-mcp-config", "--no-session-persistence", "--output-format", "json", "--system-prompt", &system]);
    let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().map_err(|error| error.to_string())?;
    if let Some(mut input) = child.stdin.take() {
        let _ = std::io::Write::write_all(&mut input, said.join("\n\n").as_bytes());
    }
    let output = child.wait_with_output().map_err(|error| error.to_string())?;
    let answer: Value = serde_json::from_slice(&output.stdout).map_err(|_| "No answer came back.")?;
    let words = answer["result"].as_str().unwrap_or("").to_string();
    if answer["is_error"] == true || words.is_empty() { Err(if words.is_empty() { "No answer came back.".into() } else { words }) } else { Ok(words) }
}

impl Velora {
    fn help_work(&mut self, state: State, work: impl FnOnce(PathBuf) -> HelpNews + Send + 'static) {
        self.help.state = state;
        self.help.problem.clear();
        let Some(program) = self.ai("claude").and_then(|ai| ai.program()).filter(|_| !cfg!(test)) else {
            (self.help.state, self.help.problem) = (State::SignedOut, "Claude Code isn't on this computer yet.".into());
            return;
        };
        let (send, ctx) = (self.desk.send.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let _ = send.send(News::Help(work(program)));
            ctx.request_repaint();
        });
    }

    pub fn help_news(&mut self, news: HelpNews) {
        match news {
            HelpNews::State(state, problem) => (self.help.state, self.help.problem) = (state, problem),
            HelpNews::Answer(answer) => {
                self.help.state = State::Ready;
                match answer {
                    Ok(words) => self.help.talk.push((false, words)),
                    Err(why) => (self.help.problem, self.help.state) = (why, State::Unknown),
                }
            }
        }
    }

    pub fn questions_page(&mut self, ui: &mut Ui) {
        if look::button(ui, "Show me around", true, 1.0).on_hover_text("The short tour again").clicked() {
            self.tour = Some(1);
            if !self.unsaved() {
                self.pages.open = None;
            }
            ui.ctx().request_repaint_of(egui::ViewportId::ROOT);
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Didn't find it? Ask people on the Velora Discord.").font(text(13.0)).color(now().dim));
            if look::button(ui, "Open Discord", false, 0.95).clicked() {
                crate::chat::open_web(DISCORD);
            }
        });
        ui.add_space(8.0);
        let look = now();
        for (question, answer) in QUESTIONS {
            egui::CollapsingHeader::new(RichText::new(question).font(text(14.0)).color(look.text)).show(ui, |ui| small(ui, answer));
            ui.add_space(2.0);
        }
        ui.add_space(8.0);
        small(ui, "These answers are built in and use none of your limits.");
    }

    pub fn ask_page(&mut self, ui: &mut Ui) {
        let look = now();
        ui.label(RichText::new("Ask Claude Sonnet 5.6 about Velora").font(bold(15.0)).color(look.text));
        small(ui, "This never uses your main Claude account. It needs a second one that you sign in to just for this page, and Velora checks before every question that the two are different. Claude Code has to work with that account; a free one may not be enough. Without a second account, use Questions: it covers the same things for free.");
        ui.add_space(6.0);
        if !self.help.problem.is_empty() {
            ui.add(egui::Label::new(RichText::new(&self.help.problem).font(text(13.0)).color(RED)).wrap());
        }
        match self.help.state {
            State::Unknown => {
                if place().is_dir() {
                    self.help_work(State::Checking, |program| match check(&program) {
                        Ok(true) => HelpNews::State(State::Ready, String::new()),
                        Ok(false) => HelpNews::State(State::SignedOut, String::new()),
                        Err(why) => HelpNews::State(State::SignedOut, why),
                    });
                } else {
                    self.help.state = State::SignedOut;
                }
            }
            State::Checking => small(ui, "Checking the sign-in..."),
            State::SignedOut => {
                if look::button(ui, "Sign in with a second account", false, 1.0).clicked() {
                    self.help_work(State::SigningIn, |program| {
                        let _ = std::fs::create_dir_all(place());
                        let _ = claude(&program, true).args(["auth", "login"]).stdout(Stdio::null()).status();
                        match check(&program) {
                            Ok(true) => HelpNews::State(State::Ready, String::new()),
                            Ok(false) => HelpNews::State(State::SignedOut, "The sign-in wasn't finished.".into()),
                            Err(why) => HelpNews::State(State::SignedOut, why),
                        }
                    });
                }
            }
            State::SigningIn => small(ui, "Your browser opened. Finish the sign-in there, with the second account."),
            State::Ready | State::Asking => {
                for (yours, words) in self.help.talk.clone() {
                    ui.add_space(6.0);
                    if yours {
                        ui.label(RichText::new(words).font(bold(13.5)).color(look.text));
                    } else {
                        self.document(ui, &words);
                    }
                }
                if self.help.state == State::Asking {
                    return small(ui, "Sonnet is answering...");
                }
                ui.add_space(8.0);
                let box_ = egui::TextEdit::singleline(&mut self.help.typed).hint_text("Ask something about Velora").font(text(13.5)).desired_width(f32::INFINITY).margin(egui::Margin::same(10));
                let typed = ui.add(box_);
                if typed.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) && !self.help.typed.trim().is_empty() {
                    let words = std::mem::take(&mut self.help.typed);
                    self.help.talk.push((true, words));
                    let talk = self.help.talk.clone();
                    self.help_work(State::Asking, move |program| HelpNews::Answer(ask(&program, &talk)));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_uses_the_main_account() {
        let id = |id: &str| Ok(Some(id.to_string()));
        assert!(allowed(id("a"), id("a")).is_err());
        assert_eq!(allowed(id("a"), id("b")), Ok(true));
        assert_eq!(allowed(id("a"), Ok(None)), Ok(false));
        // When Velora can't tell, it doesn't ask.
        assert!(allowed(Err("?".into()), id("b")).is_err());
        assert!(allowed(id("a"), Err("?".into())).is_err());
    }
}
