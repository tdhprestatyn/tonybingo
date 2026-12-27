mod art;
mod card;
mod config;
mod drum;
mod game;
mod gpio;
mod layout;
mod sound;
mod state;
mod ui;

use macroquad::prelude::*;

fn window_conf() -> Conf {
    let cfg = config::Config::load();
    Conf {
        window_title: "Tony Bingo".to_owned(),
        fullscreen: cfg.display.fullscreen,
        window_width: cfg.display.window_width,
        window_height: cfg.display.window_height,
        sample_count: cfg.display.msaa_samples,
        window_resizable: true,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let cfg = config::Config::load();
    macroquad::rand::srand((macroquad::miniquad::date::now() * 1000.0) as u64);
    if cfg.display.hide_cursor {
        show_mouse(false);
    }

    let mut font = None;
    for path in &cfg.display.font_paths {
        if let Ok(f) = load_ttf_font(path).await {
            font = Some(f);
            break;
        }
    }
    if font.is_none() {
        eprintln!("No configured font could be loaded; using built-in font");
    }

    let quit_on_escape = cfg.display.allow_escape_quit;
    let sounds = sound::Sounds::load(&cfg.sound).await;
    let mut game = game::Game::new(cfg);
    let mut painter = ui::Painter::new(font);

    loop {
        if quit_on_escape && is_key_pressed(KeyCode::Escape) {
            break;
        }
        game.update(get_frame_time().min(0.1));
        for sfx in game.sfx.drain(..) {
            sounds.play(sfx);
        }
        painter.draw(&game);
        next_frame().await;
    }
}
