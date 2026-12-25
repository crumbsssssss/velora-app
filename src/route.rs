//! The way of a line from one card to another. When other cards are in between, it bends around them.

use eframe::egui::{Pos2, Rect, Vec2, pos2};

const AWAY: f32 = 26.0; // how far it stays from the cards it goes around

/// Where it starts and ends: a point on the edge of a card, and the way it leaves that card.
pub type End = (Pos2, Vec2);

/// A soft curve straight to the other card.
pub fn curve((a, a_way): End, (b, b_way): End) -> Vec<Pos2> {
    let reach = (a.distance(b) * 0.42).max(24.0);
    let (c, d) = (a + a_way * reach, b + b_way * reach);
    (0..=96)
        .map(|i| {
            let (t, u) = (i as f32 / 96.0, 1.0 - i as f32 / 96.0);
            (a.to_vec2() * (u * u * u) + c.to_vec2() * (3.0 * u * u * t) + d.to_vec2() * (3.0 * u * t * t) + b.to_vec2() * (t * t * t)).to_pos2()
        })
        .collect()
}

/// Does the straight line from `a` to `b` go through this card?
fn hits(rect: Rect, a: Pos2, b: Pos2) -> bool {
    let (mut from, mut to) = (0.0f32, 1.0f32);
    for (start, way, low, high) in [(a.x, b.x - a.x, rect.left(), rect.right()), (a.y, b.y - a.y, rect.top(), rect.bottom())] {
        if way.abs() < 1e-4 {
            if start <= low || start >= high {
                return false;
            }
            continue;
        }
        let (one, two) = ((low - start) / way, (high - start) / way);
        (from, to) = (from.max(one.min(two)), to.min(one.max(two)));
    }
    from < to
}

/// A curve that hangs down in the middle (or goes up: less than 0), like a rope. It still leaves its cards straight.
fn hung(direct: &[Pos2], down: f32) -> Vec<Pos2> {
    let last = (direct.len() - 1) as f32;
    direct.iter().enumerate().map(|(at, point)| *point + Vec2::new(0.0, down * (1.0 - (at as f32 / last * std::f32::consts::TAU).cos()) / 2.0)).collect()
}

/// How much a rope between these two hangs: a lot when they are near, little when it is pulled long.
fn slack(a: Pos2, b: Pos2) -> f32 {
    let long = a.distance(b).max(1.0);
    (long * 0.2).min(74.0 - long * 0.03).max(16.0f32.min(long * 0.2)) * ((b.x - a.x).abs() / long)
}

/// The way from one card to another, around all the others. `own`: the two cards themselves.
pub fn way(start: End, end: End, own: [Rect; 2], others: &[Rect]) -> Vec<Pos2> {
    let direct = curve(start, end);
    // It hangs as a rope does. When a card is in the way, it hangs more, or goes over it, in one soft bow.
    let rest = slack(start.0, end.0);
    let flat = (end.0.x - start.0.x).abs() > (end.0.y - start.0.y).abs() * 0.6;
    let more = [70.0, -50.0, 110.0, -90.0, 150.0, -130.0, 190.0, -170.0];
    for down in std::iter::once(rest).chain(more.into_iter().filter(|_| flat)) {
        let bow = hung(&direct, down);
        let free = |rect: &Rect| !bow.windows(2).any(|pair| hits(*rect, pair[0], pair[1]));
        if others.iter().all(|rect| free(&rect.expand(8.0))) && (down == rest || own.iter().all(|rect| free(&rect.shrink(1.0)))) {
            return bow;
        }
    }
    let (first, last) = (start.0 + start.1 * AWAY, end.0 + end.1 * AWAY);
    // One that lies on top of an end can't be avoided.
    let walls: Vec<Rect> = own.iter().map(|rect| rect.shrink(1.0)).chain(others.iter().map(|rect| rect.expand(AWAY - 8.0)).filter(|rect| !rect.contains(first) && !rect.contains(last))).collect();
    let mut spots = vec![first, last];
    for rect in own.iter().chain(others).map(|rect| rect.expand(AWAY)) {
        spots.extend([rect.left_top(), rect.right_top(), rect.left_bottom(), rect.right_bottom()].into_iter().filter(|spot| !walls.iter().any(|wall| wall.contains(*spot))));
    }
    // The shortest way over the corners. Every bend costs a little, so it doesn't wriggle.
    let mut best = vec![(f32::INFINITY, 0usize); spots.len()];
    let mut done = vec![false; spots.len()];
    best[0].0 = 0.0;
    while let Some(at) = (0..spots.len()).filter(|at| !done[*at] && best[*at].0.is_finite()).min_by(|a, b| best[*a].0.total_cmp(&best[*b].0)) {
        if at == 1 {
            break;
        }
        done[at] = true;
        for next in 1..spots.len() {
            let long = best[at].0 + spots[at].distance(spots[next]) + 30.0;
            if !done[next] && long < best[next].0 && !walls.iter().any(|wall| hits(*wall, spots[at], spots[next])) {
                best[next] = (long, at);
            }
        }
    }
    if !best[1].0.is_finite() {
        return direct;
    }
    let mut corners = vec![end.0, last];
    let mut at = 1;
    while at != 0 {
        at = best[at].1;
        corners.push(spots[at]);
    }
    corners.push(start.0);
    corners.reverse();
    even(&round(&corners))
}

/// Round corners instead of sharp ones.
fn round(corners: &[Pos2]) -> Vec<Pos2> {
    let mut points = vec![corners[0]];
    for three in corners.windows(3) {
        let (a, b, c) = (three[0], three[1], three[2]);
        let near = |to: Pos2| b + (to - b).normalized() * (to.distance(b) / 2.0).min(80.0);
        let (from, to) = (near(a), near(c));
        points.extend((0..=12).map(|i| i as f32 / 12.0).map(|t| {
            let (one, two) = (from + (b - from) * t, b + (to - b) * t);
            one + (two - one) * t
        }));
    }
    points.push(corners[corners.len() - 1]);
    points
}

/// The same line with points at even distances, so light runs along it at one speed.
fn even(points: &[Pos2]) -> Vec<Pos2> {
    let long: f32 = points.windows(2).map(|pair| pair[0].distance(pair[1])).sum();
    let count = ((long / 6.0) as usize).clamp(96, 400);
    let mut new = Vec::with_capacity(count + 1);
    let (mut at, mut before) = (0, 0.0);
    for i in 0..=count {
        let goal = long * i as f32 / count as f32;
        while at + 2 < points.len() && before + points[at].distance(points[at + 1]) < goal {
            before += points[at].distance(points[at + 1]);
            at += 1;
        }
        let piece = points[at].distance(points[at + 1]).max(1e-4);
        new.push(points[at] + (points[at + 1] - points[at]) * ((goal - before) / piece).clamp(0.0, 1.0));
    }
    new
}

#[test]
fn bends_around_a_card_in_between() {
    let card = |x: f32, y: f32| Rect::from_min_size(pos2(x, y), Vec2::new(400.0, 500.0));
    let (a, b, wall) = (card(0.0, 0.0), card(1200.0, 40.0), card(600.0, -100.0));
    let ends = ((a.right_center(), Vec2::new(1.0, 0.0)), (b.left_center(), Vec2::new(-1.0, 0.0)));
    let free = way(ends.0, ends.1, [a, b], &[card(600.0, 900.0)]);
    let straight = curve(ends.0, ends.1);
    assert!(free[48].y > straight[48].y + 15.0 && free[0] == straight[0] && free[96] == straight[96], "it hangs a little");
    // A small card on the wire: one soft bow is enough.
    let clock = Rect::from_center_size(straight[48], Vec2::new(200.0, 120.0));
    let bow = way(ends.0, ends.1, [a, b], &[clock]);
    assert!(bow.len() == 97 && bow.windows(2).all(|pair| !hits(clock, pair[0], pair[1])));
    let bent = way(ends.0, ends.1, [a, b], &[wall]);
    assert!(bent.windows(2).all(|pair| !hits(wall, pair[0], pair[1]) && !hits(a.shrink(1.0), pair[0], pair[1]) && !hits(b.shrink(1.0), pair[0], pair[1])));
    assert!(bent[0].distance(ends.0.0) < 0.1 && bent[bent.len() - 1].distance(ends.1.0) < 0.1);
    // A whole wall of cards, and no way through between them.
    let all: Vec<Rect> = (0..5).map(|i| card(600.0, -1100.0 + 510.0 * i as f32)).collect();
    let bent = way(ends.0, ends.1, [a, b], &all);
    assert!(all.iter().all(|wall| bent.windows(2).all(|pair| !hits(*wall, pair[0], pair[1]))));
    // Cards that lie on each other don't break anything.
    assert!(way(ends.0, ends.1, [a, b], &[card(300.0, 0.0)]).len() > 90);
}
