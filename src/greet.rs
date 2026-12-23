use crate::glyph::Font;
use crate::post::srgb;
use crate::scene::*;
use crate::shoot::*;
use crate::wide::*;

pub const OPEN: f32 = 129.5;
pub const FALL: f32 = 130.36;
pub const LAND: f32 = 131.0;
pub const DROP: f32 = 139.0;
pub const NOTE: f32 = 140.0;
pub const STOP: f32 = 143.0;
pub const DARK: f32 = 145.5;
pub const GONE: f32 = 146.0;

const HEART: C3 = [0.0, 3.55, 0.0];
const FAR: f32 = 38.0;
const FOV: f32 = 18.0;
const BIG: f32 = 4.9;
const BEAD: f32 = 0.0875;
const DOT: f32 = 0.34;
const PULL: f32 = 17.0;
const FACE: f32 = 180.0;
const RED: u32 = 0xE60F12;
const HUES: [u32; 7] = [0xFFF8EC, 0xF6B22C, 0x1FA7C9, 0xFF7FA8, 0x14204F, 0x2FB59A, 0xFFD9C2];

struct Bead {
    cloud: C3,
    text: C3,
    hue: C3,
    letter: usize,
    wait: f32,
}

pub struct Greet {
    beads: Vec<Bead>,
    small: f32,
    dot: C3,
}

fn eye(az: f32, el: f32, far: f32, look: C3) -> Cam {
    let (a, e) = (az.to_radians(), el.to_radians());
    Cam::look(add(look, mul([e.cos() * a.sin(), e.sin(), e.cos() * a.cos()], far)), look, 0.0, FOV)
}

fn word(font: &Font, text: &str, size: f32, gap: f32) -> Vec<([f32; 2], usize)> {
    let n = text.chars().count();
    let mut out = vec![];
    for (k, c) in text.chars().enumerate() {
        let id = font.id(c);
        let cx = (k as f32 - (n as f32 - 1.0) * 0.5) * size * 0.98;
        let m = (0.6 * size / gap) as i32 + 1;
        for j in -m..=m {
            for i in -m..=m {
                let (u, v) = ((i as f32 + 0.5 * (j & 1) as f32) * gap, j as f32 * gap * 0.866);
                if u.abs() < 0.6 * size
                    && v.abs() < 0.6 * size
                    && font.at(id, u / (0.6 * size), -v / (0.6 * size)) < -0.22 * gap / size
                {
                    out.push(([cx + u, v], k));
                }
            }
        }
    }
    out
}

fn meet(o: C3, d: C3, p: C3, e: C3) -> (f32, f32, f32) {
    let w = sub(o, p);
    let (a, b, c, f, g) = (dot(d, d), dot(d, e), dot(e, e), dot(d, w), dot(e, w));
    let k = a * c - b * b;
    let (s, t) = ((b * g - c * f) / k, (a * g - b * f) / k);
    let q = sub(add(o, mul(d, s)), add(p, mul(e, t)));
    (s, t, dot(q, q).sqrt())
}

impl Greet {
    pub fn new(font: &Font) -> Greet {
        let gap = BEAD * 2.0;
        let (a, b) = (eye(0.0, 4.0, FAR, HEART), eye(90.0, 4.0, FAR, HEART));
        let rays = |c: &Cam, w: &str| -> Vec<C3> {
            word(font, w, BIG, gap)
                .iter()
                .map(|(p, _)| sub(add(add(HEART, mul(c.x, p[0])), mul(c.y, p[1])), c.pos))
                .collect()
        };
        let (ra, rb) = (rays(&a, "はじめ"), rays(&b, "まして"));
        let mut used = [vec![0u32; ra.len()], vec![0u32; rb.len()]];
        let mut cloud = vec![];
        let mut order: Vec<usize> = (0..ra.len()).collect();
        order.sort_by(|x, y| hash(*x as u32 * 7 + 1).total_cmp(&hash(*y as u32 * 7 + 1)));
        for i in order {
            let best = (0..rb.len())
                .map(|j| {
                    let (s, _, e) = meet(a.pos, ra[i], b.pos, rb[j]);
                    (j, s, used[1][j] as f32 * 2.0 + (e / gap).powi(2) * 9.0 + hash((i * 977 + j) as u32) * 0.8)
                })
                .min_by(|x, y| x.2.total_cmp(&y.2))
                .unwrap();
            used[0][i] += 1;
            used[1][best.0] += 1;
            cloud.push(add(a.pos, mul(ra[i], best.1)));
        }
        for j in 0..rb.len() {
            if used[1][j] == 0 {
                let best = (0..ra.len())
                    .map(|i| {
                        let (_, t, e) = meet(a.pos, ra[i], b.pos, rb[j]);
                        (i, t, used[0][i] as f32 * 2.0 + (e / gap).powi(2) * 9.0 + hash((i * 577 + j) as u32) * 0.8)
                    })
                    .min_by(|x, y| x.2.total_cmp(&y.2))
                    .unwrap();
                used[0][best.0] += 1;
                cloud.push(add(b.pos, mul(rb[j], best.1)));
            }
        }
        let size = 2.92;
        let (mut lo, mut hi) = (0.08f32, 0.30f32);
        for _ in 0..24 {
            let m = 0.5 * (lo + hi);
            if word(font, "はじめまして", size, m).len() > cloud.len() { lo = m } else { hi = m }
        }
        let small = hi;
        let text = word(font, "はじめまして", size, small);
        let low = text.iter().map(|(p, _)| p[1]).fold(9.0, f32::min);
        let side = eye(FACE, 0.0, FAR, HEART).x;
        let shift = -0.62;
        let mut goal: Vec<(C3, usize)> = text
            .iter()
            .map(|(p, k)| (add(mul(side, p[0] + shift), [0.0, p[1] - low + small * 0.5, 0.0]), *k))
            .collect();
        while goal.len() < cloud.len() {
            goal.push(goal[(hash(goal.len() as u32 * 3) * text.len() as f32) as usize]);
        }
        let across = |p: &C3| dot(*p, side);
        goal.sort_by(|x, y| across(&x.0).total_cmp(&across(&y.0)));
        cloud.sort_by(|x, y| across(x).total_cmp(&across(y)));
        let beads: Vec<Bead> = cloud
            .iter()
            .zip(&goal)
            .enumerate()
            .map(|(i, (c, (g, k)))| Bead {
                cloud: *c,
                text: *g,
                hue: srgb(HUES[(hash(i as u32 * 11 + 5) * 7.0) as usize % 7]),
                letter: *k,
                wait: 0.55 * hash(i as u32 * 13 + 2).powi(2),
            })
            .collect();
        let dot = add(mul(side, 3.0 * size * 0.98 + shift + 0.22), [0.0, DOT, 0.0]);
        eprintln!(
            "greeting: {} + {} targets, {} beads, {} in the line, bead {:.3} -> {:.3}",
            ra.len(),
            rb.len(),
            beads.len(),
            text.len(),
            BEAD,
            small * 0.5
        );
        Greet { beads, small: small * 0.5, dot }
    }

    pub fn camera(&self, t: f32) -> Cam {
        let az = track(
            &[
                [129.5, -92.0],
                [131.0, -86.0],
                [133.0, -38.0],
                [134.35, -0.8],
                [135.35, 0.8],
                [136.95, 89.2],
                [137.95, 90.8],
                [140.0, 176.5],
                [142.0, 179.0],
                [146.6, 182.0],
            ],
            t,
        );
        let el = track(
            &[
                [129.5, 1.5],
                [131.0, 3.0],
                [132.6, 13.0],
                [134.35, 4.05],
                [135.35, 3.95],
                [136.1, 13.0],
                [136.95, 4.05],
                [137.95, 3.95],
                [139.0, 9.0],
                [140.2, 3.2],
                [146.6, 2.6],
            ],
            t,
        );
        let far = track(
            &[
                [129.5, 4.28],
                [130.3, 1.90],
                [131.0, 1.98],
                [133.0, 3.60],
                [134.3, FAR.ln()],
                [138.0, FAR.ln()],
                [140.2, 3.60],
                [146.6, 3.52],
            ],
            t,
        )
        .exp();
        let up = track(
            &[
                [129.5, 2.2],
                [130.36, 2.05],
                [131.0, 0.95],
                [133.2, HEART[1]],
                [138.0, HEART[1]],
                [139.6, 1.75],
                [146.6, 1.65],
            ],
            t,
        );
        eye(az, el, far, [0.0, up, 0.0])
    }

    fn ball(&self, t: f32) -> Option<(C3, f32, f32)> {
        let top = 2.2;
        if t < LAND {
            let u = ((t - FALL) / (LAND - FALL)).clamp(0.0, 1.0);
            return Some(([0.0, top + (DOT - top) * u * u, 0.0], DOT, 1.0));
        }
        if t < LAND + 1.2 {
            let u = t - LAND;
            let flat = 1.0 - 0.32 * (1.0 - (u / 0.07 - 1.0).abs()).max(0.0);
            return Some(([0.0, DOT * flat + 19.0 * (u - 0.05).max(0.0), 0.0], DOT, flat));
        }
        if t < STOP - 0.64 {
            return None;
        }
        let gravity = 2.0 * 9.0 / 0.4096;
        if t < STOP {
            let u = (t - STOP + 0.64) / 0.64;
            return Some((add(self.dot, [0.0, 9.0 * (1.0 - u * u), 0.0]), DOT, 1.0));
        }
        let mut u = t - STOP;
        let end = if t > GONE { (1.0 - (t - GONE) / 0.10).max(0.0) } else { 1.0 };
        for h in [0.95f32, 0.30, 0.09, 0.025] {
            let life = 2.0 * (2.0 * h / gravity).sqrt();
            if u < life {
                let flat = 1.0 - 0.9 * h.min(0.3) * (1.0 - u / 0.045).max(0.0);
                return Some((
                    add(self.dot, [0.0, h * 4.0 * (u / life) * (1.0 - u / life) - DOT * (1.0 - flat), 0.0]),
                    DOT * end,
                    flat,
                ));
            }
            u -= life;
        }
        (end > 0.0).then_some((self.dot, DOT * end, 1.0))
    }

    fn scene(&self, t: f32) -> Scene {
        let mut s = Scene::default();
        let glow = glowing(t);
        s.mats.push(Mat { base: [0.93; 3], rough: 0.08, coat: 1.0, ..Mat::default() });
        s.mats.push(Mat { base: srgb(RED), rough: 0.22, coat: 0.55, paint: 1, ..Mat::default() });
        s.mats.push(Mat { base: [0.93; 3], glow: [2.4 * glow; 3], rough: 0.08, coat: 1.0, ..Mat::default() });
        s.prims.push(Prim::new(Kind::Cube, 1, [0.0, -0.05, 0.0], EYE, [400.0, 0.05, 400.0]));
        if let Some((p, r, flat)) = self.ball(t)
            && r > 0.0
        {
            let wide = 1.0 / flat.sqrt();
            s.prims.push(Prim::new(Kind::Ball, 2, p, EYE, [r * wide, r * flat, r * wide]));
        }
        if t > LAND {
            let read =
                sm(134.3, 134.6, t) * (1.0 - sm(135.4, 135.9, t)) + sm(136.9, 137.2, t) * (1.0 - sm(138.0, 138.5, t));
            for (i, b) in self.beads.iter().enumerate() {
                let (p, r) = self.bead(b, t);
                if p[1] < -0.09 {
                    continue;
                }
                let beat = NOTE + 0.5 * b.letter as f32;
                let white = read.max(sm(beat - 0.02, beat + 0.14, t - 0.10 * hash(i as u32 * 3 + 7)));
                s.prims.push(Prim::new(Kind::Ball, 0, p, EYE, [r; 3]).tint(mix(b.hue, [1.0; 3], white)));
            }
        }
        s.ready()
    }

    fn bead(&self, b: &Bead, t: f32) -> (C3, f32) {
        let fall = (2.0 * (b.cloud[1] - BEAD) / PULL).sqrt();
        let rise = (2.0 * (b.text[1] - self.small).max(1e-4) / PULL).sqrt();
        let r = BEAD + (self.small - BEAD) * sm(DROP - 0.3, DROP + 0.4, t);
        if t < DROP - fall {
            let u = ((t - LAND - 0.03 - b.wait) / (0.75 + 0.18 * b.cloud[1])).clamp(0.0, 1.0);
            if u <= 0.0 {
                return ([0.0, -1.0, 0.0], BEAD);
            }
            let k = 1.0 - (1.0 - u) * (1.0 - u);
            let (s, c) = (1.7 * (1.0 - u) * (1.0 - u)).sin_cos();
            let (x, z) = (b.cloud[0] * k, b.cloud[2] * k);
            let bob = 0.035 * sm(0.9, 1.0, u) * (t * 2.1 + b.wait * 40.0).sin() * (1.0 - sm(133.9, 134.3, t));
            return ([x * c - z * s, b.cloud[1] * k + bob, x * s + z * c], BEAD);
        }
        let all = fall + rise;
        let u = (t - (DROP - fall)) / all;
        let flat = mix(b.cloud, b.text, u.clamp(0.0, 1.0));
        if t < DROP {
            let d = t - (DROP - fall);
            return ([flat[0], b.cloud[1] - 0.5 * PULL * d * d, flat[2]], r);
        }
        if t < DROP + rise {
            let d = DROP + rise - t;
            return ([flat[0], b.text[1] - 0.5 * PULL * d * d, flat[2]], r);
        }
        let beat = NOTE + 0.5 * b.letter as f32;
        let hop = |at: f32, high: f32, life: f32| {
            let v = ((t - at) / life).clamp(0.0, 1.0);
            high * 4.0 * v * (1.0 - v)
        };
        let gap = (self.dot[0] - b.text[0]).abs() + (self.dot[2] - b.text[2]).abs();
        let y = hop(beat, 0.42, 0.34) + hop(STOP + 0.028 * gap, 0.20 / (1.0 + 0.10 * gap), 0.24);
        (add(b.text, [0.0, y, 0.0]), r)
    }

    pub fn shoot(&self, t: f32, f: &mut Frame, spp: usize) {
        for i in 0..spp {
            let at = t + ((i as f32 + 0.5) / spp as f32 - 0.5) * 0.5 / 30.0;
            let (scene, cam) = (self.scene(at), self.camera(at));
            let on = sm(LAND, LAND + 0.16, at) * lights(at);
            let spin = track(&[[131.0, -40.0], [146.6, 226.0]], at).to_radians();
            let lamp = [16.0 * spin.sin(), 21.0, 16.0 * spin.cos()];
            let mut keys = vec![Key { at: lamp, size: 5.2, glow: [15.0 * on; 3] }];
            if let (Some((p, r, _)), g) = (self.ball(at), glowing(at))
                && g > 0.0
                && r > 0.0
            {
                keys.push(Key { at: p, size: r * 0.85, glow: [3.3 * g; 3] });
            }
            let wall = mul(srgb(RED), 0.80);
            let rise = track(&[[131.06, -0.12], [131.7, 1.25]], at);
            let off = lights(at);
            let sky = move |d: V, blur: F| {
                let up = d.1;
                let roof = V::s(wall).mix(V::s(add(mul(wall, 0.7), [0.36; 3])), up.sstep(0.0, 0.9));
                let edge = (blur * F::s(0.05)).max(F::s(0.10));
                roof * ((F::s(rise) - up) / edge).sat() * F::s(off)
            };
            let gloss = sm(OPEN + 0.1, FALL, at);
            let reach = (at - LAND).max(0.0) * 75.0;
            let paint = move |_: u8, _: &Prim, l: V, _: V, m: M, s: &mut Surf| {
                let one = F::s(1.0);
                let r = (l.0 * l.0 + l.2 * l.2).sqrt() * F::s(400.0);
                let k = r.sstep(9.0, 44.0);
                let lit = one - r.sstep((reach - 2.5).max(0.0), reach + 0.01);
                let base = V::s([0.010, 0.011, 0.014]).mix(s.base, lit) * ((one - k) * F::s(0.86));
                s.base = m.selv(base, s.base);
                s.glow = m.selv(V::s(wall) * (k * F::s(((rise + 0.1) * 8.0).clamp(0.0, 1.0) * off)), s.glow);
                s.coat = m.sel(s.coat * (one - k * F::s(0.8)) * (one - r.sstep(30.0, 90.0)) * F::s(gloss), s.coat);
            };
            let st = Studio { scene: &scene, keys: &keys, sky: &sky, paint: &paint, deep: 3, gloss: 1.0 };
            f.pass(i, 1.0 / spp as f32, (t * 997.0) as u32, |x, y, r| {
                let (o, d) = cam.ray(x, y, F::s(0.0), F::s(0.0));
                st.light(o, d, r)
            });
        }
    }
}

fn lights(t: f32) -> f32 {
    1.0 - sm(DARK, DARK + 0.10, t)
}

fn glowing(t: f32) -> f32 {
    (1.0 - sm(LAND, LAND + 0.3, t)).max(sm(DARK, DARK + 0.12, t))
}
