//! Sharing with others: a canvas or a chat becomes a file that you send to anybody. Before it is saved you see all
//! that goes in. A file from somebody else is only words here: it is cut to size, shown first, and starts nothing.

use std::path::PathBuf;

use eframe::egui::{self, Align, Align2, Color32, Id, Layout, Rect, RichText, Sense, Stroke, Ui, vec2};
use serde::{Deserialize, Serialize};

use crate::ai::{first_line, home};
use crate::app::Velora;
use crate::flow::Flow;
use crate::look::{self, Icon, bold, icon_button, now, text, title};
use crate::space::{Canvas, Card, Kind, Part};
use crate::usage::News;

const LARGEST: u64 = 5_000_000; // bytes of a file
const MOST_CARDS: usize = 100;
const MOST_TALK: usize = 4000;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shared {
    pub velora: u32, // which kind of file this is; 1 for now
    pub from: String,
    pub name: String,
    pub cards: Vec<One>,
    pub links: Vec<(usize, usize)>,
    pub flows: Vec<(usize, usize, String, u32)>,
    pub joints: Vec<(f32, f32, Vec<usize>)>,
    pub talk: Vec<(bool, String)>, // of a chat: did the person say it, and what
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct One {
    pub kind: String, // chat, checkpoint or widget
    pub ai: String,
    pub name: String,
    pub task: String, // of a checkpoint
    pub place: (f32, f32, f32, f32),
}

/// The window that is open for it.
pub enum Open {
    Out(Shared),
    In(Result<Shared, String>),
    Me,
}

/// "C:\Users\somebody\project" has the name of the person in it. It says "you" instead.
fn clean(words: &str) -> String {
    let Some(name) = home().file_name().map(|name| name.to_string_lossy().to_string()).filter(|name| !name.is_empty()) else { return words.into() };
    let mut out = words.to_string();
    for sign in ["\\\\", "\\", "/"] {
        for folder in ["users", "home"] {
            let find = format!("{folder}{sign}{}", name.to_ascii_lowercase());
            let mut from = 0;
            while let Some(at) = out[from..].to_ascii_lowercase().find(&find).map(|at| at + from) {
                let start = at + folder.len() + sign.len();
                out.replace_range(start..at + find.len(), "you");
                from = start + 3;
            }
        }
    }
    out
}

/// Words of a stranger. A picture in them would be opened from any place they name, so it becomes a plain link.
fn tame(words: &str, most: usize) -> String {
    let words: String = words.chars().filter(|sign| !sign.is_control() || *sign == '\n' || *sign == '\t').take(most).collect();
    words.replace("![", "[")
}

impl Shared {
    pub fn canvas(canvas: &Canvas, from: String) -> Shared {
        Shared::some(canvas, from, &|_| true)
    }

    pub fn some(canvas: &Canvas, from: String, which: &dyn Fn(&Card) -> bool) -> Shared {
        let cards: Vec<&Card> = canvas.cards.iter().filter(|card| which(card) && matches!(card.kind, Kind::Chat | Kind::Point | Kind::Widget) && ![crate::live::KEY, crate::free::KEY, crate::preview::KEY, crate::media::KEY].contains(&card.ai.as_str())).collect();
        let at = |id: u64| cards.iter().position(|card| card.id == id);
        let one = |card: &&Card| One {
            kind: match card.kind {
                Kind::Point => "checkpoint",
                Kind::Widget => "widget",
                _ => "chat",
            }
            .into(),
            ai: card.ai.clone(),
            name: clean(&card.name),
            task: if card.kind == Kind::Point { clean(&card.text) } else { String::new() },
            place: (card.x, card.y, card.w, card.h),
        };
        Shared {
            velora: 1,
            from,
            name: clean(canvas.title()),
            links: canvas.links.iter().filter_map(|(a, b)| Some((at(*a)?, at(*b)?))).collect(),
            flows: canvas.flows.iter().filter_map(|flow| Some((at(flow.from)?, at(flow.to)?, clean(&flow.words), flow.rounds))).collect(),
            joints: canvas.joints.iter().map(|(x, y, ids)| (*x, *y, ids.iter().filter_map(|id| at(*id)).collect())).collect(),
            cards: cards.iter().map(one).collect(),
            talk: Vec::new(),
        }
    }

    /// Only what you and the AI said: no files, no commands and no pictures.
    pub fn chat(card: &Card, from: String) -> Shared {
        let talk = card.parts.iter().filter_map(|part| match part {
            Part::You { text, .. } => Some((true, clean(text))),
            Part::Said(said) => Some((false, clean(said))),
            _ => None,
        });
        let one = One { kind: "chat".into(), ai: card.ai.clone(), name: clean(&card.name), place: (0.0, 0.0, 460.0, 580.0), ..Default::default() };
        Shared { velora: 1, from, name: one.name.clone(), cards: vec![one], talk: talk.collect(), ..Default::default() }
    }

    /// Reads a file of somebody else.
    pub fn read(words: &str) -> Result<Shared, String> {
        let mut new: Shared = serde_json::from_str(words).map_err(|_| "This isn't a file that Velora shared.")?;
        if new.velora != 1 {
            return Err("This file is from a newer Velora, or it isn't one that Velora shared.".into());
        }
        let line = |words: &str, most| tame(&first_line(words, most), most);
        new.cards.retain(|card| ["chat", "checkpoint", "widget"].contains(&card.kind.as_str()));
        if new.cards.is_empty() || new.cards.len() > MOST_CARDS || new.talk.len() > MOST_TALK {
            return Err("There is nothing in this file, or far too much.".into());
        }
        (new.from, new.name) = (line(&new.from, 24), line(&new.name, 60));
        for card in &mut new.cards {
            (card.ai, card.name, card.task) = (line(&card.ai, 40), line(&card.name, 60), tame(&card.task, 4000));
            let (x, y, w, h) = card.place;
            let safe = |value: f32, low: f32, high: f32| if value.is_finite() { value.clamp(low, high) } else { low.max(0.0) };
            card.place = (safe(x, -50_000.0, 50_000.0), safe(y, -50_000.0, 50_000.0), safe(w, 60.0, 1600.0), safe(h, 24.0, 1600.0));
        }
        let many = new.cards.len();
        new.links.retain(|(a, b)| a != b && *a < many && *b < many);
        new.links.truncate(400);
        new.flows.retain(|(a, b, ..)| a != b && *a < many && *b < many);
        new.flows.truncate(400);
        new.flows.iter_mut().for_each(|(_, _, words, rounds)| (*words, *rounds) = (tame(words, 1000), (*rounds).clamp(1, 20)));
        new.joints.retain(|(x, y, ids)| x.is_finite() && y.is_finite() && ids.iter().all(|id| *id < many));
        new.joints.truncate(100);
        new.talk.iter_mut().for_each(|(_, words)| *words = tame(words, 200_000));
        Ok(new)
    }

    fn what(&self) -> String {
        if !self.talk.is_empty() {
            return format!("A chat with {} messages", self.talk.len());
        }
        let count = |kind: &str, name: &str| match self.cards.iter().filter(|card| card.kind == kind).count() {
            0 => None,
            1 => Some(format!("1 {name}")),
            many => Some(format!("{many} {name}s")),
        };
        let all: Vec<String> = [count("chat", "empty chat"), count("checkpoint", "checkpoint"), count("widget", "widget")].into_iter().flatten().collect();
        format!("A canvas with {}", all.join(", "))
    }
}

/// A username: small letters, digits and _, like sunny_7.
pub fn user_name(words: &str) -> String {
    words.trim().trim_start_matches('@').to_lowercase().chars().map(|sign| if sign == ' ' || sign == '-' { '_' } else { sign }).filter(|sign| sign.is_ascii_alphanumeric() || *sign == '_').take(20).collect()
}

impl Velora {
    /// "@sunny". Until you pick one it is made from your display name.
    pub fn username(&self) -> String {
        let name = if self.saved.username.is_empty() { user_name(&self.saved.you) } else { self.saved.username.clone() };
        if name.is_empty() { "@velora_user".into() } else { format!("@{name}") }
    }

    pub fn share_canvas(&mut self, id: u64) {
        let from = self.username();
        let Some(canvas) = self.saved.canvases.iter().find(|canvas| canvas.id == id) else { return };
        // A canvas that is one chat is shared as this chat.
        let one = canvas.cards.first().filter(|card| canvas.solo && card.kind == Kind::Chat);
        self.share = Some(Open::Out(one.map_or_else(|| Shared::canvas(canvas, from.clone()), |card| Shared::chat(card, from.clone()))));
    }

    pub fn share_chat(&mut self, id: u64) {
        let from = self.username();
        if let Some(card) = self.card(id) {
            self.share = Some(Open::Out(Shared::chat(card, from)));
        }
    }

    pub fn pick_shared(&self) {
        self.dialog(&self.ctx.clone(), || rfd::FileDialog::new().add_filter("Shared by Velora", &["velora"]).pick_file().map(|file| News::Shared(read_file(&file))));
    }

    pub fn open_shared(&mut self, new: &Shared) {
        let (id, folder) = (self.number(), home());
        let ids: Vec<u64> = new.cards.iter().map(|_| self.number()).collect();
        let talk = !new.talk.is_empty();
        let mut canvas = Canvas { id, name: new.name.clone(), zoom: 1.0, solo: talk && ids.len() == 1, used: chrono::Utc::now().timestamp(), ..Default::default() };
        for (one, id) in new.cards.iter().zip(&ids) {
            let kind = match one.kind.as_str() {
                "checkpoint" => Kind::Point,
                "widget" if crate::widget::WIDGETS.iter().any(|widget| widget.0 == one.ai) => Kind::Widget,
                "widget" => continue,
                _ => Kind::Chat,
            };
            // An AI that this Velora doesn't know becomes Claude.
            let ai = if kind == Kind::Chat && !self.ais.iter().any(|ai| ai.key == one.ai) { "claude".into() } else { one.ai.clone() };
            let (x, y, w, h) = one.place;
            let name = canvas.free_name(if one.name.is_empty() { "Chat" } else { &one.name });
            canvas.cards.push(Card { id: *id, kind, name, ai, x, y, w, h, text: if ["gif", "weather", "github"].contains(&one.ai.as_str()) { String::new() } else { one.task.clone() }, folder: folder.clone(), ..Default::default() });
        }
        if let Some(card) = canvas.cards.first_mut().filter(|_| talk) {
            card.parts = new.talk.iter().map(|(you, words)| if *you { Part::You { text: words.clone(), images: Vec::new(), at: 0 } } else { Part::Said(words.clone()) }).collect();
            card.parts.push(Part::Note(format!("Shared by {}. The AI here hasn't read this chat: tell it what it needs to know.", new.from)));
        }
        let here = |at: &usize| canvas.cards.iter().any(|card| card.id == ids[*at]);
        let links = new.links.iter().filter(|(a, b)| here(a) && here(b)).map(|(a, b)| (ids[*a], ids[*b])).collect();
        let flows = new.flows.iter().filter(|(a, b, ..)| here(a) && here(b)).map(|(a, b, words, rounds)| Flow { from: ids[*a], to: ids[*b], words: words.clone(), rounds: *rounds, ..Default::default() }).collect();
        let joints = new.joints.iter().map(|(x, y, all)| (*x, *y, all.iter().filter(|at| here(at)).map(|at| ids[*at]).collect::<Vec<_>>())).filter(|(.., all)| !all.is_empty()).collect();
        (canvas.links, canvas.flows, canvas.joints) = (links, flows, joints);
        self.saved.canvases.push(canvas);
        self.open_tab(id);
        self.see_all = !talk;
        self.save();
    }

    /// The window for sharing, for a file you got, and your profile.
    pub fn share_window(&mut self, ctx: &egui::Context, view: Rect) {
        let dropped = ctx.input(|input| input.raw.dropped_files.iter().map(|file| file.path().to_path_buf()).find(|file| file.extension().is_some_and(|end| end == "velora")));
        if let Some(file) = dropped {
            self.share = Some(Open::In(read_file(&file)));
        }
        let Some(open) = self.share.take() else { return };
        let look = now();
        let (mut close, mut done) = (ctx.input(|input| input.key_pressed(egui::Key::Escape)), false);
        let wide = 500.0_f32.min(view.width() - 40.0);
        egui::Area::new(Id::unique("share")).order(egui::Order::Foreground).fixed_pos(egui::pos2(view.center().x - wide / 2.0, view.top() + 60.0)).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).inner_margin(20.0).corner_radius(16.0).show(ui, |ui| {
                ui.set_width(wide - 40.0);
                ui.spacing_mut().item_spacing = vec2(8.0, 7.0);
                let head = match &open {
                    Open::Out(new) if new.talk.is_empty() => "Share this canvas",
                    Open::Out(_) => "Share this chat",
                    Open::In(_) => "Somebody shared this with you",
                    Open::Me => "Your profile",
                };
                ui.horizontal(|ui| {
                    ui.label(RichText::new(head).font(bold(16.0)).color(look.text));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| close |= icon_button(ui, Icon::Close, 24.0, "Close").clicked());
                });
                let say = |ui: &mut Ui, words: &str| _ = ui.add(egui::Label::new(RichText::new(words).font(text(13.0)).color(look.dim)).wrap());
                match &open {
                    Open::Me => self.profile(ui),
                    Open::In(Err(why)) => say(ui, why),
                    Open::Out(new) => {
                        say(ui, if new.talk.is_empty() { "Velora saves a file that you can send to anybody, for example on Discord. In it are the names, the wires and the tasks below. Your messages, notes and folders are not in it." } else { "Velora saves a file that you can send to anybody, for example on Discord. All of this is in it. Look through it first: no passwords or keys?" });
                        inside(ui, new);
                        ui.horizontal(|ui| {
                            say(ui, &format!("{}, from {}", new.what(), new.from));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| done = look::button(ui, "Save the file", true, 1.0).clicked());
                        });
                    }
                    Open::In(Ok(new)) => {
                        say(ui, &format!("{}. The file says it is from {}. Nothing starts by itself.", new.what(), new.from));
                        inside(ui, new);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            done = look::button(ui, "Open it", true, 1.0).clicked();
                            close |= look::button(ui, "No", false, 1.0).clicked();
                        });
                    }
                }
            });
        });
        match open {
            Open::Out(new) if done => {
                let name = new.name.replace(|sign: char| !sign.is_alphanumeric() && sign != ' ', "");
                let words = serde_json::to_string_pretty(&new).unwrap_or_default();
                self.dialog(ctx, move || {
                    if let Some(file) = rfd::FileDialog::new().set_file_name(format!("{}.velora", if name.trim().is_empty() { "Shared" } else { name.trim() })).add_filter("Shared by Velora", &["velora"]).save_file() {
                        let _ = std::fs::write(file, words);
                    }
                    None
                });
            }
            Open::In(Ok(new)) if done => self.open_shared(&new),
            open if !close => self.share = Some(open),
            _ => {}
        }
    }

    /// Who you are in Velora, and what you did. It stands only on this computer.
    fn profile(&mut self, ui: &mut Ui) {
        let look = now();
        let count = |of: &dyn Fn(&Part) -> bool| self.saved.canvases.iter().flat_map(|canvas| &canvas.cards).flat_map(|card| &card.parts).filter(|part| of(part)).count();
        let (asked, answers) = (count(&|part| matches!(part, Part::You { .. })), count(&|part| matches!(part, Part::Done { .. })));
        let days: std::collections::BTreeSet<i64> = self.saved.canvases.iter().flat_map(|canvas| &canvas.cards).flat_map(|card| &card.parts).filter_map(|part| if let Part::You { at, .. } = part { (*at > 1).then_some(at / 86_400) } else { None }).collect();
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let (rect, face) = ui.allocate_exact_size(vec2(66.0, 66.0), Sense::click());
            face.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Profile picture"));
            let warm = look::warm(ui, &face);
            self.draw_face(ui, rect.center(), 62.0);
            if warm > 0.0 {
                ui.painter().circle_filled(rect.center(), 31.0, egui::Color32::from_black_alpha((130.0 * warm) as u8));
                look::icon(ui.painter(), rect.center(), 18.0, Icon::Pencil, egui::Color32::WHITE.gamma_multiply(warm));
            }
            if face.on_hover_text("Profile picture").clicked() {
                self.pick_face();
            }
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.add_space(9.0);
                ui.label(RichText::new(&self.saved.you).font(title(22.0)).color(look.text));
                ui.label(RichText::new(self.username()).font(text(14.0)).color(look.dim));
            });
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let wide = (ui.available_width() - 16.0) / 3.0;
            for (number, what) in [(asked, "messages"), (answers, "answers"), (days.len(), "days with Velora")] {
                let (rect, _) = ui.allocate_exact_size(vec2(wide, 66.0), Sense::hover());
                ui.painter().rect(rect, 12.0, look::mix(look.raised, look.text, 0.05), Stroke::NONE, egui::StrokeKind::Inside);
                ui.painter().text(rect.center() - vec2(0.0, 9.0), Align2::CENTER_CENTER, number.to_string(), title(23.0), look.text);
                ui.painter().text(rect.center() + vec2(0.0, 18.0), Align2::CENTER_CENTER, what, text(11.5), look.dim);
            }
        });
        ui.add_space(4.0);
        ui.label(RichText::new("Your username").font(text(12.0)).color(look.dim));
        ui.horizontal(|ui| {
            ui.label(RichText::new("@").font(text(15.0)).color(look.dim));
            let mut name = self.username().trim_start_matches('@').to_string();
            if ui.add(egui::TextEdit::singleline(&mut name).id(Id::unique("username")).font(text(13.5)).desired_width(220.0).margin(egui::Margin::symmetric(9, 6))).changed() {
                self.saved.username = user_name(&name);
            }
        });
        ui.add(egui::Label::new(RichText::new("It stands on what you share. Your profile is only on this computer.").font(text(12.0)).color(look.dim)).wrap());
    }
}

/// All that is in a shared file, to look through.
fn inside(ui: &mut Ui, new: &Shared) {
    let look = now();
    egui::Frame::new().fill(look.back).corner_radius(10.0).inner_margin(12.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        egui::ScrollArea::vertical().max_height(300.0).auto_shrink([false, true]).show(ui, |ui| {
            let line = |ui: &mut Ui, head: &str, words: &str, color: Color32| {
                ui.label(RichText::new(head).font(bold(12.5)).color(color));
                if !words.is_empty() {
                    ui.add(egui::Label::new(RichText::new(words).font(text(13.0)).color(look.dim)).wrap());
                }
                ui.add_space(3.0);
            };
            for (you, words) in &new.talk {
                line(ui, if *you { &new.from } else { &new.name }, words, if *you { look.text } else { look.text });
            }
            if new.talk.is_empty() {
                for card in &new.cards {
                    let kind = if card.kind == "chat" { card.ai.as_str() } else { card.kind.as_str() };
                    line(ui, &format!("{} ({kind})", card.name), &card.task, look.text);
                }
                for (from, to, words, _) in new.flows.iter().filter(|(.., words, _)| !words.is_empty()) {
                    line(ui, &format!("{} to {}", new.cards[*from].name, new.cards[*to].name), words, look.text);
                }
            }
        });
    });
}

pub fn read_file(file: &std::path::Path) -> Result<Shared, String> {
    let file = PathBuf::from(file);
    if std::fs::metadata(&file).map_or(0, |data| data.len()) > LARGEST {
        return Err("This file is too big.".into());
    }
    Shared::read(&std::fs::read_to_string(file).map_err(|_| "This file can't be read.")?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str) -> Velora {
        let path = crate::space::data_dir().join(name);
        let _ = std::fs::remove_file(&path);
        let mut app = Velora::new(&egui::Context::default(), path);
        (app.saved.you, app.saved.wall_done) = ("Sunny Day".into(), true);
        app
    }

    #[test]
    fn a_canvas_goes_to_a_friend_without_what_was_said() {
        let mut app = app("share-test.json");
        let ids = [0.0, 700.0].map(|x| app.add(Kind::Chat, "claude", egui::pos2(x, 0.0)));
        let point = app.add(Kind::Point, "", egui::pos2(300.0, 900.0));
        let note = app.add(Kind::Note, "", egui::pos2(0.0, 1900.0));
        app.card(point).unwrap().text = "Test it".into();
        app.card(note).unwrap().text = "my secret note".into();
        app.card(ids[0]).unwrap().parts.push(Part::You { text: "my secret question".into(), images: Vec::new(), at: 1 });
        app.canvas().links.push((ids[0], ids[1]));
        app.canvas().flows.push(Flow { from: ids[0], to: point, on: true, ..Default::default() });
        let id = app.canvas().id;
        app.share_canvas(id);
        let Some(Open::Out(new)) = app.share.take() else { panic!() };
        let words = serde_json::to_string(&new).unwrap();
        assert!(!words.contains("secret") && words.contains("Test it") && words.contains("@sunny_day"), "{words}");
        let new = Shared::read(&words).unwrap();
        app.open_shared(&new);
        let canvas = app.canvas();
        assert!(canvas.id != id && canvas.cards.len() == 3 && canvas.links.len() == 1 && canvas.flows.len() == 1);
        assert!(!canvas.flows[0].on && canvas.cards.iter().all(|card| card.live.since.is_none()), "nothing starts");
        assert!(canvas.cards.iter().any(|card| card.kind == Kind::Point && card.text == "Test it"));
    }

    #[test]
    fn a_chat_is_shared_without_your_name() {
        let mut app = app("share-chat-test.json");
        let id = app.add(Kind::Chat, "claude", egui::pos2(0.0, 0.0));
        let name = home().file_name().unwrap().to_string_lossy().to_string();
        let card = app.card(id).unwrap();
        card.parts.push(Part::You { text: format!("Look at C:\\Users\\{name}\\game and /home/{}/x", name.to_uppercase()), images: vec!["a.png".into()], at: 1 });
        card.parts.push(Part::Tool { id: "1".into(), title: "Read".into(), detail: "secret.txt".into(), output: "secret".into(), step: Default::default() });
        card.parts.push(Part::Said("It is fine.".into()));
        app.share_chat(id);
        let Some(Open::Out(new)) = app.share.take() else { panic!() };
        assert_eq!(new.talk, [(true, "Look at C:\\Users\\you\\game and /home/you/x".to_string()), (false, "It is fine.".into())]);
        app.open_shared(&Shared::read(&serde_json::to_string(&new).unwrap()).unwrap());
        assert!(app.canvas().solo && app.canvas().cards[0].session.is_none() && app.canvas().cards[0].parts.len() == 3);
    }

    #[test]
    fn a_bad_file_does_no_harm() {
        assert!(Shared::read("{}").is_err() && Shared::read("hello").is_err());
        let bad = r#"{"velora": 1, "from": "@x\nyou", "cards": [{"kind": "chat", "ai": "../../x", "name": "A", "place": [1e30, 0, -5, 9e9]}, {"kind": "command", "name": "format"}], "links": [[0, 7], [0, 0]], "flows": [[0, 9, "", 99]], "talk": [[false, "![x](\\\\evil\\share\\a.png)"]]}"#;
        let new = Shared::read(bad).unwrap();
        assert!(new.cards.len() == 1 && new.links.is_empty() && new.flows.is_empty() && !new.from.contains('\n'));
        assert!(new.cards[0].place.0 <= 50_000.0 && new.cards[0].place.2 == 60.0 && !new.talk[0].1.contains("!["));
        assert_eq!(user_name(" @Sunny Day-7!ß "), "sunny_day_7");
    }
}
