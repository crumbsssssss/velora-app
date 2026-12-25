//! Who you are. Velora has no server: you pick an AI on this computer, and Velora asks that program whether you are
//! signed in there. From Claude it takes over the display name and the plan, from Codex the plan. Your address, your full name and your keys are never read into Velora.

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

/// The AIs that can say whether you are signed in, and open the browser for it.
fn can_tell(ai: &str) -> bool {
    ["claude", "codex"].contains(&ai)
}

fn look_for(ai: &crate::ai::Ai, program: &Path) -> Door {
    if ai.key == "codex" {
        return match crate::codex::look(ai) {
            Ok((_, usage)) => Door::In { name: String::new(), plan: usage.plan },
            Err(why) if why.starts_with("Sign in") => Door::Out(String::new()),
            Err(_) => Door::Out("Codex gave no answer.".into()),
        };
    }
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
    Door::In { name: name.unwrap_or_default(), plan }
}

impl Velora {
    /// Asks the AI you picked, away from the window.
    fn door_work(&mut self, state: Door, login: bool) {
        let key = self.accounts.with.clone().unwrap_or_default();
        self.door = state;
        let Some((ai, program)) = self.ai(&key).and_then(|ai| Some((ai.clone(), ai.program()?))).filter(|_| !cfg!(test)) else {
            self.door = Door::Out("This AI isn't on this computer any more.".into());
            return;
        };
        let (send, ctx) = (self.desk.send.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            if login {
                let args: &[&str] = if key == "codex" { &["login"] } else { &["auth", "login"] };
                let _ = crate::help::claude(&program, false).args(args).stdout(std::process::Stdio::null()).status();
            }
            let door = match look_for(&ai, &program) {
                Door::Out(_) if login => Door::Out("The sign-in wasn't finished.".into()),
                door => door,
            };
            let _ = send.send(News::Door(key, door));
            ctx.request_repaint();
        });
    }

    /// You picked an AI for a new account. ("" is none.)
    pub fn sign_in_with(&mut self, key: &str) {
        (self.accounts.with, self.lock, self.typed_name) = (Some(key.into()), Default::default(), String::new());
        if can_tell(key) {
            self.door_work(Door::Looking, false);
        } else {
            self.door = Door::In { name: String::new(), plan: String::new() };
        }
    }

    /// The AI answered. An answer for one you went back from doesn't count.
    pub fn came(&mut self, ai: &str, door: Door) {
        if self.accounts.with.as_deref() != Some(ai) {
            return;
        }
        if let Door::In { name, .. } = &door {
            self.typed_name = name.clone();
        }
        self.door = door;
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
        // Three steps: which account, which AI for a new one, and its name.
        let list = self.accounts.with.is_none() && !self.accounts.adding && !self.accounts.all.is_empty();
        let with = self.accounts.with.clone();
        let ai = with.as_deref().and_then(|key| self.ai(key)).map_or("AI".to_string(), |ai| ai.name.clone());
        let place = Rect::from_center_size(all.center(), vec2(340.0, 580.0_f32.min(all.height() - 60.0)));
        let mut ui = ui.new_child(egui::UiBuilder::new().id_salt("welcome").max_rect(place).layout(Layout::top_down(Align::Center)));
        let ui = &mut ui;
        let busy = with.is_some() && matches!(self.door, Door::Looking | Door::SigningIn);
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(92.0), Sense::hover());
        look::mascot(ui, rect, if busy { look::Mood::Busy } else if response.hovered() { look::Mood::Happy } else { look::Mood::Calm });
        ui.add_space(8.0);
        let say = |ui: &mut Ui, title: &str, words: &str| {
            ui.label(RichText::new(title).font(look::title(24.0)).color(look.text));
            ui.add(egui::Label::new(RichText::new(words).font(text(13.5)).color(look.dim)).wrap().halign(Align::Center));
            ui.add_space(14.0);
        };
        let mut back = false;
        if list {
            say(ui, "Who is there?", if self.at_work() { "Some chats still work. Another account stops them." } else { "Every account has its own chats and settings." });
            self.account_rows(ui);
            ui.add_space(8.0);
            if look::button(ui, "Add an account", false, 1.0).clicked() {
                self.accounts.adding = true;
            }
        } else if with.is_none() {
            say(ui, if self.accounts.all.is_empty() { "Welcome to Velora" } else { "Add an account" }, "Sign in with an AI you have on this computer.");
            self.pick_rows(ui);
            back = !self.accounts.all.is_empty();
        } else {
            back = true;
            match self.door.clone() {
                Door::Unknown | Door::Looking => say(ui, "One moment", &format!("Looking for your {ai} account...")),
                Door::SigningIn => say(ui, "One moment", "Your browser opened. Finish the sign-in there, then come back."),
                Door::In { name, plan } => {
                    let title = if name.is_empty() { "Almost done".to_string() } else { format!("Hi, {name}") };
                    let words = match with.as_deref() {
                        Some("") => "Pick a name and a password for this computer.".to_string(),
                        Some(key) if !can_tell(key) => format!("{ai} is on this computer. Pick your name in Velora."),
                        _ if plan.is_empty() => format!("Your {ai} account was found."),
                        _ => format!("Your {ai} account was found. {plan} plan."),
                    };
                    say(ui, &title, &words);
                    self.name_form(ui);
                }
                Door::Out(why) => {
                    say(ui, &format!("Sign in with {ai}"), if why.is_empty() { "Your browser opens for it." } else { &why });
                    if wide_button(ui, "Open the browser") {
                        self.door_work(Door::SigningIn, true);
                    }
                }
            }
        }
        if back {
            ui.add_space(8.0);
            if look::button(ui, "Back", false, 1.0).clicked() {
                if self.accounts.with.take().is_none() {
                    self.accounts.adding = false;
                }
                (self.door, self.lock) = (Door::Unknown, Default::default());
            }
        }
        if !busy && !list {
            ui.add_space(12.0);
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
        let (face, name) = (self.saved.face.clone(), self.saved.you.clone());
        self.face_of(ui, middle, wide, &face, &name);
    }

    pub fn face_of(&mut self, ui: &Ui, middle: egui::Pos2, wide: f32, face: &Option<PathBuf>, name: &str) {
        match face.clone().and_then(|path| self.pictures.get(ui.ctx(), &path)) {
            Some(picture) => {
                // The middle of the picture, cut round.
                let size = picture.size_vec2();
                let part = Vec2::splat(size.min_elem()) / size;
                let uv = Rect::from_center_size(pos2(0.5, 0.5), part);
                ui.painter().add(egui::epaint::RectShape::filled(Rect::from_center_size(middle, Vec2::splat(wide)), wide / 2.0, Color32::WHITE).with_texture(picture.id(), uv));
            }
            None => look::face(ui.painter(), middle, wide, name),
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
        let (mut go, mut leave) = (None, None);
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
            let others: Vec<_> = self.accounts.all.iter().filter(|one| one.id != self.accounts.open).take(5).cloned().collect();
            for one in others {
                let sign = if one.ai.is_empty() { Sign::Icon(Icon::Lock) } else { look::ai_sign(&one.ai) };
                if menu_row(ui, sign, &crate::ai::first_line(&one.name, 24), "Change to", false).clicked() {
                    leave = Some(Leave::To(one.id));
                    ui.close();
                }
            }
            if menu_row(ui, Sign::Icon(Icon::Plus), "Add an account", "", false).clicked() {
                leave = Some(Leave::Add);
                ui.close();
            }
            if menu_row(ui, Sign::Icon(Icon::Lock), "Log out", "", false).on_hover_text("Your chats stay, and your AIs stay signed in").clicked() {
                leave = Some(Leave::Out);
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
        match leave {
            // Chats that still work are never stopped without a word: the next page says it.
            Some(Leave::To(id)) if !self.at_work() => self.open_account(id),
            Some(Leave::Add) => self.log_out(true),
            Some(_) => self.log_out(false),
            None => {}
        }
    }
}

enum Leave {
    To(u64),
    Add,
    Out,
}

pub fn wide_button(ui: &mut Ui, words: &str) -> bool {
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
