//! The results card. Wire chats to it, and it shows what each one answered, what it did, and the photos and videos it
//! made. You can add your own files too, play them, and save a copy where you want. Photos are drawn by Velora itself,
//! videos by the same hidden browser as the live preview.

use std::path::{Path, PathBuf};

use eframe::egui::{self, Align2, Id, RichText, Sense, Ui, pos2, vec2};

use crate::app::Velora;
use crate::look::{self, Icon, icon_button, mix, now, text};
use crate::space::{Card, Kind, Part};

pub const KEY: &str = "media"; // how it is saved: a widget with this name; its files are the lines of its text
pub const NAME: &str = "Results";
const OLD_NAME: &str = "Photos and videos"; // before 2.8
pub const SIZE: (f32, f32) = (480.0, 560.0);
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

/// What one chat has to show.
#[derive(Default)]
pub struct Got {
    ai: String,
    name: String,
    said: String,        // its last answer
    did: String,         // "Edited 2 · Ran 1", for that answer
    state: &'static str, // while it isn't done
    at: i64,             // when it was done
    files: Vec<PathBuf>, // what it made, without photos and videos
}

fn got(card: &Card) -> Got {
    let start = card.parts.iter().rposition(|part| matches!(part, Part::You { .. })).unwrap_or(0);
    let said = card.parts.iter().rev().find_map(|part| match part {
        Part::Said(said) if !said.trim().is_empty() => Some(said.trim()),
        Part::Error(error) => Some(error.trim()),
        _ => None,
    });
    let mut did: Vec<(&str, usize)> = Vec::new();
    for part in &card.parts[start..] {
        if let Part::Tool { title, .. } = part {
            match did.iter_mut().find(|(name, _)| name == title) {
                Some((_, many)) => *many += 1,
                None => did.push((title, 1)),
            }
        }
    }
    let last = card.parts.iter().rev().find_map(|part| if let Part::Done { seconds, at, .. } = part { Some((*seconds, *at)) } else { None });
    let mut did: Vec<String> = did.iter().map(|(name, many)| format!("{} {many}", crate::card::past(name))).collect();
    if let Some((seconds, _)) = last.filter(|(seconds, _)| *seconds > 0 && !card.busy()) {
        did.push(format!("Took {}", crate::card::time(seconds)));
    }
    let mut words: String = said.unwrap_or("").chars().take(1500).collect();
    if said.is_some_and(|said| said.len() > words.len()) {
        words += "...";
    }
    Got {
        ai: card.ai.clone(),
        name: card.name.clone(),
        said: words,
        did: did.join("  ·  "),
        state: if card.needs_you() { "Needs you" } else if card.busy() { "Working" } else { "" },
        at: last.map_or(0, |(_, at)| at),
        files: crate::panel::outputs(card).into_iter().filter(|file| !is_media(file) && file.is_file()).take(8).collect(),
    }
}

/// The photos and videos on the card. (A line that starts with "-" is one you took off, so it doesn't come back.)
fn files(card: &Card) -> Vec<PathBuf> {
    card.text.lines().filter(|line| !line.starts_with('-')).map(PathBuf::from).collect()
}

/// For its AI: what is on it.
pub fn about(card: &Card) -> String {
    let files: Vec<String> = files(card).iter().rev().take(10).map(|file| file.display().to_string()).collect();
    format!("The user's results card. It shows them your last answer, what you did, and the pictures and videos you make, all by itself.{}", if files.is_empty() { String::new() } else { format!(" On it now: {}", files.join(", ")) })
}

/// Puts files at the end, each one once.
fn put(card: &mut Card, files: impl IntoIterator<Item = PathBuf>) {
    for file in files.into_iter().filter(|file| is_media(file)) {
        let line = file.display().to_string();
        let hidden = format!("-{line}");
        card.text = card.text.lines().filter(|old| *old != hidden).collect::<Vec<_>>().join("\n");
        if !card.text.lines().any(|old| old == line) {
            card.text += &format!("{}{line}", if card.text.is_empty() { "" } else { "\n" });
        }
    }
}

/// What the chats said and did, one under the other.
fn results(ui: &mut Ui, card: &mut Card, k: f32) {
    let look = now();
    let mut open = None;
    let got = std::mem::take(&mut card.live.got.1);
    crate::card::scroll(ui, card.live.wheel, k, "results", egui::ScrollArea::vertical().auto_shrink([false, false]), |ui| {
        ui.spacing_mut().item_spacing.y = 5.0 * k;
        for (i, one) in got.iter().enumerate() {
            if i > 0 {
                ui.add_space(4.0 * k);
                let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                ui.painter().hline(line.x_range(), line.center().y, egui::Stroke::new(1.0, look.line));
                ui.add_space(4.0 * k);
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0 * k;
                let (logo, _) = ui.allocate_exact_size(vec2(15.0, 18.0) * k, Sense::hover());
                look::ai_mark(ui.painter(), logo.center(), 13.5 * k, &one.ai);
                let state = match one.state {
                    "" if one.at > 0 => match crate::shell::ago(chrono::Utc::now().timestamp() - one.at) {
                        ago if ago == "now" => "Just now".into(),
                        ago => format!("{ago} ago"),
                    },
                    state => state.to_string(),
                };
                ui.add(egui::Label::new(RichText::new(crate::ai::first_line(&one.name, 34)).font(look::bold(13.5 * k)).color(look.text)).selectable(false));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(8.0 * k);
                    ui.label(RichText::new(state).font(text(11.5 * k)).color(if one.state == "Needs you" { look.text } else { look.faint }));
                });
            });
            if !one.did.is_empty() {
                ui.label(RichText::new(&one.did).font(text(12.0 * k)).color(look.faint));
            }
            if one.said.is_empty() {
                ui.label(RichText::new(if one.state.is_empty() { "Nothing yet. Write to this chat, and its answer comes here." } else { "Its answer comes here." }).font(text(13.0 * k)).color(look.dim));
            } else {
                let mut acts = Vec::new();
                ui.push_id(("said", i), |ui| crate::card::markdown(ui, &one.said, 0.95 * k, &mut card.live.photos, &mut acts));
                if let Some(crate::card::Act::Open(link)) = acts.pop() {
                    open = Some(link);
                }
            }
            if !one.files.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0) * k;
                    for file in &one.files {
                        let name = file.file_name().unwrap_or_default().to_string_lossy();
                        if look::button(ui, &crate::ai::first_line(&name, 28), false, 0.88 * k).on_hover_text("A file it made. Click to open it").clicked() {
                            open = Some(file.display().to_string());
                        }
                    }
                });
            }
        }
    });
    card.live.got.1 = got;
    if let Some(open) = open {
        crate::chat::open_outside(&open);
    }
}

pub fn show(ui: &mut Ui, card: &mut Card, k: f32) {
    let look = now();
    let new = std::mem::take(&mut *card.live.media_pick.lock().unwrap());
    if !new.is_empty() {
        put(card, new);
        card.live.media_at = files(card).len().saturating_sub(1);
    }
    let files = files(card);
    if files.is_empty() && !card.live.got.1.is_empty() {
        return results(ui, card, k);
    }
    if files.is_empty() {
        let (rect, response) = ui.allocate_exact_size(ui.available_size().max(vec2(60.0, 60.0)), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Add photos or videos"));
        let warm = look::warm(ui, &response);
        ui.painter().rect_filled(rect, 10.0 * k, mix(look.side, look.text, 0.04 * warm));
        look::lively(ui.painter(), rect.center() - vec2(0.0, 26.0 * k), 34.0 * k, Icon::Image, mix(look.dim, look.text, warm), warm, look::pressed(ui, &response));
        for (down, words, size, color) in [(12.0, "Pull a wire from a chat to this card", 14.0, look.text), (33.0, "Its answers, pictures and videos come here", 12.5, look.dim), (52.0, "Or click to add your own files", 12.0, look.faint)] {
            ui.painter().text(rect.center() + vec2(0.0, down * k), Align2::CENTER_CENTER, words, text(size * k), color);
        }
        if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            pick(card, ui.ctx());
        }
        return;
    }
    let more = !card.live.got.1.is_empty();
    let at = card.live.media_at.min(files.len() - 1);
    let path = files[at].clone();
    let saved = Id::unique(("media saved", card.id, at));
    let mut to = at;

    // Below: one before, one after, which one it is, and what you can do with it.
    let row = 32.0 * k;
    let strip = if files.len() > 1 { 52.0 * k } else { 0.0 };
    // (What the chats said has its place under it.)
    let high = ui.available_height() * if more { 0.56 } else { 1.0 };
    let room = (vec2(ui.available_width(), high) - vec2(0.0, row + strip + 8.0 * k)).max(vec2(60.0, 40.0));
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
        let line = path.display().to_string();
        card.text = card.text.lines().map(|old| if old == line { format!("-{old}") } else { old.to_string() }).collect::<Vec<_>>().join("\n");
    }
    if gone || to != at {
        (card.live.media_at, card.live.runs, card.live.view) = (to, false, None);
    }
    if more {
        ui.add_space(6.0 * k);
        results(ui, card, k);
    }
}

impl Velora {
    /// Brings what the wired chats have to show to the results cards of this canvas.
    pub fn fill_results(&mut self) {
        let canvas = self.canvas();
        let cards: Vec<u64> = canvas.cards.iter().filter(|card| card.kind == Kind::Widget && card.ai == KEY).map(|card| card.id).collect();
        for id in cards {
            let mut from = canvas.chats_at(id);
            // (In a chat that fills the window there are no wires.)
            from.extend(canvas.card(id).map(|card| card.parent).filter(|chat| canvas.solo && canvas.card(*chat).is_some()));
            from.dedup();
            // Only looked through again when something is new.
            let key: Vec<_> = from.iter().filter_map(|id| canvas.card(*id)).map(|card| {
                let long = card.parts.last().map_or(0, |part| if let Part::Said(said) = part { said.len() } else { 0 });
                (card.id, card.parts.len(), long, card.made.len(), card.busy(), card.needs_you(), card.name.clone())
            }).collect();
            if canvas.card(id).is_some_and(|card| card.live.got.0 == key && card.name != OLD_NAME) {
                continue;
            }
            let got: Vec<Got> = from.iter().filter_map(|id| canvas.card(*id)).map(got).collect();
            let mut made: Vec<PathBuf> = from.iter().filter_map(|id| canvas.card(*id)).flat_map(crate::panel::outputs).filter(|file| is_media(file) && file.is_file()).collect();
            made.reverse();
            let Some(card) = canvas.card_mut(id) else { continue };
            if card.name == OLD_NAME {
                card.name = NAME.into();
            }
            made.retain(|file| {
                let line = file.display().to_string();
                !card.text.lines().any(|old| old == line || old.strip_prefix('-') == Some(&line))
            });
            card.live.got = (key, got);
            if !made.is_empty() {
                put(card, made);
                // The newest one is shown, but a video that plays goes on.
                if !card.live.runs {
                    card.live.media_at = files(card).len() - 1;
                }
            }
        }
    }

    /// Shows a photo or video in the card next to this chat. One card holds all of a chat.
    pub fn open_media(&mut self, chat: u64, path: &Path) {
        let known = self.canvas().cards.iter().find(|card| card.ai == KEY && card.parent == chat).map(|card| card.id);
        let known = known.or_else(|| self.canvas().things(chat).iter().find(|card| card.ai == KEY).map(|card| card.id));
        let id = known.unwrap_or_else(|| {
            let rect = self.canvas().card(chat).map_or(egui::Rect::ZERO, Card::rect);
            self.add(Kind::Widget, KEY, pos2(rect.right() + 60.0 + SIZE.0 / 2.0, rect.center().y))
        });
        let line = path.display().to_string();
        if let Some(card) = self.card(id) {
            card.parent = chat;
            put(card, [path.to_path_buf()]);
            card.live.media_at = files(card).iter().position(|old| old.display().to_string() == line).unwrap_or(0);
            (card.live.runs, card.live.view) = (false, None);
        }
        self.canvas().wire(chat, id);
        if self.panes().is_empty() {
            self.go_to(id);
        }
        self.save();
    }
}

#[test]
fn a_results_card_shows_what_its_chats_did() {
    let folder = crate::space::data_dir().join("results-test");
    std::fs::create_dir_all(&folder).unwrap();
    let [photo, page] = ["sky.png", "index.html"].map(|name| folder.join(name));
    [&photo, &page].into_iter().for_each(|file| std::fs::write(file, "x").unwrap());
    let path = folder.join("results.json");
    let _ = std::fs::remove_file(&path);
    let mut app = Velora::new(&egui::Context::default(), path);
    let [claude, codex] = [("claude", 0.0), ("codex", 600.0)].map(|(ai, x)| app.add(Kind::Chat, ai, pos2(x, 0.0)));
    let id = app.add(Kind::Widget, KEY, pos2(1300.0, 0.0));
    let tool = |title: &str| Part::Tool { id: String::new(), title: title.into(), detail: String::new(), output: String::new(), step: crate::ai::Step::Done };
    let card = app.card(claude).unwrap();
    card.parts = vec![Part::You { text: "Go".into(), images: Vec::new(), at: 0 }, tool("Edit"), tool("Run"), tool("Edit"), Part::Said("The sky is done.".into()), Part::Done { seconds: 5, at: 1000, files: 2 }];
    card.made = vec![photo.clone(), page.clone()];
    app.fill_results();
    assert!(app.card(id).unwrap().live.got.1.is_empty(), "nothing without a wire");
    app.canvas().wire(claude, id);
    app.canvas().wire(id, codex);
    app.canvas().wire(id, codex);
    assert_eq!(app.canvas().links.len(), 2);
    app.fill_results();
    let card = app.card(id).unwrap();
    let got = &card.live.got.1;
    assert_eq!((got.len(), got[0].said.as_str(), got[0].did.as_str(), got[0].at), (2, "The sky is done.", "Edited 2  ·  Ran 1  ·  Took 5s", 1000));
    assert_eq!((got[0].files.clone(), files(card)), (vec![page], vec![photo.clone()]));
    // What you took off stays off, until you put it there again.
    card.text = format!("-{}", photo.display());
    card.live.got = Default::default();
    app.fill_results();
    assert!(files(app.card(id).unwrap()).is_empty());
    app.open_media(claude, &photo);
    assert_eq!(app.canvas().cards.iter().filter(|card| card.ai == KEY).count(), 1, "the wired card is used");
    assert_eq!(files(app.card(id).unwrap()), [photo]);
}
