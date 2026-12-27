use crate::config::DrumCfg;
use macroquad::prelude::*;
use macroquad::rand::gen_range;
use std::f32::consts::PI;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BallKind {
    Number(u8),
    Star,
    Skull,
    Mystery,
    InstantLine,
}

pub struct Ball {
    pub kind: BallKind,
    pub pos: Vec2,
    pub vel: Vec2,
    pub angle: f32,
}

pub struct Drum {
    pub center: Vec2,
    pub radius: f32,
    pub balls: Vec<Ball>,
    cfg: DrumCfg,
    acc: f32,
    t: f32,
}

const MAX_STEPS: u32 = 8;

impl Drum {
    pub fn new(center: Vec2, radius: f32, cfg: DrumCfg) -> Self {
        Drum { center, radius, balls: Vec::new(), cfg, acc: 0.0, t: 0.0 }
    }

    pub fn ball_radius(&self) -> f32 {
        self.cfg.ball_radius
    }

    pub fn add(&mut self, kind: BallKind, pos: Vec2, vel: Vec2) {
        self.balls.push(Ball { kind, pos, vel, angle: gen_range(-PI, PI) });
    }

    /// Put back any balls from `all` that are missing from the drum.
    pub fn restock(&mut self, all: &[BallKind]) {
        let mut present: Vec<BallKind> = self.balls.iter().map(|b| b.kind).collect();
        for &k in all {
            if let Some(i) = present.iter().position(|p| *p == k) {
                present.swap_remove(i);
            } else {
                let a = gen_range(0.0, 2.0 * PI);
                let d = gen_range(0.0f32, 1.0).sqrt() * (self.radius - self.cfg.ball_radius * 2.0);
                let pos = self.center + Vec2::from_angle(a) * d;
                let vel = vec2(gen_range(-300.0, 300.0), gen_range(-300.0, 300.0));
                self.add(k, pos, vel);
            }
        }
    }

    pub fn take(&mut self, i: usize) -> Ball {
        self.balls.swap_remove(i)
    }

    pub fn update(&mut self, dt: f32) {
        let step = 1.0 / self.cfg.physics_hz.max(1.0);
        self.acc += dt;
        let mut steps = 0;
        while self.acc >= step && steps < MAX_STEPS {
            self.step(step);
            self.acc -= step;
            steps += 1;
        }
        if steps == MAX_STEPS {
            self.acc = 0.0;
        }
    }

    fn step(&mut self, dt: f32) {
        self.t += dt;
        let c = &self.cfg;
        let r = c.ball_radius;
        let big_r = self.radius;
        let lim = big_r - r;
        let gust = 0.75 + 0.25 * (self.t * 2.3).sin();

        for b in &mut self.balls {
            let rel = b.pos - self.center;
            b.vel.y += c.gravity * dt;
            // Air jet blowing up from the bottom centre of the drum.
            let below = (rel.y / big_r).max(0.0);
            let focus = (-(rel.x / (big_r * 0.6)).powi(2)).exp();
            b.vel.y -= c.air_jet * gust * focus * below * dt;
            b.vel += vec2(-rel.y, rel.x) / big_r * c.swirl * dt;
            b.vel += vec2(gen_range(-1.0, 1.0), gen_range(-1.0, 1.0)) * c.turbulence * dt;
            b.vel *= 1.0 - (c.damping * dt).min(1.0);
            let speed = b.vel.length();
            if speed > c.max_speed {
                b.vel *= c.max_speed / speed;
            }
            b.pos += b.vel * dt;
            b.angle += b.vel.x * dt / r;

            let rel = b.pos - self.center;
            let d = rel.length();
            if d > lim {
                let n = rel / d;
                b.pos = self.center + n * lim;
                let vn = b.vel.dot(n);
                if vn > 0.0 {
                    b.vel -= n * vn * (1.0 + c.restitution);
                }
            }
        }

        let min_d = 2.0 * r;
        let min_d2 = min_d * min_d;
        let n = self.balls.len();
        for i in 0..n {
            for j in (i + 1)..n {
                let d = self.balls[j].pos - self.balls[i].pos;
                let d2 = d.length_squared();
                if d2 >= min_d2 || d2 < 1e-6 {
                    continue;
                }
                let dist = d2.sqrt();
                let nrm = d / dist;
                let push = nrm * (min_d - dist) * 0.5;
                let (lo, hi) = self.balls.split_at_mut(j);
                let (a, b) = (&mut lo[i], &mut hi[0]);
                a.pos -= push;
                b.pos += push;
                let rv = (b.vel - a.vel).dot(nrm);
                if rv < 0.0 {
                    let imp = nrm * (-(1.0 + c.restitution) * rv * 0.5);
                    a.vel -= imp;
                    b.vel += imp;
                }
            }
        }
    }
}
