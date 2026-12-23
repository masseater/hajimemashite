use crate::scene::*;
use crate::sea::{fbm, noise};
use crate::shoot::*;
use crate::wide::*;
use std::f32::consts::PI;

pub const IN: f32 = 2.6;
pub const OUT: f32 = 13.0;
pub fn spot(t: f32) -> (f32, f32, f32, f32, f32) {
    let r = track(
        &[
            [108.0, 37.0],
            [110.0, 36.4],
            [113.0, 31.0],
            [116.5, 17.0],
            [119.0, 10.5],
            [121.0, 7.4],
            [123.0, 5.0],
            [124.6, 3.1],
            [125.8, 2.0],
            [126.8, 1.35],
        ],
        t,
    );
    let r = if t > 126.8 { 1.0 + 0.35 * (-(t - 126.8) * 3.6).exp() } else { r };
    let el = track(
        &[
            [108.0, 7.0],
            [110.6, 12.5],
            [113.0, 14.0],
            [116.5, 7.5],
            [119.0, 4.4],
            [121.0, 3.6],
            [123.0, 11.0],
            [124.6, 30.0],
            [126.0, 48.0],
        ],
        t,
    )
    .to_radians();
    let az = track(
        &[
            [108.0, -46.0],
            [110.0, -26.0],
            [113.0, 14.0],
            [116.5, 52.0],
            [119.0, 104.0],
            [121.0, 165.0],
            [123.0, 235.0],
            [124.6, 280.0],
            [127.0, 300.0],
        ],
        t,
    )
    .to_radians();
    let aim =
        track(&[[116.5, 0.0], [118.8, 0.30], [120.6, 0.62], [122.4, 0.12], [123.4, 0.0], [126.4, PI], [129.0, PI]], t);
    let roll = track(
        &[[108.0, 0.0], [110.0, 0.03], [113.0, 0.24], [117.0, 0.05], [120.0, -0.22], [122.5, 0.10], [126.0, 0.0]],
        t,
    );
    (r, el, az, aim, roll)
}

pub fn camera(t: f32) -> Cam {
    let (r, el, az, aim, roll) = spot(t);
    let pos = mul([el.cos() * az.sin(), el.sin(), el.cos() * az.cos()], r);
    let to = unit(mul(pos, -1.0));
    let side = unit(cross(to, [0.0, 1.0, 0.0]));
    let ahead = add(mul(to, aim.cos()), mul(side, aim.sin()));
    let up = cross(side, to);
    let up = add(mul(up, roll.cos()), mul(cross(ahead, up), roll.sin()));
    let fov = track(&[[113.0, 44.0], [119.0, 58.0], [123.0, 64.0], [126.5, 70.0], [129.0, 44.0]], t);
    Cam::aim(pos, add(pos, ahead), up, fov)
}

pub fn stars(d: V) -> V {
    let nil = F::s(0.0);
    let s = d * F::s(150.0);
    let q = V(s.0.floor(), s.1.floor(), s.2.floor());
    let h = (q.0.to_i() * I::s(0x1656_67b1) + q.1.to_i() * I::s(0x27d4_eb2f) + q.2.to_i() * I::s(0x5bd1_e995)).hash();
    let e = s - q - V::s([0.5; 3]);
    let g = (h + I::s(3)).hash().unit();
    let star = h.unit().gt(F::s(0.980)).sel((nil - e.dot(e) * F::s(22.0)).exp() * g.sq().sq() * F::s(7.0), nil);
    let hue = V::s([1.0, 0.72, 0.5]).mix(V::s([0.62, 0.78, 1.0]), (h + I::s(8)).hash().unit());
    let n = unit([0.35, 0.80, -0.48]);
    let band = (nil - (d.dot(V::s(n)) * F::s(3.2)).sq()).exp();
    let (x, y) = (d.0 * F::s(3.0) + d.2 * F::s(1.7), d.1 * F::s(3.4) - d.2 * F::s(2.1));
    let c = fbm(x + F::s(4.0), y, 5);
    let c2 = fbm(x * F::s(1.7) + F::s(20.0), y * F::s(1.7) + F::s(3.0), 5);
    let dust = band * c.sstep(0.30, 0.85) * (F::s(1.0) - c2.sstep(0.48, 0.72) * F::s(0.8));
    hue * star
        + V::s([0.10, 0.085, 0.16]).mix(V::s([0.22, 0.12, 0.10]), c2) * dust * F::s(0.55)
        + V::s([0.0016, 0.0020, 0.0045])
}

fn disk(p: V, d: V, at: f32) -> (V, F) {
    let nil = F::s(0.0);
    let one = F::s(1.0);
    let r = (p.0 * p.0 + p.2 * p.2).sqrt().max(F::s(1.05));
    let omega = (F::s(0.5) / (r * r * r)).sqrt() * F::s(2.6);
    const T: f32 = 5.0;
    let layer = |shift: f32| {
        let u = (at / T + shift).fract();
        let a = omega * F::s((u - 0.5) * T + 6.0);
        let (s, c) = (a.sin(), a.cos());
        let seed = ((at / T + shift).floor() * 3.7 + shift * 11.0).rem_euclid(50.0);
        let (x, z) = (p.0 * c - p.2 * s, p.0 * s + p.2 * c);
        let n = fbm(x * F::s(1.15) + F::s(seed), z * F::s(1.15) - F::s(seed), 6);
        (n, 1.0 - (2.0 * u - 1.0).abs())
    };
    let ((a, wa), (b, wb)) = (layer(0.0), layer(0.5));
    let n = (a * F::s(wa) + b * F::s(wb)) * F::s(1.0 / (wa + wb).max(1e-3));
    let ring = noise(r * F::s(5.5), F::s(2.0)) * F::s(0.55) + noise(r * F::s(17.0), F::s(9.0)) * F::s(0.45);
    let dens = ((n - F::s(0.30)) * F::s(2.6) + (ring - F::s(0.5)) * F::s(0.9)).sat();
    let edge = r.sstep(IN, IN + 0.55) * (one - r.sstep(OUT * 0.55, OUT));
    let beta = (F::s(0.5) / (r - one).max(F::s(0.5))).sqrt().min(F::s(0.72));
    let ir = r.rcp();
    let tang = V(p.2 * ir, nil, nil - p.0 * ir);
    let mu = nil - tang.dot(d);
    let g = (one - beta * beta).sqrt() / (one - beta * mu) * (one - ir).max(F::s(0.02)).sqrt();
    let heat = (F::s(IN) * ir).max(nil).sqrt() * g * F::s(1.32);
    let hue = V::s([0.80, 0.09, 0.012])
        .mix(V::s([1.0, 0.40, 0.10]), heat.sstep(0.25, 0.62))
        .mix(V::s([1.0, 0.80, 0.52]), heat.sstep(0.58, 0.95))
        .mix(V::s([0.72, 0.86, 1.0]), heat.sstep(0.95, 1.55));
    let e = heat.sq().sq() * F::s(5.0) + F::s(0.02);
    let op = (edge * (F::s(0.16) + dens * F::s(1.1))).sat();
    (hue * (e * (F::s(0.25) + dens * F::s(1.35))), op)
}

pub fn mass(t: f32) -> f32 {
    if t <= 110.0 { 0.0 } else { (1.0 - (1.0 - ((t - 110.0) / 1.5).min(1.0)).powi(3)).max(1e-3) }
}

pub fn shoot(t: f32, f: &mut Frame, spp: usize) {
    let r = dot(camera(t).pos, camera(t).pos).sqrt();
    cast(t, &camera(t), 1.0, 1.0, sm(0.30, 0.012, r - 1.0), f, spp, &|d, _| stars(d));
}

pub fn cast(
    t: f32,
    now: &Cam,
    mass: f32,
    glow: f32,
    white: f32,
    f: &mut Frame,
    spp: usize,
    sky: &(dyn Fn(V, &mut Rnd) -> V + Sync),
) {
    let nil = F::s(0.0);
    let one = F::s(1.0);
    for i in 0..spp {
        let at = t + ((i as f32 + 0.5) / spp as f32 - 0.5) * 0.5 / 30.0;
        let cam = if mass < 1.0 { Cam { pos: mul(now.pos, 1.0 / mass), ..*now } } else { camera(at) };
        let r0 = dot(cam.pos, cam.pos).sqrt();
        let lapse = (1.0 - 1.0 / r0).max(1e-7).sqrt();
        let out = mul(cam.pos, 1.0 / r0);
        f.pass(i, 1.0 / spp as f32, (t * 997.0) as u32, |x, y, rnd| {
            let (o, d) = cam.ray(x, y, nil, nil);
            let vr = d.dot(V::s(out));
            let flat = d - V::s(out) * vr;
            let mut v = (flat + V::s(out) * (vr * F::s(lapse))).norm();
            let mut p = o;
            let h = p.cross(v);
            let h2 = h.dot(h) * F::s(-1.5);
            let mut live = M::ALL;
            let mut fell = M::NONE;
            let mut col = V::s([0.0; 3]);
            let mut see = one;
            for _ in 0..260 {
                let r2 = p.dot(p);
                let r = r2.sqrt();
                let gap = p.1.abs() * F::s(0.55) + F::s(0.05);
                let near = r.lt(F::s(OUT + 1.0));
                let dt = (r * F::s(0.085))
                    .min((r - F::s(0.985)).max(F::s(0.002)) * F::s(0.30) + F::s(0.0008) + r * r * F::s(0.002));
                let dt =
                    near.sel(dt.min(gap.max(r * F::s(0.03))), r.gt(F::s(60.0)).sel(r * F::s(0.2), dt.min(F::s(2.6))));
                let pull = |p: V| {
                    let r2 = p.dot(p).max(F::s(0.5));
                    p * (h2 / (r2 * r2 * r2.sqrt()))
                };
                let half = v + pull(p) * (dt * F::s(0.5));
                let q = p + half * dt;
                let w = half + pull(q) * (dt * F::s(0.5));
                let cross = live & (p.1 * q.1).le(nil) & near;
                if glow > 0.0 && cross.any() {
                    let k = (p.1 / (p.1 - q.1).abs().max(F::s(1e-9))).abs().min(one);
                    let c = p + (q - p) * k;
                    let rr = (c.0 * c.0 + c.2 * c.2).sqrt();
                    let on = cross & rr.gt(F::s(IN)) & rr.lt(F::s(OUT));
                    if on.any() {
                        let (e, a) = disk(c, w.norm(), at);
                        let a = on.sel(a * F::s(glow * (1.0 - white)), nil);
                        col = col + e * (a * see);
                        see = see * (one - a);
                    }
                }
                p = live.selv(q, p);
                v = live.selv(w, v);
                let r2 = p.dot(p);
                let sunk = r2.lt(one) & live;
                fell = fell | sunk;
                let free = r2.gt(F::s(45.0 * 45.0)) & p.dot(v).gt(nil);
                live = live & !sunk & !free & see.gt(F::s(0.004));
                if !live.any() {
                    break;
                }
            }
            let back = (!fell & !live).sel(see, nil);
            let far = if back.gt(nil).any() { sky(v.norm(), rnd) * F::s(1.0 + 6.0 * white) } else { V::s([0.0; 3]) };
            col + far.mix(V::s([2.6, 2.5, 2.4]), F::s(white * white)) * back
        });
    }
}
