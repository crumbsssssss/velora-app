//! Flows: an arrow from one chat to the next. When the first one has answered, its answer goes on by itself.
//! Checkpoints are boxes between the chats: they wait for all answers that come in, add what you typed, and send it on.
//! Nothing moves before you press Start, and a flow never says yes to anything: every chat still asks you.

use std::collections::{HashMap, HashSet};

use eframe::egui::{self, Color32, CursorIcon, Id, Pos2, Rect, RichText, Sense, Shape, Stroke, Ui, Vec2, pos2, vec2};
use serde::{Deserialize, Serialize};

use crate::app::Velora;
use crate::look::{self, Icon, icon_button, mix, now, text};
use crate::card::Act;
use crate::space::{Canvas, Card, Kind, Part};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Flow {
    pub from: u64,
    pub to: u64,
    pub words: String, // goes in front of the answer: "Check this code"
    pub rounds: u32,   // after so many answers it stops by itself
    #[serde(skip)]
    pub on: bool, // never saved: after a restart every flow is off
    #[serde(skip)]
    pub round: u32,
}

impl Default for Flow {
    fn default() -> Self {
        Flow { from: 0, to: 0, words: String::new(), rounds: 3, on: false, round: 0 }
    }
}

/// What came to a checkpoint: the answers that wait there, and who has given one since the start.
#[derive(Default)]
pub struct Inbox {
    pub new: Vec<(u64, String, String)>,
    gave: HashSet<u64>,
    out: HashSet<u64>, // the chats that still have to answer what the checkpoint sent
}

pub type Inboxes = HashMap<u64, Inbox>;

/// What you did with an arrow.
pub enum Did {
    Start,
    Stop,
    Change(String, u32),
    Remove,
}

impl Canvas {
    pub fn add_flow(&mut self, from: u64, to: u64) {
        if from != to && !self.flows.iter().any(|flow| (flow.from, flow.to) == (from, to)) {
            self.flows.push(Flow { from, to, ..Default::default() });
        }
    }

    /// All chats that hang together through arrows: they are one flow.
    pub fn flow_cards(&self, id: u64) -> Vec<u64> {
        let mut all = vec![id];
        let mut at = 0;
        while at < all.len() {
            for flow in &self.flows {
                let other = if flow.from == all[at] { flow.to } else if flow.to == all[at] { flow.from } else { continue };
                if !all.contains(&other) {
                    all.push(other);
                }
            }
            at += 1;
        }
        all
    }

    pub fn is_point(&self, id: u64) -> bool {
        self.card(id).is_some_and(|card| card.kind == Kind::Point)
    }

    /// A wire you put on a card. At a checkpoint it is always an arrow.
    pub fn wire(&mut self, from: u64, to: u64) {
        if (self.is_thing(from) || self.is_thing(to)) && !self.fits(from, to) {
            return;
        }
        if self.is_point(from) || self.is_point(to) { self.add_flow(from, to) } else { self.connect(from, to) }
    }

    /// Everything that comes after this one, along the arrows.
    fn behind(&self, id: u64) -> Vec<u64> {
        let mut all = Vec::new();
        let mut look = vec![id];
        while let Some(at) = look.pop() {
            for flow in self.flows.iter().filter(|flow| flow.from == at) {
                if !all.contains(&flow.to) {
                    all.push(flow.to);
                    look.push(flow.to);
                }
            }
        }
        all
    }

    /// Where a flow begins when you press Start here.
    fn starts(&self, id: u64) -> Vec<u64> {
        let (mut all, mut seen, mut look) = (Vec::new(), HashSet::new(), vec![id]);
        while let Some(at) = look.pop() {
            if !seen.insert(at) {
                continue;
            }
            if !self.is_point(at) {
                all.push(at);
                // The other chats that go to the same checkpoint start too.
                look.extend(self.flows.iter().filter(|flow| at == id && flow.from == at && self.is_point(flow.to)).map(|flow| flow.to));
                continue;
            }
            // (One that comes after the checkpoint gets its turn later.)
            let behind = self.behind(at);
            let before: Vec<u64> = self.flows.iter().filter(|flow| flow.to == at && !behind.contains(&flow.from)).map(|flow| flow.from).collect();
            if before.is_empty() { all.push(at) } else { look.extend(before) }
        }
        all
    }

    fn set_flow(&mut self, id: u64, on: bool) {
        let cards = self.flow_cards(id);
        for flow in self.flows.iter_mut().filter(|flow| cards.contains(&flow.from)) {
            (flow.on, flow.round) = (on, 0);
        }
    }
}

impl Velora {
    fn flow_canvas(&mut self, id: u64) -> Option<&mut Canvas> {
        self.saved.canvases.iter_mut().find(|canvas| canvas.card(id).is_some())
    }

    pub fn start_flow(&mut self, from: u64) {
        let Some(canvas) = self.flow_canvas(from) else { return };
        canvas.set_flow(from, true);
        let (cards, starts) = (canvas.flow_cards(from), canvas.starts(from));
        // What an AI wrote to a checkpoint before Start still counts.
        self.inboxes.iter_mut().filter(|(id, _)| cards.contains(id)).for_each(|(_, inbox)| (inbox.gave, inbox.out) = Default::default());
        // There is an answer already: it goes on now. Otherwise the flow waits for the first one.
        for id in starts {
            match self.card(id) {
                Some(card) if card.kind == Kind::Point => self.point_on(id, Vec::new()),
                Some(card) if !card.busy() => self.pass_on(id),
                _ => {}
            }
        }
    }

    pub fn stop_flow(&mut self, id: u64, why: &str) {
        let Some(canvas) = self.flow_canvas(id) else { return };
        let cards = canvas.flow_cards(id);
        if !canvas.flows.iter().any(|flow| flow.on && cards.contains(&flow.from)) {
            return;
        }
        canvas.set_flow(id, false);
        if let Some(card) = canvas.card_mut(id).filter(|card| !why.is_empty() && card.kind == Kind::Chat) {
            card.parts.push(Part::Note(why.into()));
        }
        self.flow_mail.retain(|(to, ..)| !cards.contains(to));
        cards.iter().for_each(|card| _ = self.inboxes.remove(card));
    }

    /// You wrote something yourself while the flow was resting: it counts from the start again.
    pub fn flow_again(&mut self, id: u64) {
        let waits = !self.flow_mail.is_empty() || self.inboxes.values().any(|inbox| !inbox.new.is_empty());
        let Some(canvas) = self.flow_canvas(id) else { return };
        let cards = canvas.flow_cards(id);
        if !waits && !canvas.cards.iter().any(|card| cards.contains(&card.id) && card.busy()) {
            canvas.flows.iter_mut().filter(|flow| cards.contains(&flow.from)).for_each(|flow| flow.round = 0);
        }
    }

    /// This chat has answered: its answer goes along its arrows.
    pub fn pass_on(&mut self, id: u64) {
        let Some(canvas) = self.flow_canvas(id) else { return };
        let Some(card) = canvas.card(id) else { return };
        let said = card.parts.iter().rev().take_while(|part| !matches!(part, Part::You { .. } | Part::Letter { .. })).find_map(|part| if let Part::Said(said) = part { Some(said.clone()) } else { None });
        let (Some(said), from) = (said, card.name.clone()) else { return };
        self.point_result(id, &from, &said);
        let Some(canvas) = self.flow_canvas(id) else { return };
        if canvas.flows.iter().any(|flow| flow.from == id && flow.on && flow.round >= flow.rounds) {
            return self.stop_flow(id, "The flow stopped: that was the last round. Press Start on the arrow to go on.");
        }
        self.send_on(id, &from, &said);
    }

    fn send_on(&mut self, id: u64, from: &str, said: &str) {
        let Some(canvas) = self.flow_canvas(id) else { return };
        let mut mail = Vec::new();
        for flow in canvas.flows.iter_mut().filter(|flow| flow.from == id && flow.on) {
            flow.round += 1;
            let words = flow.words.trim();
            mail.push((flow.to, from.to_string(), if words.is_empty() { said.to_string() } else { format!("{words}\n\n{said}") }));
        }
        for (to, from, words) in mail {
            if self.card(to).is_some_and(|card| card.kind == Kind::Point) {
                let inbox = self.inboxes.entry(to).or_default();
                inbox.gave.insert(id);
                // (It may have written to the checkpoint itself before.)
                match inbox.new.iter_mut().find(|(other, ..)| *other == id) {
                    Some((.., old)) => *old += &format!("\n\n{words}"),
                    None => inbox.new.push((id, from, words)),
                }
            } else {
                self.flow_mail.push((to, from, words));
            }
        }
    }

    /// A chat that got something from a checkpoint has answered: the checkpoint keeps the answer for you.
    fn point_result(&mut self, chat: u64, from: &str, said: &str) {
        let points: Vec<u64> = self.inboxes.iter_mut().filter_map(|(point, inbox)| inbox.out.remove(&chat).then_some(*point)).collect();
        for point in points {
            if let Some(card) = self.card(point) {
                card.parts.push(Part::Letter { from: from.into(), to: String::new(), text: said.into() });
            }
            if self.inboxes.get(&point).is_some_and(|inbox| inbox.out.is_empty()) {
                self.point_done(point);
            }
        }
    }

    /// Says inside Velora that a checkpoint is done. Never as a message of the computer.
    fn point_done(&mut self, id: u64) {
        let Some(card) = self.card(id) else { return };
        card.live.point_fresh = true;
        let many = card.parts.iter().filter(|part| matches!(part, Part::Letter { to, .. } if to.is_empty())).count();
        let words = match many {
            0 => "Everything has arrived".into(),
            1 => "1 new answer".into(),
            many => format!("{many} new answers"),
        };
        let name = card.name.clone();
        self.tell(id, &words);
        self.notice = Some((id, name, words, std::time::Instant::now()));
    }

    /// The small note in the corner. It goes away by itself.
    pub fn notice_note(&mut self, ctx: &egui::Context) {
        const STAYS: f32 = 10.0;
        let Some((id, name, words, since)) = self.notice.clone() else { return };
        let (look, age) = (now(), since.elapsed().as_secs_f32());
        if age > STAYS || self.card(id).is_none() {
            self.notice = None;
            return;
        }
        ctx.request_repaint_after_secs(if age > 0.3 { (STAYS - age + 0.05).max(0.05) } else { 1.0 / 60.0 });
        let (mut show, mut close) = (false, false);
        egui::Area::new(Id::unique("notice")).order(egui::Order::Foreground).anchor(egui::Align2::RIGHT_BOTTOM, vec2(-64.0, -18.0)).show(ctx, |ui| {
            ui.set_opacity((age / 0.2).clamp(0.05, 1.0));
            egui::Frame::new().fill(look.raised).stroke(Stroke::new(1.0, mix(look.line, look.text, 0.5))).corner_radius(12.0).inner_margin(12.0).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let name: String = name.chars().take(28).collect();
                        ui.label(RichText::new(format!("{name} is done")).font(look::bold(13.5)).color(look.text));
                        ui.label(RichText::new(words).font(text(12.5)).color(look.dim));
                    });
                    ui.add_space(14.0);
                    show = look::button(ui, "Show", true, 1.0).clicked();
                    close = icon_button(ui, Icon::Close, 22.0, "Close the note").clicked();
                });
            });
        });
        if show {
            self.show_point(id);
        }
        if show || close {
            self.notice = None;
        }
    }

    pub fn show_point(&mut self, id: u64) {
        let Some(canvas) = self.flow_canvas(id).map(|canvas| canvas.id) else { return };
        self.open_tab(canvas);
        self.go_to(id);
        self.card(id).into_iter().for_each(|card| card.live.point_show = true);
    }

    /// A checkpoint has everything: what you typed there and the answers go on to all that come next.
    fn point_on(&mut self, id: u64, answers: Vec<(u64, String, String)>) {
        let Some(canvas) = self.flow_canvas(id) else { return };
        let Some(card) = canvas.card(id) else { return };
        let (name, task) = (card.name.clone(), card.text.trim().to_string());
        if canvas.flows.iter().any(|flow| flow.from == id && flow.on && flow.round >= flow.rounds) || (answers.is_empty() && task.is_empty()) {
            return self.stop_flow(id, "");
        }
        let next: HashSet<u64> = canvas.flows.iter().filter(|flow| flow.from == id && flow.on && !canvas.is_point(flow.to)).map(|flow| flow.to).collect();
        let ends = !canvas.flows.iter().any(|flow| flow.from == id && flow.on);
        if let Some(card) = canvas.card_mut(id) {
            // Only the last round is kept.
            card.parts = answers.iter().map(|(_, from, said)| Part::Letter { from: from.clone(), to: name.clone(), text: said.clone() }).collect();
        }
        self.inboxes.entry(id).or_default().out = next;
        if ends {
            self.point_done(id);
        }
        let many = answers.len() > 1;
        let answers = answers.into_iter().map(|(_, from, said)| if many { format!("**{from}:**\n{said}") } else { said });
        let words = (!task.is_empty()).then_some(task).into_iter().chain(answers).collect::<Vec<_>>().join("\n\n");
        self.send_on(id, &name, &words);
    }

    /// Checkpoints that have all their answers go on.
    fn points(&mut self) {
        // A chat that stopped with a problem gives no answer: then the checkpoint is done without it.
        let open: Vec<(u64, Vec<u64>)> = self.inboxes.iter().filter(|(_, inbox)| !inbox.out.is_empty()).map(|(id, inbox)| (*id, inbox.out.iter().copied().collect())).collect();
        for (id, out) in open {
            if !out.iter().any(|chat| self.flow_mail.iter().any(|(to, ..)| to == chat) || self.card(*chat).is_some_and(|card| card.busy() || !card.live.queue.is_empty())) {
                self.inboxes.entry(id).or_default().out.clear();
                self.point_done(id);
            }
        }
        let ids: Vec<u64> = self.inboxes.iter().filter(|(id, inbox)| !inbox.new.is_empty() && self.saved.canvases.iter().any(|canvas| canvas.flows.iter().any(|flow| flow.on && (flow.from == **id || flow.to == **id)))).map(|(id, _)| *id).collect();
        for id in ids {
            if self.waits_for(id).is_empty() && let Some(inbox) = self.inboxes.get_mut(&id) {
                let new = std::mem::take(&mut inbox.new);
                self.point_on(id, new);
            }
        }
    }

    /// The names of the chats this checkpoint still waits for.
    fn waits_for(&mut self, id: u64) -> Vec<String> {
        let Some(canvas) = self.saved.canvases.iter().find(|canvas| canvas.card(id).is_some()) else { return Vec::new() };
        let behind = canvas.behind(id);
        let gave = |other: u64| self.inboxes.get(&id).is_some_and(|inbox| inbox.gave.contains(&other));
        let before = canvas.flows.iter().filter(|flow| flow.to == id && flow.on).filter_map(|flow| canvas.card(flow.from));
        before.filter(|card| card.busy() || card.live.waits || self.flow_mail.iter().any(|(to, ..)| *to == card.id) || !(gave(card.id) || behind.contains(&card.id))).map(|card| card.name.clone()).collect()
    }

    /// What the checkpoints on this canvas say below their text.
    pub fn point_words(&mut self) {
        let points: Vec<u64> = self.canvas().cards.iter().filter(|card| card.kind == Kind::Point).map(|card| card.id).collect();
        for id in points {
            let waits = self.waits_for(id);
            let mail = self.inboxes.get(&id).is_some_and(|inbox| !inbox.new.is_empty());
            let canvas = self.canvas();
            let wires = canvas.flows.iter().filter(|flow| flow.from == id || flow.to == id).count();
            let on = canvas.flows.iter().any(|flow| flow.on && (flow.from == id || flow.to == id));
            let next = canvas.flows.iter().filter(|flow| flow.from == id && !canvas.is_point(flow.to)).count();
            let words = match (on, wires, next) {
                (_, 0, _) => "Pull a wire to a chat".into(),
                (false, ..) if mail => "An answer waits here. Press Start".into(),
                (true, ..) if !waits.is_empty() => format!("Waits for {}", waits.join(", ")),
                (true, ..) => "Running".into(),
                (_, _, 0) => "No AI comes next yet".into(),
                (_, _, 1) => "1 AI answers next".into(),
                (.., next) => format!("{next} AIs answer next"),
            };
            let round = canvas.flows.iter().filter(|flow| flow.from == id || flow.to == id).map(|flow| (flow.round, flow.rounds)).max().unwrap_or_default();
            if let Some(card) = canvas.card_mut(id) {
                card.live.point_round = format!("{} of {}", round.0, round.1);
                (card.live.point_on, card.live.point_words) = (on, words);
            }
        }
    }

    /// Gives waiting answers to the chats that have time.
    pub fn flow_post(&mut self, ctx: &egui::Context) {
        self.points();
        for (to, from, words) in std::mem::take(&mut self.flow_mail) {
            match self.card(to) {
                Some(card) if card.busy() || card.live.waits || !card.live.queue.is_empty() => self.flow_mail.push((to, from, words)),
                Some(card) => {
                    let name = card.name.clone();
                    card.parts.push(Part::Letter { from: from.clone(), to: name, text: words.clone() });
                    card.live.new_message = true;
                    self.begin(to, format!("This comes to you from \"{from}\". Do your part with it.\n\n{words}"), Vec::new(), false, ctx);
                }
                None => {}
            }
        }
    }

    pub fn flow_did(&mut self, from: u64, to: u64, did: Did) {
        match did {
            Did::Start => self.start_flow(from),
            Did::Stop => self.stop_flow(from, ""),
            Did::Change(words, rounds) => {
                let flow = self.canvas().flows.iter_mut().find(|flow| (flow.from, flow.to) == (from, to));
                flow.into_iter().for_each(|flow| (flow.words, flow.rounds) = (words.clone(), rounds));
            }
            Did::Remove => {
                self.stop_flow(from, "");
                self.canvas().flows.retain(|flow| (flow.from, flow.to) != (from, to));
            }
        }
    }

    /// You dropped a wire on a chat: what should it be?
    pub fn choose_wire(&mut self, ctx: &egui::Context) {
        let Some((from, to, place)) = self.choose else { return };
        let mut done = false;
        let area = egui::Area::new(Id::unique("choose wire")).order(egui::Order::Foreground).fixed_pos(place).constrain(true).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(270.0);
                ui.spacing_mut().item_spacing.y = 2.0;
                if look::menu_row(ui, look::Sign::Icon(Icon::Link), "Talk to each other", "", false).on_hover_text("They write to each other whenever it helps").clicked() {
                    self.canvas().connect(from, to);
                    done = true;
                }
                if look::menu_row(ui, look::Sign::Icon(Icon::Forward), "Send each answer on", "Flow", false).on_hover_text("When the first one has answered, its answer goes to the next one").clicked() {
                    self.canvas().add_flow(from, to);
                    done = true;
                }
            });
        });
        let away = ctx.input(|input| input.key_pressed(egui::Key::Escape) || (input.pointer.any_pressed() && !area.response.rect.expand(4.0).contains(input.pointer.interact_pos().unwrap_or_default())));
        if done || away {
            self.choose = None;
        }
    }
}

/// A checkpoint: Start or Stop, its name, and a pencil for the name and what has to be done.
pub fn pill(ui: &mut Ui, card: &mut Card, rect: Rect, picked: bool, k: f32) -> Option<Act> {
    let look = now();
    let mut act = None;
    let on = card.live.point_on;
    let name: String = card.name.chars().take(28).collect();
    let words = if on { format!("{name} · {}", card.live.point_round) } else { name };
    let galley = ui.painter().layout_no_wrap(words, look::bold(13.5 * k), look.text);
    // It is as wide as its name.
    card.w = galley.size().x / k + 72.0;
    let rect = Rect::from_min_size(rect.min, vec2(card.w * k, rect.height()));
    let high = if card.tint > 0 { look::TINTS[(card.tint - 1) % look::TINTS.len()] } else { look.text };
    let line = if on || picked { high } else { mix(look.line, high, if card.tint > 0 { 0.75 } else { 0.45 }) };
    ui.painter().rect(rect, rect.height() / 2.0, look.raised, Stroke::new(1.4 * k, line), egui::StrokeKind::Inside);
    let spot = |x: f32| Rect::from_center_size(pos2(x, rect.center().y), Vec2::splat(rect.height() * 0.8));
    let play = ui.interact(spot(rect.left() + 19.0 * k), Id::unique(("point play", card.id)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    play.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, if on { "Stop the checkpoint" } else { "Start the checkpoint" }));
    let (middle, big) = (play.rect.center(), k * (1.0 + 0.18 * look::warm(ui, &play) - 0.15 * look::pressed(ui, &play)));
    if on {
        ui.painter().rect_filled(Rect::from_center_size(middle, Vec2::splat(10.0 * big)), 2.0 * k, look::RED);
    } else {
        ui.painter().add(Shape::convex_polygon(vec![middle + vec2(-4.0, -6.0) * big, middle + vec2(6.0, 0.0) * big, middle + vec2(-4.0, 6.0) * big], if play.hovered() { look.text } else { look.text }, Stroke::NONE));
    }
    if play.on_hover_text(format!("{}. {}", if on { "Stop" } else { "Start" }, card.live.point_words)).clicked() {
        act = Some(Act::Flow(!on));
    }
    ui.painter().galley(pos2(rect.left() + 34.0 * k, rect.center().y - galley.size().y / 2.0), galley, look.text);
    let more = ui.interact(spot(rect.right() - 20.0 * k), Id::unique(("point more", card.id)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    more.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Change this checkpoint"));
    let warm = look::warm(ui, &more);
    look::lively(ui.painter(), more.rect.center(), 13.0 * k, Icon::Pencil, mix(look.dim, look.text, warm), warm, look::pressed(ui, &more));
    // A new one opens by itself, so you can type right away.
    let (window, new) = (Id::unique(("point window", card.id)), std::mem::take(&mut card.live.point_new));
    if new || std::mem::take(&mut card.live.point_show) {
        egui::Popup::open_id(ui.ctx(), window);
    }
    if card.live.point_fresh {
        ui.painter().circle(rect.right_top() + vec2(-6.0, 4.0) * k, 5.0 * k, look::BLUE, Stroke::new(1.5 * k, look.back));
    }
    egui::Popup::menu(&more).id(window).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        card.live.point_fresh = false;
        ui.set_width(if card.parts.is_empty() { 270.0 } else { 380.0 });
        ui.spacing_mut().item_spacing.y = 7.0;
        ui.label(RichText::new("Name").font(text(12.5)).color(look.dim));
        ui.add(egui::TextEdit::singleline(&mut card.name).font(text(13.0)).desired_width(f32::INFINITY).hint_text("Checkpoint"));
        ui.label(RichText::new("What has to be done?").font(text(12.5)).color(look.dim));
        let task = egui::ScrollArea::vertical().id_salt("task").max_height(110.0).show(ui, |ui| ui.add(egui::TextEdit::multiline(&mut card.text).font(text(13.0)).desired_rows(4).desired_width(f32::INFINITY).hint_text("Pick the better idea and build it"))).inner;
        if new {
            task.request_focus();
        }
        ui.label(RichText::new(&card.live.point_words).font(text(12.0)).color(look.faint));
        // What came in and what came out, each under the name of its chat.
        egui::ScrollArea::vertical().id_salt("results").max_height(260.0).show(ui, |ui| {
            for (title, out) in [("Results", true), ("What came in", false)] {
                let some = card.parts.iter().filter_map(|part| if let Part::Letter { from, to, text } = part { (to.is_empty() == out).then_some((from, text)) } else { None }).collect::<Vec<_>>();
                if some.is_empty() {
                    continue;
                }
                ui.label(RichText::new(title).font(text(12.5)).color(look.dim));
                for (from, said) in some {
                    egui::Frame::new().fill(look.card).corner_radius(8.0).inner_margin(9.0).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 3.0;
                        ui.label(RichText::new(from).font(look::bold(12.5)).color(look.text));
                        ui.add(egui::Label::new(RichText::new(said.trim()).font(text(13.0)).color(look.text)).wrap());
                    });
                }
            }
        });
        if look::menu_row(ui, look::Sign::Icon(Icon::Trash), "Remove this checkpoint", "", false).clicked() {
            act = Some(Act::Close);
            ui.close();
        }
    });
    act
}

/// Draws an arrow: dashes that move while it runs, a head, and in the middle Start or Stop.
pub fn arrow(ui: &Ui, flow: &Flow, points: &[Pos2], color: Color32, wide: f32, works: bool, chip: bool, k: f32) -> Option<Did> {
    let look = now();
    let mut did = None;
    // The dashes run faster on a long arrow, like the light on a wire.
    let long = points.windows(2).map(|pair| pair[0].distance(pair[1])).sum::<f32>() / k;
    let id = Id::unique(("flow dashes", flow.from, flow.to));
    let step = if works && ui.ctx().current_pass_index() == 0 { ui.input(|input| input.stable_dt.min(0.05)) * crate::app::speed(long).min(260.0) * 0.25 } else { 0.0 };
    let ran = (ui.data(|data| data.get_temp::<f32>(id)).unwrap_or(0.0) + step) % 12.0;
    ui.data_mut(|data| data.insert_temp(id, ran));
    let line = Stroke::new(1.6 * wide * k, if flow.on { color } else { mix(look.back, color, 0.55) });
    ui.painter().extend(Shape::dashed_line_with_offset(points, line, &[7.0 * k], &[5.0 * k], (12.0 - ran) * k));
    let (end, before) = (points[points.len() - 1], points[points.len() - 5]);
    let way = (end - before).normalized();
    let side = vec2(-way.y, way.x);
    ui.painter().add(Shape::convex_polygon(vec![end, end - way * 11.0 * k + side * 5.0 * k, end - way * 11.0 * k - side * 5.0 * k], line.color, Stroke::NONE));
    if works {
        ui.ctx().request_repaint_after_secs(1.0 / 30.0);
    }
    if !chip {
        return None; // at a checkpoint the button is in the box
    }
    // The chip.
    let words = match (flow.on, flow.words.trim()) {
        (true, _) => format!("{} of {}", flow.round, flow.rounds),
        (_, "") => "Start".into(),
        (_, words) => words.chars().take(18).collect(),
    };
    let galley = ui.painter().layout_no_wrap(words, text(11.5 * k), look.text);
    let chip = Rect::from_center_size(points[points.len() / 2], vec2(galley.size().x + 58.0 * k, 24.0 * k));
    ui.painter().rect(chip, 12.0 * k, look.raised, Stroke::new(k, if flow.on { color } else { look.line }), egui::StrokeKind::Inside);
    let play = Rect::from_min_size(chip.min, vec2(chip.width() - 24.0 * k, chip.height()));
    let hit = ui.interact(play, Id::unique(("flow play", flow.from, flow.to)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, if flow.on { "Stop the flow" } else { "Start the flow" }));
    let middle = pos2(chip.left() + 14.0 * k, chip.center().y);
    let sign = if hit.hovered() { look.text } else { look.text };
    if flow.on {
        ui.painter().rect_filled(Rect::from_center_size(middle, Vec2::splat(8.0 * k)), 1.5 * k, look::RED);
    } else {
        ui.painter().add(Shape::convex_polygon(vec![middle + vec2(-3.0, -5.0) * k, middle + vec2(5.0, 0.0) * k, middle + vec2(-3.0, 5.0) * k], sign, Stroke::NONE));
    }
    ui.painter().galley(pos2(chip.left() + 25.0 * k, chip.center().y - galley.size().y / 2.0), galley, look.text);
    let hint = if flow.on { "Stop: nothing is sent on any more. An answer that is running goes to its end" } else { "Start: the last answer goes on now, or the next one when there is none yet" };
    if hit.on_hover_text(hint).clicked() {
        did = Some(if flow.on { Did::Stop } else { Did::Start });
    }
    let gear = Rect::from_min_max(pos2(chip.right() - 24.0 * k, chip.top()), chip.max);
    let more = ui.interact(gear, Id::unique(("flow more", flow.from, flow.to)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    more.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Change this flow"));
    let warm = look::warm(ui, &more);
    look::lively(ui.painter(), gear.center() - vec2(3.0 * k, 0.0), 12.0 * k, Icon::Pencil, mix(look.dim, look.text, warm), warm, look::pressed(ui, &more));
    egui::Popup::menu(&more).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_width(250.0);
        ui.spacing_mut().item_spacing.y = 7.0;
        let (mut words, mut rounds) = (flow.words.clone(), flow.rounds);
        fields(ui, &mut words, &mut rounds);
        if (&words, rounds) != (&flow.words, flow.rounds) {
            did = Some(Did::Change(words, rounds));
        }
        if look::menu_row(ui, look::Sign::Icon(Icon::Trash), "Remove this arrow", "", false).clicked() {
            did = Some(Did::Remove);
            ui.close();
        }
    });
    did
}

/// What you can set for an arrow: words for the next chat, and when it stops.
pub fn fields(ui: &mut Ui, words: &mut String, rounds: &mut u32) {
    let look = now();
    ui.label(RichText::new("What should the next one do with it?").font(text(12.5)).color(look.dim));
    ui.add(egui::TextEdit::singleline(words).font(text(13.0)).desired_width(f32::INFINITY).hint_text("Check this code"));
    ui.horizontal(|ui| {
        ui.label(RichText::new("Stop after").font(text(12.5)).color(look.dim));
        if icon_button(ui, Icon::Minus, 22.0, "Fewer rounds").clicked() {
            *rounds = rounds.saturating_sub(1).max(1);
        }
        ui.label(RichText::new(format!("{rounds}")).font(look::bold(13.0)).color(look.text));
        if icon_button(ui, Icon::Plus, 22.0, "More rounds").clicked() {
            *rounds = (*rounds + 1).min(20);
        }
        ui.label(RichText::new(if *rounds == 1 { "round" } else { "rounds" }).font(text(12.5)).color(look.dim));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str) -> (Velora, u64, u64) {
        let path = crate::space::data_dir().join(format!("{name}.json"));
        let _ = std::fs::remove_file(&path);
        let mut app = Velora::new(&egui::Context::default(), path);
        let ids = [0.0, 600.0].map(|x| app.add(Kind::Chat, "claude", pos2(x, 0.0)));
        // (A folder that isn't there, so no real program can start.)
        ids.iter().for_each(|id| app.card(*id).unwrap().folder = "/not/there".into());
        app.canvas().add_flow(ids[0], ids[1]);
        app.canvas().flows[0].words = "Check this".into();
        (app, ids[0], ids[1])
    }

    #[test]
    fn an_answer_goes_on_until_the_last_round() {
        let (mut app, a, b) = app("flow-test");
        let ctx = egui::Context::default();
        app.card(a).unwrap().parts.push(Part::Said("fn main() {}".into()));
        app.pass_on(a);
        assert!(app.flow_mail.is_empty(), "nothing goes on before Start");
        app.canvas().flows[0].rounds = 2;
        app.start_flow(a);
        app.flow_post(&ctx);
        let letter = app.card(b).unwrap().parts.iter().find_map(|part| if let Part::Letter { text, .. } = part { Some(text.clone()) } else { None });
        assert_eq!(letter.as_deref(), Some("Check this\n\nfn main() {}"));
        app.pass_on(a);
        assert_eq!((app.canvas().flows[0].round, app.flow_mail.len()), (2, 1));
        app.pass_on(a);
        assert!(!app.canvas().flows[0].on && app.flow_mail.is_empty(), "it stops by itself");
    }

    #[test]
    fn a_flow_is_off_after_a_restart_and_goes_with_its_chat() {
        let (mut app, a, b) = app("flow-off-test");
        app.start_flow(a);
        let text = serde_json::to_string(&app.canvas().flows).unwrap();
        let back: Vec<Flow> = serde_json::from_str(&text).unwrap();
        assert!(app.canvas().flows[0].on && !back[0].on && back[0].words == "Check this");
        app.stop_flow(b, "");
        assert!(!app.canvas().flows[0].on, "stop works from every chat of the flow");
        app.canvas().remove(b);
        assert!(app.canvas().flows.is_empty());
    }

    #[test]
    fn a_checkpoint_waits_for_all_and_sends_to_all() {
        let (mut app, a, b) = app("point-test");
        app.canvas().flows.clear();
        let point = app.add(Kind::Point, "", pos2(300.0, 600.0));
        let next = [0.0, 600.0].map(|x| app.add(Kind::Chat, "claude", pos2(x, 1200.0)));
        app.card(point).unwrap().text = "Pick the better idea".into();
        for (from, to) in [(a, point), (b, point), (point, next[0]), (point, next[1])] {
            app.canvas().wire(from, to);
        }
        app.card(a).unwrap().parts.push(Part::Said("Idea one".into()));
        app.start_flow(point);
        app.points();
        app.point_words();
        assert!(app.flow_mail.is_empty(), "it waits for the second one");
        let name = app.card(b).unwrap().name.clone();
        assert_eq!(app.card(point).unwrap().live.point_words, format!("Waits for {name}"));
        app.card(b).unwrap().parts.push(Part::Said("Idea two".into()));
        app.pass_on(b);
        app.points();
        assert!(app.notice.is_none(), "nobody has answered yet");
        assert_eq!(app.flow_mail.iter().map(|(to, ..)| *to).collect::<Vec<_>>(), next);
        let words = &app.flow_mail[0].2;
        assert!(words.starts_with("Pick the better idea") && words.contains("Idea one") && words.contains("Idea two"), "{words}");
        // The answers come back into the checkpoint, and then it says that it is done.
        app.flow_mail.clear();
        for id in next {
            assert!(app.notice.is_none());
            app.card(id).unwrap().parts.push(Part::Said("Built".into()));
            app.pass_on(id);
        }
        assert_eq!(app.notice.as_ref().map(|notice| (notice.0, notice.2.as_str())), Some((point, "2 new answers")));
        assert_eq!(app.card(point).unwrap().parts.len(), 4);
    }

    #[test]
    fn a_checkpoint_in_a_circle_stops_by_itself() {
        let (mut app, a, _) = app("point-circle-test");
        app.canvas().flows.clear();
        let point = app.add(Kind::Point, "", pos2(300.0, 600.0));
        app.card(point).unwrap().text = "Make it better".into();
        app.canvas().wire(point, a);
        app.canvas().wire(a, point);
        app.start_flow(point);
        let mut sent = 0;
        for _ in 0..10 {
            sent += std::mem::take(&mut app.flow_mail).len();
            app.card(a).unwrap().parts.push(Part::Said("Better".into()));
            app.pass_on(a);
            app.points();
        }
        assert_eq!(sent, 3, "three rounds, then it is over");
        assert!(app.canvas().flows.iter().all(|flow| !flow.on));
        // Two checkpoints in a circle don't run on forever either.
        let other = app.add(Kind::Point, "", pos2(900.0, 600.0));
        app.canvas().flows.clear();
        app.canvas().wire(point, other);
        app.canvas().wire(other, point);
        app.start_flow(point);
        (0..20).for_each(|_| app.points());
        assert!(app.canvas().flows.iter().all(|flow| !flow.on));
    }

    #[test]
    fn what_an_ai_writes_to_a_checkpoint_waits_for_start() {
        let (mut app, a, b) = app("point-letter-test");
        app.canvas().flows.clear();
        let point = app.add(Kind::Point, "", pos2(300.0, 600.0));
        app.canvas().wire(a, point);
        app.canvas().wire(point, b);
        app.inboxes.entry(point).or_default().new.push((a, "Codex".into(), "The file is ready".into()));
        app.points();
        app.point_words();
        assert!(app.flow_mail.is_empty() && app.notice.is_none(), "nothing goes on before Start");
        assert_eq!(app.card(point).unwrap().live.point_words, "An answer waits here. Press Start");
        app.card(a).unwrap().parts.push(Part::Said("Done".into()));
        app.start_flow(point);
        app.points();
        assert!(app.flow_mail.len() == 1 && app.flow_mail[0].2.contains("The file is ready") && app.flow_mail[0].2.contains("Done"));
    }
}
