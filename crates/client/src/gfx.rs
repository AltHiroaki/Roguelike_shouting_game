//! 仮想画面と描画部品。
//!
//! 縦720・横1280以上の仮想座標で描き、実際の画面に合わせて拡大する。
//! 横長のスマホでは左右に余白が広がり、そこに親指が乗る。

use macroquad::prelude::*;

pub const W: f32 = 1280.0;
pub const H: f32 = 720.0;

pub mod palette {
    use macroquad::color::Color;
    pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
        Color::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0)
    }
    pub const BG: Color = rgb(13, 17, 26);
    pub const FLOOR: Color = rgb(20, 25, 35);
    pub const GRID: Color = rgb(34, 43, 61);
    pub const PANEL: Color = rgb(29, 37, 54);
    pub const LINE: Color = rgb(70, 86, 118);
    pub const TEXT: Color = rgb(232, 238, 248);
    pub const DIM: Color = rgb(150, 164, 190);
    pub const WALL: Color = rgb(0, 229, 255);
    pub const ME: Color = rgb(100, 150, 255);
    pub const FOE: Color = rgb(255, 100, 100);
    pub const YELLOW: Color = rgb(255, 214, 64);
    pub const ORANGE: Color = rgb(255, 150, 60);
    pub const GREEN: Color = rgb(77, 224, 138);
    pub const POISON: Color = rgb(214, 92, 255);
    pub const COLD: Color = rgb(130, 224, 255);
    pub const GOOD: Color = rgb(110, 220, 255);
    pub const BAD: Color = rgb(255, 150, 160);
}

pub fn alpha(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, c.a * a)
}

#[derive(Clone, Copy)]
pub enum Sprite {
    /// 縁のなめらかな円
    Disc,
    Ring,
    /// 外側ほど薄い光
    Glow,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Align {
    Left,
    Center,
    Right,
}

pub struct Gfx {
    body: Font,
    display: Font,
    sprites: Texture2D,
    /// 仮想座標1あたりの画面上の長さ
    pub scale: f32,
    /// 仮想座標で見えている範囲。`W`×`H`を必ず含む
    pub view: Rect,
}

const CELL: usize = 128;

impl Gfx {
    pub fn new() -> Gfx {
        let font = |bytes: &[u8]| {
            let f = load_ttf_font_from_bytes(bytes).expect("同梱フォントは読み込める");
            // 大きな文字を先に作り、文字用のテクスチャを広げておく。
            // 遊んでいる途中で広がると、そのフレームだけ文字が乱れる
            f.populate_font_cache(&('A'..='Z').chain('0'..='9').collect::<Vec<_>>(), 260);
            f
        };
        Gfx {
            body: font(include_bytes!("../assets/body.ttf")),
            display: font(include_bytes!("../assets/display.ttf")),
            sprites: make_sprites(),
            scale: 1.0,
            view: Rect::new(0.0, 0.0, W, H),
        }
    }

    pub fn begin_frame(&mut self) {
        let (sw, sh) = (screen_width().max(1.0), screen_height().max(1.0));
        self.scale = (sw / W).min(sh / H);
        let (vw, vh) = (sw / self.scale, sh / self.scale);
        self.view = Rect::new((W - vw) / 2.0, (H - vh) / 2.0, vw, vh);
        // 上が0、下に向かって増える座標にする
        let cam = Camera2D {
            target: vec2(self.view.x + vw / 2.0, self.view.y + vh / 2.0),
            zoom: vec2(2.0 / vw, 2.0 / vh),
            ..Default::default()
        };
        set_camera(&cam);
        clear_background(palette::BG);
    }

    /// 画面上の位置(CSSピクセル)を仮想座標にする
    pub fn to_virtual(&self, p: Vec2) -> Vec2 {
        vec2(self.view.x + p.x / self.scale, self.view.y + p.y / self.scale)
    }

    pub fn sprite(&self, s: Sprite, at: Vec2, radius: f32, color: Color) {
        let cell = CELL as f32;
        // 円の外側に余白を取ってあるので、その分だけ大きく描く
        let r = if matches!(s, Sprite::Glow) { radius } else { radius * (cell / 2.0) / SHAPE_R };
        draw_texture_ex(
            &self.sprites,
            at.x - r,
            at.y - r,
            color,
            DrawTextureParams {
                dest_size: Some(vec2(r * 2.0, r * 2.0)),
                source: Some(Rect::new(s as usize as f32 * cell, 0.0, cell, cell)),
                ..Default::default()
            },
        );
    }

    /// 画面上の大きさで文字を作り、拡大によるぼやけを防ぐ
    fn font_params(&self, size: f32) -> (u16, f32) {
        let px = size * self.scale;
        // 画面の大きさが変わるたびに全種類の文字を作り直さないよう、大きさを段階に丸める
        let step = (px / 14.0).round().max(1.0);
        let px = ((px / step).round() * step).clamp(6.0, 200.0);
        (px as u16, size / px)
    }

    pub fn text_width(&self, s: &str, size: f32) -> f32 {
        let (px, k) = self.font_params(size);
        measure_text(s, Some(&self.body), px, k).width
    }

    fn put(&self, font: &Font, s: &str, at: Vec2, size: f32, color: Color, align: Align) {
        let (px, k) = self.font_params(size);
        let w = measure_text(s, Some(font), px, k).width;
        let x = match align {
            Align::Left => at.x,
            Align::Center => at.x - w / 2.0,
            Align::Right => at.x - w,
        };
        draw_text_ex(s, x, at.y, TextParams { font: Some(font), font_size: px, font_scale: k, color, ..Default::default() });
    }

    /// `at.y`は文字の下端(ベースライン)
    pub fn text(&self, s: &str, at: Vec2, size: f32, color: Color, align: Align) {
        self.put(&self.body, s, at, size, color, align);
    }
    /// 英数字だけの見出し
    pub fn title(&self, s: &str, at: Vec2, size: f32, color: Color, align: Align) {
        self.put(&self.display, s, at, size, color, align);
    }

    /// 幅に収まるように折り返して描き、次の行のベースラインを返す。
    pub fn paragraph(&self, s: &str, at: Vec2, width: f32, size: f32, color: Color, align: Align) -> f32 {
        let mut y = at.y;
        for line in self.wrap(s, width, size) {
            self.text(&line, vec2(at.x, y), size, color, align);
            y += size * 1.45;
        }
        y
    }

    fn wrap(&self, s: &str, width: f32, size: f32) -> Vec<String> {
        let mut lines = vec![String::new()];
        for c in s.chars() {
            let line = lines.last_mut().expect("必ず1行はある");
            line.push(c);
            if self.text_width(line, size) <= width {
                continue;
            }
            line.pop();
            // 行頭に句読点を置かないよう、1文字道連れにして送る
            let mut next = String::new();
            if "、。」)ー".contains(c) {
                next.extend(line.pop());
            }
            // 英単語や「1.5」のような数の途中では切らない
            let in_word = |c: char| c.is_ascii_alphanumeric() || c == '.';
            if in_word(c) {
                let tail = line.chars().rev().take_while(|&c| in_word(c)).count();
                if tail > 0 && tail < line.chars().count() {
                    next = line.split_off(line.len() - tail);
                }
            }
            next.push(c);
            lines.push(next);
        }
        lines
    }

    pub fn fill(&self, r: Rect, c: Color) {
        draw_rectangle(r.x, r.y, r.w, r.h, c);
    }
    pub fn frame(&self, r: Rect, thick: f32, c: Color) {
        draw_rectangle_lines(r.x, r.y, r.w, r.h, thick * 2.0, c);
    }
    pub fn shade(&self, a: f32) {
        self.fill(self.view, Color::new(0.02, 0.03, 0.06, a));
    }
}

/// スプライト内での円の半径。縁をぼかす余白を残す
const SHAPE_R: f32 = 60.0;

fn make_sprites() -> Texture2D {
    let mut img = Image::gen_image_color((CELL * 3) as u16, CELL as u16, Color::new(1.0, 1.0, 1.0, 0.0));
    for y in 0..CELL {
        for x in 0..CELL {
            let c = CELL as f32 / 2.0;
            let d = vec2(x as f32 + 0.5 - c, y as f32 + 0.5 - c).length();
            let edge = |r: f32| (r - d + 1.0).clamp(0.0, 2.0) / 2.0;
            let disc = edge(SHAPE_R);
            let ring = disc - edge(SHAPE_R - 9.0);
            let glow = (1.0 - d / c).max(0.0).powi(2);
            for (i, a) in [disc, ring, glow].into_iter().enumerate() {
                img.set_pixel((x + i * CELL) as u32, y as u32, Color::new(1.0, 1.0, 1.0, a));
            }
        }
    }
    let t = Texture2D::from_image(&img);
    t.set_filter(FilterMode::Linear);
    t
}

#[cfg(test)]
mod tests {
    /// フォントは使う文字だけに絞ってあるので、文言を変えたときの漏れを見つける。
    #[test]
    fn bundled_fonts_cover_all_text() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let font = |b: &[u8]| fontdue::Font::from_bytes(b, Default::default()).unwrap();
        let body = font(include_bytes!("../assets/body.ttf"));
        let mut missing = std::collections::BTreeSet::new();
        for dir in [src.join("src"), src.join("../core/src")] {
            for f in std::fs::read_dir(dir).unwrap() {
                let text = std::fs::read_to_string(f.unwrap().path()).unwrap();
                let shown = text.lines().filter(|l| !l.trim_start().starts_with("//"));
                missing.extend(shown.flat_map(str::chars).filter(|&c| c >= ' ' && body.lookup_glyph_index(c) == 0));
            }
        }
        assert!(missing.is_empty(), "tools/subset_fonts.py を実行してください。足りない文字: {missing:?}");
        let display = font(include_bytes!("../assets/display.ttf"));
        assert!((' '..='~').all(|c| display.lookup_glyph_index(c) != 0));
    }
}
