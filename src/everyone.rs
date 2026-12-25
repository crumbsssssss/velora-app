//! One message to many AIs at once. Their answers come side by side, each in its own chat.

use std::collections::HashSet;

use eframe::egui::{self, Align, Id, Layout, Rect, RichText, Sense, Stroke, Ui, Vec2, pos2, vec2};

use crate::app::Velora;
use crate::look::{self, Icon, bold, icon_button, now, text};
use crate::space::Kind;

/// The window to write it in.
#[derive(Default)]
pub struct Everyone {
    pub words: String,
    pub off: HashSet<u64>,    // chats on this canvas that should not get it
    pub new: HashSet<String>, // AIs that get a new chat for it
    pub best: bool,           // then you compare the answers
}

impl Velora {
    pub fn open_everyone(&mut self) {
        let mut open = Everyone::default();
        // Nobody here yet: then all AIs on this computer are ticked.
        if !self.canvas().cards.iter().any(|card| card.kind == Kind::Chat) {
            open.new = self.here.iter().cloned().collect();
        }
        self.everyone = Some(open);
    }

    pub fn everyone_window(&mut self, ctx: &egui::Context, view: Rect) {
        let Some(mut open) = self.everyone.take() else { return };
        let look = now();
        let chats: Vec<_> = self.canvas().cards.iter().filter(|card| card.kind == Kind::Chat).map(|card| (card.id, card.name.clone(), card.busy())).collect();
        let chats: Vec<_> = chats.into_iter().map(|(id, name, busy)| (id, name, busy, self.canvas().card(id).map(|card| card.ai.clone()).unwrap_or_default())).collect();
        let color = |key: &str| self.others.iter().find(|(other, ..)| other == key).map_or(look.dim, |(.., color)| *color);
        let (mut send, mut close) = (false, false);
        let wide = 460.0_f32.min(view.width() - 40.0);
        egui::Area::new(Id::unique("everyone")).order(egui::Order::Foreground).fixed_pos(pos2(view.center().x - wide / 2.0, view.top() + 70.0)).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).inner_margin(16.0).corner_radius(14.0).show(ui, |ui| {
                ui.set_width(wide - 32.0);
                ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Send to everyone").font(bold(15.0)).color(look.text));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| close = icon_button(ui, Icon::Close, 24.0, "Close").clicked());
                });
                egui::ScrollArea::vertical().max_height(230.0).show(ui, |ui| {
                    for (id, name, busy, ai) in &chats {
                        let mut on = !open.off.contains(id);
                        if tick(ui, name, if *busy { "waits in line" } else { "" }, color(ai), &mut on) {
                            if on { open.off.remove(id) } else { open.off.insert(*id) };
                        }
                    }
                    for (key, name, color) in &self.others {
                        let mut on = open.new.contains(key);
                        if tick(ui, &format!("New {name} chat"), "new", *color, &mut on) {
                            if on { open.new.insert(key.clone()) } else { open.new.remove(key) };
                        }
                    }
                });
                let field = ui.add(egui::TextEdit::multiline(&mut open.words).id(Id::unique("everyone words")).font(text(14.0)).desired_rows(3).desired_width(f32::INFINITY).margin(egui::Margin::same(10)).hint_text("Write one message for all of them").return_key(egui::KeyboardShortcut::new(egui::Modifiers::SHIFT, egui::Key::Enter)));
                if ui.memory(|memory| memory.focused().is_none()) {
                    field.request_focus();
                }
                let many = chats.iter().filter(|(id, ..)| !open.off.contains(id)).count() + open.new.len();
                if many > 1 {
                    tick(ui, "Compare the answers and pick the best", "", look.text, &mut open.best);
                }
                let ready = many > 0 && !open.words.trim().is_empty();
                ui.horizontal(|ui| {
                    let words = match many {
                        0 => "Tick at least one".into(),
                        1 => "1 AI will answer and use its plan".into(),
                        many => format!("{many} AIs will answer, and each uses its plan"),
                    };
                    ui.label(RichText::new(words).font(text(12.5)).color(look.dim));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| send = ui.add_enabled_ui(ready, |ui| look::button(ui, "Send", ready, 1.0).clicked()).inner);
                });
                send |= ready && field.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter) && !input.modifiers.shift);
            });
        });
        if send {
            return self.send_everyone(open, ctx);
        }
        if !close && !ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.everyone = Some(open);
        }
    }

    pub fn send_everyone(&mut self, open: Everyone, ctx: &egui::Context) {
        let mut to: Vec<u64> = self.canvas().cards.iter().filter(|card| card.kind == Kind::Chat && !open.off.contains(&card.id)).map(|card| card.id).collect();
        // New chats stand next to each other, right of what is there.
        let mut at = self.canvas().bounds().map_or(pos2(0.0, 0.0), |all| pos2(all.right() + 290.0, all.top() + 290.0));
        let new: Vec<String> = self.others.iter().map(|(key, ..)| key.clone()).filter(|key| open.new.contains(key)).collect();
        let before = to.len();
        for key in &new {
            to.push(self.add(Kind::Chat, key, at));
            at.x += 520.0;
        }
        let at_new = to[before..].to_vec();
        if open.best && to.len() > 1 {
            let chats = to.iter().filter_map(|id| Some((*id, self.card(*id)?.parts.len(), at_new.contains(id)))).collect();
            self.saved.best = Some(crate::best::Best { canvas: self.canvas().id, words: open.words.trim().into(), chats, open: false, clear: false });
        }
        for id in &to {
            self.you_say(*id, open.words.trim().to_string(), Vec::new(), ctx);
        }
        self.see_all = true;
    }
}

pub fn tick(ui: &mut Ui, name: &str, right: &str, color: egui::Color32, on: &mut bool) -> bool {
    let look = now();
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, *on, name));
    let warm = look::warm(ui, &response);
    if warm > 0.0 {
        ui.painter().rect_filled(rect, 7.0, look::mix(look.raised, look.text, 0.05).gamma_multiply(warm));
    }
    let y = rect.center().y;
    let box_ = Rect::from_center_size(pos2(rect.left() + 15.0, y), Vec2::splat(16.0));
    ui.painter().rect(box_, 4.0, if *on { look.main } else { look.card }, Stroke::new(1.0, if *on { look.main } else { look.faint }), egui::StrokeKind::Inside);
    if *on {
        look::icon(ui.painter(), box_.center(), 11.0, Icon::Check, look.back);
    }
    ui.painter().circle_filled(pos2(rect.left() + 36.0, y), 4.0, color);
    ui.painter().text(pos2(rect.left() + 48.0, y), egui::Align2::LEFT_CENTER, name, text(13.5), if *on { look.text } else { look.dim });
    ui.painter().text(pos2(rect.right() - 10.0, y), egui::Align2::RIGHT_CENTER, right, text(12.0), look.faint);
    if response.clicked() {
        *on = !*on;
    }
    response.clicked()
}

#[test]
fn one_message_goes_to_the_ticked_ones() {
    let path = crate::space::data_dir().join("everyone-test.json");
    let _ = std::fs::remove_file(&path);
    let ctx = egui::Context::default();
    let mut app = Velora::new(&ctx, path);
    let ids = [0.0, 600.0, 1200.0].map(|x| app.add(Kind::Chat, "claude", pos2(x, 0.0)));
    // (They look busy, so the message waits in line and no real program starts.)
    ids.iter().for_each(|id| app.card(*id).unwrap().live.since = Some(std::time::Instant::now()));
    app.send_everyone(Everyone { words: " Hi all ".into(), off: [ids[1]].into(), new: HashSet::new(), best: true }, &ctx);
    let waits = ids.map(|id| app.card(id).unwrap().live.queue.iter().map(|(words, _)| words.clone()).collect::<Vec<_>>());
    assert_eq!(waits, [vec!["Hi all".to_string()], vec![], vec!["Hi all".to_string()]]);
    assert_eq!(app.saved.best.unwrap().chats, [(ids[0], 0, false), (ids[2], 0, false)]);
}
