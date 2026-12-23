use crate::crane::Paper;
use crate::hole;
use crate::scene::*;
use crate::sea::{fbm, noise};
use crate::shoot::*;
use crate::spark::*;
use crate::wide::*;
use std::f32::consts::TAU;

type C2 = [i32; 2];

pub const STOP: f32 = 108.6;
pub const PULL: f32 = 110.0;
pub const DONE: f32 = 113.3;
const HEART: C3 = [0.0, 190.0, 0.0];
const SCALE: f32 = 37.0 / 330.0;

const RED: C3 = [1.0, 0.07, 0.04];
const GREEN: C3 = [0.10, 1.0, 0.24];
const BLUE: C3 = [0.10, 0.24, 1.0];
const VIOLET: C3 = [0.62, 0.14, 1.0];
const GOLD: C3 = [1.0, 0.56, 0.17];
const SILVER: C3 = [0.86, 0.93, 1.0];
const PINK: C3 = [1.0, 0.17, 0.46];
const AQUA: C3 = [0.08, 0.82, 1.0];
const LIME: C3 = [0.62, 1.0, 0.12];
const FLAME: C3 = [1.0, 0.26, 0.04];

#[derive(Clone, Copy)]
struct Spark {
    dir: C3,
    from: C3,
    delay: f32,
    drag: f32,
    fall: f32,
    life: f32,
    tail: f32,
    links: usize,
    thick: f32,
    glow: f32,
    hue: [C3; 2],
    glitter: f32,
}

pub struct Shell {
    pub t: f32,
    pub at: C3,
    pub size: f32,
    pub kind: u8,
    pub rise: f32,
    hue: C3,
    sparks: Vec<Spark>,
}

struct Lamp {
    at: C3,
    hue: C3,
    size: f32,
}

pub struct Hanabi {
    pub shells: Vec<Shell>,
    lamps: Vec<Lamp>,
}

fn sphere(i: usize, n: usize, seed: u32) -> C3 {
    let y = 1.0 - (2.0 * i as f32 + 1.0) / n as f32;
    let r = (1.0 - y * y).max(0.0).sqrt();
    let a = i as f32 * 2.399_963 + seed as f32;
    let j = |k: u32| (hash(i as u32 * 5 + seed * 977 + k) - 0.5) * 0.16;
    [r * a.cos() + j(0), y + j(1), r * a.sin() + j(2)]
}

fn ball(n: usize, r: f32, seed: u32, base: Spark) -> Vec<Spark> {
    (0..n)
        .map(|i| {
            let v = 1.0 + 0.08 * (hash(i as u32 * 3 + seed * 131) - 0.5);
            Spark {
                dir: mul(sphere(i, n, seed), r * v),
                life: base.life * (0.86 + 0.28 * hash(i as u32 * 7 + seed)),
                ..base
            }
        })
        .collect()
}

const PLAIN: Spark = Spark {
    dir: [0.0; 3],
    from: [0.0; 3],
    delay: 0.0,
    drag: 2.6,
    fall: 1.0,
    life: 2.0,
    tail: 0.0,
    links: 0,
    thick: 0.62,
    glow: 9.0,
    hue: [SILVER; 2],
    glitter: 0.0,
};

fn kiku(n: usize, r: f32, seed: u32, a: C3, b: C3) -> Vec<Spark> {
    ball(
        n,
        r,
        seed,
        Spark { life: 2.3, tail: 0.70, links: 30, thick: 0.105, glow: 6.0, hue: [a, b], glitter: 0.8, ..PLAIN },
    )
}

fn botan(n: usize, r: f32, seed: u32, a: C3, b: C3) -> Vec<Spark> {
    ball(n, r, seed, Spark { life: 1.8, thick: 0.40, glow: 7.5, hue: [a, b], ..PLAIN })
}

fn crown(n: usize, r: f32, seed: u32) -> Vec<Spark> {
    ball(
        n,
        r,
        seed,
        Spark {
            life: 4.2,
            drag: 1.5,
            fall: 1.7,
            tail: 1.5,
            links: 44,
            thick: 0.11,
            glow: 6.0,
            hue: [GOLD, FLAME],
            glitter: 0.9,
            ..PLAIN
        },
    )
}

fn thousand(r: f32, seed: u32) -> Vec<Spark> {
    let mut out = vec![];
    let hues = [RED, LIME, AQUA, PINK, GOLD, VIOLET, SILVER, GREEN];
    for i in 0..46 {
        let d = mul(sphere(i, 46, seed), r * (0.55 + 0.5 * hash(i as u32 + seed * 7)));
        let late = 0.50 + 0.35 * hash(i as u32 * 3 + seed);
        out.push(Spark { dir: d, life: late, tail: 0.2, links: 4, thick: 0.18, glow: 2.4, hue: [GOLD; 2], ..PLAIN });
        let e = 1.0 - (-2.6 * late).exp();
        let from = add(mul(d, e), [0.0, -9.8 * (late / 2.6 - e / 6.76), 0.0]);
        let hue = hues[i % 8];
        out.extend(ball(
            34,
            13.0,
            seed + i as u32 * 3,
            Spark {
                from,
                delay: late,
                drag: 5.0,
                life: 1.1,
                thick: 0.30,
                glow: 9.0,
                hue: [hue, SILVER],
                glitter: 0.5,
                ..PLAIN
            },
        ));
    }
    out
}

fn figure(points: &[(C3, C3)], seed: u32) -> Vec<Spark> {
    points
        .iter()
        .enumerate()
        .map(|(i, (p, c))| {
            let j = |k: u32| (hash(i as u32 * 5 + seed + k) - 0.5) * 0.9;
            Spark {
                dir: add(*p, [j(0), j(1), j(2)]),
                drag: 5.0,
                fall: 0.35,
                life: 1.9 + 0.3 * hash(i as u32 + seed),
                thick: 0.36,
                glow: 2.7,
                hue: [*c, *c],
                ..PLAIN
            }
        })
        .collect()
}

fn along(out: &mut Vec<(C3, C3)>, a: C3, b: C3, gap: f32, hue: C3) {
    let d = sub(b, a);
    let n = (dot(d, d).sqrt() / gap).ceil().max(1.0) as usize;
    out.extend((0..n).map(|k| (add(a, mul(d, (k as f32 + 0.5) / n as f32)), hue)));
}

fn bird(paper: &Paper, size: f32) -> Vec<(C3, C3)> {
    let v = paper.flying(-0.34, 0.0);
    let (s, c) = (0.80f32).sin_cos();
    let (k, q) = (0.24f32).sin_cos();
    let v: Vec<C3> = v
        .iter()
        .map(|p| {
            let (x, y, z) = (p[0] + 0.05, p[1], p[2] - 0.06);
            let (x, y) = (x * c - y * s, x * s + y * c);
            mul([x, z * q + y * k, z * k - y * q], size)
        })
        .collect();
    let mut edges: std::collections::BTreeMap<[C2; 3], (C3, C3, Vec<C3>)> = Default::default();
    for t in &paper.tris {
        for k in 0..3 {
            let (a, b, c) = (v[t[k] as usize], v[t[(k + 1) % 3] as usize], v[t[(k + 2) % 3] as usize]);
            let q = |p: C3| p.map(|v| (v * 0.6).round() as i32);
            let (qa, qb) = (q(a), q(b));
            let (lo, hi) = if qa < qb { (qa, qb) } else { (qb, qa) };
            let (d, e) = (sub(b, a), sub(c, a));
            let side = unit(sub(e, mul(d, dot(d, e) / dot(d, d).max(1e-9))));
            edges.entry([[lo[0], lo[1]], [lo[2], hi[0]], [hi[1], hi[2]]]).or_insert((a, b, vec![])).2.push(side);
        }
    }
    let mut seen = std::collections::HashSet::new();
    let mut out = vec![];
    for (a, b, n) in edges.values() {
        if n.iter().any(|m| n.iter().all(|k| dot(*m, *k) > -0.93)) {
            along(&mut out, *a, *b, 2.9, SILVER);
        }
    }
    out.retain(|(p, _)| seen.insert(p.map(|v| (v / 2.7).round() as i32)));
    let mut far = std::collections::HashSet::new();
    for (p, _) in &out {
        far.insert(p.map(|v| (v / 5.6).round() as i32));
    }
    for (n, t) in paper.tris.iter().enumerate() {
        let [a, b, c] = t.map(|i| v[i as usize]);
        let area = cross(sub(b, a), sub(c, a));
        for i in 0..(dot(area, area).sqrt() * 0.12) as u32 + 1 {
            let (g, h) = (hash(i * 7 + n as u32 * 911).sqrt(), hash(i * 7 + n as u32 * 911 + 3));
            let p = add(add(mul(a, 1.0 - g), mul(b, g * (1.0 - h))), mul(c, g * h));
            if far.insert(p.map(|v| (v / 5.6).round() as i32)) {
                out.push((p, RED));
            }
        }
    }
    out
}

fn dial(r: f32) -> Vec<(C3, C3)> {
    let mut out = vec![];
    let on = |a: f32, r: f32| [r * a.sin(), r * a.cos(), 0.0];
    for (k, q) in [(150, 1.0), (140, 0.94)] {
        out.extend((0..k).map(|i| (on(i as f32 / k as f32 * TAU, r * q), GOLD)));
    }
    for h in 0..12 {
        let a = h as f32 / 12.0 * TAU;
        along(&mut out, on(a, r * 0.86), on(a, r * if h % 3 == 0 { 0.68 } else { 0.78 }), 2.4, SILVER);
    }
    along(&mut out, on(-1.05, r * -0.08), on(-1.05, r * 0.48), 2.0, AQUA);
    along(&mut out, on(1.05, r * -0.10), on(1.05, r * 0.66), 2.0, AQUA);
    along(&mut out, on(3.0, r * -0.14), on(3.0, r * 0.74), 2.4, RED);
    out
}

fn watcher(gap: f32) -> Vec<(C3, C3)> {
    let mut out = vec![];
    for j in -16i32..=16 {
        for i in -16i32..=16 {
            let (x, y) = (i as f32, j as f32);
            let r = (x * x + y * y).sqrt();
            let eye = ((x + 2.6).powi(2) + (y + 2.0).powi(2)).sqrt();
            let tooth = r < 15.9 && (y.atan2(x) * 10.0).cos() > 0.2;
            let hue = if eye < 2.3 {
                SILVER
            } else if eye < 4.4 {
                continue;
            } else if eye < 5.7 {
                GOLD
            } else if r < 10.7 {
                if (i + j) % 2 == 0 && y * 0.8 - x * 0.6 > 3.4 { PINK } else { VIOLET }
            } else if r < 12.9 || tooth {
                FLAME
            } else {
                continue;
            };
            out.push(([x * gap, y * gap, 0.0], hue));
        }
    }
    out
}

impl Hanabi {
    pub fn new(paper: &Paper) -> Hanabi {
        let mut shells = vec![];
        let mut fire = |t: f32, at: C3, size: f32, kind: u8, rise: f32, hue: C3, sparks: Vec<Spark>| {
            shells.push(Shell { t, at, size, kind, rise, hue, sparks })
        };
        let mut first = kiku(1700, 98.0, 1, SILVER, AQUA);
        first.extend(botan(420, 46.0, 2, RED, PINK));
        fire(100.0, [0.0, 150.0, 0.0], 98.0, 0, 0.0, SILVER, first);
        fire(101.0, [-150.0, 118.0, -70.0], 56.0, 1, 1.4, PINK, botan(420, 56.0, 3, PINK, SILVER));
        fire(101.0, [150.0, 124.0, -60.0], 56.0, 1, 1.4, GREEN, botan(420, 56.0, 4, LIME, GREEN));
        let mut a = kiku(1200, 78.0, 5, GOLD, RED);
        a.extend(botan(150, 34.0, 6, BLUE, AQUA));
        fire(101.5, [-72.0, 172.0, -80.0], 78.0, 0, 1.6, GOLD, a);
        let mut a = kiku(1200, 82.0, 7, GOLD, BLUE);
        a.extend(botan(150, 36.0, 8, RED, RED));
        fire(102.0, [92.0, 160.0, -80.0], 82.0, 0, 1.6, GOLD, a);
        fire(102.5, [0.0, 128.0, 20.0], 150.0, 2, 1.8, SILVER, figure(&bird(paper, 270.0), 11));
        for (k, x) in [-190.0f32, 190.0, -120.0, 120.0].into_iter().enumerate() {
            let c = [AQUA, FLAME, VIOLET, LIME][k];
            fire(
                103.0 + 0.25 * (k / 2) as f32,
                [x, 74.0, -40.0],
                34.0,
                1,
                1.0,
                c,
                botan(240, 34.0, 20 + k as u32, c, SILVER),
            );
        }
        fire(103.5, [-4.0, 140.0, 0.0], 78.0, 2, 1.8, GOLD, figure(&dial(80.0), 12));
        for (k, x) in [-210.0f32, 205.0].into_iter().enumerate() {
            fire(
                104.0,
                [x, 120.0, -90.0],
                52.0,
                1,
                1.4,
                [RED, BLUE][k],
                botan(380, 52.0, 30 + k as u32, [RED, BLUE][k], GOLD),
            );
        }
        fire(104.5, [6.0, 140.0, 0.0], 80.0, 2, 1.8, VIOLET, figure(&watcher(4.7), 13));
        fire(105.0, [-150.0, 190.0, -40.0], 86.0, 3, 1.6, GOLD, thousand(86.0, 41));
        fire(105.25, [130.0, 200.0, -60.0], 86.0, 3, 1.6, PINK, thousand(86.0, 42));
        let mut a = kiku(1500, 84.0, 43, FLAME, LIME);
        a.extend(botan(160, 40.0, 44, SILVER, SILVER));
        fire(105.75, [-52.0, 150.0, 196.0], 84.0, 0, 1.4, FLAME, a);
        fire(106.25, [90.0, 235.0, -30.0], 74.0, 0, 1.4, AQUA, kiku(1100, 74.0, 45, AQUA, PINK));
        fire(106.5, [-190.0, 230.0, 60.0], 62.0, 1, 1.4, LIME, botan(460, 62.0, 46, GREEN, GOLD));
        let mut a = kiku(1500, 80.0, 47, PINK, SILVER);
        a.extend(botan(160, 36.0, 48, BLUE, BLUE));
        fire(106.75, [-128.0, 212.0, 176.0], 80.0, 0, 1.4, PINK, a);
        for k in 0..8u32 {
            let (x, y, z) =
                (420.0 * (k as f32 / 7.0) - 210.0, 90.0 + 60.0 * hash(k + 900), -150.0 + 60.0 * hash(k + 920));
            let c = [RED, GOLD, LIME, AQUA, BLUE, VIOLET, PINK, SILVER][k as usize];
            fire(107.0 + 0.125 * k as f32, [x, y, z], 44.0, 1, 1.0, c, botan(280, 44.0, 60 + k, c, SILVER));
        }
        fire(107.0, [-150.0, 268.0, -170.0], 128.0, 4, 1.8, GOLD, crown(1000, 128.0, 51));
        fire(107.25, [150.0, 275.0, -190.0], 128.0, 4, 1.8, GOLD, crown(1000, 128.0, 52));
        fire(107.5, [0.0, 292.0, -240.0], 140.0, 4, 1.8, GOLD, crown(1000, 140.0, 53));
        let mut a = kiku(2600, 120.0, 54, GOLD, RED);
        a.extend(kiku(1100, 78.0, 55, AQUA, BLUE));
        a.extend(botan(600, 40.0, 56, PINK, VIOLET));
        for s in &mut a {
            s.drag = 3.4;
            s.life = 9.0;
        }
        fire(108.0, HEART, 120.0, 0, 2.0, GOLD, a);
        shells.sort_by(|a, b| a.t.total_cmp(&b.t));
        let mut lamps = vec![];
        for (k, [x, z, turn]) in [
            [-46.0f32, 250.0, 0.25f32],
            [58.0, 215.0, -0.2],
            [-120.0, 130.0, 0.1],
            [130.0, 60.0, 0.3],
            [10.0, 100.0, -0.05],
        ]
        .into_iter()
        .enumerate()
        {
            for i in 0..14 {
                let u = (i as f32 - 6.5) * 1.35;
                let at = [x + u * turn.cos(), 2.6 - 0.35 * (1.0 - (u / 9.0).powi(2)), z + u * turn.sin()];
                lamps.push(Lamp {
                    at,
                    hue: if (i + k) % 3 == 0 { [1.0, 0.72, 0.42] } else { [1.0, 0.16, 0.05] },
                    size: 0.42,
                });
            }
            for i in 0..9 {
                let u = (i as f32 - 4.0) * 1.7;
                lamps.push(Lamp {
                    at: [x + u * turn.cos(), 1.35, z + u * turn.sin()],
                    hue: [1.0, 0.62, 0.28],
                    size: 0.34,
                });
            }
        }
        Hanabi { shells, lamps }
    }

    pub fn camera(&self, t: f32) -> Cam {
        if t >= 108.0 {
            return pull(t);
        }
        let end = pull(108.0);
        let axis = |k: usize| {
            let rows: [[f32; 3]; 8] = [
                [0.0, 150.0, 214.0],
                [0.0, 128.0, 292.0],
                [-6.0, 7.0, 390.0],
                [-52.0, 9.0, 366.0],
                [-84.0, 70.0, 336.0],
                [-122.0, 150.0, 300.0],
                [-172.0, 206.0, 262.0],
                end.pos,
            ];
            [100.0f32, 101.0, 102.5, 104.4, 105.4, 106.4, 107.3, 108.0]
                .iter()
                .zip(rows)
                .map(|(t, p)| [*t, p[k]])
                .collect::<Vec<_>>()
        };
        let pos: C3 = core::array::from_fn(|k| track(&axis(k), t));
        let look: C3 = core::array::from_fn(|k| {
            let rows: [[f32; 3]; 6] =
                [[0.0, 150.0, 0.0], [0.0, 142.0, 0.0], [0.0, 84.0, 0.0], [0.0, 92.0, 0.0], [-20.0, 176.0, 0.0], HEART];
            track(
                &[100.0f32, 101.0, 102.5, 104.4, 106.2, 108.0]
                    .iter()
                    .zip(rows)
                    .map(|(t, p)| [*t, p[k]])
                    .collect::<Vec<_>>(),
                t,
            )
        });
        let roll = track(&[[104.4, 0.0], [106.0, -0.16], [107.2, 0.10], [108.0, 0.0]], t);
        Cam::look(pos, look, roll, 44.0)
    }
}

fn pull(t: f32) -> Cam {
    let mut c = hole::camera(t);
    c.pos = add(HEART, mul(c.pos, 1.0 / SCALE));
    c
}

fn slow(t: f32) -> f32 {
    if t < STOP { t } else { STOP + 0.30 * (1.0 - (-(t - STOP) * 3.0).exp()) }
}

impl Shell {
    fn place(&self, p: &Spark, s: f32) -> C3 {
        let u = (s - p.delay).max(0.0);
        let e = 1.0 - (-p.drag * u).exp();
        let drop = 9.8 * p.fall * (u / p.drag - e / (p.drag * p.drag));
        let q = add(add(self.at, p.from), mul(p.dir, e));
        [q[0], q[1] - drop, q[2]]
    }
}

fn swirl(p: C3, t: f32, id: u32) -> (C3, f32) {
    let q = mul(sub(p, HEART), SCALE);
    let rho0 = (q[0] * q[0] + q[2] * q[2]).sqrt().max(1e-3);
    let u = (t - PULL - 0.05 - 0.35 * hash(id * 7 + 3)).max(0.0);
    let end = 2.9 + 9.6 * hash(id * 7 + 5).powf(1.5);
    let f = 1.0 - sm(0.0, 1.0, u / (1.7 + 0.022 * rho0));
    let rho = end + (rho0 - end) * f;
    let spin = 3.4 * (1.0 - f) + (0.5 / end.powi(3)).sqrt() * 2.6 * u;
    let phi = q[2].atan2(q[0]) - spin;
    let y = q[1] * f * f;
    (add(HEART, mul([rho * phi.cos(), y, rho * phi.sin()], 1.0 / SCALE)), 1.0 - f)
}

struct Lens<'a> {
    cam: &'a Cam,
    w: f32,
    h: f32,
    mass: f32,
}

impl Lens<'_> {
    fn see(&self, p: C3) -> Option<([f32; 2], f32, f32)> {
        let c = self.cam;
        let d = sub(p, c.pos);
        let z = dot(d, c.z);
        if z < 1.5 {
            return None;
        }
        let (mut x, mut y) = (dot(d, c.x) / z, dot(d, c.y) / z);
        let mut dim = 1.0;
        if self.mass > 0.0 {
            let far = dot(sub(HEART, c.pos), c.z);
            let (hx, hy) = (dot(sub(HEART, c.pos), c.x) / far, dot(sub(HEART, c.pos), c.y) / far);
            let (dx, dy) = (x - hx, y - hy);
            let b = (dx * dx + dy * dy).sqrt().max(1e-6);
            let rs = self.mass / SCALE;
            if z > far {
                let e2 = 2.0 * rs * (z - far) / (z * far);
                let n = 0.5 * (b + (b * b + 4.0 * e2).sqrt());
                x = hx + dx / b * n;
                y = hy + dy / b * n;
                dim = sm(2.45, 2.75, n * far / rs);
            }
        }
        let k = self.h * 0.5 / c.tan;
        Some(([self.w * 0.5 + x * k, self.h * 0.5 - y * k], k / z, dim))
    }
}

struct Puff {
    c: C3,
    a: f32,
    den: f32,
    lit: C3,
    seed: f32,
}

struct Back<'a> {
    cam: Cam,
    w: usize,
    h: usize,
    t: f32,
    low: &'a [C3],
    puffs: Vec<Puff>,
    glare: C3,
    pix: f32,
    here: f32,
}

impl Back<'_> {
    fn sky(&self, d: V) -> V {
        let nil = F::s(0.0);
        let one = F::s(1.0);
        let up = d.1.max(nil);
        let az = d.0.atan2(nil - d.2);
        let mut c = V::s([0.0045, 0.0065, 0.018]) + V::s([0.030, 0.020, 0.036]) * (up * F::s(-7.0)).exp();
        c = c + hole::stars(d) * (up.sstep(0.03, 0.35) * F::s(0.30));
        c = c + V::s(mul(self.glare, 0.0045)) * (up * F::s(-2.2)).exp();
        for p in &self.puffs {
            let k = (d.dot(V::s(p.c)) - one) * F::s(2.0 / (p.a * p.a));
            if k.gt(F::s(-4.0)).any() {
                let (x, y) =
                    ((az - F::s(p.c[0].atan2(-p.c[2]))) * F::s(1.7 / p.a), (d.1 - F::s(p.c[1])) * F::s(1.7 / p.a));
                let n = fbm(x + F::s(p.seed), y - F::s(self.t * 0.10), 5);
                let v = k.exp() * ((n - F::s(0.36)) * F::s(3.0)).sat() * F::s(p.den);
                c = c * (one - v * F::s(0.6)) + V::s(p.lit) * v;
            }
        }
        let ridge = F::s(0.010)
            + noise(az * F::s(5.0) + F::s(7.0), F::s(1.5)) * F::s(0.050)
            + noise(az * F::s(19.0), F::s(4.5)) * F::s(0.012)
            + noise(az * F::s(90.0), F::s(8.5)) * F::s(0.003);
        let hill = d.1.lt(ridge);
        if hill.any() {
            let dark = V::s([0.0020, 0.0026, 0.0060]) + V::s(mul(self.glare, 0.0014));
            let (u, v) = (az * F::s(1.0 / 0.0052), d.1 * F::s(1.0 / 0.0042));
            let (i, j) = (u.floor(), v.floor());
            let h = (i.to_i() * I::s(0x1656_67b1) + j.to_i() * I::s(0x27d4_eb2f)).hash();
            let town = noise(az * F::s(8.0) + F::s(31.0), F::s(2.5)).sstep(0.35, 0.65);
            let odds = (j * F::s(-0.55)).exp() * (F::s(0.10) + town * F::s(0.62));
            let (ex, ey) = (u - i - F::s(0.5), v - j - F::s(0.5));
            let q = (h + I::s(5)).hash().unit();
            let hue = V::s([1.0, 0.52, 0.18])
                .mix(V::s([0.75, 0.88, 1.0]), q.sstep(0.62, 0.72))
                .mix(V::s([1.0, 0.08, 0.05]), q.sstep(0.93, 0.95));
            let lamp = h.unit().lt(odds).sel(
                ((ex * ex + ey * ey) * F::s(-11.0)).exp() * (F::s(0.4) + (h + I::s(9)).hash().unit() * F::s(1.6)),
                nil,
            );
            c = hill.selv(dark + hue * lamp, c);
        }
        c
    }

    fn all(&self, d: V, r: &mut Rnd) -> V {
        let nil = F::s(0.0);
        let one = F::s(1.0);
        let down = d.1.lt(nil);
        if self.here <= 0.0 {
            return hole::stars(d);
        }
        let mut out = V::s([0.0; 3]);
        if !down.0 != 0 {
            out = self.sky(d);
        }
        if down.any() {
            let el = (nil - d.1).max(F::s(1e-3));
            let far = F::s(self.cam.pos[1]) / el;
            let (x, z) = (F::s(self.cam.pos[0]) + d.0 * far, F::s(self.cam.pos[2]) + d.2 * far);
            let step = far * F::s(self.pix) / el.max(F::s(0.03));
            let (mut sx, mut sz) = (nil, nil);
            let mut rest = nil;
            for (k, (len, amp)) in
                [(14.0f32, 0.020f32), (5.2, 0.030), (2.1, 0.038), (0.85, 0.036)].into_iter().enumerate()
            {
                let see = one - (step * F::s(1.0 / len)).sstep(0.25, 0.9);
                rest = rest + (one - see) * F::s(amp * amp);
                if see.gt(nil).any() {
                    let f = 1.0 / len;
                    let go = self.t * (0.9 + 0.5 * k as f32) * f;
                    let (u, v) = (
                        x * F::s(f) + z * F::s(0.31 * f) + F::s(go + 17.0 * k as f32),
                        z * F::s(f) - x * F::s(0.31 * f) - F::s(go * 0.7),
                    );
                    sx = sx + (noise(u, v) - F::s(0.5)) * see * F::s(3.2 * amp);
                    sz = sz + (noise(u + F::s(40.3), v + F::s(9.7)) - F::s(0.5)) * see * F::s(3.2 * amp);
                }
            }
            let (a, b) = r.two();
            let g = (a.max(F::s(1e-6)).ln() * F::s(-2.0)).sqrt() * rest.sqrt();
            let b = b * F::s(TAU);
            let n = V(nil - sx - g * b.cos(), one, nil - sz - g * b.sin()).norm();
            let cosine = (nil - d.dot(n)).max(F::s(0.01));
            let m = d + n * (cosine * F::s(2.0));
            let m = V(m.0, m.1.abs().max(F::s(0.002)), m.2).norm();
            let mut seen = self.sky(m);
            let q = V(m.0, nil - m.1, m.2);
            let zz = q.dot(V::s(self.cam.z));
            let ok = zz.gt(F::s(0.05)) & down;
            if ok.any() {
                let k = F::s(self.h as f32 * 0.5 / self.cam.tan) / zz.max(F::s(0.05));
                let px = (F::s(self.w as f32 * 0.5) + q.dot(V::s(self.cam.x)) * k).arr();
                let py = (F::s(self.h as f32 * 0.5) - q.dot(V::s(self.cam.y)) * k).arr();
                let got: [C3; 16] = core::array::from_fn(|i| {
                    if ok.on(i) && px[i] >= 0.0 && py[i] >= 0.0 && px[i] < self.w as f32 && py[i] < 2.0 * self.h as f32
                    {
                        self.low[py[i] as usize * self.w + px[i] as usize]
                    } else {
                        [0.0; 3]
                    }
                });
                seen = seen
                    + V(F::from_fn(|i| got[i][0]), F::from_fn(|i| got[i][1]), F::from_fn(|i| got[i][2])) * F::s(1.7);
            }
            let f = one - cosine.min(one);
            let fresnel = F::s(0.03) + F::s(0.97) * f.sq().sq() * f;
            let water = V::s([0.0012, 0.0026, 0.0060]) + seen * fresnel.max(F::s(0.10));
            out = down.selv(water, out);
        }
        if self.here < 1.0 { hole::stars(d).mix(out, F::s(self.here)) } else { out }
    }
}

impl Hanabi {
    fn dashes(&self, t: f32, lens: &Lens, before: &Lens, out: &mut Vec<Dash>, low: Option<&mut Vec<Dash>>) {
        let te = slow(t);
        let sucked = t > PULL;
        let done = 1.0 - sm(112.0, DONE, t);
        let jobs: Vec<usize> = (0..self.shells.len())
            .filter(|i| {
                let s = &self.shells[*i];
                te > s.t - s.rise && te < s.t + 4.8
            })
            .collect();
        let wet = low.is_some();
        let parts = par(jobs, |_, i| {
            let sh = &self.shells[i];
            let mut a: Vec<Dash> = vec![];
            let mut b: Vec<Dash> = vec![];
            let s = te - sh.t;
            let mut line = |pts: &[(C3, f32, C3)], thick: f32, old: C3| {
                for flip in 0..if wet { 2 } else { 1 } {
                    let f = |p: C3| if flip == 1 { [p[0], -p[1], p[2]] } else { p };
                    let o = if flip == 1 { &mut b } else { &mut a };
                    let seen: Vec<Option<([f32; 2], f32, f32)>> = pts.iter().map(|p| lens.see(f(p.0))).collect();
                    for k in 1..pts.len() {
                        if let (Some(p), Some(q)) = (seen[k - 1], seen[k]) {
                            let (r, e) = (
                                thick * 0.5 * (p.1 + q.1),
                                mix(mul(pts[k - 1].2, pts[k - 1].1 * p.2), mul(pts[k].2, pts[k].1 * q.2), 0.5),
                            );
                            if e[0] + e[1] + e[2] > 0.004 {
                                let near = sm(4.0, 22.0, lens.h / p.1);
                                push(o, p.0, q.0, r.min(46.0), mul(e, near), false);
                            }
                        }
                    }
                    if let (Some(p), Some(q)) = (seen[0], before.see(f(old))) {
                        let (dx, dy) = (p.0[0] - q.0[0], p.0[1] - q.0[1]);
                        let r = ((0.10 + thick * 1.7) * p.1).min(60.0);
                        let run = (dx * dx + dy * dy).sqrt();
                        let near = sm(4.0, 22.0, lens.h / p.1);
                        let e = mul(
                            pts[0].2,
                            pts[0].1 * p.2 * 2.2 * near * (r.max(0.55) * 2.0 / (r.max(0.55) * 2.0 + run)).max(0.12),
                        );
                        push(o, if run > 1.0 { q.0 } else { p.0 }, p.0, r, e, true);
                    }
                }
            };
            if s < 0.0 {
                let mut pts = vec![];
                for k in 0..16 {
                    let u = (1.0 + (s - 0.030 * k as f32) / sh.rise).clamp(0.0, 1.0);
                    let y = sh.at[1] * (1.0 - (1.0 - u).powi(2));
                    let fade = (1.0 - k as f32 / 16.0).powi(2)
                        * (0.4 + 1.2 * hash((te * 60.0) as u32 * 31 + k * 7 + i as u32));
                    let sway = 1.1 * (u * 21.0 + i as f32).sin() * u;
                    pts.push(([sh.at[0] + sway, y, sh.at[2]], 3.0 * fade * sm(0.0, 0.1, u), GOLD));
                }
                let old = pts[0].0;
                line(&pts, 0.30, old);
                return (a, b);
            }
            if s < 0.35 && !sucked {
                line(&[(sh.at, 9.0 * (-s * 18.0).exp(), mix(sh.hue, [1.0; 3], 0.6))], sh.size * 0.11, sh.at);
            }
            let calm = 1.0 - 0.45 * sm(STOP, STOP + 0.3, t);
            for (n, p) in sh.sparks.iter().enumerate() {
                let u = s - p.delay;
                if u < 0.0 || u > p.life {
                    continue;
                }
                let id = (n + i * 4000) as u32;
                let age = u / p.life;
                let mut hue = mix(p.hue[0], p.hue[1], sm(0.42, 0.58, u / p.life.min(2.4)));
                hue = mix(hue, [1.0, 0.96, 0.9], 0.8 * (-u * 9.0).exp());
                let end = 1.0 - sm(0.70, 1.0, age);
                let blink = if p.glitter > 0.0 && age > 0.5 {
                    1.0 - p.glitter * f32::from(hash(id * 3 + (t * 24.0) as u32 * 977) < 0.5)
                } else {
                    1.0
                };
                let spread = (0.04 + 1.15 * (1.0 - (-p.drag * u).exp()).powf(1.6)).min(1.0);
                let glow = p.glow * end * blink * calm * spread * (1.0 + 1.6 * (-u * 4.0).exp());
                let mut pts = vec![];
                if sucked {
                    for j in 0..=9 {
                        let tj = t - 0.022 * j as f32;
                        let home = sh.place(p, slow(tj) - sh.t);
                        let (q, f) = swirl(home, tj, id);
                        let hot = mix(hue, [1.0, 0.46, 0.15], f * 0.75);
                        pts.push((q, glow * done * (1.0 - 0.5 * f) * (1.0 - j as f32 / 10.0).powf(1.3), hot));
                    }
                    let old = swirl(sh.place(p, slow(t - 0.011) - sh.t), t - 0.011, id).0;
                    line(&pts, p.thick, old);
                    continue;
                }
                let tail = p.tail.min(u);
                if p.links > 0 && tail > 0.0 {
                    for j in 0..=p.links {
                        let v = j as f32 / p.links as f32;
                        let at = s - tail * v;
                        let ember = 1.0 - p.glitter
                            + p.glitter * 3.4 * hash(id * 13 + (at * 60.0) as u32 * 71 + (t * 15.0) as u32 * 7).powi(3);
                        let sag = if p.glitter > 0.5 { 2.2 * (tail * v).powi(2) } else { 0.0 };
                        let q = sh.place(p, at);
                        pts.push(([q[0], q[1] - sag, q[2]], glow * (1.0 - v).powf(2.2) * ember, hue));
                    }
                } else {
                    pts.push((sh.place(p, s), glow, hue));
                }
                line(&pts, p.thick, sh.place(p, slow(t - 0.011) - sh.t));
            }
            (a, b)
        });
        let mut low = low;
        for (a, b) in parts {
            out.extend(a);
            if let Some(l) = low.as_deref_mut() {
                l.extend(b);
            }
        }
        for (k, l) in self.lamps.iter().enumerate() {
            let bob = [l.at[0], l.at[1] + 0.05 * (t * 1.7 + k as f32 / 23.0 * 5.0).sin(), l.at[2]];
            let (p, f) = if sucked { swirl(bob, t, 90_000 + k as u32) } else { (bob, 0.0) };
            let e = 4.2 * done * (1.0 - 0.4 * f);
            for (flip, o) in [(1.0, Some(&mut *out)), (-1.0, low.as_deref_mut())] {
                if let (Some(o), Some((q, z, dim))) = (o, lens.see([p[0], p[1] * flip, p[2]])) {
                    push(o, q, q, l.size * z, mul(l.hue, e * dim), true);
                }
            }
        }
    }

    pub fn shoot(&self, t: f32, f: &mut Frame, spp: usize) {
        let cam = self.camera(t);
        let old = self.camera((t - 0.011).max(100.0));
        let (w, h) = (f.w, f.h);
        let mass = hole::mass(t);
        let lens = Lens { cam: &cam, w: w as f32, h: h as f32, mass };
        let before = Lens { cam: &old, w: w as f32, h: h as f32, mass };
        let here = 1.0 - sm(110.7, 112.4, t);
        let (mut up, mut down) = (vec![], vec![]);
        let wet = here > 0.0;
        self.dashes(t, &lens, &before, &mut up, if wet { Some(&mut down) } else { None });
        let mut low = vec![[0.0; 3]; w * h * 2];
        if wet {
            splat(&mut low, w, h * 2, &down);
        }
        let te = slow(t);
        let mut glare = [0.0; 3];
        for s in &self.shells {
            let u = te - s.t;
            if u > 0.0 && u < 3.0 {
                let e = (s.size / 80.0).powi(2) * (6.0 * (-u * 11.0).exp() + (-u * 1.5).exp());
                glare = add(glare, mul(s.hue, e));
            }
        }
        let glare = mul(glare, here);
        let puffs = self
            .shells
            .iter()
            .enumerate()
            .filter_map(|(k, s)| {
                let u = te - s.t;
                if !(0.12..6.0).contains(&u) || here <= 0.0 {
                    return None;
                }
                let at = [s.at[0] + 5.0 * u, s.at[1] - 2.0 * u, s.at[2]];
                let d = sub(at, cam.pos);
                let far = dot(d, d).sqrt();
                let own = mul(s.hue, 0.5 * (-u * 2.2).exp());
                let mut lit = add(own, [0.010, 0.010, 0.014]);
                for q in &self.shells {
                    let v = te - q.t;
                    if v > 0.0 && v < 2.5 {
                        let e = sub(q.at, at);
                        let g = (q.size / 80.0).powi(2) * (2.0 * (-v * 9.0).exp() + 0.5 * (-v * 1.6).exp());
                        lit = add(lit, mul(q.hue, g * 0.30 / (1.0 + dot(e, e) / 9000.0)));
                    }
                }
                let size = s.size * (0.55 + 0.13 * u);
                Some(Puff {
                    c: unit(d),
                    a: (size / far.max(size * 1.2)).min(0.8),
                    den: sm(0.12, 0.7, u) * (1.0 - sm(2.5, 6.0, u)) * 0.62,
                    lit: mul(lit, here),
                    seed: k as f32 * 3.17,
                })
            })
            .collect();
        let back = Back { cam, w, h, t, low: &low, puffs, glare, pix: 2.0 * cam.tan / h as f32, here };
        if mass > 0.0 {
            let c = hole::camera(t);
            hole::cast(t, &c, mass, sm(111.0, DONE, t), 0.0, f, spp, &|d, r| back.all(d, r));
        } else {
            for i in 0..spp {
                f.pass(i, 1.0 / spp as f32, (t * 997.0) as u32, |x, y, r| {
                    let (_, d) = cam.ray(x, y, F::s(0.0), F::s(0.0));
                    back.all(d, r)
                });
            }
        }
        splat(&mut f.px, w, h, &up);
    }
}
