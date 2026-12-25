//! Drawing on the canvas: a pen, lines, arrows and shapes over the cards. What you drew can go to an AI as a picture.

use eframe::egui::{self, Color32, CursorIcon, Id, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use serde::{Deserialize, Serialize};

use crate::app::Velora;
use crate::look::{self, Icon, Sign, icon_button, menu_row, mix, now};
use crate::space::Kind;

#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize, Deserialize)]
pub enum Tool {
    #[default]
    Pen,
    Arrow,
    Box,
    Circle,
    Eraser,
}

/// One thing you drew. A pen line has many points, the others have two.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Mark {
    pub tool: Tool,
    pub points: Vec<(f32, f32)>,
    pub tint: usize, // 0: the colour of the letters, else one of look::TINTS
    pub thick: f32,
}

/// The pen in your hand.
#[derive(Default)]
pub struct Pen {
    pub tool: Tool,
    pub tint: usize,
    pub thick: bool,
    pub line: Option<Mark>, // what you draw right now
}

impl Mark {
    fn color(&self) -> Color32 {
        if self.tint == 0 { now().text } else { look::TINTS[(self.tint - 1) % look::TINTS.len()] }
    }

    /// Its lines, on the canvas.
    fn lines(&self) -> Vec<Vec<Pos2>> {
        let points: Vec<Pos2> = self.points.iter().map(|(x, y)| pos2(*x, *y)).collect();
        let (Some(from), Some(to)) = (points.first().copied(), points.last().copied()) else { return Vec::new() };
        match self.tool {
            Tool::Pen | Tool::Eraser => vec![soft(&points)],
            Tool::Arrow => {
                let along = (to - from).normalized();
                let long = ((to - from).length() * 0.3).min(8.0 + self.thick * 4.0);
                let side = |turn: f32| to - egui::emath::Rot2::from_angle(turn) * along * long;
                vec![vec![from, to], vec![side(0.5), to, side(-0.5)]]
            }
            Tool::Box => vec![vec![from, pos2(to.x, from.y), to, pos2(from.x, to.y), from]],
            Tool::Circle => {
                let (middle, half) = (from + (to - from) / 2.0, (to - from) / 2.0);
                vec![(0..=56).map(|i| (i as f32 / 56.0 * std::f32::consts::TAU).sin_cos()).map(|(sin, cos)| middle + vec2(cos * half.x, sin * half.y)).collect()]
            }
        }
    }

    pub fn rect(&self) -> Rect {
        Rect::from_points(&self.points.iter().map(|(x, y)| pos2(*x, *y)).collect::<Vec<_>>()).expand(self.thick)
    }

    fn touches(&self, spot: Pos2, near: f32) -> bool {
        self.rect().expand(near).contains(spot) && self.lines().iter().any(|line| line.windows(2).any(|two| look::away(spot, two[0], two[1]) < near + self.thick / 2.0) || line.first().is_some_and(|only| only.distance(spot) < near))
    }

    fn show(&self, painter: &egui::Painter, place: &impl Fn(Pos2) -> Pos2, k: f32) {
        let (wide, color) = ((self.thick * k).max(0.8), self.color());
        for line in self.lines() {
            let line: Vec<Pos2> = line.into_iter().map(place).collect();
            // Round ends.
            for end in [line.first(), line.last()].into_iter().flatten() {
                painter.circle_filled(*end, wide / 2.0, color);
            }
            painter.add(Shape::line(line, Stroke::new(wide, color)));
        }
    }
}

/// A line by hand has small corners: cut off, it looks drawn in one move.
fn soft(points: &[Pos2]) -> Vec<Pos2> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut new = vec![points[0]];
    for two in points.windows(2) {
        new.extend([two[0] + (two[1] - two[0]) * 0.25, two[0] + (two[1] - two[0]) * 0.75]);
    }
    new.push(points[points.len() - 1]);
    new
}

/// The marks as a picture, on the background of the canvas.
pub fn picture(marks: &[Mark]) -> Option<image::RgbImage> {
    let all = marks.iter().map(Mark::rect).reduce(|a, b| a.union(b))?.expand(30.0);
    let scale = (1600.0 / all.width().max(all.height())).min(2.0);
    let size = (all.size() * scale).ceil();
    let (wide, high) = (size.x as u32, size.y as u32);
    let back = now().back;
    let mut picture = image::RgbImage::from_pixel(wide.max(1), high.max(1), image::Rgb([back.r(), back.g(), back.b()]));
    for mark in marks {
        let (color, half) = (mark.color(), (mark.thick * scale / 2.0).max(1.0));
        for line in mark.lines() {
            let line: Vec<Pos2> = line.into_iter().map(|spot| ((spot - all.min) * scale).to_pos2()).collect();
            // (One point alone is a dot.)
            let pairs: Vec<(Pos2, Pos2)> = if line.len() == 1 { vec![(line[0], line[0] + vec2(0.01, 0.0))] } else { line.windows(2).map(|two| (two[0], two[1])).collect() };
            for (a, b) in pairs.into_iter().filter(|(a, b)| a != b) {
                let near = Rect::from_two_pos(a, b).expand(half + 1.0);
                for y in near.top().max(0.0) as u32..(near.bottom().max(0.0) as u32 + 1).min(high) {
                    for x in near.left().max(0.0) as u32..(near.right().max(0.0) as u32 + 1).min(wide) {
                        let much = (half + 0.5 - look::away(pos2(x as f32 + 0.5, y as f32 + 0.5), a, b)).clamp(0.0, 1.0);
                        if much > 0.0 {
                            let old = picture.get_pixel_mut(x, y);
                            for (part, new) in old.0.iter_mut().zip([color.r(), color.g(), color.b()]) {
                                // The brighter one wins where two pieces of a line meet, so there is no seam.
                                *part = (*part as f32 + (new as f32 - *part as f32) * much).round() as u8;
                            }
                        }
                    }
                }
            }
        }
    }
    Some(picture)
}

impl Velora {
    /// What was drawn, and the pen while it moves. `spot` says where the mouse is on the canvas.
    pub fn draw_marks(&mut self, ui: &Ui, place: &impl Fn(Pos2) -> Pos2, spot: Option<Pos2>, k: f32, pans: bool) {
        let clip = ui.clip_rect();
        let canvas = &mut self.saved.canvases[self.saved.open];
        for mark in &canvas.marks {
            let rect = mark.rect();
            if clip.intersects(Rect::from_two_pos(place(rect.min), place(rect.max))) {
                mark.show(ui.painter(), place, k);
            }
        }
        let Some(pen) = &mut self.pen else { return };
        let paper = ui.interact(clip, Id::unique("paper"), Sense::click_and_drag());
        if pans {
            pen.line = None;
            return;
        }
        if paper.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        }
        let (down, pressed) = ui.input(|input| (input.pointer.primary_down(), input.pointer.primary_pressed()));
        let near = 9.0 / canvas.zoom;
        if let Some(spot) = spot {
            if pen.tool == Tool::Eraser {
                if down && paper.is_pointer_button_down_on() {
                    canvas.marks.retain(|mark| !mark.touches(spot, near));
                }
                ui.painter().circle_stroke(place(spot), near * k, Stroke::new(1.0, now().dim));
            } else if pressed && paper.contains_pointer() {
                let thick = if pen.thick { 7.0 } else { 3.0 };
                pen.line = Some(Mark { tool: pen.tool, points: vec![(spot.x, spot.y)], tint: pen.tint, thick });
            } else if down && let Some(line) = &mut pen.line {
                let last = line.points[line.points.len() - 1];
                if pen.tool != Tool::Pen {
                    line.points.truncate(1);
                    line.points.push((spot.x, spot.y));
                } else if pos2(last.0, last.1).distance(spot) > 2.0 / canvas.zoom {
                    line.points.push((spot.x, spot.y));
                }
            }
        }
        if !down && let Some(line) = pen.line.take() {
            // A click without a move is a dot of the pen, and nothing else.
            if line.tool == Tool::Pen || line.rect().size().max_elem() > 8.0 {
                canvas.marks.push(line);
            }
        }
        if let Some(line) = &pen.line {
            line.show(ui.painter(), place, k);
        }
    }

    /// The tools at the bottom, while you draw.
    pub fn draw_tools(&mut self, ctx: &egui::Context, view: Rect) {
        let Some(mut pen) = self.pen.take() else { return };
        let look = now();
        let chats: Vec<(u64, String, Color32)> = self.canvas().cards.iter().filter(|card| card.kind == Kind::Chat).map(|card| (card.id, card.name.clone(), card.ai.clone())).collect::<Vec<_>>().into_iter().map(|(id, name, ai)| (id, name, self.ai(&ai).map_or(look.dim, |ai| ai.color))).collect();
        let others = self.others.clone();
        let any = !self.canvas().marks.is_empty();
        let (mut close, mut clear, mut back, mut send) = (false, false, false, None);
        let area = egui::Area::new(Id::unique("draw tools")).order(egui::Order::Middle).pivot(egui::Align2::CENTER_BOTTOM).fixed_pos(pos2(view.center().x, view.bottom() - 16.0)).show(ctx, |ui| {
            egui::Frame::new().fill(look.raised).stroke(Stroke::new(1.0, look.line)).corner_radius(13.0).inner_margin(7.0).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for (tool, sign, hint) in [(Tool::Pen, Icon::Pencil, "Pen"), (Tool::Arrow, Icon::Arrow, "Arrow"), (Tool::Box, Icon::Square, "Box"), (Tool::Circle, Icon::Circle, "Circle"), (Tool::Eraser, Icon::Eraser, "Eraser")] {
                        let (rect, response) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
                        if pen.tool == tool {
                            ui.painter().rect(rect, 9.0, mix(look.raised, look.text, 0.12), Stroke::new(1.0, look.text), StrokeKind::Inside);
                        }
                        look::paint_button(ui, rect, &response, sign, hint);
                        if response.on_hover_text(hint).clicked() {
                            pen.tool = tool;
                        }
                    }
                    line(ui);
                    for tint in 0..=look::TINTS.len() {
                        let (rect, response) = ui.allocate_exact_size(vec2(24.0, 32.0), Sense::click());
                        let color = Mark { tint, ..Default::default() }.color();
                        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, pen.tint == tint, format!("Colour {}", tint + 1)));
                        let warm = look::warm(ui, &response);
                        ui.painter().circle_filled(rect.center(), 7.0 + 1.5 * warm, color);
                        if pen.tint == tint {
                            ui.painter().circle_stroke(rect.center(), 10.5, Stroke::new(1.5, look.text));
                        }
                        if response.clicked() {
                            pen.tint = tint;
                        }
                    }
                    let (rect, response) = ui.allocate_exact_size(vec2(30.0, 32.0), Sense::click());
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Thin or thick"));
                    let wide = 2.0 + 4.0 * ctx.animate_bool(Id::unique("thick pen"), pen.thick);
                    ui.painter().line_segment([rect.center() - vec2(8.0, 0.0), rect.center() + vec2(8.0, 0.0)], Stroke::new(wide, if response.hovered() { look.text } else { look.dim }));
                    if response.on_hover_text("Thin or thick").clicked() {
                        pen.thick = !pen.thick;
                    }
                    line(ui);
                    ui.add_enabled_ui(any, |ui| {
                        back = icon_button(ui, Icon::Undo, 30.0, "Take the last one back").clicked();
                        clear = icon_button(ui, Icon::Trash, 30.0, "Remove the whole drawing (Ctrl+Z brings it back)").clicked();
                        let button = look::button(ui, "Send to an AI", true, 0.95);
                        egui::Popup::menu(&button).show(|ui| {
                            ui.set_width(210.0);
                            ui.spacing_mut().item_spacing.y = 2.0;
                            for (id, name, color) in &chats {
                                if menu_row(ui, Sign::Dot(*color), &crate::ai::first_line(name, 24), "", false).clicked() {
                                    send = Some(Ok(*id));
                                    ui.close();
                                }
                            }
                            for (key, name, _) in &others {
                                if menu_row(ui, look::ai_sign(key), &format!("New {name} chat"), "", false).clicked() {
                                    send = Some(Err(key.clone()));
                                    ui.close();
                                }
                            }
                        });
                    });
                    close = icon_button(ui, Icon::Close, 30.0, "Done (Esc)").clicked();
                });
            });
        });
        self.tools.push(area.response.rect);
        if back {
            self.canvas().marks.pop();
        }
        if clear {
            self.canvas().marks.clear();
        }
        if send.is_none() && !close && !ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.pen = Some(pen);
        }
        if let Some(to) = send {
            self.send_drawing(to);
        }
    }

    /// Puts the drawing you see into the box of a chat. You write something to it and send it yourself.
    pub fn send_drawing(&mut self, to: Result<u64, String>) {
        let (center, zoom) = (self.canvas().center, self.canvas().zoom);
        let seen = Rect::from_center_size(pos2(center.0, center.1), self.ctx.content_rect().size() / zoom);
        let marks: Vec<Mark> = self.canvas().marks.iter().filter(|mark| seen.intersects(mark.rect())).cloned().collect();
        let marks = if marks.is_empty() { self.canvas().marks.clone() } else { marks };
        let Some(picture) = picture(&marks) else { return };
        let folder = crate::space::data_dir().join("pictures");
        let path = folder.join(format!("drawing-{}.png", chrono::Local::now().format("%Y-%m-%d-%H%M%S%3f")));
        let saved = std::fs::create_dir_all(&folder).map_err(|error| error.to_string()).and_then(|()| picture.save(&path).map_err(|error| error.to_string()));
        let id = match to {
            Ok(id) => id,
            Err(ai) => {
                let edge = marks.iter().map(Mark::rect).reduce(|a, b| a.union(b)).unwrap_or(seen);
                self.add(Kind::Chat, &ai, pos2(edge.right() + 320.0, edge.center().y))
            }
        };
        if let Some(card) = self.card(id) {
            match saved {
                Ok(()) => card.live.images.push(path),
                Err(why) => card.parts.push(crate::space::Part::Error(format!("The drawing could not be saved: {why}"))),
            }
        }
        self.pen = None;
        self.go_to(id);
        self.wants_typing = Some(id);
    }
}

fn line(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(9.0, 32.0), Sense::hover());
    ui.painter().vline(rect.center().x, rect.shrink2(vec2(0.0, 6.0)).y_range(), Stroke::new(1.0, now().line));
}

#[test]
fn a_drawing_goes_to_a_chat() {
    let path = crate::space::data_dir().join("draw-test.json");
    let _ = std::fs::remove_file(&path);
    let mut app = Velora::new(&egui::Context::default(), path);
    let chat = app.add(Kind::Chat, "claude", pos2(0.0, 0.0));
    let mark = |tool, points: &[(f32, f32)]| Mark { tool, points: points.to_vec(), tint: 1, thick: 4.0 };
    app.canvas().marks = vec![mark(Tool::Circle, &[(0.0, 0.0), (100.0, 60.0)]), mark(Tool::Arrow, &[(0.0, 0.0), (200.0, 0.0)]), mark(Tool::Pen, &[(50.0, 50.0)])];
    assert!(app.canvas().marks[0].touches(pos2(100.0, 30.0), 3.0) && !app.canvas().marks[0].touches(pos2(50.0, 30.0), 3.0), "the edge of a circle, not its middle");
    let drawn = picture(&app.canvas().marks).unwrap();
    let ink = look::TINTS[0];
    // (30 around it, 4 for its line, twice as big.)
    assert_eq!(drawn.get_pixel(268, 68).0, [ink.r(), ink.g(), ink.b()], "the arrow");
    app.send_drawing(Ok(chat));
    assert_eq!(app.card(chat).unwrap().live.images.len(), 1);
    let text = serde_json::to_string(&app.canvas().marks).unwrap();
    assert_eq!(serde_json::from_str::<Vec<Mark>>(&text).unwrap(), app.canvas().marks);
}
