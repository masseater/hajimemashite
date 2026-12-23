use crate::scene::*;
use crate::shoot::Cam;
use crate::wide::*;

#[derive(Clone, Copy)]
pub struct Dash {
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub r: f32,
    pub e: C3,
    pub cap: bool,
}

pub fn push(out: &mut Vec<Dash>, a: [f32; 2], b: [f32; 2], r: f32, e: C3, cap: bool) {
    let fine = r.max(0.55);
    out.push(Dash { a, b, r: fine, e: mul(e, if r < 0.55 { r / fine } else { 1.0 }), cap });
}

pub fn spot(c: &Cam, w: f32, h: f32, p: C3) -> Option<([f32; 2], f32)> {
    let d = sub(p, c.pos);
    let z = dot(d, c.z);
    if z < 0.3 {
        return None;
    }
    let k = h * 0.5 / c.tan / z;
    Some(([w * 0.5 + dot(d, c.x) * k, h * 0.5 - dot(d, c.y) * k], k))
}

const ROWS: usize = 24;

fn bins(h: usize, w: usize, boxes: impl Iterator<Item = [f32; 4]>) -> Vec<Vec<u32>> {
    let mut bins: Vec<Vec<u32>> = vec![vec![]; h.div_ceil(ROWS)];
    for (i, [x0, y0, x1, y1]) in boxes.enumerate() {
        if y1 < 0.0 || y0 >= h as f32 || x1 < 0.0 || x0 >= w as f32 || !(x0 + y0 + x1 + y1).is_finite() {
            continue;
        }
        let (lo, hi) = (y0.max(0.0) as usize / ROWS, y1.min(h as f32 - 1.0) as usize / ROWS);
        for b in &mut bins[lo..=hi] {
            b.push(i as u32);
        }
    }
    bins
}

pub fn splat(buf: &mut [C3], w: usize, h: usize, dashes: &[Dash]) {
    let bins = bins(
        h,
        w,
        dashes.iter().map(|d| {
            let r = d.r * 1.7 + 0.9;
            [d.a[0].min(d.b[0]) - r, d.a[1].min(d.b[1]) - r, d.a[0].max(d.b[0]) + r, d.a[1].max(d.b[1]) + r]
        }),
    );
    par_rows(buf, w * ROWS, |band, rows| {
        let top = band * ROWS;
        let count = rows.len() / w;
        for i in &bins[band] {
            let d = &dashes[*i as usize];
            let r = d.r * 1.7 + 0.9;
            let r2 = 1.0 / (r * r);
            let (dx, dy) = (d.b[0] - d.a[0], d.b[1] - d.a[1]);
            let len2 = dx * dx + dy * dy;
            let dot = len2 < 1e-4;
            let (lo, hi) = (d.a[1].min(d.b[1]) - r, d.a[1].max(d.b[1]) + r);
            for y in (lo.max(top as f32) as usize)..((hi.max(0.0) as usize + 1).min(top + count)) {
                let fy = y as f32 + 0.5;
                let (t0, t1) = if dy.abs() < 1e-3 {
                    (0.0, 1.0)
                } else {
                    let (p, q) = ((fy - r - d.a[1]) / dy, (fy + r - d.a[1]) / dy);
                    (p.min(q).clamp(0.0, 1.0), p.max(q).clamp(0.0, 1.0))
                };
                let (xa, xb) = (d.a[0] + dx * t0, d.a[0] + dx * t1);
                let (x0, x1) = ((xa.min(xb) - r).max(0.0) as usize, ((xa.max(xb) + r).max(0.0) as usize + 1).min(w));
                for x in x0..x1 {
                    let (px, py) = (x as f32 + 0.5 - d.a[0], fy - d.a[1]);
                    let d2 = if dot {
                        px * px + py * py
                    } else {
                        let t = (px * dx + py * dy) / len2;
                        if !d.cap && !(0.0..1.0).contains(&t) {
                            continue;
                        }
                        let t = t.clamp(0.0, 1.0);
                        let (qx, qy) = (px - dx * t, py - dy * t);
                        qx * qx + qy * qy
                    };
                    let k = (1.0 - d2 * r2).max(0.0);
                    if k > 0.0 {
                        let o = &mut rows[(y - top) * w + x];
                        *o = add(*o, mul(d.e, k * k));
                    }
                }
            }
        }
    });
}

#[derive(Clone, Copy)]
pub struct Bubble {
    pub at: [f32; 2],
    pub r: f32,
    pub sun: [f32; 2],
    pub e: C3,
}

pub fn froth(buf: &mut [C3], w: usize, h: usize, bubbles: &[Bubble]) {
    let bins = bins(
        h,
        w,
        bubbles.iter().map(|b| [b.at[0] - b.r - 1.0, b.at[1] - b.r - 1.0, b.at[0] + b.r + 1.0, b.at[1] + b.r + 1.0]),
    );
    par_rows(buf, w * ROWS, |band, rows| {
        let top = band * ROWS;
        let count = rows.len() / w;
        for i in &bins[band] {
            let b = &bubbles[*i as usize];
            let ir = 1.0 / b.r.max(0.7);
            for y in ((b.at[1] - b.r - 1.0).max(top as f32) as usize)
                ..(((b.at[1] + b.r + 1.0).max(0.0) as usize + 1).min(top + count))
            {
                for x in
                    ((b.at[0] - b.r - 1.0).max(0.0) as usize)..(((b.at[0] + b.r + 1.0).max(0.0) as usize + 1).min(w))
                {
                    let (u, v) = ((x as f32 + 0.5 - b.at[0]) * ir, (y as f32 + 0.5 - b.at[1]) * ir);
                    let q = u * u + v * v;
                    let inside = ((1.0 - q.sqrt()) * b.r.max(0.7) + 0.5).clamp(0.0, 1.0);
                    if inside <= 0.0 {
                        continue;
                    }
                    let rim = q * q * q;
                    let lean = (u * b.sun[0] + v * b.sun[1]).max(0.0);
                    let (gx, gy) = (u - b.sun[0] * 0.62, v - b.sun[1] * 0.62);
                    let (hx, hy) = (u + b.sun[0] * 0.70, v + b.sun[1] * 0.70);
                    let spark = (-(gx * gx + gy * gy) * 60.0).exp() * 2.2 + (-(hx * hx + hy * hy) * 26.0).exp() * 0.7;
                    let k = inside * (0.05 + rim * (0.35 + 1.1 * lean) + spark);
                    let o = &mut rows[(y - top) * w + x];
                    *o = add(mul(*o, 1.0 - 0.22 * inside * rim), mul(b.e, k));
                }
            }
        }
    });
}
