use crate::scene::*;
use crate::shoot::*;
use crate::sky::*;
use crate::spark::*;
use crate::synth::Rng;
use crate::wide::*;
use std::f32::consts::{PI, TAU};

const N: usize = 512;
const G: f32 = 9.81;
const LEN: [f32; 3] = [611.0, 97.0, 16.3];
pub const HIT: f32 = 12.0;
pub const SKIPS: [[f32; 3]; 5] =
    [[12.0, 0.0, -420.0], [12.5, 26.0, -270.0], [13.0, -11.0, -168.0], [13.5, 7.0, -104.0], [14.0, -1.0, -64.0]];
const ARCS: [f32; 4] = [34.0, 30.0, 25.0, 19.0];

type Z = [f32; 2];

fn fft(a: &mut [Z], tw: &[Z]) {
    let n = a.len();
    let mut j = 0;
    for i in 1..n {
        let mut b = n >> 1;
        while j & b != 0 {
            j ^= b;
            b >>= 1;
        }
        j |= b;
        if i < j {
            a.swap(i, j);
        }
    }
    let mut s = 1;
    while s < n {
        let q = n / (2 * s);
        for k in (0..n).step_by(2 * s) {
            for m in 0..s {
                let w = tw[m * q];
                let (u, v) = (a[k + m], a[k + m + s]);
                let t = [v[0] * w[0] - v[1] * w[1], v[0] * w[1] + v[1] * w[0]];
                a[k + m] = [u[0] + t[0], u[1] + t[1]];
                a[k + m + s] = [u[0] - t[0], u[1] - t[1]];
            }
        }
        s *= 2;
    }
}

fn fft2(a: &mut Vec<Z>) {
    let tw: Vec<Z> = (0..N / 2)
        .map(|k| {
            let x = k as f32 / N as f32 * TAU;
            [x.cos(), x.sin()]
        })
        .collect();
    for _ in 0..2 {
        a.chunks_mut(N).for_each(|r| fft(r, &tw));
        let b = a.clone();
        for y in 0..N {
            for x in 0..N {
                a[y * N + x] = b[x * N + y];
            }
        }
    }
}

pub struct Ocean {
    seed: Vec<Vec<(Z, Z, f32, [f32; 2])>>,
    pub air: Air,
}

#[derive(Default)]
struct Sheet {
    h: Vec<f32>,
    sx: Vec<f32>,
    sz: Vec<f32>,
    foam: Vec<f32>,
    var: f32,
}

pub struct Water {
    s: Vec<Sheet>,
    amp: f32,
    rings: Vec<[f32; 5]>,
}

impl Ocean {
    pub fn new() -> Ocean {
        let wind = 13.0f32;
        let wp = 0.855 * G / wind;
        let cut = [0.0, TAU / LEN[1] * 3.0, TAU / LEN[2] * 3.0, 1e9];
        let seed = (0..3)
            .map(|c| {
                let dk = TAU / LEN[c];
                let mut r = Rng::new(77 + c as u64);
                let mut amp = vec![[0f32; 2]; N * N];
                let wave = |i: usize| (if i < N / 2 { i as f32 } else { i as f32 - N as f32 }) * dk;
                for j in 0..N {
                    for i in 0..N {
                        let (kx, kz) = (wave(i), wave(j));
                        let k = kx.hypot(kz);
                        let (g1, g2) = (r.unit().max(1e-7), r.unit());
                        if k < 1e-6 || k < cut[c] || k >= cut[c + 1] {
                            continue;
                        }
                        let w = (G * k).sqrt();
                        let sig = if w < wp { 0.07 } else { 0.09 };
                        let peak = 3.3f32.powf((-(w - wp).powi(2) / (2.0 * sig * sig * wp * wp)).exp());
                        let s = 0.0081 * G * G / w.powi(5) * (-1.25 * (wp / w).powi(4)).exp() * peak;
                        let cos = (kx * 0.45 + kz * 0.893) / k;
                        let d = if cos > 0.0 { (cos * cos * 0.9 + 0.1) / 1.72 } else { 0.1 / 1.72 };
                        let var = s * (G / (2.0 * w)) / k * d * dk * dk;
                        let m = (var * 0.5).sqrt() * (-2.0 * g1.ln()).sqrt();
                        amp[j * N + i] = [m * (g2 * TAU).cos(), m * (g2 * TAU).sin()];
                    }
                }
                (0..N * N)
                    .map(|q| {
                        let (i, j) = (q % N, q / N);
                        let (kx, kz) = (wave(i), wave(j));
                        let k = kx.hypot(kz).max(1e-6);
                        let o = amp[(N - j) % N * N + (N - i) % N];
                        (amp[q], [o[0], -o[1]], (G * k).sqrt(), [kx / k, kz / k])
                    })
                    .collect()
            })
            .collect();
        Ocean { seed, air: Air::new() }
    }

    pub fn water(&self, t: f32) -> Water {
        let s = par(vec![0usize, 1, 2], |_, c| {
            let mut a = vec![[0f32; 2]; N * N];
            let mut b = vec![[0f32; 2]; N * N];
            for (q, (u, v, w, d)) in self.seed[c].iter().enumerate() {
                let (si, co) = (w * t).sin_cos();
                let h = [u[0] * co - u[1] * si + v[0] * co + v[1] * si, u[0] * si + u[1] * co - v[0] * si + v[1] * co];
                let dx = [d[0] * h[1], -d[0] * h[0]];
                let dz = [d[1] * h[1], -d[1] * h[0]];
                a[q] = [h[0] - dx[1], h[1] + dx[0]];
                b[q] = dz;
            }
            fft2(&mut a);
            fft2(&mut b);
            let cell = LEN[c] / N as f32;
            let chop = [1.25, 1.15, 0.9][c];
            let get = |x: f32, y: f32| {
                let (fx, fy) = (x.floor(), y.floor());
                let (u, v) = (x - fx, y - fy);
                let w = |k: f32| (k as i32).rem_euclid(N as i32) as usize;
                let (i, j, i1, j1) = (w(fx), w(fy), w(fx + 1.0), w(fy + 1.0));
                let f = |t: &[Z], k: usize| {
                    (t[j * N + i][k] * (1.0 - u) + t[j * N + i1][k] * u) * (1.0 - v)
                        + (t[j1 * N + i][k] * (1.0 - u) + t[j1 * N + i1][k] * u) * v
                };
                [f(&a, 0), f(&a, 1) * chop / cell, f(&b, 0) * chop / cell]
            };
            let mut o = Sheet {
                h: vec![0.0; N * N],
                sx: vec![0.0; N * N],
                sz: vec![0.0; N * N],
                foam: vec![0.0; N * N],
                var: 0.0,
            };
            for j in 0..N {
                for i in 0..N {
                    let (mut x, mut y) = (i as f32, j as f32);
                    let mut g = [0.0; 3];
                    for _ in 0..5 {
                        g = get(x, y);
                        (x, y) = (0.4 * x + 0.6 * (i as f32 - g[1]), 0.4 * y + 0.6 * (j as f32 - g[2]));
                    }
                    let q = j * N + i;
                    o.h[q] = g[0];
                    let (p, r) = (get(x + 1.0, y), get(x - 1.0, y));
                    let (m, n) = (get(x, y + 1.0), get(x, y - 1.0));
                    let jac = (1.0 + (p[1] - r[1]) * 0.5) * (1.0 + (m[2] - n[2]) * 0.5)
                        - (p[2] - r[2]) * (m[1] - n[1]) * 0.25;
                    o.foam[q] = jac;
                }
            }
            for j in 0..N {
                for i in 0..N {
                    let q = j * N + i;
                    let w = |a: usize, b: usize| o.h[b % N * N + a % N];
                    let (sx, sz) = (
                        (w(i + 1, j) - w(i + N - 1, j)) / (2.0 * cell),
                        (w(i, j + 1) - w(i, j + N - 1)) / (2.0 * cell),
                    );
                    (o.sx[q], o.sz[q]) = (sx, sz);
                    o.var += (sx * sx + sz * sz) / (N * N) as f32;
                }
            }
            o
        });
        let rings = SKIPS
            .iter()
            .filter(|k| t > k[0] && t < k[0] + 5.0)
            .map(|k| {
                let a = t - k[0];
                [k[1], k[2], 7.0 + 27.0 * a, 4.5 + 6.0 * a, 3.4 * (-a * 0.85).exp() * sm(0.0, 0.08, a)]
            })
            .collect();
        Water { s, amp: 0.42 + 0.30 * sm(0.4, 2.0, t - HIT), rings }
    }
}

#[inline(always)]
fn tile(t: &[f32], x: F, z: F, len: f32) -> F {
    let s = F::s(N as f32 / len);
    let (u, v) = (x * s, z * s);
    let (fu, fv) = (u.floor(), v.floor());
    let (a, b) = (u - fu, v - fv);
    let m = I::s(N as i32 - 1);
    let (i, j) = (fu.to_i(), fv.to_i());
    let (i0, j0, i1, j1) = (i & m, j & m, (i + I::s(1)) & m, (j + I::s(1)) & m);
    let n = I::s(N as i32);
    let p = F::gather(t, j0 * n + i0).mix(F::gather(t, j0 * n + i1), a);
    let q = F::gather(t, j1 * n + i0).mix(F::gather(t, j1 * n + i1), a);
    p.mix(q, b)
}

#[inline(always)]
pub fn noise(x: F, y: F) -> F {
    let (fx, fy) = (x.floor(), y.floor());
    let (u, v) = (x - fx, y - fy);
    let q = |a: F| a * a * (F::s(3.0) - F::s(2.0) * a);
    let (u, v) = (q(u), q(v));
    let (i, j) = (fx.to_i(), fy.to_i());
    let h = |a: i32, b: i32| ((i + I::s(a)) * I::s(0x27d4_eb2f) + (j + I::s(b)) * I::s(0x1656_67b1)).hash().unit();
    h(0, 0).mix(h(1, 0), u).mix(h(0, 1).mix(h(1, 1), u), v)
}

#[inline(always)]
pub fn noise3(p: V) -> F {
    let f = V(p.0.floor(), p.1.floor(), p.2.floor());
    let q = (p - f).map(|a| a * a * (F::s(3.0) - F::s(2.0) * a));
    let (i, j, k) = (f.0.to_i(), f.1.to_i(), f.2.to_i());
    let h = |a: i32, b: i32, c: i32| {
        ((i + I::s(a)) * I::s(0x27d4_eb2f) + (j + I::s(b)) * I::s(0x1656_67b1) + (k + I::s(c)) * I::s(0x5bd1_e995))
            .hash()
            .unit()
    };
    let side = |c: i32| h(0, 0, c).mix(h(1, 0, c), q.0).mix(h(0, 1, c).mix(h(1, 1, c), q.0), q.1);
    side(0).mix(side(1), q.2)
}

#[inline(always)]
pub fn fbm(mut x: F, mut y: F, oct: usize) -> F {
    let (mut s, mut a, mut n) = (F::s(0.0), 0.5, 0.0);
    for _ in 0..oct {
        s = s + noise(x, y) * F::s(a);
        n += a;
        a *= 0.5;
        (x, y) = (F::s(1.6) * x + F::s(1.2) * y + F::s(17.3), F::s(1.6) * y - F::s(1.2) * x + F::s(9.1));
    }
    s * F::s(1.0 / n)
}

impl Water {
    fn ripple(&self, x: F, z: F) -> (F, F, F) {
        let (mut h, mut gx, mut gz) = (F::s(0.0), F::s(0.0), F::s(0.0));
        for [cx, cz, front, wide, amp] in &self.rings {
            let (rx, rz) = (x - F::s(*cx), z - F::s(*cz));
            let r = (rx * rx + rz * rz).sqrt().max(F::s(0.5));
            let e = (r - F::s(*front)) * F::s(1.0 / wide);
            if e.abs().lt(F::s(2.6)).any() {
                let k = 3.6 / wide.sqrt();
                let env = (-(e * e)).exp() * F::s(*amp);
                let a = e * F::s(k);
                h = h + env * a.cos();
                let g = env * (e * F::s(-2.0) * a.cos() - a.sin() * F::s(k)) * F::s(1.0 / wide) / r;
                gx = gx + g * rx;
                gz = gz + g * rz;
            }
        }
        (h, gx, gz)
    }

    fn height(&self, x: F, z: F, t: F) -> F {
        let mut h = tile(&self.s[0].h, x, z, LEN[0]);
        let near = t.lt(F::s(700.0));
        if near.any() {
            h = h + near.sel(tile(&self.s[1].h, x, z, LEN[1]), F::s(0.0));
        }
        let near = t.lt(F::s(60.0));
        if near.any() {
            h = h + near.sel(tile(&self.s[2].h, x, z, LEN[2]), F::s(0.0));
        }
        h = h * F::s(self.amp);
        if !self.rings.is_empty() {
            h = h + self.ripple(x, z).0;
        }
        h
    }

    fn march(&self, o: V, d: V) -> (F, M) {
        let top = 7.0 * self.amp + self.rings.iter().map(|r| r[4]).fold(0.0, f32::max);
        let down = d.1.lt(F::s(-1e-5));
        let mut t = o.1.gt(F::s(top)).sel(down.sel((F::s(top) - o.1) / d.1, F::s(1e9)), F::s(0.05));
        let mut live = t.lt(F::s(2.0e4)) & (down | o.1.lt(F::s(top)));
        let mut hit = M::NONE;
        let mut last = t;
        for _ in 0..150 {
            let p = o + d * t;
            let gap = p.1 - self.height(p.0, p.2, t);
            let under = gap.lt(F::s(0.0)) & live;
            hit = hit | under;
            live = live & !under & t.lt(F::s(2.0e4)) & !(d.1.gt(F::s(0.0)) & p.1.gt(F::s(top)));
            if !live.any() {
                break;
            }
            last = live.sel(t, last);
            let step = (gap * F::s(0.55)).max(t * F::s(0.006) + F::s(0.12)).min(t * F::s(0.08) + F::s(7.0));
            t = live.sel(t + step, t);
        }
        let (mut a, mut b) = (last, t);
        for _ in 0..7 {
            let m = (a + b) * F::s(0.5);
            let p = o + d * m;
            let under = p.1.lt(self.height(p.0, p.2, m));
            b = under.sel(m, b);
            a = under.sel(a, m);
        }
        (hit.sel(b, F::s(1e9)), hit)
    }
}

pub struct Mood {
    dome: Dome,
    sun: C3,
    ray: C3,
    day: f32,
    t: f32,
}

const SIZE: f32 = 8.2;

pub fn ball(t: f32) -> C3 {
    if t < HIT {
        let u = ((t - 11.15) / (HIT - 11.15)).max(0.0);
        let up = 31.0 + 1.2 * sm(10.8, 11.1, t) * (1.0 - sm(11.1, 11.25, t));
        return [SKIPS[0][1], up - (up - 1.0) * u * u, SKIPS[0][2]];
    }
    if t >= 14.0 {
        return [SKIPS[4][1], 1.0 - 24.0 * (t - 14.0), SKIPS[4][2] + 4.0 * (t - 14.0)];
    }
    let k = SKIPS.iter().rposition(|s| t >= s[0]).unwrap();
    let u = (t - SKIPS[k][0]) / 0.5;
    [
        SKIPS[k][1] + (SKIPS[k + 1][1] - SKIPS[k][1]) * u,
        1.0 + ARCS[k] * 4.0 * u * (1.0 - u),
        SKIPS[k][2] + (SKIPS[k + 1][2] - SKIPS[k][2]) * u,
    ]
}

pub fn mood(sea: &Ocean, t: f32, eye: C3) -> Mood {
    let c = ball(t);
    let sun = unit(sub(c, eye));
    let sun = unit([sun[0], sun[1].max(0.004), sun[2]]);
    let day = 1.0 - sm(11.45, 12.05, t);
    let el = 3.6f32.to_radians();
    Mood {
        dome: Dome::new(&sea.air, [0.0, el.cos(), el.sin()], 0.05),
        sun,
        ray: sea.air.sun(6360.05, el.sin()),
        day,
        t,
    }
}

pub const FIRE: C3 = [1.0, 0.50, 0.16];
const MOON: C3 = [-0.42, 0.72, 0.55];
const PALE: C3 = [0.040, 0.078, 0.150];

impl Mood {
    fn sky(&self, d: V, fine: bool) -> V {
        let up = d.1.max(F::s(0.004));
        let night = 1.0 - self.day;
        let c =
            self.dome.sample(V(d.0, F::s(0.0) - d.2, up)) * V::s([1.16, 0.96, 1.02]) * F::s(0.012 + 0.988 * self.day)
                + V::s(PALE) * F::s(0.42 * night) * (F::s(1.0) - up * F::s(0.6));
        let k = F::s(2600.0) / (up + F::s(0.035));
        let (x, z) =
            (d.0 * k * F::s(0.00042) + F::s(self.t * 0.012 + 3.7), d.2 * k * F::s(0.00042) + F::s(self.t * 0.02));
        let oct = if fine { 6 } else { 3 };
        let w = fbm(x * F::s(0.7) + F::s(5.2), z * F::s(0.7), 3) - F::s(0.5);
        let a = fbm(x + w * F::s(1.6), z * F::s(1.9) + w * F::s(1.2), oct);
        let b = fbm(
            x + w * F::s(1.6) + F::s(self.sun[0] * 0.10),
            z * F::s(1.9) + w * F::s(1.2) + F::s(self.sun[2] * 0.16),
            oct.min(4),
        );
        let lo = 0.44 - 0.06 * night;
        let dens = a.sstep(lo, lo + 0.24);
        let lit = (F::s(0.55) + (a - b) * F::s(3.4)).sat();
        let cos = d.dot(V::s(self.sun)).max(F::s(0.0));
        let halo = cos.sq().sq().sq();
        let warm = V::s(self.ray) * V::s([1.0, 1.05, 1.5]);
        let sunny = warm * (F::s(0.085) + halo * F::s(0.34)) * lit * F::s(self.day);
        let dull = c * F::s(0.55) + V::s(PALE) * F::s(night) * lit * F::s(0.55);
        let fade = up.sstep(0.012, 0.10);
        let c =
            if fine && night > 0.0 { c + crate::hole::stars(d) * up.sstep(0.02, 0.25) * F::s(0.40 * night) } else { c };
        c.mix(dull + sunny, dens * fade * F::s(0.94))
    }
}

pub fn camera(t: f32, w: &Water) -> Cam {
    let y = track(&[[8.5, 5.2], [12.0, 5.2], [13.4, 8.4], [14.0, 6.0], [14.4, 2.0]], t);
    let z = track(&[[6.0, 20.0], [8.5, 0.0], [12.0, -28.0], [14.4, -36.0]], t);
    let hold = |z: f32| w.height(F::s(0.0), F::s(z), F::s(80.0)).arr()[0];
    let swell = [-9.0f32, -4.0, 1.0, 6.0].iter().map(|k| hold(z - 6.0 + k)).sum::<f32>() / 4.0;
    let hit = SKIPS
        .iter()
        .filter(|k| t > k[0])
        .map(|k| {
            let a = t - k[0];
            (-a * 7.0).exp() * (46.0 * a).sin() * 26.0 / (k[2] - z).abs()
        })
        .sum::<f32>();
    let eye = [2.0 * (t * 0.21).sin(), y + 0.85 * swell, z];
    let ahead = [0.0, -0.035, -1.0];
    let to = unit(sub(ball(t), eye));
    let chase = 0.72 * sm(12.6, 13.6, t);
    let look = unit(mix(ahead, [to[0], to[1] - 0.10, to[2]], chase));
    let mut cam = Cam::look(
        eye,
        add(eye, look),
        0.02 * hit - 0.10 * chase * to[0],
        track(&[[8.5, 46.0], [12.4, 46.0], [14.0, 58.0]], t),
    );
    cam.z = unit(add(cam.z, mul(cam.y, 0.05 * hit)));
    cam.y = cross(cam.x, cam.z);
    cam
}

const TAIL: C3 = [-128.0, 0.0, -400.0];
const SPAN: f32 = 27.0;

fn tail(t: f32) -> Option<(f32, f32)> {
    (9.35..10.95).contains(&t).then(|| {
        (
            track(&[[9.35, -40.0], [9.95, 13.0], [10.25, 16.0], [10.95, -46.0]], t),
            track(&[[9.35, 0.50], [10.0, 0.82], [10.4, 1.0], [10.95, 0.62]], t),
        )
    })
}

#[inline(always)]
fn fluke(u: F, v: F, tilt: f32) -> F {
    let one = F::s(1.0);
    let a = u.abs();
    let mid = F::s(0.20) + a.sqrt() * F::s(0.62) - a.sq().sq() * F::s(0.30);
    let half = (one - a.sq()).max(F::s(0.0)).sqrt() * (F::s(0.17) + a * F::s(0.10));
    let notch = (a.sq() * F::s(-160.0)).exp() * F::s(0.15);
    let y = v * F::s(1.0 / tilt);
    let wing = (half - (y - mid).abs()).min(mid + half - notch - y).min(one - a);
    let stem = (F::s(0.075) + (F::s(0.25) - y).max(F::s(0.0)).sq() * F::s(0.13) - a).min(F::s(0.34) - y);
    wing.max(stem)
}

pub fn shoot(t: f32, f: &mut Frame, spp: usize, sea: &Ocean) {
    let w = sea.water(t);
    let m = mood(sea, t, camera(t, &w).pos);
    let one = F::s(1.0);
    let nil = F::s(0.0);
    let var: Vec<f32> = w.s.iter().map(|s| s.var * w.amp * w.amp).collect();
    let night = 1.0 - m.day;
    let lamp = mul(FIRE, 1.5 * night);
    for s in 0..spp {
        let at = t + ((s as f32 + 0.5) / spp as f32 - 0.5) * 0.5 / 30.0;
        let cam = camera(at, &w);
        let orb = ball(at);
        f.pass(s, 1.0 / spp as f32, (t * 997.0) as u32, |x, y, _| {
            let (o, d) = cam.ray(x, y, nil, nil);
            let (h, hit) = w.march(o, d);
            let air = (h * F::s(-1.0 / (9000.0 - 4500.0 * night))).exp();
            let mut c = if hit.0 != 0xffff { m.sky(d, true) } else { V::s([0.0; 3]) };
            let p = o + d * h;
            if hit.any() {
                let near = |a: f32, b: f32| one - h.sstep(a, b);
                let fade = [near(2500.0, 9000.0), near(260.0, 1100.0), near(35.0, 170.0)];
                let (mut sx, mut sz, mut lost) = (nil, nil, nil);
                let mut foam = one;
                for k in 0..3 {
                    let q = F::s(w.amp) * fade[k];
                    sx = sx + tile(&w.s[k].sx, p.0, p.2, LEN[k]) * q;
                    sz = sz + tile(&w.s[k].sz, p.0, p.2, LEN[k]) * q;
                    lost = lost + (one - fade[k] * fade[k]) * F::s(var[k]);
                    let j = one - (one - tile(&w.s[k].foam, p.0, p.2, LEN[k])) * q;
                    foam = foam.min(one.mix(j, F::s([1.0, 0.95, 0.5][k])));
                }
                let crest = fbm(p.0 * F::s(0.9), p.2 * F::s(0.9), 3);
                let mut white = ((F::s(0.52) - foam) * F::s(2.6) + (crest - F::s(0.5)) * F::s(0.9)).sat() * F::s(0.9);
                if !w.rings.is_empty() {
                    let (_, gx, gz) = w.ripple(p.0, p.2);
                    sx = sx + gx;
                    sz = sz + gz;
                    let lace = fbm(p.0 * F::s(0.35), p.2 * F::s(0.35), 5);
                    for (k, r) in w.rings.iter().enumerate() {
                        let e = ((p.0 - F::s(r[0])).sq() + (p.2 - F::s(r[1])).sq()).sqrt();
                        let ago = at - SKIPS[k][0];
                        let patch =
                            (one - e * F::s(1.0 / (9.0 + 13.0 * ago.max(0.0)))).sat() * F::s((-ago * 0.55).exp());
                        let lip =
                            (nil - ((e - F::s(r[2])) * F::s(1.0 / 2.4)).sq()).exp() * F::s(0.55 * (-ago * 1.5).exp());
                        white = white.max(
                            ((lace - F::s(0.62)) * F::s(3.0) + patch * F::s(1.9) + lip * F::s(1.5)).sat()
                                * (patch + lip).sat().sqrt(),
                        );
                    }
                }
                let n = V(nil - sx, one, nil - sz).norm();
                let cos = (nil - n.dot(d)).max(F::s(0.03));
                let e = one - cos.min(one);
                let fr = F::s(0.02) + F::s(0.98) * e.sq().sq() * e * (one - (lost * F::s(2.0)).min(F::s(0.45)));
                let up = d + n * (cos * F::s(2.0));
                let up = V(up.0, up.1.abs().max(F::s(0.02)) + lost.sqrt() * F::s(0.30), up.2).norm();
                let sky = m.sky(up, false);
                let a2 = (lost + F::s(0.0016)) * F::s(1.3);
                let shine = |l: C3, a2: F| {
                    let hv = (V::s(unit(l)) - d).norm();
                    let nh = n.dot(hv).max(F::s(0.05));
                    let tan2 = (one - nh * nh) / (nh * nh);
                    let g = (nil - tan2 / a2).exp() / (a2 * nh.sq().sq() * F::s(PI)) * F::s(0.25);
                    let vh = (nil - hv.dot(d)).max(nil);
                    let fv = F::s(0.02) + F::s(0.98) * (one - vh).sq().sq() * (one - vh);
                    (g * fv / cos.max(F::s(0.12))).min(F::s(40.0))
                };
                let mut spark = V::s(m.ray) * shine(m.sun, a2) * F::s(m.day)
                    + V::s(PALE) * shine(MOON, a2 + F::s(0.01)) * F::s(4.0 * night);
                let lift = ((p.1 + F::s(1.0)) * F::s(0.16)).sat();
                let thru = d.dot(V::s(m.sun)).max(nil).sq() * lift * (one - n.1).sat() * F::s(3.0 * m.day);
                let mut body = V::s([0.004, 0.022, 0.030]) * F::s(0.55 * m.day + 0.16)
                    + V::s(m.ray) * V::s([0.02, 0.16, 0.13]) * thru * F::s(0.55);
                let amb = V::s(m.dome.flat) * F::s(0.26 * (0.04 + 0.96 * m.day)) + V::s(PALE) * F::s(1.2 * night);
                let mut lit = amb
                    + V::s(m.ray) * n.dot(V::s(m.sun)).max(nil) * F::s(0.30 * m.day)
                    + V::s(PALE) * n.dot(V::s(unit(MOON))).max(nil) * F::s(2.6 * night);
                if night > 0.0 {
                    let to = V::s(orb) - p;
                    let d2 = to.dot(to);
                    let tc = to.dot(up).max(nil);
                    let q = (d2 - tc * tc).max(nil);
                    let r2 = F::s(SIZE * SIZE);
                    let blur = tc.sq() * (lost * F::s(2.0) + F::s(0.0016)) + F::s(1.0);
                    let gleam = r2 / (r2 + blur) * ((r2 - q).min(nil) / blur).exp();
                    spark = spark + V::s(lamp) * gleam * (fr * F::s(1.5) + F::s(0.05));
                    let dist = d2.sqrt().max(F::s(SIZE));
                    let e = r2 / (dist * dist);
                    lit = lit + V::s(lamp) * e * (n.dot(to) / dist * F::s(0.7) + F::s(0.3)).max(nil) * F::s(1.3);
                    let flat = ((p.0 - F::s(orb[0])).sq() + (p.2 - F::s(orb[2])).sq()).sqrt();
                    let g = (flat * F::s(-1.0 / 21.0)).exp() * F::s((-(orb[1].max(0.0)) / 15.0).exp() * 1.25 * night);
                    body = body
                        + (V::s([0.10, 0.30, 0.24]) * g * g + V::s([0.004, 0.085, 0.105]) * g) * (F::s(0.45) + lift);
                }
                let mut q = body.mix(sky, fr) + spark;
                q = q.mix(lit * F::s(0.85), white);
                let far = m.sky(V(d.0, F::s(0.012), d.2), false);
                q = q.mix(far, one - air);
                c = hit.selv(q, c);
            }
            if let Some((up, tilt)) = tail(at) {
                let q = (F::s(TAIL[2]) - o.2) / d.2.min(F::s(-1e-3));
                let p = o + d * q;
                let (u, v) = ((p.0 - F::s(TAIL[0])) * F::s(1.0 / SPAN), (p.1 - F::s(up)) * F::s(1.0 / SPAN));
                let e = fluke(u, v, tilt);
                let edge = q * F::s(0.0010 / SPAN);
                let cover = (e / edge + F::s(0.5)).sat() * q.lt(h).sel(one, nil);
                let rim = (nil - e.max(nil) * F::s(1.0 / 0.030)).exp() * (u * F::s(0.6) + F::s(0.55)).sat();
                let wet = fbm(u * F::s(9.0), v * F::s(3.0) + F::s(at * 1.2), 4);
                let hide = V::s(m.dome.flat) * F::s(0.055) * (F::s(0.5) + wet)
                    + V::s(m.ray) * V::s([1.0, 0.8, 0.8]) * (rim * F::s(0.50) + wet.sq().sq() * F::s(0.09));
                c = c.mix(hide, cover);
            }
            let l = V::s(orb) - o;
            let tc = l.dot(d);
            let q = l.dot(l) - tc * tc;
            let gap = tc - (F::s(SIZE * SIZE) - q).max(nil).sqrt();
            let e = ((F::s(SIZE * SIZE) - q) * F::s(0.12 + 0.3 * night)).sat()
                * gap.lt(h).sel(one, nil)
                * tc.gt(nil).sel(one, nil);
            c = c.mix(V::s(m.ray) * F::s(34.0 * m.day) + V::s(mul(lamp, 1.1)) + V::s([0.02, 0.012, 0.004]), e);
            let halo = (nil - (q - F::s(SIZE * SIZE)).max(nil).sqrt() * F::s(1.0 / 16.0)).exp()
                * tc.gt(nil).sel(one, nil)
                * F::s(0.020 * night);
            c + V::s(FIRE) * halo
        });
    }
    spray(t, f, &camera(t, &w), &camera(t - 0.011, &w), lamp);
    if (8.9..11.4).contains(&t) {
        breath(t, f, &camera(t, &w), m.ray);
    }
}

fn breath(t: f32, f: &mut Frame, cam: &Cam, ray: C3) {
    let (w, h) = (f.w as f32, f.h as f32);
    let mut out = vec![];
    let warm = mul(ray, 0.10);
    for i in 0..2600u32 {
        let k = |m: u32| hash(i * 9 + m + 600_000);
        let u = t - 9.0 - 0.22 * k(1);
        if !(0.0..1.9).contains(&u) {
            continue;
        }
        let j = i % 46;
        let kj = |m: u32| hash(j * 5 + m + 640_000);
        let v = (12.0 + 34.0 * kj(1)) * (0.75 + 0.35 * k(2));
        let go = (1.0 - (-u * 2.2).exp()) / 2.2;
        let a = (kj(2) - 0.5) * 0.62 + (k(3) - 0.5) * 0.12;
        let p = [
            TAIL[0] - 40.0 + v * a * go * 1.4 + 2.2 * u * u,
            1.0 + v * go * 1.5 - 1.6 * u * u,
            TAIL[2] + 30.0 + 6.0 * (k(4) - 0.5),
        ];
        if let Some((x, z)) = spot(cam, w, h, p) {
            let r = (0.5 + 2.4 * u * (0.4 + k(5))) * z;
            push(
                &mut out,
                x,
                x,
                r,
                mul(warm, 0.085 / (1.0 + 4.0 * u * u) * (1.0 - sm(1.0, 1.9, u)) * sm(0.0, 0.08, u)),
                true,
            );
        }
    }
    for i in 0..1500u32 {
        let k = |m: u32| hash(i * 9 + m + 700_000);
        let b = 9.60 + 0.80 * k(1);
        let u = t - b;
        if !(0.0..0.75).contains(&u) {
            continue;
        }
        let Some((up, tilt)) = tail(b) else { continue };
        let e = 2.0 * k(2) - 1.0;
        let a = e.abs();
        let y = up + SPAN * tilt * (0.20 + 0.62 * a.sqrt() - 0.30 * a.powi(4) - 0.12);
        let p = [TAIL[0] + e * SPAN + 3.0 * (k(3) - 0.5) * u, y - 30.0 * u * u, TAIL[2] + 1.0];
        if p[1] < 0.0 {
            continue;
        }
        if let Some((x, z)) = spot(cam, w, h, p) {
            push(
                &mut out,
                x,
                [x[0], x[1] - 0.35 * z],
                (0.10 + 0.16 * k(4)) * z,
                mul(warm, 0.55 * (1.0 - sm(0.12, 0.45, u))),
                true,
            );
        }
    }
    splat(&mut f.px, f.w, f.h, &out);
}

fn spray(t: f32, f: &mut Frame, cam: &Cam, old: &Cam, lamp: C3) {
    let (w, h) = (f.w as f32, f.h as f32);
    let orb = ball(t);
    let mut out = vec![];
    const JETS: u32 = 38;
    for (n, s) in SKIPS.iter().enumerate() {
        let u = t - s[0];
        if !(0.0..2.4).contains(&u) {
            continue;
        }
        let big = [1.35, 1.0, 1.0, 1.0, 1.25][n];
        for i in 0..5200u32 {
            let k = |m: u32| hash(i * 9 + m + n as u32 * 40_000);
            let j = i % JETS;
            let kj = |m: u32| hash(j * 7 + m + n as u32 * 900);
            let mist = i % 17 == 0;
            let f = k(3).powf(0.8);
            let a =
                (j as f32 + 0.8 * kj(1)) / JETS as f32 * TAU + (k(1) - 0.5) * (0.05 + 0.22 * k(2).powi(3)) * (1.0 + u);
            let rise = (9.0 + 27.0 * kj(2).powf(1.7)) * big * (0.18 + 0.82 * f) * if mist { 0.6 } else { 1.0 };
            let side = (2.0 + (3.0 + 8.0 * kj(3)) * f + 3.0 * (k(4) - 0.5)) * big;
            let at = |u: f32| {
                [
                    s[1] + a.sin() * (6.2 + side * u),
                    0.2 + rise * u - 12.0 * u * u,
                    s[2] + a.cos() * (6.2 + side * u) + 11.0 * u * f,
                ]
            };
            let (p, q) = (at(u), at((u - 0.011).max(0.0)));
            if p[1] < -0.3 {
                continue;
            }
            if let (Some((x, z)), Some((y, _))) = (spot(cam, w, h, p), spot(old, w, h, q)) {
                let d = sub(orb, p);
                let warm = SIZE * SIZE / (dot(d, d) + SIZE * SIZE);
                let size = if mist {
                    1.2 + 4.0 * u
                } else {
                    0.045 + 0.22 * k(5).powi(4) + 0.10 * (1.0 - f) * (1.0 - sm(0.1, 0.6, u))
                };
                let r = size * z;
                let run = (x[0] - y[0]).hypot(x[1] - y[1]);
                let life = 1.0 - sm(1.3, 2.4, u);
                let far = h * 0.5 / cam.tan / z;
                let e = add(mul(lamp, 0.42 * warm / (1.0 + far.recip() * 22.0)), [0.050, 0.080, 0.140]);
                let gain = if mist {
                    0.05 * (-u * 1.6).exp()
                } else {
                    1.6 * (r / 0.55).min(1.0) * (r.max(0.55) * 2.0 / (r.max(0.55) * 2.0 + run)).max(0.2)
                };
                push(&mut out, x, y, r.min(90.0), mul(e, gain * life * sm(1.0, 5.0, far)), true);
            }
        }
    }
    splat(&mut f.px, f.w, f.h, &out);
}
