use crate::wide::*;

const SHAPES: &[(char, f32, &str)] = &[
    ('じ', 6.0, "c32,11 31,48 33,76 50,89 70,82 86,63/l60,17 66,30/l75,11 81,24"),
    ('し', 6.0, "c31,11 30,48 32,76 49,89 69,82 87,63"),
    ('は', 6.0, "c17,13 11,50 17,89/l36,32 91,32/c66,11 66,60 64,79 49,89 37,80 45,69 66,71 91,87"),
    ('め', 5.8, "c25,18 33,50 49,78/c63,10 52,52 31,85 14,76 15,52 36,34 62,29 85,43 88,66 74,84 52,92"),
    ('ま', 6.0, "l14,25 86,25/l18,47 82,47/c52,8 52,58 50,79 36,89 21,81 29,69 52,70 84,88"),
    ('て', 6.0, "c10,21 45,19 90,16/c86,17 58,32 45,52 51,76 80,89"),
    ('月', 5.4, "c25,12 25,50 22,74 12,92/l25,12 78,12 78,84/c78,84 77,92 70,92 60,90/l26,37 77,37/l25,61 77,61"),
    (
        '光',
        5.4,
        "l50,8 50,42/l22,16 32,34/l79,15 68,33/l8,45 92,45/c37,46 36,66 28,80 10,91/c61,46 61,70 62,84 70,88 84,87 90,84 92,70",
    ),
    (
        '夜',
        4.8,
        "l50,5 50,18/l8,20 92,20/c33,22 24,42 8,56/l23,44 23,92/c56,26 50,42 38,56/l50,38 82,38/c82,38 76,60 62,78 36,92/l52,50 62,62/c48,56 60,74 74,86 94,92",
    ),
    (
        '花',
        5.2,
        "l8,20 92,20/l34,8 34,32/l66,8 66,32/c33,36 26,50 8,66/l25,52 25,92/c82,44 72,54 52,64/c54,38 54,70 55,84 64,88 80,87 88,84 90,72",
    ),
    (
        '海',
        4.6,
        "l12,12 24,22/l7,38 19,46/c8,92 18,78 26,60/c42,6 38,18 30,30/l40,17 92,17/l42,32 82,32/c42,32 40,50 36,74/c82,32 82,60 80,78 74,92 62,90/l28,53 96,53/l36,74 90,74/l58,34 56,72",
    ),
    (
        '星',
        5.0,
        "l28,8 74,8 74,42 28,42 28,8 74,8/l28,25 74,25/c30,48 24,58 12,68/l24,58 84,58/l50,46 50,90/l22,74 78,74/l8,91 92,91",
    ),
    (
        '音',
        5.0,
        "l50,4 50,14/l18,16 82,16/l34,20 40,34/l66,20 60,34/l8,37 92,37/l26,50 74,50 74,92 26,92 26,50 74,50/l26,71 74,71",
    ),
    (
        '点',
        5.2,
        "l48,6 48,36/l48,20 82,20/l24,36 76,36 76,62 24,62 24,36 76,36/l18,74 10,92/l38,74 42,90/l60,74 66,90/l80,74 92,91",
    ),
    ('。', 4.6, "o22,78,11"),
];

pub const RES: usize = 256;
pub const SPAN: f32 = 60.0;

pub struct Font {
    chars: Vec<char>,
    pub sdf: Vec<Vec<f32>>,
}

fn segments(spec: &str) -> Vec<[f32; 4]> {
    let mut out = vec![];
    for s in spec.split('/') {
        let kind = s.as_bytes()[0];
        let n: Vec<f32> = s[1..].split([',', ' ']).map(|v| v.parse().unwrap()).collect();
        if kind == b'o' {
            for k in 0..48 {
                let p = |k: usize| {
                    let a = k as f32 / 48.0 * std::f32::consts::TAU;
                    [n[0] + n[2] * a.cos(), n[1] + n[2] * a.sin()]
                };
                let (a, b) = (p(k), p(k + 1));
                out.push([a[0], a[1], b[0], b[1]]);
            }
            continue;
        }
        let mut p: Vec<[f32; 3]> = n.chunks(2).map(|c| [c[0], c[1], 0.0]).collect();
        if kind == b'p' {
            p.push(p[0]);
        }
        if kind == b'c' && p.len() > 2 {
            p = catmull(&p, 2.0);
        }
        out.extend(p.windows(2).map(|w| [w[0][0], w[0][1], w[1][0], w[1][1]]));
    }
    out
}

impl Font {
    pub fn new() -> Font {
        let sdf = par(SHAPES.to_vec(), |_, (_, half, spec)| {
            let seg = segments(spec);
            (0..RES * RES)
                .map(|k| {
                    let g = |i: usize| (i as f32 + 0.5) / RES as f32 * 2.0 * SPAN - SPAN + 50.0;
                    let (x, y) = (g(k % RES), g(k / RES));
                    let mut d = 1e9f32;
                    for s in &seg {
                        let (dx, dy) = (s[2] - s[0], s[3] - s[1]);
                        let t = (((x - s[0]) * dx + (y - s[1]) * dy) / (dx * dx + dy * dy).max(1e-9)).clamp(0.0, 1.0);
                        d = d.min((x - s[0] - dx * t).powi(2) + (y - s[1] - dy * t).powi(2));
                    }
                    (d.sqrt() - half) / SPAN
                })
                .collect()
        });
        Font { chars: SHAPES.iter().map(|s| s.0).collect(), sdf }
    }

    pub fn id(&self, c: char) -> usize {
        self.chars.iter().position(|x| *x == c).unwrap_or_else(|| panic!("glyph {c}"))
    }

    pub fn at(&self, id: usize, x: f32, y: f32) -> f32 {
        sample(&self.sdf[id], RES, x, y)
    }
}

pub fn sample(t: &[f32], n: usize, x: f32, y: f32) -> f32 {
    let u = ((x * 0.5 + 0.5) * n as f32 - 0.5).clamp(0.0, n as f32 - 1.001);
    let v = ((y * 0.5 + 0.5) * n as f32 - 0.5).clamp(0.0, n as f32 - 1.001);
    let (i, j) = (u as usize, v as usize);
    let (a, b) = (u - i as f32, v - j as f32);
    (t[j * n + i] * (1.0 - a) + t[j * n + i + 1] * a) * (1.0 - b)
        + (t[j * n + n + i] * (1.0 - a) + t[j * n + n + i + 1] * a) * b
}

#[inline(always)]
pub fn sample16(t: &[f32], n: usize, x: F, y: F) -> F {
    let s = F::s(n as f32 * 0.5);
    let u = (x * s + s - F::s(0.5)).clamp(0.0, n as f32 - 1.01);
    let v = (y * s + s - F::s(0.5)).clamp(0.0, n as f32 - 1.01);
    let (i, j) = (u.to_i(), v.to_i());
    let (a, b) = (u - i.to_f(), v - j.to_f());
    let k = j * I::s(n as i32) + i;
    let p = F::gather(t, k).mix(F::gather(t, k + I::s(1)), a);
    let q = F::gather(t, k + I::s(n as i32)).mix(F::gather(t, k + I::s(n as i32 + 1)), a);
    p.mix(q, b)
}

fn catmull(p: &[[f32; 3]], step: f32) -> Vec<[f32; 3]> {
    let n = p.len();
    let mut out = vec![];
    let ghost = |a: [f32; 3], b: [f32; 3]| [2.0 * a[0] - b[0], 2.0 * a[1] - b[1], a[2]];
    let get = |i: isize| -> [f32; 3] {
        if i < 0 {
            ghost(p[0], p[1])
        } else if i as usize >= n {
            ghost(p[n - 1], p[n - 2])
        } else {
            p[i as usize]
        }
    };
    let dist = |a: [f32; 3], b: [f32; 3]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt().max(1e-3);
    for i in 0..n - 1 {
        let q = [get(i as isize - 1), get(i as isize), get(i as isize + 1), get(i as isize + 2)];
        let t: [f32; 4] = {
            let a = dist(q[0], q[1]).sqrt();
            let b = a + dist(q[1], q[2]).sqrt();
            [0.0, a, b, b + dist(q[2], q[3]).sqrt()]
        };
        let m = (dist(q[1], q[2]) / step).ceil().max(1.0) as usize;
        for k in 0..m {
            let u = t[1] + (t[2] - t[1]) * k as f32 / m as f32;
            let l = |a: [f32; 3], b: [f32; 3], ta: f32, tb: f32| -> [f32; 3] {
                core::array::from_fn(|c| (a[c] * (tb - u) + b[c] * (u - ta)) / (tb - ta))
            };
            let a1 = l(q[0], q[1], t[0], t[1]);
            let a2 = l(q[1], q[2], t[1], t[2]);
            let a3 = l(q[2], q[3], t[2], t[3]);
            let b1 = l(a1, a2, t[0], t[2]);
            let b2 = l(a2, a3, t[1], t[3]);
            out.push(l(b1, b2, t[1], t[2]));
        }
    }
    out.push(p[n - 1]);
    out
}
