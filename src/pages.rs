//! The settings window: settings, your plans, skills and plugins, the vault, and help.

use eframe::egui::{self, Align, Align2, Id, Layout, Rect, RichText, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2};

use crate::addons::{self, Entry, Inside};
use crate::ai::{Server, first_line, short};
use crate::app::Velora;
use crate::card;
use crate::know;
use crate::look::{self, FABRICS, GREEN, Icon, RED, Sign, bold, icon_button, menu_row, mix, now, text};
use crate::usage::News;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page {
    General,
    News,
    Usage,
    Look,
    Ais,
    Wishes,
    Addons,
    Vault,
    Files,
    Shortcuts,
    Help,
    About,
}

/// The list at the left: the page, its sign, its name, the parts it has, and other words you could search for.
pub const STORE: [&str; 5] = ["Yours", "Claude", "OpenAI", "GitHub", "Extensions"];
type Listed = (Page, Icon, &'static str, &'static [&'static str], &'static str);
const PAGES: [Listed; 12] = [
    (Page::General, Icon::Gear, "General", &[], "map data folder profile picture photo avatar name"),
    (Page::News, Icon::Up, "Updates and Discord", &[], "update version upgrade downgrade older go back news dc community talk"),
    (Page::Usage, Icon::Chart, "Plans and usage", &[], "limits claude pro free week session codex"),
    (Page::Look, Icon::Image, "Look", &[], "wallpaper background picture colours colors theme size letters big small"),
    (Page::Ais, Icon::Chip, "AIs", &[], "claude codex gemini install sign in"),
    (Page::Wishes, Icon::Pencil, "Instructions", &[], "custom instructions rules behave tone language prompt for every chat"),
    (Page::Addons, Icon::Layers, "Skills and plugins", &STORE, "verified connections mcp extensions"),
    (Page::Vault, Icon::Vault, "Vault", &["Notes", "Memory"], "remember obsidian markdown"),
    (Page::Files, Icon::Lock, "Files", &[], "read closed folders access permissions"),
    (Page::Shortcuts, Icon::Keys, "Shortcuts", &[], "keys keyboard"),
    (Page::Help, Icon::Help, "Help", &["Questions", "Ask", "Terms", "Privacy", "What's new"], "changelog changes version update support terms of service privacy policy"),
    (Page::About, Icon::Note, "About", &[], "version license"),
];

#[derive(Default)]
pub struct Pages {
    pub open: Option<Page>,
    pub tab: usize,
    pub find: String,
    pub start: Option<egui::Pos2>, // where the window opens
    pub note: Option<(String, String)>, // the open note: its name, and what stands in it
    pub notes: Vec<String>,
    pub memory: String,
    pub typed: String, // in the one small box a page has
    pub problem: String,
    pub skills: Vec<addons::Skill>,
    pub before: Option<Choices>, // how the settings were when you opened or saved them
    pub refused: Option<f64>, // when you wanted to close them without saving
}

/// Everything you can change in the settings window and then save or take back.
#[derive(Clone, PartialEq, Debug)]
pub struct Choices {
    looks: ((usize, [[u8; 3]; 3]), usize, [[u8; 3]; 2], bool, String, Option<String>, f32),
    switches: [bool; 7],
    closed: Vec<String>,
    wishes: std::collections::BTreeMap<String, String>,
}

fn window_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("velora settings")
}

fn line(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, now().line);
}

/// Settings that belong together, in a box with a name above it.
fn group<R>(ui: &mut Ui, name: &str, inside: impl FnOnce(&mut Ui) -> R) -> R {
    let look = now();
    if !name.is_empty() {
        section(ui, name);
    }
    let shown = egui::Frame::new().fill(mix(look.back, look.raised, 0.35)).stroke(Stroke::new(1.0, look.line)).corner_radius(12.0).inner_margin(egui::Margin::symmetric(16, 4)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 0.0;
        inside(ui)
    });
    ui.add_space(6.0);
    shown.inner
}

pub fn small(ui: &mut Ui, words: &str) {
    ui.add(egui::Label::new(RichText::new(words).font(text(12.5)).color(now().dim)).wrap());
}

fn section(ui: &mut Ui, words: &str) {
    ui.add_space(14.0);
    ui.label(RichText::new(words).font(bold(14.0)).color(now().text));
    ui.add_space(3.0);
}

/// A row with words on the left and something to click on the right.
fn setting<R>(ui: &mut Ui, name: &str, about: &str, right: impl FnOnce(&mut Ui) -> R) -> R {
    let wide = ui.available_width();
    // A line between two rows, but none above the first.
    if ui.min_rect().height() > 8.0 {
        line(ui);
    }
    let result = ui.horizontal(|ui| {
        ui.set_min_height(52.0);
        ui.allocate_ui_with_layout(vec2(wide - 190.0, 52.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(wide - 190.0);
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.add_space(if about.is_empty() { 17.0 } else { 10.0 });
            ui.label(RichText::new(name).font(text(14.0)).color(now().text));
            if !about.is_empty() {
                small(ui, about);
            }
            ui.add_space(10.0);
        });
        ui.with_layout(Layout::right_to_left(Align::Center), right).inner
    });
    result.inner
}

pub fn switch(ui: &mut Ui, name: &str, on: &mut bool) -> bool {
    let look = now();
    let (rect, response) = ui.allocate_exact_size(vec2(34.0, 20.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, *on, name));
    if response.clicked() {
        *on = !*on;
    }
    let t = ui.ctx().animate_bool_with_time(response.id, *on, 0.12);
    ui.painter().rect_filled(rect, 10.0, mix(mix(look.raised, look.text, 0.12), look.main, t));
    if response.has_focus() {
        ui.painter().rect_stroke(rect.expand(2.0), 12.0, Stroke::new(1.0, look.text), StrokeKind::Outside);
    }
    // The knob gets longer on its way, and a little bigger under the mouse.
    let knob = pos2(egui::lerp(rect.left() + 10.0..=rect.right() - 10.0, t), rect.center().y);
    let round = 6.6 + 0.8 * look::warm(ui, &response);
    ui.painter().rect_filled(Rect::from_center_size(knob, vec2(round * 2.0 + 6.0 * (t * std::f32::consts::PI).sin(), round * 2.0)), round, mix(look.dim, look.back, t));
    response.clicked()
}

/// A row of words to pick from. The line under them goes to the one you pick. True when it is another one.
pub fn tabs(ui: &mut Ui, id: &str, names: &[&str], at: &mut usize) -> bool {
    let look = now();
    let mut new = false;
    let row = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 16.0;
        let mut on = Rect::NOTHING;
        for (number, name) in names.iter().enumerate() {
            let picked = number == *at;
            let size = ui.painter().layout_no_wrap(name.to_string(), bold(13.0), look.text).size();
            let (rect, response) = ui.allocate_exact_size(vec2(size.x, 28.0), Sense::click());
            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, picked, *name));
            let color = if picked { look.text } else { mix(look.dim, look.text, look::warm(ui, &response)) };
            ui.painter().text(rect.left_center(), Align2::LEFT_CENTER, name, if picked { bold(13.0) } else { text(13.0) }, color);
            if picked {
                on = rect;
            }
            if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !picked {
                (*at, new) = (number, true);
            }
        }
        on
    });
    let (on, left) = (row.inner, row.response.rect.left());
    if on.is_positive() {
        let from = ui.ctx().animate_value_with_time(Id::unique((id, "from")), on.left() - left, 0.18);
        let to = ui.ctx().animate_value_with_time(Id::unique((id, "to")), on.right() - left, 0.18);
        ui.painter().rect_filled(Rect::from_min_max(pos2(left + from, on.bottom() - 2.0), pos2(left + to, on.bottom())), 1.0, look.text);
    }
    new
}

fn field(ui: &mut Ui, id: &str, words: &mut String, hint: &str, wide: f32) -> egui::Response {
    let look = now();
    egui::Frame::new().fill(look.raised).corner_radius(8.0).inner_margin(egui::Margin::symmetric(10, 7)).show(ui, |ui| {
        ui.add(egui::TextEdit::singleline(words).id(Id::unique(id)).frame(egui::Frame::NONE).margin(egui::Margin::ZERO).font(text(13.0)).desired_width(wide - 20.0).hint_text(RichText::new(hint).font(text(13.0)).color(look.faint)))
    }).inner
}

fn enter(ui: &Ui, response: &egui::Response) -> bool {
    response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter))
}

fn problem(ui: &mut Ui, words: &str) {
    if !words.is_empty() {
        ui.add(egui::Label::new(RichText::new(words).font(text(13.0)).color(RED)).wrap());
    }
}

impl Velora {
    pub fn open_page(&mut self, page: Page, tab: usize) {
        self.pages.typed.clear();
        self.pages.problem.clear();
        if self.pages.open.is_some() {
            self.ctx.send_viewport_cmd_to(window_id(), egui::ViewportCommand::Focus);
        } else {
            // In the middle of the big window.
            self.pages.start = self.ctx.input(|input| input.viewport().outer_rect).map(|rect| rect.center() - vec2(490.0, 360.0));
        }
        (self.pages.open, self.pages.tab) = (Some(page), tab);
        self.fresh_page();
    }

    fn choices(&self) -> Choices {
        let s = &self.saved;
        Choices {
            looks: ((s.fabric, s.theme_own), s.coat, s.coat_own, s.still, s.wall.clone(), s.wall_before.clone(), s.letters),
            switches: [s.map, s.no_guard, s.no_updates, s.memory_on, s.vault_on, s.reads_all, s.no_offer],
            closed: s.closed.clone(),
            wishes: s.wishes.clone(),
        }
    }

    /// Did you change something and not save it yet?
    pub fn unsaved(&self) -> bool {
        self.pages.before.as_ref().is_some_and(|before| *before != self.choices())
    }

    /// Back to how it was.
    pub fn take_back(&mut self, ctx: &egui::Context) {
        let Some(before) = self.pages.before.clone().filter(|_| self.unsaved()) else { return };
        let now = self.choices();
        let s = &mut self.saved;
        ((s.fabric, s.theme_own), s.coat, s.coat_own, s.still, s.wall, s.wall_before, s.letters) = before.looks.clone();
        [s.map, s.no_guard, s.no_updates, s.memory_on, s.vault_on, s.reads_all, s.no_offer] = before.switches;
        s.closed = before.closed;
        s.wishes = before.wishes;
        if before.looks != now.looks {
            ctx.set_zoom_factor(self.saved.letters);
            self.dress(ctx);
        }
        self.save();
    }

    /// Closes the settings, but only when nothing is waiting to be saved.
    pub fn close_settings(&mut self, time: f64) {
        if self.unsaved() {
            self.pages.refused = Some(time);
        } else {
            (self.pages.open, self.pages.before, self.pages.refused) = (None, None, None);
        }
    }

    /// Slides in at the bottom as soon as something is different.
    fn save_bar(&mut self, ui: &mut Ui, room: Rect) {
        let look = now();
        let open = ui.ctx().animate_bool_with_time(Id::unique("save bar"), self.unsaved(), 0.18);
        if open <= 0.0 {
            return;
        }
        let since = self.pages.refused.map_or(9.0, |at| (ui.input(|input| input.time) - at) as f32);
        let angry = (1.0 - since / 1.6).clamp(0.0, 1.0);
        if angry > 0.0 {
            ui.ctx().request_repaint();
        }
        let shake = (since * 46.0).sin() * 11.0 * (1.0 - since / 0.45).max(0.0);
        let wide = (room.width() - 40.0).min(620.0);
        let bar = Rect::from_center_size(pos2(room.center().x + shake, room.bottom() - 42.0 + 76.0 * (1.0 - open)), vec2(wide, 52.0));
        let area = egui::Area::new(Id::unique("save bar area")).order(egui::Order::Foreground).fixed_pos(bar.min).constrain(false);
        area.show(ui.ctx(), |ui| {
            ui.set_clip_rect(room);
            ui.allocate_rect(bar, Sense::click());
            let fill = mix(mix(look.raised, look.text, 0.04), RED, 0.62 * angry);
            ui.painter().rect(bar, 12.0, fill, Stroke::new(1.0, mix(look.line, RED, angry)), StrokeKind::Inside);
            let mut ui = ui.new_child(UiBuilder::new().max_rect(bar.shrink2(vec2(16.0, 9.0))).layout(Layout::right_to_left(Align::Center)));
            if look::button(&mut ui, "Save", true, 1.0).clicked() {
                self.pages.before = Some(self.choices());
                self.pages.refused = None;
                self.save();
            }
            if look::button(&mut ui, "Undo changes", false, 1.0).clicked() {
                let ctx = ui.ctx().clone();
                self.take_back(&ctx);
                self.pages.refused = None;
            }
            let words = if angry > 0.0 { "Save or undo your changes first" } else { "Keep your new settings?" };
            ui.painter().text(pos2(bar.left() + 18.0, bar.center().y), Align2::LEFT_CENTER, words, bold(13.5), look.text);
        });
    }

    /// The settings are a window of their own, next to the big one.
    pub fn settings_window(&mut self, ctx: &egui::Context) {
        if self.pages.open.is_none() || cfg!(test) {
            return;
        }
        let mut window = egui::ViewportBuilder::default().with_title("Velora settings").with_icon(self.icon.clone()).with_inner_size([980.0, 720.0]).with_min_inner_size([720.0, 460.0]).with_decorations(false);
        if let Some(start) = self.pages.start {
            window = window.with_position(start);
        }
        let closed = ctx.show_viewport_immediate(window_id(), window, |ui, class| {
            let own = class != egui::ViewportClass::EmbeddedWindow;
            self.settings_inside(ui, own);
            if own {
                crate::shell::edges(ui);
            }
            let esc = ui.input(|input| input.key_pressed(egui::Key::Escape)) && ui.memory(|memory| memory.focused().is_none());
            esc || ui.input(|input| input.viewport().close_requested())
        });
        if closed {
            self.close_settings(ctx.input(|input| input.time));
        }
    }

    pub fn settings_inside(&mut self, ui: &mut Ui, own: bool) {
        let look = now();
        let Some(page) = self.pages.open else { return };
        if self.pages.before.is_none() {
            self.pages.before = Some(self.choices());
        }
        let all = if own { ui.max_rect() } else { ui.allocate_exact_size(vec2(980.0, 680.0), Sense::hover()).0 };
        ui.painter().rect_filled(all, 0.0, look.back);
        let bar = Rect::from_min_size(all.min, vec2(all.width(), 40.0));
        let list = Rect::from_min_max(all.min, pos2(all.left() + 226.0, all.bottom()));
        ui.painter().rect_filled(list, 0.0, look.side);
        ui.painter().rect_filled(bar, 0.0, look.side);
        ui.painter().vline(list.right() - 0.5, egui::Rangef::new(bar.bottom(), all.bottom()), Stroke::new(1.0, look.line));
        ui.painter().hline(bar.x_range(), bar.bottom() - 0.5, Stroke::new(1.0, look.line));
        look::logo(ui.painter(), Rect::from_center_size(pos2(bar.left() + 22.0, bar.center().y), Vec2::splat(18.0)));
        ui.painter().text(pos2(bar.left() + 40.0, bar.center().y), Align2::LEFT_CENTER, "Settings", bold(13.0), look.text);
        if own && crate::shell::window_buttons(ui, bar) {
            self.close_settings(ui.input(|input| input.time));
        }
        let mut side = ui.new_child(UiBuilder::new().id_salt("settings list").max_rect(Rect::from_min_max(pos2(list.left() + 10.0, bar.bottom() + 12.0), list.max - vec2(10.0, 8.0))));
        self.settings_list(&mut side, page);
        let room = Rect::from_min_max(pos2(list.right(), bar.bottom()), all.max);
        let part = if self.unsaved() { room.with_max_y(room.bottom() - 76.0) } else { room };
        let mut inside = ui.new_child(UiBuilder::new().id_salt("settings page").max_rect(part));
        inside.set_clip_rect(part);
        self.draw_page(&mut inside, part, page);
        self.save_bar(ui, room);
        ui.painter().rect_stroke(all, 0.0, Stroke::new(1.0, look.line), StrokeKind::Inside);
    }

    fn settings_list(&mut self, ui: &mut Ui, page: Page) {
        let look = now();
        ui.spacing_mut().item_spacing.y = 2.0;
        let wide = ui.available_width();
        field(ui, "find settings", &mut self.pages.find, "Search settings", wide);
        ui.add_space(10.0);
        let find = self.pages.find.trim().to_lowercase();
        let mut go = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for (other, sign, name, tabs, words) in PAGES {
                let hit = |name: &str| name.to_lowercase().contains(&find);
                if !(hit(name) || hit(words) || tabs.iter().any(|tab| hit(tab))) {
                    continue;
                }
                let open = other == page;
                let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, name));
                let (warm, pressed) = (look::warm(ui, &response), look::pressed(ui, &response));
                let on = ui.ctx().animate_bool_with_time(response.id.with("open"), open, 0.18);
                ui.painter().rect_filled(rect.shrink(pressed), 8.0, mix(look.side, look.text, 0.045 * warm.max(on) + 0.045 * on));
                let color = mix(look.dim, look.text, warm.max(on));
                look::lively(ui.painter(), pos2(rect.left() + 17.0, rect.center().y), 15.0, sign, mix(color, look.text, on), warm, pressed);
                ui.painter().text(pos2(rect.left() + 34.0 + 2.0 * warm, rect.center().y), Align2::LEFT_CENTER, name, if open { bold(13.5) } else { text(13.5) }, color);
                if response.clicked() {
                    go = Some((other, 0));
                }
                // The parts of the open page, on a thin line.
                if !(open || !find.is_empty()) || tabs.is_empty() {
                    continue;
                }
                let top = ui.cursor().top();
                for (at, tab) in tabs.iter().enumerate() {
                    let picked = open && at == self.pages.tab;
                    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 27.0), Sense::click());
                    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, picked, *tab));
                    let warm = look::warm(ui, &response);
                    let color = if picked { look.text } else { mix(look.dim, look.text, warm) };
                    ui.painter().text(pos2(rect.left() + 34.0 + 2.0 * warm, rect.center().y), Align2::LEFT_CENTER, tab, if picked { bold(13.0) } else { text(13.0) }, color);
                    if picked {
                        ui.painter().rect_filled(Rect::from_min_size(pos2(rect.left() + 16.0, rect.top() + 4.0), vec2(2.0, 19.0)), 1.0, look.text);
                    }
                    if response.clicked() {
                        go = Some((other, at));
                    }
                }
                ui.painter().vline(ui.min_rect().left() + 17.0, egui::Rangef::new(top, ui.cursor().top() - 2.0), Stroke::new(1.0, mix(look.line, look.text, 0.05)));
                ui.add_space(4.0);
            }
        });
        if let Some((page, tab)) = go {
            self.open_page(page, tab);
        }
    }

    /// Reads again what lies on the disk.
    pub fn fresh_page(&mut self) {
        self.pages.notes = know::notes(&self.vault());
        self.pages.memory = std::fs::read_to_string(know::memory_file()).unwrap_or_default();
        self.pages.skills = addons::skills();
    }

    pub fn draw_page(&mut self, ui: &mut Ui, view: Rect, page: Page) {
        let look = now();
        let wide = (view.width() - 56.0).min(680.0);
        let place = Rect::from_min_max(pos2(view.center().x - wide / 2.0, view.top() + 24.0), pos2(view.center().x + wide / 2.0, view.bottom()));
        // A page comes up softly when you open it.
        let seen = Id::unique("settings page seen");
        let (last, since): ((usize, usize), f64) = ui.data(|data| data.get_temp(seen)).unwrap_or(((usize::MAX, 0), 0.0));
        let (this, time) = ((page as usize, self.pages.tab), ui.input(|input| input.time));
        let since = if last == this { since } else { time };
        ui.data_mut(|data| data.insert_temp(seen, (this, since)));
        let here = egui::emath::easing::cubic_out((((time - since) / 0.22) as f32).clamp(0.0, 1.0));
        if here < 1.0 {
            ui.ctx().request_repaint();
        }
        let mut ui = ui.new_child(UiBuilder::new().id_salt("page").max_rect(place.translate(vec2(0.0, 10.0 * (1.0 - here)))));
        ui.set_opacity(here);
        let Some((_, _, title, tabs, _)) = PAGES.iter().find(|(other, ..)| *other == page) else { return };
        ui.horizontal(|ui| {
            ui.label(RichText::new(*title).font(look::title(22.0)).color(look.text));
            if let Some(tab) = tabs.get(self.pages.tab) {
                ui.label(RichText::new(*tab).font(look::title(22.0)).color(look.faint));
            }
        });
        ui.add_space(8.0);
        if page == Page::Vault && self.pages.tab == 0 {
            return self.vault_page(&mut ui);
        }
        egui::ScrollArea::vertical().id_salt((*title, self.pages.tab)).auto_shrink([false, false]).show(&mut ui, |ui| {
            ui.set_width(ui.available_width() - 8.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            match (page, self.pages.tab) {
                (Page::General, _) => self.general_page(ui),
                (Page::News, _) => self.news_page(ui),
                (Page::Usage, _) => {
                    egui::Frame::new().fill(mix(look.back, look.raised, 0.35)).stroke(Stroke::new(1.0, look.line)).corner_radius(12.0).inner_margin(18.0).show(ui, |ui| self.usage_page(ui, true));
                }
                (Page::Look, _) => self.look_page(ui),
                (Page::Ais, _) => self.ais_page(ui),
                (Page::Wishes, _) => self.wishes_page(ui),
                (Page::Files, _) => self.files_page(ui),
                (Page::Shortcuts, _) => shortcuts(ui),
                (Page::About, _) => self.about_page(ui),
                (Page::Vault, _) => self.memory_page(ui),
                (Page::Addons, tab) => self.store_page(ui, tab),
                (Page::Help, 0) => self.questions_page(ui),
                (Page::Help, 1) => self.ask_page(ui),
                (Page::Help, 2) => self.document(ui, crate::help::TERMS),
                (Page::Help, 3) => self.document(ui, crate::help::PRIVACY),
                (Page::Help, _) => self.document(ui, crate::update::CHANGES),
            }
            ui.add_space(40.0);
        });
    }

    pub fn document(&mut self, ui: &mut Ui, source: &str) {
        let mut acts = Vec::new();
        ui.push_id("document", |ui| card::markdown(ui, source, 1.0, &mut self.pictures, &mut acts));
        for act in acts {
            if let card::Act::Open(place) = act
                && place.starts_with("https://")
            {
                crate::chat::open_web(&place);
            }
        }
    }

    fn vault_page(&mut self, ui: &mut Ui) {
        let look = now();
        let all = ui.available_rect_before_wrap();
        let vault = self.vault();
        let mut open = None;
        let list = Rect::from_min_size(all.min, vec2(220.0, all.height() - 16.0));
        ui.scope_builder(UiBuilder::new().max_rect(list), |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let name = field(ui, "new note", &mut self.pages.typed, "New note", 180.0);
                if (icon_button(ui, Icon::Plus, 28.0, "Make this note").clicked() || enter(ui, &name)) && !self.pages.typed.trim().is_empty() {
                    match know::note_path(&vault, &self.pages.typed) {
                        Some(path) => {
                            let made = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| if path.exists() { Ok(()) } else { std::fs::write(&path, "") });
                            self.pages.problem = made.err().map(|error| error.to_string()).unwrap_or_default();
                            open = path.strip_prefix(&vault).ok().map(|name| name.to_string_lossy().replace('\\', "/"));
                            self.pages.typed.clear();
                        }
                        None => self.pages.problem = "Use a simple name, like ideas/snake.".into(),
                    }
                }
            });
            problem(ui, &self.pages.problem);
            ui.add_space(4.0);
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                for name in &self.pages.notes {
                    let picked = self.pages.note.as_ref().is_some_and(|(note, _)| note == name);
                    if menu_row(ui, Sign::Icon(Icon::Note), name.trim_end_matches(".md"), "", picked).clicked() {
                        open = Some(name.clone());
                    }
                }
                if self.pages.notes.is_empty() {
                    small(ui, "No notes yet. Write a name above and press Enter.");
                }
            });
        });
        if let Some(name) = open {
            let words = std::fs::read_to_string(vault.join(&name)).unwrap_or_default();
            self.pages.note = Some((name, words));
            self.pages.notes = know::notes(&vault);
        }
        let right = Rect::from_min_max(pos2(list.right() + 28.0, all.top()), all.max - vec2(0.0, 16.0));
        ui.painter().vline(list.right() + 10.0, all.y_range(), Stroke::new(1.0, look.line));
        let mut ui = ui.new_child(UiBuilder::new().id_salt("note").max_rect(right));
        let Some((name, words)) = &mut self.pages.note else {
            ui.add_space(4.0);
            ui.label(RichText::new("Your notes, as plain files").font(bold(15.0)).color(look.text));
            small(&mut ui, "Your AIs can look things up here, and write a note when you say yes. Everything is a normal Markdown file, so other programs such as Obsidian can open the same folder.");
            ui.add_space(6.0);
            small(&mut ui, &short(&vault.display().to_string()));
            ui.horizontal(|ui| {
                if look::button(ui, "Pick another folder", false, 1.0).clicked() {
                    let start = vault.clone();
                    self.dialog(&self.ctx.clone(), move || rfd::FileDialog::new().set_directory(start).set_title("The folder with your notes").pick_folder().map(News::Vault));
                }
                if look::button(ui, "Open the folder", false, 1.0).clicked() {
                    crate::chat::open_outside(&vault.display().to_string());
                }
            });
            return;
        };
        let mut close = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new(name.trim_end_matches(".md")).font(bold(15.0)).color(look.text));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                close = icon_button(ui, Icon::Close, 24.0, "Close this note").clicked();
                ui.label(RichText::new("Saved by itself").font(text(12.0)).color(look.faint));
            });
        });
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(&mut ui, |ui| {
            let edit = egui::TextEdit::multiline(words).id(Id::unique("note text")).frame(egui::Frame::NONE).font(text(14.0)).desired_width(f32::INFINITY).desired_rows(24).hint_text(RichText::new("Write something...").font(text(14.0)).color(look.faint));
            if ui.add(edit).changed()
                && let Err(error) = std::fs::write(vault.join(&*name), &*words)
            {
                self.pages.problem = format!("Not saved: {error}");
            }
        });
        if close {
            self.pages.note = None;
        }
    }

    fn memory_page(&mut self, ui: &mut Ui) {
        small(ui, "Every new message to an AI starts with these lines, so all your chats know them. AIs can add a line when you say yes. Don't keep passwords here.");
        ui.add_space(4.0);
        let look = now();
        egui::Frame::new().fill(look.raised).corner_radius(10.0).inner_margin(12.0).show(ui, |ui| {
            let edit = egui::TextEdit::multiline(&mut self.pages.memory).id(Id::unique("memory")).frame(egui::Frame::NONE).font(text(13.5)).desired_width(f32::INFINITY).desired_rows(12).hint_text(RichText::new("- I'm learning Rust, so explain things simply").font(text(13.5)).color(look.faint));
            if ui.add(edit).changed()
                && let Err(error) = std::fs::write(know::memory_file(), &self.pages.memory)
            {
                self.pages.problem = format!("Not saved: {error}");
            }
        });
        let used = self.pages.memory.chars().count();
        ui.label(RichText::new(format!("{used} of {} letters", know::MOST_MEMORY)).font(text(12.0)).color(if used > know::MOST_MEMORY { RED } else { look.faint }));
        problem(ui, &self.pages.problem);
        ui.add_space(8.0);
        group(ui, "", |ui| {
        setting(ui, "Use the memory", "Off: no chat gets these lines, and no AI can add one.", |ui| switch(ui, "Use the memory", &mut self.saved.memory_on));
        setting(ui, "AIs can use the vault", "They can search and read your notes. Writing asks you every time.", |ui| switch(ui, "AIs can use the vault", &mut self.saved.vault_on));
        });
    }

    fn yours_page(&mut self, ui: &mut Ui) {
        if !self.store.news.is_empty() {
            ui.label(RichText::new(&self.store.news).font(text(13.0)).color(GREEN));
        }
        section(ui, "Skills");
        if self.pages.skills.is_empty() {
            small(ui, "A skill teaches your AIs how to do something, like working with PDF files. You don't have one here yet. Skills you added in Claude Code itself still work there.");
            if look::button(ui, "Find one", true, 1.0).clicked() {
                if self.store.panel { self.store.tab = 1 } else { self.open_page(Page::Addons, 1) }
            }
        }
        let mut gone = None;
        let skills = self.pages.skills.clone();
        if !skills.is_empty() {
        group(ui, "", |ui| for skill in skills {
            let mut on = !self.saved.skills_off.contains(&skill.folder);
            setting(ui, &skill.name, &first_line(&skill.about, 180), |ui| {
                if icon_button(ui, Icon::Close, 26.0, "Remove this skill").clicked() {
                    gone = Some(skill.folder.clone());
                }
                if switch(ui, &skill.name, &mut on) {
                    self.saved.skills_off.retain(|off| *off != skill.folder);
                    if !on {
                        self.saved.skills_off.push(skill.folder.clone());
                    }
                }
            });
        });
        }
        if let Some(folder) = gone {
            // Not deleted: it goes to a folder next to it, so a wrong click costs nothing.
            let old = addons::skills_dir().join(".removed");
            let to = old.join(format!("{folder}-{}", chrono::Utc::now().timestamp()));
            let moved = std::fs::create_dir_all(&old).and_then(|()| std::fs::rename(addons::skills_dir().join(&folder), to));
            self.store.news = moved.map_or_else(|error| format!("Not removed: {error}"), |()| format!("{folder} is removed."));
            self.pages.skills = addons::skills();
        }
        section(ui, "Connections");
        small(ui, "A connection (MCP) gives your AIs tools from another program or website. It is a program that runs on your computer, so only turn on what you trust.");
        let mut gone = None;
        if !self.saved.servers.is_empty() {
        group(ui, "", |ui| for at in 0..self.saved.servers.len() {
            let one = &mut self.saved.servers[at];
            let about = if one.server.url.is_empty() { format!("{} {}", one.server.command, one.server.args.join(" ")) } else { one.server.url.clone() };
            setting(ui, &one.server.name.clone(), &about, |ui| {
                if icon_button(ui, Icon::Close, 26.0, "Remove this connection").clicked() {
                    gone = Some(at);
                }
                switch(ui, &one.server.name.clone(), &mut one.on);
            });
        });
        }
        if let Some(at) = gone {
            self.saved.servers.remove(at);
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let typed = field(ui, "new connection", &mut self.pages.typed, "name  command or https address", (ui.available_width() - 80.0).min(400.0));
            if look::button(ui, "Add", false, 1.0).clicked() || enter(ui, &typed) {
                match read_server(&self.pages.typed) {
                    Some(server) => {
                        self.add_server(server);
                        self.pages.typed.clear();
                        self.pages.problem.clear();
                    }
                    None => self.pages.problem = "Write a name, a space, and then the command. Example: files npx -y @modelcontextprotocol/server-filesystem C:/Projects".into(),
                }
            }
        });
        problem(ui, &self.pages.problem);
    }

    pub fn store_page(&mut self, ui: &mut Ui, tab: usize) {
        match tab {
            0 => self.yours_page(ui),
            1 | 2 => self.verified_page(ui, tab == 2),
            3 => self.github_page(ui),
            _ => self.extensions_page(ui),
        }
    }

    pub fn toggle_store(&mut self) {
        self.store.panel = !self.store.panel;
        self.fresh_page();
    }

    /// The panel at the right, over the canvas or the chat. It slides in.
    pub fn store_panel(&mut self, ctx: &egui::Context, view: Rect) {
        let there = ctx.animate_bool_with_time(Id::unique("store panel"), self.store.panel, 0.2);
        if there == 0.0 {
            return;
        }
        let look = now();
        let wide = 430.0_f32.min(view.width() - 40.0);
        let place = Rect::from_min_size(pos2(view.right() - (wide + 12.0) * egui::emath::easing::cubic_out(there), view.top() + 48.0), vec2(wide, view.height() - 60.0));
        egui::Area::new(Id::unique("store area")).order(egui::Order::Foreground).constrain(false).fixed_pos(place.min).show(ctx, |ui| {
            ui.set_opacity(there);
            let shadow = egui::Shadow { offset: [0, 6], blur: 28, spread: 0, color: egui::Color32::from_black_alpha(110) };
            ui.painter().add(shadow.as_shape(place, 14.0));
            ui.painter().rect(place, 14.0, look.back, Stroke::new(1.0, look.line), StrokeKind::Inside);
            ui.interact(place, Id::unique("store back"), Sense::click_and_drag());
            ui.allocate_rect(place, Sense::hover());
            let mut ui = ui.new_child(UiBuilder::new().max_rect(place.shrink2(vec2(18.0, 14.0))));
            ui.horizontal(|ui| {
                ui.label(RichText::new("Skills and plugins").font(look::title(18.0)).color(look.text));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, Icon::Close, 26.0, "Close the panel").clicked() {
                        self.store.panel = false;
                    }
                });
            });
            ui.add_space(4.0);
            if tabs(&mut ui, "store tabs", &STORE, &mut self.store.tab) {
                self.store.open = None;
                self.store.news.clear();
            }
            ui.add_space(8.0);
            let tab = self.store.tab;
            egui::ScrollArea::vertical().id_salt(("store", tab)).auto_shrink([false, false]).show(&mut ui, |ui| {
                ui.set_width(ui.available_width() - 8.0);
                ui.spacing_mut().item_spacing.y = 6.0;
                self.store_page(ui, tab);
                ui.add_space(20.0);
            });
        });
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) && ctx.memory(|memory| memory.focused().is_none()) {
            self.store.panel = false;
        }
    }

    /// All, skills or plugins.
    fn kinds(&mut self, ui: &mut Ui, all: bool) -> bool {
        let names: &[&str] = if all { &["All", "Skills", "Plugins"] } else { &["Skills", "Plugins"] };
        let less = !all as usize;
        let mut at = self.store.kind.max(less) - less;
        let new = tabs(ui, "store kinds", names, &mut at);
        if new {
            self.store.kind = at + less;
        }
        new
    }

    fn extensions_page(&mut self, ui: &mut Ui) {
        if self.inside_page(ui) {
            return;
        }
        small(ui, "Tools for your AIs from the public MCP list. Everybody can put something in it and nobody checked them, so only add what you know. Those that ask for a key are left out.");
        ui.add_space(4.0);
        if self.store.extensions.is_none() && !self.store.loading {
            self.search_extensions(String::new());
        }
        let mut go = false;
        ui.horizontal(|ui| {
            let wide = ui.available_width() - 84.0;
            let typed = field(ui, "find extensions", &mut self.store.find, "files, browser, calendar", wide);
            go = look::button(ui, "Search", true, 1.0).clicked() || enter(ui, &typed);
        });
        if go {
            self.search_extensions(self.store.find.trim().to_string());
        }
        ui.add_space(4.0);
        match &self.store.extensions {
            _ if self.store.loading => small(ui, "Reading the list..."),
            None => {}
            Some(Err(why)) => problem(ui, &why.clone()),
            Some(Ok(list)) => self.entries(ui, &list.clone()),
        }
    }

    fn verified_page(&mut self, ui: &mut Ui, openai: bool) {
        if self.inside_page(ui) {
            return;
        }
        small(ui, &format!("From the lists of {}. Verified means it is in their list, not that Velora checked it.", if openai { "OpenAI" } else { "Anthropic, who make Claude" }));
        self.load_verified();
        ui.add_space(4.0);
        let wide = ui.available_width();
        field(ui, "find verified", &mut self.store.find, "Search", wide);
        self.kinds(ui, true);
        ui.add_space(4.0);
        let find = self.store.find.trim().to_lowercase();
        match &self.store.verified {
            None => small(ui, "Reading the lists..."),
            Some(Err(why)) => {
                let why = why.clone();
                problem(ui, &why);
                if look::button(ui, "Try again", false, 1.0).clicked() {
                    self.store.verified = None;
                    self.load_verified();
                }
            }
            Some(Ok(list)) => {
                let kind = self.store.kind;
                let mine = |entry: &&Entry| (entry.by.ends_with("OpenAI") || entry.by.ends_with("OpenAI's list")) == openai && match kind { 1 => entry.kind() == "Skill", 2 => entry.kind() == "Plugin", _ => true };
                let hits: Vec<Entry> = list.iter().filter(mine).filter(|entry| find.split_whitespace().all(|word| format!("{} {} {}", entry.name, entry.about, entry.by).to_lowercase().contains(word))).cloned().collect();
                self.entries(ui, &hits);
            }
        }
    }

    fn github_page(&mut self, ui: &mut Ui) {
        if self.inside_page(ui) {
            return;
        }
        small(ui, "Search GitHub, or paste a link to a skill or plugin. Nobody checked these. Look inside before you add one.");
        ui.add_space(4.0);
        let mut go = false;
        ui.horizontal(|ui| {
            let wide = ui.available_width() - 84.0;
            let typed = field(ui, "github", &mut self.store.link, "pdf   or   https://github.com/someone/skill", wide);
            go = look::button(ui, "Search", true, 1.0).clicked() || enter(ui, &typed);
        });
        go |= self.kinds(ui, false) && self.store.other.is_some();
        // With nothing typed yet you see the ones most people like.
        if self.store.other.is_none() && !self.store.loading && self.store.link.trim().is_empty() {
            self.search_github("claude".into());
        } else if go && self.store.link.trim().is_empty() {
            self.search_github("claude".into());
        }
        if go && !self.store.link.trim().is_empty() {
            self.search_github(self.store.link.trim().to_string());
        }
        ui.add_space(4.0);
        problem(ui, &self.store.news.clone());
        match &self.store.other {
            _ if self.store.loading => small(ui, "Asking GitHub..."),
            None => {}
            Some(Err(why)) => problem(ui, &why.clone()),
            Some(Ok(list)) if list.is_empty() => small(ui, "Nothing found."),
            Some(Ok(list)) => self.entries(ui, &list.clone()),
        }
    }

    fn entries(&mut self, ui: &mut Ui, list: &[Entry]) {
        let look = now();
        const HIGH: f32 = 66.0;
        // Only the ones in view are drawn, the lists are long.
        let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), HIGH * list.len() as f32), Sense::hover());
        let seen = ui.clip_rect();
        for (at, entry) in list.iter().enumerate() {
            let rect = Rect::from_min_size(pos2(all.left(), all.top() + HIGH * at as f32), vec2(all.width(), HIGH - 4.0));
            if !seen.intersects(rect) {
                continue;
            }
            let response = ui.interact(rect, Id::unique(("entry", &entry.repo, &entry.path, at)), Sense::click());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &entry.name));
            let warm = look::warm(ui, &response);
            if warm > 0.0 {
                ui.painter().rect_filled(rect.expand2(vec2(8.0, 0.0)), 9.0, mix(look.back, look.text, 0.045 * warm));
            }
            let rect = rect.translate(vec2(3.0 * warm, 0.0));
            let kind = ui.painter().text(rect.right_top() + vec2(-6.0, 10.0), Align2::RIGHT_TOP, entry.kind(), text(12.0), look.text);
            let name = ui.painter().layout_job(card::cut_job(&entry.name, bold(13.5), look.text, (rect.width() * 0.55).max(120.0)));
            let name = { let place = Rect::from_min_size(rect.min + vec2(0.0, 9.0), name.size()); ui.painter().galley(place.min, name, look.text); place };
            let by = ui.painter().layout_job(card::cut_job(&entry.by, text(12.0), look.faint, (kind.left() - name.right() - 24.0).clamp(10.0, 300.0)));
            ui.painter().galley(pos2(name.right() + 10.0, name.center().y - by.size().y / 2.0), by, look.faint);
            let about = if entry.about.is_empty() { &entry.repo } else { &entry.about };
            let about = ui.painter().layout_job(card::cut_job(about, text(12.5), look.dim, rect.width() - 20.0));
            ui.painter().galley(rect.min + vec2(0.0, 33.0), about, look.dim);
            ui.painter().hline(rect.x_range(), rect.bottom() + 2.0, Stroke::new(1.0, look.line));
            if response.clicked() {
                self.look_at(entry.clone());
            }
        }
        if list.is_empty() {
            small(ui, "Nothing fits these words.");
        }
    }

    /// What is in the thing you picked. True when it is shown.
    fn inside_page(&mut self, ui: &mut Ui) -> bool {
        let look = now();
        let Some((entry, inside)) = self.store.open.clone() else { return false };
        let mut back = false;
        ui.horizontal(|ui| {
            back = look::button(ui, "Back", false, 1.0).clicked();
            ui.label(RichText::new(&entry.name).font(bold(16.0)).color(look.text));
            ui.label(RichText::new(if entry.verified { "Verified" } else { "Not checked" }).font(text(12.5)).color(if entry.verified { GREEN } else { look::YELLOW }));
        });
        if back {
            self.store.open = None;
            self.store.news.clear();
        }
        small(ui, &entry.about);
        let page = format!("https://github.com/{}/tree/{}/{}", entry.repo, entry.rev, entry.path);
        if !entry.repo.is_empty() && ui.link(RichText::new(format!("{} on GitHub", entry.repo)).font(text(12.5)).color(look.text)).clicked() {
            crate::chat::open_web(&page);
        }
        problem(ui, &self.store.news.clone());
        ui.add_space(6.0);
        match inside {
            None => small(ui, "Looking inside..."),
            Some(Err(why)) => problem(ui, &why),
            Some(Ok(inside)) => self.inside_rows(ui, entry, inside),
        }
        true
    }

    fn inside_rows(&mut self, ui: &mut Ui, entry: Entry, inside: Inside) {
        let look = now();
        if inside.skills.is_empty() && inside.servers.is_empty() {
            small(ui, "There is nothing in it that Velora can use.");
            return;
        }
        if self.store.loading {
            small(ui, "Adding it...");
        } else if look::button(ui, "Add", true, 1.0).clicked() {
            self.add_entry(entry, inside.clone());
        }
        section(ui, "What you get");
        for (folder, files) in &inside.skills {
            ui.push_id(folder, |ui| {
                let name = folder.rsplit('/').next().filter(|name| !name.is_empty()).unwrap_or("The skill");
                egui::CollapsingHeader::new(RichText::new(format!("{name}, {} {}", files.len(), if files.len() == 1 { "file" } else { "files" })).font(text(13.0)).color(look.text)).show(ui, |ui| {
                    for file in files.iter().take(200) {
                        small(ui, file.strip_prefix(folder.as_str()).unwrap_or(file).trim_start_matches('/'));
                    }
                });
            });
        }
        for server in &inside.servers {
            small(ui, &format!("Connection {}: {} {}{}. It starts switched off.", server.name, server.command, server.args.join(" "), server.url));
        }
        if !inside.left_out.is_empty() {
            small(ui, &format!("Not added: {}. Velora doesn't use these.", inside.left_out.join(", ")));
        }
        if !inside.text.is_empty() {
            section(ui, "What it tells your AIs");
            egui::Frame::new().fill(look.side).corner_radius(10.0).inner_margin(14.0).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add(egui::Label::new(RichText::new(&inside.text).font(look::mono(12.0)).color(look.dim)).wrap());
            });
        }
    }

    /// The Discord, the versions and what is new.
    fn news_page(&mut self, ui: &mut Ui) {
        group(ui, "", |ui| {
            setting(ui, "Velora on Discord", "See the news about updates first, ask questions and show what you made.", |ui| {
                if look::button(ui, "Open Discord", true, 1.0).on_hover_text(crate::help::DISCORD).clicked() {
                    crate::chat::open_web(crate::help::DISCORD);
                }
            });
        });
        group(ui, "Versions", |ui| {
            let words = if crate::update::on() { "Velora looks on GitHub a few times a day. A new version is only installed when you click." } else { "Starts working with the first public version of Velora. Until then nothing is looked for." };
            let mut look_for = !self.saved.no_updates;
            setting(ui, "Tell me about new versions", words, |ui| switch(ui, "Tell me about new versions", &mut look_for));
            self.saved.no_updates = !look_for;
            line(ui);
            self.version_rows(ui);
        });
        group(ui, "New in this version", |ui| {
            let newest = crate::update::CHANGES.split("\n## ").nth(1).and_then(|part| part.split_once('\n')).map_or("", |(_, words)| words);
            self.document(ui, newest.trim());
            if look::button(ui, "All versions", false, 1.0).clicked() {
                self.open_page(Page::Help, 4);
            }
        });
    }

    fn general_page(&mut self, ui: &mut Ui) {
        group(ui, "You", |ui| self.you_rows(ui));
        group(ui, "", |ui| {
            setting(ui, "Map", "A small map of the canvas at the bottom right.", |ui| switch(ui, "Map", &mut self.saved.map));
        });
        group(ui, "Crash guard", |ui| {
            let mut on = !self.saved.no_guard;
            setting(ui, "Wait when the computer is full", "When memory or processor stay very full for five seconds, new answers wait and start later by themselves. What runs already goes on.", |ui| switch(ui, "Wait when the computer is full", &mut on));
            self.saved.no_guard = !on;
        });
        group(ui, "Limits", |ui| {
            let mut on = !self.saved.no_offer;
            setting(ui, "Offer another AI when a limit is almost full", "At 90% Velora asks if another AI should go on with the chat. It never changes by itself.", |ui| switch(ui, "Offer another AI when a limit is almost full", &mut on));
            self.saved.no_offer = !on;
        });
        group(ui, "Your data", |ui| {
            setting(ui, "Everything stays on this computer", "Your chats, notes and settings are in one folder.", |ui| {
                if look::button(ui, "Open the folder", false, 1.0).clicked() {
                    crate::chat::open_outside(&crate::space::data_dir().display().to_string());
                }
            });
        });
    }

    fn look_page(&mut self, ui: &mut Ui) {
        section(ui, "Colours");
        self.colour_tiles(ui);
        section(ui, "Mascot and logo");
        self.coat_tiles(ui);
        section(ui, "Wallpaper");
        self.wall_tiles(ui);
        ui.add_space(8.0);
        group(ui, "", |ui| {
            let mut moves = !self.saved.still;
            setting(ui, "Moving wallpapers", "Snow, waves and stars move while you look at Velora. Off saves power.", |ui| switch(ui, "Moving wallpapers", &mut moves));
            self.saved.still = !moves;
        });
        let mut pick = None;
        ui.add_space(8.0);
        group(ui, "Size", |ui| setting(ui, "Letters", "", |ui| {
            for (size, name) in [(1.12, "Big"), (1.0, "Normal"), (0.9, "Small")] {
                if look::button(ui, name, self.saved.letters == size, 0.9).clicked() {
                    pick = Some(size);
                }
            }
        }));
        if let Some(size) = pick {
            self.saved.letters = size;
            ui.ctx().set_zoom_factor(size);
        }
    }

    fn ais_page(&mut self, ui: &mut Ui) {
        small(ui, "Velora uses the programs you installed and signed in to yourself. It never asks for passwords or keys.");
        ui.add_space(4.0);
        let ais = self.ais.clone();
        group(ui, "", |ui| for ai in ais {
            let program = ai.program();
            let place = program.as_ref().map_or("Not on this computer".to_string(), |path| short(&path.display().to_string()));
            setting(ui, &ai.name, &place, |ui| {
                let sign = look::ai_sign(&ai.key);
                if program.is_some() {
                    ui.label(RichText::new("Ready").font(text(13.0)).color(GREEN));
                } else if look::button(ui, "Get it", false, 1.0).clicked() {
                    crate::chat::open_web(&ai.site);
                }
                look::show_sign(ui, &sign);
            });
        });
        small(ui, "Is your Claude account free? Then use the card Claude app on a canvas. It opens your messages in Claude's own app.");
        if look::button(ui, "Look again", false, 1.0).clicked() {
            self.here = self.ais.iter().filter(|ai| ai.program().is_some()).map(|ai| ai.key.clone()).collect();
        }
    }

    /// Your own instructions, for all AIs and for each one that is on this computer.
    fn wishes_page(&mut self, ui: &mut Ui) {
        small(ui, "Tell your AIs how to work and how to talk to you. They count for new chats; a chat that is already going may keep the old ones. Don't write passwords here.");
        let mut keys = vec![(String::new(), "All AIs".to_string(), "Explain things simply, and keep answers short.")];
        keys.extend(self.ais.iter().filter(|ai| self.here.contains(&ai.key) || self.saved.wishes.contains_key(&ai.key)).map(|ai| (ai.key.clone(), format!("Only {}", ai.name), "Nothing extra")));
        for (key, name, hint) in keys {
            section(ui, &name);
            let look = now();
            let had = self.saved.wishes.get(&key).cloned().unwrap_or_default();
            let mut words = had.clone();
            egui::Frame::new().fill(look.raised).corner_radius(10.0).inner_margin(12.0).show(ui, |ui| {
                let edit = egui::TextEdit::multiline(&mut words).id(Id::unique(("wishes", &key))).frame(egui::Frame::NONE).font(text(13.5)).desired_width(f32::INFINITY).desired_rows(if key.is_empty() { 6 } else { 2 }).char_limit(know::MOST_WISHES).hint_text(RichText::new(hint).font(text(13.5)).color(look.faint));
                ui.add(edit).widget_info(|| egui::WidgetInfo::labeled(egui::Role::MultilineTextInput, true, &name));
            });
            if words.is_empty() {
                self.saved.wishes.remove(&key);
            } else if words != had {
                self.saved.wishes.insert(key, words);
            }
        }
    }

    fn files_page(&mut self, ui: &mut Ui) {
        small(ui, "Each chat works in one folder. You pick it at the top right of the chat. A new chat asks you before it changes a file or runs a command. Under Permissions in the list below a chat you pick how much it may do.");
        ui.add_space(4.0);
        group(ui, "", |ui| setting(ui, "Claude may read everything without asking", "Off: it reads only the folder of its chat, and asks you for anything else.", |ui| switch(ui, "Claude may read everything", &mut self.saved.reads_all)));
        section(ui, "Closed files");
        small(ui, "Claude can never read or change these, wherever they are. A star stands for anything. Velora can't enforce this for the other AIs.");
        let mut gone = None;
        ui.horizontal_wrapped(|ui| {
            for (at, name) in self.saved.closed.iter().enumerate() {
                if look::button(ui, &format!("{name}   x"), false, 0.95).on_hover_text("Take it off the list").clicked() {
                    gone = Some(at);
                }
            }
        });
        if let Some(at) = gone {
            self.saved.closed.remove(at);
        }
        ui.horizontal(|ui| {
            let typed = field(ui, "closed", &mut self.pages.typed, "secret.txt or private/**", 300.0);
            if look::button(ui, "Close this too", false, 1.0).clicked() || enter(ui, &typed) {
                let name = self.pages.typed.trim().replace('\\', "/");
                if !name.is_empty() && !name.contains([')', '(']) && !self.saved.closed.contains(&name) {
                    self.saved.closed.push(name);
                }
                self.pages.typed.clear();
            }
        });
        if self.saved.closed != crate::space::CLOSED && look::button(ui, "Back to the usual list", false, 1.0).clicked() {
            self.saved.closed = crate::space::CLOSED.map(String::from).to_vec();
        }
        let shared: Vec<(u64, String, std::path::PathBuf)> = self.saved.canvases.iter().flat_map(|canvas| &canvas.cards).flat_map(|card| card.more_folders.iter().map(|folder| (card.id, card.name.clone(), folder.clone()))).collect();
        if !shared.is_empty() {
            section(ui, "Other folders you allowed");
        }
        for (id, name, folder) in shared {
            let gone = setting(ui, &short(&folder.display().to_string()), &format!("For {name}"), |ui| look::button(ui, "Take back", false, 1.0).clicked());
            if gone && let Some(card) = self.card(id) {
                card.more_folders.retain(|other| *other != folder);
            }
        }
    }

    fn about_page(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(64.0), Sense::hover());
            look::mascot(ui, rect, look::Mood::Happy);
            ui.vertical(|ui| {
                ui.label(RichText::new("Velora").font(bold(17.0)).color(now().text));
                small(ui, concat!("Version ", env!("CARGO_PKG_VERSION"), ", free and open source (MIT License)"));
            });
        });
        ui.add_space(6.0);
        small(ui, "Not made by or connected to Anthropic, OpenAI or the makers of the other AIs. Their names and logos belong to them. The drawings of the logos are Lobe Icons (MIT License).");
        ui.horizontal(|ui| {
            if look::button(ui, "Terms of service", false, 1.0).clicked() {
                self.open_page(Page::Help, 2);
            }
            if look::button(ui, "Privacy policy", false, 1.0).clicked() {
                self.open_page(Page::Help, 3);
            }
            if look::button(ui, "What's new", false, 1.0).clicked() {
                self.open_page(Page::Help, 4);
            }
        });
        ui.horizontal(|ui| {
            if look::button(ui, "Velora Discord", false, 1.0).on_hover_text(crate::help::DISCORD).clicked() {
                crate::chat::open_web(crate::help::DISCORD);
            }
            if look::button(ui, "Website", false, 1.0).on_hover_text("velorapp.pages.dev").clicked() {
                crate::chat::open_web("https://velorapp.pages.dev");
            }
        });
    }
}

/// "files npx -y something" or "web https://..."
fn read_server(typed: &str) -> Option<Server> {
    let (name, rest) = typed.trim().split_once(char::is_whitespace)?;
    let mut words = rest.split_whitespace().map(String::from);
    let first = words.next()?;
    let good = name != "velora" && name.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c)) && !first.starts_with("http://");
    let (command, url) = if first.starts_with("https://") { (String::new(), first) } else { (first, String::new()) };
    good.then(|| Server { name: name.into(), command, args: words.collect(), url })
}

fn shortcuts(ui: &mut Ui) {
    let look = now();
    let rows = [
        ("New chat", "Ctrl+N"),
        ("New tab", "Ctrl+T"),
        ("Search all chats", "Ctrl+F"),
        ("Search in the sidebar", "Ctrl+K"),
        ("Draw a group box", "Shift and drag"),
        ("Settings", "Ctrl+,"),
        ("Hide or show the sidebar", "Ctrl+B"),
        ("Close the tab", "Ctrl+W"),
        ("See the whole canvas", "Ctrl+0"),
        ("Send", "Enter"),
        ("New line", "Shift+Enter"),
        ("Stop the AI", "Esc twice"),
        ("Move around the canvas", "Drag"),
        ("Zoom in and out", "Scroll"),
        ("New chat on the canvas", "Double-click"),
        ("Add something else", "Right-click"),
    ];
    group(ui, "", |ui| {
        for (what, keys) in rows {
            setting(ui, what, "", |ui| {
                let words = ui.painter().layout_no_wrap(keys.into(), text(12.5), look.text);
                let (rect, _) = ui.allocate_exact_size(words.size() + vec2(16.0, 9.0), Sense::hover());
                ui.painter().rect(rect, 6.0, look.raised, Stroke::new(1.0, mix(look.line, look.text, 0.05)), StrokeKind::Inside);
                ui.painter().galley(rect.center() - words.size() / 2.0, words, look.text);
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_typed_connection() {
        let files = read_server("files npx -y server C:/x").unwrap();
        assert_eq!((files.name.as_str(), files.command.as_str(), files.args.len()), ("files", "npx", 3));
        assert_eq!(read_server("web https://a.b/mcp").unwrap().url, "https://a.b/mcp");
        for bad in ["files", "velora x", "web http://a.b", "a;b x"] {
            assert_eq!(read_server(bad), None, "{bad}");
        }
    }
}
