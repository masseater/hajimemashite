use crate::scene::*;
use crate::sea::{noise, noise3};
use crate::shoot::*;
use crate::spark::*;
use crate::whale;
use crate::wide::*;
use std::f32::consts::TAU;
use std::sync::Arc;

pub const OPEN: f32 = 14.06;
pub const OVER: f32 = 14.42;
pub const DONE: f32 = 23.0;
const BURST: f32 = 18.5;
const ORB: f32 = 3.0;
const FISH: usize = 3000;
const FADE: C3 = [0.066, 0.036, 0.021];
const LAMP: C3 = [1.0, 0.70, 0.32];

struct Fish {
    r: f32,
    y: f32,
    a: f32,
    w: f32,
    late: f32,
    size: f32,
    beat: u16,
}

pub struct Deep {
    fish: Vec<Fish>,
    body: (Vec<C3>, Vec<[u16; 3]>),
}

fn sardine() -> (Vec<C3>, Vec<[u16; 3]>) {
    let rows = [
        (-0.36f32, 0.022f32, 0.010f32),
        (-0.24, 0.050, 0.028),
        (-0.08, 0.092, 0.050),
        (0.10, 0.112, 0.062),
        (0.26, 0.094, 0.056),
        (0.40, 0.058, 0.040),
        (0.48, 0.022, 0.018),
    ];
    const K: usize = 8;
    let mut v = vec![];
    let mut t = vec![];
    for (x, h, w) in rows {
        for k in 0..K {
            let a = k as f32 / K as f32 * TAU;
            v.push([x, h * a.cos() - 0.012 * (x * 6.0).cos(), w * a.sin()]);
        }
    }
    for i in 0..rows.len() - 1 {
        for k in 0..K {
            let (a, b) = ((i * K + k) as u16, (i * K + (k + 1) % K) as u16);
            t.push([a, b, a + K as u16]);
            t.push([b, b + K as u16, a + K as u16]);
        }
    }
    let nose = v.len() as u16;
    v.push([0.52, -0.004, 0.0]);
    let last = ((rows.len() - 1) * K) as u16;
    for k in 0..K as u16 {
        t.push([last + k, last + (k + 1) % K as u16, nose]);
    }
    let fin = v.len() as u16;
    v.extend([
        [-0.35, 0.0, 0.0],
        [-0.55, 0.135, 0.0],
        [-0.47, 0.0, 0.0],
        [-0.55, -0.135, 0.0],
        [0.06, 0.10, 0.0],
        [-0.10, 0.165, 0.0],
        [-0.08, 0.085, 0.0],
    ]);
    t.extend([[fin, fin + 1, fin + 2], [fin, fin + 2, fin + 3], [fin + 4, fin + 5, fin + 6]]);
    (v, t)
}

pub fn depth(t: f32) -> f32 {
    track(
        &[
            [14.0, 1.0],
            [14.6, 6.0],
            [15.6, 11.0],
            [17.0, 16.0],
            [18.5, 21.0],
            [20.0, 34.0],
            [21.5, 60.0],
            [23.0, 130.0],
        ],
        t,
    )
}

pub fn camera(t: f32) -> Cam {
    let far = track(
        &[
            [14.3, 1.05],
            [15.4, 1.22],
            [17.0, 1.27],
            [18.4, 1.29],
            [19.5, 1.52],
            [20.5, 1.50],
            [21.4, 1.49],
            [22.3, 1.45],
            [23.0, 1.40],
        ],
        t,
    );
    let az =
        track(&[[14.3, -34.0], [16.0, -6.0], [18.5, 58.0], [20.0, 84.0], [21.5, 100.0], [23.0, 108.0]], t).to_radians();
    let el = track(
        &[
            [14.3, -4.0],
            [15.6, -17.0],
            [17.2, -13.0],
            [18.6, -3.0],
            [19.5, 7.0],
            [20.5, 21.0],
            [21.4, 9.0],
            [23.0, 2.0],
        ],
        t,
    )
    .to_radians();
    let dir = [el.cos() * az.sin(), el.sin(), el.cos() * az.cos()];
    let up = [-el.sin() * az.sin(), el.cos(), -el.sin() * az.cos()];
    let fov = track(&[[14.3, 74.0], [16.0, 58.0], [23.0, 58.0]], t);
    let jolt = |s: f32, k: f32| {
        if t > s { k * (-(t - s) * 4.0).exp() } else { 0.0 }
    };
    let shake = 0.35 * (-(t - 14.3).max(0.0) * 2.6).exp()
        + jolt(whale::BITE, 0.55)
        + 0.10 * sm(19.0, 20.4, t) * (1.0 - sm(21.0, 21.5, t));
    let down = track(&[[18.5, 0.0], [19.6, -8.0], [20.6, -5.0], [21.5, -1.0], [22.2, 0.0]], t);
    let at = [
        shake * (t * 41.0).sin(),
        shake * (t * 33.0).cos() + 1.1 * sm(15.0, 16.5, t) * (1.0 - sm(18.0, 19.0, t)) + down,
        0.0,
    ];
    Cam::aim(mul(dir, 10f32.powf(far)), at, up, fov)
}

fn high(t: f32) -> f32 {
    track(&[[14.3, 0.0], [18.5, 3.0], [20.0, 15.0], [21.5, 36.0], [23.0, 74.0]], t)
}

fn power(t: f32) -> f32 {
    0.62 * (1.0 + 1.6 * (-(t - 14.3) * 2.0).exp())
}

fn flare(t: f32) -> f32 {
    1.0 + 0.8 * sm(16.2, 17.2, t) + 2.8 * sm(18.6, 20.0, t)
}

impl Deep {
    pub fn new() -> Deep {
        let fish = (0..FISH as u32)
            .map(|i| {
                let h = |k: u32| hash(i * 17 + k);
                let y = (h(1) - 0.5) * 23.0;
                Fish {
                    r: 6.4 + 0.24 * y.abs() + 8.6 * h(2).powf(1.4),
                    y,
                    a: h(3) * TAU,
                    w: 0.82 + 0.36 * h(4),
                    late: h(5),
                    size: 0.95 + 0.55 * h(6),
                    beat: (h(7) * 8.0) as u16 % 8,
                }
            })
            .collect();
        Deep { fish, body: sardine() }
    }

    fn swim(&self, f: &Fish, t: f32) -> C3 {
        let come = 1.0 - sm(14.7 + 0.7 * f.late, 16.5 + 0.9 * f.late, t);
        let q = (t - BURST - 0.12 * f.late).max(0.0);
        let r = f.r + 46.0 * come + 1.0 * (t * 1.25 + f.a * 5.0).sin() + 30.0 * q + 24.0 * q * q;
        let a = f.a + (t - 14.0) * 5.2 * f.w / (f.r + 2.0) * (1.0 + 1.0 * sm(17.0, 19.0, t)) - 1.5 * come;
        let y = f.y * (1.0 + 1.1 * come) + 1.3 * (t * 0.8 + f.a * 3.0).sin() + (f.late - 0.35) * 26.0 * q;
        [r * a.cos(), y, r * a.sin()]
    }

    fn scene(&self, t: f32) -> Scene {
        let mut s = Scene::default();
        s.mats.push(Mat {
            base: [0.70, 0.74, 0.76],
            glow: [0.0003, 0.0009, 0.0014],
            rough: 0.34,
            metal: 0.80,
            ..Mat::default()
        });
        s.mats.push(Mat { base: [0.0; 3], glow: mul(LAMP, 2.4 * power(t)), rough: 1.0, ..Mat::default() });
        s.meshes = (0..8)
            .map(|k| {
                let v: Vec<C3> = self
                    .body
                    .0
                    .iter()
                    .map(|p| {
                        let e = 0.35 - p[0];
                        let bend = 0.085 * e * e.max(0.0) * (p[0] * 7.0 + t * 15.0 + k as f32 / 8.0 * TAU).sin() * 1.6;
                        [p[0], p[1], p[2] + bend]
                    })
                    .collect();
                Arc::new(Mesh::new(&v, &self.body.1))
            })
            .collect();
        s.prims.push(Prim::new(Kind::Ball, 1, [0.0; 3], EYE, [ORB; 3]));
        if t < 20.2 {
            for f in &self.fish {
                let (p, q) = (self.swim(f, t), self.swim(f, t + 0.02));
                let ahead = unit(sub(q, p));
                let side = unit(cross(ahead, [0.0, 1.0, 0.0]));
                let up = cross(side, ahead);
                s.prims.push(Prim::new(Kind::Mesh(f.beat), 0, p, basis(ahead, up, side), [f.size; 3]));
            }
        }
        s.ready()
    }

    fn flank(&self, scene: &Scene, o: V, d: V, h: &Hit, act: M, lamp: C3, core: C3, dim: f32) -> V {
        let nil = F::s(0.0);
        let one = F::s(1.0);
        let s = scene.surf(o, d, h, act, &plain);
        let back = s.n.dot(d).gt(nil).sel(-one, one);
        let n = s.n * back;
        let far = s.p.len();
        let w = s.p * (-far.rcp());
        let face = (nil - n.dot(d)).max(F::s(0.05));
        let e = F::s(ORB * ORB) / (far * far + F::s(ORB * ORB));
        let hv = (w - d).norm();
        let nh = n.dot(hv).max(F::s(0.05));
        let a2 = F::s(0.045) + e * F::s(0.35);
        let shine = (nil - (one - nh * nh) / (nh * nh * a2)).exp() / (a2 * nh.sq().sq()) * F::s(0.11);
        let cos = n.dot(w);
        let top = n.1.sstep(0.35, 0.85);
        let coat = V::s([0.62, 0.66, 0.66]).mix(V::s([0.05, 0.10, 0.13]), top);
        let lit = V::s(lamp)
            * (e * cos.max(nil) * F::s(7.0))
            * (coat * F::s(0.45) + coat * (shine * F::s(1.4)).min(F::s(9.0)));
        let thin = V::s(lamp) * (e * (nil - cos).max(nil) * F::s(0.07));
        let amb = V::s([0.004, 0.017, 0.030]) * coat * (F::s(dim) * (F::s(0.25) + n.1.max(nil)));
        let rim = V::s([0.002, 0.010, 0.018]) * ((one - face).sq().sq() * F::s(dim));
        let orb = far.lt(F::s(ORB * 1.05));
        let core = V::s(core)
            * (F::s(1.35) + face.sq() * F::s(1.25))
            * V(one, F::s(0.88) + face * F::s(0.12), F::s(0.70) + face * F::s(0.36));
        orb.selv(core, lit + thin + amb + rim)
    }

    fn water(&self, d: V, dim: f32) -> V {
        let up = d.1;
        V::s([0.0002, 0.0011, 0.0030]).mix(V::s([0.0012, 0.0080, 0.0115]), up.sstep(-0.55, 0.85)) * F::s(dim)
    }

    pub fn shoot(&self, t: f32, f: &mut Frame, spp: usize) {
        let nil = F::s(0.0);
        let one = F::s(1.0);
        let dim = (1.0 + 2.6 * sm(18.6, 20.0, t)) * (1.0 - sm(21.9, 22.8, t));
        let last = sm(22.3, 22.95, t);
        let fade = V::s(mul(FADE, -1.0));
        for i in 0..spp {
            let at = t + ((i as f32 + 0.5) / spp as f32 - 0.5) * 0.5 / 30.0;
            let (scene, cam) = (self.scene(at), camera(at));
            let core = mul(LAMP, power(at));
            let lamp = mul(core, flare(at));
            let beast = whale::at(at);
            let top = depth(at);
            let near = dot(cam.pos, cam.pos).sqrt();
            f.pass(i, 1.0 / spp as f32, (t * 997.0) as u32, |x, y, r| {
                let (o, d) = cam.ray(x, y, nil, nil);
                let h = scene.trace(o, d, F::s(1e9), M::ALL);
                let hit = h.some();
                let mut c = V::s([0.0; 3]);
                if hit.any() {
                    c = hit.selv(self.flank(&scene, o, d, &h, hit, lamp, core, dim), c);
                }
                let mut s = hit.sel(h.t, F::s(1e6));
                let open = !hit;
                if open.any() {
                    c = open.selv(self.water(d, dim), c);
                    let lift = F::s(top) - o.1;
                    let above = open & d.1.gt(F::s(0.02)) & (lift / d.1.max(F::s(0.02))).lt(F::s(110.0));
                    if above.any() && dim > 0.0 {
                        let q = lift / d.1.max(F::s(0.02));
                        let p = o + d * q;
                        let (u, v) = (p.0 * F::s(0.42) + F::s(at * 0.9), p.2 * F::s(0.42) - F::s(at * 0.5));
                        let wave = |a: f32, b: f32| {
                            (noise(u + F::s(a), v + F::s(b)) - F::s(0.5)) * F::s(0.50)
                                + (noise(u * F::s(2.7) + F::s(b), v * F::s(2.7) - F::s(a + at * 1.3)) - F::s(0.5))
                                    * F::s(0.34)
                        };
                        let n = V(wave(3.0, 9.0), F::s(-1.0), wave(31.0, 17.0)).norm();
                        let cos = (nil - n.dot(d)).max(F::s(0.02));
                        let m = d + n * (cos * F::s(2.0));
                        let tc = (nil - p.dot(m)).max(nil);
                        let e = (p.dot(p) - tc * tc).max(nil);
                        let blur = tc.sq() * F::s(0.004) + F::s(1.0);
                        let glint =
                            F::s(ORB * ORB) / (F::s(ORB * ORB) + blur) * ((F::s(ORB * ORB) - e).min(nil) / blur).exp();
                        let run = q + tc;
                        let through = cos.sstep(0.60, 0.76);
                        let veil = V((fade.0 * run).exp(), (fade.1 * run).exp(), (fade.2 * run).exp());
                        let back = V::s(mul(lamp, 2.0)) * glint * (one - through * F::s(0.9)) * veil
                            + V::s([0.010, 0.022, 0.030]) * through * F::s(dim)
                            + self.water(m, dim) * F::s(0.7);
                        c = above.selv(back, c);
                        s = above.sel(q, s);
                    }
                }
                let mut beastly = M::NONE;
                if let Some(b) = &beast {
                    let (q, m) = b.march(o, d, s.min(F::s(170.0)));
                    if m.any() {
                        c = m.selv(b.skin(o, d, q, lamp, dim, at), c);
                        s = m.sel(q, s);
                        beastly = m;
                    }
                }
                let end = s.min(F::s(near + 60.0));
                let way = s.min(F::s(300.0)) * F::s(0.5);
                let dull = V((fade.0 * way).exp(), (fade.1 * way).exp(), (fade.2 * way).exp());
                let orb = hit & !beastly & (o + d * s).dot(o + d * s).lt(F::s(ORB * ORB * 1.1));
                let c = orb.selv(c * dull.map(|v| v.max(F::s(0.55))), c * dull);
                let tc = nil - o.dot(d);
                let b = (o.dot(o) - tc * tc).max(F::s(0.04)).sqrt();
                let (ta, tb) = ((nil - tc).atan2(b), (end - tc).atan2(b));
                let (j, _) = r.two();
                let mut sum = V::s([0.0; 3]);
                const N: usize = 9;
                for k in 0..N {
                    let a = ta + (tb - ta) * (F::s(k as f32) + j) * F::s(1.0 / N as f32);
                    let q = tc + b * (a.sin() / a.cos().max(F::s(1e-3)));
                    let p = o + d * q;
                    let r = p.len().max(F::s(ORB));
                    let e = p * r.rcp();
                    let n = noise3(e * F::s(4.2) + V::s([1.0, at * 0.30, 5.0])) * F::s(0.55)
                        + noise3(e * F::s(11.0) + V::s([at * 0.42, 3.0, 8.0])) * F::s(0.45);
                    let beam = n.sstep(0.44, 0.74) * F::s(1.7) + F::s(0.16);
                    let run = (r - F::s(ORB)) + q.max(nil).min(F::s(60.0));
                    let beam = if let Some(b) = &beast { beam * b.clear(p, ORB, 13) } else { beam };
                    sum = sum + V((fade.0 * run).exp(), (fade.1 * run).exp(), (fade.2 * run).exp()) * beam;
                }
                let glow =
                    V::s(mul(lamp, 0.050 * ORB * ORB / N as f32)) * V::s([0.55, 0.80, 2.3]) * (sum * ((tb - ta) / b));
                let c = c + glow;
                if last > 0.0 {
                    let off = d.dot(V::s(unit(mul(cam.pos, -1.0))));
                    let dot = (nil - (one - off).max(nil) * F::s(2.0 / (0.0026 * 0.0026))).exp();
                    c * F::s(1.0 - last) + V::s([1.0, 0.62, 0.26]) * dot * F::s(14.0 * last)
                } else {
                    c
                }
            });
        }
        self.loose(t, f);
    }

    fn loose(&self, t: f32, f: &mut Frame) {
        let (w, h) = (f.w as f32, f.h as f32);
        let (cam, old) = (camera(t), camera(t - 0.011));
        let lamp = mul(LAMP, power(t));
        let sun = spot(&cam, w, h, [0.0; 3]).map_or([w * 0.5, h * 0.5], |s| s.0);
        let lit = |p: C3, z: f32| {
            let r = dot(p, p).sqrt();
            let run = (r - ORB).max(0.0) + z;
            let k = ORB * ORB / (r * r + ORB * ORB);
            core::array::from_fn(|i| {
                lamp[i] * k * (-FADE[i] * run).exp() + [0.0004, 0.0016, 0.0024][i] * (-0.03 * z).exp()
            })
        };
        let still = 1.0 - sm(22.35, 22.92, t);
        let mut bubbles = vec![];
        for i in 0..5200u32 {
            let k = |n: u32| hash(i * 13 + n);
            let last = i >= 3400;
            let born = if i < 1900 {
                14.0 + 0.18 * k(1)
            } else if last {
                whale::BITE - 0.06 + 0.30 * k(1).powi(2)
            } else {
                14.2 + 6.6 * k(1)
            };
            let u = t - born;
            let life = if i < 1900 { 3.4 } else { 2.6 };
            if u < 0.0 || u > life {
                continue;
            }
            let size = 0.028 + 0.30 * k(2).powi(5);
            let rise = 1.3 + 5.0 * size.sqrt();
            let (a, b) = (k(3) * TAU, if i < 1900 { 1.2 + 8.0 * k(4).sqrt() } else { ORB * (0.3 + 0.7 * k(4)) });
            let sway = 0.35 * (t * (4.0 + 3.0 * k(5)) + k(6) * 9.0).sin();
            let out = b * (1.0 - 0.5 * (-u * 3.0).exp());
            let first = if i < 1900 { -1.0 - 7.5 * k(7) } else { -depth(born) };
            let y = first + rise * u + depth(t);
            if !last && y > depth(t) - 0.1 {
                continue;
            }
            let mut p = [out * a.cos() + sway, y, out * a.sin() + sway * 0.6];
            if last {
                let (r, go) = (4.0 + 1.6 * k(4), 7.5 * (1.0 - (-u * 2.4).exp()) * (0.12 + k(8).powi(2)));
                p = [
                    (r + go) * a.cos() + sway,
                    -9.0 + 9.0 * (k(7) + k(9)) + (rise + 5.0) * u * (0.6 + 0.7 * k(10)),
                    (r + go) * a.sin() + sway * 0.6,
                ];
                if p[0] * cam.pos[0] + p[2] * cam.pos[2] < 0.0 {
                    continue;
                }
            }
            if let Some((c, z)) = spot(&cam, w, h, p) {
                let far = h * 0.5 / cam.tan / z;
                let r = size * z;
                let d = [sun[0] - c[0], sun[1] - c[1]];
                let n = d[0].hypot(d[1]).max(1.0);
                let ease = sm(0.0, 0.15, u) * (1.0 - sm(life - 0.4, life, u)) * sm(0.7, 2.2, far);
                bubbles.push(Bubble {
                    at: c,
                    r: r.min(140.0),
                    sun: [d[0] / n, d[1] / n],
                    e: mul(
                        if last { [0.030, 0.075, 0.110] } else { lit(p, far) },
                        2.6 * still * ease * (r / 0.7).min(1.0).powi(2),
                    ),
                });
            }
        }
        froth(&mut f.px, f.w, f.h, &bubbles);
        let mut dust = vec![];
        let drop = high(t);
        for i in 0..1500u32 {
            let k = |n: u32| hash(i * 11 + n + 70_000);
            const BOX: f32 = 26.0;
            let wrap = |v: f32| (v / BOX).rem_euclid(1.0) * BOX - BOX * 0.5;
            let q = [wrap(k(1) * BOX + 0.4 * t), wrap(k(2) * BOX + drop), wrap(k(3) * BOX)];
            let p = add(cam.pos, q);
            let gone = [q[0], q[1] - (high(t) - high(t - 0.011)), q[2]];
            if let (Some((a, z)), Some((b, _))) = (spot(&cam, w, h, p), spot(&old, w, h, add(old.pos, gone))) {
                let far = h * 0.5 / cam.tan / z;
                let edge = 1.0 - sm(9.0, 13.0, dot(q, q).sqrt());
                let r = (0.012 + 0.016 * k(4)) * z;
                let run = (a[0] - b[0]).hypot(a[1] - b[1]);
                let e = mul(
                    add(mul(lit(p, far), 2.2), mul([0.0010, 0.0034, 0.0050], 1.0 + 2.0 * sm(19.5, 21.0, t))),
                    still * edge * sm(0.5, 1.6, far) * (r.max(0.55) * 2.0 / (r.max(0.55) * 2.0 + run)).max(0.15) * 2.0,
                );
                push(&mut dust, a, b, r.min(20.0), e, true);
            }
        }
        splat(&mut f.px, f.w, f.h, &dust);
    }
}
