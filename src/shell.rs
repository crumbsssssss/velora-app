//! Everything around the canvas: the sidebar with your folders, the tabs at the top, and the page with what the
//! AIs are doing.

use eframe::egui::{self, Align, Align2, Color32, CursorIcon, Id, Layout, Rect, RichText, Sense, Stroke, Ui, Vec2, pos2, vec2};

use crate::app::Velora;
use crate::card::{self, Rename, Shown};
use crate::pages::Page;
use crate::look::{self, Icon, RED, Sign, bold, icon, icon_button, menu_row, mix, now, text};
use crate::space::{Canvas, Folder, Kind, Part};

/// Something you did in the sidebar or with a tab. It is done after everything is drawn.
enum Do {
    Open(u64),
    Show(u64, u64), // a card on a canvas
    Fold(u64),
    Rename(u64, bool),
    Name(u64, String),
    Move(u64, Option<u64>),
    NewFolder(Option<u64>),
    NewCanvas(Option<u64>),
    NewChat(String, Option<u64>),
    NewTab(Kind), // a terminal or a note that fills the window
    RemoveFolder(u64),
    Delete(u64),
    Share(u64),
    OpenShared,
    CloseTab(u64),
}

/// What you drag in the sidebar: a chat, a canvas or a folder.
struct Dragged(u64);

struct Row<'a> {
    id: u64,
    deep: usize,
    name: &'a str,
    sign: Icon,
    right: &'a str,
    open: bool,
    dot: Option<Color32>,
}

impl Velora {
    pub fn sidebar(&mut self, ui: &mut Ui) {
        let look = now();
        let mut todo = Vec::new();
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.horizontal(|ui| {
            ui.set_height(30.0);
            ui.add_space(6.0);
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
            look::pet(ui, rect, &response);
            ui.label(RichText::new("Velora").font(look::title(15.5)).color(look.text));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon_button(ui, Icon::Sidebar, 26.0, "Hide the sidebar (Ctrl+B)").clicked() {
                    self.saved.sidebar = false;
                }
            });
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width() - 96.0, 28.0), Sense::hover());
            ui.painter().rect(rect, 7.0, mix(look.side, look.text, 0.03), Stroke::new(1.0, look.line), egui::StrokeKind::Inside);
            icon(ui.painter(), pos2(rect.left() + 15.0, rect.center().y), 13.0, Icon::Search, look.faint);
            let inner = Rect::from_min_max(pos2(rect.left() + 28.0, rect.top()), rect.max - vec2(6.0, 0.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(Layout::left_to_right(Align::Center)));
            let search = child.add(egui::TextEdit::singleline(&mut self.search).id(Id::unique("search")).frame(egui::Frame::NONE).margin(egui::Margin::ZERO).font(text(13.0)).desired_width(inner.width()).hint_text(RichText::new("Search").font(text(13.0)).color(look.faint)));
            if search.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                self.search.clear();
            }
            ui.add_space(4.0);
            let new = icon_button(ui, Icon::Plus, 28.0, "New chat or canvas");
            egui::Popup::menu(&new).show(|ui| {
                self.new_rows(ui, None, &mut todo);
                ui.separator();
                self.widget_rows(ui, false);
            });
            if icon_button(ui, Icon::Folder, 28.0, "New folder").clicked() {
                todo.push(Do::NewFolder(None));
            }
            if icon_button(ui, Icon::Fold, 28.0, "Fold or open all folders").clicked() {
                let open = !self.saved.folders.iter().any(|folder| folder.open);
                self.saved.folders.iter_mut().for_each(|folder| folder.open = open);
            }
        });
        ui.add_space(6.0);
        let waiting: Vec<_> = self.saved.canvases.iter().flat_map(|canvas| canvas.cards.iter().map(move |card| (canvas, card))).filter(|(_, card)| card.kind != Kind::Agent && (card.needs_you() || card.busy())).map(|(canvas, card)| (canvas.id, card.id, card.name.clone(), card.needs_you(), self.color(card))).take(4).collect();
        // Where something goes on, that is now the last place you worked.
        let time = chrono::Utc::now().timestamp();
        self.saved.canvases.iter_mut().filter(|canvas| canvas.cards.iter().any(|card| card.busy())).for_each(|canvas| canvas.used = time);
        let open = self.canvas().id;
        let mut recent: Vec<(u64, String, Option<Kind>, i64)> = self.saved.canvases.iter().filter(|canvas| canvas.used > 0 && canvas.id != open && !waiting.iter().any(|row| row.0 == canvas.id)).map(|canvas| (canvas.id, canvas.title().to_string(), canvas.only(), canvas.used)).collect();
        recent.sort_by_key(|row| -row.3);
        recent.truncate(4usize.saturating_sub(waiting.len()).min(3));
        let rows = waiting.len() + recent.len();
        let widgets = self.side_high().min(ui.available_height() * 0.5);
        let below = 56.0 + widgets + if rows == 0 { 0.0 } else { 34.0 } + if self.saved.less { 0.0 } else { 31.0 * rows as f32 };
        let list = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), (ui.available_height() - below).max(80.0)));
        let free = ui.interact(list, Id::unique("free place"), Sense::click());
        ui.scope_builder(egui::UiBuilder::new().max_rect(list), |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let find = self.search.trim().to_lowercase();
                if !find.is_empty() && menu_row(ui, Sign::Icon(Icon::Search), "Search every message", "Ctrl+F", false).clicked() {
                    self.open_search(self.search.trim().to_string());
                }
                if find.is_empty() { self.tree(ui, None, 0, &mut todo) } else { self.found(ui, &find, &mut todo) }
            });
        });
        ui.advance_cursor_after_rect(list);
        // Dropped next to the folders: out of its folder.
        if let Some(dragged) = free.dnd_release_payload::<Dragged>() {
            todo.push(Do::Move(dragged.0, None));
        }
        free.context_menu(|ui| {
            self.new_rows(ui, None, &mut todo);
            ui.separator();
            self.widget_rows(ui, false);
        });
        if widgets > 0.0 {
            let room = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), widgets));
            ui.scope_builder(egui::UiBuilder::new().max_rect(room), |ui| egui::ScrollArea::vertical().id_salt("side widgets").auto_shrink([false, false]).show(ui, |ui| self.widgets(ui, false)));
            ui.advance_cursor_after_rect(room);
        }
        if rows > 0 {
            ui.add_space(6.0);
            let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Continue"));
            let words = ui.painter().text(pos2(rect.left() + 8.0, rect.center().y), Align2::LEFT_CENTER, "Continue", text(12.0), if response.hovered() { look.text } else { look.faint });
            ui.painter().hline(words.right() + 8.0..=rect.right() - 26.0, rect.center().y, Stroke::new(1.0, look.line));
            icon(ui.painter(), pos2(rect.right() - 13.0, rect.center().y), 11.0, if self.saved.less { Icon::Down } else { Icon::Up }, look.dim);
            if response.clicked() {
                self.saved.less = !self.saved.less;
            }
        }
        if !self.saved.less {
            for (canvas, id, name, needs, _) in &waiting {
                let row = Row { id: *id, deep: 0, name, sign: Icon::Chat, right: if *needs { "needs you" } else { "" }, open: false, dot: Some(if *needs { look.text } else { mix(look.faint, look.text, 0.3) }) };
                if self.row(ui, "now", row, &mut Vec::new()).clicked() {
                    todo.push(Do::Show(*canvas, *id));
                }
            }
            for (id, name, only, used) in &recent {
                let ago = ago(time - used);
                let row = Row { id: *id, deep: 0, name, sign: kind_words(*only).0, right: &ago, open: false, dot: None };
                if self.row(ui, "now", row, &mut Vec::new()).clicked() {
                    todo.push(Do::Open(*id));
                }
            }
        }
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.allocate_ui_with_layout(vec2(ui.available_width(), 32.0), Layout::left_to_right(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                self.you_button(ui);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, Icon::Gear, 28.0, "Settings (Ctrl+,)").clicked() {
                        self.open_page(Page::General, 0);
                    }
                    if icon_button(ui, Icon::Help, 28.0, "Help").clicked() {
                        self.open_page(Page::Help, 0);
                    }
                    if icon_button(ui, Icon::Layers, 28.0, "Skills and plugins").clicked() {
                        self.toggle_store();
                    }
                });
            });
        });
        let ctx = ui.ctx().clone();
        todo.into_iter().for_each(|what| self.carry_out(what, &ctx));
    }

    /// The rows to make something new.
    fn new_rows(&self, ui: &mut Ui, folder: Option<u64>, todo: &mut Vec<Do>) {
        ui.set_min_width(180.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        for ai in self.ais.iter().filter(|ai| self.here.contains(&ai.key)) {
            if menu_row(ui, look::ai_sign(&ai.key), &format!("{} chat", ai.name), "", false).clicked() {
                todo.push(Do::NewChat(ai.key.clone(), folder));
                ui.close();
            }
        }
        ui.separator();
        if menu_row(ui, Sign::Icon(Icon::Tidy), "Canvas", "", false).clicked() {
            todo.push(Do::NewCanvas(folder));
            ui.close();
        }
        if menu_row(ui, Sign::Icon(Icon::Folder), "Folder", "", false).clicked() {
            todo.push(Do::NewFolder(folder));
            ui.close();
        }
        if menu_row(ui, Sign::Icon(Icon::Send), "Open a shared file", "", false).on_hover_text("A canvas or a chat that somebody sent you. You can also drop the file on Velora").clicked() {
            todo.push(Do::OpenShared);
            ui.close();
        }
    }

    /// The folders, and what is in them.
    fn tree(&mut self, ui: &mut Ui, parent: Option<u64>, deep: usize, todo: &mut Vec<Do>) {
        if deep > 12 {
            return;
        }
        let folders: Vec<Folder> = self.saved.folders.iter().filter(|folder| folder.parent == parent).cloned().collect();
        for folder in folders {
            let row = Row { id: folder.id, deep, name: &folder.name, sign: if folder.open { Icon::Down } else { Icon::Right }, right: "", open: false, dot: None };
            let response = self.row(ui, "tree", row, todo);
            if response.clicked() {
                todo.push(Do::Fold(folder.id));
            }
            if let Some(dragged) = response.dnd_release_payload::<Dragged>() {
                todo.push(Do::Move(dragged.0, Some(folder.id)));
            }
            response.context_menu(|ui| {
                self.new_rows(ui, Some(folder.id), todo);
                ui.separator();
                if menu_row(ui, Sign::Icon(Icon::Pencil), "Rename", "", false).clicked() {
                    todo.push(Do::Rename(folder.id, false));
                    ui.close();
                }
                if menu_row(ui, Sign::Icon(Icon::Close), "Remove the folder", "", false).on_hover_text("Your chats in it stay").clicked() {
                    todo.push(Do::RemoveFolder(folder.id));
                    ui.close();
                }
            });
            if folder.open {
                self.tree(ui, Some(folder.id), deep + 1, todo);
            }
        }
        let canvases: Vec<(u64, String, Option<Kind>, Option<Color32>)> = self.saved.canvases.iter().filter(|canvas| canvas.folder == parent).map(|canvas| (canvas.id, canvas.title().to_string(), canvas.only(), self.dot(canvas))).collect();
        for (id, name, only, dot) in canvases {
            let (sign, right) = kind_words(only);
            let row = Row { id, deep, name: &name, sign, right, open: !self.home && self.saved.canvases[self.saved.open].id == id, dot };
            let response = self.row(ui, "tree", row, todo);
            if response.clicked() {
                todo.push(Do::Open(id));
            }
            if let Some(dragged) = response.dnd_release_payload::<Dragged>() {
                todo.push(Do::Move(dragged.0, parent));
            }
            response.context_menu(|ui| self.canvas_rows(ui, id, false, todo));
        }
    }

    fn canvas_rows(&self, ui: &mut Ui, id: u64, tab: bool, todo: &mut Vec<Do>) {
        ui.set_min_width(170.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        if menu_row(ui, Sign::Icon(Icon::Pencil), "Rename", "", false).clicked() {
            todo.push(Do::Rename(id, tab));
            ui.close();
        }
        if menu_row(ui, Sign::Icon(Icon::Send), "Share with others", "", false).clicked() {
            todo.push(Do::Share(id));
            ui.close();
        }
        for folder in &self.saved.folders {
            if menu_row(ui, Sign::Icon(Icon::Folder), &format!("Move to {}", folder.name), "", false).clicked() {
                todo.push(Do::Move(id, Some(folder.id)));
                ui.close();
            }
        }
        if self.saved.canvases.iter().any(|canvas| canvas.id == id && canvas.folder.is_some()) && menu_row(ui, Sign::Icon(Icon::Folder), "Out of the folder", "", false).clicked() {
            todo.push(Do::Move(id, None));
            ui.close();
        }
        ui.separator();
        if menu_row(ui, Sign::Icon(Icon::Close), "Delete...", "", false).clicked() {
            todo.push(Do::Delete(id));
            ui.close();
        }
    }

    /// Colour of the dot behind a chat or canvas where something goes on.
    fn dot(&self, canvas: &Canvas) -> Option<Color32> {
        if canvas.cards.iter().any(|card| card.needs_you()) {
            return Some(now().text);
        }
        canvas.cards.iter().any(|card| card.busy()).then(|| mix(now().faint, now().text, 0.3))
    }

    /// What fits with the words in the search box.
    fn found(&mut self, ui: &mut Ui, find: &str, todo: &mut Vec<Do>) {
        let mut hits = Vec::new();
        for canvas in &self.saved.canvases {
            if !canvas.solo && canvas.name.to_lowercase().contains(find) {
                hits.push((canvas.id, None, canvas.name.clone(), Icon::Tidy));
            }
            for card in canvas.cards.iter().filter(|card| card.kind != Kind::Agent) {
                let said = |part: &Part| matches!(part, Part::You { text, .. } | Part::Said(text) if text.to_lowercase().contains(find));
                if card.name.to_lowercase().contains(find) || card.text.to_lowercase().contains(find) || card.parts.iter().any(said) {
                    let sign = match card.kind {
                        Kind::Command => Icon::Command,
                        Kind::Note => Icon::Note,
                        Kind::Point => Icon::Forward,
                        _ => Icon::Chat,
                    };
                    hits.push((canvas.id, Some(card.id), card.name.clone(), sign));
                }
            }
        }
        if hits.is_empty() {
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(RichText::new("Nothing found").font(text(13.0)).color(now().faint));
            });
        }
        for (canvas, card, name, sign) in hits.into_iter().take(80) {
            let row = Row { id: card.unwrap_or(canvas), deep: 0, name: &name, sign, right: "", open: false, dot: None };
            if self.row(ui, "found", row, &mut Vec::new()).clicked() {
                todo.push(card.map_or(Do::Open(canvas), |card| Do::Show(canvas, card)));
            }
        }
    }

    fn row(&mut self, ui: &mut Ui, list: &str, row: Row, todo: &mut Vec<Do>) -> egui::Response {
        let look = now();
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 29.0), Sense::hover());
        let response = ui.interact(rect, Id::unique((list, row.id)), Sense::click_and_drag());
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, row.open, row.name));
        // A folder has an arrow and its own icon.
        let folder = matches!(row.sign, Icon::Down | Icon::Right);
        let start = rect.left() + if folder { 12.0 } else { 16.0 } + 16.0 * row.deep as f32;
        let left = if folder { start + 19.0 } else { start };
        let signs = |ui: &Ui| {
            icon(ui.painter(), pos2(start, rect.center().y), if folder { 11.0 } else { 13.0 }, row.sign, look.dim);
            if folder {
                icon(ui.painter(), pos2(left, rect.center().y), 13.0, Icon::Folder, look.dim);
            }
        };
        if list == "tree" && self.rename.as_ref().is_some_and(|rename| rename.id == row.id && !rename.tab) {
            let spot = Rect::from_min_max(pos2(left + 8.0, rect.top() + 1.0), rect.max - vec2(2.0, 1.0));
            signs(ui);
            todo.extend(card::rename_box(ui, spot, &mut self.rename, text(13.0)).map(|name| Do::Name(row.id, name)));
            return response;
        }
        if list == "tree" {
            response.dnd_set_drag_payload(Dragged(row.id));
            if response.double_clicked() {
                todo.push(Do::Rename(row.id, false));
            }
        }
        let over = list == "tree" && response.dnd_hover_payload::<Dragged>().is_some_and(|dragged| dragged.0 != row.id);
        let hot = response.hovered() || response.has_focus() || over;
        let warm = look::warm(ui, &response);
        let on = ui.ctx().animate_bool_with_time(response.id.with("open"), row.open, 0.18);
        if on.max(warm) > 0.0 || over {
            ui.painter().rect_filled(rect, 7.0, mix(look.side, look.text, (0.045 * warm.max(over as u8 as f32)).max(0.085 * on)));
        }
        if over {
            ui.painter().rect_stroke(rect, 7.0, Stroke::new(1.0, look.text), egui::StrokeKind::Inside);
        }
        let color = if row.open || hot { look.text } else { mix(look.dim, look.text, 0.25) };
        signs(ui);
        let mut right = rect.right() - 10.0;
        if let Some(dot) = row.dot {
            ui.painter().circle_filled(pos2(right - 3.0, rect.center().y), 2.8, dot);
            right -= 14.0;
        }
        if !row.right.is_empty() {
            right = ui.painter().text(pos2(right, rect.center().y), Align2::RIGHT_CENTER, row.right, if row.right.starts_with(char::is_uppercase) { bold(9.5) } else { text(11.0) }, look.faint).left() - 6.0;
        }
        let name = ui.painter().layout_job(card::cut_job(row.name, text(13.5), color, right - left - 13.0));
        ui.painter().galley(pos2(left + 13.0 + 2.0 * warm, rect.center().y - name.size().y / 2.0), name, color);
        if response.dragged() {
            // Its name goes with the mouse.
            if let Some(pos) = ui.ctx().pointer_interact_pos() {
                let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("dragged")));
                let name = painter.layout_no_wrap(row.name.into(), text(13.0), look.text);
                let spot = Rect::from_min_size(pos + vec2(12.0, 6.0), name.size() + vec2(20.0, 10.0));
                painter.rect_filled(spot, 7.0, look.raised);
                painter.galley(spot.min + vec2(10.0, 5.0), name, look.text);
            }
        }
        response
    }

    fn carry_out(&mut self, what: Do, ctx: &egui::Context) {
        if matches!(what, Do::Open(_) | Do::Show(..) | Do::NewChat(..) | Do::NewCanvas(_) | Do::NewTab(_)) {
            self.home = false;
        }
        match what {
            Do::Open(id) => self.open_tab(id),
            Do::Show(canvas, card) => {
                self.open_tab(canvas);
                if !self.canvas().solo {
                    self.go_to(card);
                }
            }
            Do::Fold(id) => self.saved.folders.iter_mut().filter(|folder| folder.id == id).for_each(|folder| folder.open = !folder.open),
            Do::Rename(id, tab) => self.start_rename(id, tab),
            Do::Name(id, name) => self.set_name(id, name),
            Do::Move(id, folder) => self.saved.move_to(id, folder),
            Do::NewFolder(parent) => {
                let id = self.number();
                self.saved.folders.push(Folder { id, name: "New folder".into(), open: true, parent });
                self.saved.folders.iter_mut().filter(|folder| Some(folder.id) == parent).for_each(|folder| folder.open = true);
                self.saved.sidebar = true;
                self.start_rename(id, false);
            }
            Do::NewCanvas(folder) => {
                let id = self.number();
                self.saved.canvases.push(Canvas { id, name: "New canvas".into(), zoom: 1.0, folder, ..Default::default() });
                self.open_tab(id);
            }
            Do::NewChat(ai, folder) => self.new_chat(&ai, folder, ctx),
            Do::NewTab(kind) => {
                let id = self.number();
                self.saved.canvases.push(Canvas { id, zoom: 1.0, solo: true, ..Default::default() });
                self.open_tab(id);
                self.add(kind, "", Default::default());
            }
            Do::RemoveFolder(id) => self.saved.remove_folder(id),
            Do::Delete(id) => self.deleting = Some(id),
            Do::Share(id) => self.share_canvas(id),
            Do::OpenShared => self.pick_shared(),
            Do::CloseTab(id) => self.close_tab(id),
        }
        self.save();
    }

    pub fn new_chat(&mut self, ai: &str, folder: Option<u64>, ctx: &egui::Context) {
        // It works in the same place as the chat you are in now.
        let place = self.canvas().cards.iter().rev().find(|card| !card.folder.as_os_str().is_empty()).map(|card| card.folder.clone());
        let id = self.number();
        self.saved.canvases.push(Canvas { id, name: "New chat".into(), zoom: 1.0, solo: true, folder, ..Default::default() });
        self.open_tab(id);
        let card = self.add(Kind::Chat, ai, Default::default());
        if let Some(card) = self.canvas().card_mut(card) {
            card.name = "New chat".into();
            card.folder = place.unwrap_or(std::mem::take(&mut card.folder));
        }
        ctx.request_repaint();
    }

    pub fn start_rename(&mut self, id: u64, tab: bool) {
        let name = |app: &Velora| {
            let canvas = app.saved.canvases.iter().find(|canvas| canvas.id == id).map(|canvas| canvas.title().to_string());
            let folder = || app.saved.folders.iter().find(|folder| folder.id == id).map(|folder| folder.name.clone());
            let card = || app.saved.canvases.iter().find_map(|canvas| canvas.card(id)).map(|card| card.name.clone());
            canvas.or_else(folder).or_else(card)
        };
        self.rename = name(self).map(|text| Rename { id, text, fresh: true, tab });
    }

    pub fn set_name(&mut self, id: u64, name: String) {
        if let Some(folder) = self.saved.folders.iter_mut().find(|folder| folder.id == id) {
            folder.name = name;
            return;
        }
        for canvas in &mut self.saved.canvases {
            let solo = canvas.solo;
            if canvas.id == id && !solo {
                canvas.name = name;
                return;
            }
            let mine = canvas.id == id;
            if let Some(card) = canvas.cards.iter_mut().find(|card| card.id == id || (mine && card.kind != Kind::Agent)) {
                card.name = name;
                return;
            }
        }
    }

    /// To the canvas you were on before, or forward again.
    pub fn go(&mut self, back: bool) {
        self.home = false;
        let now = self.canvas().id;
        while let Some(id) = if back { self.past.pop() } else { self.ahead.pop() } {
            if id != now && self.saved.canvases.iter().any(|canvas| canvas.id == id) {
                let (past, ahead) = (std::mem::take(&mut self.past), std::mem::take(&mut self.ahead));
                self.open_tab(id);
                (self.past, self.ahead) = (past, ahead);
                if back { self.ahead.push(now) } else { self.past.push(now) }
                return;
            }
        }
    }

    /// The row above a canvas: back and forward, its name, and more. Returns where it is.
    pub fn canvas_head(&mut self, ui: &mut Ui, view: Rect) -> [Rect; 2] {
        let look = now();
        let y = view.top() + 21.0;
        let name = ui.painter().layout_job(card::cut_job(&self.canvas().title().to_string(), bold(13.0), look.text, 320.0));
        let left = Rect::from_min_max(pos2(view.left() + 8.0, y - 15.0), pos2(view.left() + 88.0 + name.size().x, y + 15.0));
        // Cards that move behind the name don't make it hard to read.
        ui.painter().rect_filled(left, 8.0, look.back.gamma_multiply(0.86));
        let mut todo = Vec::new();
        for (at, back) in [(0.0, true), (30.0, false)] {
            let spot = Rect::from_center_size(pos2(left.left() + 16.0 + at, y), Vec2::splat(27.0));
            let (what, hint) = if back { (Icon::Back, "Back (Alt+Left)") } else { (Icon::Forward, "Forward (Alt+Right)") };
            if if back { self.past.is_empty() } else { self.ahead.is_empty() } {
                icon(ui.painter(), spot.center(), 15.0, what, mix(look.back, look.faint, 0.45));
                continue;
            }
            let response = ui.interact(spot, Id::unique(("head", hint)), Sense::click());
            look::paint_button(ui, spot, &response, what, hint);
            if response.on_hover_text(hint).clicked() {
                self.go(back);
            }
        }
        ui.painter().galley(pos2(left.left() + 70.0, y - name.size().y / 2.0), name, look.text);
        let right = Rect::from_center_size(pos2(view.right() - 31.0, y), Vec2::splat(28.0));
        let more = ui.interact(right, Id::unique("canvas more"), Sense::click());
        look::paint_button(ui, right, &more, Icon::More, "More");
        let id = self.canvas().id;
        egui::Popup::menu(&more).show(|ui| self.canvas_rows(ui, id, true, &mut todo));
        let ctx = ui.ctx().clone();
        todo.into_iter().for_each(|what| self.carry_out(what, &ctx));
        [left, right]
    }

    pub fn open_tab(&mut self, id: u64) {
        let Some(at) = self.saved.canvases.iter().position(|canvas| canvas.id == id) else { return };
        if !self.saved.tabs.contains(&id) {
            self.saved.tabs.push(id);
        }
        self.saved.canvases[at].used = chrono::Utc::now().timestamp();
        if self.saved.open != at {
            let from = self.canvas().id;
            self.past.push(from);
            self.ahead.clear();
            self.saved.open = at;
            self.rest();
        }
    }

    pub fn close_tab(&mut self, id: u64) {
        let Some(at) = self.saved.tabs.iter().position(|tab| *tab == id) else { return };
        if self.saved.tabs.len() == 1 {
            return;
        }
        self.saved.tabs.remove(at);
        if self.canvas().id == id {
            self.open_tab(self.saved.tabs[at.min(self.saved.tabs.len() - 1)]);
        }
    }

    fn delete(&mut self, id: u64) {
        if self.saved.canvases.len() == 1 {
            let new = self.number();
            self.saved.canvases.push(Canvas { id: new, name: "New canvas".into(), zoom: 1.0, ..Default::default() });
        }
        if self.canvas().id == id || self.saved.tabs == [id] {
            let next = self.saved.tabs.iter().copied().find(|tab| *tab != id).or_else(|| self.saved.canvases.iter().map(|canvas| canvas.id).find(|other| *other != id));
            next.into_iter().for_each(|next| self.open_tab(next));
        }
        let open = self.canvas().id;
        self.saved.tabs.retain(|tab| *tab != id);
        self.saved.canvases.retain(|canvas| canvas.id != id);
        self.saved.open = self.saved.canvases.iter().position(|canvas| canvas.id == open).unwrap_or(0);
    }

    /// Asks before a chat or a canvas is really deleted.
    pub fn ask_delete(&mut self, ctx: &egui::Context) {
        let Some(id) = self.deleting else { return };
        let look = now();
        let card = self.saved.canvases.iter().find_map(|canvas| canvas.card(id)).map(|card| (card.name.clone(), 0));
        let Some((name, chats)) = self.saved.canvases.iter().find(|canvas| canvas.id == id).map(|canvas| (canvas.title().to_string(), if canvas.solo { 0 } else { canvas.cards.len() })).or(card) else { return self.deleting = None };
        let answer = egui::Modal::new(Id::unique("delete")).show(ctx, |ui| {
            ui.set_width(320.0);
            ui.label(RichText::new(format!("Delete \"{name}\"?")).font(bold(16.0)).color(look.text));
            let what = if chats > 0 { format!("Everything on it goes too ({chats} cards). Your project files stay.") } else { "What was said in it is gone then. Your project files stay.".into() };
            ui.label(RichText::new(what).font(text(13.0)).color(look.dim));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let yes = look::button(ui, "Delete", true, 1.0).clicked();
                let no = look::button(ui, "Keep it", false, 1.0).clicked();
                (yes, no)
            })
            .inner
        });
        if answer.inner.0 {
            if self.saved.canvases.iter().any(|canvas| canvas.id == id) {
                self.delete(id);
            } else {
                self.saved.canvases.iter_mut().for_each(|canvas| _ = canvas.remove(id));
            }
            self.save();
        }
        if answer.inner.0 || answer.inner.1 || answer.should_close() {
            self.deleting = None;
        }
    }

    /// The tabs at the top.
    pub fn top_bar(&mut self, ui: &mut Ui) {
        let look = now();
        let mut todo = Vec::new();
        let bar = ui.max_rect();
        ui.painter().rect_filled(bar, 0.0, look.side);
        ui.painter().hline(bar.x_range(), bar.bottom() - 0.5, Stroke::new(1.0, look.line));
        let mut x = bar.left() + 8.0;
        let place = |ui: &mut Ui, x: &mut f32, what: Icon, hint: &str| {
            let spot = Rect::from_center_size(pos2(*x + 14.0, bar.center().y + 3.0), Vec2::splat(28.0));
            *x += 32.0;
            let response = ui.interact(spot, Id::unique(("top", hint)), Sense::click());
            look::paint_button(ui, spot, &response, what, hint);
            response.on_hover_text(hint)
        };
        // (First, so that every button lies on top of it.)
        drag_window(ui, bar);
        if !self.saved.sidebar {
            let button = place(ui, &mut x, Icon::Sidebar, "Show the sidebar (Ctrl+B)");
            // Your picture is hidden now, so its blue mark is here.
            if self.new_news() > 0 {
                ui.painter().circle_filled(button.rect.right_top() + vec2(-5.0, 6.0), 3.5, look::BLUE);
            }
            self.saved.sidebar = button.clicked();
        }
        let tabs: Vec<(u64, String, Option<Kind>)> = self.saved.tabs.iter().filter_map(|tab| self.saved.canvases.iter().find(|canvas| canvas.id == *tab)).map(|canvas| (canvas.id, canvas.title().to_string(), canvas.only())).collect();
        let most = ((bar.width() - 400.0) / tabs.len().max(1) as f32).clamp(64.0, 190.0);
        for (id, name, only) in &tabs {
            let open = !self.home && self.saved.canvases[self.saved.open].id == *id;
            let galley = ui.painter().layout_job(card::cut_job(name, text(13.0), if open { look.text } else { look.dim }, most - 56.0));
            let rect = Rect::from_min_size(pos2(x, bar.top() + 6.0), vec2(galley.size().x + 56.0, bar.height() - 6.0));
            x = rect.right() + 2.0;
            let response = ui.interact(rect, Id::unique(("tab", *id)), Sense::click());
            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, name));
            let round = egui::CornerRadius { nw: 9, ne: 9, sw: 0, se: 0 };
            if open {
                ui.painter().rect(rect, round, look.back, Stroke::new(1.0, look.line), egui::StrokeKind::Inside);
                ui.painter().rect_filled(Rect::from_min_max(pos2(rect.left() + 1.0, rect.bottom() - 2.0), pos2(rect.right() - 1.0, rect.bottom() + 0.5)), 0.0, look.back);
            }
            let (warm, pressed) = (look::warm(ui, &response), look::pressed(ui, &response));
            if !open && warm > 0.0 {
                ui.painter().rect_filled(rect.shrink2(vec2(0.0, 4.0)), 7.0, mix(look.side, look.text, 0.045 * warm));
            }
            look::lively(ui.painter(), pos2(rect.left() + 17.0, rect.center().y), 13.0, kind_words(*only).0, mix(look.dim, look.text, warm), warm, pressed);
            if self.rename.as_ref().is_some_and(|rename| rename.id == *id && rename.tab) {
                let spot = Rect::from_min_max(pos2(rect.left() + 24.0, rect.top() + 4.0), pos2(rect.right() - 6.0, rect.bottom() - 4.0));
                todo.extend(card::rename_box(ui, spot, &mut self.rename, text(13.0)).map(|name| Do::Name(*id, name)));
                continue;
            }
            ui.painter().galley(pos2(rect.left() + 29.0, rect.center().y - galley.size().y / 2.0), galley, look.text);
            if response.clicked() {
                todo.push(Do::Open(*id));
            }
            if response.double_clicked() {
                todo.push(Do::Rename(*id, true));
            }
            if tabs.len() > 1 && (open || response.contains_pointer()) {
                let spot = Rect::from_center_size(pos2(rect.right() - 15.0, rect.center().y), Vec2::splat(18.0));
                let close = ui.interact(spot, Id::unique(("close", *id)), Sense::click());
                look::paint_button(ui, spot, &close, Icon::Close, "Close the tab");
                if close.on_hover_text("Close the tab. The chat stays in the sidebar.").clicked() {
                    todo.push(Do::CloseTab(*id));
                }
            }
            if response.middle_clicked() {
                todo.push(Do::CloseTab(*id));
            }
            response.context_menu(|ui| self.canvas_rows(ui, *id, true, &mut todo));
        }
        if self.home {
            let rect = Rect::from_min_size(pos2(x, bar.top() + 6.0), vec2(96.0, bar.height() - 6.0));
            x = rect.right() + 2.0;
            ui.painter().rect(rect, egui::CornerRadius { nw: 9, ne: 9, sw: 0, se: 0 }, look.back, Stroke::new(1.0, look.line), egui::StrokeKind::Inside);
            ui.painter().rect_filled(Rect::from_min_max(pos2(rect.left() + 1.0, rect.bottom() - 2.0), pos2(rect.right() - 1.0, rect.bottom() + 0.5)), 0.0, look.back);
            ui.painter().text(pos2(rect.left() + 14.0, rect.center().y), Align2::LEFT_CENTER, "New tab", text(13.0), look.text);
            let spot = Rect::from_center_size(pos2(rect.right() - 15.0, rect.center().y), Vec2::splat(18.0));
            let close = ui.interact(spot, Id::unique("close new tab"), Sense::click());
            look::paint_button(ui, spot, &close, Icon::Close, "Close the new tab");
            if close.clicked() {
                self.home = false;
            }
        }
        x += 4.0;
        if place(ui, &mut x, Icon::Plus, "New tab (Ctrl+T)").clicked() {
            self.home = true;
        }
        // At the right: the buttons of the window, what the AIs are doing, and how much waits for you.
        if window_buttons(ui, bar) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let bar = Rect::from_min_max(bar.min, bar.max - vec2(3.0 * BUTTON, 0.0));
        let mut x = bar.right() - 38.0;
        if place(ui, &mut x, Icon::Tasks, "Tasks and approvals").clicked() {
            self.side = !self.side;
        }
        let waiting: usize = self.saved.canvases.iter().flat_map(|canvas| &canvas.cards).map(|card| card.live.approvals.len() + card.live.questions.len()).sum();
        if waiting > 0 && !self.side {
            let words = if waiting == 1 { "1 thing needs you".to_string() } else { format!("{waiting} things need you") };
            let galley = ui.painter().layout_no_wrap(words, text(12.5), look.text);
            let rect = Rect::from_min_size(pos2(bar.right() - 52.0 - galley.size().x, bar.center().y - 10.0), vec2(galley.size().x + 8.0, 26.0));
            let response = ui.interact(rect, Id::unique("needs you"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "What needs you"));
            ui.painter().galley(pos2(rect.left() + 4.0, rect.center().y - galley.size().y / 2.0), galley, look.text);
            if response.clicked() {
                self.side = true;
            }
        }
        let ctx = ui.ctx().clone();
        todo.into_iter().for_each(|what| self.carry_out(what, &ctx));
    }

    /// An empty tab: what do you want to start?
    pub fn home_page(&mut self, ui: &mut Ui, view: Rect) {
        let look = now();
        ui.painter().rect_filled(view, 0.0, look.back);
        let mut todo = Vec::new();
        if !self.saved.start_widgets.is_empty() && view.width() > 760.0 {
            let room = Rect::from_min_max(pos2(view.right() - 284.0, view.top() + 24.0), view.max - vec2(24.0, 24.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(room), |ui| egui::ScrollArea::vertical().id_salt("start widgets").show(ui, |ui| self.widgets(ui, true)));
        }
        let place = Rect::from_center_size(view.center(), vec2(210.0, 380.0_f32.min(view.height())));
        let mut ui = ui.new_child(egui::UiBuilder::new().id_salt("home").max_rect(place).layout(Layout::top_down(Align::Center)));
        let (rect, face) = ui.allocate_exact_size(Vec2::splat(64.0), Sense::hover());
        look::mascot(&ui, rect, if face.hovered() { look::Mood::Happy } else { look::Mood::Calm });
        ui.add_space(14.0);
        ui.spacing_mut().item_spacing.y = 8.0;
        // The AI of a new chat is picked in the chat, or here with the arrow.
        let usual = self.usual();
        let others = self.others.clone();
        let chat = big_row(&mut ui, Icon::Chat, "New chat", "Ctrl+N");
        if chat.clicked() {
            todo.push(Do::NewChat(usual.clone(), None));
        }
        if others.len() > 1 {
            let with = big_row(&mut ui, Icon::Chip, "Chat with...", "");
            egui::Popup::menu(&with).show(|ui| {
                ui.set_width(180.0);
                ui.spacing_mut().item_spacing.y = 2.0;
                for (key, name, _) in &others {
                    if menu_row(ui, look::ai_sign(key), name, "", false).clicked() {
                        todo.push(Do::NewChat(key.clone(), None));
                    }
                }
            });
        }
        for (sign, name, what) in [(Icon::Tidy, "New canvas", Do::NewCanvas(None)), (Icon::Command, "New terminal", Do::NewTab(Kind::Command)), (Icon::Note, "New note", Do::NewTab(Kind::Note))] {
            if big_row(&mut ui, sign, name, "").clicked() {
                todo.push(what);
            }
        }
        let widget = big_row(&mut ui, Icon::Widgets, "Add a widget", "");
        egui::Popup::menu(&widget).show(|ui| {
            ui.set_width(200.0);
            ui.spacing_mut().item_spacing.y = 2.0;
            self.widget_rows(ui, true);
        });
        let ctx = ui.ctx().clone();
        todo.into_iter().for_each(|what| self.carry_out(what, &ctx));
    }

    /// The AI a new chat starts with: Claude, or else the first one that is here.
    pub fn usual(&self) -> String {
        self.here.iter().find(|key| *key == "claude").or(self.here.first()).cloned().unwrap_or("claude".into())
    }

    /// What waits for you, and what everybody is doing.
    pub fn side_page(&mut self, ui: &mut Ui) {
        let look = now();
        let mut go = None;
        let mut acts = Vec::new();
        ui.spacing_mut().item_spacing.y = 7.0;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Tasks").font(bold(14.0)).color(look.text));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon_button(ui, Icon::Close, 26.0, "Close").clicked() {
                    self.side = false;
                }
            });
        });
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let mut nothing = true;
            for canvas in &self.saved.canvases {
                for card in canvas.cards.iter().filter(|card| card.busy() || card.needs_you() || !card.tasks.is_empty() || card.kind == Kind::Agent) {
                    nothing = false;
                    let color = self.color(card);
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 7.0;
                        let (dot, _) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
                        look::ai_mark(ui.painter(), dot.center(), 13.0, &card.ai);
                        if ui.add(egui::Label::new(RichText::new(&card.name).font(bold(13.0)).color(look.text)).selectable(false).truncate().sense(Sense::click())).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            go = Some((canvas.id, card.id));
                        }
                        let (word, _) = card::state(card, color);
                        ui.label(RichText::new(word).font(text(12.0)).color(if card.needs_you() { look.text } else { look.faint }));
                    });
                    if card.kind == Kind::Agent {
                        ui.add(egui::Label::new(RichText::new(crate::ai::first_line(&card.task, 140)).font(text(12.5)).color(look.dim)).wrap());
                    }
                    card.tasks.iter().for_each(|task| card::task_row(ui, task, 1.0));
                    for approval in &card.live.approvals {
                        let mut done = Vec::new();
                        card::approval_box(ui, approval, 1.0, 1, 300.0, &mut done);
                        acts.extend(done.into_iter().map(|act| (canvas.id, card.id, act)));
                    }
                }
            }
            if nothing {
                ui.add(egui::Label::new(RichText::new("When an AI works, its to-do list and its agents are here. What needs a yes from you is here too.").font(text(13.0)).color(look.dim)).wrap());
            }
            self.chat_panel(ui);
        });
        for (canvas, card, act) in acts {
            // The chat can be on another canvas than the open one.
            let open = self.saved.open;
            self.saved.open = self.saved.canvases.iter().position(|other| other.id == canvas).unwrap_or(open);
            self.act(card, act, ui.ctx());
            self.saved.open = open;
        }
        if let Some((canvas, card)) = go {
            self.carry_out(Do::Show(canvas, card), &ui.ctx().clone());
        }
    }
}

const BUTTON: f32 = 46.0;

pub fn drag_window(ui: &mut Ui, bar: Rect) {
    let free = ui.interact(bar, ui.id().with("move the window"), Sense::click_and_drag());
    if free.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    if free.double_clicked() {
        let big = ui.input(|input| input.viewport().maximized.unwrap_or(false));
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!big));
    }
}

/// Minimize, maximize and close, at the right end of `bar`. In a small window the bar also moves it. True: close was clicked.
pub fn window_buttons(ui: &mut Ui, bar: Rect) -> bool {
    let look = now();
    if ui.ctx().viewport_id() != egui::ViewportId::ROOT {
        drag_window(ui, bar);
    }
    let big = ui.input(|input| input.viewport().maximized.unwrap_or(false));
    let mut close = false;
    for (at, sign, hint) in [(3.0, Icon::Minus, "Minimize"), (2.0, if big { Icon::Squares } else { Icon::Square }, "Maximize"), (1.0, Icon::Close, "Close")] {
        let spot = Rect::from_min_size(pos2(bar.right() - at * BUTTON, bar.top()), vec2(BUTTON, bar.height() - 1.0));
        let response = ui.interact(spot, ui.id().with(("window", hint)), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hint));
        let red = hint == "Close";
        let (warm, pressed) = (look::warm(ui, &response), look::pressed(ui, &response));
        if warm > 0.0 {
            ui.painter().rect_filled(spot, 0.0, if red { Color32::from_rgb(196, 43, 28) } else { mix(look.side, look.text, 0.08) }.gamma_multiply(warm));
        }
        look::lively(ui.painter(), spot.center(), 14.0, sign, mix(look.dim, if red { Color32::WHITE } else { look.text }, warm), warm, pressed);
        if response.clicked() {
            match hint {
                "Minimize" => ui.ctx().send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
                "Maximize" => ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!big)),
                _ => close = true,
            }
        }
    }
    close
}

/// Windows without Windows' own frame: the edges make them bigger or smaller.
pub fn edges(ui: &Ui) {
    use egui::ResizeDirection::*;
    let all = ui.ctx().content_rect();
    let (big, mouse, pressed) = ui.input(|input| (input.viewport().maximized.unwrap_or(false), input.pointer.hover_pos(), input.pointer.primary_pressed()));
    let Some(mouse) = mouse.filter(|_| !big) else { return };
    let near = |edge: f32, at: f32| (edge - at).abs() < 5.0;
    let (left, right, top, bottom) = (near(all.left(), mouse.x), near(all.right(), mouse.x), near(all.top(), mouse.y), near(all.bottom(), mouse.y));
    let (way, cursor) = match (left, right, top, bottom) {
        (true, _, true, _) => (NorthWest, CursorIcon::ResizeNwSe),
        (_, true, _, true) => (SouthEast, CursorIcon::ResizeNwSe),
        (_, true, true, _) => (NorthEast, CursorIcon::ResizeNeSw),
        (true, _, _, true) => (SouthWest, CursorIcon::ResizeNeSw),
        (true, ..) => (West, CursorIcon::ResizeHorizontal),
        (_, true, ..) => (East, CursorIcon::ResizeHorizontal),
        (_, _, true, _) => (North, CursorIcon::ResizeVertical),
        (.., true) => (South, CursorIcon::ResizeVertical),
        _ => return,
    };
    ui.ctx().set_cursor_icon(cursor);
    if pressed {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::BeginResize(way));
    }
}

/// A row on the page of an empty tab.
/// How long ago: "now", "5m", "3h" or "2d".
pub fn ago(seconds: i64) -> String {
    match seconds {
        ..60 => "now".into(),
        60..3600 => format!("{}m", seconds / 60),
        3600..86400 => format!("{}h", seconds / 3600),
        _ => format!("{}d", seconds / 86400),
    }
}

/// The sign and the word for what a tab is.
fn kind_words(only: Option<Kind>) -> (Icon, &'static str) {
    match only {
        None => (Icon::Tidy, "CANVAS"),
        Some(Kind::Command) => (Icon::Command, "TERMINAL"),
        Some(Kind::Note) => (Icon::Note, "NOTE"),
        Some(Kind::Point) => (Icon::Forward, "CHECKPOINT"),
        Some(_) => (Icon::Chat, "CHAT"),
    }
}

/// One thing to start: a long round button with a thin line around it.
fn big_row(ui: &mut Ui, sign: Icon, name: &str, keys: &str) -> egui::Response {
    let look = now();
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let (warm, pressed) = (look::warm(ui, &response), look::pressed(ui, &response));
    ui.painter().rect(rect.expand(1.2 * warm - 2.4 * pressed), 18.0, mix(look.back, look.raised, warm), Stroke::new(1.0, look.line), egui::StrokeKind::Inside);
    look::lively(ui.painter(), pos2(rect.left() + 23.0, rect.center().y), 14.0, sign, mix(look.dim, look.text, warm), warm, pressed);
    ui.painter().text(pos2(rect.left() + 41.0, rect.center().y), Align2::LEFT_CENTER, name, text(13.5), look.text);
    if !keys.is_empty() {
        let keys = ui.painter().layout_no_wrap(keys.into(), text(11.5), look.dim);
        let pill = Rect::from_min_max(pos2(rect.right() - keys.size().x - 24.0, rect.center().y - 10.0), pos2(rect.right() - 8.0, rect.center().y + 10.0));
        ui.painter().rect_filled(pill, 10.0, mix(look.raised, look.text, 0.05));
        ui.painter().galley(pill.center() - keys.size() / 2.0, keys, look.dim);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_and_names() {
        let ctx = egui::Context::default();
        let mut app = Velora::new(&ctx, crate::space::data_dir().join("tabs-test-that-does-not-exist.json"));
        app.path = crate::space::data_dir().join("tabs-test.json");
        let first = app.canvas().id;
        app.new_chat("claude", None, &ctx);
        let chat = app.canvas().id;
        assert_eq!((app.saved.tabs.clone(), app.canvas().title()), (vec![first, chat], "New chat"));
        app.set_name(chat, "Snake".into());
        assert_eq!(app.canvas().title(), "Snake");
        assert_eq!(app.canvas().cards[0].name, "Snake");
        // Closing a tab keeps the chat; the last tab can't be closed.
        app.close_tab(chat);
        assert_eq!((app.canvas().id, app.saved.canvases.len()), (first, 2));
        app.close_tab(first);
        assert_eq!(app.saved.tabs, [first]);
        // Deleting everything still leaves you a canvas.
        app.delete(first);
        assert_eq!(app.canvas().id, chat);
        app.delete(chat);
        assert_eq!((app.saved.canvases.len(), app.saved.tabs.len()), (1, 1));
        assert_eq!(app.canvas().title(), "New canvas");
    }
}
