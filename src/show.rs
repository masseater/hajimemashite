use crate::ink::Image;
use crate::post::*;
use crate::scene::*;
use crate::shoot::*;
use crate::wide::par_rows;
use crate::*;
use std::sync::OnceLock;

#[derive(Default)]
struct Cast {
    sea: OnceLock<sea::Ocean>,
    deep: OnceLock<deep::Deep>,
    signs: OnceLock<city::Signs>,
    game: OnceLock<game::Game>,
    clock: OnceLock<clock::Clock>,
    flock: OnceLock<flock::Flock>,
    ink: OnceLock<(ink::Ink, Image)>,
    hanabi: OnceLock<hanabi::Hanabi>,
    greet: OnceLock<greet::Greet>,
}

pub struct Show {
    cast: Cast,
    pub w: usize,
    pub h: usize,
    pub spp: usize,
}

const DUSK: Look = Look { expo: 14.0, agx: 1.0, power: 1.32, sat: 1.38, bloom: 0.12, vignette: 0.25, grain: 0.012 };
const NIGHT: Look = Look { expo: 1.7, agx: 1.0, power: 1.42, sat: 1.5, bloom: 0.26, vignette: 0.22, grain: 0.012 };
const TOY: Look = Look { expo: 1.0, agx: 0.0, power: 1.0, sat: 1.08, bloom: 0.16, vignette: 0.10, grain: 0.008 };
const BRASS: Look = Look { expo: 1.15, agx: 1.0, power: 1.30, sat: 1.35, bloom: 0.14, vignette: 0.28, grain: 0.012 };
const DAWN: Look = Look { expo: 0.95, agx: 1.0, power: 1.22, sat: 1.30, bloom: 0.12, vignette: 0.18, grain: 0.010 };

const VOID: Look = Look { expo: 1.25, agx: 1.0, power: 1.25, sat: 1.30, bloom: 0.30, vignette: 0.20, grain: 0.012 };

pub fn spp(t: f32) -> usize {
    const PLAN: [(f32, usize); 16] = [
        (2.4, 40),
        (8.4, 28),
        (11.4, 8),
        (14.5, 12),
        (23.0, 14),
        (41.25, 10),
        (48.5, 1),
        (55.5, 16),
        (67.0, 40),
        (71.0, 6),
        (72.0, 32),
        (84.0, 8),
        (100.0, 10),
        (116.0, 8),
        (127.4, 12),
        (129.5, 8),
    ];
    PLAN.iter().find(|p| t < p.0).map_or(40, |p| p.1)
}

fn blend(a: &[C3], b: &[C3], k: f32) -> Vec<C3> {
    a.iter().zip(b).map(|(a, b)| mix(*a, *b, k)).collect()
}
fn encoded(v: &[C3]) -> Vec<C3> {
    v.iter().map(|c| c.map(to_srgb)).collect()
}
fn linear(v: &[C3]) -> Vec<C3> {
    v.iter().map(|c| c.map(to_linear)).collect()
}

impl Show {
    pub fn new(w: usize, h: usize, spp: usize) -> Show {
        Show { cast: Cast::default(), w, h, spp }
    }

    fn clock(&self) -> &clock::Clock {
        self.cast.clock.get_or_init(clock::Clock::new)
    }

    pub fn frame(&self, t: f32) -> Vec<C3> {
        self.paint(t, self.w, self.h, self.spp)
    }

    fn paint(&self, t: f32, w: usize, h: usize, spp: usize) -> Vec<C3> {
        let mut f = Frame::new(w, h);
        let seed = (t * 30.0) as u32;
        if t < 8.5 {
            let full = t > 7.9;
            let (iw, ih) = if full { (w, h) } else { (512, 288) };
            let img = if t > 2.4 {
                self.dusk(8.5 + (t - 8.5) * 0.6, iw, ih, if full { spp } else { 3 })
            } else {
                vec![[0.5; 3]; iw * ih]
            };
            balls::shoot(t, &mut f, spp, &(linear(&img), iw, ih));
            let a = develop(&f, &CLEAN, seed);
            return if full { blend(&a, &img, sm(7.95, 8.4, t)) } else { a };
        }
        if t < deep::OPEN {
            return self.dusk(t, w, h, spp);
        }
        if t < deep::DONE {
            self.cast.deep.get_or_init(deep::Deep::new).shoot(t, &mut f, spp);
            let a = develop(&f, &NIGHT, seed);
            return if t < deep::OVER { lens(&self.dusk(t, w, h, spp), &a, w, h, t) } else { a };
        }
        if t < game::OPEN {
            city::shoot(t, &mut f, spp, self.cast.signs.get_or_init(|| city::Signs::new(&glyph::Font::new())));
            let a = develop(&f, &NIGHT, seed);
            let k = ((t - 40.5) * 8.0).floor();
            return if k < 0.0 { a } else { game::mosaic(&a, w, h, [768, 384, 192, 96, 48, 32][(k as usize).min(5)]) };
        }
        if t < 55.5 {
            return self.play(t, w, h, spp);
        }
        if t < 67.0 {
            f.cap = 5.0;
            self.clock().shoot(t, &mut f, spp, None);
            return develop(&f, &BRASS, seed);
        }
        if t < ink::LAND {
            return self.rewind(t, w, h, spp);
        }
        if t < ink::DONE {
            let (ink, base) = self.cast.ink.get_or_init(|| {
                let p = balls::camera(2.0).see([0.0, 1.0, 0.0]);
                (ink::Ink::new([p[0], p[1]]), (linear(&self.paint(2.0, w, h, 32)), w, h))
            });
            let next =
                (t > 80.6).then(|| (linear(&self.flight(t, w, h, if t < 82.0 { spp.min(4) } else { spp })), w, h));
            ink.shoot(t, &mut f, spp * 6, base, next.as_ref());
            return encoded(&f.px);
        }
        if t < 100.0 {
            return self.flight(t, w, h, spp);
        }
        if t >= greet::OPEN {
            self.cast.greet.get_or_init(|| greet::Greet::new(&glyph::Font::new())).shoot(t, &mut f, spp);
            let k = sm(greet::OPEN, greet::FALL, t);
            return develop(
                &f,
                &Look {
                    bloom: VOID.bloom + (CLEAN.bloom - VOID.bloom) * k,
                    vignette: VOID.vignette * (1.0 - k),
                    ..CLEAN
                },
                seed,
            );
        }
        if t < hanabi::DONE {
            self.cast.hanabi.get_or_init(|| hanabi::Hanabi::new(&crane::build())).shoot(t, &mut f, spp);
        } else {
            hole::shoot(t, &mut f, spp);
        }
        develop(&f, &VOID, seed)
    }

    fn dusk(&self, t: f32, w: usize, h: usize, spp: usize) -> Vec<C3> {
        let mut f = Frame::new(w, h);
        sea::shoot(t, &mut f, spp, self.cast.sea.get_or_init(sea::Ocean::new));
        let k = sm(11.45, 12.05, t);
        let look = Look {
            expo: DUSK.expo + (NIGHT.expo - DUSK.expo) * k,
            power: DUSK.power + (NIGHT.power - DUSK.power) * k,
            sat: DUSK.sat + (NIGHT.sat - DUSK.sat) * k,
            bloom: DUSK.bloom + (NIGHT.bloom - DUSK.bloom) * k,
            ..DUSK
        };
        develop(&f, &look, (t.max(0.0) * 30.0) as u32)
    }

    fn play(&self, t: f32, w: usize, h: usize, spp: usize) -> Vec<C3> {
        let g = self.cast.game.get_or_init(|| game::Game::new(crane::build()));
        let k = ((t - game::OPEN) * 8.0).floor() as usize;
        if t < game::LIFT {
            let a = encoded(&g.screen(t, w, h));
            return if k < 4 { game::mosaic(&a, w, h, [32, 48, 96, 192][k]) } else { a };
        }
        let mut f = Frame::new(w, h);
        let seed = (t * 30.0) as u32;
        g.shoot(t, &mut f, spp, self.clock());
        let a = develop(&f, &TOY, seed);
        if t < game::LIFT + 0.3 {
            return blend(&encoded(&g.screen(t, w, h)), &a, sm(game::LIFT, game::LIFT + 0.3, t));
        }
        let k = sm(game::CRACK, 55.3, t);
        if k > 0.0 { blend(&a, &develop(&f, &BRASS, seed), k) } else { a }
    }

    fn rewind(&self, t: f32, w: usize, h: usize, spp: usize) -> Vec<C3> {
        let src = track(
            &[
                [67.0, 64.9],
                [68.0, 55.0],
                [68.6, 46.0],
                [69.3, 31.0],
                [70.0, 15.0],
                [70.6, 5.0],
                [71.0, 1.36],
                [71.36, 1.36],
            ],
            t,
        ) + (t - 71.36).max(0.0);
        let fast = sm(67.0, 67.4, t) * (1.0 - sm(70.7, 71.0, t));
        let img = tape(self.paint(src, w, h, if fast > 0.0 { spp.min(6) } else { spp }), w, h, t, fast);
        if t >= 68.0 {
            return img;
        }
        let img = (img.iter().map(|c| c.map(|v| v.powf(2.2) * 0.75)).collect(), w, h);
        let mut f = Frame::new(w, h);
        self.clock().shoot(t, &mut f, spp, Some(&img));
        develop(&f, &BRASS, (t * 30.0) as u32)
    }

    fn flight(&self, t: f32, w: usize, h: usize, spp: usize) -> Vec<C3> {
        let mut f = Frame::new(w, h);
        self.cast.flock.get_or_init(|| flock::Flock::new(crane::build())).shoot(t, &mut f, spp);
        develop(&f, &DAWN, (t * 30.0) as u32)
    }
}

fn lens(air: &[C3], sea: &[C3], w: usize, h: usize, t: f32) -> Vec<C3> {
    let mut out = air.to_vec();
    let rise = -1.35 + 2.9 * sm(deep::OPEN, deep::OVER, t);
    par_rows(&mut out, w, |j, row| {
        let y = 1.0 - (j as f32 + 0.5) * 2.0 / h as f32;
        for (i, o) in row.iter_mut().enumerate() {
            let x = (i as f32 + 0.5) * 2.0 / h as f32 - w as f32 / h as f32;
            let line = rise
                + 0.13 * (2.1 * x + t * 9.0).sin()
                + 0.05 * (5.3 * x - t * 15.0).sin()
                + 0.018 * (14.0 * x + t * 26.0).sin();
            let d = line - y;
            let pick = |img: &[C3], dx: f32, dy: f32| {
                let u = (i as f32 + dx * h as f32 * 0.5).clamp(0.0, w as f32 - 1.0) as usize;
                let v = (j as f32 - dy * h as f32 * 0.5).clamp(0.0, h as f32 - 1.0) as usize;
                img[v * w + u]
            };
            let bend = (-d.abs() * 11.0).exp();
            let wet = mix(
                pick(sea, 0.10 * bend * (9.0 * x + t * 20.0).sin(), -0.20 * bend),
                [0.55, 0.78, 0.80],
                0.30 * (-d.max(0.0) * 16.0).exp(),
            );
            let dry = pick(air, 0.05 * bend * (11.0 * x).sin(), 0.16 * bend);
            let k = sm(-0.5, 0.5, d * h as f32 * 0.5);
            let rim = (-(d / 0.007).powi(2)).exp() * 0.55 - (-((d + 0.016) / 0.012).powi(2)).exp() * 0.45;
            *o = mix(dry, wet, k).map(|v| (v + rim * (0.35 + v)).clamp(0.0, 1.0));
        }
    });
    out
}

fn tape(img: Vec<C3>, w: usize, h: usize, t: f32, k: f32) -> Vec<C3> {
    if k <= 0.0 {
        return img;
    }
    let s = h as f32 / 1080.0;
    let mut out = img.clone();
    let tick = (t * 30.0) as u32;
    let bar = [(t * 0.9).fract(), (t * 0.9 + 0.43).fract()];
    par_rows(&mut out, w, |y, row| {
        let v = y as f32 / h as f32;
        let near = bar.iter().map(|b| (1.0 - (v - b).abs() * 14.0).max(0.0)).fold(0.0, f32::max);
        let line = (y as f32 / (3.0 * s)) as u32;
        let jump = ((hash(line.wrapping_mul(97).wrapping_add(tick * 13)) - 0.5) * near * 170.0
            + (v * 9.0 + t * 40.0).sin() * 3.0)
            * s
            * k;
        for (x, o) in row.iter_mut().enumerate() {
            let at = |d: f32| img[y * w + ((x as f32 + jump + d * s * k).rem_euclid(w as f32) as usize).min(w - 1)];
            let c = [at(7.0)[0], at(0.0)[1], at(-7.0)[2]];
            let cell = (x as f32 / (14.0 * s)) as u32;
            let snow = if hash(cell.wrapping_mul(131).wrapping_add(line * 7919 + tick * 31)) < 0.10 * near * k {
                0.75
            } else {
                0.0
            };
            *o = c.map(|v| (v + snow).min(1.0));
        }
    });
    let u = 6.0 * s;
    for q in 0..2 * 13 * 7 {
        let (n, j, i) = (q / 91, (q / 7 % 13) as i32, (q % 7) as i32);
        if i > 6 - (j - 6).abs() {
            continue;
        }
        let (x, y) = (70.0 * s + n as f32 * 8.0 * u + (6 - i) as f32 * u, 64.0 * s + j as f32 * u);
        for yy in y as usize..(y + u) as usize {
            for xx in x as usize..(x + u) as usize {
                out[yy * w + xx] = mix(out[yy * w + xx], [1.0; 3], 0.92 * k);
            }
        }
    }
    out
}
