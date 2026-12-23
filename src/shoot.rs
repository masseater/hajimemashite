use crate::scene::*;
use crate::wide::*;

#[derive(Clone, Copy)]
pub struct Cam {
    pub pos: C3,
    pub x: C3,
    pub y: C3,
    pub z: C3,
    pub tan: f32,
    pub lens: f32,
    pub focus: f32,
}

impl Cam {
    pub fn look(pos: C3, at: C3, roll: f32, fov: f32) -> Cam {
        let z = unit(sub(at, pos));
        let up = if z[1].abs() > 0.9995 { [0.0, 0.0, -1.0] } else { [0.0, 1.0, 0.0] };
        let x = unit(cross(z, up));
        let y = cross(x, z);
        let (s, c) = roll.sin_cos();
        let (x, y) = (add(mul(x, c), mul(y, s)), sub(mul(y, c), mul(x, s)));
        Cam { pos, x, y, z, tan: (fov.to_radians() * 0.5).tan(), lens: 0.0, focus: 1.0 }
    }
    pub fn aim(pos: C3, at: C3, up: C3, fov: f32) -> Cam {
        let z = unit(sub(at, pos));
        let x = unit(cross(z, up));
        Cam { pos, x, y: cross(x, z), z, tan: (fov.to_radians() * 0.5).tan(), lens: 0.0, focus: 1.0 }
    }
    pub fn see(&self, p: C3) -> [f32; 3] {
        let d = sub(p, self.pos);
        let z = dot(d, self.z);
        [dot(d, self.x) / (z * self.tan), dot(d, self.y) / (z * self.tan), z]
    }
    #[inline(always)]
    pub fn ray(&self, x: F, y: F, u: F, v: F) -> (V, V) {
        let k = F::s(self.tan);
        let d = V::s(self.z) + V::s(self.x) * (x * k) + V::s(self.y) * (y * k);
        if self.lens <= 0.0 {
            return (V::s(self.pos), d.norm());
        }
        let r = u.sqrt() * F::s(self.lens);
        let a = v * F::s(std::f32::consts::TAU);
        let off = V::s(self.x) * (r * a.cos()) + V::s(self.y) * (r * a.sin());
        (V::s(self.pos) + off, (d * F::s(self.focus) - off).norm())
    }
}

#[derive(Clone, Copy)]
pub struct Rnd {
    key: I,
    s: i32,
    n: i32,
}

impl Rnd {
    #[inline(always)]
    pub fn new(x: I, y: I, s: usize, seed: u32) -> Rnd {
        Rnd {
            key: (x * I::s(1973) + y * I::s(0x9277) + I::s(seed.wrapping_mul(0x5851_f42d) as i32)).hash(),
            s: s as i32,
            n: 0,
        }
    }
    #[inline(always)]
    pub fn two(&mut self) -> (F, F) {
        let n = self.n;
        self.n += 1;
        let a = (self.key + I::s(n * 0x3c6e_f35 + 11)).hash();
        let b = (a + I::s(0x1234_567)).hash();
        if n > 4 {
            let k = I::s(self.s * 0x2545_f49 + 7);
            return ((a + k).hash().unit(), (b + k).hash().unit());
        }
        let s = (self.s * [1, 3, 7, 5, 11][n as usize]) as f64;
        let f = |u: F, k: f64| (u + F::s((s * k).fract() as f32)).fract();
        (f(a.unit(), 0.754_877_666_246_692_7), f(b.unit(), 0.569_840_290_998_053_3))
    }
}

pub struct Frame {
    pub cap: f32,
    pub w: usize,
    pub h: usize,
    pub px: Vec<C3>,
}

impl Frame {
    pub fn new(w: usize, h: usize) -> Frame {
        Frame { w, h, cap: 24.0, px: vec![[0.0; 3]; w * h] }
    }
    pub fn pass(&mut self, s: usize, k: f32, seed: u32, f: impl Fn(F, F, &mut Rnd) -> V + Sync) {
        let (w, h, cap) = (self.w, self.h, self.cap);
        par_rows(&mut self.px, w * 4, |by, band| {
            let lane = I::load(&core::array::from_fn(|i| (i % 4) as i32));
            let line = I::load(&core::array::from_fn(|i| (by * 4 + i / 4) as i32));
            for bx in 0..w / 4 {
                let ix = lane + I::s(bx as i32 * 4);
                let mut r = Rnd::new(ix, line, s, seed);
                let (u, v) = r.two();
                let x = (ix.to_f() + u) * F::s(2.0 / h as f32) - F::s(w as f32 / h as f32);
                let y = F::s(1.0) - (line.to_f() + v) * F::s(2.0 / h as f32);
                let c = f(x, y, &mut r);
                let c = [c.0.arr(), c.1.arr(), c.2.arr()];
                for i in 0..16 {
                    let q = (i / 4) * w + bx * 4 + i % 4;
                    if q < band.len() {
                        let peak = c[0][i].max(c[1][i]).max(c[2][i]);
                        let g = if peak.is_finite() { k * (cap / peak.max(cap)) } else { 0.0 };
                        for ch in 0..3 {
                            band[q][ch] += c[ch][i].max(0.0) * g;
                        }
                    }
                }
            }
        });
    }
}

pub struct Key {
    pub at: C3,
    pub size: f32,
    pub glow: C3,
}

pub struct Studio<'a> {
    pub scene: &'a Scene,
    pub keys: &'a [Key],
    pub sky: &'a (dyn Fn(V, F) -> V + Sync),
    pub gloss: f32,
    pub paint: Paint<'a>,
    pub deep: usize,
}

pub fn plain(_: u8, _: &Prim, _: V, _: V, _: M, _: &mut Surf) {}

#[inline(always)]
pub fn frame(n: V) -> (V, V) {
    let one = F::s(1.0);
    let s = n.2.lt(F::s(0.0)).sel(-one, one);
    let a = -(s + n.2).rcp();
    let b = n.0 * n.1 * a;
    (V(one + s * n.0 * n.0 * a, s * b, -(s * n.0)), V(b, s + n.1 * n.1 * a, -n.1))
}

#[inline(always)]
pub fn cosine(n: V, u: F, v: F) -> V {
    let (t, b) = frame(n);
    let r = u.sqrt();
    let a = v * F::s(std::f32::consts::TAU);
    (t * (r * a.cos()) + b * (r * a.sin()) + n * (F::s(1.0) - u).sqrt()).norm()
}

#[inline(always)]
pub fn ggx(n: V, rough: F, u: F, v: F) -> V {
    let (t, b) = frame(n);
    let a2 = rough.sq().sq();
    let c2 = (F::s(1.0) - u) / (F::s(1.0) + (a2 - F::s(1.0)) * u);
    let s = (F::s(1.0) - c2).sqrt();
    let a = v * F::s(std::f32::consts::TAU);
    (t * (s * a.cos()) + b * (s * a.sin()) + n * c2.sqrt()).norm()
}

impl Studio<'_> {
    pub fn lamps(&self, o: V, d: V) -> V {
        let mut c = V::s([0.0; 3]);
        for k in self.keys {
            let l = V::s(k.at) - o;
            let t = l.dot(d);
            let q = l - d * t;
            let e = (F::s(1.05) - (q.dot(q) * F::s(1.0 / (k.size * k.size))).sqrt()) * F::s(10.0);
            c = c + V::s(k.glow) * (t.gt(F::s(0.0)).sel(e.sat(), F::s(0.0)));
        }
        c
    }

    pub fn light(&self, mut o: V, mut d: V, r: &mut Rnd) -> V {
        let one = F::s(1.0);
        let nil = F::s(0.0);
        let mut thr = V::s([1.0; 3]);
        let mut col = V::s([0.0; 3]);
        let mut act = M::ALL;
        let mut keen = M::ALL;
        let mut haze = nil;
        let mut was = V::s([0.0; 3]);
        let mut flat = M::NONE;
        for b in 0..=self.deep {
            let h = self.scene.trace(o, d, F::s(FAR), act);
            let hit = h.some() & act;
            let miss = act & !hit;
            if miss.any() {
                let e =
                    (self.sky)(flat.selv(was, d), flat.sel(F::s(9.0), haze)) + self.lamps(o, d) * keen.sel(one, nil);
                col = miss.selv(col + thr * e, col);
            }
            act = hit;
            if !act.any() {
                break;
            }
            let s = self.scene.surf(o, d, &h, act, self.paint);
            col = act.selv(col + thr * s.glow, col);
            if b == self.deep {
                break;
            }
            let n = s.n;
            let (u, v) = r.two();
            let m = ggx(n, s.rough * F::s(self.gloss), u, v);
            let cos = (-m.dot(d)).max(F::s(0.02)).min(one);
            let f = (one - cos).sq();
            let f = f * f * (one - cos);
            let f0 = V(
                F::s(0.045).mix(s.base.0, s.metal),
                F::s(0.045).mix(s.base.1, s.metal),
                F::s(0.045).mix(s.base.2, s.metal),
            );
            let fr = f0.map(|x| x + (one - x) * f * (one - s.rough * F::s(0.8)));
            let pf = s.metal.max(s.coat * fr.1).min(one);
            let ps = s.coat.gt(nil).sel(pf.max(F::s(0.22)), pf);
            let (up_s, up_d) = (pf / ps.max(F::s(1e-4)), (one - pf) / (one - ps).max(F::s(1e-4)));
            let up_d = s.metal.gt(F::s(0.5)).sel(one, up_d);
            let (w, _) = r.two();
            let shiny = w.lt(ps) & act;
            let dull = act & !shiny;
            let side = n.dot(d).gt(nil).sel(-one, one);
            let up = n * side;
            let p = s.p + up * F::s(2e-4) * h.t.max(one);
            let (u, v) = r.two();
            if dull.any() {
                for k in self.keys {
                    let l = V::s(k.at) - p;
                    let ld = l.len();
                    let dir = l * ld.rcp();
                    let (tx, ty) = frame(dir);
                    let rad = u.sqrt() * F::s(k.size);
                    let a = v * F::s(std::f32::consts::TAU);
                    let q = l + tx * (rad * a.cos()) + ty * (rad * a.sin());
                    let far = q.len();
                    let w = q * far.rcp();
                    let cos = w.dot(up);
                    let m = cos.gt(nil) & dull;
                    if m.any() {
                        let dark = self.scene.shadow(p, w, far, m);
                        let e = cos * F::s(k.size * k.size) / (far * far + F::s(k.size * k.size));
                        col = (m & !dark).selv(col + thr * s.base * V::s(k.glow) * (e * up_d), col);
                    }
                }
            }
            let gloss = d + m * (cos * F::s(2.0));
            let soft = cosine(up, u, v);
            let tint = s.metal.gt(F::s(0.5)).selv(fr, V::s([1.0; 3]));
            thr = thr * shiny.selv(tint * up_s, s.base * up_d);
            d = shiny.selv(gloss, soft).norm();
            let into = d.dot(up).lt(nil);
            act = act & !(into & shiny);
            o = p;
            keen = shiny & keen;
            haze = shiny.sel(haze + s.rough * F::s(1.0 - self.gloss), haze);
            flat = dull;
            was = up;
            if !act.any() {
                break;
            }
        }
        col
    }
}
