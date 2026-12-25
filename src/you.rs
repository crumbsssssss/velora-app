//! Who you are. Velora has no server: it asks Claude Code on this computer who is signed in, and takes over the
//! display name and the plan. Your address, your full name and your keys are never read into Velora.

use std::path::{Path, PathBuf};

use eframe::egui::{self, Align, Align2, Color32, Id, Layout, Rect, RichText, Sense, Ui, Vec2, pos2, vec2};
use serde_json::Value;

use crate::app::Velora;
use crate::look::{self, Icon, Sign, bold, icon, menu_row, mix, now, text};
use crate::pages::Page;
use crate::usage::News;

/// How far the sign-in is.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Door {
    #[default]
    Unknown,
    Looking,
    Out(String), // nobody is signed in, and why
    SigningIn,
    In { name: String, plan: String },
}

/// The display name in the file where Claude Code keeps its settings. Nothing else of it is kept.
fn display_name(settings: &str) -> Option<String> {
    let settings: Value = serde_json::from_str(settings).ok()?;
    let name = settings["oauthAccount"]["displayName"].as_str()?.trim();
    (!name.is_empty()).then(|| name.chars().take(40).collect())
}

fn look_for(program: &Path) -> Door {
    let output = crate::help::claude(program, false).args(["auth", "status", "--json"]).output();
    let Some(status) = output.ok().and_then(|output| serde_json::from_slice::<Value>(&output.stdout).ok()) else {
        return Door::Out("Claude Code gave no answer.".into());
    };
    if status["loggedIn"] != true {
        return Door::Out(String::new());
    }
    let mut plan = status["subscriptionType"].as_str().unwrap_or_default().to_string();
    if let Some(first) = plan.get(..1).map(str::to_uppercase) {
        plan.replace_range(..1, &first);
    }
    let name = std::fs::read_to_string(crate::ai::home().join(".claude.json")).ok().and_then(|settings| display_name(&settings));
    Door::In { name: name.unwrap_or("You".into()), plan }
}

impl Velora {
    fn door_work(&mut self, state: Door, work: impl FnOnce(PathBuf) -> Door + Send + 'static) {
        self.door = state;
        let Some(program) = self.ai("claude").and_then(|ai| ai.program()).filter(|_| !cfg!(test)) else {
            self.door = Door::Out("Claude Code isn't on this computer yet.".into());
            return;
        };
        let (send, ctx) = (self.desk.send.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let _ = send.send(News::Door(work(program)));
            ctx.request_repaint();
        });
    }

    /// The first page: who are you?
    pub fn welcome(&mut self, ui: &mut Ui) {
        let look = now();
        let all = ui.max_rect();
        ui.painter().rect_filled(all, 0.0, look.back);
        let bar = Rect::from_min_size(all.min, vec2(all.width(), 42.0));
        crate::shell::drag_window(ui, bar);
        if crate::shell::window_buttons(ui, bar) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if self.door == Door::Unknown {
            self.door_work(Door::Looking, |program| look_for(&program));
        }
        let place = Rect::from_center_size(all.center(), vec2(340.0, if matches!(self.door, Door::Out(_)) { 520.0 } else { 380.0 }));
        let mut ui = ui.new_child(egui::UiBuilder::new().id_salt("welcome").max_rect(place).layout(Layout::top_down(Align::Center)));
        let ui = &mut ui;
        let busy = matches!(self.door, Door::Looking | Door::SigningIn);
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(104.0), Sense::hover());
        look::mascot(ui, rect, if busy { look::Mood::Busy } else if response.hovered() { look::Mood::Happy } else { look::Mood::Calm });
        ui.add_space(10.0);
        let mut go = None;
        let say = |ui: &mut Ui, title: &str, words: &str| {
            ui.label(RichText::new(title).font(look::title(24.0)).color(look.text));
            ui.add(egui::Label::new(RichText::new(words).font(text(13.5)).color(look.dim)).wrap().halign(Align::Center));
            ui.add_space(14.0);
        };
        match self.door.clone() {
            Door::Unknown | Door::Looking => say(ui, "Welcome to Velora", "Looking for your Claude account..."),
            Door::SigningIn => say(ui, "Welcome to Velora", "Your browser opened. Finish the sign-in there, then come back."),
            Door::In { name, plan } => {
                say(ui, &format!("Hi, {name}"), &if plan.is_empty() { "Your Claude account was found.".to_string() } else { format!("Your Claude account was found. {plan} plan.") });
                if wide_button(ui, &format!("Sign in as {name}")) {
                    go = Some(name);
                }
            }
            Door::Out(why) => {
                say(ui, "Welcome to Velora", if why.is_empty() { "Sign in with your Claude account. Your browser opens for it." } else { &why });
                if wide_button(ui, "Sign in with Claude") {
                    self.door_work(Door::SigningIn, |program| {
                        let _ = crate::help::claude(&program, false).args(["auth", "login"]).stdout(std::process::Stdio::null()).status();
                        match look_for(&program) {
                            Door::Out(_) => Door::Out("The sign-in wasn't finished.".into()),
                            door => door,
                        }
                    });
                }
                ui.add_space(6.0);
                // Not everybody has Claude: then a name, and a password for this computer.
                ui.label(RichText::new("No Claude, or a free one? Make an account on this computer").font(text(12.0)).color(look.faint));
                ui.add(egui::TextEdit::singleline(&mut self.typed_name).id(Id::unique("typed name")).font(text(13.5)).desired_width(240.0).margin(egui::Margin::symmetric(10, 7)).hint_text("Display name"));
                crate::start::password_field(ui, "new password", "Password, 6 letters or more", &mut self.lock.first);
                let last = crate::start::password_field(ui, "same password", "The same password again", &mut self.lock.again);
                let enter = last.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                let (first, again) = (&self.lock.first, &self.lock.again);
                let missing = match () {
                    _ if self.typed_name.trim().is_empty() => "A name is missing",
                    _ if first.chars().count() < crate::start::SHORTEST => "The password is too short",
                    _ if first != again => "The passwords are not the same",
                    _ => "",
                };
                let make = ui.add_enabled_ui(missing.is_empty(), |ui| look::button(ui, "Make the account", missing.is_empty(), 1.0).on_disabled_hover_text(missing).clicked()).inner;
                if (make || enter) && missing.is_empty()
                    && let Some(sealed) = crate::start::seal(first)
                {
                    self.saved.password = sealed;
                    self.lock = Default::default();
                    go = Some(self.typed_name.trim().chars().take(40).collect());
                }
            }
        }
        if !busy {
            ui.add_space(14.0);
            ui.label(RichText::new("By signing in you agree to these:").font(text(12.0)).color(look.faint));
            ui.horizontal(|ui| {
                ui.add_space(104.0);
                for (at, words) in [(2, "Terms of service"), (3, "Privacy")] {
                    if ui.link(RichText::new(words).font(text(12.0)).color(look.dim)).clicked() {
                        self.open_page(Page::Help, at);
                    }
                }
            });
        }
        if let Some(name) = go {
            (self.saved.you, self.saved.agreed) = (name, true);
            self.save();
        }
    }

    pub fn pick_face(&mut self) {
        self.dialog(&self.ctx.clone(), || rfd::FileDialog::new().add_filter("Pictures", &["png", "jpg", "jpeg", "gif", "webp"]).pick_file().map(News::Face));
    }

    /// Your picture and your name, in the settings.
    pub fn you_rows(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(64.0), Sense::hover());
            self.draw_face(ui, rect.center(), 60.0);
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 7.0;
                let mut name = self.saved.you.clone();
                ui.add(egui::TextEdit::singleline(&mut name).font(text(13.5)).desired_width(240.0).margin(egui::Margin::symmetric(9, 6))).on_hover_text("Your display name");
                if !name.trim().is_empty() {
                    self.saved.you = name.chars().take(40).collect();
                }
                ui.horizontal(|ui| {
                    if look::button(ui, "Profile picture", false, 1.0).clicked() {
                        self.pick_face();
                    }
                    if self.saved.face.is_some() && look::button(ui, "Remove", false, 1.0).clicked() {
                        self.saved.face = None;
                    }
                });
            });
        });
    }

    /// Your picture, or the first letter of your name.
    pub fn draw_face(&mut self, ui: &Ui, middle: egui::Pos2, wide: f32) {
        match self.saved.face.clone().and_then(|path| self.pictures.get(ui.ctx(), &path)) {
            Some(picture) => {
                // The middle of the picture, cut round.
                let size = picture.size_vec2();
                let part = Vec2::splat(size.min_elem()) / size;
                let uv = Rect::from_center_size(pos2(0.5, 0.5), part);
                ui.painter().add(egui::epaint::RectShape::filled(Rect::from_center_size(middle, Vec2::splat(wide)), wide / 2.0, Color32::WHITE).with_texture(picture.id(), uv));
            }
            None => look::face(ui.painter(), middle, wide, &self.saved.you),
        }
    }

    /// You, at the bottom of the sidebar.
    pub fn you_button(&mut self, ui: &mut Ui) {
        let look = now();
        let (rect, response) = ui.allocate_exact_size(vec2((ui.available_width() - 94.0).max(60.0), 32.0), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "You"));
        let warm = look::warm(ui, &response);
        if warm > 0.0 {
            ui.painter().rect_filled(rect, 8.0, mix(look.side, look.text, 0.06 * warm));
        }
        let middle = pos2(rect.left() + 17.0, rect.center().y);
        self.draw_face(ui, middle, 25.0 + 2.0 * warm);
        let new = self.new_news();
        self.status_dot(ui, middle, 25.0, new);
        let name = ui.painter().layout_job(crate::card::cut_job(&self.saved.you, bold(13.0), look.text, rect.width() - 56.0));
        let high = name.size().y;
        ui.painter().galley(pos2(middle.x + 22.0, middle.y - high / 2.0), name, look.text);
        icon(ui.painter(), pos2(rect.right() - 11.0, middle.y), 11.0, Icon::Up, look.faint);
        let mut go = None;
        let shown = egui::Popup::menu(&response).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_width(250.0);
            ui.spacing_mut().item_spacing.y = 4.0;
            go = self.news_list(ui);
            if go.is_some() {
                ui.close();
            }
            ui.separator();
            ui.label(RichText::new("Your display name").font(text(11.5)).color(look.faint));
            let mut name = self.saved.you.clone();
            ui.add(egui::TextEdit::singleline(&mut name).font(text(13.5)).desired_width(f32::INFINITY).margin(egui::Margin::symmetric(9, 6)));
            if !name.trim().is_empty() {
                self.saved.you = name.chars().take(40).collect();
            }
            ui.add_space(4.0);
            if menu_row(ui, Sign::Icon(Icon::Pencil), "Profile", &self.username(), false).clicked() {
                self.share = Some(crate::share::Open::Me);
                ui.close();
            }
            if menu_row(ui, Sign::Icon(Icon::Image), "Profile picture", "", false).clicked() {
                self.pick_face();
                ui.close();
            }
            if self.saved.face.is_some() && menu_row(ui, Sign::Icon(Icon::Close), "Remove profile picture", "", false).clicked() {
                self.saved.face = None;
                ui.close();
            }
            ui.separator();
            for (page, sign, name) in [(Page::Usage, Icon::Chart, "Plans and usage"), (Page::Vault, Icon::Vault, "Vault"), (Page::Addons, Icon::Layers, "Skills and plugins")] {
                if menu_row(ui, Sign::Icon(sign), name, "", false).clicked() {
                    self.open_page(page, 0);
                    ui.close();
                }
            }
            ui.separator();
            if menu_row(ui, Sign::Icon(Icon::Lock), "Sign out of Velora", "", false).on_hover_text("Your chats stay, and Claude stays signed in").clicked() {
                self.saved.you.clear();
                self.door = Door::Unknown;
                self.save();
                ui.close();
            }
        });
        // What you saw in the list is not new any more once you close it.
        let was = Id::unique("news were open");
        let open = shown.is_some();
        if !open && ui.data(|data| data.get_temp(was)).unwrap_or(false) {
            self.saved.news.iter_mut().for_each(|note| note.seen = true);
        }
        ui.data_mut(|data| data.insert_temp(was, open));
        if let Some(id) = go {
            self.go_to_news(id);
        }
    }
}

fn wide_button(ui: &mut Ui, words: &str) -> bool {
    let look = now();
    let (rect, response) = ui.allocate_exact_size(vec2(260.0, 40.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, words));
    let (warm, pressed) = (look::warm(ui, &response), look::pressed(ui, &response));
    ui.painter().rect_filled(rect.expand(1.5 * warm - 3.0 * pressed), 11.0, mix(look.main, Color32::WHITE, 0.3 * warm));
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, words, bold(14.0), look.back);
    response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

#[test]
fn only_the_display_name_is_read() {
    let settings = r#"{"oauthAccount": {"displayName": " Sunny ", "fullName": "Real Name", "emailAddress": "a@example.com"}}"#;
    assert_eq!(display_name(settings).as_deref(), Some("Sunny"));
    assert_eq!(display_name(r#"{"oauthAccount": {"fullName": "Real Name"}}"#), None);
    assert_eq!(display_name("{}"), None);
}
