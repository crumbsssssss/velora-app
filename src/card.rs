//! What is on a card. Every size is multiplied by `k`, the zoom, so letters stay sharp however far you zoom in.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

use eframe::egui::{self, Align, Color32, Layout, Rect, RichText, Sense, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, Vec2, pos2, vec2};

use crate::ai::{Ai, Approval, Step, first_line, short};
use crate::approve::{self, Mark};
use crate::look::{self, Block, GREEN, Icon, RED, bold, icon, icon_button, mix, mono, now, text, title};
use crate::rights::Rights;
use crate::space::{Card, Kind, Part};

/// The AI decides itself how long it thinks.
pub const AUTO: &str = "auto";

/// Something you did on a card. The app does it after everything is drawn.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Send,
    Stop,
    Close,
    Grow,
    Allow(String),
    AllowAll(String),
    Refuse(String),
    Answered,
    PickModel(String),
    PickEffort(String),
    Ultra(bool), // Claude's Ultracode on or off
    PickAi(String),
    PickRights(Rights),
    MoreAis, // the page with all AIs
    Media(PathBuf), // show it in the results card
    Preview(String), // see the page running
    PickFolder,
    Unqueue(usize),
    SendNow(usize), // don't let this waiting message wait: stop the answer and send it
    Undo(bool),
    NewChat,
    GoOn(String), // another AI takes this chat over
    Flow(bool), // start or stop at a checkpoint
    Plans,           // the page with all limits
    Again,           // ask your last question once more
    Edit(String),    // put this message back into the box
    Branch,          // go on in a second chat, this one stays as it is
    Share,           // a file for others
    Export,          // save the chat as a text file
    Menu(egui::Pos2), // of the chat, at this place of the screen
    Later(i64, bool), // send what is typed at this time; true: when the limit resets
    AgainLater(i64), // your last message once more, then
    LaterNow(usize),
    LaterOff(usize),
    CutAll,          // the wires to other chats
    ChangeTo(u64),   // this place shows another chat
    TakeOld(String), // or one you had with Claude Code
    Open(String),
    Rename,
    Renamed(String),
    Ask(String), // one of the questions to start with
}

/// Pictures that are already read, by their file.
#[derive(Default)]
pub struct Pictures(std::collections::HashMap<PathBuf, Option<egui::TextureHandle>>);

impl Pictures {
    pub fn get(&mut self, ctx: &egui::Context, path: &Path) -> Option<egui::TextureHandle> {
        self.0
            .entry(path.to_path_buf())
            .or_insert_with(|| {
                let small = std::fs::metadata(path).is_ok_and(|data| data.len() < 40 * 1024 * 1024);
                let picture = small.then(|| image::open(path).ok()).flatten()?.thumbnail(1600, 1600).to_rgba8();
                let size = [picture.width() as usize, picture.height() as usize];
                Some(ctx.load_texture(path.display().to_string(), egui::ColorImage::from_rgba_unmultiplied(size, &picture), Default::default()))
            })
            .clone()
    }
}

pub struct Shown<'a> {
    pub limits: &'a [(String, crate::usage::Usage)],
    pub you: &'a str, // your display name
    pub me: String,   // the name of the card
    pub ai: Option<&'a Ai>,
    pub others: &'a [(String, String, Color32)], // the AIs that are here: key, name and colour
    pub all: &'a [Ai], // and every one Velora knows
    pub chats: &'a [(u64, String, String)], // all chats in Velora, with the key of their AI
    pub old: &'a [crate::chats::Old],        // and those of Claude Code
    pub usage: Option<&'a crate::usage::Usage>, // how full the limits of this AI are
    pub pictures: &'a mut Pictures,
    pub k: f32,
    pub scrolls: bool, // false when another card lies on top, under the mouse
    pub alone: bool,   // shown big, not on the canvas
    pub solo: bool,    // it isn't on a canvas at all
    pub pane: bool,    // it shares the window with the chat it belongs to
    pub rename: &'a mut Option<Rename>,
}

/// A name you are changing: of a chat, a canvas or a folder.
pub struct Rename {
    pub id: u64,
    pub text: String,
    pub tab: bool,   // in the tab, not in the sidebar
    pub fresh: bool, // just started: everything is picked, so you can type over it
}

/// The box to type a new name in. Enter or a click next to it saves, Esc doesn't.
pub fn rename_box(ui: &mut Ui, rect: Rect, rename: &mut Option<Rename>, font: egui::FontId) -> Option<String> {
    let look = now();
    let now_changed = rename.as_mut()?;
    ui.painter().rect(rect, rect.height() * 0.25, look.raised, Stroke::new(1.0, look.text), StrokeKind::Inside);
    let id = egui::Id::unique(("rename", now_changed.id));
    let inner = rect.shrink2(vec2(rect.height() * 0.28, 0.0));
    let mut child = ui.new_child(UiBuilder::new().max_rect(inner).layout(Layout::left_to_right(Align::Center)));
    let mut output = TextEdit::singleline(&mut now_changed.text).id(id).font(font).frame(egui::Frame::NONE).margin(egui::Margin::ZERO).desired_width(inner.width()).hint_text("Name").show(&mut child);
    if std::mem::take(&mut now_changed.fresh) {
        output.response.request_focus();
        let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(now_changed.text.chars().count()));
        output.state.cursor.set_char_range(Some(all));
        output.state.store(ui.ctx(), id);
        return None;
    }
    if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
        *rename = None;
    } else if output.response.lost_focus() || !output.response.has_focus() {
        return rename.take().map(|rename| rename.text.trim().to_string()).filter(|name| !name.is_empty());
    }
    None
}

pub fn color_of(card: &Card, ai: Option<&Ai>) -> Color32 {
    if card.tint > 0 {
        return look::TINTS[(card.tint - 1) % look::TINTS.len()];
    }
    match card.kind {
        Kind::Command | Kind::Note | Kind::Widget => now().dim,
        Kind::Point => now().text,
        _ => ai.map_or(now().dim, |ai| ai.color),
    }
}

/// One word for what a card is doing, and its colour.
pub fn state(card: &Card, color: Color32) -> (&'static str, Color32) {
    if card.needs_you() {
        return ("Needs you", now().text);
    }
    match (card.kind, card.step) {
        _ if card.live.since.is_some() => ("Working", color),
        (Kind::Agent, Step::Doing) => ("Working", color),
        (Kind::Agent, Step::Done) => ("Done", GREEN),
        (Kind::Agent, Step::Failed) => ("Stopped", RED),
        (Kind::Chat, _) if matches!(card.parts.last(), Some(Part::Error(_))) => ("Problem", RED),
        _ => ("Ready", now().faint),
    }
}

/// The row at the top: who it is, what it is doing, and its folder. Returns what you did.
pub fn header(ui: &mut Ui, card: &mut Card, shown: &mut Shown, rect: Rect) -> Vec<Act> {
    let (k, look, mut acts) = (shown.k, now(), Vec::new());
    let color = color_of(card, shown.ai);
    let (word, _) = state(card, color);
    let middle = rect.center().y;
    let dot = pos2(rect.left() + 18.0 * k, middle);
    if matches!(card.kind, Kind::Chat | Kind::Command | Kind::Note | Kind::Widget)
        && ui.interact(rect, ui.id().with("head"), Sense::hover()).contains_pointer()
        && let Some(pos) = ui.input(|input| input.pointer.interact_pos().filter(|_| input.pointer.secondary_clicked()))
    {
        acts.push(Act::Menu(pos));
    }
    // The logo of the AI, in plain grey. It breathes while it works.
    let wave = if card.busy() { (ui.input(|input| input.time) * 2.6).sin() as f32 * 0.5 + 0.5 } else { 0.0 };
    let ai_card = matches!(card.kind, Kind::Chat | Kind::Agent);
    if card.busy() && !ai_card {
        ui.painter().circle_filled(dot, (4.5 + 3.0 * wave) * k, color.gamma_multiply(0.2));
    }
    match card.kind {
        Kind::Command => icon(ui.painter(), dot, 13.0 * k, Icon::Command, color),
        Kind::Note => icon(ui.painter(), dot, 13.0 * k, Icon::Note, color),
        Kind::Point => icon(ui.painter(), dot, 13.0 * k, Icon::Forward, color),
        Kind::Widget => icon(ui.painter(), dot, 12.0 * k, crate::widget::sign(&card.ai), color),
        Kind::Agent | Kind::Chat => {
            let grey = mix(mix(look.dim, look.text, 0.4), look.text, wave);
            look::paint_sign(ui.painter(), dot, (if card.kind == Kind::Agent { 12.0 } else { 14.5 } + 1.5 * wave) * k, &look::ai_sign(shown.ai.map_or("", |ai| &ai.key)), grey);
        }
    }
    let mut right = rect.right() - 9.0 * k;
    let mut place = |ui: &mut Ui, what: Icon, hint: &str| {
        let size = 26.0 * k;
        let spot = Rect::from_min_size(pos2(right - size, middle - size / 2.0), Vec2::splat(size));
        right -= size;
        let response = ui.interact(spot, ui.id().with(hint), Sense::click());
        look::paint_button(ui, spot, &response, what, hint);
        response.on_hover_text(hint).clicked()
    };
    // The buttons are only there while the mouse is on the card.
    if shown.alone {
        if shown.pane && place(ui, Icon::Close, "Close") {
            acts.push(Act::Close);
        }
        if !shown.solo && place(ui, Icon::Canvas, "Back to the canvas") {
            acts.push(Act::Grow);
        }
    } else if shown.scrolls {
        if place(ui, Icon::Close, "Close") {
            acts.push(Act::Close);
        }
    }
    if matches!(card.kind, Kind::Chat | Kind::Command) && rect.width() > 260.0 * k {
        let name = place_name(&card.folder).unwrap_or("Pick a folder".into());
        let galley = ui.painter().layout_job(cut_job(&name, text(12.5 * k), look.dim, 150.0 * k));
        let spot = Rect::from_min_max(pos2(right - galley.size().x - 32.0 * k, middle - 12.0 * k), pos2(right, middle + 12.0 * k));
        let response = ui.interact(spot, ui.id().with("folder"), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Folder"));
        let (warm, pressed) = (look::warm(ui, &response), look::pressed(ui, &response));
        if warm > 0.0 {
            ui.painter().rect_filled(spot, 7.0 * k, look.raised.gamma_multiply(warm));
        }
        let color = mix(look.dim, look.text, warm);
        look::lively(ui.painter(), pos2(spot.left() + 13.0 * k, middle), 12.0 * k, Icon::Folder, color, warm, pressed);
        ui.painter().galley_with_override_text_color(pos2(spot.left() + 24.0 * k, middle - galley.size().y / 2.0), galley, color);
        egui::Popup::menu(&response).show(|ui| {
            ui.set_min_width(200.0);
            ui.label(RichText::new(short(&card.folder.display().to_string())).font(text(11.5)).color(look.faint));
            if look::menu_row(ui, look::Sign::Icon(Icon::Grow), "Show the folder", "", false).clicked() {
                acts.push(Act::Open(card.folder.display().to_string()));
                ui.close();
            }
            if look::menu_row(ui, look::Sign::Icon(Icon::Folder), "Pick another folder", "", false).clicked() {
                acts.push(Act::PickFolder);
                ui.close();
            }
        });
        right = spot.left();
    }
    let mut left = dot.x + 11.0 * k;
    let room = |left: f32| (right - left - 8.0 * k).max(0.0);
    if shown.rename.as_ref().is_some_and(|rename| rename.id == card.id) {
        let spot = Rect::from_min_max(pos2(left - 2.0 * k, middle - 13.0 * k), pos2((left + 220.0 * k).min(right - 4.0 * k), middle + 13.0 * k));
        acts.extend(rename_box(ui, spot, shown.rename, bold(13.0 * k)).map(Act::Renamed));
        return acts;
    }
    let name = ui.painter().layout_job(cut_job(&card.name, bold(14.0 * k), look.text, room(left)));
    let width = name.size().x;
    let spot = Rect::from_min_size(pos2(left, middle - 12.0 * k), vec2(width, 24.0 * k));
    let chat = card.kind == Kind::Chat;
    let spot = if chat { spot.with_max_x(spot.right() + 18.0 * k) } else { spot };
    let response = ui.interact(spot, ui.id().with("name"), Sense::click()).on_hover_text(if chat { "Click to change to another chat, double-click to rename" } else { "Double-click to rename" });
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Change the chat"));
    if response.double_clicked() {
        acts.push(Act::Rename);
    }
    if chat {
        let (warm, pressed) = (look::warm(ui, &response), look::pressed(ui, &response));
        look::lively(ui.painter(), pos2(left + width + 10.0 * k, middle), 10.0 * k, Icon::Down, mix(look.faint, look.text, warm), warm, pressed);
        // (Its own name: the menu of the right click would close it.)
        let popup = egui::Popup::menu(&response).id(response.id.with("chats")).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
        let popup = if response.double_clicked() { popup.open(false) } else { popup };
        popup.show(|ui| other_chats(ui, card, shown, &mut acts));
    }
    ui.painter().galley(pos2(left, middle - name.size().y / 2.0), name, look.text);
    left += width + if chat { 22.0 } else { 9.0 } * k;
    // Only when there is something to say.
    // A helper also says for whom it works.
    let boss = shown.chats.iter().find(|(id, ..)| card.kind == Kind::Agent && *id == card.parent).map_or(card.live.works_for.as_str(), |(_, name, _)| name);
    let says = card.busy() || card.needs_you() || word == "Problem" || card.kind == Kind::Agent;
    if (says || !boss.is_empty()) && room(left) > 50.0 * k {
        let what = match card.live.since {
            Some(since) if !card.needs_you() => format!("{word} {}", time(since.elapsed().as_secs())),
            _ if says => word.into(),
            _ => String::new(),
        };
        let what = match (boss.is_empty(), what.is_empty()) {
            (true, _) => what,
            (_, true) => format!("for {boss}"),
            _ => format!("{what} \u{b7} for {boss}"),
        };
        let color = if card.needs_you() { look.text } else { look.faint };
        let galley = ui.painter().layout_job(cut_job(&what, text(12.0 * k), color, room(left)));
        ui.painter().galley(pos2(left, middle - galley.size().y / 2.0), galley, color);
    }
    acts
}

/// The menu at the name of a chat: your other chats in Velora, and those you had with Claude Code.
fn other_chats(ui: &mut Ui, card: &Card, shown: &Shown, acts: &mut Vec<Act>) {
    let look = now();
    ui.set_width(270.0);
    ui.spacing_mut().item_spacing.y = 2.0;
    let title = |ui: &mut Ui, words: &str| {
        ui.add_space(3.0);
        ui.label(RichText::new(words).font(text(11.5)).color(look.faint));
    };
    let mut any = false;
    egui::ScrollArea::vertical().id_salt("velora").max_height(210.0).show(ui, |ui| {
        for (id, name, ai) in shown.chats.iter().filter(|(id, ..)| *id != card.id).take(40) {
            if !any {
                title(ui, "Your chats in Velora");
            }
            any = true;
            if look::menu_row(ui, look::ai_sign(ai), &first_line(name, 30), "", false).clicked() {
                acts.push(Act::ChangeTo(*id));
                ui.close();
            }
        }
    });
    if !shown.old.is_empty() {
        if any {
            ui.separator();
        }
        any = true;
        title(ui, "Older chats from Claude and Codex");
        let time = chrono::Utc::now().timestamp();
        // First the folders you made in Claude's app, then the chats that are in none.
        let mut folders: Vec<&(usize, String)> = shown.old.iter().map(|old| &old.group).filter(|(_, name)| !name.is_empty()).collect();
        folders.sort();
        folders.dedup();
        let mut row = |ui: &mut Ui, old: &crate::chats::Old| {
            let row = look::menu_row(ui, look::ai_sign(old.ai), &first_line(&old.name, 28), &crate::shell::ago(time - old.at), false);
            if row.on_hover_text(format!("{}\n{}", old.name, short(&old.folder.display().to_string()))).clicked() {
                acts.push(Act::TakeOld(old.session.clone()));
                ui.close();
            }
        };
        egui::ScrollArea::vertical().id_salt("claude").max_height(300.0).min_scrolled_height(300.0).show(ui, |ui| {
            for folder in &folders {
                let id = egui::Id::unique(("claude folder", folder));
                let open = ui.data(|data| data.get_temp::<bool>(id)).unwrap_or(false);
                let inside: Vec<_> = shown.old.iter().filter(|old| old.group == **folder).collect();
                if look::row_with(ui, look::Sign::Icon(Icon::Folder), &first_line(&folder.1, 24), &inside.len().to_string(), false, Some(if open { Icon::Down } else { Icon::Right })).clicked() {
                    ui.data_mut(|data| data.insert_temp(id, !open));
                }
                if open {
                    ui.indent(id, |ui| inside.iter().for_each(|old| row(ui, old)));
                }
            }
            if !folders.is_empty() && shown.old.iter().any(|old| old.group.1.is_empty()) {
                title(ui, "In no folder");
            }
            shown.old.iter().filter(|old| old.group.1.is_empty()).for_each(|old| row(ui, old));
        });
    }
    if !any {
        title(ui, "Your other chats show up here.");
    }
}

pub fn time(seconds: u64) -> String {
    if seconds < 60 { format!("{seconds}s") } else { format!("{}m {}s", seconds / 60, seconds % 60) }
}

/// Text on one line, with … when it doesn't fit.
pub fn cut_job(words: &str, font: egui::FontId, color: Color32, width: f32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::simple_singleline(words.replace('\n', " "), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    job
}

/// Everything below the header.
pub fn body(ui: &mut Ui, card: &mut Card, shown: &mut Shown) -> Vec<Act> {
    let k = shown.k;
    let look = now();
    let mut acts = Vec::new();
    // The sizes egui uses by itself.
    let style = ui.style_mut();
    style.spacing.item_spacing = vec2(8.0, 8.0) * k;
    style.spacing.scroll.bar_width = 5.0 * k;
    // Its handle is always there when there is something to scroll, so you see where you are.
    let bar = &mut style.spacing.scroll;
    (bar.floating_width, bar.foreground_color) = (4.0 * k, true);
    (bar.dormant_handle_opacity, bar.active_handle_opacity, bar.interact_handle_opacity) = (0.4, 0.5, 0.8);
    (bar.dormant_background_opacity, bar.active_background_opacity, bar.interact_background_opacity) = (0.0, 0.0, 0.0);
    card.live.wheel = shown.scrolls;
    if card.kind == Kind::Widget {
        crate::widget::show(ui, card, shown.limits, k);
        return acts;
    }
    if card.kind == Kind::Note {
        let id = ui.id().with("note");
        let size = ui.available_size();
        scroll(ui, card.live.wheel, k, "note words", egui::ScrollArea::vertical().auto_shrink([false, false]), |ui| ui.add(TextEdit::multiline(&mut card.text).id(id).min_size(size).desired_width(size.x).font(text(14.0 * k)).frame(egui::Frame::NONE).hint_text(RichText::new("Write something down").color(look.faint).font(text(14.0 * k)))));
        return acts;
    }
    // (Terminal cards from before Velora had a real terminal keep what they show.)
    if card.kind == Kind::Command && card.parts.is_empty() {
        terminal(ui, card, shown);
        return acts;
    }
    // The box you type in and what waits for you are at the bottom; the chat gets the room that is left. How high
    // the bottom is, is known from the last time it was drawn.
    let all = ui.max_rect();
    let known = ui.id().with("bottom");
    let high: f32 = ui.data(|data| data.get_temp(known)).unwrap_or(86.0) * k;
    let line = (all.bottom() - high).max(all.top() + 40.0 * k);
    // In a big chat the text is a column a bit narrower than the box you type in.
    let side = if shown.alone { 38.0 * k } else { 4.0 * k };
    let above = Rect::from_min_max(all.min + vec2(side, 0.0), pos2(all.right() - side + 6.0 * k, line - 10.0 * k));
    // A big chat scrolls wherever the mouse is, and its bar is at the edge of the window (the last 5 points resize it).
    let around = if shown.alone { Rect::from_x_y_ranges(egui::Rangef::new(ui.clip_rect().left(), ui.clip_rect().right() - 7.0), above.y_range()) } else { above };
    let mut scrolled = 0.0;
    ui.scope_builder(UiBuilder::new().max_rect(around).layout(Layout::top_down(Align::Min)), |ui| {
        let area = egui::ScrollArea::vertical().id_salt("chat").auto_shrink([false, false]).stick_to_bottom(true);
        let area = if shown.scrolls { area } else { area.scroll_source(egui::scroll_area::ScrollSource::NONE) };
        let place = ui.id().with("scrolled");
        let scrolling = shown.scrolls && ui.rect_contains_pointer(around);
        let area = roll(ui, place, k, shown.scrolls, area);
        let drawn = area.show(ui, |ui| {
            let column = Rect::from_min_size(pos2(above.left(), ui.cursor().top()), vec2(above.width() - 10.0 * k, f32::INFINITY));
            ui.set_width(ui.available_width());
            ui.scope_builder(UiBuilder::new().id_salt("column").max_rect(column).layout(Layout::top_down(Align::Min)), |ui| {
            if card.kind == Kind::Agent {
                fold(ui, 100_000, &mut card.live.open, "Task", &first_line(&card.task, 200), k, |ui| words(ui, &card.task, 12.5 * k, look.dim));
            }
            if card.parts.is_empty() && card.kind == Kind::Chat {
                empty(ui, card, shown, above.height(), &mut acts);
            }
            chat(ui, card, shown, &mut acts);
            list(ui, card, k);
            if card.busy() && !card.needs_you() {
                let doing = if card.live.doing.is_empty() { "Working" } else { card.live.doing.trim_end_matches('…') };
                let time = card.live.since.map_or(String::new(), |since| { let all = since.elapsed().as_secs(); format!(" · {:02}:{:02}", all / 60, all % 60) });
                ui.add_space(2.0 * k);
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(14.0, 24.0) * k, Sense::hover());
                    let wave = (ui.input(|input| input.time) * 3.2).sin() as f32 * 0.5 + 0.5;
                    let (color, middle) = (look::BLUE, pos2(rect.left() + 5.0 * k, rect.center().y));
                    ui.painter().circle_filled(middle, (3.6 + 3.0 * wave) * k, color.gamma_multiply(0.22 * (1.0 - wave * 0.5)));
                    ui.painter().circle_filled(middle, 3.6 * k, color);
                    ui.label(RichText::new(format!("{doing}{time}")).font(text(13.0 * k)).color(look.dim));
                });
                ui.add_space(4.0 * k);
            }
            });
        });
        scrolled = drawn.state.offset().y;
        #[cfg(test)]
        {
            let seen = (scrolled, ui.ctx().layer_transform_to_global(ui.layer_id()).unwrap_or_default() * around);
            ui.data_mut(|data| data.insert_temp(egui::Id::unique("seen bar"), seen));
            let left = drawn.content_size.y - drawn.inner_rect.height() - scrolled;
            ui.data_mut(|data| data.insert_temp(egui::Id::unique("seen left"), left));
        }
        rolled(ui, place, k, true, &drawn);
        if let Some(seek) = card.live.seek {
            // You turned the wheel yourself: then it lets go.
            let mine = scrolling && ui.input(|input| input.smooth_scroll_delta() != Vec2::ZERO);
            if let Some(top) = seek.top.filter(|_| seek.moves() && !mine) {
                let most = (drawn.content_size.y - drawn.inner_rect.height()).max(0.0);
                let goal = (top - 24.0 * k).clamp(0.0, most);
                ui.data_mut(|data| data.insert_temp(place, Rolled(k, goal, most, drawn.inner_rect, Some(goal))));
            }
            if seek.glow() > 0.0 { ui.ctx().request_repaint() } else { card.live.seek = None }
        }
    });
    // Text that is scrolled away fades out under the name.
    if scrolled > 1.0 && card.thin == 0.0 {
        let mut fade = egui::Mesh::default();
        let back = if shown.alone { look.back } else { look.card };
        for (y, color) in [(above.top() - 1.0, back), (above.top() + 14.0 * k, Color32::TRANSPARENT)] {
            fade.colored_vertex(pos2(above.left(), y), color);
            fade.colored_vertex(pos2(above.right(), y), color);
        }
        fade.add_triangle(0, 1, 2);
        fade.add_triangle(2, 1, 3);
        ui.painter().add(egui::Shape::mesh(fade));
    }
    let below = Rect::from_min_max(pos2(all.left(), line), all.max);
    let bottom = ui.scope_builder(UiBuilder::new().max_rect(below).layout(Layout::top_down(Align::Min)), |ui| {
        if let Some(approval) = card.live.approvals.front().cloned() {
            approval_box(ui, &approval, k, card.live.approvals.len(), 170.0 * k, &mut acts);
        }
        questions(ui, card, k, &mut acts);
        crate::later::rows(ui, card, k, &mut acts);
        for (at, (line, _)) in card.live.queue.iter().enumerate().take(3) {
            ui.horizontal(|ui| {
                ui.add_space(6.0 * k);
                ui.label(RichText::new("Next").font(text(12.0 * k)).color(look.faint));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, Icon::Close, 18.0 * k, "Take it out of the line").clicked() {
                        acts.push(Act::Unqueue(at));
                    }
                    let now_ = ui.add(egui::Label::new(RichText::new("Send now").font(bold(12.0 * k)).color(look.text)).selectable(false).sense(Sense::click()));
                    if now_.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Stops the answer that is running and sends this (Ctrl+Enter)").clicked() {
                        acts.push(Act::SendNow(at));
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(egui::Label::new(RichText::new(line).font(text(12.5 * k)).color(look.dim)).truncate()));
                });
            });
        }
        if card.kind != Kind::Agent {
            input(ui, card, shown, &mut acts);
        }
    });
    let new = if bottom.response.rect.height() > 0.0 && card.kind != Kind::Agent { bottom.response.rect.height() } else { 0.0 };
    if (new - high).abs() > 0.5 {
        ui.data_mut(|data| data.insert_temp(known, new / k));
        ui.ctx().request_repaint();
    }
    acts
}

/// Where a scroll area was the last time it was drawn: the zoom, how far it was scrolled, how far it can be, its place,
/// and where it has to go now, because the zoom changed.
#[derive(Clone, Copy)]
struct Rolled(f32, f32, f32, Rect, Option<f32>);

/// Two things egui doesn't do for cards on the canvas. The wheel: egui looks for the layer under the mouse, and doesn't
/// know the one the cards are on. And the zoom: everything gets higher or lower, and the same words have to stay in sight.
fn roll(ui: &Ui, place: egui::Id, k: f32, wheel: bool, area: egui::ScrollArea) -> egui::ScrollArea {
    let Some(Rolled(old, offset, most, rect, goal)) = ui.data(|data| data.get_temp(place)) else { return area };
    if old != k {
        // The letters have a new size. This round only measures and is never shown; the next one has it all in place.
        ui.ctx().request_discard("the zoom changed");
        return area.stick_to_bottom(false).vertical_scroll_offset(offset * k / old);
    }
    if let Some(goal) = goal {
        return area.stick_to_bottom(false).vertical_scroll_offset(goal);
    }
    // (On its own layer, like in a big chat, egui does it all.)
    let Some(mouse) = ui.input(|input| input.pointer.hover_pos()).filter(|pos| wheel && ui.ctx().layer_id_at(*pos) != Some(ui.layer_id())) else { return area };
    let canvas = ui.ctx().layer_transform_to_global(ui.layer_id()).unwrap_or_default();
    let turned = ui.input(|input| input.smooth_scroll_delta().y) / canvas.scaling;
    if turned == 0.0 || most <= 0.0 || !rect.contains(canvas.inverse() * mouse) {
        return area;
    }
    ui.ctx().input_mut(|input| input.smooth_scroll_delta = Vec2::ZERO);
    ui.ctx().request_repaint();
    // (Only for this moment: at the end it sticks to the end again.)
    area.stick_to_bottom(false).vertical_scroll_offset((offset - turned).clamp(0.0, most))
}

/// What is too long for its card scrolls like a chat does.
pub fn scroll<R>(ui: &mut Ui, wheel: bool, k: f32, name: &str, area: egui::ScrollArea, add: impl FnOnce(&mut Ui) -> R) -> R {
    let place = ui.id().with((name, "scrolled"));
    let drawn = roll(ui, place, k, wheel, area.id_salt(name)).show(ui, add);
    rolled(ui, place, k, false, &drawn);
    drawn.inner
}

/// `follows`: it shows the newest words, unless you scrolled up.
fn rolled<R>(ui: &Ui, place: egui::Id, k: f32, follows: bool, drawn: &egui::scroll_area::ScrollAreaOutput<R>) {
    let most = drawn.content_size.y - drawn.inner_rect.height();
    // After a new zoom: at the end it stays at the end, and else at the same part of the words.
    let offset = drawn.state.offset().y;
    let goal = ui.data(|data| data.get_temp::<Rolled>(place)).and_then(|Rolled(old, was, before, _, goal)| {
        if old != k {
            let part = if before > 2.0 && was < before - 2.0 { was / before } else if before > 2.0 || follows { 1.0 } else { 0.0 };
            return Some((part * most).max(0.0));
        }
        // (The words can still grow a little in the next picture: then it goes to the end again.)
        goal.filter(|goal| *goal >= before - 2.0 && (offset - most).abs() > 0.5 && most > 0.0).map(|_| most)
    });
    if goal.is_some() {
        ui.ctx().request_repaint();
    }
    // (The place to go to counts already, also when the zoom changes again before it is drawn.)
    let now = Rolled(k, goal.unwrap_or(offset), most, drawn.inner_rect, goal);
    ui.data_mut(|data| data.insert_temp(place, now));
}

/// A real terminal. A new card starts it by itself; one from last time waits for a click.
fn terminal(ui: &mut Ui, card: &mut Card, shown: &Shown) {
    let (k, look) = (shown.k, now());
    let id = egui::Id::unique(("input", card.id));
    let space = ui.available_rect_before_wrap().size() / k;
    let mut start = card.live.term.is_none() && card.live.born.is_some_and(|born| born.elapsed().as_secs() < 5);
    match &mut card.live.term {
        Some(Ok(term)) if !term.ended() => return term.show(ui, id, k, shown.scrolls),
        _ if start => {}
        state => {
            let words = match state {
                Some(Err(why)) => why.clone(),
                Some(Ok(term)) => format!("{} was closed.", term.name),
                None => "The terminal is not running.".into(),
            };
            ui.add_space((space.y * 0.5 - 50.0).max(4.0) * k);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(words).font(text(13.5 * k)).color(look.dim));
                ui.add_space(4.0 * k);
                start = look::button(ui, "Start the terminal", true, k).clicked();
            });
        }
    }
    if start {
        // (The right size comes with the first picture.)
        card.live.term = Some(crate::term::Term::start(&card.folder, (24, 80), ui.ctx()));
        ui.memory_mut(|memory| memory.request_focus(id));
    }
}

const HOME: &str = "Home";

/// The name of a folder. Your home folder is just "Home": its real name is often your own.
pub fn place_name(folder: &std::path::Path) -> Option<String> {
    if folder == crate::ai::home() { Some(HOME.into()) } else { folder.file_name().map(|name| name.to_string_lossy().to_string()) }
}

fn empty(ui: &mut Ui, card: &Card, shown: &Shown, high: f32, acts: &mut Vec<Act>) {
    let (k, look) = (shown.k, now());
    ui.add_space(((high - 278.0 * k) * 0.46).max(6.0 * k));
    ui.vertical_centered(|ui| {
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(68.0 * k), Sense::hover());
        look::mascot(ui, rect, if response.hovered() { look::Mood::Happy } else { look::Mood::Calm });
        ui.add_space(6.0 * k);
        // Your home folder has your name of the computer; you see the one you picked.
        let (first, second) = match place_name(&card.folder).filter(|name| name != HOME) {
            Some(place) => ("What are we making", format!("in {place}?")),
            None if shown.you.is_empty() => ("What are we", "making today?".into()),
            None => ("What are we making,", format!("{}?", shown.you)),
        };
        let words = cut_job(&second, title(21.0 * k), look.text, ui.available_width() - 20.0 * k);
        ui.spacing_mut().item_spacing.y = 1.0 * k;
        ui.label(RichText::new(first).font(title(21.0 * k)).color(look.text));
        ui.add(egui::Label::new(words));
        ui.add_space(12.0 * k);
        ui.spacing_mut().item_spacing.y = 8.0 * k;
        const OLD: &str = "Go on with an older chat";
        for ask in ["Explain this project to me", "Find a bug and fix it", OLD] {
            let galley = ui.painter().layout_no_wrap(ask.into(), text(13.5 * k), look.dim);
            let (rect, response) = ui.allocate_exact_size(galley.size() + vec2(32.0, 15.0) * k, Sense::click());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, ask));
            let (warm, pressed) = (look::warm(ui, &response), look::pressed(ui, &response));
            let rect = rect.expand((1.5 * warm - 3.0 * pressed) * k);
            ui.painter().rect(rect, rect.height() / 2.0, mix(look.card, look.raised, 0.35 + 0.65 * warm), Stroke::new(1.0, mix(look.line, look.text, 0.06 + 0.12 * warm)), StrokeKind::Inside);
            ui.painter().galley_with_override_text_color(rect.center() - galley.size() / 2.0, galley, mix(look.dim, look.text, warm));
            if ask == OLD {
                egui::Popup::menu(&response).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| other_chats(ui, card, shown, acts));
            } else if response.clicked() {
                acts.push(Act::Ask(ask.into()));
            }
        }
    });
}

/// Everything that was said. Parts you can't see are not laid out, so a long chat stays quick.
fn chat(ui: &mut Ui, card: &mut Card, shown: &mut Shown, acts: &mut Vec<Act>) {
    let k = shown.k;
    let mut at = 0;
    let start = ui.max_rect().top();
    while at < card.parts.len() {
        // Tools that were used one after another are shown as one row.
        let is_tool = |part: &Part| matches!(part, Part::Tool { .. });
        let end = if is_tool(&card.parts[at]) { at + card.parts[at..].iter().take_while(|part| is_tool(part)).count() } else { at + 1 };
        let mut hash = DefaultHasher::new();
        (k.to_bits(), ui.available_width().to_bits(), end, card.live.open.len()).hash(&mut hash);
        match &card.parts[at] {
            Part::Said(said) | Part::Output(said) | Part::Thought(said) | Part::Note(said) | Part::Error(said) => said.len().hash(&mut hash),
            _ => {}
        }
        let hash = hash.finish();
        let top = ui.cursor().top();
        if let Some(seek) = card.live.seek.as_mut().filter(|seek| (at..end).contains(&seek.part)) {
            seek.top = Some(top - start);
            // The message you looked for glows for a moment.
            if let Some((_, height)) = card.live.heights.get(&at) {
                let row = Rect::from_min_size(pos2(ui.max_rect().left(), top), vec2(ui.available_width(), *height)).expand2(vec2(6.0, 4.0) * k);
                ui.painter().rect_filled(row, 10.0 * k, look::now().text.gamma_multiply(0.16 * seek.glow()));
            }
        }
        match card.live.heights.get(&at) {
            Some((old, height)) if *old == hash && !ui.clip_rect().expand(200.0 * k).y_range().intersects(egui::Rangef::new(top, top + height)) => {
                ui.allocate_space(vec2(ui.available_width(), *height));
            }
            _ => {
                let height = ui
                    .push_id(at, |ui| {
                        if let Part::Done { seconds, at: when, files } = card.parts[at] {
                            let last = at + 1 == card.parts.len() && card.live.since.is_none();
                            let undo = [true, false].map(|back| last && card.live.undo.can(back));
                            acts.extend(done(ui, seconds, when, files, undo, last, last && ["claude", "codex"].contains(&card.ai.as_str()) && card.session.is_some() && !shown.solo, k));
                            if last {
                                for file in card.live.undo.last_files().into_iter().filter(|file| files > 0 && crate::media::is_media(file)).take(3) {
                                    let name = file.file_name().unwrap_or_default().to_string_lossy().to_string();
                                    if look::button(ui, &format!("Show {name}"), false, 0.95 * k).on_hover_text("Opens it next to this chat. You can download it there").clicked() {
                                        acts.push(Act::Media(file));
                                    }
                                }
                            }
                            if let Some(page) = card.live.page.clone().filter(|_| last) {
                                if look::button(ui, "See it running", true, 0.95 * k).on_hover_text("Opens it in a live preview next to this chat").clicked() {
                                    acts.push(Act::Preview(page));
                                }
                                ui.add_space(6.0 * k);
                            }
                        } else if is_tool(&card.parts[at]) {
                            tools(ui, at, &card.parts[at..end], &mut card.live.open, k);
                        } else {
                            part(ui, at, &card.parts[at], &mut card.live.open, shown, acts);
                            let last = card.parts[at + 1..].iter().all(|part| matches!(part, Part::Done { .. }));
                            if last && !card.busy() && matches!(&card.parts[at], Part::Error(error) if error.to_lowercase().contains("limit")) {
                                go_on(ui, &card.ai, shown, acts);
                            }
                            copy_menu(ui, ui.min_rect(), &card.parts[at]);
                        }
                    })
                    .response
                    .rect
                    .height();
                card.live.heights.insert(at, (hash, height));
            }
        }
        at = end;
    }
}

/// What this AI wants to do, and how far it is.
fn list(ui: &mut Ui, card: &mut Card, k: f32) {
    let look = now();
    let done = card.tasks.iter().filter(|task| task.step == Step::Done).count();
    if card.tasks.is_empty() {
        return;
    }
    const PLACE: usize = 100_001; // in what is open or closed
    ui.add_space(2.0 * k);
    egui::Frame::new().inner_margin(egui::Margin::symmetric((11.0 * k) as i8, (8.0 * k) as i8)).corner_radius(11.0 * k).fill(mix(look.card, look.raised, 0.45)).stroke(Stroke::new(1.0, look.line)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 4.0 * k;
        // A list that is done folds itself. (A click turns that around.)
        let all = done == card.tasks.len();
        let turned = card.live.open.contains(&PLACE);
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0 * k), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "List"));
        let (warm, pressed) = (look::warm(ui, &response), look::pressed(ui, &response));
        let open = all == turned;
        ui.painter().text(rect.left_center(), egui::Align2::LEFT_CENTER, "List", bold(12.5 * k), look.text);
        ui.painter().text(rect.right_center() - vec2(18.0 * k, 0.0), egui::Align2::RIGHT_CENTER, format!("{done} of {}", card.tasks.len()), text(11.5 * k), look.faint);
        look::lively(ui.painter(), rect.right_center() - vec2(6.0 * k, 0.0), 10.0 * k, if open { Icon::Down } else { Icon::Right }, mix(look.faint, look.text, warm), warm, pressed);
        // How far it is, as a thin line that glides.
        let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 3.0 * k), Sense::hover());
        let part = ui.ctx().animate_value_with_time(response.id.with("part"), done as f32 / card.tasks.len() as f32, 0.4);
        ui.painter().rect_filled(bar, 2.0 * k, mix(look.card, look.text, 0.1));
        ui.painter().rect_filled(bar.with_max_x(bar.left() + bar.width() * part), 2.0 * k, look::BLUE);
        if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !card.live.open.remove(&PLACE) {
            card.live.open.insert(PLACE);
        }
        if open {
            ui.add_space(2.0 * k);
            for task in &card.tasks {
                task_row(ui, task, k);
            }
        }
    });
    ui.add_space(6.0 * k);
}

/// One step of a list.
pub fn task_row(ui: &mut Ui, task: &crate::ai::Task, k: f32) {
    let look = now();
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 7.0 * k;
        let (spot, _) = ui.allocate_exact_size(vec2(10.0, 17.0) * k, Sense::hover());
        let color = match task.step {
            Step::Done => {
                icon(ui.painter(), spot.center(), 11.0 * k, Icon::Check, look.faint);
                look.faint
            }
            Step::Doing => {
                ui.painter().circle_filled(spot.center(), 3.2 * k, look::BLUE);
                look.text
            }
            Step::Failed => {
                icon(ui.painter(), spot.center(), 10.0 * k, Icon::Close, RED);
                look.dim
            }
            Step::Waiting => {
                ui.painter().circle_stroke(spot.center(), 3.0 * k, Stroke::new(k, look.faint));
                look.dim
            }
        };
        ui.add(egui::Label::new(RichText::new(&task.text).font(text(13.0 * k)).color(color)).wrap());
    });
}

/// Copies something, and shows for a moment that it did.
fn copy_button(ui: &mut Ui, size: f32, hint: &str, words: &dyn Fn() -> String) {
    let id = ui.next_auto_id().with("copied");
    let time = ui.input(|input| input.time);
    let fresh = ui.data(|data| data.get_temp::<f64>(id)).is_some_and(|at| time - at < 1.2);
    if icon_button(ui, if fresh { Icon::Check } else { Icon::Copy }, size, hint).clicked() {
        ui.ctx().copy_text(words());
        ui.data_mut(|data| data.insert_temp(id, time));
        ui.ctx().request_repaint_after_secs(1.25);
    }
}

/// A right click on your own message: copy it.
fn copy_menu(ui: &Ui, rect: Rect, part: &Part) {
    let Part::You { text: words, .. } = part else { return };
    let spot = ui.interact(rect.intersect(ui.clip_rect()), ui.id().with("copy menu"), Sense::hover());
    let open = spot.contains_pointer() && ui.input(|input| input.pointer.secondary_clicked());
    egui::Popup::menu(&spot).open_memory(open.then_some(egui::SetOpenCommand::Bool(true))).at_pointer_fixed().show(|ui| {
        ui.set_min_width(170.0);
        if look::menu_row(ui, look::Sign::Icon(Icon::Copy), "Copy this text", "", false).clicked() {
            ui.ctx().copy_text(words.clone());
            ui.close();
        }
    });
}

/// The quiet line under an answer: how long it took, and when it was.
fn done(ui: &mut Ui, seconds: u64, at: i64, files: usize, undo: [bool; 2], last: bool, branch: bool, k: f32) -> Option<Act> {
    let mut act = None;
    let look = now();
    let when = chrono::DateTime::from_timestamp(at, 0).map(|time| time.with_timezone(&chrono::Local).format("%-d %b %H:%M").to_string()).unwrap_or_default();
    ui.horizontal(|ui| {
        ui.set_height(20.0 * k);
        ui.label(RichText::new(format!("Worked {}  ·  {when}{}", time(seconds), match files {
            0 => String::new(),
            1 => "  ·  1 file changed".into(),
            many => format!("  ·  {many} files changed"),
        })).font(text(11.5 * k)).color(look.faint));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if last && icon_button(ui, Icon::Again, 20.0 * k, "Ask again").clicked() {
                act = Some(Act::Again);
            }
            if branch && icon_button(ui, Icon::Squares, 20.0 * k, "Go on in a second chat. This one stays as it is").clicked() {
                act = Some(Act::Branch);
            }
            for (at, what, hint) in [(1, Icon::Redo, "Change the files again"), (0, Icon::Undo, "Undo what this answer changed")] {
                if undo[at] && icon_button(ui, what, 20.0 * k, hint).clicked() {
                    act = Some(Act::Undo(at == 0));
                }
            }
        });
    });
    ui.add_space(8.0 * k);
    act
}

fn part(ui: &mut Ui, at: usize, part: &Part, open: &mut std::collections::HashSet<usize>, shown: &mut Shown, acts: &mut Vec<Act>) {
    let (k, look) = (shown.k, now());
    match part {
        Part::You { text: words, images, at: when } => {
            let top = ui.cursor().top();
            ui.add_space(if at == 0 { 4.0 } else { 0.0 } * k);
            ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                let width = ui.available_width() * 0.8 - 28.0 * k;
                let galley = ui.painter().layout(words.clone(), text(14.0 * k), look.text, width);
                let mut size = if words.is_empty() { Vec2::ZERO } else { galley.size() };
                let pictures: Vec<_> = images.iter().filter_map(|path| shown.pictures.get(ui.ctx(), path)).collect();
                let picture = vec2(120.0, 84.0) * k;
                let round = (14.0 * k).min(200.0) as u8;
                if !pictures.is_empty() {
                    size = vec2(size.x.max((picture.x + 6.0 * k) * pictures.len() as f32 - 6.0 * k), size.y + picture.y + if words.is_empty() { 0.0 } else { 8.0 * k });
                }
                let (rect, _) = ui.allocate_exact_size(size + vec2(28.0, 18.0) * k, Sense::hover());
                ui.painter().rect_filled(rect, egui::CornerRadius { nw: round, ne: round, sw: round, se: (5.0 * k) as u8 }, mix(look.raised, look.text, 0.035));
                let inner = rect.shrink2(vec2(14.0, 9.0) * k);
                for (i, texture) in pictures.iter().enumerate() {
                    let spot = Rect::from_min_size(inner.min + vec2((picture.x + 6.0 * k) * i as f32, 0.0), picture);
                    let size = texture.size_vec2() * (picture / texture.size_vec2()).min_elem();
                    egui::Image::new((texture.id(), size)).corner_radius(6.0 * k).paint_at(ui, Rect::from_center_size(spot.center(), size));
                }
                if !words.is_empty() {
                    let spot = Rect::from_min_max(pos2(inner.left(), inner.bottom() - galley.size().y), inner.max);
                    ui.scope_builder(UiBuilder::new().max_rect(spot).layout(Layout::top_down(Align::Min)), |ui| ui.add(egui::Label::new(galley).selectable(true)));
                }
            });
            // Under it, while the mouse is there: when you wrote it, and a button to copy it.
            let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0 * k), Sense::hover());
            let near = ui.interact(row.with_min_y(top), ui.id().with("near"), Sense::hover()).contains_pointer();
            if near {
                ui.scope_builder(UiBuilder::new().max_rect(row).layout(Layout::right_to_left(Align::Center)), |ui| {
                    if !words.is_empty() {
                        copy_button(ui, 20.0 * k, "Copy your message", &|| words.clone());
                        if icon_button(ui, Icon::Pencil, 20.0 * k, "Change it and send it again").clicked() {
                            acts.push(Act::Edit(words.clone()));
                        }
                    }
                    if let Some(time) = chrono::DateTime::from_timestamp(*when, 0).filter(|_| *when > 0) {
                        let ago = match crate::shell::ago(chrono::Utc::now().timestamp() - when) {
                            now if now == "now" => "Just now".into(),
                            ago => format!("{ago} ago"),
                        };
                        ui.label(RichText::new(ago).font(text(11.5 * k)).color(look.faint)).on_hover_text(time.with_timezone(&chrono::Local).format("%-d %b %Y, %H:%M").to_string());
                    }
                });
            }
        }
        Part::Said(said) => markdown(ui, said, k, shown.pictures, acts),
        Part::Thought(thought) => {
            fold(ui, at, open, "Thought", &first_line(thought, 120), k, |ui| words(ui, thought, 12.5 * k, look.dim));
        }
        Part::Letter { from, to, text: letter } => {
            // Two AIs that talk: a quiet bubble with the name of the one who writes. What this chat wrote is at the right.
            let mine = *from == shown.me;
            let (all, round, small) = (ui.available_width(), (13.0 * k) as u8, (4.0 * k) as u8);
            let corners = if mine { egui::CornerRadius { nw: round, ne: round, sw: round, se: small } } else { egui::CornerRadius { nw: round, ne: round, sw: small, se: round } };
            let most = all * 0.86;
            let galley = ui.painter().layout(letter.trim().to_string(), text(13.5 * k), look.text, most - 26.0 * k);
            let who = ui.painter().layout_no_wrap(from.clone(), bold(11.5 * k), mix(look.dim, look.text, 0.5));
            let [link, whom] = ["to", to.as_str()].map(|words| ui.painter().layout_no_wrap(words.into(), text(11.5 * k), look.faint));
            // In front of both names stands the logo of that AI.
            let logo = |name: &str| if *name == shown.me { shown.ai.map(|ai| ai.key.as_str()) } else { shown.chats.iter().find(|(_, other, _)| other == name).map(|(.., ai)| ai.as_str()) };
            let (gap, wide) = (5.0 * k, 16.0 * k);
            let [first, second] = [logo(from), logo(to)].map(|logo| (logo, if logo.is_some() { wide } else { 0.0 }));
            let head = first.1 + who.size().x + gap + link.size().x + gap + second.1 + whom.size().x;
            let size = vec2(galley.size().x.max(head), galley.size().y + who.size().y + 4.0 * k) + vec2(26.0, 17.0) * k;
            let (row, _) = ui.allocate_exact_size(vec2(all, size.y), Sense::hover());
            let rect = Rect::from_min_size(pos2(if mine { row.right() - size.x } else { row.left() }, row.top()), size);
            ui.painter().rect(rect, corners, mix(look.card, look.raised, if mine { 0.8 } else { 0.35 }), Stroke::new(k.max(0.6), look.line), StrokeKind::Inside);
            let start = rect.min + vec2(13.0, 8.0) * k;
            let under = start.y + who.size().y + 4.0 * k;
            let (mut x, middle) = (start.x, start.y + who.size().y / 2.0);
            for (galley, (logo, room)) in [(who, first), (link, (None, 0.0)), (whom, second)] {
                if let Some(logo) = logo {
                    look::ai_mark(ui.painter(), pos2(x + 6.0 * k, middle), 12.0 * k, logo);
                }
                let long = galley.size().x;
                ui.painter().galley(pos2(x + room, start.y), galley, look.text);
                x += room + long + gap;
            }
            let words = Rect::from_min_size(pos2(start.x, under), galley.size());
            ui.scope_builder(UiBuilder::new().max_rect(words).layout(Layout::top_down(Align::Min)), |ui| ui.add(egui::Label::new(galley).selectable(true)));
        }
        Part::Output(output) => {
            // The end is what you want to see.
            let skip = output.lines().count().saturating_sub(400);
            code(ui, "output", &output.lines().skip(skip).collect::<Vec<_>>().join("\n"), k, 400);
        }
        Part::Image { path, caption } => picture(ui, path, caption, k, shown.pictures, acts),
        Part::Note(note) => words(ui, note, 12.0 * k, look.faint),
        Part::Error(error) => words(ui, error, 13.0 * k, RED),
        Part::Tool { .. } | Part::Done { .. } => {}
    }
}

/// The plan of this AI is used up: another one can take the chat over.
fn go_on(ui: &mut Ui, ai: &str, shown: &Shown, acts: &mut Vec<Act>) {
    ui.horizontal_wrapped(|ui| {
        if let Some(at) = shown.usage.and_then(|usage| crate::later::reset(usage, chrono::Utc::now().timestamp())) {
            if look::button(ui, &format!("Send again at {}", crate::later::clock(at)), false, shown.k * 0.95).on_hover_text("Your last message goes out again when the limit resets. Velora has to be open then").clicked() {
                acts.push(Act::AgainLater(at));
            }
        }
        for (key, name, _) in shown.others.iter().filter(|(key, ..)| key != ai) {
            if look::button(ui, &format!("Go on with {name}"), false, shown.k * 0.95).on_hover_text("It reads the end of this chat and uses its own plan").clicked() {
                acts.push(Act::GoOn(key.clone()));
            }
        }
    });
}

fn words(ui: &mut Ui, words: &str, size: f32, color: Color32) {
    ui.add(egui::Label::new(RichText::new(words).font(text(size)).color(color)).wrap());
}

fn picture(ui: &mut Ui, path: &Path, caption: &str, k: f32, pictures: &mut Pictures, acts: &mut Vec<Act>) {
    match pictures.get(ui.ctx(), path) {
        Some(texture) => {
            let most = vec2(ui.available_width(), 320.0 * k);
            let size = texture.size_vec2() * (most / texture.size_vec2()).min_elem().min(k);
            let image = egui::Image::new((texture.id(), size)).corner_radius(10.0 * k).sense(Sense::click()).alt_text(caption);
            if ui.add(image).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Open the picture").clicked() {
                acts.push(Act::Open(path.display().to_string()));
            }
            if !caption.is_empty() {
                words(ui, caption, 12.0 * k, now().faint);
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0 * k;
                let saved = egui::Id::unique(("picture saved", path));
                let word = ui.data(|data| data.get_temp::<String>(saved)).unwrap_or("Download".into());
                if look::button(ui, &word, false, 0.9 * k).on_hover_text("Saves a copy where you want").clicked() {
                    crate::media::download(ui.ctx(), path, saved);
                }
                if look::button(ui, "Put on the canvas", false, 0.9 * k).clicked() {
                    acts.push(Act::Media(path.to_path_buf()));
                }
            });
        }
        None => words(ui, &format!("There is no picture at {}", short(&path.display().to_string())), 12.0 * k, now().faint),
    }
}

/// A row that opens when you click it.
fn fold(ui: &mut Ui, at: usize, open: &mut std::collections::HashSet<usize>, title: &str, detail: &str, k: f32, inside: impl FnOnce(&mut Ui)) {
    let look = now();
    let is_open = open.contains(&at);
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0 * k), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, is_open, title));
    let (warm, pressed) = (look::warm(ui, &response), look::pressed(ui, &response));
    let color = mix(mix(look.faint, look.dim, 0.6), look.text, warm);
    look::lively(ui.painter(), pos2(rect.left() + 5.0 * k, rect.center().y), 11.0 * k, if is_open { Icon::Down } else { Icon::Right }, color, warm, pressed);
    let name = ui.painter().layout_no_wrap(title.into(), text(12.5 * k), color);
    let after = rect.left() + 18.0 * k + name.size().x + 8.0 * k;
    ui.painter().galley(pos2(rect.left() + 18.0 * k, rect.center().y - name.size().y / 2.0), name, color);
    if !is_open {
        let galley = ui.painter().layout_job(cut_job(detail, text(12.5 * k), look.faint, (rect.right() - after).max(0.0)));
        ui.painter().galley(pos2(after, rect.center().y - galley.size().y / 2.0), galley, look.faint);
    }
    if response.clicked() && !open.remove(&at) {
        open.insert(at);
    }
    if is_open {
        ui.horizontal(|ui| {
            ui.add_space(18.0 * k);
            ui.vertical(inside);
        });
    }
}

pub fn past(name: &str) -> &str {
    match name {
        "Run" => "Ran",
        "Search" => "Searched",
        "Edit" => "Edited",
        "Write" => "Wrote",
        "Ask" => "Asked",
        name => name,
    }
}

/// "Read 3, Ran 2", and each step with what came out of it when you open it.
fn tools(ui: &mut Ui, at: usize, parts: &[Part], open: &mut std::collections::HashSet<usize>, k: f32) {
    let look = now();
    let mut counts: Vec<(&str, usize)> = Vec::new();
    let mut failed = 0;
    for part in parts {
        if let Part::Tool { title, step, .. } = part {
            match counts.iter_mut().find(|(name, _)| name == title) {
                Some((_, count)) => *count += 1,
                None => counts.push((title, 1)),
            }
            failed += usize::from(*step == Step::Failed);
        }
    }
    let title = counts.iter().map(|(name, count)| format!("{} {count}", past(name))).collect::<Vec<_>>().join("  ·  ");
    let detail = if failed > 0 { format!("{failed} didn't work") } else { String::new() };
    fold(ui, at, open, &title, &detail, k, |ui| {
        for part in parts {
            let Part::Tool { title, detail, output, step, .. } = part else { continue };
            let color = match step {
                Step::Failed => RED,
                Step::Doing => look.text,
                _ => look.dim,
            };
            ui.add(egui::Label::new(RichText::new(format!("{title}  {detail}")).font(mono(12.0 * k)).color(color)).wrap());
            if !output.trim().is_empty() {
                code(ui, "", output, k, 14);
            }
        }
    });
}

/// Letters of the same width in a box. Long ones are cut after `most` lines.
fn code(ui: &mut Ui, language: &str, source: &str, k: f32, most: usize) {
    let look = now();
    let count = source.lines().count();
    let mut shown = source.lines().take(most).map(|line| if line.len() > 2000 { line.chars().take(2000).collect() } else { line.replace('\t', "    ") }).collect::<Vec<String>>().join("\n");
    if count > most {
        shown += &format!("\n… {} more lines", count - most);
    }
    let response = egui::Frame::new().fill(look.side).corner_radius(9.0 * k).inner_margin(egui::Margin::symmetric((11.0 * k) as i8, (8.0 * k) as i8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        egui::ScrollArea::horizontal().id_salt("code").auto_shrink([false, true]).show(ui, |ui| {
            ui.add(egui::Label::new(RichText::new(&shown).font(mono(12.0 * k)).color(mix(look.dim, look.text, 0.55))).extend());
        });
    });
    if !language.is_empty() && language != "table" {
        let rect = response.response.rect;
        let spot = Rect::from_min_size(pos2(rect.right() - 50.0 * k, rect.top() + 4.0 * k), vec2(46.0, 20.0) * k);
        let copy = ui.interact(spot, ui.id().with(("copy", rect.top() as i32)), Sense::click());
        if ui.rect_contains_pointer(rect) {
            ui.painter().text(spot.right_center() - vec2(4.0 * k, 0.0), egui::Align2::RIGHT_CENTER, "Copy", bold(11.5 * k), if copy.hovered() { look.text } else { look.dim });
        }
        if copy.clicked() {
            ui.ctx().copy_text(source.to_string());
        }
    }
}

pub fn markdown(ui: &mut Ui, source: &str, k: f32, pictures: &mut Pictures, acts: &mut Vec<Act>) {
    let look = now();
    let mut before_item = false;
    for (at, block) in look::blocks(source).into_iter().enumerate() {
        let item = matches!(block, Block::Item { .. });
        if at > 0 && item && before_item {
            ui.add_space(-4.0 * k);
        }
        before_item = item;
        ui.push_id(at, |ui| match block {
            Block::Text(text) => rich(ui, &text, 14.0 * k, look.text, acts),
            Block::Heading(text) => {
                ui.add_space(3.0 * k);
                rich(ui, &format!("**{}**", text.replace("**", "")), 16.5 * k, look.text, acts);
            }
            Block::Item { mark, deep, text } => {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 7.0 * k;
                    ui.add_space((4.0 + 16.0 * deep.min(6) as f32) * k);
                    rich(ui, &mark, 14.0 * k, look.dim, acts);
                    ui.vertical(|ui| rich(ui, &text, 14.0 * k, look.text, acts));
                });
            }
            Block::Code { language, text } => code(ui, &language, &text, k, 400),
            Block::Quote(text) => rich(ui, &text, 14.0 * k, look.dim, acts),
            Block::Picture { path, caption } => picture(ui, Path::new(&path), &caption, k, pictures, acts),
            Block::Line => {
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0 * k), Sense::hover());
                ui.painter().hline(rect.x_range(), rect.center().y, Stroke::new(1.0, look.line));
            }
        });
    }
}

fn rich(ui: &mut Ui, source: &str, size: f32, color: Color32, acts: &mut Vec<Act>) {
    let (job, links) = look::inline(source, size, color, ui.available_width());
    let galley = ui.painter().layout_job(job);
    let response = ui.add(egui::Label::new(galley.clone()).selectable(true).sense(if links.is_empty() { Sense::hover() } else { Sense::click() }));
    if links.is_empty() {
        return;
    }
    let link = response.hover_pos().map(|pos| galley.cursor_from_pos(pos - response.rect.min).index.0).and_then(|at| links.iter().find(|(range, _)| range.contains(&at)));
    if let Some((_, place)) = link {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        if response.clicked() {
            acts.push(Act::Open(place.clone()));
        }
    }
}

/// What an AI wants to do, with the buttons to allow it or not.
pub fn approval_box(ui: &mut Ui, approval: &Approval, k: f32, waiting: usize, most: f32, acts: &mut Vec<Act>) {
    let look = now();
    let (name, what) = approve::title(approval);
    egui::Frame::new().fill(look.raised).corner_radius(12.0 * k).inner_margin(egui::Margin::same((14.0 * k) as i8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(RichText::new(name).font(bold(14.0 * k)).color(look.text));
            if waiting > 1 {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(RichText::new(format!("{} more after this", waiting - 1)).font(text(12.0 * k)).color(look.faint)));
            }
        });
        if !what.is_empty() {
            ui.add(egui::Label::new(RichText::new(what).font(text(12.5 * k)).color(look.dim)).truncate());
        }
        let rows = approve::rows(approval);
        if !rows.is_empty() {
            let place = ui.id().with(("change", &approval.id));
            let area = roll(ui, place, k, true, egui::ScrollArea::both().id_salt(("change", &approval.id)).max_height(most).auto_shrink([false, true]));
            let drawn = area.show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 1.0 * k;
                for (mark, line) in rows.iter().take(3000) {
                    let (sign, color) = match mark {
                        Mark::Added => ("+ ", GREEN),
                        Mark::Removed => ("- ", RED),
                        Mark::Same => ("  ", look.dim),
                        Mark::File => ("", look.text),
                        Mark::Command => ("", look.text),
                    };
                    ui.add(egui::Label::new(RichText::new(format!("{sign}{}", line.replace('\t', "    "))).font(mono(12.0 * k)).color(color)).extend());
                }
            });
            rolled(ui, place, k, false, &drawn);
        }
        ui.add_space(2.0 * k);
        ui.horizontal(|ui| {
            if look::button(ui, "Yes", true, k).clicked() {
                acts.push(Act::Allow(approval.id.clone()));
            }
            // Access to your screen or a folder is asked for one at a time, always.
            if !["Folder", "Screen", "Helper"].contains(&approval.tool.as_str()) && look::button(ui, "Yes to all", false, k).clicked() {
                acts.push(Act::AllowAll(approval.id.clone()));
            }
            if look::button(ui, "No", false, k).clicked() {
                acts.push(Act::Refuse(approval.id.clone()));
            }
        });
    });
}

/// A question of the AI, with answers to pick from.
fn questions(ui: &mut Ui, card: &mut Card, k: f32, acts: &mut Vec<Act>) {
    let look = now();
    let Some(question) = card.live.questions.front_mut() else { return };
    egui::Frame::new().fill(look.raised).corner_radius(12.0 * k).inner_margin(egui::Margin::same((12.0 * k) as i8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        for ask in &mut question.asks {
            words(ui, &ask.text, 14.0 * k, look.text);
            for (at, (answer, means)) in ask.options.iter().enumerate() {
                let picked = ask.picked.contains(&at);
                let mut line = egui::text::LayoutJob::default();
                line.append(answer, 0.0, egui::TextFormat::simple(if picked { bold(13.0 * k) } else { text(13.0 * k) }, if picked { look.text } else { look.dim }));
                line.append(means, 8.0 * k, egui::TextFormat::simple(text(12.0 * k), look.faint));
                if ui.add(egui::Label::new(line).truncate().selectable(false).sense(Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    match (picked, ask.many) {
                        (true, _) => ask.picked.retain(|other| *other != at),
                        (false, true) => ask.picked.push(at),
                        (false, false) => ask.picked = vec![at],
                    }
                }
            }
        }
        let ready = question.asks.iter().all(|ask| !ask.picked.is_empty());
        ui.add_enabled_ui(ready, |ui| {
            if look::button(ui, "Answer", ready, k).clicked() {
                acts.push(Act::Answered);
            }
        });
    });
}

/// The box you type in. Model, effort and pictures are behind one small word under it.
fn input(ui: &mut Ui, card: &mut Card, shown: &mut Shown, acts: &mut Vec<Act>) {
    let (k, look) = (shown.k, now());
    let id = egui::Id::unique(("input", card.id));
    let focused = ui.memory(|memory| memory.has_focus(id));
    let command = card.kind == Kind::Command;
    let margin = egui::Margin { left: (14.0 * k) as i8, right: (12.0 * k) as i8, top: (12.0 * k) as i8, bottom: ((if command { 11.0 } else { 8.0 }) * k) as i8 };
    // Arrow up in an empty box brings your last message back.
    if focused && !command && card.text.is_empty() && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp))
        && let Some(last) = card.last_words()
    {
        card.text = last;
    }
    egui::Frame::new().fill(look.raised).corner_radius(12.0 * k).inner_margin(margin).show(ui, |ui| {
        ui.set_width(ui.available_width());
        if !card.live.images.is_empty() {
            let mut gone = None;
            ui.horizontal_wrapped(|ui| {
                for (at, path) in card.live.images.iter().enumerate() {
                    let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                    icon(ui.painter(), ui.cursor().left_center() + vec2(7.0 * k, 0.0), 13.0 * k, Icon::Image, look.dim);
                    ui.add_space(16.0 * k);
                    if ui.add(egui::Label::new(RichText::new(name).font(text(12.0 * k)).color(look.dim)).sense(Sense::click())).on_hover_text("Click to take it off").clicked() {
                        gone = Some(at);
                    }
                }
            });
            gone.map(|at| card.live.images.remove(at));
        }
        let hint = match () {
            _ if command => "Type a command".to_string(),
            _ if card.live.since.is_some() => "Write the next message, it waits in line".into(),
            _ => format!("Ask {}...", shown.ai.map_or(card.name.as_str(), |ai| &ai.name)),
        };
        let font = if command { mono(13.0 * k) } else { text(14.5 * k) };
        let place = ui.id().with("typed so far");
        let area = roll(ui, place, k, shown.scrolls, egui::ScrollArea::vertical().id_salt("typed").max_height(150.0 * k));
        let drawn = area.show(ui, |ui| {
            ui.add(
                TextEdit::multiline(&mut card.text)
                    .id(id)
                    .font(font.clone())
                    .frame(egui::Frame::NONE)
                    .margin(egui::Margin::ZERO)
                    .desired_rows(if command { 1 } else { 2 })
                    .desired_width(f32::INFINITY)
                    .hint_text(RichText::new(hint).font(font).color(look.faint))
                    // Enter sends, Shift+Enter makes a new line.
                    .return_key(egui::KeyboardShortcut::new(egui::Modifiers::SHIFT, egui::Key::Enter)),
            );
        });
        rolled(ui, place, k, false, &drawn);
        // The commands and skills that fit what you typed.
        if let Some(typed) = card.text.strip_prefix('/').filter(|typed| focused && !typed.contains(char::is_whitespace)).map(str::to_lowercase) {
            let fits: Vec<_> = card.live.commands.iter().filter(|(name, _)| name.to_lowercase().contains(&typed)).take(6).cloned().collect();
            for (name, what) in fits {
                let mut line = egui::text::LayoutJob::default();
                line.append(&format!("/{name}"), 0.0, egui::TextFormat::simple(bold(12.5 * k), look.text));
                line.append(&what, 10.0 * k, egui::TextFormat::simple(text(12.0 * k), look.faint));
                if ui.add(egui::Label::new(line).truncate().selectable(false).sense(Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    card.text = format!("/{name} ");
                    ui.memory_mut(|memory| memory.request_focus(id));
                }
            }
        }
        if focused && ui.input(|input| input.key_pressed(egui::Key::Enter) && !input.modifiers.shift) {
            acts.push(Act::Send);
            if ui.input(|input| input.modifiers.command) && card.live.since.is_some() && !card.text.trim().is_empty() {
                acts.push(Act::SendNow(card.live.queue.len()));
            }
        }
        if command {
            return;
        }
        ui.horizontal(|ui| {
            ui.set_height(26.0 * k);
            let models = &card.live.models;
            let model = models.iter().find(|model| model.id == card.model).or(models.first());
            let name = model.map_or("Default", |model| &model.name).to_string();
            if let Some(usage) = shown.usage.filter(|usage| !usage.windows.is_empty()) {
                usage_ring(ui, usage, k, acts);
            }
            let (effort, efforts) = (card.effort(), model.map(|model| model.efforts.clone()).unwrap_or_default());
            let response = word(ui, &name, Icon::Down, k);
            egui::Popup::menu(&response).show(|ui| {
                ui.set_width(236.0);
                ui.spacing_mut().item_spacing.y = 2.0;
                let now = model.map(|model| &model.id);
                let (main, older) = crate::ai::newest(models);
                let mut row = |ui: &mut Ui, other: &crate::ai::Model| {
                    if look::menu_row(ui, look::Sign::None, &other.name, "", Some(&other.id) == now).clicked() {
                        acts.push(Act::PickModel(other.id.clone()));
                        ui.close();
                    }
                };
                main.iter().for_each(|other| row(ui, other));
                // An older one that you picked stays in sight.
                older.iter().filter(|other| Some(&other.id) == now).for_each(|other| row(ui, other));
                if !older.is_empty() {
                    let more = look::row_with(ui, look::Sign::Icon(Icon::More), "More models", "", false, Some(Icon::Right));
                    egui::containers::menu::SubMenu::new().show(ui, &more, |ui| {
                        ui.set_width(190.0);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        egui::ScrollArea::vertical().max_height(330.0).show(ui, |ui| older.iter().for_each(|other| row(ui, other)));
                    });
                }
                ui.separator();
                if !efforts.is_empty() {
                    // Codex calls it reasoning, and always has one. Auto is the same as Medium there.
                    let codex = card.ai == "codex";
                    let effort = if codex && effort == AUTO { "medium".to_string() } else { effort };
                    let ultra = (card.ai == "claude").then_some(card.ultra);
                    let shown = if ultra == Some(true) { format!("{} + Ultracode", effort_name(&effort)) } else { effort_name(&effort).to_string() };
                    let row = look::row_with(ui, look::Sign::Icon(Icon::Chart), if codex { "Reasoning" } else { "Effort" }, &shown, false, Some(Icon::Right));
                    egui::containers::menu::SubMenu::new().show(ui, &row, |ui| if codex { reasoning_list(ui, &efforts, &effort, acts) } else { effort_list(ui, &efforts, &effort, ultra, acts) });
                }
                let row = look::row_with(ui, look::Sign::Icon(Icon::Lock), "Permissions", card.rights.name(), false, Some(Icon::Right));
                egui::containers::menu::SubMenu::new().show(ui, &row, |ui| rights_list(ui, card.rights, acts));
                // In the middle of a chat Velora asks first: another AI has to read all of it.
                let row = look::row_with(ui, shown.ai.map_or(look::Sign::Icon(Icon::Chip), |ai| look::ai_sign(&ai.key)), "AI", shown.ai.map_or("", |ai| &ai.name), false, Some(Icon::Right));
                egui::containers::menu::SubMenu::new().show(ui, &row, |ui| ai_list(ui, shown, &card.ai, acts));
            });
            // Always in sight when it doesn't ask for everything.
            if card.rights != Rights::Ask {
                let response = word(ui, card.rights.name(), card.rights.icon(), k).on_hover_text(card.rights.about());
                egui::Popup::menu(&response).show(|ui| rights_list(ui, card.rights, acts));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let busy = card.live.since.is_some();
                {
                    let ready = !card.text.trim().is_empty() || !card.live.images.is_empty();
                    let hint = if busy { "Stop (Esc twice)" } else { "Send (Enter)" };
                    let (rect, response) = ui.allocate_exact_size(Vec2::splat(28.0 * k), Sense::click());
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, busy || ready, hint));
                    let (warm, pressed) = (look::warm(ui, &response), look::pressed(ui, &response));
                    // Cream when it can do something.
                    let (fill, sign) = if busy || ready { (mix(look.main, Color32::WHITE, 0.4 * warm), look.side) } else { (mix(look.raised, look.text, 0.06), look.faint) };
                    ui.painter().circle_filled(rect.center(), rect.width() / 2.0 + if busy || ready { (1.2 * warm - 2.4 * pressed) * k } else { 0.0 }, fill);
                    look::lively(ui.painter(), rect.center(), 14.0 * k, if busy { Icon::Stop } else { Icon::Send }, sign, if busy || ready { warm } else { 0.0 }, pressed);
                    if response.on_hover_text(hint).clicked() {
                        if busy || ready {
                            acts.push(if busy { Act::Stop } else { Act::Send });
                        }
                    }
                    if ready {
                        crate::later::button(ui, shown.usage, k, acts);
                    }
                }
            });
        });
    });
}

/// A quiet word with a small arrow, that opens a menu.
fn usage_ring(ui: &mut Ui, usage: &crate::usage::Usage, k: f32, acts: &mut Vec<Act>) {
    let look = now();
    let Some(window) = usage.fuller() else { return };
    let used = window.used;
    let (rect, response) = ui.allocate_exact_size(vec2(20.0, 24.0) * k, Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Usage"));
    let middle = pos2(rect.left() + 8.0 * k, rect.center().y);
    crate::usage::ring(ui, middle, if response.hovered() { 7.4 } else { 6.8 } * k, 2.2 * k, used, crate::usage::color(used));
    let response = response.on_hover_text(format!("{}: {used:.0}% used", window.name)).on_hover_cursor(egui::CursorIcon::PointingHand);
    egui::Popup::menu(&response).show(|ui| {
        ui.set_width(230.0);
        ui.spacing_mut().item_spacing.y = 5.0;
        if !usage.plan.is_empty() {
            ui.label(RichText::new(format!("{} plan", usage.plan)).font(text(11.5)).color(look.faint));
        }
        for window in &usage.windows {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&window.name).font(text(12.5)).color(look.text));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(RichText::new(format!("{:.0}%", window.used)).font(text(12.0)).color(look.dim)));
            });
            let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 5.0), Sense::hover());
            crate::usage::bar(ui, line, window.used, crate::usage::color(window.used));
        }
        ui.add_space(2.0);
        if look::menu_row(ui, look::Sign::Icon(Icon::Chart), "All plans and limits", "", false).clicked() {
            acts.push(Act::Plans);
            ui.close();
        }
    });
}

/// Codex: how long it thinks, each with a word about it.
fn reasoning_list(ui: &mut Ui, efforts: &[String], picked: &str, acts: &mut Vec<Act>) {
    ui.set_width(230.0);
    ui.spacing_mut().item_spacing.y = 2.0;
    for effort in efforts {
        let about = match effort.as_str() {
            "none" | "minimal" => "Fastest",
            "low" => "Fast answers",
            "medium" => "Every day",
            "high" => "Hard problems",
            "xhigh" => "Harder ones",
            "max" => "The hardest",
            _ => "",
        };
        if look::menu_row(ui, look::Sign::None, effort_name(effort), about, effort == picked).clicked() {
            acts.push(Act::PickEffort(effort.clone()));
            ui.close();
        }
    }
}

fn effort_list(ui: &mut Ui, efforts: &[String], picked: &str, ultra: Option<bool>, acts: &mut Vec<Act>) {
    ui.set_width(200.0);
    ui.spacing_mut().item_spacing.y = 2.0;
    for effort in std::iter::once(AUTO).chain(efforts.iter().map(String::as_str)) {
        if look::menu_row(ui, look::Sign::None, effort_name(effort), "", effort == picked).clicked() {
            acts.push(Act::PickEffort(effort.to_string()));
            ui.close();
        }
    }
    if let Some(mut on) = ultra {
        ui.separator();
        let about = "Claude splits big work between many helpers, with any effort. It uses much more of your limit.";
        ui.horizontal(|ui| {
            ui.add_space(9.0);
            ui.label(RichText::new("Ultracode").font(text(13.5)).color(now().text)).on_hover_text(about);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(8.0);
                if crate::pages::switch(ui, "Ultracode", &mut on) {
                    acts.push(Act::Ultra(on));
                }
            });
        });
        ui.horizontal(|ui| {
            ui.add_space(9.0);
            ui.label(RichText::new("Uses much more of your limit").font(text(11.5)).color(now().faint));
        });
        ui.add_space(3.0);
    }
}

fn effort_name(effort: &str) -> &str {
    match effort {
        AUTO => "Auto",
        "minimal" => "Minimal",
        "low" => "Low",
        "medium" => "Medium",
        "high" => "High",
        "xhigh" => "Extra high",
        "max" => "Max",
        other => other,
    }
}

fn rights_list(ui: &mut Ui, picked: Rights, acts: &mut Vec<Act>) {
    ui.set_width(180.0);
    ui.spacing_mut().item_spacing.y = 2.0;
    for rights in Rights::ALL {
        if look::menu_row(ui, look::Sign::Icon(rights.icon()), rights.name(), "", rights == picked).on_hover_text(rights.about()).clicked() {
            if rights != picked {
                acts.push(Act::PickRights(rights));
            }
            ui.close();
        }
    }
}

/// The AIs that are here, then a few well-known ones you can get. The page behind the last row has all of them.
fn ai_list(ui: &mut Ui, shown: &Shown, picked: &str, acts: &mut Vec<Act>) {
    const KNOWN: [&str; 6] = ["claude", "codex", "gemini", "grok", "copilot", "cursor"];
    ui.set_width(190.0);
    ui.spacing_mut().item_spacing.y = 2.0;
    egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
        for (key, name, _) in shown.others {
            if look::menu_row(ui, look::ai_sign(key), name, "", key == picked).clicked() {
                acts.push(Act::PickAi(key.clone()));
                ui.close();
            }
        }
        let missing: Vec<&Ai> = shown.all.iter().filter(|ai| KNOWN.contains(&ai.key.as_str()) && !shown.others.iter().any(|(key, ..)| *key == ai.key)).collect();
        if !missing.is_empty() && !shown.others.is_empty() {
            ui.separator();
        }
        for ai in missing {
            if look::menu_row(ui, look::ai_sign(&ai.key), &ai.name, "Get it", false).on_hover_text("Opens its website. Install it, sign in once, and it is ready here.").clicked() {
                crate::chat::open_web(&ai.site);
                ui.close();
            }
        }
    });
    ui.separator();
    if look::menu_row(ui, look::Sign::Icon(Icon::Plug), "Connect more AIs", "", false).clicked() {
        acts.push(Act::MoreAis);
        ui.close();
    }
}

fn word(ui: &mut Ui, words: &str, sign: Icon, k: f32) -> egui::Response {
    let look = now();
    let galley = ui.painter().layout_job(cut_job(words, text(12.5 * k), look.dim, (ui.available_width() - 96.0 * k).clamp(10.0, 220.0 * k)));
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 22.0 * k, 24.0 * k), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, words));
    let (warm, pressed) = (look::warm(ui, &response), look::pressed(ui, &response));
    if warm > 0.0 {
        ui.painter().rect_filled(Rect::from_min_max(rect.min - vec2(7.0 * k, 0.0), rect.max), 7.0 * k, mix(look.raised, look.text, 0.07).gamma_multiply(warm));
    }
    look::lively(ui.painter(), pos2(rect.right() - 12.0 * k, rect.center().y), if sign == Icon::Down { 10.0 } else { 13.0 } * k, sign, mix(look.faint, look.text, warm), warm, pressed);
    ui.painter().galley(pos2(rect.left(), rect.center().y - galley.size().y / 2.0), galley, look.dim);
    response
}

/// The frame of a card. The one you picked has two rings.
pub fn frame(ui: &Ui, rect: Rect, card: &Card, picked: bool, k: f32) {
    let look = now();
    // Velora's own colours, unless you gave this one another.
    let glow = if card.tint > 0 { look::glow_of(look::TINTS[(card.tint - 1) % look::TINTS.len()]) } else { look.glow };
    let round = 14.0 * k;
    if picked && card.thin == 0.0 {
        let blur = |size: f32| (size * k).min(200.0) as u8;
        let dark = egui::Shadow { offset: [0, (12.0 * k).min(100.0) as i8], blur: blur(38.0), spread: 0, color: Color32::from_black_alpha(130) };
        ui.painter().add(dark.as_shape(rect, round));
    }
    ui.painter().rect_filled(rect, round, look.card.gamma_multiply(1.0 - card.thin.clamp(0.0, 0.8)));
    if picked {
        // Two thin rings: a dark one outside, a bright one inside.
        let (dark, bright) = ((2.0 * k).clamp(1.0, 3.0), (1.25 * k).clamp(1.0, 2.0));
        look::ring(ui.painter(), rect.expand(dark / 2.0), round + dark / 2.0, dark, glow.map(|color| mix(look.back, color, 0.42)));
        look::ring(ui.painter(), rect.shrink(bright / 2.0), round - bright / 2.0, bright, glow);
    } else {
        let edge = if card.needs_you() { mix(look.line, look.text, 0.5) } else { look.line };
        ui.painter().rect_stroke(rect, round, Stroke::new(1.0, edge), StrokeKind::Inside);
    }
}
