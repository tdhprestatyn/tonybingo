use macroquad::prelude::Vec2;

// Everything is drawn on a 1280x720 virtual screen, scaled to fit the display.
pub const W: f32 = 1280.0;
pub const H: f32 = 720.0;

pub const DRUM_CENTER: Vec2 = Vec2::new(640.0, 215.0);
pub const DRUM_RADIUS: f32 = 205.0;
pub const DRUM_EXIT: Vec2 = Vec2::new(640.0, DRUM_CENTER.y + DRUM_RADIUS - 20.0);

pub const TIMER_POS: Vec2 = Vec2::new(170.0, 596.0);

pub const RAIL_Y: f32 = 470.0;
pub const PRESENTER: Vec2 = Vec2::new(640.0, RAIL_Y);
pub const PRESENTER_R: f32 = 34.0;
pub const TRAY_R: f32 = 22.0;
pub const TRAY_SLOTS: usize = 4;

pub const CARD_X: f32 = 352.0;
pub const CARD_Y: f32 = 544.0;
pub const CELL_W: f32 = 64.0;
pub const CELL_H: f32 = 54.0;

pub fn accepted_slot(i: usize) -> Vec2 {
    Vec2::new(724.0 + 54.0 * i as f32, RAIL_Y)
}

pub fn rejected_slot(i: usize) -> Vec2 {
    Vec2::new(556.0 - 54.0 * i as f32, RAIL_Y)
}

pub fn star_slot(i: usize, count: u32) -> Vec2 {
    let spacing = 62.0;
    let x0 = 1060.0 - spacing * (count as f32 - 1.0) / 2.0;
    Vec2::new(x0 + spacing * i as f32, 240.0)
}
