use crate::wide::*;

const RG: f32 = 6360.0;
const RT: f32 = 6440.0;
const RAY: [f32; 3] = [7.2e-3, 13.4e-3, 30.0e-3];
const OZO: [f32; 3] = [1.90e-3, 1.74e-3, 0.10e-3];
const MIE_S: f32 = 3.2e-3;
const MIE_A: f32 = 0.45e-3;
const G: f32 = 0.78;
type C3 = [f32; 3];

fn density(h: f32) -> (f32, f32, f32) {
    ((-h / 8.0).exp(), (-h / 1.2).exp(), (1.0 - (h - 25.0).abs() / 15.0).max(0.0))
}
fn extinction(h: f32) -> C3 {
    let (r, m, o) = density(h);
    core::array::from_fn(|c| RAY[c] * r + (MIE_S + MIE_A) * m + OZO[c] * o)
}
fn exit(r: f32, mu: f32, top: f32) -> f32 {
    -r * mu + (r * r * (mu * mu - 1.0) + top * top).max(0.0).sqrt()
}
fn ground(r: f32, mu: f32) -> Option<f32> {
    let d = r * r * (mu * mu - 1.0) + RG * RG;
    (d >= 0.0 && mu < 0.0).then(|| (-r * mu - d.sqrt()).max(0.0))
}
fn phase_r(c: f32) -> f32 {
    3.0 / (16.0 * std::f32::consts::PI) * (1.0 + c * c)
}
fn phase_m(c: f32) -> f32 {
    let g2 = G * G;
    3.0 / (8.0 * std::f32::consts::PI) * (1.0 - g2) * (1.0 + c * c) / ((2.0 + g2) * (1.0 + g2 - 2.0 * G * c).powf(1.5))
}

pub struct Air {
    trans: Vec<C3>,
    multi: Vec<C3>,
}
const TWD: usize = 256;
const THD: usize = 64;
const MS: usize = 32;

fn tex(t: &[C3], w: usize, h: usize, u: f32, v: f32) -> C3 {
    let x = (u.clamp(0.0, 1.0) * (w - 1) as f32).min(w as f32 - 1.001);
    let y = (v.clamp(0.0, 1.0) * (h - 1) as f32).min(h as f32 - 1.001);
    let (i, j) = (x as usize, y as usize);
    let (a, b) = (x - i as f32, y - j as f32);
    core::array::from_fn(|c| {
        (t[j * w + i][c] * (1.0 - a) + t[j * w + i + 1][c] * a) * (1.0 - b)
            + (t[(j + 1) * w + i][c] * (1.0 - a) + t[(j + 1) * w + i + 1][c] * a) * b
    })
}

impl Air {
    pub fn new() -> Air {
        let hh = (RT * RT - RG * RG).sqrt();
        let mut trans = vec![[0f32; 3]; TWD * THD];
        par_rows(&mut trans, TWD, |j, row| {
            let rho = hh * j as f32 / (THD - 1) as f32;
            let r = (rho * rho + RG * RG).sqrt();
            for (i, o) in row.iter_mut().enumerate() {
                let (dmin, dmax) = (RT - r, rho + hh);
                let d = dmin + (dmax - dmin) * i as f32 / (TWD - 1) as f32;
                let mu = if d <= 0.0 { 1.0 } else { ((hh * hh - rho * rho - d * d) / (2.0 * r * d)).clamp(-1.0, 1.0) };
                let mut s = [0f32; 3];
                let n = 64;
                for k in 0..n {
                    let t = d * (k as f32 + 0.5) / n as f32;
                    let e = extinction((r * r + t * t + 2.0 * r * mu * t).sqrt() - RG);
                    for c in 0..3 {
                        s[c] += e[c] * d / n as f32;
                    }
                }
                *o = s.map(|v| (-v).exp());
            }
        });
        let mut air = Air { trans, multi: vec![] };
        let mut multi = vec![[0f32; 3]; MS * MS];
        par_rows(&mut multi, MS, |j, row| {
            let r = RG + 0.01 + (RT - RG - 0.02) * (j as f32 / (MS - 1) as f32).powi(2);
            for (i, o) in row.iter_mut().enumerate() {
                let mus = 2.0 * i as f32 / (MS - 1) as f32 - 1.0;
                let sun = [(1.0 - mus * mus).max(0.0).sqrt(), 0.0, mus];
                let (mut l2, mut fm) = ([0f32; 3], [0f32; 3]);
                let nd = 64;
                for q in 0..nd {
                    let z = 1.0 - 2.0 * (q as f32 + 0.5) / nd as f32;
                    let a = q as f32 * 2.399_963;
                    let s = (1.0 - z * z).sqrt();
                    let (l, f) = air.march(r, [s * a.cos(), s * a.sin(), z], sun, 20, true);
                    for c in 0..3 {
                        l2[c] += l[c] / nd as f32;
                        fm[c] += f[c] / nd as f32;
                    }
                }
                *o = core::array::from_fn(|c| l2[c] / (1.0 - fm[c].min(0.97)));
            }
        });
        air.multi = multi;
        air
    }

    pub fn trans(&self, r: f32, mu: f32) -> C3 {
        let hh = (RT * RT - RG * RG).sqrt();
        let rho = (r * r - RG * RG).max(0.0).sqrt();
        let d = exit(r, mu, RT);
        let (dmin, dmax) = (RT - r, rho + hh);
        tex(&self.trans, TWD, THD, (d - dmin) / (dmax - dmin), rho / hh)
    }

    pub fn sun(&self, r: f32, mu: f32) -> C3 {
        let hor = -(1.0 - (RG / r).powi(2)).max(0.0).sqrt();
        let k = ((mu - hor) / 0.009 + 0.5).clamp(0.0, 1.0);
        let t = self.trans(r, mu.max(hor));
        t.map(|v| v * k * k * (3.0 - 2.0 * k))
    }

    fn march(&self, r: f32, d: C3, sun: C3, steps: usize, iso: bool) -> (C3, C3) {
        let hit = ground(r, d[2]);
        let len = hit.unwrap_or_else(|| exit(r, d[2], RT));
        let cs = d[0] * sun[0] + d[1] * sun[1] + d[2] * sun[2];
        let (pr, pm) = if iso { (0.079_577_47, 0.079_577_47) } else { (phase_r(cs), phase_m(cs)) };
        let (mut l, mut f, mut t) = ([0f32; 3], [0f32; 3], [1f32; 3]);
        let mut a = 0.0;
        for k in 0..steps {
            let b = len * if iso { (k + 1) as f32 / steps as f32 } else { ((k + 1) as f32 / steps as f32).powi(2) };
            let (dt, m) = (b - a, a + (b - a) * 0.35);
            a = b;
            let rr = (r * r + m * m + 2.0 * r * d[2] * m).sqrt().max(RG);
            let mus = ((r * sun[2] + m * cs) / rr).clamp(-1.0, 1.0);
            let h = rr - RG;
            let (dr, dm, _) = density(h);
            let e = extinction(h);
            let st = self.sun(rr, mus);
            let ms = if iso { [0.0; 3] } else { tex(&self.multi, MS, MS, mus * 0.5 + 0.5, (h / (RT - RG)).sqrt()) };
            for c in 0..3 {
                let (sr, sm) = (RAY[c] * dr, MIE_S * dm);
                let src = st[c] * (sr * pr + sm * pm) + ms[c] * (sr + sm);
                let q = (-e[c] * dt).exp();
                let w = (1.0 - q) / e[c].max(1e-9) * t[c];
                l[c] += src * w;
                f[c] += (sr + sm) * w;
                t[c] *= q;
            }
        }
        if let (Some(g), true) = (hit, iso) {
            let rr = (r * r + g * g + 2.0 * r * d[2] * g).sqrt();
            let mus = (r * sun[2] + g * cs) / rr;
            let st = self.sun(RG + 0.001, mus);
            for c in 0..3 {
                l[c] += t[c] * st[c] * mus.max(0.0) * 0.7 / std::f32::consts::PI;
            }
        }
        (l, f)
    }
}

pub const SW: usize = 128;
pub const SH: usize = 128;

pub struct Dome {
    pub t: [Vec<f32>; 3],
    pub az: [f32; 2],
    pub cube: [C3; 6],
    pub flat: C3,
}

impl Dome {
    pub fn new(air: &Air, sun: C3, alt_km: f32) -> Dome {
        let l = (sun[0] * sun[0] + sun[1] * sun[1]).sqrt().max(1e-6);
        let az = [sun[0] / l, sun[1] / l];
        let local = [l, 0.0, sun[2]];
        let r = RG + alt_km.max(0.05);
        let mut buf = vec![[0f32; 3]; SW * SH];
        par_rows(&mut buf, SW, |j, row| {
            let v = j as f32 / (SH - 1) as f32 * 2.0 - 1.0;
            let z = v * v.abs();
            let s = (1.0 - z * z).max(0.0).sqrt();
            for (i, o) in row.iter_mut().enumerate() {
                let u = i as f32 / (SW - 1) as f32;
                let ca = 1.0 - 2.0 * u * u;
                let sa = (1.0 - ca * ca).max(0.0).sqrt();
                *o = air.march(r, [s * ca, s * sa, z], local, 28, false).0;
            }
        });
        let t = core::array::from_fn(|c| buf.iter().map(|b| b[c]).collect());
        let key = air.sun(RG + 0.05, sun[2]);
        let mut d = Dome { t, az, cube: [[0.0; 3]; 6], flat: [0.0; 3] };
        let n = 1024;
        let mut acc = [[0f32; 3]; 6];
        let (mut up, mut down) = ([0f32; 3], [0f32; 3]);
        for q in 0..n {
            let z = 1.0 - 2.0 * (q as f32 + 0.5) / n as f32;
            let a = q as f32 * 2.399_963;
            let s = (1.0 - z * z).sqrt();
            let w = [s * a.cos(), s * a.sin(), z];
            let c = d.at(w);
            let k = 4.0 * std::f32::consts::PI / n as f32;
            if z > 0.0 {
                for ch in 0..3 {
                    up[ch] += c[ch] * z * k;
                }
            }
            let _ = &mut down;
            for f in 0..6 {
                let m = w[f / 2] * if f % 2 == 0 { 1.0 } else { -1.0 };
                if m > 0.0 && z > 0.0 {
                    for ch in 0..3 {
                        acc[f][ch] += c[ch] * m * k;
                    }
                }
            }
        }
        d.flat = up;
        for f in 0..6 {
            let part = if f < 4 {
                0.5
            } else if f == 5 {
                1.0
            } else {
                0.0
            };
            for ch in 0..3 {
                let bounce = 0.82 * (up[ch] + key[ch] * sun[2].max(0.0) * 0.55);
                d.cube[f][ch] = acc[f][ch] + bounce * part;
            }
        }
        d
    }

    pub fn at(&self, d: C3) -> C3 {
        let l = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-6);
        let ca = (d[0] * self.az[0] + d[1] * self.az[1]) / l;
        let u = (0.5 * (1.0 - ca)).max(0.0).sqrt() * (SW - 1) as f32;
        let v = (0.5 + 0.5 * d[2].signum() * d[2].abs().sqrt()) * (SH - 1) as f32;
        let (i, j) = ((u as usize).min(SW - 2), (v as usize).min(SH - 2));
        let (a, b) = ((u - i as f32).min(1.0), (v - j as f32).min(1.0));
        core::array::from_fn(|c| {
            let t = &self.t[c];
            (t[j * SW + i] * (1.0 - a) + t[j * SW + i + 1] * a) * (1.0 - b)
                + (t[(j + 1) * SW + i] * (1.0 - a) + t[(j + 1) * SW + i + 1] * a) * b
        })
    }

    #[inline(always)]
    pub fn sample(&self, d: V) -> V {
        let il = (d.0 * d.0 + d.1 * d.1).max(F::s(1e-9)).sqrt().rcp();
        let ca = (d.0 * F::s(self.az[0]) + d.1 * F::s(self.az[1])) * il;
        let u = (F::s(0.5) * (F::s(1.0) - ca)).sqrt() * F::s((SW - 1) as f32);
        let r = d.2.abs().sqrt();
        let v = (F::s(0.5) + F::s(0.5) * d.2.lt(F::s(0.0)).sel(-r, r)) * F::s((SH - 1) as f32);
        let i = u.to_i().min(I::s(SW as i32 - 2)).max(I::s(0));
        let j = v.to_i().min(I::s(SH as i32 - 2)).max(I::s(0));
        let (a, b) = ((u - i.to_f()).sat(), (v - j.to_f()).sat());
        let k = j * I::s(SW as i32) + i;
        let f = |t: &[f32]| {
            let p = F::gather(t, k).mix(F::gather(t, k + I::s(1)), a);
            let q = F::gather(t, k + I::s(SW as i32)).mix(F::gather(t, k + I::s(SW as i32 + 1)), a);
            p.mix(q, b)
        };
        V(f(&self.t[0]), f(&self.t[1]), f(&self.t[2]))
    }
}
