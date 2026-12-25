//! Wallpapers that move: falling snow, waves, petals, stars and northern lights. All drawn here, only the snowy village is a picture.

use eframe::egui::{self, Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};

use crate::look::mix;

/// How it is saved, and its name.
pub const SCENES: [(&str, &str); 6] = [("snow", "Snowy village"), ("ocean", "Ocean"), ("sunset", "Sunset"), ("sakura", "Sakura"), ("galaxy", "Galaxy"), ("aurora", "Aurora")];

const VILLAGE: &[u8] = include_bytes!("../assets/walls/snow.jpg");

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

pub fn is_scene(key: &str) -> bool {
    SCENES.iter().any(|(known, _)| *known == key)
}

/// Always the same number between 0 and 1 for the same two.
fn chance(a: usize, b: usize) -> f32 {
    let mut n = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA77);
    n = (n ^ (n >> 15)).wrapping_mul(0x2C1B_3C6D);
    n = (n ^ (n >> 12)).wrapping_mul(0x297A_2D39);
    ((n ^ (n >> 15)) & 0xFFFF) as f32 / 65535.0
}

/// Colours from the top to the bottom.
fn sky(painter: &Painter, view: Rect, rows: &[(f32, u32)]) {
    let mut mesh = Mesh::default();
    for (at, (y, color)) in rows.iter().enumerate() {
        for x in [view.left(), view.right()] {
            mesh.colored_vertex(pos2(x, view.top() + view.height() * y), rgb(*color));
        }
        if at > 0 {
            let row = at as u32 * 2;
            mesh.add_triangle(row - 2, row - 1, row);
            mesh.add_triangle(row, row - 1, row + 1);
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// Light that gets weaker to its edge.
fn shine(painter: &Painter, middle: Pos2, size: Vec2, color: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(middle, color);
    // (Half way it has less than half of its light, so no edge can be seen.)
    for (far, much) in [(0.5, 0.32), (1.0, 0.0)] {
        for i in 0..40 {
            mesh.colored_vertex(middle + Vec2::angled(i as f32 / 40.0 * std::f32::consts::TAU) * size * far, color.gamma_multiply(much));
        }
    }
    for i in 0..40 {
        let next = (i + 1) % 40;
        mesh.add_triangle(0, 1 + i, 1 + next);
        mesh.add_triangle(1 + i, 41 + i, 1 + next);
        mesh.add_triangle(1 + next, 41 + i, 41 + next);
    }
    painter.add(Shape::mesh(mesh));
}

/// Everything below a line: hills, or water. `edge` gives the height (0 to 1) at a place from left to right.
fn land(painter: &Painter, view: Rect, top: Color32, bottom: Color32, edge: impl Fn(f32) -> f32) {
    const PARTS: u32 = 120;
    let mut mesh = Mesh::default();
    for i in 0..=PARTS {
        let t = i as f32 / PARTS as f32;
        let (x, y) = (view.left() + view.width() * t, view.top() + view.height() * edge(t));
        // One soft pixel at the edge.
        mesh.colored_vertex(pos2(x, y - 1.0), Color32::TRANSPARENT);
        mesh.colored_vertex(pos2(x, y), top);
        mesh.colored_vertex(pos2(x, view.bottom()), bottom);
        if i > 0 {
            let now = i * 3;
            for row in 0..2 {
                mesh.add_triangle(now + row, now + row + 1, now + row - 3);
                mesh.add_triangle(now + row + 1, now + row - 2, now + row - 3);
            }
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// How many small things fit in this much room.
fn many(view: Rect, most: usize) -> usize {
    ((view.area() / 1_300_000.0 * most as f32) as usize).clamp(14, most)
}

fn stars(painter: &Painter, view: Rect, time: f32, count: usize, down_to: f32, k: f32) {
    for i in 0..many(view, count) {
        let at = view.min + vec2(chance(i, 1), chance(i, 2) * down_to) * view.size();
        let twinkle = 0.55 + 0.45 * (time * (0.6 + 1.8 * chance(i, 3)) + 6.3 * chance(i, 4)).sin();
        let size = (0.6 + 1.3 * chance(i, 5).powi(3)) * k.max(0.6);
        let color = mix(rgb(0xBFD4FF), rgb(0xFFE9CF), chance(i, 6)).gamma_multiply(twinkle);
        painter.circle_filled(at, size, color);
        if chance(i, 5) > 0.93 {
            shine(painter, at, Vec2::splat(size * 5.0), color.gamma_multiply(0.35));
        }
    }
}

/// Things that fall and drift: where one is, how near (0 to 1), and its number.
fn falling(view: Rect, time: f32, count: usize, speed: f32, mut show: impl FnMut(Pos2, f32, usize)) {
    for i in 0..many(view, count) {
        let near = chance(i, 10);
        let y = (chance(i, 11) + time * speed * (0.35 + near)).rem_euclid(1.0);
        let sway = (time * (0.4 + 0.5 * chance(i, 12)) + 6.3 * chance(i, 13)).sin() * 0.02;
        let x = (chance(i, 14) + sway + time * speed * 0.18 * (0.4 + near)).rem_euclid(1.0);
        show(pos2(view.left() - 10.0 + (view.width() + 20.0) * x, view.top() - 12.0 + (view.height() + 24.0) * y), near, i);
    }
}

fn village(painter: &Painter, view: Rect) {
    let ctx = painter.ctx();
    let id = egui::Id::unique("snowy village");
    let picture = ctx.data(|data| data.get_temp::<egui::TextureHandle>(id)).or_else(|| {
        let picture = image::load_from_memory(VILLAGE).ok()?.to_rgba8();
        let size = [picture.width() as usize, picture.height() as usize];
        let picture = ctx.load_texture("snowy village", egui::ColorImage::from_rgba_unmultiplied(size, &picture), egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear)));
        ctx.data_mut(|data| data.insert_temp(id, picture.clone()));
        Some(picture)
    });
    let Some(picture) = picture else { return };
    let size = picture.size_vec2();
    let part = view.size() / (size * (view.size() / size).max_elem());
    painter.image(picture.id(), view, Rect::from_center_size(pos2(0.5, 0.5), part), Color32::WHITE);
}

/// One petal, turning while it falls.
fn petal(painter: &Painter, at: Pos2, size: f32, turn: f32, color: Color32) {
    let flat = 0.35 + 0.65 * (turn * 1.7).cos().abs();
    let spin = egui::emath::Rot2::from_angle(turn);
    let points = [(-1.0, 0.0), (-0.55, -0.52), (0.2, -0.62), (0.85, -0.34), (0.68, 0.0), (0.85, 0.34), (0.2, 0.62), (-0.55, 0.52)];
    painter.add(Shape::convex_polygon(points.iter().map(|(x, y)| at + spin * vec2(*x, y * flat) * size).collect(), color, Stroke::NONE));
}

pub fn draw(painter: &Painter, view: Rect, key: &str, time: f32) {
    let k = (view.height() / 900.0).clamp(0.12, 1.6);
    let at = |x: f32, y: f32| view.min + vec2(x, y) * view.size();
    match key {
        "snow" => {
            village(painter, view);
            // Two lights in the village breathe a little.
            falling(view, time, 230, 0.055, |at, near, _| {
                let size = (0.9 + 3.0 * near * near) * k.max(0.35);
                painter.circle_filled(at, size * 1.7, Color32::WHITE.gamma_multiply(0.13));
                painter.circle_filled(at, size, Color32::WHITE.gamma_multiply(0.45 + 0.45 * near));
            });
        }
        "ocean" => {
            sky(painter, view, &[(0.0, 0x071426), (0.35, 0x0F3350), (0.56, 0x2F7C92), (0.6, 0x5DB0B4), (1.0, 0x0A2A44)]);
            stars(painter, view, time, 90, 0.4, k);
            let moon = at(0.72, 0.26);
            shine(painter, moon, Vec2::splat(330.0 * k), rgb(0xBFF0EA).gamma_multiply(0.45));
            painter.circle_filled(moon, 52.0 * k, rgb(0xF3FBEF));
            let waves = [(0.57, 0.006, 0x3C8FA3, 0x1C5D7C), (0.63, 0.010, 0x2C7892, 0x154A69), (0.71, 0.015, 0x1D5F7D, 0x0F3856), (0.81, 0.021, 0x124763, 0x0A2740), (0.92, 0.026, 0x0B304A, 0x061829)];
            for (row, (high, big, top, bottom)) in waves.into_iter().enumerate() {
                let r = row as f32;
                let way = if row % 2 == 0 { 1.0 } else { -1.0 };
                land(painter, view, rgb(top), rgb(bottom), |x| high + big * ((x * (17.0 - 2.4 * r) + way * time * (0.35 + 0.1 * r) + r * 2.0).sin() + 0.45 * (x * (31.0 - 3.0 * r) - time * 0.5 + r).sin()));
                // The moon on the water.
                for i in 0..7 {
                    let glint = (time * (0.9 + 0.3 * chance(i, row)) + 6.3 * chance(i, row + 40)).sin().max(0.0);
                    let spot = pos2(moon.x + (chance(i, row + 20) - 0.5) * (90.0 + 120.0 * r) * k, view.top() + view.height() * (high + 0.02 + 0.06 * chance(i, row + 30)));
                    painter.add(egui::epaint::EllipseShape::filled(spot, vec2(26.0 + 9.0 * r, 1.7) * k, rgb(0xE6FFF6).gamma_multiply(0.5 * glint)));
                }
            }
        }
        "sunset" => {
            sky(painter, view, &[(0.0, 0x2A1B4A), (0.28, 0x7A3468), (0.5, 0xD9596A), (0.66, 0xF79A5C), (0.78, 0xFFD08A), (1.0, 0xFFD08A)]);
            let sun = at(0.5, 0.62 + 0.004 * (time * 0.4).sin());
            shine(painter, sun, Vec2::splat(560.0 * k), rgb(0xFFE3A6).gamma_multiply(0.75));
            painter.circle_filled(sun, 96.0 * k, rgb(0xFFF1CC));
            // Long clouds that move slowly.
            for i in 0..9 {
                let x = (chance(i, 50) + time * 0.0022 * (1.0 + chance(i, 51))).rem_euclid(1.3) - 0.15;
                let spot = at(x, 0.12 + 0.42 * chance(i, 52));
                let color = mix(rgb(0xFFB37D), rgb(0xB95A86), chance(i, 53)).gamma_multiply(0.34);
                for part in 0..3 {
                    let size = vec2(190.0 - 46.0 * part as f32, 8.0) * k;
                    painter.add(egui::epaint::EllipseShape::filled(spot + vec2(30.0 * part as f32, -9.0 * part as f32) * k, size, color));
                }
            }
            let hills = [(0.72, 0.045, 5.0, 0xB4506A, 0x8C3E63), (0.79, 0.05, 7.0, 0x7C3560, 0x5B2A55), (0.87, 0.04, 9.0, 0x4A2350, 0x331A40), (0.95, 0.025, 13.0, 0x26133A, 0x170C27)];
            for (row, (high, big, wide, top, bottom)) in hills.into_iter().enumerate() {
                land(painter, view, rgb(top), rgb(bottom), |x| high - big * ((x * wide + row as f32 * 1.9).sin() + 0.35 * (x * wide * 2.3 + row as f32).sin()) * 0.6);
            }
        }
        "sakura" => {
            sky(painter, view, &[(0.0, 0x3A2347), (0.45, 0x8E4B74), (0.8, 0xE291A2), (1.0, 0xF7C3BE)]);
            let moon = at(0.3, 0.36);
            shine(painter, moon, Vec2::splat(460.0 * k), rgb(0xFFE4DF).gamma_multiply(0.5));
            painter.circle_filled(moon, 120.0 * k, rgb(0xFFEFE6));
            land(painter, view, rgb(0xA45E83), rgb(0x7E4470), |x| 0.80 - 0.16 * (1.0 - ((x - 0.72) / 0.32).abs()).max(0.0).powf(1.25) - 0.02 * (x * 9.0).sin());
            land(painter, view, rgb(0x6A3A63), rgb(0x46274A), |x| 0.90 - 0.03 * (x * 7.0 + 1.0).sin() - 0.01 * (x * 17.0).sin());
            // A branch from the top right corner, moving a little in the wind.
            let wind = (time * 0.7).sin() * 5.0 * k;
            let corner = view.right_top();
            let twig = |points: &[(f32, f32)], wide: f32| -> Vec<Pos2> {
                let line: Vec<Pos2> = points.iter().enumerate().map(|(i, (x, y))| corner + vec2(*x, *y) * k + vec2(0.0, wind * i as f32 / points.len() as f32)).collect();
                for (i, pair) in line.windows(2).enumerate() {
                    let wide = (wide * (1.0 - i as f32 / line.len() as f32)).max(2.0) * k;
                    painter.line_segment([pair[0], pair[1]], Stroke::new(wide, rgb(0x3B1E33)));
                    painter.circle_filled(pair[1], wide / 2.0, rgb(0x3B1E33));
                }
                line
            };
            let twigs = [
                twig(&[(20.0, 40.0), (-120.0, 95.0), (-250.0, 105.0), (-380.0, 160.0), (-500.0, 165.0), (-610.0, 215.0)], 26.0),
                twig(&[(-250.0, 105.0), (-320.0, 190.0), (-420.0, 250.0), (-470.0, 330.0)], 13.0),
                twig(&[(-120.0, 95.0), (-170.0, 200.0), (-250.0, 280.0), (-270.0, 370.0)], 14.0),
                twig(&[(-380.0, 160.0), (-450.0, 90.0), (-540.0, 70.0)], 9.0),
            ];
            for (t, line) in twigs.iter().enumerate() {
                for i in 0..line.len() * 5 {
                    let along = 0.6 + chance(i, 60 + t) * (line.len() as f32 - 1.65);
                    let (from, part) = (along as usize, along.fract());
                    let spot = line[from] + (line[(from + 1).min(line.len() - 1)] - line[from]) * part + (vec2(chance(i, 70 + t), chance(i, 80 + t)) - Vec2::splat(0.5)) * 62.0 * k;
                    let size = (9.0 + 8.0 * chance(i, 90 + t)) * k;
                    let color = mix(rgb(0xFFD9E2), rgb(0xF49AB6), chance(i, 95 + t));
                    let turn = 6.3 * chance(i, 99 + t);
                    for leaf in 0..5 {
                        painter.circle_filled(spot + Vec2::angled(turn + leaf as f32 * 1.2566) * size * 0.62, size * 0.52, color);
                    }
                    painter.circle_filled(spot, size * 0.24, rgb(0xC94F78));
                }
            }
            falling(view, time, 60, 0.045, |at, near, i| petal(painter, at, (5.0 + 8.0 * near) * k.max(0.35), time * (0.5 + chance(i, 7)) + 6.3 * chance(i, 8), mix(rgb(0xFFDCE5), rgb(0xF7A3BD), chance(i, 9)).gamma_multiply(0.95)));
        }
        "galaxy" => {
            sky(painter, view, &[(0.0, 0x080616), (0.5, 0x150D33), (1.0, 0x0A0820)]);
            let clouds = [(0.2, 0.72, 620.0, 300.0, 0x5B2FB8), (0.42, 0.52, 560.0, 270.0, 0xB0388F), (0.62, 0.36, 560.0, 260.0, 0x4746D6), (0.82, 0.2, 520.0, 270.0, 0x1E86C8), (0.5, 0.46, 300.0, 130.0, 0xFFB5DA)];
            for (i, (x, y, wide, high, color)) in clouds.into_iter().enumerate() {
                let move_ = vec2((time * 0.05 + i as f32).sin(), (time * 0.04 + i as f32 * 2.0).cos()) * 22.0 * k;
                shine(painter, at(x, y) + move_, vec2(wide, high) * k * 1.15, rgb(color).gamma_multiply(0.42));
            }
            stars(painter, view, time, 420, 1.0, k);
            // A planet with a ring: half of the ring is behind it.
            let (middle, size) = (at(0.8, 0.7), 74.0 * k);
            shine(painter, middle, Vec2::splat(size * 2.4), rgb(0xFFB98A).gamma_multiply(0.22));
            let ring = |from: usize| {
                let turn = egui::emath::Rot2::from_angle(-0.32);
                let points = (from..=from + 30).map(|i| middle + turn * (Vec2::angled(i as f32 / 30.0 * std::f32::consts::PI) * vec2(2.05, 0.52) * size)).collect();
                painter.add(Shape::line(points, Stroke::new(size * 0.13, rgb(0xF3CFA8).gamma_multiply(0.8))));
            };
            ring(30);
            for i in 0..24 {
                let t = i as f32 / 24.0;
                painter.circle_filled(middle - vec2(0.24, 0.24) * size * t, size * (1.0 - 0.62 * t), mix(rgb(0x7A3A78), rgb(0xFFB27F), t));
            }
            ring(0);
            // Now and then a shooting star.
            let turn = (time / 7.0).fract() * 7.0;
            if turn < 0.9 {
                let number = (time / 7.0) as usize;
                let head = at(0.15 + 0.6 * chance(number, 21), 0.08 + 0.3 * chance(number, 22)) + vec2(620.0, 250.0) * k * turn;
                let light = (turn / 0.9 * std::f32::consts::PI).sin();
                for i in 0..14 {
                    let t = i as f32 / 14.0;
                    painter.line_segment([head - vec2(150.0, 60.5) * k * t, head - vec2(150.0, 60.5) * k * (t + 0.08)], Stroke::new(2.4 * k * (1.0 - t), Color32::WHITE.gamma_multiply(light * (1.0 - t))));
                }
            }
        }
        "aurora" => {
            sky(painter, view, &[(0.0, 0x050B1C), (0.55, 0x0B2136), (0.85, 0x143B49), (1.0, 0x143B49)]);
            stars(painter, view, time, 200, 0.75, k);
            for (row, (high, light, end)) in [(0.50, 0x3CF2A6, 0x3A6BFF), (0.40, 0x55F7C8, 0x9A4DFF), (0.58, 0x9BFF9A, 0x18B6C9)].into_iter().enumerate() {
                let r = row as f32;
                let mut mesh = Mesh::default();
                const PARTS: u32 = 150;
                for i in 0..=PARTS {
                    let x = i as f32 / PARTS as f32;
                    let y = high + 0.07 * (x * (4.0 + r) + time * 0.13 + r * 2.0).sin() + 0.028 * (x * (11.0 + r) - time * 0.21).sin();
                    let much = (0.45 + 0.35 * (x * 9.0 - time * 0.3 + r * 3.0).sin() + 0.2 * (x * 47.0 + time * 0.7 + r).sin()).clamp(0.04, 1.0) * (x * std::f32::consts::PI).sin().max(0.0).sqrt() * 0.62;
                    let tall = 0.26 + 0.09 * (x * 7.0 + time * 0.17 + r).sin();
                    mesh.colored_vertex(at(x, y + 0.035), Color32::TRANSPARENT);
                    mesh.colored_vertex(at(x, y), rgb(light).gamma_multiply(much));
                    mesh.colored_vertex(at(x, y - tall * 0.4), mix(rgb(light), rgb(end), 0.55).gamma_multiply(much * 0.5));
                    mesh.colored_vertex(at(x, y - tall), Color32::TRANSPARENT);
                    if i > 0 {
                        let now = i * 4;
                        for row in 0..3 {
                            mesh.add_triangle(now + row, now + row + 1, now + row - 4);
                            mesh.add_triangle(now + row + 1, now + row - 3, now + row - 4);
                        }
                    }
                }
                painter.add(Shape::mesh(mesh));
            }
            let peaks = |x: f32, wide: f32, move_: f32| ((x * wide + move_).fract() * 2.0 - 1.0).abs();
            land(painter, view, rgb(0x1C4658), rgb(0x12303F), |x| 0.72 + 0.13 * peaks(x, 3.1, 0.2) + 0.03 * peaks(x, 11.0, 0.5));
            land(painter, view, rgb(0x0F2B3B), rgb(0x0A1C29), |x| 0.80 + 0.12 * peaks(x, 4.3, 0.7) + 0.025 * peaks(x, 17.0, 0.1));
            // Fir trees in front.
            for i in 0..46 {
                let foot = at((i as f32 + chance(i, 31)) / 46.0, 1.01);
                let tall = (70.0 + 80.0 * chance(i, 32)) * k;
                for part in 0..3 {
                    let p = part as f32;
                    let (top, wide) = (foot - vec2(0.0, tall * (1.0 - 0.24 * p)), tall * (0.15 + 0.07 * p));
                    painter.add(Shape::convex_polygon(vec![top, top + vec2(wide, tall * 0.42), top + vec2(-wide, tall * 0.42)], rgb(0x06121B), Stroke::NONE));
                }
            }
        }
        _ => {}
    }
}
