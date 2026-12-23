use crate::post::srgb;
use crate::scene::*;
use crate::shoot::*;
use crate::wide::*;

pub const LAND: f32 = 72.0;
pub const DONE: f32 = 84.0;

pub type Image = (Vec<C3>, usize, usize);

struct Drop {
    t: f32,
    c: [f32; 2],
    r: f32,
    ink: usize,
}

const INKS: [u32; 8] = [0xFFF8EC, 0x14204F, 0xF6B22C, 0x1FA7C9, 0xFF7FA8, 0xE60F12, 0x0F6F6A, 0xFFD9C2];

pub struct Ink {
    drops: Vec<Drop>,
}

fn grown(t: f32, d: &Drop) -> f32 {
    let u = ((t - d.t) / 1.1).clamp(0.0, 1.0);
    d.r * (1.0 - (1.0 - u).powi(4)).sqrt()
}

struct Swirl {
    c: [f32; 2],
    r: f32,
    a: f32,
}

const SWIRLS: [Swirl; 7] = [
    Swirl { c: [-0.55, 0.10], r: 0.95, a: 1.25 },
    Swirl { c: [0.80, -0.25], r: 0.85, a: -1.35 },
    Swirl { c: [0.10, 0.55], r: 0.60, a: 1.10 },
    Swirl { c: [-1.25, -0.55], r: 0.60, a: -1.05 },
    Swirl { c: [1.30, 0.60], r: 0.62, a: 1.00 },
    Swirl { c: [0.05, -0.65], r: 0.55, a: 0.90 },
    Swirl { c: [0.0, 0.0], r: 1.60, a: 0.55 },
];

fn whirl(x: F, y: F, s: &Swirl, k: f32) -> (F, F) {
    let (dx, dy) = (x - F::s(s.c[0]), y - F::s(s.c[1]));
    let a = (F::s(0.0) - (dx * dx + dy * dy) * F::s(1.0 / (s.r * s.r))).exp() * F::s(s.a * k);
    let (sn, cs) = (a.sin(), a.cos());
    (F::s(s.c[0]) + dx * cs - dy * sn, F::s(s.c[1]) + dx * sn + dy * cs)
}

fn comb(d: F, gap: f32, off: f32, reach: f32) -> F {
    let mut s = F::s(0.0);
    for k in -6..=6 {
        let e = (F::s(0.0) - (d - F::s(k as f32 * gap + off)).abs() * F::s(1.0 / reach)).exp();
        s = if k & 1 != 0 { s - e } else { s + e };
    }
    s
}

fn spin_in(t: f32) -> f32 {
    let u = (t - 77.0).max(0.0);
    if u < 2.0 { 0.75 * u * u } else { 3.0 + 3.0 * (u - 2.0) }
}

fn spin_out(t: f32) -> f32 {
    let u = (DONE - t).max(0.0);
    if u < 2.4 { 0.625 * u * u } else { 3.6 + 3.0 * (u - 2.4) }
}

fn look(img: &Image, aspect: f32, x: F, y: F) -> V {
    let (xs, ys) = (x.arr(), y.arr());
    let mirror = |v: f32, n: usize| {
        let m = v.rem_euclid(2.0 * n as f32);
        (if m < n as f32 { m } else { 2.0 * n as f32 - 0.01 - m }).clamp(0.0, n as f32 - 1.0) as usize
    };
    let px: [C3; 16] = core::array::from_fn(|k| {
        let u = mirror((xs[k] / aspect * 0.5 + 0.5) * img.1 as f32, img.1);
        let v = mirror((0.5 - ys[k] * 0.5) * img.2 as f32, img.2);
        img.0[v * img.1 + u]
    });
    V(F::from_fn(|k| px[k][0]), F::from_fn(|k| px[k][1]), F::from_fn(|k| px[k][2]))
}

impl Ink {
    pub fn new(at: [f32; 2]) -> Ink {
        let mut drops = vec![];
        for (k, ink) in [0usize, 1, 2, 0, 3].into_iter().enumerate() {
            drops.push(Drop { t: LAND + 0.5 * k as f32, c: at, r: [0.40, 0.36, 0.30, 0.25, 0.20][k], ink });
        }
        let spots = [
            [-1.10, 0.42],
            [1.05, 0.38],
            [-0.62, -0.62],
            [0.72, -0.60],
            [-1.42, -0.42],
            [1.48, -0.30],
            [0.36, 0.72],
            [-0.34, 0.78],
        ];
        let mixes = [
            [2, 0, 1, 4],
            [3, 0, 2, 1],
            [4, 1, 0, 2],
            [0, 6, 2, 5],
            [1, 0, 3, 0],
            [2, 1, 4, 0],
            [6, 0, 5, 2],
            [0, 4, 1, 3],
        ];
        for (k, c) in spots.iter().enumerate() {
            for n in 0..4 {
                let t = LAND + 1.25 + 0.125 * k as f32 + 0.5 * n as f32;
                drops.push(Drop {
                    t,
                    c: *c,
                    r: [0.34, 0.28, 0.22, 0.15][n] * (0.8 + 0.4 * hash(k as u32 + 60)),
                    ink: mixes[k][n],
                });
            }
        }
        for k in 0..26u32 {
            let c = [3.4 * hash(k + 500) - 1.7, 1.9 * hash(k + 540) - 0.95];
            drops.push(Drop {
                t: LAND + 3.0 + 0.0625 * k as f32,
                c,
                r: 0.05 + 0.09 * hash(k + 570),
                ink: (hash(k + 610) * 8.0) as usize & 7,
            });
        }
        drops.sort_by(|a, b| a.t.total_cmp(&b.t));
        Ink { drops }
    }

    pub fn shoot(&self, t: f32, f: &mut Frame, spp: usize, paper: &Image, next: Option<&Image>) {
        let aspect = f.w as f32 / f.h as f32;
        let ink: [C3; 8] = INKS.map(srgb);
        let lift = sm(80.6, 81.8, t);
        for i in 0..spp {
            let at = t + ((i as f32 + 0.5) / spp as f32 - 0.5) * 0.5 / 30.0;
            let live: Vec<([f32; 2], f32, usize)> =
                self.drops.iter().rev().filter(|d| at > d.t).map(|d| (d.c, grown(at, d), d.ink)).collect();
            let (ka, kb) = (spin_in(at), spin_out(at));
            let rake = [0.62 * sm(75.0, 75.9, at), 0.50 * sm(75.8, 76.7, at), 0.34 * sm(76.5, 77.3, at)];
            f.pass(i, 1.0 / spp as f32, (t * 997.0) as u32, |x0, y0, _| {
                let mut out = V::s([0.0; 3]);
                if lift < 1.0 {
                    let (mut x, mut y) = (x0, y0);
                    for s in SWIRLS.iter().rev() {
                        (x, y) = whirl(x, y, s, -ka);
                    }
                    x = x - comb(y, 0.17, 0.03, 0.035) * F::s(rake[2]);
                    y = y - comb(x, 0.31, 0.05, 0.05) * F::s(rake[1]);
                    x = x - comb(y, 0.33, 0.0, 0.07) * F::s(rake[0]);
                    let mut done = M::NONE;
                    let mut col = V::s([0.0; 3]);
                    for (c, r, k) in &live {
                        let (dx, dy) = (x - F::s(c[0]), y - F::s(c[1]));
                        let d2 = dx * dx + dy * dy;
                        let r2 = F::s(r * r);
                        let hit = d2.lt(r2) & !done;
                        col = hit.selv(V::s(ink[*k]), col);
                        done = done | hit;
                        let k = (F::s(1.0) - r2 / d2.max(F::s(1e-9))).max(F::s(0.0)).sqrt();
                        x = done.sel(x, F::s(c[0]) + dx * k);
                        y = done.sel(y, F::s(c[1]) + dy * k);
                    }
                    out = done.selv(col, look(paper, aspect, x, y)) * F::s(1.0 - lift);
                }
                if let (Some(img), true) = (next, lift > 0.0) {
                    let (mut x, mut y) = (x0, y0);
                    for s in SWIRLS.iter().rev() {
                        (x, y) = whirl(x, y, s, kb);
                    }
                    out = out + look(img, aspect, x, y) * F::s(lift);
                }
                out
            });
        }
    }
}
