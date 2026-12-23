use crate::wide::par;
use std::collections::HashMap;

type P2 = [f64; 2];
type P3 = [f64; 3];

#[derive(Clone)]
struct Facet {
    poly: Vec<P2>,
    map: [f64; 6],
    layer: f64,
    kind: usize,
}

impl Facet {
    fn new(kind: usize, paper: [P2; 3], folded: [P2; 3], layer: f64) -> Facet {
        let (a, b, c) = (paper[0], paper[1], paper[2]);
        let (u1, v1, u2, v2) = (b[0] - a[0], b[1] - a[1], c[0] - a[0], c[1] - a[1]);
        let det = u1 * v2 - u2 * v1;
        let mut m = [0.0; 6];
        for k in 0..2 {
            let (d1, d2) = (folded[1][k] - folded[0][k], folded[2][k] - folded[0][k]);
            m[k * 3] = (d1 * v2 - d2 * v1) / det;
            m[k * 3 + 1] = (d2 * u1 - d1 * u2) / det;
            m[k * 3 + 2] = folded[0][k] - m[k * 3] * a[0] - m[k * 3 + 1] * a[1];
        }
        Facet { poly: paper.to_vec(), map: m, layer, kind }
    }
    fn go(&self, p: P2) -> P2 {
        let m = &self.map;
        [m[0] * p[0] + m[1] * p[1] + m[2], m[3] * p[0] + m[4] * p[1] + m[5]]
    }
    fn face(&self) -> f64 {
        (self.map[0] * self.map[4] - self.map[1] * self.map[3]).signum()
    }
    fn mid(&self) -> P2 {
        let n = self.poly.len() as f64;
        let s = self.poly.iter().fold([0.0, 0.0], |s, p| [s[0] + p[0], s[1] + p[1]]);
        [s[0] / n, s[1] / n]
    }
    fn cut(&self, o: P2, d: P2) -> (Option<Facet>, Option<Facet>) {
        let side: Vec<f64> = self
            .poly
            .iter()
            .map(|p| {
                let q = self.go(*p);
                let s = d[0] * (q[1] - o[1]) - d[1] * (q[0] - o[0]);
                if s.abs() < 1e-7 { 0.0 } else { s }
            })
            .collect();
        let part = |sg: f64| {
            let n = self.poly.len();
            let mut v: Vec<P2> = vec![];
            for i in 0..n {
                let j = (i + 1) % n;
                let (a, b) = (side[i] * sg, side[j] * sg);
                if a >= 0.0 {
                    v.push(self.poly[i]);
                }
                if a * b < 0.0 {
                    let t = a / (a - b);
                    v.push([
                        self.poly[i][0] + t * (self.poly[j][0] - self.poly[i][0]),
                        self.poly[i][1] + t * (self.poly[j][1] - self.poly[i][1]),
                    ]);
                }
            }
            (side.iter().any(|s| s * sg > 0.0) && v.len() >= 3).then(|| Facet { poly: v, ..self.clone() })
        };
        (part(1.0), part(-1.0))
    }
    fn mirror(&mut self, o: P2, d: P2) {
        let l = (d[0] * d[0] + d[1] * d[1]).sqrt();
        let (c, s) = (d[0] / l, d[1] / l);
        let (a, b) = (c * c - s * s, 2.0 * c * s);
        let m = self.map;
        let tx = m[2] - o[0];
        let ty = m[5] - o[1];
        self.map = [
            a * m[0] + b * m[3],
            a * m[1] + b * m[4],
            a * tx + b * ty + o[0],
            b * m[0] - a * m[3],
            b * m[1] - a * m[4],
            b * tx - a * ty + o[1],
        ];
    }
}

fn fold(fs: &mut Vec<Facet>, pick: impl Fn(&Facet) -> bool, o: P2, d: P2, layer: impl Fn(f64) -> f64) {
    let mut out = vec![];
    for f in fs.drain(..) {
        if !pick(&f) {
            out.push(f);
            continue;
        }
        let (stay, mv) = f.cut(o, d);
        out.extend(stay);
        if let Some(mut m) = mv {
            m.mirror(o, d);
            m.layer = layer(m.layer);
            out.push(m);
        }
    }
    *fs = out;
}

fn score(fs: &mut Vec<Facet>, pick: impl Fn(&Facet) -> bool, o: P2, d: P2) {
    let mut out = vec![];
    for f in fs.drain(..) {
        if pick(&f) {
            let (a, b) = f.cut(o, d);
            out.extend(a);
            out.extend(b);
        } else {
            out.push(f);
        }
    }
    *fs = out;
}

#[derive(Clone, Copy)]
enum Crease {
    Flat,
    Fold { sign: f64, open: f64, start: f64, end: f64 },
    Wing { sign: f64 },
    Flex { sign: f64 },
}

struct Hinge {
    v: [usize; 4],
    len: f64,
    crease: Crease,
}

pub struct Paper {
    pub tris: Vec<[u16; 3]>,
    pub wings: Vec<Vec<Vec<[f32; 3]>>>,
}

const HINGE: f64 = -0.115;
pub const WING_STEPS: usize = 21;
pub const FLEX_STEPS: usize = 5;

fn facets() -> Vec<Facet> {
    let q = 0.207_106_78;
    let (a, b, c, d, o) = ([0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0], [0.5, 0.5]);
    let (p1, p2, p3, p4) = ([0.5, q], [1.0 - q, 0.5], [0.5, 1.0 - q], [q, 0.5]);
    let (up, dn, zero, rt, lf) =
        ([0.0, 0.292_893_22], [0.0, -std::f64::consts::FRAC_1_SQRT_2], [0.0, 0.0], [q, -q], [-q, -q]);
    let mut f = vec![
        Facet::new(1, [a, b, p1], [up, dn, rt], 4.0),
        Facet::new(2, [d, a, p4], [dn, up, lf], 4.0),
        Facet::new(3, [b, c, p2], [dn, up, rt], -4.0),
        Facet::new(4, [c, d, p3], [up, dn, lf], -4.0),
        Facet::new(5, [a, p1, p4], [up, rt, lf], 3.0),
        Facet::new(6, [c, p3, p2], [up, lf, rt], -3.0),
        Facet::new(7, [o, p4, p1], [zero, lf, rt], 2.0),
        Facet::new(8, [o, p2, p3], [zero, rt, lf], -2.0),
        Facet::new(9, [o, p1, b], [zero, rt, dn], 1.0),
        Facet::new(10, [o, b, p2], [zero, dn, rt], -1.0),
        Facet::new(11, [o, d, p4], [zero, dn, lf], 1.0),
        Facet::new(12, [o, p3, d], [zero, lf, dn], -1.0),
    ];
    let t = dn;
    let ang = 11.25f64.to_radians();
    let (r, l) = ([ang.sin(), ang.cos()], [ang.sin(), -ang.cos()]);
    fold(&mut f, |x| [1, 5, 7, 9].contains(&x.kind) && x.layer <= 4.0 && x.layer > 0.0, t, r, |x| 9.0 - x);
    fold(&mut f, |x| [2, 5, 7, 11].contains(&x.kind) && x.layer <= 4.0 && x.layer > 0.0, t, l.map(|v| v), |x| 9.0 - x);
    fold(&mut f, |x| [3, 6, 8, 10].contains(&x.kind) && x.layer >= -4.0 && x.layer < 0.0, t, r, |x| -9.0 - x);
    fold(&mut f, |x| [4, 6, 8, 12].contains(&x.kind) && x.layer >= -4.0 && x.layer < 0.0, t, l, |x| -9.0 - x);
    let inside = |x: f64| x.signum() * (10.0 - x.abs()) * 0.05;
    let right = |x: &Facet| [1, 3, 9, 10].contains(&x.kind);
    let left = |x: &Facet| [2, 4, 11, 12].contains(&x.kind);
    let below = |x: &Facet| x.poly.iter().any(|p| x.go(*p)[1] < -0.5);
    let neck = 46f64.to_radians();
    let tail = 30f64.to_radians();
    let bis = |th: f64| {
        let a = (th - std::f64::consts::FRAC_PI_2) * 0.5;
        [a.cos(), a.sin()]
    };
    let nd = bis(neck);
    fold(&mut f, |x| right(x) && below(x), [0.0, -0.262], nd, inside);
    let td = bis(tail);
    fold(&mut f, |x| left(x) && below(x), [0.0, -0.268], [td[0], -td[1]], inside);
    let along = |s: f64| {
        let o = [0.0, -0.262];
        let v = [neck.cos(), neck.sin()];
        [o[0] + v[0] * s, o[1] + v[1] * s]
    };
    let hd = (neck + (-38f64).to_radians()) * 0.5 + std::f64::consts::FRAC_PI_2;
    let headish = |x: &Facet| right(x) && x.layer.abs() < 0.6;
    fold(&mut f, headish, along(0.335), [hd.cos(), hd.sin()], |x| x.signum() * (0.6 - x.abs()) * 0.1);
    let wing = |x: &Facet| [1, 2, 3, 4, 5, 6].contains(&x.kind) && x.layer.abs() >= 1.0;
    for v in [HINGE, 0.02, 0.15] {
        score(&mut f, wing, [0.0, v], [1.0, 0.0]);
    }
    f
}

fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: P3, b: P3) -> P3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn unit(a: P3) -> P3 {
    let l = dot(a, a).sqrt().max(1e-12);
    [a[0] / l, a[1] / l, a[2] / l]
}

fn bend(x: [P3; 4]) -> (f64, [P3; 4]) {
    let n1 = cross(sub(x[0], x[2]), sub(x[0], x[3]));
    let n2 = cross(sub(x[1], x[3]), sub(x[1], x[2]));
    let e = sub(x[3], x[2]);
    let l = dot(e, e).sqrt().max(1e-9);
    let (s1, s2) = (dot(n1, n1).max(1e-12), dot(n2, n2).max(1e-12));
    let (h1, h2) = (unit(n1), unit(n2));
    let th = (dot(cross(h1, h2), e) / l).atan2(dot(h1, h2));
    let k = |v: P3, s: f64| [v[0] * s, v[1] * s, v[2] * s];
    let add = |a: P3, b: P3| [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
    let u1 = k(n1, l / s1);
    let u2 = k(n2, l / s2);
    let u3 = add(k(n1, dot(sub(x[0], x[3]), e) / (l * s1)), k(n2, dot(sub(x[1], x[3]), e) / (l * s2)));
    let u4 = add(k(n1, -dot(sub(x[0], x[2]), e) / (l * s1)), k(n2, -dot(sub(x[1], x[2]), e) / (l * s2)));
    (th, [k(u1, -1.0), k(u2, -1.0), k(u3, -1.0), k(u4, -1.0)])
}

struct Sheet {
    p: Vec<P3>,
    v: Vec<P3>,
    edges: Vec<(usize, usize, f64)>,
    hinges: Vec<Hinge>,
    last: Vec<f64>,
    key: [usize; 5],
    twin: Vec<usize>,
}

fn align(p: &[P3], key: [usize; 5], twin: &[usize]) -> Vec<P3> {
    let [o, p1, p2, p3, p4] = key.map(|k| p[k]);
    let m = |a: P3, b: P3| [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, (a[2] + b[2]) * 0.5];
    let f = unit(sub(m(p1, p2), m(p3, p4)));
    let s0 = sub(m(p2, p3), m(p1, p4));
    let d = dot(s0, f);
    let s = unit([s0[0] - f[0] * d, s0[1] - f[1] * d, s0[2] - f[2] * d]);
    let u = cross(f, s);
    let c = m(m(p1, p2), m(p3, p4));
    let c = [c[0] * 0.75 + o[0] * 0.25, c[1] * 0.75 + o[1] * 0.25, c[2] * 0.75 + o[2] * 0.25];
    let q: Vec<P3> = p
        .iter()
        .map(|x| {
            let r = sub(*x, c);
            [dot(r, f), dot(r, s), dot(r, u)]
        })
        .collect();
    q.iter()
        .enumerate()
        .map(|(i, a)| {
            let b = q[twin[i]];
            [(a[0] + b[0]) * 0.5, (a[1] - b[1]) * 0.5, (a[2] + b[2]) * 0.5]
        })
        .collect()
}

struct Pose {
    fold: f64,
    wing: f64,
    flex: f64,
}

impl Sheet {
    fn target(&self, c: Crease, s: &Pose) -> (f64, f64) {
        let pi = std::f64::consts::PI;
        match c {
            Crease::Flat => (0.0, 0.35),
            Crease::Fold { sign, open, start, end } => {
                let t = ((s.fold - start) / (end - start)).clamp(0.0, 1.0);
                (sign * pi * open * t * t * (3.0 - 2.0 * t), 1.0)
            }
            Crease::Wing { sign } => {
                let t = ((s.fold - 0.45) / 0.55).clamp(0.0, 1.0);
                (sign * s.wing * t, 1.0)
            }
            Crease::Flex { sign } => (sign * s.flex * s.fold, 1.0),
        }
    }

    fn step(&mut self, s: &Pose, sub_steps: usize, damp: f64) {
        for _ in 0..sub_steps {
            self.p = align(&self.p, self.key, &self.twin);
            let old = self.p.clone();
            for (p, v) in self.p.iter_mut().zip(&self.v) {
                for k in 0..3 {
                    p[k] += v[k];
                }
            }
            for _ in 0..6 {
                for h in 0..self.hinges.len() {
                    let (goal, k) = self.target(self.hinges[h].crease, s);
                    let id = self.hinges[h].v;
                    let (mut th, g) = bend(id.map(|i| self.p[i]));
                    let two = std::f64::consts::TAU;
                    th += two * ((self.last[h] - th) / two).round();
                    self.last[h] = th;
                    let c = (th - goal).clamp(-0.25, 0.25);
                    let w: f64 = g.iter().map(|v| dot(*v, *v)).sum();
                    let lam = -c * k * 0.35 / (w + 0.02 / self.hinges[h].len.max(0.02));
                    for (i, gi) in id.iter().zip(g) {
                        for a in 0..3 {
                            self.p[*i][a] += lam * gi[a];
                        }
                    }
                }
                for _ in 0..4 {
                    for &(a, b, l) in &self.edges {
                        let d = sub(self.p[b], self.p[a]);
                        let n = dot(d, d).sqrt().max(1e-9);
                        let k = 0.5 * (n - l) / n;
                        for c in 0..3 {
                            self.p[a][c] += d[c] * k;
                            self.p[b][c] -= d[c] * k;
                        }
                    }
                }
            }
            for i in 0..self.p.len() {
                for k in 0..3 {
                    self.v[i][k] = (self.p[i][k] - old[i][k]) * damp;
                }
            }
        }
    }

    fn strain(&self) -> f64 {
        self.edges
            .iter()
            .map(|&(a, b, l)| (dot(sub(self.p[a], self.p[b]), sub(self.p[a], self.p[b])).sqrt() / l - 1.0).abs())
            .fold(0.0, f64::max)
    }
}

pub fn build() -> Paper {
    let fs = facets();
    let mut verts: Vec<P2> = vec![];
    let mut find = |p: P2| -> usize {
        for (i, q) in verts.iter().enumerate() {
            if (q[0] - p[0]).abs() + (q[1] - p[1]).abs() < 2e-5 {
                return i;
            }
        }
        verts.push(p);
        verts.len() - 1
    };
    let mut rings: Vec<Vec<usize>> = fs.iter().map(|f| f.poly.iter().map(|p| find(*p)).collect::<Vec<_>>()).collect();
    for r in rings.iter_mut() {
        r.dedup();
        if r.first() == r.last() {
            r.pop();
        }
        let mut full = vec![];
        for i in 0..r.len() {
            let (a, b) = (r[i], r[(i + 1) % r.len()]);
            let (pa, pb) = (verts[a], verts[b]);
            let d = [pb[0] - pa[0], pb[1] - pa[1]];
            let l2 = d[0] * d[0] + d[1] * d[1];
            let mut on: Vec<(f64, usize)> = vec![];
            for (k, q) in verts.iter().enumerate() {
                if k == a || k == b {
                    continue;
                }
                let t = ((q[0] - pa[0]) * d[0] + (q[1] - pa[1]) * d[1]) / l2;
                let off = ((q[0] - pa[0]) * d[1] - (q[1] - pa[1]) * d[0]).abs() / l2.sqrt();
                if t > 1e-4 && t < 1.0 - 1e-4 && off < 2e-5 {
                    on.push((t, k));
                }
            }
            on.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap());
            full.push(a);
            full.extend(on.iter().map(|x| x.1));
        }
        *r = full;
    }
    let mut tris: Vec<[usize; 3]> = vec![];
    let mut owner = vec![];
    for (k, r) in rings.iter().enumerate() {
        if r.len() < 3 {
            continue;
        }
        if r.len() == 3 {
            tris.push([r[0], r[1], r[2]]);
            owner.push(k);
        } else {
            let mut c = [0.0, 0.0];
            for v in r {
                c[0] += verts[*v][0] / r.len() as f64;
                c[1] += verts[*v][1] / r.len() as f64;
            }
            verts.push(c);
            let m = verts.len() - 1;
            for i in 0..r.len() {
                tris.push([r[i], r[(i + 1) % r.len()], m]);
                owner.push(k);
            }
        }
    }
    let mut adj: HashMap<(usize, usize), Vec<(usize, usize)>> = HashMap::new();
    for (t, v) in tris.iter().enumerate() {
        for i in 0..3 {
            let (a, b, c) = (v[i], v[(i + 1) % 3], v[(i + 2) % 3]);
            adj.entry((a.min(b), a.max(b))).or_default().push((t, c));
        }
    }
    let len = |a: usize, b: usize| ((verts[a][0] - verts[b][0]).powi(2) + (verts[a][1] - verts[b][1]).powi(2)).sqrt();
    let mut keys: Vec<_> = adj.keys().copied().collect();
    keys.sort();
    let edges: Vec<_> = keys.iter().map(|&(a, b)| (a, b, len(a, b))).collect();
    let mut hinges = vec![];
    for &(a, b) in &keys {
        let s = &adj[&(a, b)];
        if s.len() != 2 {
            continue;
        }
        let (f, g) = (&fs[owner[s[0].0]], &fs[owner[s[1].0]]);
        let crease = if owner[s[0].0] == owner[s[1].0] {
            Crease::Flat
        } else if f.face() == g.face() {
            let mid = f.go([(verts[a][0] + verts[b][0]) * 0.5, (verts[a][1] + verts[b][1]) * 0.5]);
            let ea = f.go(verts[a]);
            let eb = f.go(verts[b]);
            let level = (ea[1] - eb[1]).abs() < 1e-6;
            let side = if f.layer > 0.0 { 1.0 } else { -1.0 };
            if level && (mid[1] - HINGE).abs() < 1e-6 && f.layer.abs() >= 1.0 {
                Crease::Wing { sign: -f.face() * side }
            } else if level
                && mid[1] > HINGE + 0.01
                && f.layer.abs() >= 1.0
                && ((mid[1] - 0.02).abs() < 1e-6 || (mid[1] - 0.15).abs() < 1e-6)
            {
                Crease::Flex { sign: -f.face() * side }
            } else {
                Crease::Flat
            }
        } else {
            let valley = (f.face() > 0.0) == (g.layer > f.layer);
            let sign = if valley { -1.0 } else { 1.0 };
            let ks = [f.kind.min(g.kind), f.kind.max(g.kind)];
            let deep = f.layer.abs().min(g.layer.abs()) < 0.6;
            let low = f.go(f.mid())[1].min(g.go(g.mid())[1]);
            let tip = f.layer.abs().max(g.layer.abs()) < 0.6;
            let open = if tip && f.layer * g.layer < 0.0 {
                0.925
            } else if tip {
                0.988
            } else if deep {
                0.965
            } else if ks[0] >= 7 {
                if low > -0.5 { 0.70 } else { 0.95 }
            } else if ks == [5, 7] || ks == [6, 8] {
                0.93
            } else {
                0.955
            };
            let (start, end) = if deep { (0.10, 1.0) } else { (0.0, 0.88) };
            Crease::Fold { sign, open, start, end }
        };
        hinges.push(Hinge { v: [s[0].1, s[1].1, a, b], len: len(a, b), crease });
    }
    for h in hinges.iter_mut() {
        let t = &verts;
        let q = |i: usize| t[h.v[i]];
        let s = (q(3)[0] - q(2)[0]) * (q(0)[1] - q(2)[1]) - (q(3)[1] - q(2)[1]) * (q(0)[0] - q(2)[0]);
        if s < 0.0 {
            h.v.swap(0, 1);
        }
    }
    let n = verts.len();
    let twin: Vec<usize> = verts
        .iter()
        .map(|p| verts.iter().position(|q| (q[0] - 1.0 + p[1]).abs() + (q[1] - 1.0 + p[0]).abs() < 1e-4).unwrap())
        .collect();
    let start: Vec<P3> = (0..n)
        .map(|i| {
            let (mut p, mut l, mut c) = ([0.0, 0.0], 0.0, 0.0);
            for (t, k) in tris.iter().zip(&owner) {
                if t.contains(&i) {
                    let q = fs[*k].go(verts[i]);
                    p = [p[0] + q[0], p[1] + q[1]];
                    l += fs[*k].layer;
                    c += 1.0;
                }
            }
            [p[0] / c, -l / c * 0.004, p[1] / c]
        })
        .collect();
    let last = vec![0.0; hinges.len()];

    let id = |p: P2| verts.iter().position(|q| (q[0] - p[0]).abs() + (q[1] - p[1]).abs() < 1e-4).unwrap();
    let q = 0.207_106_78;
    let key = [id([0.5, 0.5]), id([0.5, q]), id([1.0 - q, 0.5]), id([0.5, 1.0 - q]), id([q, 0.5])];
    let mut sheet = Sheet { p: start, v: vec![[0.0; 3]; n], edges, hinges, last, key, twin: twin.clone() };
    let frame = |p: &[P3]| -> Vec<[f32; 3]> { align(p, key, &twin).iter().map(|v| v.map(|x| x as f32)).collect() };
    let rest = 1.42;
    sheet.last =
        sheet.hinges.iter().map(|h| sheet.target(h.crease, &Pose { fold: 1.0, wing: 0.0, flex: 0.0 }).0).collect();
    for k in 1..=60 {
        sheet.step(&Pose { fold: 1.0, wing: rest * (k as f64 / 40.0).min(1.0), flex: 0.0 }, 8, 0.5);
    }
    let (sp, sl) = (sheet.p.clone(), sheet.last.clone());
    let strain = sheet.strain();
    let wings = par((0..FLEX_STEPS).collect(), |_, f| {
        let flex = (f as f64 / (FLEX_STEPS - 1) as f64 - 0.5) * 0.9;
        let mut out: Vec<Vec<[f32; 3]>> = vec![vec![]; WING_STEPS];
        for dir in [1i32, -1] {
            let hinges = sheet.hinges.iter().map(|h| Hinge { v: h.v, len: h.len, crease: h.crease }).collect();
            let mut s = Sheet {
                p: sp.clone(),
                v: vec![[0.0; 3]; n],
                edges: sheet.edges.clone(),
                hinges,
                last: sl.clone(),
                key,
                twin: twin.clone(),
            };
            let mid = WING_STEPS as i32 / 2;
            for k in 0..=mid {
                let i = mid + dir * k;
                let wing = rest + (i - mid) as f64 / mid as f64 * 0.95;
                s.step(&Pose { fold: 1.0, wing, flex }, if k == 0 { 120 } else { 45 }, 0.5);
                if dir > 0 || k > 0 {
                    out[i as usize] = frame(&s.p);
                }
            }
        }
        out
    });
    eprintln!("crane: {} facets {} verts {} tris, strain {:.4}", fs.len(), n, tris.len(), strain);
    Paper { tris: tris.iter().map(|t| t.map(|i| i as u16)).collect(), wings }
}

impl Paper {
    pub fn flying(&self, wing: f32, flex: f32) -> Vec<[f32; 3]> {
        let x = (wing.clamp(-1.0, 1.0) * 0.5 + 0.5) * (WING_STEPS - 1) as f32;
        let i = (x as usize).min(WING_STEPS - 2);
        let y = (flex.clamp(-1.0, 1.0) * 0.5 + 0.5) * (FLEX_STEPS - 1) as f32;
        let j = (y as usize).min(FLEX_STEPS - 2);
        let a = lerp(&self.wings[j][i], &self.wings[j][i + 1], x - i as f32);
        let b = lerp(&self.wings[j + 1][i], &self.wings[j + 1][i + 1], x - i as f32);
        lerp(&a, &b, y - j as f32)
    }
}

pub fn lerp(a: &[[f32; 3]], b: &[[f32; 3]], t: f32) -> Vec<[f32; 3]> {
    a.iter().zip(b).map(|(a, b)| core::array::from_fn(|c| a[c] + (b[c] - a[c]) * t)).collect()
}
