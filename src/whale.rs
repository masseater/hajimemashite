use crate::scene::*;
use crate::sea::{fbm, noise3};
use crate::wide::*;

pub const BITE: f32 = 21.5;
const COME: f32 = 19.0;
const LEAVE: f32 = 23.0;

#[derive(Clone, Copy)]
pub struct Whale {
    lamp: C3,
    turn: (f32, f32),
    upper: (f32, f32),
    lower: (f32, f32),
    fin: C3,
    wide: C3,
    pub glow: f32,
    tight: f32,
    lid: f32,
}

#[inline(always)]
fn oval(p: V, r: C3) -> F {
    let a = V(p.0 * F::s(1.0 / r[0]), p.1 * F::s(1.0 / r[1]), p.2 * F::s(1.0 / r[2]));
    let b = V(a.0 * F::s(1.0 / r[0]), a.1 * F::s(1.0 / r[1]), a.2 * F::s(1.0 / r[2]));
    let k = a.len();
    k * (k - F::s(1.0)) / b.len().max(F::s(1e-4))
}

#[inline(always)]
fn melt(a: F, b: F, k: f32) -> F {
    let h = (F::s(k) - (a - b).abs()).max(F::s(0.0)) * F::s(1.0 / k);
    a.min(b) - h * h * F::s(k * 0.25)
}

#[inline(always)]
fn carve(a: F, b: F, k: f32) -> F {
    -melt(-a, -b, k)
}

struct Parts {
    d: F,
    comb: F,
    bowl: F,
    inner: F,
    roof: F,
    under: F,
    fold: F,
}

pub fn at(t: f32) -> Option<Whale> {
    if !(COME..LEAVE).contains(&t) {
        return None;
    }
    let y = track(
        &[
            [COME, 74.0],
            [19.7, 40.0],
            [20.5, 13.0],
            [21.1, 7.5],
            [BITE, 6.0],
            [21.9, 2.0],
            [22.7, -13.0],
            [23.2, -19.0],
        ],
        t,
    );
    let x = track(&[[COME, 1.4], [21.0, 1.0], [BITE, 0.7], [23.2, 0.6]], t);
    let open = track(
        &[
            [COME, 0.10],
            [19.5, 0.25],
            [20.2, 1.0],
            [20.8, 0.97],
            [21.2, 0.52],
            [21.5, 0.0],
            [21.62, 0.035],
            [21.8, 0.0],
        ],
        t,
    );
    let (u, l, yaw) = ((open * 25.0).to_radians(), (open * 56.0).to_radians(), 72f32.to_radians());
    let flap = 0.35 * (t * 2.6).sin();
    let fin = unit([0.30 + 0.5 * flap, -0.72, 0.62]);
    let wide = unit(cross(fin, unit([1.0, 0.25, -0.2])));
    Some(Whale {
        lamp: [x, y, 0.0],
        turn: (yaw.sin(), yaw.cos()),
        upper: (u.sin(), u.cos()),
        lower: (l.sin(), l.cos()),
        fin,
        wide,
        glow: sm(21.05, BITE, t),
        tight: track(&[[21.0, 1.5], [22.2, 1.25], [23.0, 0.35]], t),
        lid: 1.0 - 0.5 * sm(21.92, 22.0, t) * (1.0 - sm(22.06, 22.16, t)),
    })
}

impl Whale {
    #[inline(always)]
    fn local(&self, p: V) -> V {
        let (s, c) = (F::s(self.turn.0), F::s(self.turn.1));
        V(p.0 * c - p.2 * s + F::s(self.lamp[0]), p.1 + F::s(self.lamp[1]), p.0 * s + p.2 * c)
    }
    #[inline(always)]
    fn parts(&self, p: V, fine: bool) -> Parts {
        let nil = F::s(0.0);
        let one = F::s(1.0);
        let (us, uc) = (F::s(self.upper.0), F::s(self.upper.1));
        let (ls, lc) = (F::s(self.lower.0), F::s(self.lower.1));
        let az = p.2.abs();
        let (ux, uy) = (p.0 * uc + p.1 * us, p.1 * uc - p.0 * us);
        let (lx, ly) = (p.0 * lc - p.1 * ls, p.1 * lc + p.0 * ls);
        let arch = ux - (F::s(0.010) * (uy - F::s(6.0)).sq() - F::s(1.5));
        let mut roof = oval(V(arch, uy - F::s(3.0), p.2), [1.5, 14.6, 4.2]);
        let mut outer = oval(V(lx - F::s(0.2), ly - F::s(2.2), p.2), [4.5, 15.6, 4.9]);
        let inner = oval(V(lx - F::s(0.2), ly - F::s(2.5), p.2), [4.0, 15.0, 4.4]);
        let mut trunk = oval(V(p.0 + F::s(0.2), p.1 + F::s(21.0), p.2), [6.0, 34.0, 5.7]);
        let mut fold = nil;
        if fine && (outer.min(trunk).min(roof)).lt(F::s(0.8)).any() {
            let groove = |x: F, y: F| {
                let a = p.2.atan2(x + F::s(1.0));
                let g = (a * F::s(19.0)).sin();
                (nil - g * g * F::s(9.0)).exp()
                    * x.sstep(-0.4, 1.2)
                    * (one - y.sstep(11.0, 14.5))
                    * y.sstep(-34.0, -26.0)
            };
            let (ga, gb) = (groove(lx, ly), groove(p.0, p.1));
            outer = outer + ga * F::s(0.17);
            trunk = trunk + gb * F::s(0.17);
            fold = outer.lt(trunk).sel(ga, gb);
            let (ky, kz) = (uy * F::s(1.0 / 1.9), az * F::s(1.0 / 1.45));
            let odd = (kz + F::s(0.5)).floor() * F::s(0.5);
            let (ey, ez) =
                ((ky + odd - (ky + odd + F::s(0.5)).floor()) * F::s(1.9), (kz - (kz + F::s(0.5)).floor()) * F::s(1.45));
            let knob = (nil - (ey * ey + ez * ez) * F::s(11.0)).exp() * uy.sstep(3.0, 5.0) * arch.lt(nil).sel(one, nil);
            roof = roof - knob * F::s(0.20);
        }
        let bowl = carve(carve(carve(outer, -inner, 0.35), F::s(0.2) - lx, 0.4), F::s(-2.6) - ly, 1.2);
        let cave = oval(V(p.0 - F::s(1.0), p.1 - F::s(5.5), p.2), [4.0, 9.0, 3.9]);
        trunk = carve(carve(trunk, -cave, 0.8), (p.1 - F::s(1.6) - p.0 * F::s(0.95)) * F::s(0.725), 3.0);
        let q = V(p.0 - F::s(0.8), p.1 + F::s(9.0), az - F::s(4.2));
        let (along, side) = (V::s(self.fin), V::s(self.wide));
        let thin = V::s(cross(self.fin, self.wide));
        let reach = q.dot(along) - F::s(6.2);
        let bow = reach.sq() * F::s(0.018);
        let mut fin = oval(V(reach, q.dot(side) + bow, q.dot(thin)), [7.0, 1.55, 0.42]);
        if fine && fin.lt(F::s(0.6)).any() {
            fin = fin - (q.dot(side) - F::s(0.7)).sstep(0.0, 0.7) * (reach * F::s(3.1)).sin().sq() * F::s(0.16);
        }
        let gaze = V(p.0 + F::s(0.9), p.1 + F::s(3.2), az - F::s(5.15)).len();
        trunk = trunk - (nil - ((gaze - F::s(0.95)) * F::s(4.2)).sq()).exp() * F::s(0.20);
        let mut d = melt(trunk, roof, 3.6);
        d = melt(d, bowl, 1.3);
        d = melt(d, fin, 0.9);
        d = d.min(gaze - F::s(0.72 * self.lid));
        let e = (one - ((uy - F::s(3.0)) * F::s(1.0 / 14.6)).sq()).max(F::s(0.02)).sqrt();
        let hang = arch - F::s(0.3);
        let wall = (az - (e * F::s(4.2) - F::s(0.65) - arch.max(nil) * F::s(0.30))).abs() - F::s(0.15);
        const GAP: f32 = 0.52;
        let row = uy * F::s(1.0 / GAP);
        let rib = ((row - row.floor() - F::s(0.5)).abs() * F::s(GAP) - F::s(0.115)).max(nil - uy).max(uy - F::s(16.6));
        let comb = wall.max(hang - (F::s(0.9) + e * F::s(2.7))).max(nil - arch).max(rib);
        Parts { d: d.min(comb), comb, bowl, inner, roof, under: arch, fold }
    }

    #[inline(always)]
    fn dist(&self, p: V, fine: bool) -> F {
        let q = self.local(p);
        let far = oval(V(q.0, q.1 + F::s(12.0), q.2), [24.0, 48.0, 24.0]);
        if far.gt(F::s(4.0)).0 == 0xffff {
            return far + F::s(1.0);
        }
        far.gt(F::s(4.0)).sel(far + F::s(1.0), self.parts(q, fine).d)
    }

    pub fn march(&self, o: V, d: V, far: F) -> (F, M) {
        let mut t = F::s(1.0);
        let mut live = M::ALL;
        let mut hit = M::NONE;
        for _ in 0..110 {
            let s = self.dist(o + d * t, true);
            let near = s.lt(F::s(0.008) + t * F::s(0.0005)) & live;
            hit = hit | near;
            live = live & !near & t.lt(far);
            if !live.any() {
                break;
            }
            t = live.sel(t + s * F::s(0.72), t);
        }
        (t, hit & t.lt(far))
    }

    pub fn clear(&self, p: V, size: f32, steps: usize) -> F {
        let l = p.len().max(F::s(1e-3));
        let d = p * (-l.rcp());
        let end = l - F::s(size * 1.02);
        let k = l * F::s(1.0 / size);
        let mut t = F::s(0.12);
        let mut see = F::s(1.0);
        for _ in 0..steps {
            let s = self.dist(p + d * t, false);
            let live = t.lt(end);
            see = live.sel(see.min(s * k / t), see);
            if !(live & see.gt(F::s(0.0))).any() {
                break;
            }
            t = t + (s * F::s(0.85)).max(F::s(0.10)).min(F::s(4.0));
        }
        let v = see.sat();
        v * v * (F::s(3.0) - F::s(2.0) * v)
    }

    pub fn skin(&self, o: V, d: V, t: F, lamp: C3, dim: f32, now: f32) -> V {
        let nil = F::s(0.0);
        let one = F::s(1.0);
        let w = o + d * t;
        let e = F::s(0.02) + t * F::s(0.0007);
        let a = |x: f32, y: f32, z: f32| {
            let k = V::s([x, y, z]);
            k * self.dist(w + k * e, true)
        };
        let n = (a(1.0, -1.0, -1.0) + a(-1.0, -1.0, 1.0) + a(-1.0, 1.0, -1.0) + a(1.0, 1.0, 1.0)).norm();
        let p = self.local(w);
        let q = self.parts(p, true);
        let spot = fbm(p.2 * F::s(0.32) + F::s(7.0), p.1 * F::s(0.30) + p.0 * F::s(0.23), 5);
        let grain = noise3(p * F::s(2.6)) * F::s(0.5) + noise3(p * F::s(7.0)) * F::s(0.5);
        let belly = (p.0 * F::s(0.30) + (spot - F::s(0.5)) * F::s(3.0) - F::s(0.15)).sstep(0.0, 0.9);
        let dark = V::s([0.030, 0.040, 0.052]) * (F::s(0.55) + grain * F::s(0.9));
        let pale = V::s([0.50, 0.47, 0.42]) * (F::s(0.70) + grain * F::s(0.5)) * (one - q.fold * F::s(0.78));
        let mut base = dark.mix(pale, belly);
        let comb = q.comb.lt(q.d + F::s(0.02));
        let lining = (q.inner.abs().lt(F::s(0.55)) & q.bowl.lt(F::s(0.2)))
            | (q.roof.lt(F::s(0.35)) & q.under.gt(F::s(0.35)))
            | (p.1.gt(F::s(-4.0)) & p.0.abs().lt(F::s(3.4)) & p.2.abs().lt(F::s(3.4)) & n.1.gt(F::s(0.4)));
        let flesh = V::s([0.62, 0.20, 0.17]) * (F::s(0.6) + grain * F::s(0.8));
        base = lining.selv(flesh, base);
        base = comb.selv(V::s([0.34, 0.25, 0.13]) * (F::s(0.5) + grain), base);
        let l = w * F::s(-1.0);
        let far = l.len();
        let w2 = l * far.rcp();
        const R: f32 = 3.0;
        let e = F::s(R * R) / (far * far + F::s(R * R));
        let cos = n.dot(w2);
        let wrap = ((cos + F::s(0.18)) * F::s(1.0 / 1.18)).max(nil);
        let see = self.clear(w + n * F::s(0.10), R, 26);
        let hv = (w2 - d).norm();
        let nh = n.dot(hv).max(F::s(0.05));
        let a2 = F::s(0.10);
        let shine = (nil - (one - nh * nh) / (nh * nh * a2)).exp() * F::s(0.30) * cos.max(nil);
        let up = n.1 * F::s(0.5) + F::s(0.5);
        let amb = V::s([0.0060, 0.0210, 0.0360])
            * ((up.sq() * F::s(1.9 * dim) + F::s(0.22 * dim)) * F::s(1.0 + 1.9 * (1.0 - sm(21.15, 21.6, now))));
        let rim = (one + n.dot(d)).max(nil);
        let edge = V::s([0.0012, 0.0060, 0.0115])
            * (rim.sq() * rim * F::s(1.6 * dim * (1.0 + 1.2 * (1.0 - sm(21.15, 21.6, now)))));
        let gaze = V(p.0 + F::s(0.9), p.1 + F::s(3.2), p.2.abs() - F::s(5.15));
        let eye = gaze.len().lt(F::s(0.78));
        base = eye.selv(V::s([0.012, 0.009, 0.007]), base);
        let catch = (V::s(unit([0.25, 0.75, 0.35])) - d).norm().dot(n).max(nil);
        let catch = eye.sel(catch.sq().sq().sq().sq().sq().sq(), nil);
        let mut c = base * (V::s(lamp) * (e * wrap * see * F::s(4.4)) + amb)
            + V::s(lamp) * (shine * e * see * F::s(1.3))
            + edge;
        if self.glow > 0.0 {
            let r = (p - V::s(self.lamp)).len();
            let g = ((F::s(4.9) - r) * F::s(1.0 / self.tight)).min(nil).exp() * F::s(self.glow);
            let vein = F::s(0.45) + q.fold * F::s(1.5) + (spot - F::s(0.4)).max(nil) * F::s(1.6);
            c = c
                + V::s([1.0, 0.25, 0.045]) * (g * vein * F::s(1.7))
                + V::s([1.0, 0.50, 0.16]) * (g * g * g * F::s(0.55));
        }
        c + V::s([0.55, 0.80, 1.0]) * (catch * F::s(1.6 * (1.0 - sm(22.3, 22.8, now))))
    }
}
