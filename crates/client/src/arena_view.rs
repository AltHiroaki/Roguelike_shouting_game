//! 対戦中の盤面と、画面上部のHPなどの表示。

use arena_core::ability::Category;
use arena_core::bullet::flags;
use arena_core::consts::*;
use arena_core::player::Player;
use arena_core::{Ability, MapKind, Sim, V2};
use macroquad::prelude::*;

use crate::fx::Fx;
use crate::gfx::{alpha, palette, Align, Gfx, Sprite, H, W};

/// 盤面の座標から仮想画面への変換
#[derive(Clone, Copy)]
pub struct ArenaView {
    pub origin: Vec2,
    pub k: f32,
}

impl ArenaView {
    pub fn full() -> ArenaView {
        let k = 1.18;
        ArenaView { origin: vec2((W - ARENA_W * k) / 2.0, H - ARENA_H * k - 6.0), k }
    }
    pub fn at(&self, p: Vec2) -> Vec2 {
        self.origin + p * self.k
    }
    pub fn rect(&self) -> Rect {
        Rect::new(self.origin.x, self.origin.y, ARENA_W * self.k, ARENA_H * self.k)
    }
}

pub fn ability_color(a: Ability) -> Color {
    match a.info().category {
        Category::Weapon => palette::YELLOW,
        Category::Body => palette::GREEN,
        Category::Skill => palette::WALL,
        Category::Passive => palette::POISON,
    }
}

pub fn draw_map(g: &Gfx, map: MapKind, v: &ArenaView) {
    let r = v.rect();
    g.fill(r, palette::FLOOR);
    let line = 1.0;
    for i in 1..(ARENA_W / GRID) as i32 {
        let x = r.x + i as f32 * GRID * v.k;
        draw_rectangle(x - line / 2.0, r.y, line, r.h, palette::GRID);
    }
    for i in 1..(ARENA_H / GRID) as i32 {
        let y = r.y + i as f32 * GRID * v.k;
        draw_rectangle(r.x, y - line / 2.0, r.w, line, palette::GRID);
    }
    let walls = map.walls();
    for (pad, c) in [(7.0, alpha(palette::WALL, 0.10)), (4.0, alpha(palette::WALL, 0.18)), (WALL_HALF_THICKNESS, palette::WALL)] {
        for w in &walls {
            let a = v.at(vec2(w.a.x - pad, w.a.y - pad));
            let b = v.at(vec2(w.b.x + pad, w.b.y + pad));
            draw_rectangle(a.x, a.y, b.x - a.x, b.y - a.y, c);
        }
    }
    g.frame(r, 2.0, palette::LINE);
}

/// 描画に必要な、シミュレーションの外側の情報
pub struct Scene<'a> {
    pub sim: &'a Sim,
    pub me: usize,
    /// 前のフレームから次のフレームまでの進み具合(0〜1)
    pub t: f32,
    /// 巻き戻しで相手の位置が飛ぶのを、目立たなくするためのずれ
    pub foe_offset: Vec2,
    /// 観戦画面では透明化した相手も見せる
    pub spectating: bool,
}

impl Scene<'_> {
    pub fn pos_of(&self, i: usize) -> Vec2 {
        let p = &self.sim.players[i];
        let base = lerp(p.prev, p.pos, self.t);
        if i == self.me {
            base
        } else {
            base + self.foe_offset
        }
    }
}

fn lerp(a: V2, b: V2, t: f32) -> Vec2 {
    let p = a.lerp(b, t);
    vec2(p.x, p.y)
}

pub fn draw_scene(g: &Gfx, v: &ArenaView, s: &Scene, fx: &Fx) {
    draw_map(g, s.sim.map, v);
    draw_zones(g, v, s);
    // 時が止まっている間は、盤面を暗くして動ける側だけを目立たせる
    if s.sim.time_stopped() {
        g.fill(v.rect(), Color::new(0.10, 0.07, 0.0, 0.55));
    }
    draw_bullets(g, v, s);
    for i in [1 - s.me, s.me] {
        let p = &s.sim.players[i];
        let hidden = p.invisible > 0;
        if p.hp <= 0 || (hidden && i != s.me && !s.spectating) {
            continue;
        }
        draw_player(g, v, p, s.pos_of(i), i == s.me, if hidden { 0.35 } else { 1.0 });
    }
    fx.draw(g, v);
}

/// 自己再生の陣。残り時間が短くなるほど薄くなる
fn draw_zones(g: &Gfx, v: &ArenaView, s: &Scene) {
    for p in s.sim.players.iter().filter(|p| p.zone_left > 0) {
        let c = v.at(vec2(p.zone.x, p.zone.y));
        let a = 0.35 + 0.65 * p.zone_left as f32 / ZONE_TIME as f32;
        g.sprite(Sprite::Disc, c, ZONE_RADIUS * v.k, alpha(palette::GREEN, 0.14 * a));
        g.sprite(Sprite::Ring, c, ZONE_RADIUS * v.k, alpha(palette::GREEN, 0.7 * a));
    }
}

fn draw_bullets(g: &Gfx, v: &ArenaView, s: &Scene) {
    let look = |b: &arena_core::bullet::Bullet| {
        if b.has(flags::GHOST) && !b.has(flags::PHASED) {
            Color::new(1.0, 1.0, 1.0, 0.55)
        } else if b.has(flags::POISON) {
            palette::POISON
        } else if b.has(flags::COLD) {
            palette::COLD
        } else if b.owner as usize == s.me {
            palette::YELLOW
        } else {
            palette::rgb(255, 140, 70)
        }
    };
    // 同じ種類の図形をまとめて描くと、GPUへの命令が少なく済む
    for b in &s.sim.bullets {
        let head = lerp(b.prev, b.pos, s.t);
        let tail = head - vec2(b.vel.x, b.vel.y) * 1.6;
        let (a, z) = (v.at(tail), v.at(head));
        draw_line(a.x, a.y, z.x, z.y, b.radius * 1.3 * v.k, alpha(look(b), 0.25));
    }
    for b in &s.sim.bullets {
        g.sprite(Sprite::Glow, v.at(lerp(b.prev, b.pos, s.t)), b.radius * 3.4 * v.k, alpha(look(b), 0.55));
    }
    for b in &s.sim.bullets {
        g.sprite(Sprite::Disc, v.at(lerp(b.prev, b.pos, s.t)), b.radius * v.k, look(b));
    }
    // 機雷は、自分のものと相手のものを輪の色で見分ける
    for b in s.sim.bullets.iter().filter(|b| b.has(flags::MINE)) {
        let color = if b.owner as usize == s.me { palette::ME } else { palette::FOE };
        g.sprite(Sprite::Ring, v.at(lerp(b.prev, b.pos, s.t)), b.radius * 2.0 * v.k, alpha(color, 0.9));
    }
}

fn draw_player(g: &Gfx, v: &ArenaView, p: &Player, pos: Vec2, mine: bool, a: f32) {
    let c = v.at(pos);
    let r = p.stats.radius * v.k;
    let color = if mine { palette::ME } else { palette::FOE };
    let dir = Vec2::from_angle(p.aim);

    g.sprite(Sprite::Glow, c, r * 2.3, alpha(color, 0.45 * a));
    let muzzle = c + dir * (r + 11.0 * v.k);
    draw_line(c.x, c.y, muzzle.x, muzzle.y, 7.0 * v.k.min(r / 12.0), alpha(palette::TEXT, a));
    g.sprite(Sprite::Disc, c, r, alpha(color, a));
    g.sprite(Sprite::Disc, c, r * 0.55, alpha(palette::FLOOR, 0.55 * a));
    if p.poison > 0 {
        g.sprite(Sprite::Disc, c, r, alpha(palette::POISON, (0.3 + p.poison_stack as f32 * 0.05).min(0.75) * a));
    }
    if p.cold > 0 {
        g.sprite(Sprite::Disc, c, r, alpha(palette::COLD, 0.45 * a));
    }
    if p.frozen > 0 {
        g.sprite(Sprite::Disc, c, r * 1.15, alpha(palette::COLD, 0.8 * a));
        g.sprite(Sprite::Ring, c, r * 1.3, alpha(WHITE, 0.9 * a));
    }
    if p.thirst_stack > 0 {
        let strength = p.thirst_stack as f32 / THIRST_MAX as f32;
        g.sprite(Sprite::Ring, c, r * 1.25, alpha(palette::YELLOW, (0.25 + 0.55 * strength) * a));
    }
    if p.is_confident() {
        g.sprite(Sprite::Glow, c, r * 3.0, alpha(palette::POISON, 0.4 * a));
    }
    if p.is_sprinting() {
        let back = v.at(vec2(p.pos.x, p.pos.y)) - v.at(vec2(p.prev.x, p.prev.y));
        for n in 1..=3 {
            g.sprite(Sprite::Disc, c - back * n as f32 * 2.5, r * (1.0 - 0.2 * n as f32), alpha(color, 0.22 * a));
        }
    }
    if p.is_braced() {
        // 四隅のかぎ括弧で、構えていることを示す
        let d = r + 7.0 * v.k;
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let corner = c + vec2(x, y) * d;
            let c = alpha(palette::GREEN, a);
            draw_line(corner.x, corner.y, corner.x - x * d * 0.5, corner.y, 3.0, c);
            draw_line(corner.x, corner.y, corner.x, corner.y - y * d * 0.5, 3.0, c);
        }
    }
    if p.charged {
        g.sprite(Sprite::Glow, muzzle, 13.0 * v.k, alpha(palette::YELLOW, a));
        g.sprite(Sprite::Disc, muzzle, 5.0 * v.k, alpha(WHITE, a));
    }
    if p.is_guarding() {
        let shield = r + 9.0 * v.k;
        g.sprite(Sprite::Disc, c, shield, alpha(palette::WALL, 0.22 * a));
        g.sprite(Sprite::Ring, c, shield, alpha(palette::WALL, a));
    }

    // 頭上: HP、足元: 残弾とガードの待ち時間
    let w = 56.0;
    let top = c.y - r - 20.0;
    let hp_bar = Rect::new(c.x - w / 2.0, top, w, 7.0);
    let rate = |hp: i32| hp as f32 / p.stats.max_hp as f32;
    if p.delayed_damage > 0 {
        // これから減る分を、違う色で見せる
        bar(g, hp_bar, rate(p.hp), palette::ORANGE, a);
        g.fill(Rect::new(hp_bar.x, hp_bar.y, w * rate((p.hp - p.delayed_damage).max(0)), hp_bar.h), alpha(hp_color(p), a));
    } else {
        bar(g, hp_bar, rate(p.hp), hp_color(p), a);
    }
    let below = c.y + r + 14.0;
    if p.is_reloading() {
        let done = 1.0 - p.reload_left as f32 / p.stats.reload.max(1) as f32;
        bar(g, Rect::new(c.x - w / 2.0, below, w, 6.0), done, palette::YELLOW, a);
    } else {
        let n = p.stats.max_ammo;
        let gap = (w / n as f32).min(12.0);
        for i in 0..n {
            let x = c.x + (i as f32 - (n - 1) as f32 / 2.0) * gap;
            let on = i < p.ammo;
            draw_rectangle(x - gap * 0.35, below, gap * 0.7, 6.0, alpha(if on { palette::YELLOW } else { palette::LINE }, a));
        }
    }
    if p.guard_wait > 0 {
        let done = 1.0 - p.guard_wait as f32 / p.stats.guard_cooldown as f32;
        bar(g, Rect::new(c.x - w / 2.0, below + 9.0, w, 4.0), done, palette::WALL, a * 0.8);
    }
}

fn hp_color(p: &Player) -> Color {
    if p.hp * 10 <= p.stats.max_hp * 3 {
        palette::FOE
    } else {
        palette::GREEN
    }
}

fn bar(g: &Gfx, r: Rect, rate: f32, c: Color, a: f32) {
    g.fill(r, Color::new(0.0, 0.0, 0.0, 0.6 * a));
    g.fill(Rect::new(r.x, r.y, r.w * rate.clamp(0.0, 1.0), r.h), alpha(c, a));
}

/// 画面上部の表示。左が先に部屋を作った側で、開始位置の左右とそろえてある
pub fn draw_hud(g: &Gfx, s: &Scene, names: [&str; 2]) {
    for (i, p) in s.sim.players.iter().enumerate() {
        let left = i == 0;
        let w = 470.0;
        let x = if left { 74.0 } else { W - 74.0 - w };
        let color = if i == s.me { palette::ME } else { palette::FOE };
        let r = Rect::new(x, 12.0, w, 26.0);
        g.fill(r, Color::new(0.0, 0.0, 0.0, 0.6));
        // 中央に近い側から減っていく
        let fill = r.w * (p.hp as f32 / p.stats.max_hp as f32).clamp(0.0, 1.0);
        g.fill(Rect::new(if left { r.x + r.w - fill } else { r.x }, r.y, fill, r.h), hp_color(p));
        g.frame(r, 2.0, color);
        let (edge, align) = if left { (r.x + 10.0, Align::Left) } else { (r.x + r.w - 10.0, Align::Right) };
        let shadow = Color::new(0.0, 0.0, 0.0, 0.75);
        g.text(names[i], vec2(edge + 1.5, 33.5), 19.0, shadow, align);
        g.text(names[i], vec2(edge, 32.0), 19.0, WHITE, align);
        let (inner, align) = if left { (r.x + r.w - 10.0, Align::Right) } else { (r.x + 10.0, Align::Left) };
        let hp = format!("{} / {}", p.hp.max(0), p.stats.max_hp);
        g.title(&hp, vec2(inner + 1.5, 33.5), 19.0, shadow, align);
        g.title(&hp, vec2(inner, 32.0), 19.0, WHITE, align);

        // 勝ち数と、持っている能力
        let step = if left { 1.0 } else { -1.0 };
        let start = if left { r.x + 9.0 } else { r.x + r.w - 9.0 };
        for n in 0..MAX_WINS {
            let at = vec2(start + step * n as f32 * 22.0, 56.0);
            if n < p.wins {
                g.sprite(Sprite::Disc, at, 8.0, palette::YELLOW);
            } else {
                g.sprite(Sprite::Ring, at, 8.0, palette::LINE);
            }
        }
        let mut x = start + step * 118.0;
        for a in p.loadout.iter() {
            let info = a.info();
            let tw = g.text_width(info.title, 17.0);
            if left && x + tw > W / 2.0 - 60.0 || !left && x - tw < W / 2.0 + 60.0 {
                break;
            }
            g.text(info.title, vec2(x, 62.0), 17.0, ability_color(a), if left { Align::Left } else { Align::Right });
            x += step * (tw + 14.0);
        }
    }
}
