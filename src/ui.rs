use crate::art;
use crate::drum::BallKind;
use crate::game::{Dest, EffectKind, Game, Phase, Step, EFFECT_SECS, GOLD};
use crate::layout::*;
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};

const OUTLINE_DARK: Color = Color::new(0.04, 0.03, 0.12, 1.0);
const GOLD_DARK: Color = Color::new(0.55, 0.38, 0.05, 1.0);
const BG_DARK: Color = Color::new(0.01, 0.16, 0.05, 1.0);
const BG_MID: Color = Color::new(0.03, 0.27, 0.09, 1.0);
const DRUM_A: Color = Color::new(0.05, 0.42, 0.14, 1.0);
const DRUM_B: Color = Color::new(0.03, 0.33, 0.11, 1.0);
const PANEL: Color = Color::new(0.10, 0.10, 0.12, 1.0);
const LCD: Color = Color::new(0.02, 0.03, 0.04, 1.0);
const CELL: Color = Color::new(0.82, 0.94, 0.98, 1.0);
const CELL_EMPTY: Color = Color::new(0.60, 0.79, 0.89, 1.0);
const INK: Color = Color::new(0.05, 0.10, 0.25, 1.0);
const DAUB: Color = Color::new(0.85, 0.08, 0.10, 1.0);
const BTN_RED: Color = Color::new(0.9, 0.1, 0.1, 1.0);
const BTN_GREEN: Color = Color::new(0.1, 0.8, 0.2, 1.0);
const LCD_GREEN: Color = Color::new(0.4, 1.0, 0.5, 1.0);
const PENALTY_RED: Color = Color::new(1.0, 0.25, 0.2, 1.0);

// Fraction of EFFECT_SECS at which a flying effect reaches its target.
const TIME_ARRIVE: f32 = 0.7;
const STAR_ARRIVE: f32 = 0.6;

fn ease(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn bezier(a: Vec2, c: Vec2, b: Vec2, t: f32) -> Vec2 {
    let u = 1.0 - t;
    a * u * u + c * 2.0 * u * t + b * t * t
}

const RASTERS: [u16; 13] = [12, 16, 20, 24, 32, 40, 48, 64, 80, 96, 128, 160, 200];

pub fn money(sym: &str, pence: i64) -> String {
    let sign = if pence < 0 { "-" } else { "" };
    let p = pence.abs();
    format!("{sign}{sym}{}.{:02}", p / 100, p % 100)
}

fn circle(c: Vec2, r: f32, color: Color) {
    let sides = (r * 1.2).clamp(14.0, 96.0) as u8;
    draw_poly(c.x, c.y, sides, r, 0.0, color);
}

fn rrect(x: f32, y: f32, w: f32, h: f32, rad: f32, color: Color) {
    draw_rectangle(x + rad, y, w - 2.0 * rad, h, color);
    draw_rectangle(x, y + rad, w, h - 2.0 * rad, color);
    for (cx, cy) in [(x + rad, y + rad), (x + w - rad, y + rad), (x + rad, y + h - rad), (x + w - rad, y + h - rad)] {
        circle(vec2(cx, cy), rad, color);
    }
}

fn star(c: Vec2, r: f32, rot: f32, color: Color) {
    let pts: Vec<Vec2> = (0..10)
        .map(|i| {
            let a = rot - PI / 2.0 + i as f32 * PI / 5.0;
            let rr = if i % 2 == 0 { r } else { r * 0.45 };
            c + Vec2::from_angle(a) * rr
        })
        .collect();
    for i in 0..10 {
        draw_triangle(c, pts[i], pts[(i + 1) % 10], color);
    }
}

fn dim(c: Color, k: f32) -> Color {
    Color::new(c.r * k, c.g * k, c.b * k, c.a)
}

fn with_alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

pub struct Painter {
    font: Option<Font>,
    scale: f32,
    ball_tex: Texture2D,
    chrome: Option<Material>,
}

impl Painter {
    pub fn new(font: Option<Font>) -> Self {
        Painter { font, scale: 1.0, ball_tex: art::ball_texture(), chrome: art::chrome_material() }
    }

    /// Letterbox the virtual screen onto the real one.
    fn begin(&mut self) {
        let (sw, sh) = (screen_width(), screen_height());
        self.scale = (sw / W).min(sh / H);
        let (vw, vh) = (W * self.scale, H * self.scale);
        clear_background(BLACK);
        set_camera(&Camera2D {
            target: vec2(W / 2.0, H / 2.0),
            zoom: vec2(2.0 / W, 2.0 / H),
            viewport: Some((((sw - vw) / 2.0) as i32, ((sh - vh) / 2.0) as i32, vw as i32, vh as i32)),
            ..Default::default()
        });
    }

    // Rasterise glyphs near the final on-screen pixel size so text stays crisp when scaled.
    fn params(&self, size: f32, color: Color, rotation: f32) -> TextParams<'_> {
        let px = size * self.scale;
        let raster = RASTERS.iter().copied().find(|&r| r as f32 >= px).unwrap_or(200);
        TextParams {
            font: self.font.as_ref(),
            font_size: raster,
            font_scale: size / raster as f32,
            font_scale_aspect: 1.0,
            rotation,
            color,
        }
    }

    fn measure(&self, s: &str, size: f32) -> TextDimensions {
        let p = self.params(size, WHITE, 0.0);
        measure_text(s, p.font, p.font_size, p.font_scale)
    }

    fn text(&self, s: &str, x: f32, y: f32, size: f32, color: Color) {
        draw_text_ex(s, x, y, self.params(size, color, 0.0));
    }

    fn text_r(&self, s: &str, right: f32, y: f32, size: f32, color: Color) {
        let d = self.measure(s, size);
        self.text(s, right - d.width, y, size, color);
    }

    /// Text centred on (cx, cy).
    fn text_c(&self, s: &str, cx: f32, cy: f32, size: f32, color: Color) {
        self.text_rot(s, vec2(cx, cy), size, color, 0.0);
    }

    fn text_rot(&self, s: &str, c: Vec2, size: f32, color: Color, angle: f32) {
        let d = self.measure(s, size);
        let off = Vec2::from_angle(angle).rotate(vec2(-d.width / 2.0, -d.height / 2.0 + d.offset_y));
        draw_text_ex(s, c.x + off.x, c.y + off.y, self.params(size, color, angle));
    }

    fn text_c_shadow(&self, s: &str, cx: f32, cy: f32, size: f32, color: Color) {
        let o = size * 0.06;
        self.text_c(s, cx + o, cy + o, size, with_alpha(BLACK, color.a * 0.8));
        self.text_c(s, cx, cy, size, color);
    }

    fn panel(&self, x: f32, y: f32, w: f32, h: f32) {
        rrect(x - 4.0, y - 4.0, w + 8.0, h + 8.0, 14.0, GOLD_DARK);
        rrect(x - 2.0, y - 2.0, w + 4.0, h + 4.0, 12.0, GOLD);
        rrect(x, y, w, h, 10.0, PANEL);
    }

    pub fn ball(&self, c: Vec2, r: f32, kind: BallKind, angle: f32) {
        let tint = match kind {
            BallKind::Number(_) => Color::new(1.0, 0.99, 0.96, 1.0),
            BallKind::Star => Color::new(1.0, 0.78, 0.2, 1.0),
            BallKind::Skull => Color::new(0.38, 0.38, 0.44, 1.0),
            BallKind::Mystery => Color::new(0.25, 0.5, 1.0, 1.0),
            BallKind::InstantLine => Color::new(0.2, 0.9, 0.3, 1.0),
        };
        art::draw_ball_body(&self.ball_tex, c + vec2(0.12, 0.18) * r, r, with_alpha(BLACK, 0.3));
        art::draw_ball_body(&self.ball_tex, c, r, tint);
        // Symbols sit slightly towards the light so they read as printed on a curved surface.
        let sc = c + vec2(-0.04, -0.04) * r;
        match kind {
            BallKind::Number(n) => {
                let size = if n < 10 { r * 1.1 } else { r * 0.95 };
                self.text_rot(&n.to_string(), sc, size, Color::new(0.08, 0.08, 0.1, 1.0), angle);
            }
            BallKind::Star => star(sc, r * 0.62, angle, Color::new(0.45, 0.12, 0.02, 1.0)),
            BallKind::Skull => self.skull(sc, r * 0.68, angle),
            BallKind::Mystery => self.text_rot("?", sc, r * 1.25, WHITE, angle),
            BallKind::InstantLine => self.text_rot("WIN", sc, r * 0.6, WHITE, angle),
        }
        art::draw_ball_gloss(&self.ball_tex, c, r);
    }

    fn skull(&self, c: Vec2, s: f32, angle: f32) {
        let rot = Vec2::from_angle(angle);
        let p = |x: f32, y: f32| c + rot.rotate(vec2(x, y) * s);
        circle(p(0.0, -0.12), 0.62 * s, WHITE);
        circle(p(0.0, 0.42), 0.32 * s, WHITE);
        circle(p(-0.25, -0.1), 0.17 * s, BLACK);
        circle(p(0.25, -0.1), 0.17 * s, BLACK);
        draw_triangle(p(0.0, 0.14), p(-0.08, 0.3), p(0.08, 0.3), BLACK);
    }

    pub fn draw(&mut self, g: &Game) {
        self.begin();
        self.background(g);
        let br = g.drum.ball_radius();
        for b in &g.drum.balls {
            self.ball(b.pos, br, b.kind, b.angle);
        }
        draw_poly_lines(DRUM_CENTER.x, DRUM_CENTER.y, 96, DRUM_RADIUS, 0.0, 3.0, with_alpha(WHITE, 0.25));
        self.side_panels(g);
        self.rail(g);
        self.time_panel(g);
        self.card(g);
        self.prizes(g);
        if let Some(f) = &g.flight {
            self.ball(f.pos(), f.radius(), f.kind, f.angle());
        }
        self.effects(g);
        self.overlays(g);
        if g.cfg.display.show_fps {
            self.text(&format!("{} fps", get_fps()), 6.0, 16.0, 14.0, WHITE);
        }
    }

    fn background(&self, g: &Game) {
        draw_rectangle(0.0, 0.0, W, H, BG_DARK);
        let c = DRUM_CENTER;
        for i in 0..24 {
            let a0 = i as f32 * PI / 12.0 + g.clock * 0.05;
            let a1 = a0 + PI / 24.0;
            draw_triangle(c, c + Vec2::from_angle(a0) * 1000.0, c + Vec2::from_angle(a1) * 1000.0, BG_MID);
        }
        for i in 0..28 {
            let a = i as f32 * 2.0 * PI / 28.0 + g.clock * 0.1;
            let twinkle = 0.5 + 0.5 * (g.clock * 3.0 + i as f32).sin();
            star(c + Vec2::from_angle(a) * (DRUM_RADIUS + 26.0), 7.0, 0.0, with_alpha(WHITE, 0.3 + 0.7 * twinkle));
        }
        circle(c, DRUM_RADIUS + 12.0, GOLD_DARK);
        circle(c, DRUM_RADIUS + 8.0, GOLD);
        circle(c, DRUM_RADIUS + 3.0, GOLD_DARK);
        for (i, r) in [DRUM_RADIUS, 170.0, 135.0, 100.0, 65.0].iter().enumerate() {
            circle(c, *r, if i % 2 == 0 { DRUM_A } else { DRUM_B });
        }
        self.chrome_arc_text("TONY BINGO", c, 152.0, -160.0, -20.0, 48.0, g.clock);
        self.arc_text("£££££", c, 112.0, -135.0, -45.0, 28.0, Color::new(0.85, 0.85, 0.9, 1.0));
        // Exit hole the balls drop through
        let hole = vec2(c.x, c.y + DRUM_RADIUS - 20.0);
        circle(hole, 24.0, GOLD_DARK);
        circle(hole, 20.0, BLACK);
    }

    fn arc_text(&self, s: &str, c: Vec2, r: f32, from_deg: f32, to_deg: f32, size: f32, color: Color) {
        let chars: Vec<char> = s.chars().collect();
        let n = chars.len().max(2) - 1;
        for (i, ch) in chars.iter().enumerate() {
            if *ch == ' ' {
                continue;
            }
            let a = (from_deg + (to_deg - from_deg) * i as f32 / n as f32).to_radians();
            let p = c + Vec2::from_angle(a) * r;
            let s = ch.to_string();
            self.text_rot(&s, p + vec2(2.0, 2.0), size, with_alpha(BLACK, 0.6), a + PI / 2.0);
            self.text_rot(&s, p, size, color, a + PI / 2.0);
        }
    }

    /// Drop shadow, dark outer outline, gold rim, then chrome-gradient fill.
    /// `span`/`linear` select the gradient direction in the chrome shader.
    fn chrome<F: Fn(Vec2, Color)>(&self, draw: F, outline: f32, center: Vec2, span: Vec2, linear: bool) {
        draw(vec2(0.7, 1.0) * outline * 1.3, with_alpha(BLACK, 0.55));
        for k in 0..16 {
            draw(Vec2::from_angle(k as f32 * TAU / 16.0) * outline, OUTLINE_DARK);
        }
        for k in 0..12 {
            draw(Vec2::from_angle(k as f32 * TAU / 12.0) * outline * 0.45, GOLD);
        }
        match &self.chrome {
            Some(m) => {
                m.set_uniform("Center", [center.x, center.y]);
                m.set_uniform("Span", [span.x, span.y]);
                m.set_uniform("Linear", if linear { 1.0f32 } else { 0.0 });
                gl_use_material(m);
                draw(Vec2::ZERO, WHITE);
                gl_use_default_material();
            }
            None => draw(Vec2::ZERO, Color::new(0.85, 0.88, 0.95, 1.0)),
        }
    }

    fn sparkle(&self, p: Vec2, size: f32, alpha: f32) {
        let col = with_alpha(WHITE, alpha);
        draw_line(p.x - size, p.y, p.x + size, p.y, 2.0, col);
        draw_line(p.x, p.y - size, p.x, p.y + size, 2.0, col);
        draw_line(p.x - size * 0.4, p.y - size * 0.4, p.x + size * 0.4, p.y + size * 0.4, 1.5, col);
        draw_line(p.x - size * 0.4, p.y + size * 0.4, p.x + size * 0.4, p.y - size * 0.4, 1.5, col);
        circle(p, size * 0.18, col);
    }

    fn chrome_arc_text(&self, s: &str, c: Vec2, r: f32, from_deg: f32, to_deg: f32, size: f32, clock: f32) {
        let chars: Vec<char> = s.chars().collect();
        let n = chars.len().max(2) - 1;
        let letters: Vec<(String, Vec2, f32)> = chars
            .iter()
            .enumerate()
            .filter(|(_, ch)| **ch != ' ')
            .map(|(i, ch)| {
                let a = (from_deg + (to_deg - from_deg) * i as f32 / n as f32).to_radians();
                (ch.to_string(), c + Vec2::from_angle(a) * r, a + PI / 2.0)
            })
            .collect();
        let cap = self.measure("T", size).height * 0.5;
        self.chrome(
            |off, color| {
                for (s, p, rot) in &letters {
                    self.text_rot(s, *p + off, size, color, *rot);
                }
            },
            size * 0.1,
            c,
            vec2(r + cap, r - cap),
            false,
        );
        // A glint that sweeps across the letters every few seconds.
        let sweep = (clock * 0.6).fract() * 2.5;
        if sweep < 1.0 {
            let a = (from_deg + (to_deg - from_deg) * sweep).to_radians();
            let alpha = (sweep * PI).sin();
            self.sparkle(c + Vec2::from_angle(a) * (r + cap * 0.6), size * 0.3, alpha);
        }
    }

    fn chrome_text_c(&self, s: &str, cx: f32, cy: f32, size: f32) {
        let d = self.measure(s, size);
        let top = cy - d.height / 2.0;
        self.chrome(
            |off, color| self.text_c(s, cx + off.x, cy + off.y, size, color),
            size * 0.08,
            Vec2::ZERO,
            vec2(top, top + d.height),
            true,
        );
    }

    fn side_panels(&self, g: &Game) {
        let m = &g.cfg.money;
        let sym = &m.currency_symbol;
        let blink = 0.55 + 0.45 * (g.clock * 5.0).sin();

        self.panel(30.0, 30.0, 380.0, 150.0);
        self.text_c("CREDIT", 220.0, 62.0, 26.0, GOLD);
        self.text_c(&money(sym, g.state.credit), 220.0, 128.0, 64.0, WHITE);

        let (status, color) = match g.phase {
            _ if g.payout_fault => ("CALL ATTENDANT", with_alpha(PENALTY_RED, blink)),
            _ if g.payout_in_flight > 0 => ("PAYING OUT...", with_alpha(GOLD, blink)),
            Phase::Playing => ("GOOD LUCK!", WHITE),
            _ if g.state.credit >= m.game_cost => ("PRESS ACCEPT TO PLAY", with_alpha(LCD_GREEN, blink)),
            _ => ("INSERT COIN", with_alpha(GOLD, blink)),
        };
        self.text_c_shadow(status, 220.0, 222.0, 30.0, color);
        self.text_c(&format!("{} PER GAME", money(sym, m.game_cost)), 220.0, 258.0, 20.0, LIGHTGRAY);

        let help = [
            "Accept balls on your card",
            "Reject the rest",
            "Every ball drawn lowers the prizes",
            "Stars build to a Jackpot Game",
            "Skulls cost time",
            "Blue balls give bonus time",
            "Green WIN ball gives a free line",
            "Wrong decisions cost time",
        ];
        for (i, line) in help.iter().enumerate() {
            self.text_c(line, 220.0, 290.0 + i as f32 * 18.0, 15.0, with_alpha(WHITE, 0.85));
        }

        self.panel(870.0, 30.0, 380.0, 150.0);
        self.text_c("JACKPOT GAME", 1060.0, 62.0, 26.0, GOLD);
        self.text_c(&money(sym, g.cfg.game.jackpot), 1060.0, 128.0, 60.0, WHITE);

        let need = g.cfg.game.stars_for_jackpot;
        for i in 0..need {
            let p = star_slot(i as usize, need);
            let arriving = g.effects.iter().any(|e| {
                matches!(e.kind, EffectKind::Star(s) if s == i as usize) && e.age / EFFECT_SECS < STAR_ARRIVE
            });
            circle(p, 27.0, GOLD_DARK);
            circle(p, 24.0, PANEL);
            if (i < g.stars || g.jackpot_mode) && !arriving {
                star(p, 21.0, 0.0, GOLD);
            } else {
                star(p, 21.0, 0.0, with_alpha(WHITE, 0.08));
            }
        }
        if g.jackpot_mode {
            self.text_c_shadow("WIN WITH FULL HOUSE", 1060.0, 300.0, 26.0, with_alpha(GOLD, blink));
        } else {
            self.text_c(&format!("COLLECT {need} STARS"), 1060.0, 300.0, 22.0, WHITE);
        }
    }

    fn rail(&self, g: &Game) {
        let y = RAIL_Y;
        // Chute from the drum exit to the presenter
        draw_rectangle(PRESENTER.x - 16.0, DRUM_CENTER.y + DRUM_RADIUS, 32.0, 20.0, GOLD_DARK);
        rrect(136.0, y - 42.0, 1008.0, 84.0, 42.0, GOLD_DARK);
        rrect(140.0, y - 38.0, 1000.0, 76.0, 38.0, GOLD);
        rrect(146.0, y - 32.0, 988.0, 64.0, 32.0, Color::new(0.35, 0.22, 0.02, 1.0));

        for i in 0..TRAY_SLOTS {
            circle(accepted_slot(i), TRAY_R + 3.0, Color::new(0.15, 0.09, 0.0, 1.0));
            circle(rejected_slot(i), TRAY_R + 3.0, Color::new(0.15, 0.09, 0.0, 1.0));
        }
        circle(PRESENTER, PRESENTER_R + 10.0, GOLD_DARK);
        circle(PRESENTER, PRESENTER_R + 6.0, GOLD);
        circle(PRESENTER, PRESENTER_R + 2.0, Color::new(0.05, 0.05, 0.05, 1.0));

        self.text_c("REJECTED", 303.0, y - 9.0, 15.0, GOLD);
        self.text_c("BALLS", 303.0, y + 11.0, 15.0, GOLD);
        self.text_c("ACCEPTED", 977.0, y - 9.0, 15.0, GOLD);
        self.text_c("BALLS", 977.0, y + 11.0, 15.0, GOLD);

        let waiting = g.phase == Phase::Playing && g.step == Step::Waiting;
        let can_start = g.phase != Phase::Playing && g.state.credit >= g.cfg.money.game_cost;
        let pulse = 0.75 + 0.25 * (g.clock * 6.0).sin();
        let reject_lit = if waiting { pulse } else { 0.35 };
        let accept_lit = if waiting || can_start { pulse } else { 0.35 };
        let accept_label = if can_start { "START" } else { "ACCEPT" };
        self.button(vec2(200.0, y), "REJECT", dim(BTN_RED, reject_lit));
        self.button(vec2(1080.0, y), accept_label, dim(BTN_GREEN, accept_lit));

        let (acc_shift, rej_shift) = match &g.flight {
            Some(f) if f.dest == Dest::Accepted => (f.progress(), 0.0),
            Some(f) if f.dest == Dest::Rejected => (0.0, f.progress()),
            _ => (0.0, 0.0),
        };
        self.tray(&g.accepted, accepted_slot, acc_shift);
        self.tray(&g.rejected, rejected_slot, rej_shift);

        if let Some(k) = g.presented {
            let r = PRESENTER_R * (1.0 + 0.05 * (g.clock * 5.0).sin());
            self.ball(PRESENTER, r, k, 0.0);
        }
    }

    fn button(&self, c: Vec2, label: &str, color: Color) {
        circle(c, 38.0, GOLD_DARK);
        circle(c, 34.0, color);
        circle(c + vec2(-8.0, -10.0), 14.0, with_alpha(WHITE, 0.15));
        self.text_c(label, c.x, c.y, 14.0, WHITE);
    }

    fn tray(&self, balls: &[BallKind], slot: fn(usize) -> Vec2, shift: f32) {
        for (i, k) in balls.iter().enumerate() {
            let p = slot(i).lerp(slot(i + 1), shift);
            let r = if i == TRAY_SLOTS - 1 { TRAY_R * (1.0 - shift) } else { TRAY_R };
            if r > 0.5 {
                self.ball(p, r, *k, 0.0);
            }
        }
    }

    fn time_panel(&self, g: &Game) {
        self.panel(20.0, 518.0, 300.0, 192.0);
        self.text_c("TIME", 170.0, 538.0, 22.0, GOLD);
        // Strength and sign of the most recent time change reaching the clock.
        let impact = g
            .effects
            .iter()
            .filter_map(|e| match e.kind {
                EffectKind::Time(d) => {
                    let t = e.age / EFFECT_SECS;
                    (t > TIME_ARRIVE).then(|| (1.0 - (t - TIME_ARRIVE) / (1.0 - TIME_ARRIVE), d))
                }
                _ => None,
            })
            .last();
        draw_rectangle(45.0, 555.0, 250.0, 82.0, LCD);
        let mut pos = TIMER_POS;
        let mut size = 64.0;
        if let Some((k, d)) = impact {
            let flash = if d < 0.0 { PENALTY_RED } else { LCD_GREEN };
            draw_rectangle(45.0, 555.0, 250.0, 82.0, with_alpha(flash, 0.45 * k));
            if d < 0.0 {
                pos.x += (g.clock * 70.0).sin() * 6.0 * k;
            } else {
                size *= 1.0 + 0.18 * k;
            }
        }
        let secs = g.time_left.ceil().max(0.0) as i32;
        let low = g.phase == Phase::Playing && g.time_left < 10.0;
        let color = if low { with_alpha(RED, 0.6 + 0.4 * (g.clock * 8.0).sin()) } else { LCD_GREEN };
        self.text_c(&format!("{}:{:02}", secs / 60, secs % 60), pos.x, pos.y, size, color);
        self.text_c(&format!("BALLS DRAWN  {}", g.draws), 170.0, 662.0, 20.0, WHITE);
        self.text_c(
            &format!("GAMES PLAYED  {}", g.state.games_played),
            170.0,
            690.0,
            15.0,
            with_alpha(WHITE, 0.5),
        );
    }

    fn card(&self, g: &Game) {
        self.panel(340.0, 518.0, 600.0, 192.0);
        self.text_c("BINGO CARD", 640.0, 531.0, 18.0, GOLD);
        for r in 0..3 {
            for c in 0..9 {
                let x = CARD_X + c as f32 * CELL_W;
                let y = CARD_Y + r as f32 * CELL_H;
                let centre = vec2(x + CELL_W / 2.0, y + CELL_H / 2.0);
                let Some(n) = g.card.cells[r][c] else {
                    draw_rectangle(x + 2.0, y + 2.0, CELL_W - 4.0, CELL_H - 4.0, CELL_EMPTY);
                    continue;
                };
                draw_rectangle(x + 2.0, y + 2.0, CELL_W - 4.0, CELL_H - 4.0, CELL);
                if g.card.marked[r][c] {
                    let t = (g.daub_age[r][c] / 0.25).min(1.0);
                    let grow = 1.0 + 0.8 * (1.0 - t) * (1.0 - t);
                    circle(centre, 22.0 * grow, with_alpha(DAUB, 0.9 * t));
                    self.text_c(&n.to_string(), centre.x, centre.y, 30.0, if t > 0.5 { WHITE } else { INK });
                } else {
                    self.text_c(&n.to_string(), centre.x, centre.y, 30.0, INK);
                }
            }
            if g.card.row_complete(r) {
                let glow = 0.6 + 0.4 * (g.clock * 6.0).sin();
                draw_rectangle_lines(
                    CARD_X,
                    CARD_Y + r as f32 * CELL_H,
                    9.0 * CELL_W,
                    CELL_H,
                    4.0,
                    with_alpha(GOLD, glow),
                );
            }
        }
    }

    fn prizes(&self, g: &Game) {
        self.panel(955.0, 518.0, 305.0, 192.0);
        let sym = &g.cfg.money.currency_symbol;
        let labels = ["1 LINE", "2 LINES", if g.jackpot_mode { "JACKPOT" } else { "FULL HOUSE" }];
        for (k, label) in labels.iter().enumerate() {
            let y = 530.0 + k as f32 * 60.0;
            let won = g.locked[k].is_some();
            draw_rectangle(967.0, y, 281.0, 52.0, if won { Color::new(0.05, 0.35, 0.1, 1.0) } else { LCD });
            self.text(label, 978.0, y + 32.0, 17.0, GOLD);
            self.text_r(&money(sym, g.display_prize(k)), 1238.0, y + 37.0, 30.0, WHITE);
        }
    }

    fn effects(&self, g: &Game) {
        let need = g.cfg.game.stars_for_jackpot;
        for e in &g.effects {
            let t = e.age / EFFECT_SECS;
            match e.kind {
                EffectKind::Time(d) => {
                    let color = if d < 0.0 { PENALTY_RED } else { LCD_GREEN };
                    if t < 0.35 {
                        let k = t / 0.35;
                        draw_poly_lines(PRESENTER.x, PRESENTER.y, 48, PRESENTER_R + 70.0 * k, 0.0, 6.0 * (1.0 - k) + 1.0, with_alpha(color, 1.0 - k));
                    }
                    let text = format!("{}{}s", if d < 0.0 { "-" } else { "+" }, d.abs().round() as i32);
                    let start = PRESENTER - vec2(0.0, 75.0);
                    let pop = (t / 0.2).min(1.0);
                    let fly = ease(((t - 0.3) / (TIME_ARRIVE - 0.3)).clamp(0.0, 1.0));
                    let pos = bezier(start, vec2(380.0, 380.0), TIMER_POS, fly);
                    let size = (40.0 + 26.0 * (pop * PI).sin()) * (1.0 - 0.35 * fly);
                    let alpha = if t > TIME_ARRIVE { 1.0 - (t - TIME_ARRIVE) / (1.0 - TIME_ARRIVE) } else { 1.0 };
                    self.text_c_shadow(&text, pos.x, pos.y, size, with_alpha(color, alpha));
                }
                EffectKind::Star(slot) => {
                    let to = star_slot(slot, need);
                    let f = ease((t / STAR_ARRIVE).min(1.0));
                    if t < STAR_ARRIVE {
                        let pos = bezier(PRESENTER, (PRESENTER + to) * 0.5 - vec2(0.0, 180.0), to, f);
                        let r = 21.0 + 16.0 * (f * PI).sin();
                        star(pos, r + 3.0, f * TAU * 1.5, GOLD_DARK);
                        star(pos, r, f * TAU * 1.5, GOLD);
                    } else {
                        let k = (t - STAR_ARRIVE) / (1.0 - STAR_ARRIVE);
                        draw_poly_lines(to.x, to.y, 40, 27.0 + 40.0 * k, 0.0, 5.0 * (1.0 - k) + 1.0, with_alpha(GOLD, 1.0 - k));
                        self.sparkle(to + vec2(14.0, -14.0), 16.0 * (1.0 - k) + 4.0, 1.0 - k);
                    }
                }
            }
        }
    }

    fn overlays(&self, g: &Game) {
        let blink = 0.55 + 0.45 * (g.clock * 5.0).sin();
        let c = DRUM_CENTER;
        match g.phase {
            Phase::Attract => {
                draw_poly(c.x, c.y, 96, DRUM_RADIUS, 0.0, with_alpha(BLACK, 0.45));
                self.chrome_text_c("TONY BINGO", c.x, c.y + 10.0, 68.0);
                let msg = if g.state.credit >= g.cfg.money.game_cost { "PRESS ACCEPT TO PLAY" } else { "INSERT COIN" };
                self.text_c_shadow(msg, c.x, c.y + 85.0, 32.0, with_alpha(WHITE, blink));
            }
            Phase::GameOver => {
                draw_poly(c.x, c.y, 96, DRUM_RADIUS, 0.0, with_alpha(BLACK, 0.55));
                self.text_c_shadow("GAME OVER", c.x, c.y - 60.0, 60.0, WHITE);
                if g.last_win > 0 {
                    self.text_c_shadow("YOU WIN", c.x, c.y + 5.0, 36.0, GOLD);
                    self.text_c_shadow(&money(&g.cfg.money.currency_symbol, g.last_win), c.x, c.y + 65.0, 64.0, with_alpha(GOLD, blink));
                } else {
                    self.text_c_shadow("BETTER LUCK NEXT TIME", c.x, c.y + 20.0, 30.0, WHITE);
                }
            }
            Phase::Playing => {}
        }

        if let Some(b) = &g.banner {
            let pop = 1.0 + 0.35 * (1.0 - (b.age / 0.2).min(1.0));
            let alpha = ((b.life - b.age) / 0.3).min(1.0);
            let size = 44.0 * pop;
            let d = self.measure(&b.text, size);
            let centre = vec2(c.x, c.y + 120.0);
            draw_rectangle(
                centre.x - d.width / 2.0 - 20.0,
                centre.y - d.height / 2.0 - 12.0,
                d.width + 40.0,
                d.height + 24.0,
                with_alpha(BLACK, 0.6 * alpha),
            );
            self.text_c_shadow(&b.text, centre.x, centre.y, size, with_alpha(b.color, alpha));
        }
    }
}
