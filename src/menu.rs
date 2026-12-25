//! A right click on the top of a chat: rename it, copy it, give it a colour, put it somewhere else, or close it.

use eframe::egui::{self, Id, Pos2, RichText, Ui, vec2};

use crate::app::Velora;
use crate::card::Act;
use crate::look::{Icon, Sign, menu_row, now, text};
use crate::space::{Canvas, Card, Kind};

/// Where a chat can go.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Goal {
    Canvas(u64),
    Folder(Option<u64>), // a place of its own there; None: next to the folders
}

/// The menu that is open.
#[derive(Clone, Copy)]
pub struct Menu {
    pub id: u64,
    pub at: Pos2,
    pub move_open: bool,
}

impl Velora {
    pub fn chat_menu(&mut self, ctx: &egui::Context) {
        let Some(mut menu) = self.menu else { return };
        let id = menu.id;
        let Some((canvas, solo)) = self.saved.canvases.iter().find(|canvas| canvas.card(id).is_some()).map(|canvas| (canvas.id, canvas.solo)) else {
            self.menu = None;
            return;
        };
        let (folders, canvases) = (self.saved.folders.clone(), self.saved.canvases.iter().filter(|other| !other.solo && other.id != canvas).map(|other| (other.id, other.name.clone())).collect::<Vec<_>>());
        let inside = self.saved.canvases.iter().find(|other| other.id == canvas).and_then(|canvas| canvas.folder);
        let team = !solo && self.team_of(id).len() > 1;
        let big = self.focus == Some(id);
        let key = self.card(id).map(|card| card.ai.clone()).unwrap_or_default();
        let own = self.ai(&key).map_or(now().text, |ai| ai.color);
        let (mut whole, mut paste) = (false, false);
        let (mut act, mut close, mut copy, mut goal, mut boxed, mut save_team) = (None, false, false, None, false, false);
        let area = egui::Area::new(Id::unique("chat menu")).order(egui::Order::Foreground).fixed_pos(menu.at + vec2(4.0, 4.0)).constrain(true).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(258.0);
                ui.spacing_mut().item_spacing.y = 3.0;
                let Some(card) = self.card(id) else { return };
                let title = |ui: &mut Ui, words: &str| {
                    ui.add_space(4.0);
                    ui.label(RichText::new(words).font(text(11.5)).color(now().faint));
                };
                let (chat, talked, busy) = (card.kind == Kind::Chat, card.kind == Kind::Chat && !card.parts.is_empty(), card.busy());
                let mut row = |ui: &mut Ui, sign: Icon, name: &str, what: Act| {
                    if menu_row(ui, Sign::Icon(sign), name, "", false).clicked() {
                        (act, close) = (Some(what), true);
                    }
                };
                row(ui, Icon::Pencil, "Rename", Act::Rename);
                if !solo {
                    row(ui, Icon::Grow, if big { "Back to the canvas" } else { "Open big" }, Act::Grow);
                }
                if talked && menu_row(ui, Sign::Icon(Icon::Copy), "Copy all messages", "", false).on_hover_text("As text, to paste it anywhere").clicked() {
                    ui.ctx().copy_text(card.as_text());
                    close = true;
                }
                if chat && !busy && menu_row(ui, Sign::Icon(Icon::Layers), "Make a copy", "", false).on_hover_text("A second chat that knows the same. This one stays as it is").clicked() {
                    (copy, close) = (true, true);
                }
                if matches!(card.kind, Kind::Note | Kind::Widget) && !busy && menu_row(ui, Sign::Icon(Icon::Copy), "Copy", "Ctrl+C", false).on_hover_text("Then paste it on any canvas with Ctrl+V").clicked() {
                    (whole, close) = (true, true);
                }
                if matches!(card.kind, Kind::Chat | Kind::Note) || ["list", "buttons", "gif"].contains(&card.ai.as_str()) {
                    if menu_row(ui, Sign::Icon(Icon::Down), "Paste", "Ctrl+V", false).clicked() {
                        (paste, close) = (true, true);
                    }
                }
                title(ui, "Colour");
                card.tint = crate::wires::tints(ui, own, "Its own colour", card.tint);
                ui.add_space(3.0);
                ui.separator();
                if menu_row(ui, Sign::Icon(if menu.move_open { Icon::Down } else { Icon::Right }), "Move to", "", false).clicked() {
                    menu.move_open = !menu.move_open;
                }
                if menu.move_open {
                    ui.indent("move to", |ui| egui::ScrollArea::vertical().id_salt("move to").max_height(190.0).min_scrolled_height(190.0).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let mut place = |ui: &mut Ui, sign: Icon, name: &str, hint: &str, to: Goal| {
                            if menu_row(ui, Sign::Icon(sign), name, "", false).on_hover_text(hint).clicked() {
                                (goal, close) = (Some(to), true);
                            }
                        };
                        for folder in folders.iter().filter(|folder| !solo || inside != Some(folder.id)) {
                            place(ui, Icon::Folder, &folder.name, "It gets a place of its own in this folder", Goal::Folder(Some(folder.id)));
                        }
                        if !solo || inside.is_some() {
                            place(ui, Icon::Chat, if solo { "Out of the folder" } else { "A tab of its own" }, "It leaves this place, with all its messages", Goal::Folder(None));
                        }
                        for (other, name) in &canvases {
                            place(ui, Icon::Tidy, name, "It goes to this canvas", Goal::Canvas(*other));
                        }
                    }));
                }
                if !solo && menu_row(ui, Sign::Icon(Icon::Square), "Put a box around it", "", false).on_hover_text("With the chats it is joined with").clicked() {
                    (boxed, close) = (true, true);
                }
                if team && menu_row(ui, Sign::Icon(Icon::Team), "Save as a team", "", false).on_hover_text("This chat and all that are joined with it, to start them again with one click").clicked() {
                    (save_team, close) = (true, true);
                }
                let mut row = |ui: &mut Ui, sign: Icon, name: &str, what: Act| {
                    if menu_row(ui, Sign::Icon(sign), name, "", false).clicked() {
                        (act, close) = (Some(what), true);
                    }
                };
                if talked {
                    row(ui, Icon::Send, "Share with others", Act::Share);
                    row(ui, Icon::Note, "Save as a file", Act::Export);
                }
                if chat && !solo {
                    row(ui, Icon::Link, "Cut all wires", Act::CutAll);
                }
                ui.separator();
                row(ui, Icon::Trash, "Delete", Act::Close);
            });
        });
        let away = ctx.input(|input| input.key_pressed(egui::Key::Escape) || (input.pointer.any_pressed() && !area.response.rect.expand(4.0).contains(input.pointer.interact_pos().unwrap_or_default())));
        self.menu = (!close && !away).then_some(menu);
        if whole {
            self.copy_card(id, ctx);
        }
        if paste {
            // The words come with the next picture, for this card.
            self.picked = Some(id);
            ctx.memory_mut(|memory| memory.stop_text_input());
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
        }
        if copy {
            self.copy_chat(id);
        }
        if let Some(goal) = goal {
            self.move_chat(id, goal);
        }
        if boxed {
            let ids = self.team_of(id);
            self.box_around(&ids);
        }
        if save_team {
            let ids = self.team_of(id);
            self.open_save_team(&ids);
        }
        match act {
            // A chat with a tab of its own goes as a whole.
            Some(Act::Close) if solo => self.deleting = Some(canvas),
            Some(act) => self.act(id, act, ctx),
            None => {}
        }
        if self.menu.is_none() {
            self.save();
        }
    }

    /// A second chat that knows the same. Without a conversation yet, a new one with the same settings.
    pub fn copy_chat(&mut self, id: u64) -> Option<u64> {
        let from = self.saved.canvases.iter().find(|canvas| canvas.card(id).is_some()).map(|canvas| (canvas.id, canvas.solo, canvas.folder))?;
        let card = self.card(id)?;
        let new = Card { kind: card.kind, name: card.name.clone(), ai: card.ai.clone(), x: card.x, y: card.y, w: card.w, h: card.h, parts: card.parts.clone(), model: card.model.clone(), effort: card.effort.clone(), folder: card.folder.clone(), more_folders: card.more_folders.clone(), session: card.session.clone(), copy: card.session.is_some(), tasks: card.tasks.clone(), tint: card.tint, thin: card.thin, size: card.size, text: card.text.clone(), ..Default::default() };
        let (models, commands) = (card.live.models.clone(), card.live.commands.clone());
        let number = self.number();
        let mut new = Card { id: number, ..new };
        (new.live.models, new.live.commands, new.live.born) = (models, commands, Some(std::time::Instant::now()));
        if from.1 {
            let id = self.number();
            new.name = format!("{} (copy)", new.name);
            self.saved.canvases.push(Canvas { id, name: new.name.clone(), solo: true, zoom: 1.0, folder: from.2, cards: vec![new], used: chrono::Utc::now().timestamp(), ..Default::default() });
            self.open_tab(id);
        } else {
            let canvas = self.saved.canvases.iter_mut().find(|canvas| canvas.id == from.0)?;
            let at = canvas.free_place(new.rect().min + vec2(new.w + 48.0, 0.0), new.w, new.h);
            (new.x, new.y, new.name) = (at.x, at.y, canvas.free_name(&new.name));
            canvas.cards.push(new);
            self.picked = Some(number);
        }
        self.save();
        Some(number)
    }

    /// Puts a chat somewhere else, with its messages and its agents. What runs in it goes on.
    pub fn move_chat(&mut self, id: u64, goal: Goal) {
        let Some(at) = self.saved.canvases.iter().position(|canvas| canvas.card(id).is_some()) else { return };
        let (from, solo) = (self.saved.canvases[at].id, self.saved.canvases[at].solo);
        match goal {
            Goal::Canvas(to) if to == from || !self.saved.canvases.iter().any(|canvas| canvas.id == to) => return,
            Goal::Folder(folder) if solo => {
                self.saved.move_to(from, folder);
                return self.save();
            }
            _ => {}
        }
        self.stop_flow(id, "");
        let canvas = &mut self.saved.canvases[at];
        let agents: Vec<u64> = canvas.cards.iter().filter(|card| card.kind == Kind::Agent && card.parent == id).map(|card| card.id).collect();
        let mut cards: Vec<Card> = std::iter::once(id).chain(agents).filter_map(|id| canvas.remove(id)).collect();
        if [self.focus, self.picked].contains(&Some(id)) {
            (self.focus, self.picked) = (None, None);
        }
        let open = self.canvas().id;
        match goal {
            Goal::Canvas(to) => {
                let Some(canvas) = self.saved.canvases.iter_mut().find(|canvas| canvas.id == to) else { return };
                let place = canvas.free_place(canvas.bounds().map_or(Pos2::ZERO, |all| all.right_top() + vec2(56.0, 0.0)), cards[0].w, cards[0].h);
                let by = place - cards[0].rect().min;
                cards[0].name = canvas.free_name(&cards[0].name);
                cards.iter_mut().for_each(|card| (card.x, card.y) = (card.x + by.x, card.y + by.y));
                canvas.cards.extend(cards);
            }
            Goal::Folder(folder) => {
                let number = self.number();
                self.saved.canvases.push(Canvas { id: number, name: cards[0].name.clone(), solo: true, zoom: 1.0, folder, cards, used: chrono::Utc::now().timestamp(), ..Default::default() });
            }
        }
        // A tab that only had this chat is empty now: you go along to the new place.
        if solo {
            self.saved.canvases.remove(at);
            self.saved.tabs.retain(|tab| *tab != from);
            let stay = if open == from { None } else { self.saved.canvases.iter().position(|canvas| canvas.id == open) };
            self.saved.open = stay.unwrap_or(0);
            if let (None, Goal::Canvas(to)) = (stay, goal) {
                self.open_tab(to);
                self.rest();
                self.go_to(id);
            }
        }
        self.save();
    }
}

#[test]
fn a_chat_moves_with_its_agents_and_is_copied() {
    let path = crate::space::data_dir().join("menu-test.json");
    let _ = std::fs::remove_file(&path);
    let ctx = egui::Context::default();
    let mut app = Velora::new(&ctx, path);
    let first = app.canvas().id;
    let one = app.add(Kind::Chat, "claude", Pos2::ZERO);
    let two = app.add(Kind::Chat, "codex", egui::pos2(900.0, 0.0));
    let agent = app.add(Kind::Agent, "claude", egui::pos2(0.0, 900.0));
    app.card(agent).unwrap().parent = one;
    app.canvas().connect(one, two);
    app.card(one).unwrap().parts.push(crate::space::Part::Said("Hello".into()));
    let copy = app.copy_chat(one).unwrap();
    assert_eq!(app.card(copy).unwrap().parts.len(), 1);
    let name = app.card(one).unwrap().name.clone();
    assert_ne!(app.card(copy).unwrap().name, name);
    app.move_chat(one, Goal::Folder(None));
    assert_eq!((app.canvas().id, app.canvas().cards.len(), app.canvas().links.len()), (first, 2, 0));
    let own = app.saved.canvases.last().unwrap();
    assert!(own.solo && own.cards.iter().map(|card| card.id).collect::<Vec<_>>() == [one, agent]);
    // And back, from its own tab.
    let own = own.id;
    app.open_tab(own);
    app.move_chat(one, Goal::Canvas(first));
    assert_eq!((app.canvas().id, app.canvas().cards.len(), app.picked), (first, 4, Some(one)));
    assert!(!app.saved.canvases.iter().any(|canvas| canvas.id == own) && !app.saved.tabs.contains(&own));
    let rects: Vec<_> = app.canvas().cards.iter().filter(|card| card.kind == Kind::Chat).map(|card| card.rect()).collect();
    assert!(rects.iter().enumerate().all(|(at, a)| rects[at + 1..].iter().all(|b| !a.intersects(*b))), "nothing lies on something else");
}
