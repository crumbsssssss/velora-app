//! The first start: your wallpaper, and a password for people who don't sign in with Claude.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Align2, Color32, Id, Layout, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

use crate::app::Velora;
use crate::look::{self, FABRICS, Icon, bold, icon, mix, now, text};
use crate::usage::News;

/// The wallpapers that Velora draws itself: how they are saved, and their names.
pub const WALLS: [(&str, &str); 4] = [("", "Dots"), ("lines", "Lines"), ("dawn", "Dawn"), ("plain", "Plain")];
pub const SHORTEST: usize = 6;

/// What the lock page knows.
#[derive(Default)]
pub struct Lock {
    pub locked: bool,
    pub first: String, // what you type; forgotten as soon as it was used
    pub again: String,
    pub wrong: u32,
    pub wait: Option<Instant>,
}

/// Only this is saved, never the password: random salt, and a slow hash (Argon2id).
pub fn seal(password: &str) -> Option<String> {
    let mut salt = [0; 16];
    getrandom::fill(&mut salt).ok()?;
    Some(format!("{}${}", hex(&salt), hex(&slow(password, &salt)?)))
}

pub fn fits(password: &str, sealed: &str) -> bool {
    let Some((salt, hash)) = sealed.split_once('$') else { return false };
    let salt: Option<Vec<u8>> = (0..salt.len() / 2).map(|at| salt.get(at * 2..at * 2 + 2).and_then(|two| u8::from_str_radix(two, 16).ok())).collect();
    let Some(found) = salt.and_then(|salt| slow(password, &salt)) else { return false };
    // (Looks at every letter, so the time it takes says nothing.)
    let found = hex(&found);
    found.len() == hash.len() && found.bytes().zip(hash.bytes()).fold(0, |all, (a, b)| all | (a ^ b)) == 0
}

fn slow(password: &str, salt: &[u8]) -> Option<[u8; 32]> {
    let mut out = [0; 32];
    argon2::Argon2::default().hash_password_into(password.as_bytes(), salt, &mut out).ok()?;
    Some(out)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// How long the loading screen takes, in seconds, and from when on you see Velora through it.
pub const SPLASH: f32 = 2.1;
pub const FADES: f32 = 0.86;

/// The loading screen: a current from each side flows into the V and fills it. It lands, opens its eyes, and the
/// name comes out of it. `part` goes from 0 to 1.
pub fn splash(ui: &mut Ui, part: f32) {
    let look = now();
    let all = ui.ctx().content_rect();
    // How far one step is that starts and ends at these times, soft at its end.
    let step = |from: f32, to: f32| 1.0 - (1.0 - ((part - from) / (to - from)).clamp(0.0, 1.0)).powi(3);
    let gone = ((part - FADES) / (1.0 - FADES)).clamp(0.0, 1.0);
    ui.painter().rect_filled(all, 0.0, look.back.gamma_multiply(1.0 - gone));
    ui.multiply_opacity((1.0 - gone * 1.6).max(0.0));

    let name = ui.painter().layout_no_wrap("Velora".into(), look::title(60.0), look.text);
    let (size, gap) = (112.0, 16.0);
    // First it is in the middle, then it makes room for its name.
    let aside = step(0.46, 0.68);
    let home = pos2(all.center().x - (name.size().x + gap) / 2.0 * aside, all.center().y - 8.0);

    // The currents: each comes from its side of the window, over an arm of the V, down to its foot.
    let flow = ((part - 0.02) / 0.36).clamp(0.0, 1.0);
    let flow = flow * flow * (3.0 - 2.0 * flow);
    let calm = 1.0 - step(0.36, 0.5);
    for (side, color) in [(-1.0f32, look.glow[1]), (1.0, look.glow[2])] {
        let arm = home + vec2(side * 0.29, -0.21) * size;
        let foot = home + vec2(0.0, 0.2) * size;
        let points: Vec<_> = (0..=90)
            .map(|at| {
                let t = at as f32 / 90.0;
                if t < 0.75 {
                    // A wave that gets smaller on its way.
                    let t = t / 0.75;
                    let x = egui::lerp(all.center().x + side * all.width() * 0.5..=arm.x, 1.0 - (1.0 - t).powf(1.4));
                    pos2(x, arm.y + (t * 9.0 + side).sin() * 34.0 * (1.0 - t).powf(1.2))
                } else {
                    arm + (foot - arm) * ((t - 0.75) / 0.25)
                }
            })
            .collect();
        let head = flow * 1.3;
        // Strong at its head, thin at its tail.
        let strong = |at: usize| {
            let behind = head - at as f32 / 90.0;
            if behind < 0.0 { (1.0 + behind / 0.03).max(0.0) * calm } else { (1.0 - behind / 0.55).max(0.0) * calm }
        };
        ribbon(ui.painter(), &points, |at| (1.0 + 7.0 * strong(at), color.gamma_multiply(0.16 * strong(at))));
        ribbon(ui.painter(), &points, |at| (0.4 + 1.7 * strong(at), color.gamma_multiply(0.95 * strong(at).sqrt())));
    }

    // The V fills from its arms down to its foot, and lands with a small bounce.
    let fill = step(0.24, 0.44);
    if fill > 0.0 {
        let since = ((part - 0.40) * SPLASH).max(0.0);
        let bounce = (since * 17.0).sin() * (-since * 6.5).exp() * 0.13;
        let wide = vec2(size * (1.0 + bounce), size * (1.0 - bounce));
        let ground = home.y + size * 0.36;
        let rect = Rect::from_center_size(pos2(home.x, ground - 0.36 * wide.y), wide);
        let open = step(0.47, 0.56) * (1.0 - blink(part, 0.70));
        let mut shown = rect.with_max_y(rect.top() + rect.height() * fill).expand2(vec2(rect.width() * 0.2, 0.0));
        shown.min.y -= rect.height() * 0.3; // (room for a hat)
        look::arriving(&ui.painter().with_clip_rect(shown), rect, open);
    }

    // The letters come one after the other.
    let mut x = home.x + size / 2.0 + gap;
    for (at, letter) in "Velora".chars().enumerate() {
        let t = step(0.50 + 0.025 * at as f32, 0.68 + 0.025 * at as f32);
        let letter = ui.painter().layout_no_wrap(letter.into(), look::title(60.0), Color32::PLACEHOLDER);
        let wide = letter.size().x;
        if t > 0.0 {
            ui.painter().galley(pos2(x - 16.0 * (1.0 - t), home.y - letter.size().y / 2.0), letter, look.text.gamma_multiply(t));
        }
        x += wide;
    }
}

/// One smooth line whose width (to each side) and colour change on the way. Its edges are soft.
fn ribbon(painter: &egui::Painter, points: &[egui::Pos2], look: impl Fn(usize) -> (f32, Color32)) {
    let mut mesh = egui::Mesh::default();
    for (at, point) in points.iter().enumerate() {
        let way = points[(at + 1).min(points.len() - 1)] - points[at.saturating_sub(1)];
        let out = way.normalized().rot90();
        let (wide, color) = look(at);
        for (far, color) in [(-wide - 1.0, Color32::TRANSPARENT), (-wide * 0.4, color), (wide * 0.4, color), (wide + 1.0, Color32::TRANSPARENT)] {
            mesh.colored_vertex(*point + out * far, color);
        }
        if at > 0 {
            let now = 4 * at as u32;
            for side in now..now + 3 {
                mesh.add_triangle(side, side + 1, side - 4);
                mesh.add_triangle(side + 1, side - 3, side - 4);
            }
        }
    }
    painter.add(mesh);
}

/// Closed for a moment around this time: 0 open, 1 closed.
fn blink(part: f32, at: f32) -> f32 {
    (1.0 - (part - at).abs() / 0.035).clamp(0.0, 1.0)
}

/// A page in the middle of the window, before Velora itself.
fn page(ui: &mut Ui, size: Vec2, name: &str) -> Ui {
    let all = ui.max_rect();
    ui.painter().rect_filled(all, 0.0, now().back);
    let bar = Rect::from_min_size(all.min, vec2(all.width(), 42.0));
    crate::shell::drag_window(ui, bar);
    if crate::shell::window_buttons(ui, bar) {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
    }
    let place = Rect::from_center_size(all.center(), size);
    ui.new_child(egui::UiBuilder::new().id_salt(name).max_rect(place).layout(Layout::top_down(Align::Center)))
}

pub fn password_field(ui: &mut Ui, id: &str, hint: &str, words: &mut String) -> egui::Response {
    ui.add(egui::TextEdit::singleline(words).id(Id::unique(id)).password(true).font(text(13.5)).desired_width(260.0).margin(egui::Margin::symmetric(10, 7)).hint_text(hint))
}

impl Velora {
    /// Who are you? Only for accounts with a password.
    pub fn lock_page(&mut self, ui: &mut Ui) {
        let look = now();
        let mut ui = page(ui, vec2(320.0, 330.0), "lock");
        let ui = &mut ui;
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(92.0), Sense::hover());
        look::mascot(ui, rect, look::Mood::Calm);
        ui.add_space(8.0);
        ui.label(RichText::new(format!("Hi, {}", self.saved.you)).font(look::title(24.0)).color(look.text));
        ui.add_space(10.0);
        let left = self.lock.wait.and_then(|until| until.checked_duration_since(Instant::now())).map_or(0, |left| left.as_secs() + 1);
        let field = ui.add_enabled_ui(left == 0, |ui| password_field(ui, "password", "Your password", &mut self.lock.first)).inner;
        let enter = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        ui.add_space(8.0);
        let click = look::button(ui, "Open Velora", true, 1.1).clicked();
        if (enter || click) && left == 0 && !self.lock.first.is_empty() {
            let typed = std::mem::take(&mut self.lock.first);
            if fits(&typed, &self.saved.password) {
                self.lock = Lock::default();
                return;
            }
            self.lock.wrong += 1;
            if self.lock.wrong.is_multiple_of(5) {
                self.lock.wait = Some(Instant::now() + Duration::from_secs(30));
            }
        }
        ui.add_space(8.0);
        if left > 0 {
            ui.label(RichText::new(format!("Too many tries. Wait {left} seconds.")).font(text(12.5)).color(look::RED));
            ui.ctx().request_repaint_after_secs(1.0);
        } else if self.lock.wrong > 0 {
            ui.label(RichText::new("That is not the password.").font(text(12.5)).color(look::RED));
        }
    }

    /// The last step of the first start.
    pub fn wall_page(&mut self, ui: &mut Ui) {
        let look = now();
        let all = ui.max_rect();
        ui.painter().rect_filled(all, 0.0, look.back);
        self.wallpaper(ui, all);
        let mut ui = ui.new_child(egui::UiBuilder::new().id_salt("behind").max_rect(all));
        let place = Rect::from_center_size(all.center(), vec2(700.0, (all.height() - 130.0).clamp(300.0, 640.0)));
        ui.painter().rect(place.expand(22.0), 20.0, look.card, Stroke::new(1.0, look.line), StrokeKind::Inside);
        let bar = Rect::from_min_size(all.min, vec2(all.width(), 42.0));
        crate::shell::drag_window(&mut ui, bar);
        if crate::shell::window_buttons(&mut ui, bar) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let mut ui = ui.new_child(egui::UiBuilder::new().id_salt("walls").max_rect(place).layout(Layout::top_down(Align::Min)));
        let ui = &mut ui;
        ui.vertical_centered(|ui| {
            ui.label(RichText::new("Pick your wallpaper").font(look::title(24.0)).color(look.text));
            ui.label(RichText::new("First the colours, then what is behind your chats. You can change it later in the settings.").font(text(13.5)).color(look.dim));
        });
        ui.add_space(14.0);
        let high = (place.bottom() - ui.cursor().top() - 56.0).max(100.0);
        let picked = egui::ScrollArea::vertical().id_salt("looks").max_height(high).min_scrolled_height(high).show(ui, |ui| {
            let colours = self.colour_tiles(ui);
            ui.add_space(12.0);
            self.wall_tiles(ui) | colours
        });
        self.wall_picked |= picked.inner;
        ui.add_space(16.0);
        ui.vertical_centered(|ui| {
            ui.add_enabled_ui(self.wall_picked, |ui| {
                if look::button(ui, if self.wall_picked { "Done" } else { "Pick one first" }, self.wall_picked, 1.2).clicked() {
                    self.saved.wall_done = true;
                    self.save();
                }
            });
        });
    }

    /// The colours to pick from. True: you picked one.
    pub fn colour_tiles(&mut self, ui: &mut Ui) -> bool {
        let mut any = false;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(12.0, 12.0);
            for at in (0..FABRICS.len()).chain([look::OWN_THEME]) {
                let fabric = look::theme(at);
                let (rect, response) = ui.allocate_exact_size(vec2(150.0, 96.0), Sense::click());
                let picked = at == self.saved.fabric;
                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, picked, fabric.name));
                let box_ = Rect::from_min_size(rect.min, vec2(rect.width(), 72.0));
                ui.painter().rect_filled(box_, 9.0, fabric.back);
                let scene = scene_of(at);
                if !scene.is_empty() {
                    let seen = Rect::from_min_max(box_.min + vec2(36.0, 0.0), box_.max - vec2(1.0, 0.0));
                    crate::scene::draw(&ui.painter().with_clip_rect(seen.intersect(ui.clip_rect())), box_, scene, 3.0);
                }
                ui.painter().rect_filled(Rect::from_min_size(box_.min, vec2(36.0, 72.0)), egui::CornerRadius { nw: 9, sw: 9, ne: 0, se: 0 }, fabric.side);
                ui.painter().rect_filled(Rect::from_min_size(box_.min + vec2(48.0, 14.0), vec2(60.0, 6.0)), 3.0, fabric.text);
                ui.painter().rect_filled(Rect::from_min_size(box_.min + vec2(48.0, 27.0), vec2(84.0, 6.0)), 3.0, fabric.faint);
                ui.painter().rect_filled(Rect::from_min_size(box_.min + vec2(48.0, 46.0), vec2(30.0, 13.0)), 4.0, fabric.main);
                tile_edge(ui, box_, rect, fabric.name, picked);
                if response.clicked() {
                    any = true;
                    self.use_theme(ui.ctx(), at);
                }
            }
        });
        if self.saved.fabric == look::OWN_THEME {
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                for (at, name) in ["Background", "Buttons", "Outline and logo"].into_iter().enumerate() {
                    ui.label(RichText::new(name).font(text(13.0)).color(now().dim));
                    if ui.color_edit_button_srgb(&mut self.saved.theme_own[at]).changed() {
                        look::mix_theme(self.saved.theme_own);
                        ui.data_mut(|data| data.insert_temp(Id::unique("coat mixed"), true));
                    }
                    ui.add_space(14.0);
                }
            });
        }
        self.dress_when_mixed(ui);
        any
    }

    /// Another theme. Some bring a wallpaper; when you leave them, you get your old one back.
    pub fn use_theme(&mut self, ctx: &egui::Context, number: usize) {
        let scene = scene_of(number);
        if !scene.is_empty() {
            if !crate::scene::is_scene(&self.saved.wall) {
                self.saved.wall_before = Some(self.saved.wall.clone());
            }
            self.saved.wall = scene.into();
        } else if self.saved.wall == scene_of(self.saved.fabric) && !self.saved.wall.is_empty() {
            self.saved.wall = self.saved.wall_before.take().unwrap_or_default();
        }
        self.saved.fabric = number;
        self.dress(ctx);
    }

    /// Shows the theme and the mascot that are picked now: in the windows, the taskbar and on the shortcuts.
    pub fn dress(&mut self, ctx: &egui::Context) {
        look::mix_theme(self.saved.theme_own);
        look::wear(self.saved.coat, self.saved.coat_own);
        look::use_fabric(ctx, self.saved.fabric);
        self.icon = std::sync::Arc::new(look::window_icon());
        crate::dress::change();
    }

    /// You mixed a colour: the menus and icons follow when you let go.
    fn dress_when_mixed(&mut self, ui: &Ui) {
        if !ui.input(|input| input.pointer.any_down()) && ui.data_mut(|data| data.remove_temp::<bool>(Id::unique("coat mixed"))).is_some() {
            self.dress(ui.ctx());
        }
    }

    /// The colours of the mascot.
    pub fn coat_tiles(&mut self, ui: &mut Ui) {
        let mut pick = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(12.0, 12.0);
            for at in 0..=look::OWN_COAT {
                let name = look::COATS.get(at).map_or("Your own colours", |coat| coat.0);
                let (rect, response) = ui.allocate_exact_size(vec2(126.0, 112.0), Sense::click());
                let picked = at == self.saved.coat;
                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, picked, name));
                let box_ = Rect::from_min_size(rect.min, vec2(rect.width(), 88.0));
                ui.painter().rect_filled(box_, 9.0, now().side);
                let warm = look::warm(ui, &response);
                look::paint_dressed(ui.painter(), Rect::from_center_size(box_.center() + vec2(0.0, 5.0), Vec2::splat(56.0 + 5.0 * warm)), true, 0.0, at);
                tile_edge(ui, box_, rect, name, picked);
                if response.clicked() {
                    pick = Some(at);
                }
            }
        });
        if self.saved.coat == look::OWN_COAT {
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                for (at, name) in ["Light colour", "Dark colour"].into_iter().enumerate() {
                    ui.label(RichText::new(name).font(text(13.0)).color(now().dim));
                    if ui.color_edit_button_srgb(&mut self.saved.coat_own[at]).changed() {
                        look::wear(self.saved.coat, self.saved.coat_own);
                        ui.data_mut(|data| data.insert_temp(Id::unique("coat mixed"), true));
                    }
                    ui.add_space(14.0);
                }
            });
        }
        self.dress_when_mixed(ui);
        if let Some(at) = pick {
            self.saved.coat = at;
            self.dress(ui.ctx());
        }
    }

    /// What lies behind your chats. True: you picked one.
    pub fn wall_tiles(&mut self, ui: &mut Ui) -> bool {
        let mut any = false;
        let own = !walls().any(|(key, _)| key == self.saved.wall);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(12.0, 12.0);
            for (key, name) in walls().chain([("own", "Your own picture")]) {
                let (rect, response) = ui.allocate_exact_size(vec2(126.0, 96.0), Sense::click());
                let picked = if key == "own" { own } else { self.saved.wall == key };
                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, picked, name));
                let box_ = Rect::from_min_size(rect.min, vec2(rect.width(), 72.0));
                ui.painter().rect_filled(box_, 9.0, now().back);
                let inside = ui.new_child(egui::UiBuilder::new().max_rect(box_));
                if key != "own" {
                    draw(&inside.painter().with_clip_rect(box_.intersect(ui.clip_rect())), box_, key, 3.0);
                } else if own {
                    self.own_wall(&inside, box_, 0.0);
                } else {
                    icon(ui.painter(), box_.center(), 20.0, Icon::Image, now().dim);
                }
                tile_edge(ui, box_, rect, name, picked);
                if response.clicked() && key == "own" {
                    self.dialog(ui.ctx(), || rfd::FileDialog::new().add_filter("Pictures", &["png", "jpg", "jpeg", "gif", "webp"]).pick_file().map(News::Wall));
                } else if response.clicked() {
                    any = true;
                    self.saved.wall = key.into();
                }
            }
        });
        any
    }

    /// You picked a picture. Velora keeps its own copy, so it stays when you move the file.
    pub fn use_wall(&mut self, file: PathBuf) {
        let end = file.extension().map(|end| end.to_string_lossy().to_lowercase()).unwrap_or("png".into());
        let mine = crate::space::data_dir().join(format!("wallpaper-{}.{end}", chrono::Utc::now().timestamp()));
        if std::fs::copy(&file, &mine).is_ok() {
            self.saved.wall = mine.display().to_string();
            self.wall_picked = true;
            self.save();
        }
    }

    /// Paints what is behind the canvas. False: the usual dots belong there.
    pub fn wallpaper(&mut self, ui: &Ui, view: Rect) -> bool {
        match self.saved.wall.as_str() {
            "" => false,
            key if walls().any(|(known, _)| known == key) => {
                // It only moves while you look at Velora.
                let id = Id::unique("wallpaper time");
                let mut time = ui.data(|data| data.get_temp::<f32>(id)).unwrap_or(3.0);
                if crate::scene::is_scene(key) && !self.saved.still && ui.input(|input| input.focused) {
                    time += ui.input(|input| input.unstable_dt).min(0.1);
                    ui.data_mut(|data| data.insert_temp(id, time));
                    ui.ctx().request_repaint_after_secs(1.0 / 30.0);
                }
                draw(&ui.painter().with_clip_rect(view), view, key, time);
                true
            }
            _ => self.own_wall(ui, view, 0.45),
        }
    }

    /// Your picture fills everything; `veil` makes it calmer, so the chats stay easy to read.
    fn own_wall(&mut self, ui: &Ui, view: Rect, veil: f32) -> bool {
        let Some(picture) = self.pictures.get(ui.ctx(), &PathBuf::from(&self.saved.wall)) else { return false };
        let size = picture.size_vec2();
        let part = view.size() / (size * (view.size() / size).max_elem());
        let uv = Rect::from_center_size(pos2(0.5, 0.5), part);
        let painter = ui.painter().with_clip_rect(view.intersect(ui.clip_rect()));
        painter.add(egui::epaint::RectShape::filled(view, if veil == 0.0 { 9.0 } else { 0.0 }, Color32::WHITE).with_texture(picture.id(), uv));
        painter.rect_filled(view, 0.0, now().back.gamma_multiply(veil));
        true
    }
}

fn tile_edge(ui: &Ui, box_: Rect, rect: Rect, name: &str, picked: bool) {
    let edge = if picked { Stroke::new(2.0, now().text) } else { Stroke::new(1.0, now().line) };
    ui.painter().rect_stroke(box_, 9.0, edge, StrokeKind::Outside);
    ui.painter().text(pos2(rect.left() + 2.0, rect.bottom()), Align2::LEFT_BOTTOM, name, if picked { bold(12.5) } else { text(12.5) }, if picked { now().text } else { now().dim });
}

/// All wallpapers Velora has.
fn walls() -> impl Iterator<Item = (&'static str, &'static str)> {
    WALLS.into_iter().chain(crate::scene::SCENES)
}

/// The wallpaper a theme brings along. Empty: none.
pub fn scene_of(theme: usize) -> &'static str {
    match FABRICS.get(theme).map_or("", |fabric| fabric.name) {
        "Christmas" => "snow",
        "Ocean" => "ocean",
        "Sunset" => "sunset",
        "Sakura" => "sakura",
        "Galaxy" => "galaxy",
        "Aurora" => "aurora",
        _ => "",
    }
}

fn draw(painter: &egui::Painter, view: Rect, key: &str, time: f32) {
    if crate::scene::is_scene(key) {
        return crate::scene::draw(painter, view, key, time);
    }
    let look = now();
    let step = 26.0;
    let line = mix(look.back, look.text, 0.055);
    match key {
        "" => {
            for x in 0..(view.width() / 14.0) as i32 + 1 {
                for y in 0..(view.height() / 14.0) as i32 + 1 {
                    painter.circle_filled(view.min + vec2(x as f32, y as f32) * 14.0 + Vec2::splat(7.0), 0.9, mix(look.back, look.text, 0.2));
                }
            }
        }
        "lines" => {
            for x in 1..(view.width() / step) as i32 + 1 {
                painter.vline(view.left() + x as f32 * step, view.y_range(), Stroke::new(1.0, line));
            }
            for y in 1..(view.height() / step) as i32 + 1 {
                painter.hline(view.x_range(), view.top() + y as f32 * step, Stroke::new(1.0, line));
            }
        }
        "dawn" => {
            // Calm at the top, and the colour of the theme at the bottom, like shortly before the sun comes up.
            let mut mesh = egui::Mesh::default();
            let rows = [(0.0, 0.0), (0.45, 0.02), (0.75, 0.10), (1.0, 0.30)];
            for (at, much) in rows {
                for x in [view.left(), view.right()] {
                    mesh.colored_vertex(pos2(x, view.top() + view.height() * at), mix(look.back, look.main, much));
                }
            }
            for row in 0..rows.len() as u32 - 1 {
                mesh.add_triangle(row * 2, row * 2 + 1, row * 2 + 2);
                mesh.add_triangle(row * 2 + 2, row * 2 + 1, row * 2 + 3);
            }
            painter.add(egui::Shape::mesh(mesh));
        }
        _ => {}
    }
}

#[test]
fn a_password_is_never_saved_itself() {
    let sealed = seal("correct horse").unwrap();
    assert!(!sealed.contains("horse") && fits("correct horse", &sealed));
    assert!(!fits("correct horsf", &sealed) && !fits("", &sealed) && !fits("x", "") && !fits("x", "zz$zz"));
    assert_ne!(sealed, seal("correct horse").unwrap());
}
