//! Ready-made teams: a few chats with a part for each, already joined by arrows. You write one task, and it goes round.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use eframe::egui::{self, Align, Color32, Id, Layout, Rect, RichText, Sense, Stroke, Ui, Vec2, pos2, vec2};

use crate::app::Velora;
use crate::look::{self, Icon, Sign, bold, icon_button, mix, now, text};
use crate::share::Shared;
use crate::space::Kind;
use crate::usage::News;

/// One in the team: the name, what it does, and what it is told with your task. Without that it waits for the others.
type Member = (&'static str, &'static str, &'static str);

struct Plan {
    name: &'static str,
    about: &'static str,
    who: &'static [Member],
    point: Option<(&'static str, &'static str)>, // a checkpoint before the last one: its name, and what it adds
    wires: &'static [(usize, usize, &'static str)],
    places: &'static [(f32, f32)],
    answers: usize, // how many there are in one go
}

const PLANS: [Plan; 3] = [
    Plan {
        name: "Build something",
        about: "One builds, one checks, one tests. Then the builder fixes what they found.",
        who: &[
            ("Builder", "makes it and fixes it", "You are the builder in a team of three. Do the task below. Start your answer with the task in one line, and end it with a short list of what you made or changed: it goes to the checker."),
            ("Checker", "looks for mistakes", ""),
            ("Tester", "tries it out", ""),
        ],
        point: None,
        wires: &[
            (0, 1, "You are the checker in a team of three. Look for mistakes in the work below, in the same folder. Change nothing yourself. Start with the task in one line, then list what you found: it goes to the tester."),
            (1, 2, "You are the tester in a team of three. Try out what the builder made, in the same folder. Change nothing yourself. Below is what the checker found. End with one list of all that has to be fixed: it goes back to the builder."),
            (2, 0, "Fix what is really wrong in the list below. Then say in a few simple lines what is done."),
        ],
        places: &[(0.0, 0.0), (640.0, -375.0), (640.0, 375.0)],
        answers: 4,
    },
    Plan {
        name: "Find something out",
        about: "Two look at the same time, one for facts and one for doubts. A third writes one answer.",
        who: &[
            ("Researcher", "looks for facts", "You are a researcher in a team of three. Find out what is known about the question below. Say where each fact is from, and what you are not sure about."),
            ("Doubter", "looks for what speaks against it", "You are the doubter in a team of three. For the question below, look for other views, risks and what people often get wrong. Say where it is from, and what you are not sure about."),
            ("Writer", "makes one answer of it", ""),
        ],
        point: Some(("Both reports", "You are the writer in a team of three. Make one clear answer from the two reports below, in simple words. Say it when they don't agree.")),
        wires: &[],
        places: &[(0.0, -340.0), (0.0, 340.0), (1040.0, 0.0)],
        answers: 3,
    },
    Plan {
        name: "Think it through",
        about: "One has ideas, one looks for their weak spots, one makes a plan.",
        who: &[
            ("Idea finder", "has ideas", "You are the idea finder in a team of three. Give three good and different ideas for what stands below. Start with the task in one line. Your answer goes to the critic."),
            ("Critic", "looks for weak spots", ""),
            ("Planner", "makes the plan", ""),
        ],
        point: None,
        wires: &[
            (0, 1, "You are the critic in a team of three. Say what is good and what is weak about each idea below. Start with the task in one line, and keep the ideas in your answer: it goes to the planner."),
            (1, 2, "You are the planner in a team of three. Pick the best of what stands below and make a short plan with clear steps, in simple words."),
        ],
        places: &[(0.0, 0.0), (640.0, 0.0), (1280.0, 0.0)],
        answers: 3,
    },
];

/// A team you saved: its chats, checkpoints and wires, and what each chat is for.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Own {
    pub name: String,
    pub shared: Shared,
    pub parts: Vec<(String, bool)>, // for each card: what it is for, and whether it gets the task first
}

impl Own {
    fn chats(&self) -> impl Iterator<Item = (usize, &crate::share::One)> {
        self.shared.cards.iter().enumerate().filter(|(_, card)| card.kind == "chat")
    }
}

/// The window to save one.
pub struct SaveTeam(pub Own);

/// The window where you put a team together.
#[derive(Default)]
pub struct Team {
    pub plan: usize,
    pub words: String,
    pub ais: Vec<String>,
    pub folder: PathBuf,
}

impl Velora {
    pub fn open_team(&mut self) {
        // Different AIs when there are some: they see different mistakes.
        let here: Vec<String> = self.others.iter().map(|(key, ..)| key.clone()).collect();
        let ais = (0..3).map(|at| here.get(at % here.len().max(1)).cloned().unwrap_or_default()).collect();
        let folder = self.canvas().cards.iter().rev().find(|card| !card.folder.as_os_str().is_empty()).map_or_else(crate::ai::home, |card| card.folder.clone());
        self.team = Some(Team { ais, folder, ..Default::default() });
    }

    pub fn team_window(&mut self, ctx: &egui::Context, view: Rect) {
        let Some(mut open) = self.team.take() else { return };
        let look = now();
        let others = self.others.clone();
        let (mut start, mut close, mut pick, mut save) = (false, false, false, false);
        let mut forget = None;
        let many = self.canvas().cards.iter().filter(|card| card.kind == Kind::Chat).count();
        let wide = 500.0_f32.min(view.width() - 40.0);
        egui::Area::new(Id::unique("team")).order(egui::Order::Foreground).constrain_to(view).fixed_pos(pos2(view.center().x - wide / 2.0, view.top() + 54.0)).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).inner_margin(16.0).corner_radius(14.0).show(ui, |ui| {
                ui.set_width(wide - 32.0);
                ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Start a team").font(bold(15.0)).color(look.text));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        close = icon_button(ui, Icon::Close, 24.0, "Close").clicked();
                        save = many > 1 && look::button(ui, "Save this canvas as a team", false, 0.85).on_hover_text("The chats here with their wires, to start them again with one click").clicked();
                    });
                });
                let before = open.plan;
                egui::ScrollArea::vertical().id_salt("plans").max_height(270.0).show(ui, |ui| {
                    for (at, plan) in PLANS.iter().enumerate() {
                        if plan_row(ui, plan.name, plan.about, at == open.plan) {
                            open.plan = at;
                        }
                    }
                    for (at, own) in self.saved.teams.iter().enumerate() {
                        let at = at + PLANS.len();
                        let names: Vec<&str> = own.chats().map(|(_, card)| card.name.as_str()).collect();
                        ui.horizontal(|ui| {
                            let wide = ui.available_width() - 34.0;
                            if ui.allocate_ui(vec2(wide, 50.0), |ui| plan_row(ui, &own.name, &format!("Yours: {}", names.join(", ")), at == open.plan)).inner {
                                open.plan = at;
                            }
                            if icon_button(ui, Icon::Trash, 26.0, "Forget this team").clicked() {
                                forget = Some(at);
                            }
                        });
                    }
                });
                if before != open.plan {
                    open.ais = self.team_ais(open.plan);
                }
                ui.add_space(4.0);
                let own = self.saved.teams.get(open.plan.wrapping_sub(PLANS.len()));
                let who: Vec<(&str, &str)> = match own {
                    Some(own) => own.chats().map(|(at, card)| (card.name.as_str(), own.parts.get(at).map_or("", |part| part.0.as_str()))).collect(),
                    None => PLANS[open.plan].who.iter().map(|(name, does, _)| (*name, *does)).collect(),
                };
                egui::ScrollArea::vertical().id_salt("members").max_height(150.0).show(ui, |ui| for (at, (name, does)) in who.iter().enumerate() {
                    let (ai, color) = others.iter().find(|(key, ..)| *key == open.ais[at]).map_or(("Pick an AI", look.faint), |(_, name, color)| (name.as_str(), *color));
                    ui.horizontal(|ui| {
                        ui.add_space(6.0);
                        let (dot, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                        ui.painter().circle_filled(dot.center(), 4.0, color);
                        ui.label(RichText::new(*name).font(bold(13.5)).color(look.text));
                        ui.add(egui::Label::new(RichText::new(crate::ai::first_line(does, 44)).font(text(12.5)).color(look.dim)));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let button = look::button(ui, ai, false, 0.9).on_hover_text("Click to pick another AI");
                            egui::Popup::menu(&button).id(Id::unique(("team ai", at))).show(|ui| {
                                ui.set_width(170.0);
                                for (key, name, _) in &others {
                                    if look::menu_row(ui, look::ai_sign(key), name, "", *key == open.ais[at]).clicked() {
                                        open.ais[at] = key.clone();
                                        ui.close();
                                    }
                                }
                            });
                        });
                    });
                });
                ui.add_space(4.0);
                let field = ui.add(egui::TextEdit::multiline(&mut open.words).id(Id::unique("team words")).font(text(14.0)).desired_rows(3).desired_width(f32::INFINITY).margin(egui::Margin::same(10)).hint_text("What should the team do?").return_key(egui::KeyboardShortcut::new(egui::Modifiers::SHIFT, egui::Key::Enter)));
                if ui.memory(|memory| memory.focused().is_none()) {
                    field.request_focus();
                }
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Works in").font(text(12.5)).color(look.dim));
                    let folder = open.folder.file_name().filter(|_| open.folder != crate::ai::home()).map_or("your user folder".into(), |name| name.to_string_lossy().to_string());
                    pick = look::button(ui, &folder, false, 0.9).on_hover_text("Click to pick another folder").clicked();
                });
                let ready = !open.words.trim().is_empty() && !others.is_empty();
                ui.horizontal(|ui| {
                    let words = if others.is_empty() { "No AI is set up yet: see Settings, AIs".into() } else { if own.is_some() { format!("{} AIs, from the plans you have", who.len()) } else { format!("{} answers, from the plans you have", PLANS[open.plan].answers) } };
                    ui.label(RichText::new(words).font(text(12.5)).color(look.dim));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| start = ui.add_enabled_ui(ready, |ui| look::button(ui, "Start", ready, 1.0).clicked()).inner);
                });
                start |= ready && field.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter) && !input.modifiers.shift);
            });
        });
        if pick {
            let folder = open.folder.clone();
            self.dialog(ctx, move || rfd::FileDialog::new().set_directory(folder).set_title("The folder the team works in").pick_folder().map(News::Team));
        }
        if let Some(at) = forget {
            self.saved.teams.remove(at - PLANS.len());
            open.plan = 0;
            open.ais = self.team_ais(0);
            self.save();
        }
        if save {
            let ids: Vec<u64> = self.canvas().cards.iter().map(|card| card.id).collect();
            return self.open_save_team(&ids);
        }
        if start {
            let ids = self.make_team(&open);
            return self.start_team(&open, &ids, ctx);
        }
        if !close && !ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.team = Some(open);
        }
    }

    /// Puts the chats and their arrows on the canvas, right of what is there. Nothing runs yet.
    pub fn make_team(&mut self, team: &Team) -> Vec<u64> {
        if let Some(own) = self.saved.teams.get(team.plan.wrapping_sub(PLANS.len())).cloned() {
            return self.make_own(&own, team);
        }
        let plan = &PLANS[team.plan.min(PLANS.len() - 1)];
        let start = self.canvas().bounds().map_or(pos2(0.0, 0.0), |all| pos2(all.right() + 100.0, all.top() + if plan.places.iter().any(|place| place.1 < 0.0) { 375.0 } else { 0.0 }));
        let mut ids = Vec::new();
        for (at, (name, ..)) in plan.who.iter().enumerate() {
            let name = self.canvas().free_name(name);
            let id = self.add(Kind::Chat, &team.ais[at], start);
            if let Some(card) = self.card(id) {
                (card.x, card.y) = (start.x + plan.places[at].0, start.y + plan.places[at].1);
                (card.name, card.folder) = (name, team.folder.clone());
            }
            ids.push(id);
        }
        let mut wires: Vec<(u64, u64, &str)> = plan.wires.iter().map(|(from, to, words)| (ids[*from], ids[*to], *words)).collect();
        if let Some((name, words)) = plan.point {
            let point = self.add(Kind::Point, "", start);
            let name = self.canvas().free_name(name);
            if let Some(card) = self.card(point) {
                (card.x, card.y) = (start.x + 675.0, start.y + 273.0);
                (card.name, card.text, card.live.point_new) = (name, words.into(), false);
            }
            let last = ids.len() - 1;
            wires.extend(ids[..last].iter().map(|id| (*id, point, "")));
            wires.push((point, ids[last], ""));
        }
        let canvas = self.canvas();
        for (from, to, words) in wires {
            canvas.add_flow(from, to);
            if let Some(flow) = canvas.flows.iter_mut().find(|flow| (flow.from, flow.to) == (from, to)) {
                (flow.words, flow.rounds) = (words.into(), 1);
            }
        }
        (self.see_all, self.picked) = (true, Some(ids[0]));
        ids
    }

    fn team_ais(&self, plan: usize) -> Vec<String> {
        let here: Vec<String> = self.others.iter().map(|(key, ..)| key.clone()).collect();
        let usual = |at: usize| here.get(at % here.len().max(1)).cloned().unwrap_or_default();
        match self.saved.teams.get(plan.wrapping_sub(PLANS.len())) {
            Some(own) => own.chats().enumerate().map(|(at, (_, card))| if here.contains(&card.ai) { card.ai.clone() } else { usual(at) }).collect(),
            None => (0..3).map(usual).collect(),
        }
    }

    /// This chat and all that are joined with it, also over others and over checkpoints.
    pub fn team_of(&mut self, id: u64) -> Vec<u64> {
        let canvas = self.canvas();
        let mut all = vec![id];
        let mut at = 0;
        while at < all.len() {
            for other in canvas.neighbours(all[at]).into_iter().chain(canvas.flow_cards(all[at])) {
                if !all.contains(&other) {
                    all.push(other);
                }
            }
            at += 1;
        }
        all
    }

    pub fn open_save_team(&mut self, ids: &[u64]) {
        let canvas = self.canvas();
        let shared = Shared::some(canvas, String::new(), &|card| ids.contains(&card.id) && card.kind != Kind::Widget);
        // Those that no arrow leads to begin. In a circle it is the first one.
        let mut parts: Vec<(String, bool)> = shared.cards.iter().enumerate().map(|(at, card)| (String::new(), card.kind == "chat" && !shared.flows.iter().any(|flow| flow.1 == at))).collect();
        if !parts.iter().any(|part| part.1) && let Some(first) = shared.cards.iter().position(|card| card.kind == "chat") {
            parts[first].1 = true;
        }
        let name = if canvas.name.is_empty() { "My team".into() } else { canvas.name.clone() };
        (self.save_team, self.team) = (Some(SaveTeam(Own { name, shared, parts })), None);
    }

    pub fn save_team_window(&mut self, ctx: &egui::Context, view: Rect) {
        let Some(SaveTeam(mut own)) = self.save_team.take() else { return };
        let look = now();
        let (mut save, mut close) = (false, ctx.input(|input| input.key_pressed(egui::Key::Escape)));
        let wide = 500.0_f32.min(view.width() - 40.0);
        egui::Area::new(Id::unique("save team")).order(egui::Order::Foreground).constrain_to(view).fixed_pos(pos2(view.center().x - wide / 2.0, view.top() + 54.0)).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).inner_margin(16.0).corner_radius(14.0).show(ui, |ui| {
                ui.set_width(wide - 32.0);
                ui.spacing_mut().item_spacing = vec2(8.0, 7.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Save as a team").font(bold(15.0)).color(look.text));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| close |= icon_button(ui, Icon::Close, 24.0, "Close").clicked());
                });
                let field = |ui: &mut Ui, words: &mut String, id: Id, hint: &str| _ = ui.add(egui::TextEdit::singleline(words).id(id).font(text(13.5)).char_limit(400).desired_width(f32::INFINITY).margin(egui::Margin::symmetric(9, 6)).hint_text(hint));
                field(ui, &mut own.name, Id::unique("save team name"), "Name of the team");
                ui.add(egui::Label::new(RichText::new("Say what each one is for. Those with a tick get your task first. The wires and arrows are saved too, your messages are not.").font(text(12.5)).color(look.dim)).wrap());
                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    for (at, card) in own.shared.cards.iter().enumerate().filter(|(_, card)| card.kind == "chat") {
                        let color = self.ais.iter().find(|ai| ai.key == card.ai).map_or(look.faint, |ai| ai.color);
                        crate::everyone::tick(ui, &card.name, "gets the task first", color, &mut own.parts[at].1);
                        field(ui, &mut own.parts[at].0, Id::unique(("save team part", at)), "For example: looks for mistakes");
                    }
                });
                let ready = !own.name.trim().is_empty() && own.parts.iter().any(|part| part.1);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| save = ui.add_enabled_ui(ready, |ui| look::button(ui, "Save", ready, 1.0).clicked()).inner);
            });
        });
        if save {
            self.keep_team(own);
            self.open_team();
            if let Some(team) = &mut self.team {
                team.plan = PLANS.len() + self.saved.teams.len() - 1;
            }
            let ais = self.team_ais(PLANS.len() + self.saved.teams.len() - 1);
            self.team.iter_mut().for_each(|team| team.ais = ais.clone());
        } else if !close {
            self.save_team = Some(SaveTeam(own));
        }
    }

    /// Two teams with one name would be hard to tell apart: the new one takes the place of the old one.
    pub fn keep_team(&mut self, mut own: Own) {
        own.name = own.name.trim().to_string();
        self.saved.teams.retain(|other| other.name != own.name);
        self.saved.teams.push(own);
        self.save();
    }

    fn make_own(&mut self, own: &Own, team: &Team) -> Vec<u64> {
        let first = own.shared.cards.iter().map(|card| card.place).reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), 0.0, 0.0)).unwrap_or_default();
        let start = self.canvas().bounds().map_or(pos2(0.0, 0.0), |all| pos2(all.right() + 100.0, all.top()));
        let by = start - pos2(first.0, first.1);
        let (mut all, mut chats) = (Vec::new(), Vec::new());
        for card in &own.shared.cards {
            let chat = card.kind == "chat";
            let ai = team.ais.get(chats.len()).cloned().unwrap_or(card.ai.clone());
            let id = if chat { self.add(Kind::Chat, &ai, start) } else { self.add(Kind::Point, "", start) };
            // (Its own name is free again when there is no other with it.)
            if let Some(new) = self.card(id) {
                new.name.clear();
            }
            let name = self.canvas().free_name(&card.name);
            if let Some(new) = self.card(id) {
                (new.x, new.y, new.name) = (card.place.0 + by.x, card.place.1 + by.y, name);
                if chat {
                    (new.w, new.h, new.folder) = (card.place.2, card.place.3, team.folder.clone());
                } else {
                    (new.text, new.live.point_new) = (card.task.clone(), false);
                }
            }
            if chat {
                chats.push(id);
            }
            all.push(id);
        }
        let canvas = self.canvas();
        for (a, b) in &own.shared.links {
            canvas.connect(all[*a], all[*b]);
        }
        for (a, b, words, rounds) in &own.shared.flows {
            canvas.add_flow(all[*a], all[*b]);
            // What a chat is for goes along with the answer it gets.
            let part = own.parts.get(*b).filter(|part| words.is_empty() && !part.0.trim().is_empty()).map(|part| format!("Your part in this team: {}", part.0.trim()));
            if let Some(flow) = canvas.flows.iter_mut().find(|flow| (flow.from, flow.to) == (all[*a], all[*b])) {
                (flow.words, flow.rounds) = (part.unwrap_or(words.clone()), *rounds);
            }
        }
        for (x, y, ids) in &own.shared.joints {
            canvas.joints.push((x + by.x, y + by.y, ids.iter().map(|at| all[*at]).collect()));
        }
        (self.see_all, self.picked) = (true, chats.first().copied());
        chats
    }

    /// Starts the flow, and gives your task to those who begin.
    pub fn start_team(&mut self, team: &Team, ids: &[u64], ctx: &egui::Context) {
        if let Some(own) = self.saved.teams.get(team.plan.wrapping_sub(PLANS.len())).cloned() {
            let first: Vec<(u64, String)> = own.chats().zip(ids).filter_map(|((at, _), id)| own.parts.get(at).filter(|part| part.1).map(|part| (*id, part.0.trim().to_string()))).collect();
            for (id, _) in &first {
                if self.canvas().flows.iter().any(|flow| flow.from == *id && !flow.on) {
                    self.start_flow(*id);
                }
            }
            for (id, part) in first {
                let words = if part.is_empty() { team.words.trim().to_string() } else { format!("Your part in this team: {part}\n\n{}", team.words.trim()) };
                self.you_say(id, words, Vec::new(), ctx);
            }
            return;
        }
        self.start_flow(ids[0]);
        for (id, (.., begins)) in ids.iter().zip(PLANS[team.plan.min(PLANS.len() - 1)].who) {
            if !begins.is_empty() {
                self.you_say(*id, format!("{begins}\n\n{}", team.words.trim()), Vec::new(), ctx);
            }
        }
    }
}

fn plan_row(ui: &mut Ui, name: &str, about: &str, picked: bool) -> bool {
    let look = now();
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 50.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, picked, name));
    let hot = look::warm(ui, &response);
    let on = ui.ctx().animate_bool_with_time(response.id.with("on"), picked, 0.15);
    ui.painter().rect(rect, 10.0, mix(look.card, look.text, 0.03 + 0.03 * hot + 0.03 * on), Stroke::new(1.0 + 0.4 * on, mix(look.line, look.text, on)), egui::StrokeKind::Inside);
    ui.painter().text(rect.min + vec2(12.0, 8.0), egui::Align2::LEFT_TOP, name, bold(13.5), look.text);
    let about = ui.painter().layout_job(crate::card::cut_job(about, text(12.0), look.dim, rect.width() - 24.0));
    ui.painter().galley(rect.min + vec2(12.0, 28.0), about, Color32::WHITE);
    response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

#[test]
fn a_team_is_joined_and_the_task_goes_to_those_who_begin() {
    let path = crate::space::data_dir().join("team-test.json");
    let _ = std::fs::remove_file(&path);
    let ctx = egui::Context::default();
    let mut app = Velora::new(&ctx, path);
    let mut team = Team { words: " Make a game ".into(), ais: ["claude", "codex", "claude"].map(String::from).to_vec(), folder: "/projects/game".into(), plan: 0 };
    let mut waits = |app: &mut Velora, team: &Team| {
        let ids = app.make_team(team);
        // (They look busy, so the task waits in line and no real program starts.)
        ids.iter().for_each(|id| app.card(*id).unwrap().live.since = Some(std::time::Instant::now()));
        app.start_team(team, &ids, &ctx);
        (ids.iter().map(|id| app.card(*id).unwrap().live.queue.len()).collect::<Vec<_>>(), ids)
    };
    let (lines, ids) = waits(&mut app, &team);
    assert_eq!(lines, [1, 0, 0], "only the builder begins");
    let first = app.card(ids[0]).unwrap();
    assert!(first.live.queue[0].0.ends_with("Make a game") && first.folder == PathBuf::from("/projects/game"));
    assert_eq!(app.canvas().flows.iter().map(|flow| (flow.from, flow.to, flow.on, flow.rounds)).collect::<Vec<_>>(), [(ids[0], ids[1], true, 1), (ids[1], ids[2], true, 1), (ids[2], ids[0], true, 1)]);
    // Round once: the builder's second answer ends it.
    for id in ids.iter().chain(&ids[..1]) {
        app.card(*id).unwrap().parts.push(crate::space::Part::Said("Done".into()));
        app.pass_on(*id);
    }
    assert!(app.canvas().flows.iter().all(|flow| !flow.on), "it stops by itself");
    team.plan = 1;
    let (lines, ids) = waits(&mut app, &team);
    assert_eq!(lines, [1, 1, 0], "both researchers begin");
    assert_eq!(app.canvas().flows.iter().filter(|flow| flow.on).count(), 3);
    assert!(app.canvas().flow_cards(ids[0]).len() == 4, "with the checkpoint");
    team.plan = 2;
    assert_eq!(waits(&mut app, &team).0, [1, 0, 0]);
    // A team of your own: saved from the first one, with a part for each.
    app.others = ["claude", "codex"].map(|key| (key.to_string(), key.to_string(), Color32::WHITE)).to_vec();
    let first = app.canvas().cards[0].id;
    let ids = app.team_of(first);
    app.open_save_team(&ids);
    let SaveTeam(mut own) = app.save_team.take().unwrap();
    assert_eq!((own.shared.cards.len(), own.parts.iter().filter(|part| part.1).count()), (3, 1), "a circle begins with one");
    own.name = "Mine".into();
    own.parts[0].0 = "builds it".into();
    app.keep_team(own.clone());
    app.keep_team(own);
    assert_eq!(app.saved.teams.len(), 1);
    team.plan = PLANS.len();
    team.ais = app.team_ais(team.plan);
    let (lines, ids) = waits(&mut app, &team);
    assert_eq!((lines, app.canvas().flow_cards(ids[0]).len()), (vec![1, 0, 0], 3));
    let begins = app.card(ids[0]).unwrap().live.queue[0].0.clone();
    assert!(begins.contains("builds it") && begins.ends_with("Make a game"), "{begins}");
}
