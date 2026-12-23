use crate::crane::Paper;
use crate::post::srgb;
use crate::scene::*;
use crate::sea::noise3;
use crate::shoot::*;
use crate::wide::*;
use std::f32::consts::TAU;
use std::sync::Arc;

const N: usize = 1500;
const S: f32 = 30.0;
const HUES: [u32; 10] =
    [0xF7F1E6, 0xE2282C, 0xF2B233, 0x1E3C86, 0xF58FB0, 0x2E9C8C, 0xF7F1E6, 0xF26B2A, 0x6FB7E0, 0x7A3E93];

struct Seat {
    tri: [u16; 3],
    w: [f32; 3],
    off: C3,
    turn: C3,
    hue: C3,
    beat: u16,
}

pub struct Flock {
    paper: Paper,
    seats: Vec<Seat>,
    hub: usize,
}

type Pose = (R3, C3, f32);

fn chain(a: Pose, b: Pose) -> Pose {
    (turn(a.0, b.0), add(a.1, mul(apply(a.0, b.1), a.2)), a.2 * b.2)
}

fn back(a: Pose) -> Pose {
    let r: R3 = core::array::from_fn(|i| core::array::from_fn(|j| a.0[j][i]));
    (r, mul(apply(r, a.1), -1.0 / a.2), 1.0 / a.2)
}

pub fn far(t: f32) -> f32 {
    track(
        &[
            [80.0, 0.50],
            [84.0, 0.60],
            [86.0, 0.90],
            [87.6, 1.50],
            [88.6, 1.56],
            [91.6, 2.98],
            [92.6, 3.04],
            [95.6, 4.42],
            [96.5, 4.50],
            [98.0, 5.70],
            [99.0, 6.90],
            [100.0, 8.40],
        ],
        t,
    )
}

fn beat(t: f32, pace: f32, off: f32) -> (f32, f32) {
    let a = (t * pace + off) * TAU;
    (0.10 + 0.62 * a.sin(), -0.5 * (a - 0.9).sin())
}

impl Flock {
    pub fn new(paper: Paper) -> Flock {
        let v = paper.flying(0.2, 0.0);
        let area: Vec<f32> = paper
            .tris
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|i| v[i as usize]);
                let n = cross(sub(b, a), sub(c, a));
                dot(n, n).sqrt()
            })
            .collect();
        let all: f32 = area.iter().sum();
        let (mut k, mut acc) = (0, area[0]);
        let seats: Vec<Seat> = (0..N)
            .map(|i| {
                let x = (i as f32 + 0.5) / N as f32 * all;
                while acc < x && k + 1 < area.len() {
                    k += 1;
                    acc += area[k];
                }
                let r = |n: u32| hash(i as u32 * 13 + n);
                let (u, w) = (r(1).sqrt(), r(2));
                Seat {
                    tri: paper.tris[k],
                    w: [1.0 - u, u * (1.0 - w), u * w],
                    off: mul([r(4) - 0.5, r(5) - 0.5, r(6) - 0.5], 0.030),
                    turn: [0.34 * (r(7) - 0.5), 0.34 * (r(8) - 0.5), 0.5 * (r(9) - 0.5)],
                    hue: srgb(HUES[(r(3) * 10.0) as usize % 10]),
                    beat: (r(10) * 8.0) as u16 % 8,
                }
            })
            .collect();
        let mut f = Flock { paper, seats, hub: 0 };
        let near = |s: &Seat| {
            let q = f.sit(&v, s, 0.0).1;
            -q[0] - q[2]
        };
        let hub = (0..N).min_by(|a, b| near(&f.seats[*a]).total_cmp(&near(&f.seats[*b]))).unwrap();
        f.hub = hub;
        f
    }

    fn sit(&self, v: &[C3], s: &Seat, t: f32) -> Pose {
        let p = s.tri.iter().zip(&s.w).fold(s.off, |a, (i, w)| add(a, mul(v[*i as usize], *w)));
        let sway = 0.05 * (t * 2.0 + s.off[0] * 300.0).sin();
        let r = turn(
            spin([0.0, 0.0, 1.0], s.turn[2]),
            turn(spin([0.0, 1.0, 0.0], s.turn[1] + sway), spin([1.0, 0.0, 0.0], s.turn[0])),
        );
        (r, p, 1.0 / S)
    }

    fn big(&self, t: f32, pace: f32) -> Vec<C3> {
        let (w, f) = beat(t, pace, 0.10);
        self.paper.flying(w, f)
    }

    fn fill(&self, v: &[C3], t: f32, s: &mut Scene, kind: impl Fn(&Seat) -> Kind, skip: usize, at: Pose, dye: f32) {
        for (k, q) in self.seats.iter().enumerate() {
            if k != skip {
                let (r, p, z) = chain(at, self.sit(v, q, t));
                let kind = kind(q);
                s.prims.push(Prim::new(kind, matches!(kind, Kind::Group(_)) as u16, p, r, [z; 3]).tint(mix(
                    [1.0, 0.98, 0.95],
                    q.hue,
                    dye,
                )));
            }
        }
    }

    fn scene(&self, t: f32, pix: f32) -> (Scene, [C3; 3]) {
        let mats = vec![
            Mat { base: [0.92; 3], glow: [0.20; 3], rough: 0.8, ..Mat::default() },
            Mat { base: [1.0; 3], glow: [1.0; 3], side: [0.17; 3], rough: 0.8, ..Mat::default() },
        ];
        let mesh = |v: &[C3]| Arc::new(Mesh::new(v, &self.paper.tris));
        let small: Vec<Arc<Mesh>> = (0..8)
            .map(|k| {
                let (w, f) = beat(t, 1.0, k as f32 / 8.0);
                mesh(&self.paper.flying(w, f))
            })
            .collect();
        let (v1, v2) = (self.big(t, 0.5), self.big(t, 0.25));
        let lod = 1.15 / S;
        let home: Pose = (EYE, [0.0; 3], 1.0);
        let mut one = Scene::default();
        (one.mats, one.meshes, one.pix) = (mats.clone(), small.clone(), pix);
        self.fill(&v1, t, &mut one, |q| Kind::Mesh(q.beat), usize::MAX, home, 0.16);
        let one = Arc::new(one.ready());
        let mut two = Scene::default();
        (two.mats, two.meshes, two.pix) = (mats.clone(), vec![mesh(&v1)], pix);
        two.groups = vec![(one.clone(), 0, lod)];
        self.fill(&v2, t, &mut two, |_| Kind::Group(0), usize::MAX, home, 0.45);
        let mut top = Scene::default();
        (top.mats, top.meshes, top.pix) = (mats, small, pix);
        top.meshes.push(mesh(&v1));
        top.meshes.push(mesh(&v2));
        top.groups = vec![(one, 8, lod), (Arc::new(two.ready()), 9, lod)];
        let q = &self.seats[self.hub];
        let l1: Pose = (EYE, [0.0; 3], S);
        let l2 = chain(l1, back(self.sit(&v2, q, t)));
        let l3 = chain(l2, back(self.sit(&v2, q, t)));
        self.fill(&v1, t, &mut top, |q| Kind::Mesh(q.beat), usize::MAX, l1, 1.0);
        self.fill(&v2, t, &mut top, |_| Kind::Group(0), self.hub, l2, 1.0);
        self.fill(&v2, t, &mut top, |_| Kind::Group(1), self.hub, l3, 0.9);
        (top.ready(), [chain(l1, self.sit(&v1, q, t)).1, l2.1, l3.1])
    }

    pub fn shoot(&self, t: f32, f: &mut Frame, spp: usize) {
        let pix = 2.0 * 22f32.to_radians().tan() / f.h as f32;
        for i in 0..spp {
            let at = t + ((i as f32 + 0.5) / spp as f32 - 0.5) * 0.5 / 30.0;
            let (mut scene, hub) = self.scene(at, pix);
            let k = far(at);
            let d = 10f32.powf(k);
            let look = mix(hub[0], [0.0, 0.0, 0.0], sm(0.8, 1.45, k));
            let look = mix(mix(look, hub[1], sm(1.9, 2.9, k)), hub[2], sm(3.35, 4.35, k));
            let az =
                track(&[[80.0, -20.0], [84.0, -14.0], [88.0, 26.0], [92.0, 52.0], [96.0, 76.0], [100.0, 92.0]], at)
                    .to_radians();
            let el = track(&[[80.0, -9.0], [84.0, -7.0], [88.0, 10.0], [92.0, 17.0], [96.0, 24.0], [100.0, 30.0]], at)
                .to_radians();
            let dir = [el.cos() * az.cos(), el.cos() * az.sin(), el.sin()];
            let cam = Cam::aim(add(look, mul(dir, d)), look, [0.0, 0.0, 1.0], 44.0);
            scene.eye = Some(cam.pos);
            let sun = unit([-0.84, 0.50, 0.15]);
            let night = sm(3.3, 4.9, k);
            let keys = [Key {
                at: add(cam.pos, mul(sun, 1e9)),
                size: 3e7,
                glow: mul([1.0, 0.72 + 0.2 * night, 0.46 + 0.42 * night], 3600.0),
            }];
            let globe = Globe::new(cam.pos, sun, k, pix);
            let spark = 9.0 * sm(98.7, 99.5, at);
            let heaven = move |d: V, blur: F| globe.sky(d, blur);
            let st = Studio { scene: &scene, keys: &keys, sky: &heaven, paint: &plain, deep: 1, gloss: 1.0 };
            f.pass(i, 1.0 / spp as f32, (t * 997.0) as u32, |x, y, r| {
                let (o, d) = cam.ray(x, y, F::s(0.0), F::s(0.0));
                let c = st.light(o, d, r);
                if spark > 0.0 {
                    let off = (F::s(1.0) - d.dot(V::s(mul(dir, -1.0)))).max(F::s(0.0));
                    c + V::s([1.0, 0.95, 0.88]) * ((off * F::s(-2.0 / (0.0019 * 0.0019))).exp() * F::s(spark))
                } else {
                    c
                }
            });
        }
    }
}

const ROUND: f64 = 4e5;

struct Globe {
    oc: C3,
    c: f32,
    sun: C3,
    night: f32,
    space: f32,
    pix: f32,
}

impl Globe {
    fn new(eye: C3, sun: C3, k: f32, pix: f32) -> Globe {
        let oc = [eye[0] as f64, eye[1] as f64, eye[2] as f64 + ROUND + 260.0];
        let c = oc[0] * oc[0] + oc[1] * oc[1] + (oc[2] - ROUND) * (oc[2] + ROUND);
        Globe {
            oc: oc.map(|v| v as f32),
            c: c.max(1e6) as f32,
            sun,
            night: sm(3.8, 5.0, k),
            space: sm(3.7, 5.2, k),
            pix,
        }
    }

    #[inline(always)]
    fn dense(&self, p: V, base: F, from: i32, to: i32) -> F {
        let one = F::s(1.0);
        let n = base.floor();
        let u0 = n - base;
        let (mut s, mut w) = (F::s(0.0), F::s(1e-6));
        for i in from..=to {
            let u = u0 + F::s(i as f32);
            let a = u.sstep(0.6, 2.0) * (one - u.sstep(5.0, 6.9)) * (u * F::s(0.30)).exp();
            let f = ((n + F::s(i as f32)) * F::s(-std::f32::consts::LN_2)).exp();
            s = s + (noise3(p * f + V::s([i as f32 * 7.3; 3])) - F::s(0.5)) * a;
            w = w + a;
        }
        s / w
    }

    fn sky(&self, d: V, blur: F) -> V {
        let nil = F::s(0.0);
        let one = F::s(1.0);
        let up = d.2;
        let sun = V::s(self.sun);
        let c = d.dot(sun).max(nil);
        let base = V::s([1.05, 0.50, 0.26])
            .mix(V::s([0.40, 0.42, 0.66]), up.sstep(-0.02, 0.32))
            .mix(V::s([0.10, 0.19, 0.46]), up.sstep(0.18, 0.95));
        let base = base * (F::s(0.50) + c * F::s(0.65)) + V::s([1.6, 0.72, 0.26]) * c.sq().sq().sq() * F::s(0.6);
        let under = V::s([0.42, 0.26, 0.34]).mix(V::s([0.95, 0.55, 0.40]), c);
        let dim = up.lt(nil).selv(under, base) * F::s(0.9 * (1.0 - self.night) + 0.06);
        let soft = blur.gt(F::s(4.0));
        if (!soft).0 == 0 {
            return dim;
        }
        let disc = ((c - one) * F::s(2300.0)).exp() + ((c - one) * F::s(420.0)).exp() * F::s(0.09);
        let day =
            base + V::s([9.0, 6.2, 3.4]) * disc + V::s([2.2, 1.2, 0.5]) * c.sq().sq().sq().sq().sq().sq() * F::s(0.8);
        let s = d * F::s(190.0);
        let q = V(s.0.floor(), s.1.floor(), s.2.floor());
        let h =
            (q.0.to_i() * I::s(0x1656_67b1) + q.1.to_i() * I::s(0x27d4_eb2f) + q.2.to_i() * I::s(0x5bd1_e995)).hash();
        let e = s - q - V::s([0.5; 3]);
        let star = h
            .unit()
            .gt(F::s(0.986))
            .sel((nil - e.dot(e) * F::s(26.0)).exp() * (h + I::s(3)).hash().unit().sq() * F::s(2.4), nil);
        let deep = V::s([0.004, 0.006, 0.018]) + V::s([0.9, 0.95, 1.0]) * star;
        let oc = V::s(self.oc);
        let b = oc.dot(d);
        let r = F::s(ROUND as f32);
        let near = ((oc.dot(oc) - b * b).max(nil).sqrt() - r).max(nil);
        let rim = (nil - near * F::s(1.0 / (ROUND as f32 * 0.022))).exp() * b.lt(nil).sel(one, nil);
        let limb = V::s([0.22, 0.42, 1.0]).mix(V::s([1.2, 0.62, 0.30]), c * F::s(0.6)) * rim * F::s(0.9 * self.space);
        let mut out = day * F::s((1.0 - self.night).powi(2)) + deep * F::s(self.night) + limb;
        let gap = b * b - F::s(self.c);
        let hit = gap.gt(nil) & b.lt(nil);
        if hit.any() {
            let t = nil - b - gap.max(nil).sqrt();
            let p = oc + d * t;
            let n = p * F::s(1.0 / ROUND as f32);
            let face = (nil - n.dot(d)).max(F::s(0.05));
            let lam = t * F::s(self.pix * 0.9) * face.sqrt().rcp();
            let l = lam.max(F::s(0.05)).ln() * F::s(std::f32::consts::LOG2_E);
            let a = self.dense(p, l, 1, 7);
            let shift = (l * F::s(std::f32::consts::LN_2)).exp() * F::s(11.0);
            let b2 = self.dense(p + sun * shift, l, 3, 7);
            let lit = (F::s(0.50) + (a - b2) * F::s(2.6)).sat();
            let mu = n.dot(sun);
            let puff = V::s([0.34, 0.25, 0.42]).mix(V::s([1.65, 0.96, 0.62]), lit) * (F::s(0.60) + c * F::s(0.45));
            let fog = one - (nil - t * F::s(1.0 / 8000.0)).exp();
            let low = puff.mix(base, fog * F::s(0.85));
            let bright = mu.sstep(-0.06, 0.30);
            let land = noise3(n * F::s(2.6) + V::s([3.7, 8.1, 1.3])) * F::s(0.65) + noise3(n * F::s(7.0)) * F::s(0.35);
            let earth = V::s([0.010, 0.045, 0.14]).mix(
                V::s([0.10, 0.13, 0.05]).mix(V::s([0.34, 0.23, 0.12]), a * F::s(2.0) + F::s(0.5)),
                land.sstep(0.52, 0.56),
            );
            let cover = (a * F::s(1.6) + F::s(0.52)).sstep(0.42, 0.78);
            let warm = V::s([1.0, 0.56, 0.30]).mix(V::s([1.0, 0.97, 0.94]), mu.sstep(0.02, 0.40));
            let high = earth.mix(V::s([0.92, 0.94, 0.98]) * (F::s(0.55) + lit * F::s(0.6)), cover)
                * warm
                * (bright * F::s(1.25) + F::s(0.012));
            let edge = (one - face).max(nil).sq().sq();
            let high = high + V::s([0.20, 0.42, 1.0]) * edge * (bright * F::s(0.9) + F::s(0.02));
            out = hit.selv(low.mix(high, F::s(self.space)), out);
        }
        soft.selv(dim, out)
    }
}
