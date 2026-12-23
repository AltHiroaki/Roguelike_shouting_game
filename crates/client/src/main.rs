#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod arena_view;
mod battle;
mod controls;
mod fx;
mod gfx;
mod platform;
mod screens;
mod ui;

use macroquad::prelude::*;

fn conf() -> Conf {
    Conf {
        window_title: "VECTOR ARENA".into(),
        window_width: gfx::W as i32,
        window_height: gfx::H as i32,
        high_dpi: true,
        sample_count: 4,
        ..Default::default()
    }
}

#[macroquad::main(conf)]
async fn main() {
    let mut g = gfx::Gfx::new();
    let mut pointers = ui::Pointers::new();
    let mut app = screens::App::new();
    let mut show_fps = false;
    let mut cursor = true;
    loop {
        g.begin_frame();
        pointers.update(&g);
        app.frame(&g, &pointers);

        // 対戦中は専用の照準を描くので、普通のカーソルを隠す
        if cursor != app.wants_cursor() {
            cursor = !cursor;
            show_mouse(cursor);
        }
        if is_key_pressed(KeyCode::F3) {
            show_fps = !show_fps;
        }
        if show_fps {
            let s = format!("{} fps  {:.1} ms", get_fps(), get_frame_time() * 1000.0);
            g.title(&s, vec2(g.view.x + 12.0, gfx::H - 12.0), 18.0, gfx::palette::GREEN, gfx::Align::Left);
        }
        next_frame().await;
    }
}
