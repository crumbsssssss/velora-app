//! The tour: a few small moving pictures that show how Velora works. It comes once, and you can skip it at any time.

use eframe::egui::{self, Align2, Color32, CornerRadius, Id, Painter, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};

use crate::app::Velora;
use crate::look::{self, Fabric, Icon, bold, icon, mix, now, text, title};

const WIDE: f32 = 460.0;
const TALL: f32 = 210.0;

/// The title of each step, and what it teaches.
const STEPS: [(&str, &str); 7] = [
    ("Welcome to Velora", "Many AIs on one big canvas. Want a quick look around? It takes one minute."),
    ("Your canvas has no end", "Drag to move around, and scroll to zoom in and out."),
    ("Start a chat", "Double-click an empty spot, or use the buttons at the right. Pick a folder, type what you want and press Enter."),
    ("Pick your AI", "Click the name of the model under a chat. There you change the AI, the model, the effort and the permissions."),
    ("Let them talk", "Pull a wire from the edge of one chat to another. Now these AIs can write to each other."),
    ("You stay the boss", "An AI asks before it changes a file or runs a command. Nothing happens until you say Yes."),
    ("That's it", "You find this tour again under Help. Have fun!"),
];

impl Velora {
    pub fn tour_window(&mut self, ctx: &egui::Context) {
        if !self.saved.toured && !cfg!(test) && self.splash.is_none() && self.tour.is_none() {
            self.tour = Some(0);
        }
        let Some(step) = self.tour else { return };
        let look = now();
        let last = STEPS.len() - 1;
        let (words, about) = STEPS[step.min(last)];
        let (mut to, mut over) = (step, false);
        ctx.input_mut(|input| {
            let mut pressed = |key| input.consume_key(egui::Modifiers::NONE, key);
            over |= pressed(egui::Key::Escape);
            if pressed(egui::Key::ArrowRight) || pressed(egui::Key::Enter) {
                to += 1;
            }
            if pressed(egui::Key::ArrowLeft) {
                to = to.saturating_sub(1);
            }
        });
        egui::Modal::new(Id::unique("tour")).frame(egui::Frame::new().fill(look.side).stroke(Stroke::new(1.0, look.line)).corner_radius(16.0).inner_margin(18.0)).show(ctx, |ui| {
            ui.set_width(WIDE);
            let (rect, _) = ui.allocate_exact_size(vec2(WIDE, TALL), Sense::hover());
            if step == 0 || step >= last {
                ui.painter().rect_filled(rect, 12.0, look.back);
                look::mascot(ui, Rect::from_center_size(rect.center(), Vec2::splat(120.0)), look::Mood::Happy);
            } else {
                // Each picture starts at its beginning when you come to it.
                let time = ui.input(|input| input.time);
                let (_, since) = ui.data_mut(|data| {
                    let kept = data.get_temp_mut_or(Id::unique("tour since"), (step, time));
                    if kept.0 != step {
                        *kept = (step, time);
                    }
                    *kept
                });
                let part = if cfg!(test) { 0.62 } else { ((time - since) / 5.0).fract() as f32 };
                picture(&ui.painter().with_clip_rect(rect), rect, step, part);
            }
            ui.ctx().request_repaint_after_secs(1.0 / 60.0);
            ui.add_space(12.0);
            ui.label(RichText::new(words).font(title(21.0)).color(look.text));
            ui.add_space(2.0);
            // Always room for two lines, so that the buttons stay where they are.
            ui.allocate_ui(vec2(WIDE, 42.0), |ui| {
                ui.set_min_height(42.0);
                ui.add(egui::Label::new(RichText::new(about).font(text(14.0)).color(look.dim)).wrap());
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if step < last {
                    over |= look::button(ui, "Skip", false, 1.0).clicked();
                }
                ui.add_space(6.0);
                for at in 0..=last {
                    let (dot, _) = ui.allocate_exact_size(vec2(6.0, 28.0), Sense::hover());
                    let on = ui.ctx().animate_bool_with_time(Id::unique(("tour dot", at)), at == step, 0.2);
                    ui.painter().circle_filled(dot.center(), 2.5 + on, mix(look.line, look.text, on));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let next = if step == 0 { "Show me" } else if step == last { "Start" } else { "Next" };
                    if look::button(ui, next, true, 1.0).clicked() {
                        to = step + 1;
                    }
                    if step > 0 && look::button(ui, "Back", false, 1.0).clicked() {
                        to = step - 1;
                    }
                });
            });
        });
        if over || to > last {
            self.tour = None;
            self.saved.toured = true;
            self.save();
        } else {
            self.tour = Some(to);
        }
    }
}

/// How far something is between two moments of the picture, softly.
fn at(part: f32, from: f32, to: f32) -> f32 {
    let t = ((part - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn hand(p: &Painter, tip: Pos2, down: f32) {
    if down > 0.0 {
        p.circle_filled(tip, 11.0 * down, now().text.gamma_multiply(0.16));
    }
    let points = [(0.0, 0.0), (0.0, 15.0), (4.2, 11.4), (11.0, 11.0)].map(|(x, y)| tip + vec2(x, y)).to_vec();
    p.add(Shape::convex_polygon(points, Color32::WHITE, Stroke::new(1.2, Color32::BLACK)));
}

/// A small chat. `lines` are how long its lines are.
fn chat(p: &Painter, rect: Rect, name: &str, key: &str, lines: &[f32], k: f32) {
    let look = now();
    p.rect(rect, 9.0 * k, look.card, Stroke::new(1.0, mix(look.line, look.text, 0.08)), StrokeKind::Inside);
    look::paint_sign(p, rect.min + vec2(14.0, 14.0) * k, 11.0 * k, &look::ai_sign(key), look.text);
    p.text(rect.min + vec2(24.0, 14.0) * k, Align2::LEFT_CENTER, name, bold(11.0 * k), look.text);
    for (row, long) in lines.iter().enumerate() {
        if *long > 0.0 {
            line(p, rect.min + vec2(12.0, 32.0 + 12.0 * row as f32) * k, (rect.width() - 24.0 * k) * long, k, look.faint);
        }
    }
}

fn line(p: &Painter, from: Pos2, long: f32, k: f32, color: Color32) {
    p.rect_filled(Rect::from_min_size(from, vec2(long, 5.0 * k)), 2.5 * k, color.gamma_multiply(0.6));
}

fn dots(p: &Painter, rect: Rect, by: Vec2, gap: f32, look: &Fabric) {
    let first = vec2(by.x.rem_euclid(gap), by.y.rem_euclid(gap));
    for x in 0..=(rect.width() / gap) as i32 {
        for y in 0..=(rect.height() / gap) as i32 {
            p.circle_filled(rect.min + first + vec2(x as f32, y as f32) * gap, 0.9, look.line);
        }
    }
}

fn picture(p: &Painter, rect: Rect, step: usize, t: f32) {
    let look = now();
    p.rect_filled(rect, 12.0, look.back);
    let o = rect.min;
    let spot = |x: f32, y: f32| o + vec2(x, y);
    match step {
        1 => {
            // It is dragged to the left and back, then it gets smaller and bigger.
            let slide = vec2(-90.0, -20.0) * (at(t, 0.08, 0.3) - at(t, 0.34, 0.5));
            let k = 1.0 - 0.45 * (at(t, 0.55, 0.72) - at(t, 0.8, 0.96));
            dots(p, rect, slide + rect.size() * 0.5 * (1.0 - k), 22.0 * k, &look);
            let place = |x: f32, y: f32| rect.center() + (vec2(x, y) + slide) * k;
            for (x, y, name, key) in [(-150.0, -60.0, "Claude", "claude"), (30.0, -20.0, "Codex", "codex"), (215.0, -75.0, "Gemini", "gemini"), (-330.0, 10.0, "Claude", "claude")] {
                chat(p, Rect::from_min_size(place(x, y), vec2(140.0, 96.0) * k), name, key, &[0.9, 0.7, 0.8], k);
            }
            let down = if (0.06..0.52).contains(&t) { 1.0 } else { 0.0 };
            hand(p, spot(250.0, 160.0) + slide, down);
        }
        2 => {
            dots(p, rect, Vec2::ZERO, 22.0, &look);
            let open = at(t, 0.16, 0.26);
            if open > 0.0 {
                let room = Rect::from_center_size(rect.center(), vec2(270.0, 170.0) * (0.85 + 0.15 * open));
                chat(p, room, "Claude", "claude", &[], 1.1);
                let words = "Make me a snake game";
                let sent = t > 0.6;
                let count = (at(t, 0.3, 0.55) * words.len() as f32) as usize;
                let field = Rect::from_min_max(pos2(room.left() + 9.0, room.bottom() - 44.0), room.max - vec2(9.0, 9.0));
                p.rect_filled(field, 8.0, look.raised);
                let (shown, color) = if sent || count == 0 { ("Ask Claude...", look.faint) } else { (&words[..count], look.text) };
                p.text(field.left_center() + vec2(11.0, 0.0), Align2::LEFT_CENTER, shown, text(12.5), color);
                let send = pos2(field.right() - 17.0, field.center().y);
                p.circle_filled(send, 9.5, if count > 0 && !sent { look.main } else { mix(look.raised, look.text, 0.1) });
                icon(p, send, 10.0, Icon::Send, if count > 0 && !sent { look.side } else { look.faint });
                if sent {
                    let galley = p.layout_no_wrap(words.into(), text(12.0), look.text);
                    let bubble = Rect::from_min_size(pos2(room.right() - 30.0 - galley.size().x, room.top() + 30.0), galley.size() + vec2(18.0, 10.0));
                    p.rect_filled(bubble, 9.0, look.raised);
                    p.galley(bubble.min + vec2(9.0, 5.0), galley, look.text);
                    for (row, long) in [0.8, 0.62, 0.7].into_iter().enumerate() {
                        let much = at(t, 0.66 + 0.08 * row as f32, 0.76 + 0.08 * row as f32);
                        line(p, pos2(room.left() + 14.0, bubble.bottom() + 11.0 + 13.0 * row as f32), 230.0 * long * much, 1.0, look.dim);
                    }
                }
            }
            let twice = if (0.1..0.13).contains(&t) || (0.15..0.18).contains(&t) { 1.0 } else { 0.0 };
            if t < 0.3 {
                hand(p, spot(320.0, 185.0).lerp(rect.center(), at(t, 0.0, 0.1)), twice);
            }
        }
        3 => {
            let foot = Rect::from_min_size(spot(60.0, 160.0), vec2(340.0, 38.0));
            p.rect_filled(foot, 9.0, look.raised);
            p.text(foot.left_center() + vec2(14.0, 0.0), Align2::LEFT_CENTER, "Sonnet 5.6", text(13.0), look.dim);
            icon(p, foot.left_center() + vec2(92.0, 0.0), 10.0, Icon::Down, look.faint);
            let rows = [("Model", "Sonnet 5.6", Icon::Chip), ("Effort", "Medium", Icon::Chart), ("Permissions", "Ask first", Icon::Lock), ("AI", "Claude", Icon::Chat)];
            let open = at(t, 0.18, 0.26);
            // The mouse goes over the rows, one after the other.
            let row = (((t - 0.32) / 0.15).floor().clamp(-1.0, 3.0)) as i32;
            if open > 0.0 {
                let list = Rect::from_min_max(spot(60.0, 154.0 - 130.0 * open), spot(300.0, 154.0));
                p.rect(list, 10.0, mix(look.side, look.raised, 0.8), Stroke::new(1.0, look.line), StrokeKind::Inside);
                let inside = p.with_clip_rect(list.intersect(p.clip_rect()));
                for (number, (name, what, sign)) in rows.into_iter().enumerate() {
                    let place = Rect::from_min_size(list.min + vec2(6.0, 6.0 + 29.5 * number as f32), vec2(228.0, 28.0));
                    if number as i32 == row {
                        inside.rect_filled(place, 7.0, mix(look.raised, look.text, 0.12));
                    }
                    icon(&inside, place.left_center() + vec2(15.0, 0.0), 13.0, sign, look.dim);
                    inside.text(place.left_center() + vec2(30.0, 0.0), Align2::LEFT_CENTER, name, text(13.0), look.text);
                    inside.text(place.right_center() - vec2(10.0, 0.0), Align2::RIGHT_CENTER, what, text(12.0), look.faint);
                }
            }
            let name = foot.left_center() + vec2(60.0, 4.0);
            let tip = if row < 0 { spot(330.0, 60.0).lerp(name, at(t, 0.02, 0.15)).lerp(spot(190.0, 45.0), at(t, 0.26, 0.32)) } else { spot(190.0, 45.0 + 29.5 * ((t - 0.32) / 0.15).clamp(0.0, 3.0)) };
            hand(p, tip, if (0.15..0.2).contains(&t) { 1.0 } else { 0.0 });
        }
        4 => {
            dots(p, rect, Vec2::ZERO, 22.0, &look);
            let (left, right) = (Rect::from_min_size(spot(28.0, 45.0), vec2(150.0, 115.0)), Rect::from_min_size(spot(282.0, 45.0), vec2(150.0, 115.0)));
            let talks = at(t, 0.5, 0.56);
            chat(p, left, "Claude", "claude", &[0.8, 0.6, 0.9 * at(t, 0.8, 0.88)], 1.0);
            chat(p, right, "Codex", "codex", &[0.7, 0.85 * at(t, 0.66, 0.74), 0.5 * at(t, 0.7, 0.78)], 1.0);
            let (from, goal) = (left.right_center(), right.left_center());
            let end = from.lerp(goal, at(t, 0.16, 0.46));
            if t > 0.14 {
                let hang = 16.0 + 10.0 * (1.0 - talks);
                let way: Vec<Pos2> = (0..=24).map(|step| { let s = step as f32 / 24.0; from.lerp(end, s) + vec2(0.0, hang * 4.0 * s * (1.0 - s)) }).collect();
                p.add(Shape::line(way.clone(), Stroke::new(2.0, mix(look.faint, look.text, 0.4 + 0.4 * talks))));
                // Words that go over the wire, there and back.
                if talks > 0.0 {
                    let run = (t - 0.56) / 0.13;
                    let s = if run < 1.0 { run } else { 2.0 - run };
                    if (0.0..=2.0).contains(&run) {
                        p.circle_filled(way[(s.clamp(0.0, 1.0) * 24.0) as usize], 4.0, look::BLUE);
                    }
                }
            }
            for knob in [from, goal] {
                p.circle(knob, 5.0, look.raised, Stroke::new(1.4, look.text));
            }
            if t < 0.6 {
                hand(p, if t < 0.16 { spot(230.0, 180.0).lerp(from, at(t, 0.0, 0.12)) } else { end }, if (0.13..0.48).contains(&t) { 1.0 } else { 0.0 });
            }
        }
        _ => {
            let room = Rect::from_center_size(rect.center(), vec2(300.0, 170.0));
            chat(p, room, "Claude", "claude", &[0.7], 1.1);
            let ask = Rect::from_min_max(room.min + vec2(10.0, 52.0), room.max - vec2(10.0, 10.0));
            p.rect_filled(ask, 9.0, look.raised);
            p.text(ask.min + vec2(12.0, 15.0), Align2::LEFT_CENTER, "Edit a file: snake.rs", bold(12.0), look.text);
            line(p, ask.min + vec2(12.0, 29.0), 130.0, 1.0, look::RED);
            line(p, ask.min + vec2(12.0, 41.0), 180.0, 1.0, look::GREEN);
            let said = at(t, 0.42, 0.5);
            let yes = Rect::from_min_size(ask.min + vec2(12.0, 62.0), vec2(48.0, 26.0));
            if said < 1.0 {
                p.rect_filled(yes, 7.0, look.main);
                p.text(yes.center(), Align2::CENTER_CENTER, "Yes", bold(12.0), look.back);
                let no = yes.translate(vec2(56.0, 0.0));
                p.rect_filled(no, CornerRadius::same(7), mix(look.raised, look.text, 0.1));
                p.text(no.center(), Align2::CENTER_CENTER, "No", bold(12.0), look.text);
            } else {
                icon(p, yes.left_center() + vec2(8.0, 0.0), 14.0, Icon::Check, look::GREEN);
                p.text(yes.left_center() + vec2(22.0, 0.0), Align2::LEFT_CENTER, "Done", text(12.5), look.dim);
            }
            hand(p, spot(360.0, 40.0).lerp(yes.center(), at(t, 0.1, 0.35) - at(t, 0.5, 0.66)), if (0.38..0.46).contains(&t) { 1.0 } else { 0.0 });
        }
    }
}
