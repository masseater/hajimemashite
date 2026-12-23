use crate::scene::*;
use crate::shape::*;
use crate::shoot::*;
use crate::wide::*;
use std::f32::consts::{PI, TAU};

const PITCH: f32 = 0.16;
pub const JAM: f32 = 65.5;
pub const BACK: f32 = 66.5;

struct Wheel {
    n: usize,
    at: [f32; 2],
    z: f32,
    from: Option<(usize, bool)>,
    mat: u16,
    plate: u16,
}

pub struct Clock {
    plates: Vec<Plate>,
    wheels: Vec<Wheel>,
}

const GOLD: u16 = 0;
const STEEL: u16 = 1;
const BLUE: u16 = 2;
const RUBY: u16 = 3;
const BASE: u16 = 4;
const COCK: u16 = 5;
const FACE: u16 = 6;
const RED: u16 = 7;
const ROSE: u16 = 8;
pub const PORT: u16 = 9;

pub fn mats() -> Vec<Mat> {
    let m = |base: C3, rough: f32, metal: f32, bevel: f32, paint: u8| Mat {
        base,
        side: mul(base, 0.9),
        rough,
        metal,
        bevel,
        paint,
        coat: 0.0,
        line: -1.0,
        glow: [0.0; 3],
    };
    let mut v = vec![
        m([1.0, 0.70, 0.27], 0.17, 1.0, 0.012, 11),
        m([0.80, 0.83, 0.88], 0.14, 1.0, 0.012, 11),
        m([0.06, 0.13, 0.58], 0.15, 1.0, 0.03, 0),
        m([0.62, 0.012, 0.045], 0.05, 0.0, 0.0, 0),
        m([0.70, 0.72, 0.76], 0.26, 1.0, 0.0, 12),
        m([0.86, 0.87, 0.90], 0.20, 1.0, 0.03, 13),
        m([0.93, 0.91, 0.86], 0.20, 0.0, 0.004, 14),
        m([0.85, 0.02, 0.03], 0.25, 0.0, 0.03, 0),
        m([1.0, 0.52, 0.36], 0.16, 1.0, 0.012, 11),
        m([0.0; 3], 0.5, 0.0, 0.0, 0),
    ];
    v[3].coat = 1.0;
    v[3].glow = [0.10, 0.0, 0.006];
    v[6].coat = 0.9;
    v[7].coat = 0.8;
    v
}

fn gear(n: usize, spokes: usize, swirl: f32) -> impl Fn(f32, f32) -> bool + Sync + Send {
    let tip = n as f32 * PITCH * 0.5 + PITCH;
    move |x, y| {
        let (r, a) = ((x * x + y * y).sqrt() * tip * 1.03, y.atan2(x));
        let root = tip - 2.25 * PITCH;
        if r > tip {
            return false;
        }
        if r > root {
            let u = (n as f32 * a / TAU + 0.5).rem_euclid(1.0) - 0.5;
            let k = (r - root) / (tip - root);
            return u.abs() < 0.31 - 0.20 * k - 0.05 * k * k;
        }
        let (rim, hub) = (root - (0.30f32).max(root * 0.10), (root * 0.24).max(0.42));
        if r > rim || r < hub {
            return true;
        }
        let k = (r - hub) / (rim - hub);
        let w = (0.13 + 0.05 * root * 0.3) * (1.0 + 1.6 * (2.0 * k - 1.0).powi(4));
        let s = spokes as f32;
        let u = ((a + swirl * k) * s / TAU).rem_euclid(1.0) - 0.5;
        (u * TAU / s).abs() * r < w
    }
}

fn capsule(x: f32, y: f32, a: [f32; 2], b: [f32; 2], ra: f32, rb: f32) -> bool {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let t = (((x - a[0]) * dx + (y - a[1]) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    let (qx, qy) = (x - a[0] - dx * t, y - a[1] - dy * t);
    (qx * qx + qy * qy).sqrt() < ra + (rb - ra) * t
}

pub fn phase(t: f32) -> f32 {
    let step = |t: f32| {
        let b = t * 2.0 + 0.001;
        let u = b.fract();
        b.floor() - (-u * 13.0).exp() * (u * 34.0).cos()
    };
    if t < JAM {
        step(t)
    } else if t < BACK {
        let u = t - JAM;
        let hit = |t0: f32| {
            if u > t0 { (-(u - t0) * 11.0).exp() * ((u - t0) * 58.0).sin() * 0.42 } else { 0.0 }
        };
        JAM * 2.0 - 1.0 + (hit(0.0) + hit(0.5)).max(-0.05)
    } else {
        let u = t - BACK;
        JAM * 2.0 - 1.0 - 9.0 * u * u - 26.0 * u.powi(3)
    }
}

const BALANCE: [f32; 2] = [5.3, -1.9];

impl Clock {
    pub fn new() -> Clock {
        let mut wheels: Vec<Wheel> = vec![];
        let mut put = |n: usize, z: f32, mat: u16, from: Option<(usize, bool)>, turn: f32| {
            let at = match from {
                None => [-4.4, 2.6],
                Some((k, true)) => wheels[k].at,
                Some((k, false)) => {
                    let d = (n + wheels[k].n) as f32 * PITCH * 0.5;
                    let a = turn.to_radians();
                    [wheels[k].at[0] + d * a.cos(), wheels[k].at[1] + d * a.sin()]
                }
            };
            wheels.push(Wheel { n, at, z, from, mat, plate: wheels.len() as u16 });
            wheels.len() - 1
        };
        let g1 = put(50, 0.55, GOLD, None, 0.0);
        let g2 = put(24, 0.55, ROSE, Some((g1, false)), -20.0);
        let g3 = put(36, 0.55, GOLD, Some((g2, false)), 55.0);
        let g4 = put(18, 0.55, STEEL, Some((g3, false)), -35.0);
        let g5 = put(30, 0.55, GOLD, Some((g2, false)), -75.0);
        let g6 = put(40, 0.55, ROSE, Some((g5, false)), 195.0);
        let h1 = put(22, 1.30, STEEL, Some((g1, true)), 0.0);
        let h2 = put(30, 1.30, ROSE, Some((h1, false)), 66.0);
        let h3 = put(16, 1.30, STEEL, Some((g5, true)), 0.0);
        let h4 = put(34, 1.30, GOLD, Some((h3, false)), -32.0);
        let h5 = put(20, 1.30, GOLD, Some((g6, true)), 0.0);
        let _ =
            (g4, h2, h4, put(26, 1.30, STEEL, Some((h5, false)), 178.0), put(14, 1.30, GOLD, Some((g3, true)), 0.0));
        type Cut = Box<dyn Fn(f32, f32) -> bool + Sync + Send>;
        let mut list: Vec<(usize, Cut)> = wheels
            .iter()
            .map(|w| {
                let s = [5, 3, 4, 3, 5, 6, 3, 5, 3, 4, 3, 4, 3][w.plate as usize % 13];
                (
                    if w.n > 30 { 512 } else { 320 },
                    Box::new(gear(w.n, s, if w.plate % 3 == 0 { 0.5 } else { 0.0 })) as Cut,
                )
            })
            .collect();
        let base = list.len();
        let mut more = |n: usize, f: Cut| {
            list.push((n, f));
        };
        more(256, Box::new(|x, y| x * x + y * y < 0.96));
        more(256, Box::new(|x, y| x * x + y * y < 0.96 && y.abs() > 0.17));
        more(256, Box::new(|x, y| (0.30..0.96).contains(&(x * x + y * y))));
        more(768, Box::new(|x, y| (0.845f32 * 0.845..0.995 * 0.995).contains(&(x * x + y * y))));
        more(
            512,
            Box::new(|x, y| {
                let (r, a) = ((x * x + y * y).sqrt(), y.atan2(x));
                let arm = ((a * 3.0 / TAU).rem_euclid(1.0) - 0.5).abs() * TAU / 3.0 * r < 0.045 + 0.03 * r;
                let nut = r > 0.88 && r < 0.985 && ((a * 12.0 / TAU).rem_euclid(1.0) - 0.5).abs() < 0.07;
                (0.78..0.90).contains(&r) || (r < 0.8 && arm) || r < 0.13 || nut
            }),
        );
        more(
            768,
            Box::new(|x, y| {
                let (r, a) = ((x * x + y * y).sqrt(), y.atan2(x));
                if !(0.12..0.95).contains(&r) {
                    return false;
                }
                let k = (r / 0.075 - a / TAU).rem_euclid(1.0) - 0.5;
                (k * 0.075).abs() < 0.0085
            }),
        );
        more(
            512,
            Box::new(|x, y| {
                let r = (x * x + y * y).sqrt();
                let k = (y / 0.93).clamp(0.0, 1.0);
                r < 0.075
                    || (y > 0.0 && y < 0.93 && x.abs() < 0.012 + 0.05 * (k * PI).sin().powf(1.4) * (1.0 - k * 0.35))
            }),
        );
        more(
            512,
            Box::new(|x, y| {
                let r = (x * x + y * y).sqrt();
                let q = (x * x + (y + 0.24) * (y + 0.24)).sqrt();
                r < 0.05
                    || (y > -0.24 && y < 0.97 && x.abs() < 0.011 - 0.006 * y.max(0.0))
                    || (0.035..0.06).contains(&q)
            }),
        );
        more(
            384,
            Box::new(|x, y| capsule(x, y, [-0.72, 0.0], [0.72, 0.0], 0.16, 0.26) && ((x - 0.72).powi(2) + y * y) > 0.0),
        );
        more(
            384,
            Box::new(|x, y| {
                let (r, a) = ((x * x + y * y).sqrt(), y.atan2(x));
                let u = (a * 15.0 / TAU).rem_euclid(1.0);
                let k = ((r - 0.70) / 0.28).max(0.0);
                (r < 0.98 && r > 0.70 && u > 0.45 * k + 0.1 && u < 0.62 + 0.0 * k)
                    || (0.60..0.72).contains(&r)
                    || r < 0.16
                    || (r < 0.62 && ((a * 4.0 / TAU).rem_euclid(1.0) - 0.5).abs() * TAU / 4.0 * r < 0.045)
            }),
        );
        more(768, Box::new(|x, y| (0.915f32 * 0.915..0.995 * 0.995).contains(&(x * x + y * y))));
        let _ = base;
        Clock { plates: cuts(list), wheels }
    }

    fn turns(&self, t: f32) -> Vec<f32> {
        let s = phase(t) * 0.5;
        let mut out: Vec<f32> = vec![];
        for w in &self.wheels {
            let a = match w.from {
                None => s / (w.n as f32 * PITCH * 0.5),
                Some((k, true)) => out[k],
                Some((k, false)) => {
                    let p = &self.wheels[k];
                    let f = (w.at[1] - p.at[1]).atan2(w.at[0] - p.at[0]);
                    let a = p.n as f32 * (f - out[k]) / TAU;
                    f + PI - TAU / w.n as f32 * (0.5 - a)
                }
            };
            out.push(a);
        }
        out
    }

    pub fn scene(&self, t: f32, port: bool) -> Scene {
        let mut s = Scene::default();
        s.mats = mats();
        s.plates = self.plates.clone();
        let base = self.wheels.len() as u16;
        let z = |a: f32| spin([0.0, 0.0, 1.0], a);
        let mut put = |k: u16, mat: u16, at: C3, a: f32, r: f32, h: f32| {
            s.prims.push(Prim::new(Kind::Plate(k), mat, at, z(a), [r, r, h]))
        };
        let (disc, screw, ring, face, wheel, coil, leaf, needle, arm, scape) =
            (base, base + 1, base + 2, base + 3, base + 4, base + 5, base + 6, base + 7, base + 8, base + 9);
        let ph = phase(t);
        if port {
            put(disc, PORT, [0.0, 0.0, 3.0], 0.0, 10.0, 0.1);
        } else {
            put(disc, BASE, [0.0, 0.0, -0.4], 0.0, 10.9, 0.4);
            for (w, a) in self.wheels.iter().zip(self.turns(t)) {
                let r = (w.n as f32 * PITCH * 0.5 + PITCH) * 1.03;
                put(w.plate, w.mat, [w.at[0], w.at[1], w.z], a, r, 0.13);
                put(disc, STEEL, [w.at[0], w.at[1], 1.0], 0.0, 0.17, 1.0);
            }
            let ends: Vec<[f32; 2]> =
                self.wheels.iter().filter(|w| !matches!(w.from, Some((_, true)))).map(|w| w.at).collect();
            for (k, p) in ends.iter().enumerate() {
                let r = (p[0] * p[0] + p[1] * p[1]).sqrt();
                let turn = p[1].atan2(p[0]) + [0.10f32, 0.0, 0.16, 0.10, -0.25, -0.12, 0.12, -0.16, 0.10][k];
                let q = [9.55 * turn.cos(), 9.55 * turn.sin()];
                let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
                let len = (dx * dx + dy * dy).sqrt();
                if r < 8.4 && k != 1 {
                    let half = len / 1.44;
                    s.prims.push(Prim::new(
                        Kind::Plate(arm),
                        COCK,
                        [(p[0] + q[0]) * 0.5, (p[1] + q[1]) * 0.5, 2.02],
                        z(dy.atan2(dx)),
                        [half, (1.6 + 0.12 * len).min(half), 0.15],
                    ));
                    let u = [p[0] + dx * 0.86, p[1] + dy * 0.86];
                    let mut put = |k: u16, mat: u16, at: C3, a: f32, r: f32, h: f32| {
                        s.prims.push(Prim::new(Kind::Plate(k), mat, at, z(a), [r, r, h]))
                    };
                    put(screw, BLUE, [u[0], u[1], 2.2], k as f32 * 1.3, 0.30, 0.07);
                    put(ring, GOLD, [p[0], p[1], 2.16], 0.0, 0.38, 0.05);
                    s.prims.push(Prim::new(Kind::Ball, RUBY, [p[0], p[1], 2.14], EYE, [0.24, 0.24, 0.09]));
                }
            }
            let mut put = |k: u16, mat: u16, at: C3, a: f32, r: f32, h: f32| {
                s.prims.push(Prim::new(Kind::Plate(k), mat, at, z(a), [r, r, h]))
            };
            let w4 = &self.wheels[3];
            put(scape, GOLD, [w4.at[0], w4.at[1], 1.3], -ph * 12f32.to_radians(), 1.5, 0.09);
            let live = if t < JAM { 1.0 } else { (-(t - JAM) * 9.0).exp() };
            let wave = 2.5 * (t * TAU).sin() * live + if t > BACK { ph * 0.8 } else { 0.0 };
            put(wheel, GOLD, [BALANCE[0], BALANCE[1], 2.72], wave, 2.75, 0.13);
            put(coil, BLUE, [BALANCE[0], BALANCE[1], 3.0], wave * 0.35, 1.45 * (1.0 + 0.045 * wave), 0.07);
            put(disc, STEEL, [BALANCE[0], BALANCE[1], 2.0], 0.0, 0.12, 1.25);
            put(ring, GOLD, [BALANCE[0], BALANCE[1], 3.26], 0.0, 0.30, 0.04);
            s.prims.push(Prim::new(Kind::Ball, RUBY, [BALANCE[0], BALANCE[1], 3.26], EYE, [0.20, 0.20, 0.09]));
            for k in 0..9 {
                let a = 0.32 + k as f32 * TAU / 9.0;
                s.prims.push(Prim::new(
                    Kind::Plate(screw),
                    BLUE,
                    [8.2 * a.cos(), 8.2 * a.sin(), 0.05],
                    z(k as f32),
                    [0.33, 0.33, 0.10],
                ));
            }
        }
        let fall = 1.0 - sm(62.3, 63.5, t).powf(0.7);
        if t < 62.3 {
            return s.ready();
        }
        let mut put = |k: u16, mat: u16, at: C3, a: f32, r: f32, h: f32| {
            s.prims.push(Prim::new(Kind::Plate(k), mat, add(at, [0.0, 0.0, 34.0 * fall]), z(a + 1.2 * fall), [r, r, h]))
        };
        put(scape + 1, GOLD, [0.0, 0.0, 3.45], 0.0, 11.5, 0.45);
        put(face, FACE, [0.0, 0.0, 3.6], 0.0, 10.6, 0.16);
        put(disc, STEEL, [0.0, 0.0, 2.4], 0.0, 0.20, 2.35);
        put(leaf, BLUE, [0.0, 0.0, 4.05], -(ph / 720.0 * TAU) - 5.35, 5.6, 0.07);
        put(leaf, BLUE, [0.0, 0.0, 4.30], -(ph / 60.0 * TAU) * 0.2 - 0.9, 8.4, 0.07);
        put(needle, RED, [0.0, 0.0, 4.55], -ph * TAU / 60.0, 8.9, 0.05);
        put(disc, GOLD, [0.0, 0.0, 4.65], 0.0, 0.26, 0.12);
        s.ready()
    }
}

#[inline(always)]
fn panel(d: V, blur: F, c: C3, half: [f32; 2], soft: f32) -> F {
    let z = unit(c);
    let x = unit(cross([0.0, 1.0, 0.0], z));
    let y = cross(z, x);
    let cos = d.dot(V::s(z));
    let w = cos.max(F::s(1e-3)).rcp();
    let (u, v) = (d.dot(V::s(x)) * w, d.dot(V::s(y)) * w);
    let one = F::s(1.0);
    let s = F::s(soft) + blur * F::s(1.5);
    let e = |a: F, h: f32| {
        let k = ((F::s(h) - a.abs() + s) / (s * F::s(2.0))).sat();
        k * k * (F::s(3.0) - k * F::s(2.0)) * (F::s(h) / (F::s(h) + blur * F::s(0.35)))
    };
    let sharp = cos.gt(F::s(0.05)).sel(e(u, half[0]) * e(v, half[1]), F::s(0.0));
    let wide = cos.max(F::s(0.0)) * F::s(4.0 * half[0] * half[1] / PI);
    let _ = one;
    blur.gt(F::s(4.0)).sel(wide, sharp)
}

pub fn sky(d: V, blur: F) -> V {
    let nil = F::s(0.0);
    let a = panel(d, blur, [-0.60, 0.62, 0.55], [0.42, 0.26], 0.10);
    let b = panel(d, blur, [0.85, 0.10, 0.55], [0.09, 0.75], 0.05);
    let c = panel(d, blur, [0.05, -0.80, 0.60], [0.75, 0.10], 0.08);
    let e = panel(d, blur, [0.20, 0.30, 0.90], [0.34, 0.24], 0.30);
    let up = (d.2 * F::s(0.5) + F::s(0.5)).sat();
    let mut s = V::s([0.030, 0.034, 0.055]) * (F::s(0.4) + up)
        + V::s([1.0, 0.93, 0.82]) * a * F::s(6.5)
        + V::s([0.62, 0.78, 1.0]) * b * F::s(5.0)
        + V::s([1.0, 0.62, 0.35]) * c * F::s(2.6)
        + V::s([1.0, 0.96, 0.92]) * e * F::s(1.5);
    let low = (nil - (d.2 - F::s(0.05)).abs() * F::s(5.0)).exp();
    s = s + V::s([0.20, 0.075, 0.03]) * low * F::s(0.55);
    let ang = d.0.atan2(d.1) * F::s(3.2);
    let (u, v) = (ang, d.2 * F::s(4.2));
    let (cu, cv) = (u.floor(), v.floor());
    let mut dots = V::s([0.0; 3]);
    for j in -1..=1 {
        for i in -1..=1 {
            let (gx, gy) = (cu + F::s(i as f32), cv + F::s(j as f32));
            let h = (gx.to_i() * I::s(0x1656_67b1) + gy.to_i() * I::s(0x27d4_eb2f) + I::s(91)).hash();
            let (h2, h3) = ((h + I::s(5)).hash().unit(), (h + I::s(9)).hash().unit());
            let (x, y) = (u - gx - h.unit(), v - gy - h2);
            let r = (x * x + y * y).sqrt();
            let e = (F::s(0.34) + h3 * F::s(0.16) - r) * F::s(16.0);
            let on = h3.lt(F::s(0.55)) & d.2.abs().lt(F::s(0.45));
            let ring = F::s(0.7) + r * F::s(0.9);
            dots = dots
                + V::s([1.0, 0.56, 0.24]).mix(V::s([0.45, 0.62, 1.0]), h2.sstep(0.62, 0.7))
                    * on.sel(e.sat() * ring * (F::s(0.03) + h3 * F::s(0.16)), nil);
        }
    }
    s + dots * (nil - blur * F::s(6.0)).exp()
}

pub const KEYS: [Key; 1] = [Key { at: [-9.0, 11.0, 16.0], size: 3.0, glow: [16.0, 15.0, 13.0] }];

pub fn paint(id: u8, p: &Prim, l: V, m: M, s: &mut Surf) {
    let one = F::s(1.0);
    let nil = F::s(0.0);
    let top = s.n.2.abs().gt(F::s(0.8)) & m;
    match id {
        11 => {
            let r = (l.0 * l.0 + l.1 * l.1).sqrt();
            let k = ((r * F::s(p.span() * 41.0)).sin() * F::s(0.085)) * r.max(F::s(1e-3)).rcp();
            s.n = top.selv(V(s.n.0 + l.0 * k, s.n.1 + l.1 * k, s.n.2), s.n);
        }
        12 => {
            let (x, y) = (l.0 * F::s(10.9 / 0.62), l.1 * F::s(10.9 / 0.62));
            let row = (y * F::s(1.1547)).round();
            let off = (row.to_i() & I::s(1)).to_f() * F::s(0.5);
            let (cx, cy) = ((x - off).round() + off, row * F::s(0.8660));
            let (dx, dy) = (x - cx, y - cy);
            let r = (dx * dx + dy * dy).sqrt();
            let k = ((r * F::s(32.0)).sin() * F::s(0.07) + F::s(0.10)) * r.max(F::s(1e-3)).rcp();
            s.n = top.selv(V(s.n.0 + dx * k, s.n.1 + dy * k, s.n.2), s.n);
        }
        13 => {
            let u = (l.0 * F::s(p.span()) + l.1 * F::s(0.8)) * F::s(1.35);
            let k = (u - u.floor() - F::s(0.5)) * F::s(0.30);
            s.n = top.selv(V(s.n.0 + k, s.n.1 + k * F::s(0.55), s.n.2), s.n);
        }
        14 => {
            let r = (l.0 * l.0 + l.1 * l.1).sqrt();
            let a = l.0.atan2(l.1) * F::s(1.0 / TAU);
            let near = |n: f32| {
                let u = a * F::s(n);
                (u - u.round()).abs() * F::s(TAU / n) * r
            };
            let five = near(12.0).lt(F::s(0.0125)) & r.gt(F::s(0.868)) & r.lt(F::s(0.955));
            let one_m = near(60.0).lt(F::s(0.0028)) & r.gt(F::s(0.925)) & r.lt(F::s(0.955));
            let track = (r - F::s(0.958)).abs().lt(F::s(0.0022)) | (r - F::s(0.862)).abs().lt(F::s(0.0016));
            s.base = ((five | one_m | track) & top).selv(V::s([0.012, 0.014, 0.03]), s.base);
        }
        _ => {}
    }
    s.n = s.n.norm();
    let _ = (one, nil);
}

pub fn camera(t: f32) -> Cam {
    let k = |v: &[[f32; 2]]| track(v, t);
    let pos = [
        k(&[
            [55.0, 0.0],
            [55.6, -1.5],
            [56.4, -5.2],
            [58.2, -2.6],
            [60.0, 2.2],
            [61.6, 8.2],
            [63.4, 2.0],
            [64.6, 0.0],
            [BACK, 0.0],
        ]),
        k(&[
            [55.0, 0.0],
            [55.6, -2.6],
            [56.4, -6.0],
            [58.2, -5.6],
            [60.0, -5.9],
            [61.6, -5.2],
            [63.4, -2.0],
            [64.6, 0.0],
            [BACK, 0.0],
        ]),
        k(&[
            [54.0, 51.0],
            [54.6, 36.0],
            [55.1, 22.0],
            [55.6, 11.0],
            [56.4, 3.7],
            [58.2, 2.9],
            [60.0, 4.2],
            [61.6, 6.4],
            [63.4, 22.0],
            [64.6, 31.0],
            [BACK, 32.0],
            [67.3, 30.0],
            [68.0, 8.0],
        ]),
    ];
    let at = [
        k(&[[55.0, 0.0], [55.6, -1.2], [56.4, -2.2], [58.2, 0.9], [60.0, 4.7], [61.6, 5.2], [63.4, 0.8], [64.6, 0.0]]),
        k(&[
            [55.0, 0.0],
            [55.6, -0.4],
            [56.4, -0.4],
            [58.2, -1.3],
            [60.0, -2.0],
            [61.6, -1.9],
            [63.4, -0.6],
            [64.6, 0.0],
        ]),
        k(&[[55.0, 0.0], [56.4, 0.7], [58.2, 1.1], [60.0, 2.7], [61.6, 2.7], [63.4, 1.0]]),
    ];
    let lean = k(&[[55.0, 0.0], [56.4, 1.0], [61.6, 0.85], [63.6, 0.0]]);
    let roll = k(&[[55.2, 0.0], [56.6, 0.10], [59.0, -0.06], [61.8, 0.16], [64.0, 0.0]]);
    let up = unit([roll, 1.0 - lean, lean]);
    let fov = k(&[[54.0, 44.0], [55.8, 44.0], [56.6, 38.0], [61.8, 36.0], [64.0, 44.0]]);
    let mut c = Cam::aim(pos, at, up, fov);
    let d = sub(at, pos);
    c.lens = k(&[[55.4, 0.0], [56.4, 0.10], [61.6, 0.12], [63.4, 0.0]]);
    c.focus = dot(d, c.z);
    c
}

impl Clock {
    pub fn shoot(&self, t: f32, f: &mut Frame, spp: usize, film: Option<&(Vec<C3>, usize, usize)>) {
        for i in 0..spp {
            let at = t + ((i as f32 + 0.5) / spp as f32 - 0.5) * 0.5 / 30.0;
            let scene = self.scene(at, film.is_some());
            let cam = camera(at);
            let rub = move |id: u8, p: &Prim, l: V, _: V, m: M, s: &mut Surf| paint(id, p, l, m, s);
            let st = Studio { scene: &scene, keys: &KEYS, sky: &sky, paint: &rub, deep: 4, gloss: 0.3 };
            let aspect = f.w as f32 / f.h as f32;
            f.pass(i, 1.0 / spp as f32, (t * 997.0) as u32, |x, y, r| {
                let (u, v) = r.two();
                let (o, d) = cam.ray(x, y, u, v);
                let c = st.light(o, d, r);
                let Some((img, w, h)) = film else {
                    return c;
                };
                let hit = scene.trace(o, d, F::s(FAR), M::ALL);
                let ids = hit.id[0].arr();
                let mut m = 0u16;
                for (k, id) in ids.iter().enumerate() {
                    if *id >= 0 && scene.prims[*id as usize].mat == PORT {
                        m |= 1 << k;
                    }
                }
                let (xs, ys) = (x.arr(), y.arr());
                let px: [C3; 16] = core::array::from_fn(|k| {
                    let i = ((xs[k] / aspect * 0.5 + 0.5) * *w as f32).clamp(0.0, *w as f32 - 1.0) as usize;
                    let j = ((0.5 - ys[k] * 0.5) * *h as f32).clamp(0.0, *h as f32 - 1.0) as usize;
                    img[j * w + i]
                });
                M(m).selv(V(F::from_fn(|k| px[k][0]), F::from_fn(|k| px[k][1]), F::from_fn(|k| px[k][2])), c)
            });
        }
    }
}
