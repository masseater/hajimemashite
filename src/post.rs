use crate::scene::*;
use crate::wide::*;

pub struct Look {
    pub expo: f32,
    pub agx: f32,
    pub power: f32,
    pub sat: f32,
    pub bloom: f32,
    pub vignette: f32,
    pub grain: f32,
}

pub const CLEAN: Look = Look { expo: 1.0, agx: 0.0, power: 1.0, sat: 1.0, bloom: 0.05, vignette: 0.0, grain: 0.006 };

pub fn develop(f: &crate::shoot::Frame, look: &Look, seed: u32) -> Vec<C3> {
    let (w, h) = (f.w, f.h);
    let soft = if look.bloom > 0.0 { blur_pyramid(&f.px, w, h) } else { vec![[0.0; 3]; w * h] };
    let mut out = vec![[0f32; 3]; w * h];
    par_rows(&mut out, w, |y, row| {
        for (x, o) in row.iter_mut().enumerate() {
            let k = y * w + x;
            let (u, v) = ((x as f32 + 0.5) / w as f32 * 2.0 - 1.0, (y as f32 + 0.5) / h as f32 * 2.0 - 1.0);
            let e = look.expo * (1.0 - look.vignette * (u * u * 0.55 + v * v * 0.45));
            let c = add(mul(f.px[k], (1.0 - look.bloom) * e), mul(soft[k], look.bloom * e));
            let a = if look.agx > 0.0 { film(c, look.power, look.sat) } else { [0.0; 3] };
            let b = if look.agx < 1.0 { paper(c, look.sat) } else { [0.0; 3] };
            let g = (hash((k as u32).wrapping_mul(31).wrapping_add(seed.wrapping_mul(0x9E37_79B1))) - 0.5)
                * look.grain
                * 2.0;
            *o = core::array::from_fn(|i| (b[i] + (a[i] - b[i]) * look.agx + g).clamp(0.0, 1.0));
        }
    });
    out
}

pub fn to_linear(v: f32) -> f32 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}
pub fn to_srgb(v: f32) -> f32 {
    if v <= 0.003_130_8 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}
pub fn srgb(hex: u32) -> C3 {
    [16, 8, 0].map(|s| to_linear((hex >> s & 255) as f32 / 255.0))
}

fn paper(c: C3, sat: f32) -> C3 {
    let l = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    c.map(|v| {
        let v = (l + (v - l) * sat).max(0.0);
        to_srgb(if v < 0.70 { v } else { 0.70 + 0.29 * (1.0 - (-(v - 0.70) / 0.29).exp()) })
    })
}
pub fn blur_pyramid(src: &[C3], w: usize, h: usize) -> Vec<C3> {
    let mut levels: Vec<(Vec<C3>, usize, usize)> = vec![];
    let (mut cur, mut cw, mut ch) = (src.to_vec(), w, h);
    for _ in 0..7 {
        let (nw, nh) = (cw.div_ceil(2), ch.div_ceil(2));
        let mut n = vec![[0f32; 3]; nw * nh];
        let c = &cur;
        par_rows(&mut n, nw, |y, row| {
            for (x, o) in row.iter_mut().enumerate() {
                let mut s = [0f32; 3];
                for (j, wj) in [(-1i32, 0.125), (0, 0.375), (1, 0.375), (2, 0.125)] {
                    let yy = (2 * y as i32 + j).clamp(0, ch as i32 - 1) as usize;
                    for (i, wi) in [(-1i32, 0.125), (0, 0.375), (1, 0.375), (2, 0.125)] {
                        let xx = (2 * x as i32 + i).clamp(0, cw as i32 - 1) as usize;
                        let v = c[yy * cw + xx];
                        for k in 0..3 {
                            s[k] += v[k] * wi * wj;
                        }
                    }
                }
                *o = s;
            }
        });
        levels.push((n.clone(), nw, nh));
        (cur, cw, ch) = (n, nw, nh);
    }
    let gain = [0.30, 0.22, 0.17, 0.12, 0.09, 0.06, 0.04];
    let (mut acc, mut aw, mut ah) = {
        let l = &levels[6];
        (l.0.iter().map(|v| v.map(|x| x * gain[6])).collect::<Vec<_>>(), l.1, l.2)
    };
    for l in (0..7).rev() {
        let (tw, th) = if l == 0 { (w, h) } else { (levels[l - 1].1, levels[l - 1].2) };
        let mut n = vec![[0f32; 3]; tw * th];
        let (a, add) = (&acc, if l == 0 { None } else { Some(&levels[l - 1].0) });
        let g = if l == 0 { 0.0 } else { gain[l - 1] };
        par_rows(&mut n, tw, |y, row| {
            let fy = (y as f32 * 0.5 - 0.25).clamp(0.0, ah as f32 - 1.0);
            let (j, v) = (fy as usize, fy.fract());
            let j1 = (j + 1).min(ah - 1);
            for (x, o) in row.iter_mut().enumerate() {
                let fx = (x as f32 * 0.5 - 0.25).clamp(0.0, aw as f32 - 1.0);
                let (i, u) = (fx as usize, fx.fract());
                let i1 = (i + 1).min(aw - 1);
                for k in 0..3 {
                    let p = a[j * aw + i][k] * (1.0 - u) + a[j * aw + i1][k] * u;
                    let q = a[j1 * aw + i][k] * (1.0 - u) + a[j1 * aw + i1][k] * u;
                    o[k] = p * (1.0 - v) + q * v + add.map_or(0.0, |s| s[y * tw + x][k] * g);
                }
            }
        });
        (acc, aw, ah) = (n, tw, th);
    }
    acc
}

fn film(c: C3, power: f32, sat: f32) -> C3 {
    let c = c.map(|v| v.max(1e-7));
    let i = [
        0.842_479 * c[0] + 0.078_434 * c[1] + 0.079_224 * c[2],
        0.042_328 * c[0] + 0.878_469 * c[1] + 0.079_166 * c[2],
        0.042_376 * c[0] + 0.078_434 * c[1] + 0.879_143 * c[2],
    ];
    let t = i.map(|v| {
        let x = ((v.log2() + 12.473_93) / 16.5).clamp(0.0, 1.0);
        let x2 = x * x;
        let x4 = x2 * x2;
        15.5 * x4 * x2 - 40.14 * x4 * x + 31.96 * x4 - 6.868 * x2 * x + 0.4298 * x2 + 0.1191 * x - 0.00232
    });
    let o = [
        1.196_879 * t[0] - 0.098_021 * t[1] - 0.099_030 * t[2],
        -0.052_897 * t[0] + 1.151_903 * t[1] - 0.098_961 * t[2],
        -0.052_972 * t[0] - 0.098_043 * t[1] + 1.151_074 * t[2],
    ];
    let p = o.map(|v| v.max(0.0).powf(power));
    let l = 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
    p.map(|v| (l + (v - l) * sat).clamp(0.0, 1.0))
}
