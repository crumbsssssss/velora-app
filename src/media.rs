//! A card for photos and videos: look at them, play them, and save a copy where you want. Photos are drawn by Velora
//! itself, videos by the same hidden browser as the live preview.

use std::path::{Path, PathBuf};

use eframe::egui::{self, Align2, Id, RichText, Sense, Ui, pos2, vec2};

use crate::app::Velora;
use crate::look::{self, Icon, icon_button, mix, now, text};
use crate::space::{Card, Kind};

pub const KEY: &str = "media"; // how it is saved: a widget with this name; its files are the lines of its text
pub const NAME: &str = "Photos and videos";
pub const SIZE: (f32, f32) = (520.0, 420.0);
const PHOTOS: [&str; 6] = ["png", "jpg", "jpeg", "gif", "webp", "bmp"];
const VIDEOS: [&str; 4] = ["mp4", "webm", "mov", "m4v"];

fn ends(path: &Path, all: &[&str]) -> bool {
    path.extension().and_then(|end| end.to_str()).is_some_and(|end| all.contains(&end.to_lowercase().as_str()))
}

pub fn is_video(path: &Path) -> bool {
    ends(path, &VIDEOS)
}

pub fn is_media(path: &Path) -> bool {
    ends(path, &PHOTOS) || is_video(path)
}

/// Asks where to, and saves a copy there. `done` is where the card reads that it worked.
pub fn download(ctx: &egui::Context, path: &Path, done: Id) {
    if cfg!(test) {
        ctx.data_mut(|data| data.insert_temp(done, "Saved".to_string()));
        return;
    }
    let (ctx, path) = (ctx.clone(), path.to_path_buf());
    let ask = move || {
        let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
        let mut window = rfd::FileDialog::new().set_title("Save a copy").set_file_name(name);
        let downloads = crate::ai::home().join("Downloads");
        if downloads.is_dir() {
            window = window.set_directory(downloads);
        }
        let Some(to) = window.save_file() else { return };
        // (Copying a file onto itself would empty it.)
        let same = to.canonicalize().ok().is_some_and(|to| path.canonicalize().is_ok_and(|path| path == to));
        let words = if same { "Saved".into() } else { std::fs::copy(&path, &to).map_or_else(|error| format!("Not saved: {error}"), |_| "Saved".into()) };
        ctx.data_mut(|data| data.insert_temp(done, words));
        ctx.request_repaint();
    };
    if cfg!(target_os = "macos") { ask() } else { _ = std::thread::spawn(ask) }
}

fn pick(card: &Card, ctx: &egui::Context) {
    if cfg!(test) {
        return;
    }
    let (found, ctx) = (card.live.media_pick.clone(), ctx.clone());
    let ask = move || {
        let all: Vec<&str> = PHOTOS.into_iter().chain(VIDEOS).collect();
        found.lock().unwrap().extend(rfd::FileDialog::new().add_filter("Photos and videos", &all).pick_files().unwrap_or_default());
        ctx.request_repaint();
    };
    if cfg!(target_os = "macos") { ask() } else { _ = std::thread::spawn(ask) }
}

/// Puts files at the end, each one once.
fn put(card: &mut Card, files: impl IntoIterator<Item = PathBuf>) {
    for file in files.into_iter().filter(|file| is_media(file)) {
        let line = file.display().to_string();
        if !card.text.lines().any(|old| old == line) {
            card.text += &format!("{}{line}", if card.text.is_empty() { "" } else { "\n" });
        }
    }
}

pub fn show(ui: &mut Ui, card: &mut Card, k: f32) {
    let look = now();
    let new = std::mem::take(&mut *card.live.media_pick.lock().unwrap());
    if !new.is_empty() {
        put(card, new);
        card.live.media_at = card.text.lines().count().saturating_sub(1);
    }
    let files: Vec<PathBuf> = card.text.lines().map(PathBuf::from).collect();
    if files.is_empty() {
        let (rect, response) = ui.allocate_exact_size(ui.available_size().max(vec2(60.0, 60.0)), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Add photos or videos"));
        let warm = look::warm(ui, &response);
        ui.painter().rect_filled(rect, 10.0 * k, mix(look.side, look.text, 0.04 * warm));
        look::lively(ui.painter(), rect.center() - vec2(0.0, 16.0 * k), 34.0 * k, Icon::Image, mix(look.dim, look.text, warm), warm, look::pressed(ui, &response));
        ui.painter().text(rect.center() + vec2(0.0, 20.0 * k), Align2::CENTER_CENTER, "Add photos or videos", text(13.5 * k), look.text);
        ui.painter().text(rect.center() + vec2(0.0, 40.0 * k), Align2::CENTER_CENTER, "What your AIs make can come here too", text(12.0 * k), look.faint);
        if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            pick(card, ui.ctx());
        }
        return;
    }
    let at = card.live.media_at.min(files.len() - 1);
    let path = files[at].clone();
    let saved = Id::unique(("media saved", card.id, at));
    let mut to = at;

    // Below: one before, one after, which one it is, and what you can do with it.
    let row = 32.0 * k;
    let strip = if files.len() > 1 { 52.0 * k } else { 0.0 };
    let room = (ui.available_size() - vec2(0.0, row + strip + 8.0 * k)).max(vec2(60.0, 40.0));
    let (rect, response) = ui.allocate_exact_size(room, Sense::click_and_drag());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, path.file_name().unwrap_or_default().to_string_lossy()));
    ui.painter().rect_filled(rect, 10.0 * k, look.side);
    if !path.is_file() {
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, "This file isn't there any more", text(13.0 * k), look.dim);
    } else if is_video(&path) {
        if card.live.runs {
            crate::preview::play(ui, card, &path, rect, &response, k);
        } else {
            let warm = look::warm(ui, &response);
            ui.painter().circle_filled(rect.center(), (27.0 + 2.0 * warm) * k, look.main);
            look::lively(ui.painter(), rect.center() + vec2(1.5 * k, 0.0), 24.0 * k, Icon::Play, look.back, warm, look::pressed(ui, &response));
            if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                card.live.runs = true;
            }
        }
    } else if let Some(texture) = card.live.photos.get(ui.ctx(), &path) {
        let size = texture.resolution_vec2();
        let size = size * (rect.size() / size).min_elem();
        egui::Image::new(&texture).corner_radius(10.0 * k).paint_at(ui, egui::Rect::from_center_size(rect.center(), size));
    } else {
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, "This picture can't be shown", text(13.0 * k), look.dim);
    }

    let mut gone = false;
    ui.allocate_ui(vec2(ui.available_width(), row), |ui| ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0 * k;
        if look::button(ui, "Download", true, 0.95 * k).on_hover_text("Saves a copy where you want").clicked() {
            download(ui.ctx(), &path, saved);
        }
        if icon_button(ui, Icon::Folder, 26.0 * k, "Show its folder").clicked() {
            crate::chat::open_outside(&path.parent().unwrap_or(&path).display().to_string());
        }
        if icon_button(ui, Icon::Plus, 26.0 * k, "Add more").clicked() {
            pick(card, ui.ctx());
        }
        gone = icon_button(ui, Icon::Trash, 26.0 * k, "Take it off this card. The file stays").clicked();
        let words = ui.data(|data| data.get_temp::<String>(saved)).unwrap_or_else(|| path.file_name().unwrap_or_default().to_string_lossy().to_string());
        ui.add(egui::Label::new(RichText::new(words).font(text(12.0 * k)).color(look.faint)).truncate());
    }));
    if files.len() > 1 {
        egui::ScrollArea::horizontal().id_salt("strip").show(ui, |ui| ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0 * k;
            for (i, file) in files.iter().enumerate() {
                let (rect, response) = ui.allocate_exact_size(vec2(60.0, 42.0) * k, Sense::click());
                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, i == at, file.file_name().unwrap_or_default().to_string_lossy()));
                ui.painter().rect_filled(rect, 7.0 * k, look.side);
                match card.live.photos.get(ui.ctx(), file).filter(|_| !is_video(file)) {
                    Some(texture) => {
                        // The middle of the picture, so every small one has the same shape.
                        let size = texture.resolution_vec2();
                        let part = rect.size() * (size / rect.size()).min_elem() / size / 2.0;
                        let middle = pos2(0.5, 0.5);
                        egui::Image::new(&texture).uv(egui::Rect::from_min_max(middle - part, middle + part)).corner_radius(7.0 * k).paint_at(ui, rect);
                    }
                    None => look::icon(ui.painter(), rect.center(), 15.0 * k, if is_video(file) { Icon::Play } else { Icon::Image }, look.dim),
                }
                if i == at {
                    ui.painter().rect_stroke(rect, 7.0 * k, egui::Stroke::new(1.6 * k, look.text), egui::StrokeKind::Inside);
                }
                if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    to = i;
                }
            }
        }));
    }
    if gone {
        card.text = files.iter().enumerate().filter(|(i, _)| *i != at).map(|(_, file)| file.display().to_string()).collect::<Vec<_>>().join("\n");
    }
    if gone || to != at {
        (card.live.media_at, card.live.runs, card.live.view) = (to, false, None);
    }
}

impl Velora {
    /// Shows a photo or video in the card next to this chat. One card holds all of a chat.
    pub fn open_media(&mut self, chat: u64, path: &Path) {
        let known = self.canvas().cards.iter().find(|card| card.ai == KEY && card.parent == chat).map(|card| card.id);
        let id = known.unwrap_or_else(|| {
            let rect = self.canvas().card(chat).map_or(egui::Rect::ZERO, Card::rect);
            self.add(Kind::Widget, KEY, pos2(rect.right() + 60.0 + SIZE.0 / 2.0, rect.center().y))
        });
        let line = path.display().to_string();
        if let Some(card) = self.card(id) {
            card.parent = chat;
            put(card, [path.to_path_buf()]);
            card.live.media_at = card.text.lines().position(|old| old == line).unwrap_or(0);
            (card.live.runs, card.live.view) = (false, None);
        }
        if self.panes().is_empty() {
            self.go_to(id);
        }
        self.save();
    }
}
