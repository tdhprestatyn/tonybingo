use crate::card::Card;
use crate::config::{parse_keys, Config, PrizeCfg};
use crate::drum::{BallKind, Drum};
use crate::gpio::{Button, GpioInput, PayoutEvent, PayoutOutput};
use crate::sound::Sfx;
use crate::layout::*;
use crate::state::MachineState;
use macroquad::prelude::*;
use macroquad::rand::gen_range;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Dest {
    Presenter,
    Accepted,
    Rejected,
    Drum,
}

/// A ball travelling along a quadratic bezier between two points.
pub struct Flight {
    pub kind: BallKind,
    pub dest: Dest,
    from: Vec2,
    ctrl: Vec2,
    to: Vec2,
    r0: f32,
    r1: f32,
    angle0: f32,
    t: f32,
    dur: f32,
}

impl Flight {
    pub fn progress(&self) -> f32 {
        let t = (self.t / self.dur).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    pub fn pos(&self) -> Vec2 {
        let e = self.progress();
        let u = 1.0 - e;
        self.from * u * u + self.ctrl * 2.0 * u * e + self.to * e * e
    }

    pub fn radius(&self) -> f32 {
        self.r0 + (self.r1 - self.r0) * self.progress()
    }

    pub fn angle(&self) -> f32 {
        self.angle0 * (1.0 - self.progress())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Attract,
    Playing,
    GameOver,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Step {
    Delay(f32),
    Moving,
    Waiting,
}

pub struct Banner {
    pub text: String,
    pub color: Color,
    pub age: f32,
    pub life: f32,
}

pub const EFFECT_SECS: f32 = 0.9;

#[derive(Clone, Copy)]
pub enum EffectKind {
    /// Seconds added (positive) or taken (negative), flies from presenter to the timer.
    Time(f32),
    /// Star flies from presenter into this jackpot meter slot.
    Star(usize),
}

pub struct Effect {
    pub kind: EffectKind,
    pub age: f32,
}

struct Keys {
    accept: Vec<KeyCode>,
    reject: Vec<KeyCode>,
    coin: Vec<KeyCode>,
}

pub struct Game {
    pub cfg: Config,
    pub state: MachineState,
    pub drum: Drum,
    pub card: Card,
    pub phase: Phase,
    pub step: Step,
    pub presented: Option<BallKind>,
    pub flight: Option<Flight>,
    pub accepted: Vec<BallKind>,
    pub rejected: Vec<BallKind>,
    pub time_left: f32,
    pub draws: u32,
    pub stars: u32,
    pub jackpot_mode: bool,
    /// Lines awarded by instant-win balls rather than completed on the card.
    pub instant_lines: usize,
    /// Prize value fixed at the moment 1/2/3 lines were completed.
    pub locked: [Option<i64>; 3],
    pub daub_age: [[f32; 9]; 3],
    pub banner: Option<Banner>,
    pub effects: Vec<Effect>,
    /// Sounds requested this frame; played and cleared by the main loop.
    pub sfx: Vec<Sfx>,
    pub last_win: i64,
    pub over_timer: f32,
    pub clock: f32,
    keys: Keys,
    gpio: Option<GpioInput>,
    payout: Option<PayoutOutput>,
    /// Coins sent to the hopper thread but not yet confirmed as paid.
    pub payout_in_flight: i64,
    /// Hopper didn't confirm a coin; retried on the next win or restart.
    pub payout_fault: bool,
}

impl Game {
    pub fn new(cfg: Config) -> Self {
        let state = MachineState::load(&cfg.money.state_file, cfg.money.float);
        let keys = Keys {
            accept: parse_keys(&cfg.controls.accept),
            reject: parse_keys(&cfg.controls.reject),
            coin: parse_keys(&cfg.controls.coin),
        };
        let drum = Drum::new(DRUM_CENTER, DRUM_RADIUS, cfg.drum.clone());
        let time_left = cfg.game.game_time_secs;
        let gpio = GpioInput::start(&cfg.gpio);
        let payout = PayoutOutput::start(&cfg.payout);
        let mut g = Game {
            cfg,
            state,
            drum,
            card: Card::random(),
            phase: Phase::Attract,
            step: Step::Waiting,
            presented: None,
            flight: None,
            accepted: Vec::new(),
            rejected: Vec::new(),
            time_left,
            draws: 0,
            stars: 0,
            jackpot_mode: false,
            instant_lines: 0,
            locked: [None; 3],
            daub_age: [[1.0; 9]; 3],
            banner: None,
            effects: Vec::new(),
            sfx: Vec::new(),
            last_win: 0,
            over_timer: 0.0,
            clock: 0.0,
            gpio,
            payout,
            payout_in_flight: 0,
            payout_fault: false,
            keys,
        };
        let all = g.all_balls();
        g.drum.restock(&all);
        // Resume any payout interrupted by a power cut.
        g.request_payout();
        g
    }

    fn all_balls(&self) -> Vec<BallKind> {
        let gc = &self.cfg.game;
        let mut v: Vec<BallKind> = (1..=90).map(BallKind::Number).collect();
        v.extend(std::iter::repeat_n(BallKind::Star, gc.stars_in_drum as usize));
        v.extend(std::iter::repeat_n(BallKind::Skull, gc.skulls_in_drum as usize));
        v.extend(std::iter::repeat_n(BallKind::Mystery, gc.mystery_in_drum as usize));
        v.extend(std::iter::repeat_n(BallKind::InstantLine, gc.instant_line_in_drum as usize));
        v
    }

    fn save(&self) {
        self.state.save(&self.cfg.money.state_file);
    }

    fn banner(&mut self, text: impl Into<String>, color: Color) {
        self.banner = Some(Banner { text: text.into(), color, age: 0.0, life: 1.2 });
    }

    fn effect(&mut self, kind: EffectKind) {
        self.effects.push(Effect { kind, age: 0.0 });
    }

    /// Deduct time; returns true if there wasn't enough left and the game must end.
    fn penalise(&mut self, secs: f32) -> bool {
        self.effect(EffectKind::Time(-secs));
        self.sfx.push(Sfx::Penalty);
        if self.time_left < secs {
            self.time_left = 0.0;
            true
        } else {
            self.time_left -= secs;
            false
        }
    }

    fn prize_cfg(&self, k: usize) -> &PrizeCfg {
        match k {
            0 => &self.cfg.prizes.one_line,
            1 => &self.cfg.prizes.two_lines,
            _ => &self.cfg.prizes.full_house,
        }
    }

    fn prize_at(&self, k: usize, draws: u32) -> i64 {
        let p = self.prize_cfg(k);
        let v = (p.start - p.decrement * draws as i64).max(p.minimum);
        if k == 2 && self.jackpot_mode {
            v.max(self.cfg.game.jackpot)
        } else {
            v
        }
    }

    pub fn display_prize(&self, k: usize) -> i64 {
        self.locked[k].unwrap_or_else(|| self.prize_at(k, self.draws))
    }

    pub fn update(&mut self, dt: f32) {
        self.clock += dt;
        self.handle_input();
        self.update_payout();
        self.drum.update(dt);
        if let Some(f) = &mut self.flight {
            f.t += dt;
        }
        for e in self.effects.iter_mut() {
            e.age += dt;
        }
        self.effects.retain(|e| e.age < EFFECT_SECS);
        for row in self.daub_age.iter_mut() {
            for a in row.iter_mut() {
                *a = (*a + dt).min(10.0);
            }
        }
        if self.banner.as_mut().is_some_and(|b| {
            b.age += dt;
            b.age > b.life
        }) {
            self.banner = None;
        }

        match self.phase {
            Phase::Attract => {}
            Phase::GameOver => {
                self.over_timer -= dt;
                if self.over_timer <= 0.0 {
                    self.phase = Phase::Attract;
                }
            }
            Phase::Playing => self.update_play(dt),
        }
    }

    fn handle_input(&mut self) {
        let pressed = |keys: &[KeyCode]| keys.iter().any(|k| is_key_pressed(*k));
        let mut coins = pressed(&self.keys.coin) as i64;
        let mut accept = pressed(&self.keys.accept);
        let mut reject = pressed(&self.keys.reject);
        if let Some(gpio) = &self.gpio {
            for b in gpio.poll() {
                match b {
                    Button::Coin => coins += 1,
                    Button::Accept => accept = true,
                    Button::Reject => reject = true,
                }
            }
        }

        if coins > 0 {
            self.state.credit += self.cfg.money.coin_value * coins;
            self.state.total_in += self.cfg.money.coin_value * coins;
            self.save();
            self.sfx.push(Sfx::Coin);
        }
        let waiting = self.phase == Phase::Playing && self.step == Step::Waiting;
        let can_start = match self.phase {
            Phase::Attract => true,
            Phase::GameOver => self.over_timer < self.cfg.game.game_over_secs - 1.0,
            Phase::Playing => false,
        };
        if accept && can_start {
            self.try_start();
        } else if accept && waiting {
            self.accept();
        } else if reject && waiting {
            self.reject();
        }
    }

    fn try_start(&mut self) {
        let cost = self.cfg.money.game_cost;
        if self.state.credit < cost {
            return;
        }
        self.state.credit -= cost;
        self.state.pool += (cost as f64 * self.cfg.money.payout_percentage / 100.0).round() as i64;
        self.state.games_played += 1;
        self.save();

        let all = self.all_balls();
        self.drum.restock(&all);
        self.card = Card::random();
        self.daub_age = [[1.0; 9]; 3];
        self.accepted.clear();
        self.rejected.clear();
        self.presented = None;
        self.flight = None;
        self.time_left = self.cfg.game.game_time_secs;
        self.draws = 0;
        self.stars = 0;
        self.jackpot_mode = false;
        self.instant_lines = 0;
        self.locked = [None; 3];
        self.last_win = 0;
        self.banner = None;
        self.effects.clear();
        self.phase = Phase::Playing;
        self.step = Step::Delay(self.cfg.game.start_delay_secs);
        self.sfx.push(Sfx::Start);
    }

    fn update_play(&mut self, dt: f32) {
        let before = self.time_left;
        self.time_left = (self.time_left - dt).max(0.0);
        if self.time_left > 0.0 && self.time_left < 10.0 && before.ceil() > self.time_left.ceil() {
            self.sfx.push(Sfx::Tick);
        }
        let out_of_time = self.time_left <= 0.0;
        match self.step {
            Step::Delay(_) if out_of_time => self.end_game(),
            Step::Delay(t) => {
                let t = t - dt;
                if t <= 0.0 {
                    self.draw_ball();
                } else {
                    self.step = Step::Delay(t);
                }
            }
            Step::Waiting => {
                if out_of_time {
                    self.end_game();
                }
            }
            Step::Moving => {
                if self.flight.as_ref().is_some_and(|f| f.t >= f.dur) {
                    let f = self.flight.take().unwrap();
                    self.land(f);
                }
            }
        }
    }

    fn generosity(&self) -> f32 {
        let c = &self.cfg.compensator;
        let f = (self.state.pool as f32 / c.pool_reference.max(1) as f32).clamp(0.0, 1.0);
        c.generosity_min + (c.generosity_max - c.generosity_min) * f
    }

    /// Weighted pick that favours or avoids card numbers depending on the pool,
    /// and never offers a ball that would win more than the pool holds.
    fn choose_ball(&self) -> Option<usize> {
        if self.drum.balls.is_empty() {
            return None;
        }
        let g = self.generosity();
        let lines_now = self.total_lines();
        let next_draws = self.draws + 1;
        let weights: Vec<f32> = self
            .drum
            .balls
            .iter()
            .map(|b| {
                let (lines_after, weight) = match b.kind {
                    BallKind::Number(n) if self.card.is_needed(n) => {
                        ((self.card.lines_if_marked(n) + self.instant_lines).min(3), g)
                    }
                    BallKind::InstantLine => ((lines_now + 1).min(3), 1.0),
                    _ => return 1.0,
                };
                if lines_after > lines_now && self.prize_at(lines_after - 1, next_draws) > self.state.pool {
                    0.0
                } else {
                    weight
                }
            })
            .collect();
        let total: f32 = weights.iter().sum();
        if total <= 0.0 {
            return Some(gen_range(0, self.drum.balls.len()));
        }
        let mut pick = gen_range(0.0, total);
        for (i, w) in weights.iter().enumerate() {
            if pick < *w {
                return Some(i);
            }
            pick -= w;
        }
        Some(weights.len() - 1)
    }

    fn draw_ball(&mut self) {
        let Some(i) = self.choose_ball() else {
            self.end_game();
            return;
        };
        let b = self.drum.take(i);
        self.draws += 1;
        let angle0 = (b.angle + PI).rem_euclid(TAU) - PI;
        self.flight = Some(Flight {
            kind: b.kind,
            dest: Dest::Presenter,
            from: b.pos,
            ctrl: vec2(PRESENTER.x, DRUM_CENTER.y + DRUM_RADIUS - 10.0),
            to: PRESENTER,
            r0: self.drum.ball_radius(),
            r1: PRESENTER_R,
            angle0,
            t: 0.0,
            dur: self.cfg.game.draw_anim_secs,
        });
        self.step = Step::Moving;
    }

    fn send_to_tray(&mut self, kind: BallKind, dest: Dest) {
        let to = if dest == Dest::Accepted { accepted_slot(0) } else { rejected_slot(0) };
        self.flight = Some(Flight {
            kind,
            dest,
            from: PRESENTER,
            ctrl: (PRESENTER + to) * 0.5 - vec2(0.0, 70.0),
            to,
            r0: PRESENTER_R,
            r1: TRAY_R,
            angle0: 0.0,
            t: 0.0,
            dur: self.cfg.game.tray_anim_secs,
        });
        self.step = Step::Moving;
    }

    fn send_to_drum(&mut self, kind: BallKind) {
        self.flight = Some(Flight {
            kind,
            dest: Dest::Drum,
            from: PRESENTER,
            ctrl: PRESENTER + vec2(110.0, -40.0),
            to: DRUM_EXIT,
            r0: PRESENTER_R,
            r1: self.drum.ball_radius(),
            angle0: 0.0,
            t: 0.0,
            dur: self.cfg.game.tray_anim_secs * 1.5,
        });
        self.step = Step::Moving;
    }

    fn accept(&mut self) {
        let Some(kind) = self.presented.take() else { return };
        self.sfx.push(Sfx::Accept);
        match kind {
            BallKind::Number(n) => {
                if let Some((r, c)) = self.card.mark(n) {
                    self.daub_age[r][c] = 0.0;
                    self.sfx.push(Sfx::Daub);
                    self.lock_lines();
                } else {
                    self.banner("NOT ON CARD!", RED);
                    self.penalise(self.cfg.game.wrong_decision_penalty_secs);
                }
            }
            BallKind::InstantLine => {
                self.instant_lines += 1;
                if !self.lock_lines() {
                    self.banner("INSTANT WIN!", GOLD);
                }
            }
            BallKind::Star if !self.jackpot_mode => {
                self.stars += 1;
                self.effect(EffectKind::Star(self.stars as usize - 1));
                if self.stars >= self.cfg.game.stars_for_jackpot {
                    self.jackpot_mode = true;
                    self.banner("JACKPOT GAME!", GOLD);
                    self.sfx.push(Sfx::Jackpot);
                } else {
                    self.sfx.push(Sfx::Star);
                }
            }
            BallKind::Star => {}
            BallKind::Skull => {
                self.banner("SKULL!", RED);
                self.penalise(self.cfg.game.skull_penalty_secs);
            }
            BallKind::Mystery => {
                self.time_left += self.cfg.game.mystery_bonus_secs;
                self.effect(EffectKind::Time(self.cfg.game.mystery_bonus_secs));
                self.sfx.push(Sfx::BonusTime);
            }
        }
        // If a penalty used up the remaining time, the game ends when this ball lands.
        self.send_to_tray(kind, Dest::Accepted);
    }

    pub fn total_lines(&self) -> usize {
        (self.card.lines() + self.instant_lines).min(3)
    }

    /// Lock the prize for any newly reached line count; returns true if a banner was shown.
    fn lock_lines(&mut self) -> bool {
        let lines = self.total_lines();
        let mut newly = false;
        for k in 0..lines {
            if self.locked[k].is_none() {
                self.locked[k] = Some(self.prize_at(k, self.draws));
                newly = true;
            }
        }
        if newly {
            let text = match lines {
                1 => "1 LINE!",
                2 => "2 LINES!",
                _ => "FULL HOUSE!",
            };
            self.banner(text, GOLD);
            self.sfx.push(Sfx::Line);
        }
        newly
    }

    fn reject(&mut self) {
        let Some(kind) = self.presented.take() else { return };
        self.sfx.push(Sfx::Reject);
        if let BallKind::Number(n) = kind {
            if self.card.is_needed(n) {
                self.banner("MISSED NUMBER!", RED);
                if self.penalise(self.cfg.game.wrong_decision_penalty_secs) {
                    self.send_to_drum(kind);
                    return;
                }
            }
        }
        self.send_to_tray(kind, Dest::Rejected);
    }

    fn land(&mut self, f: Flight) {
        match f.dest {
            Dest::Presenter => {
                self.presented = Some(f.kind);
                self.step = Step::Waiting;
                self.sfx.push(Sfx::Drop);
                return;
            }
            Dest::Accepted => push_tray(&mut self.accepted, f.kind),
            Dest::Rejected => push_tray(&mut self.rejected, f.kind),
            Dest::Drum => self.drum.add(f.kind, DRUM_EXIT, vec2(gen_range(-200.0, 200.0), -800.0)),
        }
        self.sfx.push(Sfx::Tray);
        if self.total_lines() == 3 || self.time_left <= 0.0 || self.drum.balls.is_empty() {
            self.end_game();
        } else {
            self.step = Step::Delay(self.cfg.game.draw_delay_secs);
        }
    }

    fn end_game(&mut self) {
        self.presented = None;
        let lines = self.total_lines();
        let win = if lines > 0 { self.display_prize(lines - 1) } else { 0 };
        let win = win.min(self.state.pool.max(0));
        self.state.pool -= win;
        self.state.total_out += win;
        self.dispense(win);
        self.save();
        self.last_win = win;
        self.sfx.push(if win > 0 { Sfx::Win } else { Sfx::GameOver });
        self.phase = Phase::GameOver;
        self.over_timer = self.cfg.game.game_over_secs;
    }

    fn dispense(&mut self, amount: i64) {
        if amount > 0 {
            self.state.pending_payout += amount;
            println!("PAYOUT DUE: {amount}p (pending total {}p)", self.state.pending_payout);
        }
        self.request_payout();
    }

    /// Queue whole coins for any pending amount not already being paid.
    fn request_payout(&mut self) {
        let Some(payout) = &self.payout else { return };
        let unit = self.cfg.payout.coin_value.max(1);
        let coins = self.state.pending_payout / unit - self.payout_in_flight;
        if coins > 0 {
            if self.payout_fault {
                payout.retry();
                self.payout_fault = false;
            }
            payout.pay(coins as u32);
            self.payout_in_flight += coins;
        }
    }

    fn update_payout(&mut self) {
        let Some(payout) = &self.payout else { return };
        let unit = self.cfg.payout.coin_value.max(1);
        let mut changed = false;
        for event in payout.events() {
            changed = true;
            match event {
                PayoutEvent::Paid => {
                    self.payout_in_flight -= 1;
                    self.state.pending_payout -= unit;
                }
                PayoutEvent::Fault => {
                    eprintln!("PAYOUT FAULT: no coin-out confirmation; {}p still owed", self.state.pending_payout);
                    self.payout_in_flight = 0;
                    self.payout_fault = true;
                }
            }
        }
        if changed {
            self.save();
        }
    }
}

fn push_tray(tray: &mut Vec<BallKind>, kind: BallKind) {
    tray.insert(0, kind);
    tray.truncate(TRAY_SLOTS);
}

pub const GOLD: Color = Color::new(1.0, 0.8, 0.25, 1.0);
