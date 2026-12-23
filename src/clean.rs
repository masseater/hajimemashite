use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

const W: usize = 1920;
const H: usize = 1080;
const P: usize = 32;
const S: usize = W + 2 * P;
const T: usize = H + 2 * P;
const RUN: usize = 60;
const SPAN: usize = 3;
const STRIP: usize = 24;

const FORCE: [(f32, f32, f32); 19] = [
    (6.8, 0.85, 0.8),
    (7.2, 0.6, 0.5),
    (8.4, 0.35, 0.25),
    (12.0, 0.8, 0.5),
    (14.06, 0.7, 0.5),
    (23.0, 0.9, 0.7),
    (41.25, 0.9, 0.7),
    (48.5, 0.0, 0.0),
    (55.5, 0.9, 0.35),
    (67.0, 1.0, 1.0),
    (71.0, 0.0, 0.0),
    (72.0, 0.9, 0.8),
    (82.0, 1.0, 0.8),
    (97.0, 0.8, 0.3),
    (100.0, 0.6, 0.4),
    (113.3, 0.8, 0.4),
    (129.5, 0.95, 0.8),
    (146.2, 1.0, 1.0),
    (999.0, 1.0, 1.0),
];

fn force(t: f32) -> (f32, f32) {
    FORCE.iter().find(|p| t < p.0).map(|p| (p.1, p.2)).unwrap()
}

struct Level {
    w: usize,
    h: usize,
    px: Vec<u8>,
}

impl Level {
    fn new(w: usize, h: usize, f: impl Fn(usize, usize) -> u8) -> Level {
        let s = w + 2 * P;
        let mut px = vec![0u8; s * (h + 2 * P)];
        for y in 0..h {
            let row = &mut px[(y + P) * s..(y + P + 1) * s];
            for x in 0..w {
                row[P + x] = f(x, y);
            }
            let (a, b) = (row[P], row[P + w - 1]);
            row[..P].fill(a);
            row[P + w..].fill(b);
        }
        for y in 0..P {
            px.copy_within(P * s..(P + 1) * s, y * s);
            px.copy_within((P + h - 1) * s..(P + h) * s, (P + h + y) * s);
        }
        Level { w, h, px }
    }

    fn half(&self) -> Level {
        let s = self.w + 2 * P;
        Level::new(self.w / 2, self.h / 2, |x, y| {
            let i = (y * 2 + P) * s + x * 2 + P;
            ((self.px[i] as u16 + self.px[i + 1] as u16 + self.px[i + s] as u16 + self.px[i + s + 1] as u16 + 2) >> 2)
                as u8
        })
    }

    #[inline(always)]
    fn row(&self, x: i32, y: i32) -> &[u8; 16] {
        let i = (y + P as i32) as usize * (self.w + 2 * P) + (x + P as i32) as usize;
        self.px[i..i + 16].try_into().unwrap()
    }

    fn miss(&self, x: i32, y: i32, o: &Level, v: [i32; 2]) -> u32 {
        let (a, b, p) = (x + v[0], y + v[1], P as i32);
        if a < -p || b < -p || a + 16 > o.w as i32 + p || b + 16 > o.h as i32 + p {
            return 1 << 24;
        }
        (0..16)
            .map(|r| self.row(x, y + r).iter().zip(o.row(a, b + r)).map(|(p, q)| p.abs_diff(*q) as u32).sum::<u32>())
            .sum()
    }
}

struct Pic {
    c: [Vec<f32>; 3],
    lv: Vec<Level>,
}

fn edge(p: &mut [f32]) {
    for y in P..P + H {
        let row = &mut p[y * S..(y + 1) * S];
        let (a, b) = (row[P], row[P + W - 1]);
        row[..P].fill(a);
        row[P + W..].fill(b);
    }
    for y in 0..P {
        p.copy_within(P * S..(P + 1) * S, y * S);
        p.copy_within((P + H - 1) * S..(P + H) * S, (P + H + y) * S);
    }
}

impl Pic {
    fn new(raw: &[u8]) -> Pic {
        let c = core::array::from_fn(|k| {
            let mut o = vec![0.0; S * T];
            for (d, s) in o.chunks_exact_mut(S).skip(P).zip(raw[k * W * H..(k + 1) * W * H].chunks_exact(W)) {
                for (d, s) in d[P..].iter_mut().zip(s) {
                    *d = *s as f32;
                }
            }
            edge(&mut o);
            o
        });
        let y = &c[0];
        let mut lv = vec![Level::new(W, H, |i, j| {
            let o = (j + P) * S + i + P;
            let r = |o: usize| y[o - 1] + 2.0 * y[o] + y[o + 1];
            ((r(o - S) + 2.0 * r(o) + r(o + S)) * 0.0625 + 0.5) as u8
        })];
        for _ in 0..3 {
            let n = lv.last().unwrap().half();
            lv.push(n);
        }
        Pic { c, lv }
    }
}

const GW: usize = W / 8;
const GH: usize = H / 8;

fn field(a: &Pic, b: &Pic) -> Vec<[f32; 2]> {
    let mut up: Vec<[i32; 2]> = vec![];
    let (mut uw, mut uh) = (0, 0);
    let mut out = vec![[0.0; 2]; GW * GH];
    for l in (0..4).rev() {
        let (p, q) = (&a.lv[l], &b.lv[l]);
        let (gw, gh) = (p.w.div_ceil(8), p.h.div_ceil(8));
        let mut now = vec![[0i32; 2]; gw * gh];
        for j in 0..gh {
            for i in 0..gw {
                let (x, y) = (i as i32 * 8 - 4, j as i32 * 8 - 4);
                let home = if l == 3 { [0, 0] } else { up[j / 2 * uw + i / 2].map(|v| v * 2) };
                let cost = |v: [i32; 2]| {
                    p.miss(x, y, q, v) + 10 * ((v[0] - home[0]).unsigned_abs() + (v[1] - home[1]).unsigned_abs())
                };
                let mut best = home;
                let mut low = cost(home);
                let mut test = |v: [i32; 2], best: &mut [i32; 2]| {
                    let k = cost(v);
                    if k < low {
                        (low, *best) = (k, v);
                    }
                };
                if l == 3 {
                    for dy in -12..=12 {
                        for dx in -12..=12 {
                            test([dx, dy], &mut best);
                        }
                    }
                } else {
                    let turn = |i: usize, n: usize| {
                        if i % 2 == 0 { (i / 2).saturating_sub(1) } else { (i / 2 + 1).min(n - 1) }
                    };
                    let (ni, nj) = (turn(i, uw), turn(j, uh));
                    for (m, n) in [(ni, j / 2), (i / 2, nj), (ni, nj)] {
                        test(up[n * uw + m].map(|v| v * 2), &mut best);
                    }
                    test([0, 0], &mut best);
                    if i > 0 {
                        test(now[j * gw + i - 1], &mut best);
                    }
                    if j > 0 {
                        test(now[(j - 1) * gw + i], &mut best);
                    }
                    for _ in 0..3 {
                        let o = best;
                        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)] {
                            test([o[0] + dx, o[1] + dy], &mut best);
                        }
                        if best == o {
                            break;
                        }
                    }
                }
                now[j * gw + i] = best;
                if l == 0 {
                    let at = |dx: i32, dy: i32| p.miss(x, y, q, [best[0] + dx, best[1] + dy]) as f32;
                    let mid = at(0, 0);
                    let fit = |m: f32, n: f32| {
                        if m + n - 2.0 * mid > 1.0 {
                            (0.5 * (m - n) / (m + n - 2.0 * mid)).clamp(-0.5, 0.5)
                        } else {
                            0.0
                        }
                    };
                    out[j * gw + i] =
                        [best[0] as f32 + fit(at(-1, 0), at(1, 0)), best[1] as f32 + fit(at(0, -1), at(0, 1))];
                }
            }
        }
        (up, uw, uh) = (now, gw, gh);
    }
    out
}

fn taps(a: f32) -> [f32; 4] {
    let (b, c) = (a * a, a * a * a);
    [-0.5 * a + b - 0.5 * c, 1.0 - 2.5 * b + 1.5 * c, 0.5 * a + 2.0 * b - 1.5 * c, -0.5 * b + 0.5 * c]
}

fn warp(b: &Pic, mv: &[[f32; 2]], out: &mut [Vec<f32>; 3]) {
    let win: [f32; 16] = core::array::from_fn(|i| ((i as f32 + 0.5) / 16.0 * std::f32::consts::PI).sin().powi(2));
    for p in out.iter_mut() {
        p.fill(0.0);
    }
    let lim = P as f32;
    for j in -1..=GH as i32 {
        for i in -1..=GW as i32 {
            let v = mv[j.clamp(0, GH as i32 - 1) as usize * GW + i.clamp(0, GW as i32 - 1) as usize];
            let (x, y) = (i * 8 - 4, j * 8 - 4);
            let fx = (x as f32 + v[0]).clamp(2.0 - lim, W as f32 + lim - 19.0);
            let fy = (y as f32 + v[1]).clamp(2.0 - lim, H as f32 + lim - 19.0);
            let (tx, ty) = (taps(fx - fx.floor()), taps(fy - fy.floor()));
            let o = (fy.floor() as i32 - 1 + P as i32) as usize * S + (fx.floor() as i32 - 1 + P as i32) as usize;
            let to = (y + P as i32) as usize * S + (x + P as i32) as usize;
            for (src, dst) in b.c.iter().zip(out.iter_mut()) {
                let mut buf = [[0f32; 16]; 19];
                for (r, row) in buf.iter_mut().enumerate() {
                    let s: &[f32; 19] = src[o + r * S..o + r * S + 19].try_into().unwrap();
                    for k in 0..16 {
                        row[k] = tx[0] * s[k] + tx[1] * s[k + 1] + tx[2] * s[k + 2] + tx[3] * s[k + 3];
                    }
                }
                for r in 0..16 {
                    let d: &mut [f32; 16] = (&mut dst[to + r * S..to + r * S + 16]).try_into().unwrap();
                    for k in 0..16 {
                        d[k] += win[r]
                            * win[k]
                            * (ty[0] * buf[r][k]
                                + ty[1] * buf[r + 1][k]
                                + ty[2] * buf[r + 2][k]
                                + ty[3] * buf[r + 3][k]);
                    }
                }
            }
        }
    }
}

fn tri(src: &[f32], tmp: &mut [f32], dst: &mut [f32]) {
    for y in P..P + H {
        let o = y * S + P;
        for (d, s) in tmp[o..o + W].iter_mut().zip(src[o - 4..o + W + 4].windows(9)) {
            *d = 0.04 * (s[0] + s[8]) + 0.08 * (s[1] + s[7]) + 0.12 * (s[2] + s[6]) + 0.16 * (s[3] + s[5]) + 0.2 * s[4];
        }
    }
    for y in P..P + H {
        let o = y * S + P;
        let r: [&[f32]; 9] = core::array::from_fn(|k| &tmp[o + k * S - 4 * S..o + k * S - 4 * S + W]);
        let d = &mut dst[o..o + W];
        for x in 0..W {
            d[x] = 0.04 * (r[0][x] + r[8][x])
                + 0.08 * (r[1][x] + r[7][x])
                + 0.12 * (r[2][x] + r[6][x])
                + 0.16 * (r[3][x] + r[5][x])
                + 0.2 * r[4][x];
        }
    }
}

struct Desk {
    mc: [Vec<f32>; 3],
    d: [Vec<f32>; 4],
    b: [Vec<f32>; 4],
    tmp: Vec<f32>,
    sum: [Vec<f32>; 3],
    w: Vec<f32>,
    w2: Vec<f32>,
    var: Vec<f32>,
}

impl Desk {
    fn new() -> Desk {
        let z = || vec![0.0; S * T];
        Desk {
            mc: [z(), z(), z()],
            d: [z(), z(), z(), z()],
            b: [z(), z(), z(), z()],
            tmp: z(),
            sum: [z(), z(), z()],
            w: z(),
            w2: z(),
            var: z(),
        }
    }

    fn blend(&mut self, now: &Pic, refs: &[&Pic]) {
        for (s, c) in self.sum.iter_mut().zip(&now.c) {
            s.copy_from_slice(c);
        }
        self.w.fill(0.0);
        self.w2.fill(0.0);
        self.var.fill(0.0);
        for r in refs {
            warp(r, &field(now, r), &mut self.mc);
            for y in P..P + H {
                let o = y * S + P;
                let [d0, d1, d2, e] = &mut self.d;
                let (d0, d1, d2, e) = (&mut d0[o..o + W], &mut d1[o..o + W], &mut d2[o..o + W], &mut e[o..o + W]);
                let m: [&[f32]; 3] = core::array::from_fn(|k| &self.mc[k][o..o + W]);
                let c: [&[f32]; 3] = core::array::from_fn(|k| &now.c[k][o..o + W]);
                for x in 0..W {
                    (d0[x], d1[x], d2[x]) = (m[0][x] - c[0][x], m[1][x] - c[1][x], m[2][x] - c[2][x]);
                    e[x] = d0[x] * d0[x] + d1[x] * d1[x] + d2[x] * d2[x];
                }
            }
            for k in 0..4 {
                tri(&self.d[k], &mut self.tmp, &mut self.b[k]);
            }
            for y in P..P + H {
                let o = y * S + P;
                let b: [&[f32]; 4] = core::array::from_fn(|k| &self.b[k][o..o + W]);
                let m: [&[f32]; 3] = core::array::from_fn(|k| &self.mc[k][o..o + W]);
                let [s0, s1, s2] = &mut self.sum;
                let (s0, s1, s2) = (&mut s0[o..o + W], &mut s1[o..o + W], &mut s2[o..o + W]);
                let (w, w2, var) = (&mut self.w[o..o + W], &mut self.w2[o..o + W], &mut self.var[o..o + W]);
                for x in 0..W {
                    let q = (b[0][x] * b[0][x] + b[1][x] * b[1][x] + b[2][x] * b[2][x]) / (0.0185 * b[3][x] + 0.12);
                    let q = q * q * (1.0 / 16.0);
                    let g = 1.0 / (1.0 + q * q);
                    s0[x] += g * m[0][x];
                    s1[x] += g * m[1][x];
                    s2[x] += g * m[2][x];
                    w[x] += g;
                    w2[x] += g * g;
                    var[x] += g * b[3][x] * 0.5;
                }
            }
        }
        let sure = |w: f32| ((w - 0.6) * 0.8).clamp(0.0, 1.0);
        let mut wide = vec![[0f32; 2]; GW * GH];
        for y in 0..H {
            let o = (y + P) * S + P;
            for x in 0..W {
                let (w, c) = (self.w[o + x], &mut wide[y / 8 * GW + x / 8]);
                c[0] += self.var[o + x] / w.max(1e-3) * sure(w);
                c[1] += sure(w);
            }
        }
        for _ in 0..3 {
            let old = wide.clone();
            for j in 0..GH {
                for i in 0..GW {
                    let mut c = [0.0; 2];
                    for (m, a) in [(j.saturating_sub(1), 1.0), (j, 2.0), ((j + 1).min(GH - 1), 1.0)] {
                        for (n, b) in [(i.saturating_sub(1), 1.0), (i, 2.0), ((i + 1).min(GW - 1), 1.0)] {
                            let v = old[m * GW + n];
                            c = [c[0] + a * b * v[0], c[1] + a * b * v[1]];
                        }
                    }
                    wide[j * GW + i] = c.map(|v| v * 0.0625);
                }
            }
        }
        let wide: Vec<f32> = wide.iter().map(|c| c[0] / (c[1] + 6.0)).collect();
        for y in 0..H {
            let o = (y + P) * S + P;
            let [s0, s1, s2] = &mut self.sum;
            let (s0, s1, s2) = (&mut s0[o..o + W], &mut s1[o..o + W], &mut s2[o..o + W]);
            let (w, w2, var) = (&self.w[o..o + W], &self.w2[o..o + W], &mut self.var[o..o + W]);
            let fy = ((y as f32 - 3.5) / 8.0).clamp(0.0, GH as f32 - 1.001);
            let j = fy as usize;
            for x in 0..W {
                let n = 1.0 / (1.0 + w[x]);
                s0[x] *= n;
                s1[x] *= n;
                s2[x] *= n;
                let fx = ((x as f32 - 3.5) / 8.0).clamp(0.0, GW as f32 - 1.001);
                let i = fx as usize;
                let (a, b) = (fx - i as f32, fy - j as f32);
                let row = |j: usize| wide[j * GW + i] * (1.0 - a) + wide[j * GW + i + 1] * a;
                let near = row(j) * (1.0 - b) + row(j + 1) * b;
                let k = sure(w[x]);
                var[x] = (var[x] / w[x].max(1e-3) * k + near * (1.0 - k)) * (1.0 + w2[x]) * n * n;
            }
        }
        for s in &mut self.sum {
            edge(s);
        }
    }

    fn polish(&self, now: &Pic, k: f32, trust: f32) -> Vec<u16> {
        const N: usize = W + 8;
        let mut out = vec![0u16; 3 * W * H];
        let mut inv = vec![0f32; STRIP * W];
        let mut acc = vec![0f32; 3 * STRIP * W];
        let mut wgt = vec![0f32; STRIP * W];
        let mut dist = vec![0f32; (STRIP + 4) * N];
        let mut flat = vec![0f32; (STRIP + 4) * W];
        for y0 in (0..H).step_by(STRIP) {
            for r in 0..STRIP {
                let o = (y0 + r + P) * S + P;
                for (d, v) in inv[r * W..(r + 1) * W].iter_mut().zip(&self.var[o..o + W]) {
                    *d = 1.0 / (2.0 * v * trust + 0.03);
                }
                for c in 0..3 {
                    acc[(c * STRIP + r) * W..(c * STRIP + r + 1) * W].copy_from_slice(&self.sum[c][o..o + W]);
                }
            }
            wgt.fill(1.0);
            for dy in -5i32..=5 {
                for dx in -5i32..=5 {
                    if (dx == 0 && dy == 0) || dx * dx + dy * dy > 29 {
                        continue;
                    }
                    let off = dy as isize * S as isize + dx as isize;
                    for r in 0..STRIP + 4 {
                        let o = (y0 + r + P - 2) * S + P - 4;
                        let q = (o as isize + off) as usize;
                        let d = &mut dist[r * N..(r + 1) * N];
                        let a: [&[f32]; 3] = core::array::from_fn(|c| &self.sum[c][o..o + N]);
                        let b: [&[f32]; 3] = core::array::from_fn(|c| &self.sum[c][q..q + N]);
                        for x in 0..N {
                            let (u, v, w) = (a[0][x] - b[0][x], a[1][x] - b[1][x], a[2][x] - b[2][x]);
                            d[x] = u * u + v * v + w * w;
                        }
                        for (f, s) in flat[r * W..(r + 1) * W].iter_mut().zip(d[2..].windows(5)) {
                            *f = s[0] + s[1] + s[2] + s[3] + s[4];
                        }
                    }
                    for r in 0..STRIP {
                        let f: [&[f32]; 5] = core::array::from_fn(|k| &flat[(r + k) * W..(r + k + 1) * W]);
                        let o = ((y0 + r + P) * S + P) as isize + off;
                        let s: [&[f32]; 3] = core::array::from_fn(|c| &self.sum[c][o as usize..o as usize + W]);
                        let (i, g) = (&inv[r * W..(r + 1) * W], &mut wgt[r * W..(r + 1) * W]);
                        let (a0, rest) = acc.split_at_mut(STRIP * W);
                        let (a1, a2) = rest.split_at_mut(STRIP * W);
                        let (a0, a1, a2) =
                            (&mut a0[r * W..(r + 1) * W], &mut a1[r * W..(r + 1) * W], &mut a2[r * W..(r + 1) * W]);
                        for x in 0..W {
                            let p = (f[0][x] + f[1][x] + f[2][x] + f[3][x] + f[4][x]) * 0.04;
                            let u = (p * i[x] - 1.0).max(0.0) * 1.6;
                            let w = 1.0 / (1.0 + u + 0.5 * u * u + 0.1667 * u * u * u);
                            let w = w * w;
                            a0[x] += w * s[0][x];
                            a1[x] += w * s[1][x];
                            a2[x] += w * s[2][x];
                            g[x] += w;
                        }
                    }
                }
            }
            for c in 0..3 {
                for r in 0..STRIP {
                    let o = (y0 + r + P) * S + P;
                    let d = &mut out[(c * H + y0 + r) * W..(c * H + y0 + r + 1) * W];
                    let (n, g) = (&now.c[c][o..o + W], &wgt[r * W..(r + 1) * W]);
                    let a = &acc[(c * STRIP + r) * W..(c * STRIP + r + 1) * W];
                    for x in 0..W {
                        d[x] = ((n[x] + (a[x] / g[x] - n[x]) * k) * 4.0 + 0.5) as u16;
                    }
                }
            }
        }
        out
    }
}

fn load(dir: &str, seg: usize) -> Vec<Vec<u8>> {
    let mut ff = Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-v",
            "error",
            "-i",
            &format!("{dir}/{seg:03}.mkv"),
            "-f",
            "rawvideo",
            "-pix_fmt",
            "yuv444p",
            "-",
        ])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut pipe = ff.stdout.take().unwrap();
    let out = (0..RUN)
        .map(|_| {
            let mut f = vec![0u8; 3 * W * H];
            pipe.read_exact(&mut f).unwrap();
            f
        })
        .collect();
    drop(pipe);
    ff.wait().unwrap();
    out
}

pub fn run(from: &str, to: &str, first: usize, last: usize, total: usize) {
    std::fs::create_dir_all(to).unwrap();
    for seg in first..last {
        let done = format!("{to}/{seg:03}.mkv");
        if std::path::Path::new(&done).exists() {
            continue;
        }
        let at = std::time::Instant::now();
        let mut raw: Vec<(usize, Vec<u8>)> = vec![];
        for s in seg.saturating_sub(1)..(seg + 2).min(total) {
            let near = (seg * RUN).saturating_sub(SPAN)..(seg + 1) * RUN + SPAN;
            raw.extend(
                load(from, s).into_iter().enumerate().map(|(i, f)| (s * RUN + i, f)).filter(|f| near.contains(&f.0)),
            );
        }
        let base = raw[0].0;
        let count = raw.len();
        let pics: Vec<Mutex<Option<Pic>>> = (0..count).map(|_| Mutex::new(None)).collect();
        let out: Vec<Mutex<Vec<u16>>> = (0..RUN).map(|_| Mutex::new(vec![])).collect();
        let next = AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| {
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= count {
                            break;
                        }
                        *pics[i].lock().unwrap() = Some(Pic::new(&raw[i].1));
                    }
                });
            }
        });
        let pics: Vec<Pic> = pics.into_iter().map(|p| p.into_inner().unwrap().unwrap()).collect();
        let next = AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| {
                    let mut desk = Desk::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= RUN {
                            break;
                        }
                        let f = seg * RUN + i;
                        let (k, trust) = force(f as f32 / 30.0);
                        *out[i].lock().unwrap() = if k == 0.0 {
                            raw[f - base].1.iter().map(|v| *v as u16 * 4).collect()
                        } else {
                            let me = f - base;
                            let refs: Vec<&Pic> = (me.saturating_sub(SPAN)..(me + SPAN + 1).min(count))
                                .filter(|j| *j != me)
                                .map(|j| &pics[j])
                                .collect();
                            desk.blend(&pics[me], &refs);
                            desk.polish(&pics[me], k, trust)
                        };
                    }
                });
            }
        });
        let part = format!("{to}/{seg:03}.part.mkv");
        let mut ff = Command::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-y",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "yuv444p10le",
                "-s",
                "1920x1080",
                "-r",
                "30",
                "-i",
                "-",
            ])
            .args(["-c:v", "libx264", "-preset", "veryfast", "-crf", "6", "-pix_fmt", "yuv444p10le", &part])
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let mut pipe = ff.stdin.take().unwrap();
        for f in out {
            let b: Vec<u8> = f.into_inner().unwrap().iter().flat_map(|v| v.to_le_bytes()).collect();
            pipe.write_all(&b).unwrap();
        }
        drop(pipe);
        assert!(ff.wait().unwrap().success());
        std::fs::rename(&part, &done).unwrap();
        println!("clean {seg} {:.1?}", at.elapsed());
    }
}
