use crate::post::*;
use crate::scene::*;
use crate::shoot::*;
use crate::wide::*;
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

pub const W: usize = 384;
pub const H: usize = 216;
pub const OPEN: f32 = 41.25;
pub const LIFT: f32 = 48.5;
pub const CRACK: f32 = 54.0;
const FIRE: f32 = 43.0;
const GEAR: f32 = 2.3;

const PAL: [u32; 24] = [
    0x0A0A20, 0x15143A, 0x231F5C, 0x3D2F8C, 0x7455D0, 0xC6A6FF, 0xFF3D88, 0xFFB0D0, 0x20CFFF, 0xB8F4FF, 0xFFCE3A,
    0xFFF4B8, 0x38F59A, 0xFFFFFF, 0xFF5B34, 0x5C1650, 0x12112E, 0x1B1942, 0x262354, 0x332E69, 0xB98A2E, 0x4A4390,
    0x0D2B45, 0x2C6E9E,
];
const BAYER: [f32; 16] = [0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0];

fn bayer(x: i32, y: i32) -> f32 {
    (BAYER[((y & 3) * 4 + (x & 3)) as usize] + 0.5) / 16.0
}
fn rgb(i: u8) -> C3 {
    srgb(PAL[i as usize])
}

const FONT: &[(char, [u8; 5])] = &[
    ('0', [0x0E, 0x13, 0x15, 0x19, 0x0E]),
    ('1', [0x04, 0x0C, 0x04, 0x04, 0x0E]),
    ('2', [0x1E, 0x01, 0x0E, 0x10, 0x1F]),
    ('3', [0x1E, 0x01, 0x06, 0x01, 0x1E]),
    ('4', [0x12, 0x12, 0x1F, 0x02, 0x02]),
    ('5', [0x1F, 0x10, 0x1E, 0x01, 0x1E]),
    ('6', [0x0E, 0x10, 0x1E, 0x11, 0x0E]),
    ('7', [0x1F, 0x01, 0x02, 0x04, 0x04]),
    ('8', [0x0E, 0x11, 0x0E, 0x11, 0x0E]),
    ('9', [0x0E, 0x11, 0x0F, 0x01, 0x0E]),
    ('A', [0x0E, 0x11, 0x1F, 0x11, 0x11]),
    ('C', [0x0F, 0x10, 0x10, 0x10, 0x0F]),
    ('D', [0x1E, 0x11, 0x11, 0x11, 0x1E]),
    ('E', [0x1F, 0x10, 0x1E, 0x10, 0x1F]),
    ('G', [0x0F, 0x10, 0x13, 0x11, 0x0F]),
    ('H', [0x11, 0x11, 0x1F, 0x11, 0x11]),
    ('I', [0x0E, 0x04, 0x04, 0x04, 0x0E]),
    ('O', [0x0E, 0x11, 0x11, 0x11, 0x0E]),
    ('P', [0x1E, 0x11, 0x1E, 0x10, 0x10]),
    ('R', [0x1E, 0x11, 0x1E, 0x12, 0x11]),
    ('S', [0x0F, 0x10, 0x0E, 0x01, 0x1E]),
    ('T', [0x1F, 0x04, 0x04, 0x04, 0x04]),
    ('Y', [0x11, 0x0A, 0x04, 0x04, 0x04]),
    ('Z', [0x1F, 0x02, 0x04, 0x08, 0x1F]),
    ('!', [0x04, 0x04, 0x04, 0x00, 0x04]),
];

const SHIP: [[&str; 11]; 2] = [
    [
        "........o........",
        "........#........",
        ".......###.......",
        "#......###......#",
        "##....##+##....##",
        ".###.###+###.###.",
        "..######+######..",
        "...#####+#####...",
        "......##+##......",
        ".......#+#.......",
        "........#........",
    ],
    [
        "........o........",
        "........#........",
        ".......###.......",
        ".......###.......",
        "...#..##+##..#...",
        "...#####+#####...",
        "..######+######..",
        ".####.##+##.####.",
        ".##...##+##...##.",
        ".......#+#.......",
        "........#........",
    ],
];

pub struct Shot {
    t0: f32,
    from: C3,
    v: C3,
    turn: f32,
    hue: u8,
    big: bool,
}

impl Shot {
    fn at(&self, t: f32) -> Option<C3> {
        let a = t - self.t0;
        if !(0.0..9.0).contains(&a) {
            return None;
        }
        let r = a + 0.12;
        let (s, c) = (self.turn * a).sin_cos();
        let v = [self.v[0] * c - self.v[2] * s, self.v[1], self.v[0] * s + self.v[2] * c];
        Some(add(self.from, mul(v, r)))
    }
}

pub struct Game {
    shots: Vec<Shot>,
    path: Vec<[f32; 2]>,
    orb: Arc<Scene>,
    ball: Arc<Scene>,
    wheel: Arc<Scene>,
    crane: crate::crane::Paper,
}

fn lift(t: f32) -> f32 {
    sm(LIFT, LIFT + 1.4, t)
}

pub fn boss(t: f32) -> C3 {
    let k = sm(41.4, 42.8, t);
    let sway = 52.0 * ((t - 42.8) * TAU / 6.0).sin() * sm(42.8, 44.0, t) * (1.0 - 0.6 * sm(LIFT, 50.0, t));
    [sway, 46.0 * lift(t), -46.0 * k - 30.0 * sm(LIFT, 50.5, t)]
}
fn size(t: f32) -> f32 {
    6.0 + 20.0 * sm(41.6, 42.8, t)
}
fn tick(t: f32) -> f32 {
    let b = t * 2.0;
    let u = b.fract();
    (b.floor() + (1.0 - (-u * 12.0).exp() * (u * 30.0).cos())) * TAU / 24.0
}
fn scroll(t: f32) -> f32 {
    34.0 * (t - 41.0) + 60.0 * (t - LIFT).max(0.0).powi(2).min(9.0) + (t - LIFT - 3.0).max(0.0) * 360.0
}

struct Lot {
    lo: [i32; 2],
    hi: [i32; 2],
    h: f32,
    key: u32,
}

const CELL: i32 = 36;

fn lots(i: i32, j: i32, out: &mut Vec<Lot>) {
    let k = (i.wrapping_mul(7919) ^ j.wrapping_mul(104_729)) as u32;
    let (x, y) = (i * CELL + 7, j * CELL + 7);
    let s = CELL - 7;
    let h = hash(k);
    let cut: &[[i32; 4]] = if h < 0.25 {
        &[[0, 0, 29, 29]]
    } else if h < 0.5 {
        &[[0, 0, 14, 29], [15, 0, 29, 29]]
    } else if h < 0.7 {
        &[[0, 0, 29, 14], [0, 15, 29, 29]]
    } else {
        &[[0, 0, 14, 14], [15, 0, 29, 14], [0, 15, 14, 29], [15, 15, 29, 29]]
    };
    debug_assert!(s == 29);
    for (n, c) in cut.iter().enumerate() {
        let q = k.wrapping_add(n as u32 * 977 + 5);
        out.push(Lot { lo: [x + c[0], y + c[1]], hi: [x + c[2], y + c[3]], h: 6.0 + 34.0 * hash(q).powi(2), key: q });
    }
}

fn roof(l: &Lot, x: i32, y: i32) -> u8 {
    let tone = 16 + (hash(l.key + 1) * 3.0) as u8;
    let (w, h) = (l.hi[0] - l.lo[0], l.hi[1] - l.lo[1]);
    if x == 0 || y == 0 {
        return tone + 1;
    }
    if x == w - 1 || y == h - 1 {
        return 0;
    }
    let kind = (hash(l.key + 2) * 5.0) as i32;
    let (cx, cy) = (x - w / 2, y - h / 2);
    match kind {
        0 if cx.abs() < 3 && cy.abs() < 3 => 21,
        1 if x > 2 && y > 2 && x < w - 3 && y < h - 3 && (x + y) % 4 == 0 => tone + 1,
        2 if x % 5 == 2 && y % 4 == 2 => {
            if hash(l.key.wrapping_add((x * 31 + y * 57) as u32)) < 0.45 {
                20
            } else {
                21
            }
        }
        3 if cx * cx + cy * cy < 18 && cx * cx + cy * cy > 8 => 21,
        4 if x > 2 && x < w - 3 && (y == 4 || y == h - 5) => 23,
        _ => tone,
    }
}

fn voxel(set: &mut Scene, p: C3, mat: u16) {
    set.prims.push(Prim::new(Kind::Cube, mat, p, EYE, [0.5; 3]));
}

fn skin(x: f32, y: f32, z: f32, r: f32, dither: f32, eye: [f32; 2]) -> u8 {
    let n = unit([x, y, z]);
    let (ex, ey) = (x - eye[0], y - eye[1]);
    let e = (ex * ex + ey * ey).sqrt() / r;
    if z > 0.0 && e < 0.17 {
        return 13;
    }
    if z > 0.0 && e < 0.36 {
        return 0;
    }
    if z > 0.0 && e < 0.42 {
        return 10;
    }
    let l = dot(n, unit([-0.5, -0.62, 0.6])).max(-0.2);
    let seam = (n[1] * 6.0 + 0.3).fract().abs() < 0.09;
    let k = (l * 3.4 + 0.75 + dither - 0.5 - if seam { 1.0 } else { 0.0 }).clamp(0.0, 4.0) as usize;
    [15, 3, 4, 5, 13][k]
}

fn tooth(x: f32, y: f32, r: f32, a: f32) -> bool {
    let d = (x * x + y * y).sqrt();
    let w = ((y.atan2(x) - a) * 12.0 / TAU).rem_euclid(1.0);
    d < r * 1.12 || (d < r * 1.30 && (w - 0.5).abs() < 0.24)
}

impl Game {
    pub fn new(crane: crate::crane::Paper) -> Game {
        let mats: Vec<Mat> = (0..24)
            .map(|i| Mat {
                base: rgb(i),
                glow: mul(rgb(i), 0.16),
                rough: 0.35,
                coat: 0.5,
                bevel: 0.10,
                ..Mat::default()
            })
            .collect();
        let mut orb = Scene::default();
        orb.mats = mats.clone();
        let mut wheel = Scene::default();
        wheel.mats = mats.clone();
        let r = 26.0f32;
        for x in -34i32..=34 {
            for y in -34i32..=34 {
                for z in -27i32..=27 {
                    let p = [x as f32, y as f32, z as f32];
                    let d = dot(p, p).sqrt();
                    if d <= r && d > r - 1.75 {
                        voxel(&mut orb, p, skin(p[0], p[1], p[2], r, bayer(x, y), [0.0, 0.0]) as u16);
                    }
                    let q = (p[0] * p[0] + p[1] * p[1]).sqrt();
                    if z.abs() <= 3 && q > r - 1.0 && tooth(p[0], p[1], r, 0.0) {
                        let shell = z.abs() == 3 || !tooth(p[0] * 1.045, p[1] * 1.045, r, 0.0);
                        if shell {
                            voxel(&mut wheel, p, if bayer(x, y) < 0.5 - p[1] * 0.012 { 10 } else { 20 });
                        }
                    }
                }
            }
        }
        let mut ball = Scene::default();
        ball.mats.push(Mat { base: [0.5; 3], glow: [1.0; 3], rough: 0.4, bevel: 0.08, ..Mat::default() });
        ball.mats.push(Mat { base: [1.0; 3], glow: [3.2; 3], rough: 0.4, bevel: 0.08, ..Mat::default() });
        for x in -2i32..=2 {
            for y in -2i32..=2 {
                for z in -2i32..=2 {
                    let d = x * x + y * y + z * z;
                    if d > 6 || d < 3 {
                        continue;
                    }
                    let core = [x, y, z].iter().any(|v| v.abs() == 2) && d <= 5;
                    voxel(&mut ball, [x as f32, y as f32, z as f32], core as u16);
                }
            }
        }
        let mut g = Game {
            shots: vec![],
            path: vec![],
            orb: Arc::new(orb.ready()),
            ball: Arc::new(ball.ready()),
            wheel: Arc::new(wheel.ready()),
            crane,
        };
        g.script();
        g.steer();
        let safe: Vec<bool> = g
            .shots
            .iter()
            .map(|s| {
                (0..190).all(|k| {
                    let t = LIFT + k as f32 / 30.0;
                    s.at(t).is_none_or(|p| {
                        let d = sub(p, g.hero(t));
                        dot(d, d) > 15.0f32.powi(2)
                    })
                })
            })
            .collect();
        let mut k = 0;
        g.shots.retain(|_| {
            k += 1;
            safe[k - 1]
        });
        g
    }

    fn script(&mut self) {
        let mut put = |t0: f32, a: f32, v: f32, turn: f32, hue: u8, big: bool| {
            self.shots.push(Shot { t0, from: boss(t0), v: [a.cos() * v, 0.0, a.sin() * v], turn, hue, big });
        };
        for k in 0..4 {
            let t = FIRE + 0.5 * k as f32;
            for i in 0..28 {
                put(t, (i as f32 + 0.5 * k as f32) * TAU / 28.0, 62.0, 0.0, if k % 2 == 0 { 6 } else { 8 }, true);
            }
        }
        for k in 0..16 {
            let t = FIRE + 2.0 + 0.125 * k as f32;
            for i in 0..7 {
                let a = i as f32 * TAU / 7.0;
                put(t, a + 0.21 * k as f32, 74.0, 0.16, 8, false);
                put(t, a - 0.21 * k as f32 + 0.4, 58.0, -0.16, 6, false);
            }
        }
        for k in 0..6 {
            let t = FIRE + 4.0 + 0.25 * k as f32;
            for i in 0..60 {
                let a = i as f32 * TAU / 60.0;
                let petal = (a * 3.0 + k as f32 * 0.5).cos().abs();
                put(t, a, 42.0 + 34.0 * petal, if k % 2 == 0 { 0.22 } else { -0.22 }, [10, 6, 12][k % 3], false);
            }
        }
        for k in 0..11 {
            let t = LIFT + 0.0 + 0.5 * k as f32;
            let n = 150 + 14 * k;
            for i in 0..n {
                let y = 1.0 - (i as f32 + 0.5) * 2.0 / n as f32;
                let r = (1.0 - y * y).sqrt();
                let a = i as f32 * 2.399_963 + k as f32;
                let up = lift(t + 0.5);
                let v = 74.0 + 6.0 * k as f32;
                self.shots.push(Shot {
                    t0: t,
                    from: boss(t),
                    v: mul([a.cos() * r, y * up, a.sin() * r], v),
                    turn: if k % 2 == 0 { 0.12 } else { -0.12 },
                    hue: [6, 8, 10, 12][k % 4],
                    big: false,
                });
            }
        }
    }

    fn steer(&mut self) {
        const NX: usize = 90;
        const NY: usize = 28;
        let n = ((LIFT + 0.6 - 42.0) * 30.0) as usize;
        let spot = |i: usize, j: usize| [i as f32 * 3.0 - 133.0, j as f32 * 3.0 + 14.0];
        let cost: Vec<Vec<f32>> = par((0..n).collect(), |_, k: usize| {
            let t = 42.0 + k as f32 / 30.0;
            let near: Vec<C3> =
                self.shots.iter().filter_map(|s| s.at(t)).filter(|p| p[2] > 0.0 && p[2] < 115.0).collect();
            (0..NX * NY)
                .map(|q| {
                    let [x, y] = spot(q % NX, q / NX);
                    let home = [30.0 * (t * 1.9).sin(), 74.0];
                    let mut c = 0.004 * ((x - home[0]).powi(2) * 0.3 + (y - home[1]).powi(2));
                    for p in &near {
                        let d = ((p[0] - x).powi(2) + (p[2] - y).powi(2)).sqrt();
                        c += if d < 8.0 { 900.0 * (8.0 - d) } else { 0.0 } + 90.0 / (d * d + 30.0);
                    }
                    c
                })
                .collect()
        });
        let mut best = cost.clone();
        for k in (0..n - 1).rev() {
            for q in 0..NX * NY {
                let (i, j) = ((q % NX) as i32, (q / NX) as i32);
                let mut m = f32::MAX;
                for dj in -2..=2 {
                    for di in -2..=2 {
                        let (a, b) = (i + di, j + dj);
                        if a >= 0 && b >= 0 && a < NX as i32 && b < NY as i32 {
                            m = m.min(best[k + 1][b as usize * NX + a as usize] + 0.35 * (di * di + dj * dj) as f32);
                        }
                    }
                }
                best[k][q] = cost[k][q] + m;
            }
        }
        let mut at = (NX as i32 / 2, 20i32);
        let mut raw = vec![];
        for k in 0..n {
            raw.push(spot(at.0 as usize, at.1 as usize));
            if k + 1 < n {
                let mut m = (f32::MAX, at);
                for dj in -2..=2 {
                    for di in -2..=2 {
                        let (a, b) = (at.0 + di, at.1 + dj);
                        if a >= 0 && b >= 0 && a < NX as i32 && b < NY as i32 {
                            let c = best[k + 1][b as usize * NX + a as usize] + 0.35 * (di * di + dj * dj) as f32;
                            if c < m.0 {
                                m = (c, (a, b));
                            }
                        }
                    }
                }
                at = m.1;
            }
        }
        self.path = (0..n)
            .map(|k| {
                let mut s = [0.0f32; 3];
                for d in -2i32..=2 {
                    let w = [1.0, 2.0, 3.0, 2.0, 1.0][(d + 2) as usize];
                    let p = raw[(k as i32 + d).clamp(0, n as i32 - 1) as usize];
                    s = [s[0] + p[0] * w, s[1] + p[1] * w, s[2] + w];
                }
                [s[0] / s[2], s[1] / s[2]]
            })
            .collect();
    }

    pub fn hero(&self, t: f32) -> C3 {
        let x = ((t - 42.0) * 30.0).clamp(0.0, self.path.len() as f32 - 1.001);
        let (i, u) = (x as usize, x.fract());
        let (a, b) = (self.path[i], self.path[i + 1]);
        let k = sm(LIFT - 0.2, LIFT + 1.6, t);
        let p = [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u];
        let s = t - LIFT;
        let wide = [44.0 * (s * 1.7).sin() + 14.0 * (s * 3.9).sin(), 64.0 - 60.0 * sm(52.6, 54.2, t)];
        let up = (46.0 + 16.0 * (s * 2.1 + 0.6).sin() * sm(LIFT + 1.0, LIFT + 2.0, t)) * lift(t);
        let y = 74.0 + 60.0 * (1.0 - sm(41.6, 42.6, t));
        [p[0] + (wide[0] - p[0]) * k, up, (p[1] + (wide[1] - p[1]) * k).max(if t < 42.6 { y } else { -200.0 })]
    }

    pub fn flat(&self, t: f32) -> Vec<u8> {
        let mut c = vec![1u8; W * H];
        let s = scroll(t) as i32;
        let set = |c: &mut Vec<u8>, x: i32, y: i32, v: u8| {
            if x >= 0 && y >= 0 && x < W as i32 && y < H as i32 {
                c[y as usize * W + x as usize] = v;
            }
        };
        let mut all = vec![];
        for j in (-s).div_euclid(CELL) - 1..=(H as i32 - s).div_euclid(CELL) {
            for i in -1..=(W as i32 / CELL) {
                lots(i, j, &mut all);
            }
        }
        for l in &all {
            for y in l.lo[1]..l.hi[1] {
                for x in l.lo[0]..l.hi[0] {
                    set(&mut c, x, y + s, roof(l, x - l.lo[0], y - l.lo[1]));
                }
            }
        }
        for k in 0..60u32 {
            let col = (hash(k + 900) * 11.0) as i32 * CELL + 2 + (k % 2) as i32 * 3;
            let v = if k % 2 == 0 { 70.0 } else { -50.0 };
            let y = (hash(k + 990) * 400.0 + v * t + s as f32).rem_euclid(400.0) as i32 - 90;
            set(&mut c, col, y, if k % 2 == 0 { 14 } else { 11 });
            set(&mut c, col, y + 1, if k % 2 == 0 { 15 } else { 20 });
        }
        for k in 0..4 {
            let age = t - FIRE - 0.125 * k as f32;
            if age > -9.0 {}
        }
        let b = boss(t);
        let (bx, by, r) = (b[0].round() as i32 + 192, b[2].round() as i32 + 108, size(t));
        let h = self.hero(t);
        let look = unit([h[0] - b[0], h[2] - b[2], 0.0]);
        let shade = sm(41.9, 42.6, t);
        let turn = tick(t);
        for y in -40i32..=40 {
            for x in -40i32..=40 {
                let (fx, fy) = (x as f32, y as f32);
                let d2 = fx * fx + fy * fy;
                if d2 <= r * r {
                    let z = (r * r - d2).sqrt();
                    let v = if shade < bayer(x, y) {
                        13
                    } else {
                        skin(fx, fy, z, r, bayer(x, y), [look[0] * r * 0.16, look[1] * r * 0.16])
                    };
                    set(&mut c, bx + x, by + y, v);
                } else if r > 14.0 && tooth(fx, fy, r, turn) {
                    set(&mut c, bx + x, by + y, if bayer(x, y) < 0.5 - fy * 0.012 { 10 } else { 20 });
                }
            }
        }
        for s in &self.shots {
            if let Some(p) = s.at(t) {
                let (x, y) = (p[0].round() as i32 + 192, p[2].round() as i32 + 108);
                let n = if s.big { 3 } else { 2 };
                for j in -n..=n {
                    for i in -n..=n {
                        let d = i * i + j * j;
                        let (o, w) = if s.big { (11, 4) } else { (6, 1) };
                        if d <= o {
                            set(
                                &mut c,
                                x + i,
                                y + j,
                                if d <= w {
                                    13
                                } else if s.big && d <= 6 {
                                    s.hue + 1
                                } else {
                                    s.hue
                                },
                            );
                        }
                    }
                }
            }
        }
        for k in 0..60 {
            let t0 = 42.75 + k as f32 * 0.125;
            let a = t - t0;
            if a > 0.0 && t0 < LIFT {
                let q = self.hero(t0);
                let y = q[2] - 10.0 - 330.0 * a;
                if y > b[2] + r * 0.6 {
                    for dx in [-4, 4] {
                        for dy in 0..7 {
                            set(
                                &mut c,
                                q[0].round() as i32 + 192 + dx,
                                y as i32 + 108 + dy,
                                if dy < 3 { 13 } else { 12 },
                            );
                        }
                    }
                }
            }
        }
        let (hx, hy) = (h[0].round() as i32 + 192, h[2].round() as i32 + 108);
        for (j, row) in SHIP[((t * 8.0) as usize) % 2].iter().enumerate() {
            for (i, v) in row.bytes().enumerate() {
                let v = match v {
                    b'#' => 13,
                    b'+' => 5,
                    b'o' => 14,
                    _ => continue,
                };
                set(&mut c, hx + i as i32 - 8, hy + j as i32 - 5, v);
            }
        }
        let text = |c: &mut Vec<u8>, s: &str, x: i32, y: i32, k: i32, v: u8| {
            for (n, ch) in s.chars().enumerate() {
                if let Some((_, g)) = FONT.iter().find(|g| g.0 == ch) {
                    for (pass, col) in [(1, 0u8), (0, v)] {
                        for j in 0..5 * k {
                            for i in 0..5 * k {
                                if g[(j / k) as usize] >> (4 - i / k) & 1 == 1 {
                                    set(c, x + n as i32 * 6 * k + i + pass, y + j + pass, col);
                                }
                            }
                        }
                    }
                }
            }
        };
        if t < LIFT {
            let score =
                (((t - 42.75).max(0.0) * 8.0).floor() * 1370.0 + ((t - 45.0).max(0.0) * 30.0).floor() * 250.0) as u32;
            text(&mut c, "SCORE", 8, 7, 1, 8);
            text(&mut c, &format!("{score:07}"), 8, 15, 1, 13);
            text(&mut c, "STAGE 4", 334, 7, 1, 8);
            if t > 42.75 {
                let hp = 1.0 - (t - 42.75) / 14.0;
                for x in 0..160 {
                    let on = (x as f32) < 160.0 * hp;
                    for y in 0..3 {
                        set(&mut c, 112 + x, 8 + y, if on { [11, 10, 14][y as usize] } else { 15 });
                    }
                }
            }
            if (42.0..43.0).contains(&t) && ((t * 8.0) as i32) % 2 == 0 {
                text(&mut c, "READY!", 192 - 35, 112, 2, 11);
            }
            for k in 0..3 {
                for (x, y) in [(2, 0), (1, 1), (2, 1), (3, 1), (0, 2), (1, 2), (2, 2), (3, 2), (4, 2), (2, 3)] {
                    set(&mut c, 8 + k * 8 + x, 204 + y, 13);
                }
            }
        }
        c
    }

    pub fn screen(&self, t: f32, w: usize, h: usize) -> Vec<C3> {
        let c = self.flat(t);
        let pal: Vec<C3> = PAL.iter().map(|p| srgb(*p)).collect();
        (0..w * h).map(|k| pal[c[(k / w) * H / h * W + (k % w) * W / w] as usize]).collect()
    }

    pub fn camera(&self, t: f32) -> Cam {
        let el =
            track(&[[LIFT, 90.0], [49.4, 58.0], [50.4, 13.0], [51.6, 9.0], [52.8, 16.0], [53.8, 7.0], [55.0, 2.0]], t)
                .to_radians();
        let az =
            track(&[[LIFT, 0.0], [49.4, -4.0], [50.6, -26.0], [52.0, 30.0], [53.4, 8.0], [54.4, 0.0]], t).to_radians();
        let far = track(
            &[
                [LIFT, 403.06],
                [49.4, 330.0],
                [50.4, 200.0],
                [52.0, 175.0],
                [53.2, 150.0],
                [54.0, 118.0],
                [54.6, 82.0],
                [55.0, 60.0],
            ],
            t,
        );
        let fov = track(&[[LIFT, 30.0], [50.4, 46.0], [52.0, 56.0], [54.0, 50.0], [55.0, 44.0]], t);
        let b = boss(t);
        let k = sm(52.8, 54.0, t);
        let h = self.hero(t);
        let mid = [h[0] * 0.35 + b[0] * 0.2, 46.0, -6.0];
        let at = mix(mul(mix(mid, b, k), lift(t)), [0.0; 3], 1.0 - lift(t));
        let d = [el.cos() * az.sin(), el.sin(), el.cos() * az.cos()];
        let shake = if t > CRACK { 2.2 * (-(t - CRACK) * 4.0).exp() } else { 0.0 };
        let eye = add(add(at, mul(d, far)), [shake * (t * 83.0).sin(), shake * (t * 71.0).cos(), 0.0]);
        let mut c = Cam::look(eye, add(eye, mul(d, -1.0)), 0.0, fov);
        if el > 1.55 {
            c = Cam { x: [1.0, 0.0, 0.0], y: [0.0, 0.0, -1.0], z: [0.0, -1.0, 0.0], ..c };
        }
        let r = track(&[[LIFT, 0.0], [50.0, 0.12], [51.2, -0.16], [52.6, 0.14], [54.0, 0.0]], t);
        let (s, k) = r.sin_cos();
        let (x, y) = (c.x, c.y);
        c.x = add(mul(x, k), mul(y, s));
        c.y = sub(mul(y, k), mul(x, s));
        let m = sm(53.7, 54.5, t);
        if m > 0.0 {
            let g = crate::clock::camera(t);
            let pos =
                add(mix(c.pos, add(b, mul(g.pos, GEAR)), m), mul([(t * 83.0).sin(), (t * 71.0).cos(), 0.0], shake));
            let ahead = unit(mix(c.z, g.z, m));
            return Cam {
                tan: c.tan + (g.tan - c.tan) * m,
                ..Cam::aim(pos, add(pos, ahead), unit(mix(c.y, g.y, m)), 40.0)
            };
        }
        c
    }

    fn world(&self, t: f32, clock: &crate::clock::Clock) -> Scene {
        let up = lift(t);
        let mut s = Scene::default();
        for i in 0..24u8 {
            s.mats.push(Mat {
                base: rgb(i),
                glow: mul(rgb(i), 0.9 - 0.6 * up),
                rough: 0.35,
                coat: 0.5,
                bevel: 0.10,
                ..Mat::default()
            });
        }
        s.mats.push(Mat {
            base: [1.0; 3],
            glow: [1.0; 3],
            rough: 0.3,
            coat: 0.8,
            paint: 1,
            bevel: 0.2,
            ..Mat::default()
        });
        s.mats.push(Mat { base: [1.0; 3], glow: [1.0; 3], rough: 0.35, coat: 0.5, ..Mat::default() });
        s.mats.push(Mat { base: rgb(1), glow: mul(rgb(1), 0.9 - 0.6 * up), rough: 0.12, coat: 1.0, ..Mat::default() });
        s.mats.push(Mat { base: [0.95; 3], glow: [0.80, 0.78, 0.74], rough: 0.5, ..Mat::default() });
        s.groups.push((self.orb.clone(), 0, f32::MAX));
        s.groups.push((self.ball.clone(), 0, f32::MAX));
        s.groups.push((self.wheel.clone(), 0, f32::MAX));
        s.prims.push(Prim::new(Kind::Cube, 26, [0.0, -1.0, 0.0], EYE, [9000.0, 1.0, 9000.0]));
        let sc = scroll(t);
        let mut all = vec![];
        let deep = 6 + (up * 34.0) as i32;
        let base = (-sc).div_euclid(CELL as f32) as i32;
        for j in base - deep..=base + 8 {
            let half = 6 + ((base - j).max(0) as f32 * 0.9 * up) as i32;
            for i in 5 - half..=5 + half {
                lots(i, j, &mut all);
            }
        }
        for l in &all {
            let h = l.h * up * (1.0 - sm(CRACK + 0.05, CRACK + 0.8, t)) * 0.5 + 0.02;
            let (w, d) = ((l.hi[0] - l.lo[0]) as f32 * 0.5, (l.hi[1] - l.lo[1]) as f32 * 0.5);
            let p = [l.lo[0] as f32 + w - 192.0, h, l.lo[1] as f32 + d + sc - 108.0];
            s.prims.push(
                Prim::new(Kind::Cube, 24, p, EYE, [w, h, d]).tag([l.key as f32, up, w * 2.0, d * 2.0]).tint([
                    f32::from_bits(l.key | 0x3f80_0000 & 0),
                    1.0,
                    1.0,
                ]),
            );
        }
        for (k, l) in all.iter().enumerate() {
            let n = s.prims.len() - all.len() + k;
            s.prims[n].tint = [1.0; 3];
            s.prims[n].tag = [hash(l.key), up, (l.hi[0] - l.lo[0]) as f32, (l.hi[1] - l.lo[1]) as f32];
        }
        let b = boss(t);
        let face = turn(spin([0.0, 1.0, 0.0], 0.1 * (t * 1.3).sin()), spin([1.0, 0.0, 0.0], -PI / 2.0 * (1.0 - up)));
        let flip = turn(face, spin([1.0, 0.0, 0.0], PI));
        let flip = turn(flip, spin([0.0, 0.0, 1.0], PI));
        let flip = [
            [flip[0][0], flip[0][1], flip[0][2]],
            [flip[1][0], flip[1][1], flip[1][2]],
            [flip[2][0], flip[2][1], flip[2][2]],
        ];
        let flip = turn(flip, spin([0.0, 1.0, 0.0], PI));
        let burst = t - CRACK;
        if burst < 0.0 {
            s.prims.push(Prim::new(Kind::Group(0), 25, b, turn(flip, spin([0.0, 0.0, 1.0], PI)), [1.0; 3]));
        } else {
            s.groups.push((Arc::new(clock.scene(t, false)), 0, f32::MAX));
            s.prims.push(Prim::new(Kind::Group(3), 25, b, EYE, [GEAR; 3]));
            for (k, p) in self.orb.prims.iter().enumerate() {
                let q = p.spot();
                let n = unit(q);
                let k = k as u32;
                let v = 60.0 + 190.0 * hash(k);
                let e = 1.0 - (-burst * 1.6).exp();
                let a = burst * 9.0 * (hash(k + 50_000) - 0.5);
                let at = add(
                    mul(q, 1.0),
                    mul(
                        add(n, [0.5 * (hash(k + 1) - 0.5), 0.5 * (hash(k + 2) - 0.5), 0.5 * (hash(k + 3) - 0.5)]),
                        v * e,
                    ),
                );
                let at = apply(turn(flip, spin([0.0, 0.0, 1.0], PI)), at);
                s.prims.push(Prim::new(
                    Kind::Cube,
                    p.mat,
                    add(add(b, at), [0.0, -40.0 * burst * burst, 0.0]),
                    spin([hash(k + 7) - 0.5, hash(k + 8) - 0.5, 0.3], a),
                    [0.5; 3],
                ));
            }
        }
        s.prims.push(Prim::new(
            Kind::Group(2),
            25,
            b,
            turn(turn(flip, spin([0.0, 0.0, 1.0], PI)), spin([0.0, 0.0, 1.0], tick(t))),
            [1.0 + 2.0 * sm(0.0, 0.7, burst); 3],
        ));
        for q in &self.shots {
            if let Some(p) = q.at(t) {
                if p[1] > -3.0 && p[2] < 260.0 && p[0].abs() < 330.0 && p[1] < 330.0 {
                    let k = if q.big { 1.35 } else { 1.0 };
                    let fade = (1.0 - sm(0.0, 0.5, burst)).max(0.0);
                    if fade > 0.0 {
                        s.prims.push(
                            Prim::new(Kind::Group(1), 25, [p[0], p[1] + 2.0 * (1.0 - up), p[2]], EYE, [k * fade; 3])
                                .tint(mul(rgb(q.hue), 1.3)),
                        );
                    }
                }
            }
        }
        let h = self.hero(t);
        let flap = (t * TAU * 1.0).sin();
        let v = self.crane.flying(0.1 + 0.55 * flap, -0.4 * (t * TAU - 0.9).sin());
        s.meshes.push(Arc::new(Mesh::new(&v, &self.crane.tris)));
        let e = 0.02;
        let (a, c) = (self.hero(t - e), self.hero(t + e));
        let bank = ((c[0] - a[0]) / (2.0 * e) * 0.006).clamp(-0.6, 0.6);
        let f = unit([(c[0] - a[0]) / (2.0 * e) * 0.004, (c[1] - a[1]) / (2.0 * e) * 0.004, -1.0]);
        let side = unit(cross(f, [bank.sin(), bank.cos(), 0.0]));
        let top = cross(side, f);
        s.prims.push(Prim::new(Kind::Mesh(0), 27, h, basis(f, side, top), [21.0; 3]));
        s.ready()
    }

    pub fn shoot(&self, t: f32, f: &mut Frame, spp: usize, clock: &crate::clock::Clock) {
        for i in 0..spp {
            let at = t + ((i as f32 + 0.5) / spp as f32 - 0.5) * 0.5 / 30.0;
            let scene = self.world(at, clock);
            let up = lift(at);
            let cam = self.camera(at);
            let gold = sm(CRACK, CRACK + 1.2, at);
            let b = boss(at);
            let lamp = &crate::clock::KEYS[0];
            let keys = [
                Key {
                    at: [-260.0, 520.0, 260.0],
                    size: 90.0,
                    glow: mul([2.6 * up, 2.5 * up, 3.4 * up], 1.0 - 0.8 * gold),
                },
                Key { at: add(b, mul(lamp.at, GEAR)), size: lamp.size * GEAR, glow: mul(lamp.glow, gold) },
            ];
            let sky = move |d: V, blur: F| heaven(d, blur, up, gold);
            let sc = scroll(at);
            let eye = cam.pos;
            let paint = move |id: u8, p: &Prim, l: V, _: V, m: M, s: &mut Surf| {
                if id > 1 {
                    return crate::clock::paint(id, p, l, m, s);
                }
                let one = F::s(1.0);
                let nil = F::s(0.0);
                let top = l.1.gt(F::s(0.985));
                let key = (p.tag[0] * 60000.0) as i32;
                let tone = 16 + (p.tag[0] * 977.0).fract().mul_add(3.0, 0.0) as u8;
                let _ = sc;
                let (u, v) = ((l.0 + one) * F::s(p.tag[2] * 0.5), (l.2 + one) * F::s(p.tag[3] * 0.5));
                let rim = u.lt(one) | v.lt(one);
                let lo = u.gt(F::s(p.tag[2] - 1.0)) | v.gt(F::s(p.tag[3] - 1.0));
                let roof = lo.selv(V::s(rgb(0)), rim.selv(V::s(rgb(tone + 1)), V::s(rgb(tone))));
                let y = s.p.1;
                let side = l.0.abs().gt(F::s(0.985));
                let a = side.sel(v, u);
                let (cu, cv) = ((a * F::s(1.0 / 4.0)).floor(), (y * F::s(1.0 / 4.0)).floor());
                let (fu, fv) = (a - cu * F::s(4.0), y - cv * F::s(4.0));
                let h = (cu.to_i() * I::s(0x1656_67b1)
                    + cv.to_i() * I::s(0x27d4_eb2f)
                    + I::s(key)
                    + side.seli(I::s(77), I::s(0)))
                .hash()
                .unit();
                let lit = h.lt(F::s(0.34)) & fu.gt(one) & fv.gt(one) & (fu.lt(F::s(3.0))) & (fv.lt(F::s(3.4)));
                let c = h.lt(F::s(0.07)).selv(V::s(rgb(8)), h.lt(F::s(0.13)).selv(V::s(rgb(6)), V::s(rgb(10))));
                let wall = V::s(rgb(17));
                let base = top.selv(roof, wall);
                s.base = m.selv(base, s.base);
                let gone = one.mix(((s.p - V::s(eye)).len() * F::s(-1.0 / 420.0)).exp(), F::s(p.tag[1]));
                let glow = top.selv(roof * F::s(0.9 - 0.6 * p.tag[1]), lit.selv(c * F::s(0.85), wall * F::s(0.15)))
                    * gone
                    + V::s([0.30, 0.045, 0.22]) * (one - gone);
                s.glow = m.selv(glow, s.glow);
                let _ = nil;
            };
            let st = Studio { scene: &scene, keys: &keys, sky: &sky, paint: &paint, deep: 3, gloss: 0.5 };
            f.pass(i, 1.0 / spp as f32, (t * 997.0) as u32, |x, y, r| {
                let (u, v) = r.two();
                let (o, d) = cam.ray(x, y, u, v);
                let c = st.light(o, d, r);
                let _ = o;
                c
            });
        }
    }
}

pub fn mosaic(img: &[C3], w: usize, h: usize, cells: usize) -> Vec<C3> {
    let b = (w / cells).max(1);
    let (nx, ny) = (w.div_ceil(b), h.div_ceil(b));
    let mut acc = vec![[0f32; 4]; nx * ny];
    for y in 0..h {
        for x in 0..w {
            let q = &mut acc[y / b * nx + x / b];
            let c = img[y * w + x];
            *q = [q[0] + c[0], q[1] + c[1], q[2] + c[2], q[3] + 1.0];
        }
    }
    (0..w * h)
        .map(|k| {
            let q = acc[(k / w) / b * nx + (k % w) / b];
            [q[0] / q[3], q[1] / q[3], q[2] / q[3]]
        })
        .collect()
}

fn heaven(d: V, blur: F, up: f32, gold: f32) -> V {
    let one = F::s(1.0);
    let nil = F::s(0.0);
    let n = F::s(26.0);
    let h = d.1.max(nil) * n;
    let (px, py) = ((d.0.atan2(-d.2) * F::s(150.0)).floor(), (d.1 * F::s(150.0)).floor());
    let dith = ((px + py).to_i() & I::s(1)).to_f() * F::s(0.5);
    let step = (h.floor() + (h.fract() + dith).gt(one).sel(one, nil)) / n;
    let c = V::s([0.50, 0.07, 0.34])
        .mix(V::s([0.10, 0.035, 0.24]), step.sstep(0.0, 0.22))
        .mix(V::s([0.012, 0.010, 0.05]), step.sstep(0.16, 0.6));
    let hs = (px.to_i() * I::s(0x1656_67b1) + py.to_i() * I::s(0x27d4_eb2f)).hash().unit();
    let c = c + V::s([0.7, 0.75, 0.9]) * (hs.gt(F::s(0.9955)) & d.1.gt(F::s(0.07))).sel(one, nil);
    let c = c * F::s(up);
    if gold > 0.0 { c.mix(crate::clock::sky(d, blur), F::s(gold)) } else { c }
}
