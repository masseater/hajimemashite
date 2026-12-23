use crate::glyph::{Font, RES};
use crate::scene::*;
use crate::sea::{fbm, noise};
use crate::shoot::*;
use crate::wide::*;

const P: f32 = 32.0;
const RING: f32 = 417.6;
const WORDS: &str = "月光星夜花月海月夜光音点星海光点";

pub struct Signs {
    sdf: Vec<f32>,
    words: [i32; 16],
}

impl Signs {
    pub fn new(f: &Font) -> Signs {
        let mut ids: Vec<char> = vec![];
        let mut sdf = vec![];
        let words = WORDS
            .chars()
            .map(|c| {
                ids.iter().position(|x| *x == c).unwrap_or_else(|| {
                    ids.push(c);
                    sdf.extend_from_slice(&f.sdf[f.id(c)]);
                    ids.len() - 1
                }) as i32
            })
            .collect::<Vec<_>>();
        Signs { sdf, words: core::array::from_fn(|i| words[i]) }
    }
    #[inline(always)]
    fn at(&self, word: I, x: F, y: F) -> F {
        let k = I::lut16(&self.words, word);
        let n = RES as f32;
        let i = ((x * F::s(0.8333) * F::s(0.5) + F::s(0.5)) * F::s(n)).clamp(0.0, n - 1.0).to_i();
        let j = ((y * F::s(0.8333) * F::s(0.5) + F::s(0.5)) * F::s(n)).clamp(0.0, n - 1.0).to_i();
        F::gather(&self.sdf, (k * I::s(RES as i32) + j) * I::s(RES as i32) + i)
    }
}

struct Town {
    curl: f32,
    u: f32,
    beat: f32,
    dance: f32,
    t: f32,
}

const AVE: f32 = 13.0;

#[inline(always)]
fn widen(q: V) -> V {
    V(q.0 - q.0.clamp(-AVE, AVE), q.1, q.2)
}

#[derive(Clone, Copy)]
struct Lot {
    x: F,
    z: F,
    half: F,
    h: F,
    step: F,
    seed: I,
}

impl Town {
    #[inline(always)]
    fn flat(&self, p: V) -> (V, F) {
        if self.curl < 1e-6 {
            return (V(p.0, p.1, F::s(self.u) - p.2), F::s(1.0));
        }
        let r = 1.0 / self.curl;
        let (s, y) = (F::s(0.0) - p.2, F::s(r) - p.1);
        let rho = (s * s + y * y).sqrt();
        let a = s.atan2(y);
        (V(p.0, F::s(r) - rho, F::s(self.u) + a * F::s(r)), rho * F::s(self.curl))
    }

    #[inline(always)]
    fn lot(&self, i: I, j: I) -> Lot {
        let (bi, bj) = (i.sar(1), j.sar(1));
        let hb = (bi * I::s(0x1f1f_1f1f) + bj * I::s(0x27d4_eb2f)).hash();
        let hc = (i * I::s(0x3c6e_f372) + j * I::s(0x5bd1_e995u32 as i32)).hash();
        let merged = hb.unit().lt(F::s(0.36));
        let seed = merged.seli(hb + I::s(77), hc);
        let (a, b, c) = (seed.unit(), (seed + I::s(1)).hash().unit(), (seed + I::s(2)).hash().unit());
        let inner = merged.sel(F::s(0.0), F::s(1.2));
        let half = F::s(P * 0.5) - (F::s(10.0) + inner) * F::s(0.5);
        let shift = (F::s(10.0) - inner) * F::s(0.5);
        let one = F::s(1.0);
        let odd = |k: I| (k & I::s(1)).to_f() * F::s(-2.0) + one;
        let away = ((bi.to_f() + F::s(0.5)).abs() * F::s(P / 420.0)).min(F::s(2.2));
        let tall = b.sq().sq() * F::s(250.0) * (F::s(1.15) - away * F::s(0.42)).max(F::s(0.12));
        let mut h = F::s(16.0) + a * F::s(52.0) + tall + merged.sel(F::s(26.0), F::s(0.0));
        if self.dance > 0.0 {
            let hop = ((c * F::s(6.283) + F::s(self.beat * 3.1416)).sin()).abs();
            h = h * (one + F::s(self.dance) * (hop * F::s(1.1) - F::s(0.35)));
        }
        if self.curl > 0.0 {
            let c = (self.curl * RING).min(1.0);
            h = (h * F::s(1.0 - 0.38 * c)).min(F::s(420.0 - 215.0 * c));
        }
        Lot {
            x: (i.to_f() + F::s(0.5)) * F::s(P) + shift * odd(i),
            z: (j.to_f() + F::s(0.5)) * F::s(P) + shift * odd(j),
            half,
            h,
            step: c,
            seed,
        }
    }

    #[inline(always)]
    fn tiers(l: &Lot) -> [(F, F); 3] {
        let a = l.step.lt(F::s(0.62));
        let b = l.step.lt(F::s(0.34));
        [
            (l.half, a.sel(l.h * F::s(0.62), l.h)),
            (l.half * F::s(0.78), b.sel(l.h * F::s(0.86), l.h)),
            (l.half * F::s(0.5), l.h),
        ]
    }

    #[inline(always)]
    fn dist(&self, q: V) -> F {
        let q = widen(q);
        let k = F::s(1.0 / P);
        let (i, j) = ((q.0 * k).floor(), (q.2 * k).floor());
        let l = self.lot(i.to_i(), j.to_i());
        let (x, z) = ((q.0 - l.x).abs(), (q.2 - l.z).abs());
        let nil = F::s(0.0);
        let mut d = F::s(1e9);
        for (w, h) in Town::tiers(&l) {
            let (a, b, c) = (x - w, q.1 - h, z - w);
            let (pa, pb, pc) = (a.max(nil), b.max(nil), c.max(nil));
            d = d.min((pa * pa + pb * pb + pc * pc).sqrt() + a.max(b).max(c).min(nil));
        }
        let edge = |a: F, i: F| {
            let u = (a - i * F::s(P)).max(nil);
            let odd = (i.to_i() & I::s(1)).to_f();
            (u + F::s(9.6) - odd * F::s(8.3)).min((F::s(P) - u).max(nil) + F::s(1.3) + odd * F::s(8.3))
        };
        d.min(edge(q.0, i)).min(edge(q.2, j)).min(q.1)
    }

    fn march(&self, o: V, d: V, steps: usize, far: f32) -> (F, M) {
        let mut t = F::s(0.5);
        let mut live = M::ALL;
        let mut hit = M::NONE;
        for _ in 0..steps {
            let (q, k) = self.flat(o + d * t);
            let s = self.dist(q);
            let near = s.lt(t * F::s(0.0006) + F::s(0.02)) & live;
            hit = hit | near;
            live = live
                & !near
                & t.lt(F::s(far))
                & !(q.1.gt(F::s(420.0)) & d.1.gt(F::s(0.0)) & F::s(self.curl).lt(F::s(1e-6)));
            if !live.any() {
                break;
            }
            let high = (q.1 - F::s(421.0 - 215.0 * (self.curl * RING).min(1.0))).max(F::s(0.0));
            t = live.sel(t + s.max(high) * k.clamp(0.25, 1.0) * F::s(0.96), t);
        }
        (t, hit)
    }
}

fn hue(h: F) -> V {
    let t = |a: [f32; 6]| {
        let k = (h * F::s(6.0)).floor().clamp(0.0, 5.0).to_i();
        F::lut16(&core::array::from_fn(|i| a[i.min(5)]), k)
    };
    V(
        t([1.0, 0.05, 1.0, 0.25, 0.02, 1.0]),
        t([0.05, 0.55, 0.36, 0.10, 0.90, 0.62]),
        t([0.42, 1.0, 0.04, 1.0, 0.62, 0.22]),
    )
}

impl Town {
    fn glow(&self, q: V) -> V {
        let a = noise(q.0 * F::s(0.006) + F::s(4.0), q.2 * F::s(0.006));
        let b = noise(q.0 * F::s(0.009) + F::s(40.0), q.2 * F::s(0.009));
        V::s([1.0, 0.30, 0.55])
            .mix(V::s([0.12, 0.45, 1.0]), a.sstep(0.35, 0.65))
            .mix(V::s([1.0, 0.52, 0.16]), b.sstep(0.55, 0.8))
    }

    fn face(&self, q: V, t: F, pix: f32, signs: &Signs) -> V {
        let q = widen(q);
        let nil = F::s(0.0);
        let one = F::s(1.0);
        let k = F::s(1.0 / P);
        let l = self.lot((q.0 * k).floor().to_i(), (q.2 * k).floor().to_i());
        let (x, z) = (q.0 - l.x, q.2 - l.z);
        let mut best = F::s(1e9);
        let (mut w, mut h) = (l.half, l.h);
        for (a, b) in Town::tiers(&l) {
            let d = (x.abs() - a).max(z.abs() - a).max(q.1 - b).abs();
            let m = d.lt(best);
            best = m.sel(d, best);
            w = m.sel(a, w);
            h = m.sel(b, h);
        }
        let roof = (q.1 - h).abs().lt(F::s(0.10) + t * F::s(0.0008));
        let side = x.abs().gt(z.abs());
        let u = side.sel(z, x);
        let v = q.1;
        let r = |n: i32| (l.seed + I::s(n)).hash().unit();
        let (r1, r2, r3, r4) = (r(11), r(12), r(13), r(14));
        let (wx, wy) = (r1.gt(F::s(0.55)).sel(F::s(2.5), F::s(1.55)), F::s(3.3));
        let (cu, cv) = ((u / wx).floor(), (v / wy).floor());
        let (fu, fv) = (u / wx - cu, v / wy - cv);
        let cell =
            (l.seed + cu.to_i() * I::s(0x1656_67b1) + cv.to_i() * I::s(0x27d4_eb2f) + side.seli(I::s(5), I::s(9)))
                .hash();
        let row = (l.seed + cv.to_i() * I::s(0x3344_5511)).hash().unit();
        let busy = F::s(0.06) + r2 * r2 * F::s(0.55);
        let lit = cell.unit().lt(busy) | row.lt(F::s(0.10));
        let pane = (fu - F::s(0.5)).abs().lt(F::s(0.40)) & (fv - F::s(0.52)).abs().lt(F::s(0.33));
        let foot = t * F::s(pix);
        let blur = (foot / wx).sstep(0.30, 0.95);
        let gain = F::s(0.35) + (cell + I::s(3)).hash().unit() * F::s(1.35);
        let drape = (cell + I::s(8)).hash().unit();
        let veil = fu.gt(drape * F::s(1.6)).sel(F::s(0.45), one) * (F::s(0.62) + fv * F::s(0.55));
        let mull = ((fu - F::s(0.5)).abs() - F::s(0.02)).lt(nil) & r1.gt(F::s(0.55));
        let sharp = (lit & pane & !mull).sel(gain * veil * F::s(1.25), nil);
        let mean = busy * F::s(0.36);
        let warm = V::s([1.0, 0.63, 0.30]).mix(V::s([0.62, 0.80, 1.0]), r3.sstep(0.50, 0.62));
        let warm = r4.gt(F::s(0.90)).selv(hue(r3), warm);
        let mut c = warm * (sharp.mix(mean, blur) * F::s(1.15));
        let edge = roof.sel((w - x.abs()).min(w - z.abs()), (w - u.abs()).min(h - v)).max(nil);
        let trim = r4.lt(F::s(0.30));
        let line = trim.sel((one - edge / (F::s(0.30) + foot * F::s(0.8))).sat(), nil);
        let tube = hue(r(21));
        c = c + tube * line * F::s(5.0);
        let ad = r(22).lt(F::s(0.55)) & v.gt(F::s(9.0)) & v.lt(F::s(25.0)) & u.abs().lt(F::s(8.0)) & !roof;
        if ad.any() {
            let (a, b) = (u * F::s(1.0 / 8.0), (v - F::s(17.0)) * F::s(1.0 / 8.0));
            let kind = r(23);
            let led = (foot * F::s(9.0)).sstep(0.5, 1.2);
            let (px, py) = ((a * F::s(36.0)).floor(), (b * F::s(36.0)).floor());
            let (la, lb) = ((a * F::s(36.0) - px - F::s(0.5)), (b * F::s(36.0) - py - F::s(0.5)));
            let dot = ((F::s(0.46) - (la * la + lb * lb).sqrt()) * F::s(6.0)).sat().mix(F::s(0.6), led);
            let (a, b) = (px * F::s(1.0 / 36.0), py * F::s(1.0 / 36.0));
            let wave = (a * F::s(7.0) + (b * F::s(4.0) + F::s(self.t * 5.0) + r1 * F::s(9.0)).sin() * F::s(1.6)
                - F::s(self.t * 6.0))
            .sin();
            let bars = b
                .lt(noise(((a + one) * F::s(5.0)).floor() + r1 * F::s(50.0), F::s(self.beat * 2.0)) * F::s(2.0)
                    - F::s(1.0))
                .sel(one, -one);
            let ring = ((a * a + b * b).sqrt() * F::s(8.0) - F::s(self.t * 10.0)).sin();
            let s = kind.lt(F::s(0.33)).sel(wave, kind.lt(F::s(0.66)).sel(bars, ring));
            let e = (a.abs().max(b.abs())).lt(F::s(0.97)).sel(one, nil);
            let col = (hue(r(24)) * s.sstep(0.0, 0.9) + hue(r(25)) * (nil - s).sstep(0.55, 1.0) * F::s(0.8)) * dot;
            let s = one;
            c = ad.selv(col * (s * e * F::s(2.6)) + V::s([0.006; 3]), c);
        }
        let near = t.lt(F::s(420.0));
        let post = r(26).lt(F::s(0.62))
            & near
            & !roof
            & v.gt(F::s(7.0))
            & v.lt(F::s(27.0))
            & (u - w * F::s(0.72)).abs().lt(F::s(2.5))
            & !ad;
        if post.any() {
            let g = (F::s(27.0) - v) * F::s(0.2);
            let n = g.floor();
            let (a, b) = ((u - w * F::s(0.72)) * F::s(0.4), (g - n) * F::s(2.0) - one);
            let a = side.sel(x.gt(nil).sel(a, -a), z.gt(nil).sel(-a, a));
            let word = (r(27) * F::s(8.0)).floor() * F::s(2.0) + (n * F::s(0.5)).fract() * F::s(2.0);
            let s = signs.at(word.to_i(), a * F::s(1.12), b * F::s(1.12));
            let ink = (F::s(0.5) - s * F::s(26.0)).sat();
            let frame = a.abs().gt(F::s(0.93)).sel(one, nil);
            let tone = hue(r(28));
            let flip = r(29).lt(F::s(0.5));
            let on = flip.sel((one - ink) * F::s(0.9), (ink + frame).sat());
            c = post.selv(tone * (on * F::s(3.4) + F::s(0.03)), c);
        }
        let grid = (F::s(0.25)
            + ((fu - F::s(0.5)).abs() - F::s(0.40))
                .sstep(-0.02, 0.03)
                .max(((fv - F::s(0.52)).abs() - F::s(0.33)).sstep(-0.02, 0.03))
                * F::s(0.75))
        .mix(F::s(0.7), blur);
        let dim = V::s([0.004, 0.005, 0.009]) * grid
            + self.glow(q)
                * (((nil - v * F::s(1.0 / 16.0)).exp() * F::s(0.13)
                    + (nil - v * F::s(1.0 / 70.0)).exp() * F::s(0.012))
                    * grid);
        let shop = v.lt(F::s(4.6)) & v.gt(F::s(0.7)) & (u * F::s(1.0 / 6.5)).fract().gt(F::s(0.07)) & !roof;
        let sid =
            (l.seed + (u * F::s(1.0 / 6.5)).floor().to_i() * I::s(0x2f31_77a1) + side.seli(I::s(3), I::s(8))).hash();
        let band = v.gt(F::s(3.5));
        let ware = noise(u * F::s(1.9) + r1 * F::s(80.0), v * F::s(2.6)).sstep(0.25, 0.8);
        let sale = band.selv(
            hue((sid + I::s(4)).hash().unit()) * F::s(2.6),
            (V::s([1.0, 0.72, 0.42]).mix(V::s([0.75, 0.9, 1.0]), (sid + I::s(6)).hash().unit().sstep(0.5, 0.6)))
                * (F::s(0.30) + ware * F::s(1.5)),
        );
        c = (shop & sid.unit().lt(F::s(0.8))).selv(sale, c);
        let top = V::s([0.008, 0.010, 0.016]) + tube * line * F::s(3.0);
        roof.selv(top, c + dim)
    }

    fn road(&self, q: V, t: F) -> V {
        let nil = F::s(0.0);
        let one = F::s(1.0);
        let two = F::s(2.0 * P);
        let main = q.0.abs().lt(F::s(AVE + 9.0));
        let q2 = widen(q);
        let lane = |a: F| a - ((a / two) + F::s(0.5)).floor() * two;
        let x = main.sel(q.0, lane(q2.0));
        let z = lane(q2.2);
        let (id_x, id_z) = (main.sel(nil, (q2.0 / two + F::s(0.5)).floor()), (q2.2 / two + F::s(0.5)).floor());
        let mut c = self.glow(q2) * F::s(0.020);
        let wide = (t * F::s(0.0011)).max(F::s(0.12));
        let mut cars = |across: F, along: F, id: F, m: M| {
            let dir = across.gt(nil).sel(one, -one);
            let row = (across.abs() * F::s(1.0 / 4.6)).floor();
            let m = m & row.lt(F::s(4.0));
            let s = along * dir;
            let gap = F::s(23.0);
            let speed = F::s(15.0) + dir * F::s(2.0) + row * F::s(3.0);
            let off = s + F::s(self.t) * speed + id * F::s(7.7) + row * F::s(9.1);
            let k = (off / gap).floor();
            let h = ((k + id * F::s(31.0) + dir * F::s(1000.0) + row * F::s(333.0)).to_i()).hash().unit();
            let e = (off / gap - k - F::s(0.5)) * gap + (h - F::s(0.5)) * F::s(12.0);
            let on = h.lt(F::s(0.78)) & m;
            let a = (across.abs() - (row + F::s(0.5)) * F::s(4.6)).abs() - F::s(0.7);
            let head =
                (nil - (a * a / (wide * wide + F::s(0.05)) + (e - F::s(2.2)) * (e - F::s(2.2)) / F::s(0.5))).exp();
            let beam = (nil - (a * a * F::s(0.35) + (e + F::s(4.0)) * (e + F::s(4.0)) * F::s(0.07))).exp();
            let tail =
                (nil - (a * a / (wide * wide + F::s(0.06)) + (e - F::s(6.6)) * (e - F::s(6.6)) / F::s(0.3))).exp();
            let body = ((a + F::s(0.7)).abs().lt(F::s(0.95)) & (e - F::s(4.4)).abs().lt(F::s(2.2)) & on).sel(one, nil);
            c = c * (one - body * F::s(0.85))
                + V::s([1.0, 0.92, 0.78]) * on.sel(head * F::s(7.0) + beam * F::s(0.40), nil)
                + V::s([1.0, 0.05, 0.03]) * on.sel(tail * F::s(6.0), nil);
        };
        cars(x, q2.2, id_x, x.abs().lt(main.sel(F::s(AVE + 7.0), F::s(9.0))));
        cars(z, q2.0, id_z + F::s(400.0), z.abs().lt(F::s(9.0)) & x.abs().gt(F::s(9.0)) & !main);
        let mark = (x.abs() * F::s(1.0 / 4.6)).fract();
        let line = (mark - F::s(0.5)).abs().gt(F::s(0.48))
            & x.abs().lt(F::s(15.0))
            & x.abs().gt(F::s(2.0))
            & (q.2 * F::s(0.1)).fract().lt(F::s(0.45))
            & main;
        let mid = (x.abs() - F::s(0.18)).abs().lt(F::s(0.06)) & main;
        let zebra = (z.abs() - F::s(12.0)).abs().lt(F::s(1.7)) & (x * F::s(0.9)).fract().lt(F::s(0.5)) & main;
        c + V::s([0.10, 0.10, 0.09]) * ((line | mid | zebra) & t.lt(F::s(220.0))).sel(one, nil)
    }

    fn sky(&self, d: V) -> V {
        let up = d.1.max(F::s(0.0));
        let k = F::s(1.0) / (up + F::s(0.12));
        let n = fbm(d.0 * k * F::s(1.6) + F::s(self.t * 0.03), d.2 * k * F::s(1.6), 5);
        let base = V::s([0.055, 0.032, 0.075]).mix(V::s([0.006, 0.010, 0.026]), up.sstep(0.0, 0.55));
        base * (F::s(0.55) + n.sstep(0.35, 0.8) * F::s(1.1))
    }

    fn haze(&self, q: V) -> V {
        self.glow(widen(q)) * F::s(0.050)
    }
}

pub fn pose(t: f32) -> (Cam, f32, f32) {
    let y = track(
        &[
            [22.8, 2900.0],
            [24.0, 2250.0],
            [25.5, 1280.0],
            [26.8, 430.0],
            [27.6, 140.0],
            [28.4, 40.0],
            [29.5, 11.0],
            [31.0, 5.5],
            [32.6, 20.0],
            [33.6, 70.0],
            [35.0, 215.0],
            [36.5, 262.0],
            [38.4, 330.0],
            [40.0, 417.6],
            [41.5, 417.6],
        ],
        t,
    );
    let u = track(
        &[
            [22.8, 0.0],
            [26.4, 12.0],
            [27.3, 60.0],
            [28.2, 150.0],
            [29.5, 300.0],
            [31.0, 465.0],
            [33.0, 680.0],
            [34.5, 830.0],
            [36.5, 1000.0],
            [38.5, 1110.0],
            [40.5, 1150.0],
            [41.5, 1155.0],
        ],
        t,
    );
    let x = track(&[[28.0, 0.0], [29.7, 7.0], [31.0, -7.5], [32.4, 6.0], [34.0, 0.0], [38.0, 0.0], [41.5, 60.0]], t);
    let pitch = track(
        &[
            [22.8, -89.5],
            [26.2, -88.0],
            [27.3, -58.0],
            [28.4, -14.0],
            [29.6, 2.0],
            [31.0, 5.0],
            [32.2, 6.0],
            [33.4, 12.0],
            [34.8, -9.0],
            [36.6, 6.0],
            [38.6, 6.0],
            [40.0, 0.0],
            [41.5, 0.0],
        ],
        t,
    )
    .to_radians();
    let yaw = track(&[[29.0, 0.0], [30.3, -4.0], [31.7, 4.0], [33.0, 0.0], [37.6, 0.0], [40.2, 90.0], [41.5, 90.0]], t)
        .to_radians();
    let roll = track(
        &[
            [22.8, 1.5],
            [26.6, 0.0],
            [28.6, 0.0],
            [29.6, -0.30],
            [31.0, 0.34],
            [32.4, -0.26],
            [33.8, 0.0],
            [38.0, 0.0],
            [39.4, 0.35],
            [41.0, 0.0],
        ],
        t,
    );
    let fov = track(&[[22.8, 62.0], [26.0, 70.0], [28.5, 84.0], [33.0, 84.0], [36.0, 88.0], [40.0, 86.0]], t);
    let curl = sm(34.0, 38.8, t).powf(1.3) / RING;
    let (sp, cp) = pitch.sin_cos();
    let (sy, cy) = yaw.sin_cos();
    let f = [cp * sy, sp, -cp * cy];
    let right = [cy, 0.0, sy];
    let up = cross(right, f);
    let mut c = Cam::look([x, y, 0.0], add([x, y, 0.0], [0.0, 0.0, -1.0]), 0.0, fov);
    let (rs, rc) = roll.sin_cos();
    c.z = f;
    c.x = add(mul(right, rc), mul(up, rs));
    c.y = sub(mul(up, rc), mul(right, rs));
    (c, u, curl)
}

pub fn shoot(t: f32, f: &mut Frame, spp: usize, signs: &Signs) {
    let nil = F::s(0.0);
    let one = F::s(1.0);
    let pix = 1.0 / f.h as f32;
    for s in 0..spp {
        let at = t + ((s as f32 + 0.5) / spp as f32 - 0.5) * 0.5 / 30.0;
        let (cam, u, curl) = pose(at);
        let front = if at < 25.0 { 5200.0 * ((at - 23.0).max(0.0) / 1.9).powf(1.5) } else { 1e9 };
        let beat = at * 2.0;
        let town = Town { curl, u, beat, dance: 0.9 * sm(36.0, 38.5, at), t: at };
        let moon = {
            let a = add(cam.pos, mul(unit([0.42, 0.52, -1.0]), 1500.0));
            let b = [cam.pos[0] + 820.0, RING, 0.0];
            mix(a, b, sm(34.5, 39.5, at))
        };
        let size = 62.0 - 16.0 * sm(34.5, 39.5, at);
        let far = if curl > 0.0 { 2600.0 } else { 4200.0 };
        f.pass(s, 1.0 / spp as f32, (t * 997.0) as u32, |x, y, r| {
            let (o, d) = cam.ray(x, y, nil, nil);
            let (h, hit) = town.march(o, d, if curl > 0.0 { 210 } else { 140 }, far);
            let (q, _) = town.flat(o + d * h);
            let ground = hit & q.1.lt(F::s(0.25) + h * F::s(0.0007));
            let wall = hit & !ground;
            let mut c = town.sky(d);
            if wall.any() {
                c = wall.selv(town.face(q, h, pix * 1.7, signs), c);
            }
            if ground.any() {
                let mut g = town.road(q, h);
                let near = ground & h.lt(F::s(900.0));
                if near.any() && curl < 1e-6 {
                    let (a, _) = r.two();
                    let p = o + d * h;
                    let rip = (noise(p.0 * F::s(1.3), q.2 * F::s(1.3)) - F::s(0.5)) * F::s(0.05);
                    let e =
                        V(d.0 + rip, d.1.abs().max(F::s(0.004)) * (F::s(0.72) + a * F::s(0.56)), d.2 + rip * F::s(0.5))
                            .norm();
                    let o2 = V(p.0, p.1.max(nil) + F::s(0.3), p.2);
                    let (h2, hit2) = town.march(o2, e, 48, 700.0);
                    let (q2, _) = town.flat(o2 + e * h2);
                    let up = hit2 & q2.1.gt(F::s(0.4));
                    let back = up.selv(town.face(q2, h + h2, pix * 1.7, signs), town.sky(e));
                    let k = one - d.1.abs().min(one);
                    let fr = F::s(0.16) + F::s(0.74) * k.sq() * k;
                    let wet = fbm(p.0 * F::s(0.12), q.2 * F::s(0.12), 3).sstep(0.30, 0.55) * F::s(0.6) + F::s(0.4);
                    g = near.selv(g + back * fr * wet, g);
                }
                c = ground.selv(g, c);
            }
            let end = h.min(F::s(far));
            let dy = d.1.abs().max(F::s(1e-3));
            let low = q.1.min(F::s(cam.pos[1])).max(nil);
            let col = if curl < 1e-6 {
                ((nil - low * F::s(1.0 / 60.0)).exp() * (one - (nil - end * dy * F::s(1.0 / 60.0)).exp()) * F::s(60.0)
                    / dy)
                    .min(end)
            } else {
                end * F::s(0.8)
            };
            let fog = one - (nil - col * F::s(1.0 / 520.0) - end * F::s(1.0 / 3600.0)).exp();
            let (qm, _) = town.flat(o + d * (end * F::s(0.6)));
            let mist = town.haze(qm) + V::s([0.010, 0.013, 0.034]);
            c = c.mix(mist, fog * hit.sel(one, F::s(0.55)));
            let l = V::s(moon) - o;
            let tc = l.dot(d);
            let b = (l.dot(l) - tc * tc).max(nil).sqrt();
            let see = tc.gt(nil) & (tc.lt(h) | !hit);
            let disc = ((F::s(size) - b) * F::s(0.35)).sat();
            let sp = (o + d * tc - V::s(moon)) * F::s(1.0 / size);
            let mare = fbm(sp.0 * F::s(1.6) + sp.2 * F::s(1.6) + F::s(3.0), sp.1 * F::s(1.6) + F::s(8.0), 4);
            let halo = (nil - b * F::s(1.0 / (size * 1.6))).exp() * F::s(0.16);
            c = c + V::s([0.75, 0.85, 1.0]) * see.sel(halo, nil);
            c = c.mix(V::s([1.0, 0.98, 0.93]) * (F::s(1.9) - mare.sstep(0.45, 0.68) * F::s(0.55)), see.sel(disc, nil));
            if front < 5000.0 {
                let p = o + d * h;
                let r = (p.0 * p.0 + p.2 * p.2).sqrt();
                let on = ((F::s(front) - r) * F::s(1.0 / 420.0)).sat();
                let lip = (nil - ((r - F::s(front - 60.0)) * F::s(1.0 / 110.0)).sq()).exp() * F::s(1.8);
                let seed = (nil - (r * F::s(1.0 / 9.0)).sq()).exp() * F::s(40.0 * (1.0 - sm(23.2, 24.2, at)));
                c = c * (on + lip) + V::s([1.0, 0.62, 0.26]) * seed;
            }
            c
        });
    }
}
