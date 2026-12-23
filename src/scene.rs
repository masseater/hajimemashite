use crate::glyph::sample16;
use crate::wide::*;

pub type C3 = [f32; 3];
pub const FAR: f32 = 1e30;

pub fn add(a: C3, b: C3) -> C3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: C3, b: C3) -> C3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn mul(a: C3, k: f32) -> C3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
pub fn dot(a: C3, b: C3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: C3, b: C3) -> C3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn unit(a: C3) -> C3 {
    mul(a, 1.0 / dot(a, a).max(1e-20).sqrt())
}
pub fn mix(a: C3, b: C3, t: f32) -> C3 {
    add(mul(a, 1.0 - t), mul(b, t))
}
pub fn sm(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
pub fn hash(i: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9e37_79b1);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2c1b_3c6d);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297a_2d39);
    x ^= x >> 15;
    x as f32 / u32::MAX as f32
}

pub type R3 = [[f32; 3]; 3];
pub const EYE: R3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

pub fn spin(axis: C3, a: f32) -> R3 {
    let [x, y, z] = unit(axis);
    let (s, c) = a.sin_cos();
    let k = 1.0 - c;
    [
        [c + x * x * k, x * y * k - z * s, x * z * k + y * s],
        [y * x * k + z * s, c + y * y * k, y * z * k - x * s],
        [z * x * k - y * s, z * y * k + x * s, c + z * z * k],
    ]
}
pub fn turn(a: R3, b: R3) -> R3 {
    core::array::from_fn(|i| core::array::from_fn(|j| a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j]))
}
pub fn apply(m: R3, v: C3) -> C3 {
    core::array::from_fn(|i| dot(m[i], v))
}
pub fn basis(x: C3, y: C3, z: C3) -> R3 {
    core::array::from_fn(|i| [x[i], y[i], z[i]])
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Ball,
    Cube,
    Plate(u16),
    Mesh(u16),
    Group(u16),
}

#[derive(Clone, Copy)]
pub struct Prim {
    pub kind: Kind,
    pub mat: u16,
    pub tint: C3,
    pub tag: [f32; 4],
    m: R3,
    t: C3,
    inv: R3,
    size: C3,
}

impl Prim {
    pub fn new(kind: Kind, mat: u16, pos: C3, rot: R3, size: C3) -> Prim {
        let m = core::array::from_fn(|i| core::array::from_fn(|j| rot[i][j] * size[j]));
        let inv = core::array::from_fn(|i| core::array::from_fn(|j| rot[j][i] / size[i].max(1e-9)));
        Prim { kind, mat, tint: [1.0; 3], tag: [0.0; 4], m, t: pos, inv, size }
    }
    pub fn tint(mut self, c: C3) -> Prim {
        self.tint = c;
        self
    }
    pub fn tag(mut self, t: [f32; 4]) -> Prim {
        self.tag = t;
        self
    }
    pub fn span(&self) -> f32 {
        self.size[0]
    }
    pub fn spot(&self) -> C3 {
        self.t
    }
    #[inline(always)]
    fn point(&self, p: V) -> V {
        self.dir(p - V::s(self.t))
    }
    #[inline(always)]
    fn dir(&self, d: V) -> V {
        let r = |k: usize| V::s(self.inv[k]).dot(d);
        V(r(0), r(1), r(2))
    }
    #[inline(always)]
    fn normal(&self, n: V) -> V {
        let r = |k: usize| F::s(self.inv[0][k]) * n.0 + F::s(self.inv[1][k]) * n.1 + F::s(self.inv[2][k]) * n.2;
        V(r(0), r(1), r(2)).norm()
    }
}

#[derive(Clone, Copy, Default)]
pub struct Mat {
    pub base: C3,
    pub side: C3,
    pub glow: C3,
    pub rough: f32,
    pub metal: f32,
    pub coat: f32,
    pub line: f32,
    pub bevel: f32,
    pub paint: u8,
}

#[derive(Clone, Copy)]
struct Node {
    lo: C3,
    first: u32,
    hi: C3,
    n: u32,
}

fn grow(b: &mut (C3, C3), lo: C3, hi: C3) {
    for k in 0..3 {
        b.0[k] = b.0[k].min(lo[k]);
        b.1[k] = b.1[k].max(hi[k]);
    }
}
const EMPTY: (C3, C3) = ([1e30; 3], [-1e30; 3]);

fn build(boxes: &[(C3, C3)], leaf: usize) -> (Vec<Node>, Vec<u32>) {
    let mut order: Vec<u32> = (0..boxes.len() as u32).collect();
    let mid: Vec<C3> = boxes.iter().map(|b| mul(add(b.0, b.1), 0.5)).collect();
    let mut nodes = vec![Node { lo: [0.0; 3], first: 0, hi: [0.0; 3], n: 0 }];
    let mut todo = vec![(0usize, 0usize, boxes.len())];
    let area = |b: &(C3, C3)| {
        let d = sub(b.1, b.0);
        if d[0] < 0.0 { 0.0 } else { d[0] * d[1] + d[1] * d[2] + d[2] * d[0] }
    };
    while let Some((at, a, b)) = todo.pop() {
        let (mut all, mut c) = (EMPTY, EMPTY);
        for &i in &order[a..b] {
            grow(&mut all, boxes[i as usize].0, boxes[i as usize].1);
            grow(&mut c, mid[i as usize], mid[i as usize]);
        }
        nodes[at].lo = all.0;
        nodes[at].hi = all.1;
        let d = sub(c.1, c.0);
        let ax = (0..3).fold(0, |m, k| if d[k] > d[m] { k } else { m });
        if b - a <= leaf || d[ax] <= 0.0 {
            nodes[at].first = a as u32;
            nodes[at].n = (b - a) as u32;
            continue;
        }
        const N: usize = 12;
        let bin = |i: u32| (((mid[i as usize][ax] - c.0[ax]) / d[ax] * N as f32) as usize).min(N - 1);
        let mut bins = [(EMPTY, 0usize); N];
        for &i in &order[a..b] {
            let k = &mut bins[bin(i)];
            grow(&mut k.0, boxes[i as usize].0, boxes[i as usize].1);
            k.1 += 1;
        }
        let (mut right, mut acc, mut cnt) = ([0f32; N], EMPTY, 0);
        for k in (1..N).rev() {
            grow(&mut acc, bins[k].0.0, bins[k].0.1);
            cnt += bins[k].1;
            right[k] = area(&acc) * cnt as f32;
        }
        let (mut best, mut cut) = (f32::MAX, 1);
        (acc, cnt) = (EMPTY, 0);
        for k in 1..N {
            grow(&mut acc, bins[k - 1].0.0, bins[k - 1].0.1);
            cnt += bins[k - 1].1;
            let s = area(&acc) * cnt as f32 + right[k];
            if s < best {
                (best, cut) = (s, k);
            }
        }
        let mut m = a;
        for i in a..b {
            if bin(order[i]) < cut {
                order.swap(i, m);
                m += 1;
            }
        }
        if m == a || m == b {
            m = (a + b) / 2;
        }
        let first = nodes.len();
        nodes[at].first = first as u32;
        nodes.push(nodes[at]);
        nodes.push(nodes[at]);
        todo.push((first, a, m));
        todo.push((first + 1, m, b));
    }
    (nodes, order)
}

#[derive(Clone, Copy)]
pub struct Ray {
    o: V,
    d: V,
    inv: V,
}

impl Ray {
    #[inline(always)]
    fn new(o: V, d: V) -> Ray {
        let f = |x: F| x.abs().lt(F::s(1e-12)).sel(F::s(1e-12), x).rcp();
        Ray { o, d, inv: d.map(f) }
    }
}

#[derive(Clone, Copy)]
pub struct Hit {
    pub t: F,
    pub id: [I; 3],
    pub tri: I,
    pub far: F,
}

impl Hit {
    #[inline(always)]
    pub fn some(&self) -> M {
        self.id[0].gt(I::s(-1))
    }
}

#[inline(always)]
fn slab(n: &Node, r: &Ray, t: F) -> (M, F) {
    let a = (V::s(n.lo) - r.o) * r.inv;
    let b = (V::s(n.hi) - r.o) * r.inv;
    let near = a.0.min(b.0).max(a.1.min(b.1)).max(a.2.min(b.2).max(F::s(0.0)));
    let far = a.0.max(b.0).min(a.1.max(b.1)).min(a.2.max(b.2).min(t));
    (near.le(far), near)
}

#[inline(always)]
fn least(t: F, m: M) -> f32 {
    unsafe { core::arch::x86_64::_mm512_mask_reduce_min_ps(m.0, t.0) }
}

#[inline(always)]
fn walk(nodes: &[Node], r: &Ray, h: &mut Hit, act: M, mut leaf: impl FnMut(usize, usize, &mut Hit, M)) {
    let mut stack = [(0u32, 0f32); 64];
    let mut top = 0;
    let (m, _) = slab(&nodes[0], r, h.t);
    if !(m & act).any() {
        return;
    }
    let mut at = 0u32;
    loop {
        let n = &nodes[at as usize];
        if n.n > 0 {
            leaf(n.first as usize, n.n as usize, h, act);
        } else {
            let (ma, ta) = slab(&nodes[n.first as usize], r, h.t);
            let (mb, tb) = slab(&nodes[n.first as usize + 1], r, h.t);
            let (ma, mb) = (ma & act, mb & act);
            match (ma.any(), mb.any()) {
                (true, true) => {
                    let (a, b) = (least(ta, ma), least(tb, mb));
                    let (near, far, d) = if a <= b { (n.first, n.first + 1, b) } else { (n.first + 1, n.first, a) };
                    stack[top] = (far, d);
                    top += 1;
                    at = near;
                    continue;
                }
                (true, false) => {
                    at = n.first;
                    continue;
                }
                (false, true) => {
                    at = n.first + 1;
                    continue;
                }
                _ => {}
            }
        }
        let worst = -least(-h.t, act);
        loop {
            if top == 0 {
                return;
            }
            top -= 1;
            if stack[top].1 <= worst {
                at = stack[top].0;
                break;
            }
        }
    }
}

pub struct Mesh {
    nodes: Vec<Node>,
    tris: Vec<[C3; 3]>,
}

impl Mesh {
    pub fn new(v: &[C3], t: &[[u16; 3]]) -> Mesh {
        let tris: Vec<[C3; 3]> = t.iter().map(|t| t.map(|i| v[i as usize])).collect();
        let boxes: Vec<_> = tris
            .iter()
            .map(|t| {
                let mut b = EMPTY;
                t.iter().for_each(|p| grow(&mut b, *p, *p));
                b
            })
            .collect();
        let (nodes, order) = build(&boxes, 4);
        Mesh { nodes, tris: order.iter().map(|i| tris[*i as usize]).collect() }
    }
    #[inline(always)]
    fn hit(&self, r: &Ray, h: &mut Hit, act: M, any: bool, set: impl Fn(&mut Hit, M)) {
        walk(&self.nodes, r, h, act, |first, n, h, act| {
            for k in first..first + n {
                let [a, b, c] = self.tris[k];
                let (e1, e2) = (V::s(sub(b, a)), V::s(sub(c, a)));
                let p = r.d.cross(e2);
                let det = e1.dot(p);
                let q = r.o - V::s(a);
                let f = det.rcp();
                let u = q.dot(p) * f;
                let s = q.cross(e1);
                let v = r.d.dot(s) * f;
                let t = e2.dot(s) * f;
                let z = F::s(-1e-5);
                let m = u.ge(z)
                    & v.ge(z)
                    & (u + v).le(F::s(1.00001))
                    & t.gt(h.far)
                    & t.lt(h.t)
                    & act
                    & det.abs().gt(F::s(1e-14));
                if m.any() {
                    h.t = m.sel(if any { F::s(-1.0) } else { t }, h.t);
                    h.tri = m.seli(I::s(k as i32), h.tri);
                    set(h, m);
                }
            }
        });
    }
}

#[derive(Default)]
pub struct Scene {
    nodes: Vec<Node>,
    pub prims: Vec<Prim>,
    pub mats: Vec<Mat>,
    pub plates: Vec<(usize, std::sync::Arc<Vec<f32>>)>,
    pub meshes: Vec<std::sync::Arc<Mesh>>,
    pub groups: Vec<(std::sync::Arc<Scene>, u16, f32)>,
    pub pix: f32,
    pub eye: Option<C3>,
}

#[derive(Clone, Copy)]
pub struct Surf {
    pub p: V,
    pub n: V,
    pub base: V,
    pub glow: V,
    pub rough: F,
    pub metal: F,
    pub coat: F,
}

pub type Paint<'a> = &'a (dyn Fn(u8, &Prim, V, V, M, &mut Surf) + Sync);

impl Scene {
    fn bounds(&self, p: &Prim) -> (C3, C3) {
        let (c, e) = match p.kind {
            Kind::Ball => {
                let e: C3 = core::array::from_fn(|k| dot(p.m[k], p.m[k]).sqrt());
                return (sub(p.t, e), add(p.t, e));
            }
            Kind::Mesh(k) => {
                let n = &self.meshes[k as usize].nodes[0];
                (mul(add(n.lo, n.hi), 0.5), mul(sub(n.hi, n.lo), 0.5))
            }
            Kind::Group(k) => {
                let n = &self.groups[k as usize].0.nodes[0];
                (mul(add(n.lo, n.hi), 0.5), mul(sub(n.hi, n.lo), 0.5))
            }
            _ => ([0.0; 3], [1.0; 3]),
        };
        let c = add(apply(p.m, c), p.t);
        let e: C3 = core::array::from_fn(|i| (0..3).map(|j| p.m[i][j].abs() * e[j]).sum::<f32>() + 1e-6);
        (sub(c, e), add(c, e))
    }

    pub fn ready(mut self) -> Scene {
        if self.prims.is_empty() {
            self.prims.push(Prim::new(Kind::Ball, 0, [0.0, -1e7, 0.0], EYE, [1e-3; 3]));
        }
        let boxes: Vec<_> = self.prims.iter().map(|p| self.bounds(p)).collect();
        let (nodes, order) = build(&boxes, 2);
        self.nodes = nodes;
        self.prims = order.iter().map(|i| self.prims[*i as usize]).collect();
        self
    }

    fn cast(&self, r: &Ray, h: &mut Hit, act: M, any: bool, lv: usize, eye: Option<C3>) {
        walk(&self.nodes, r, h, act, |first, n, h, act| {
            for k in first..first + n {
                let p = &self.prims[k];
                let (o, d) = (p.point(r.o), p.dir(r.d));
                let mark = |h: &mut Hit, m: M| h.id[lv] = m.seli(I::s(k as i32), h.id[lv]);
                let keep = |h: &mut Hit, m: M, t: F| {
                    h.t = m.sel(if any { F::s(-1.0) } else { t }, h.t);
                    mark(h, m);
                };
                let one = F::s(1.0);
                match p.kind {
                    Kind::Ball => {
                        let a = d.dot(d).rcp();
                        let tc = -(o.dot(d) * a);
                        let q = o + d * tc;
                        let c = one - q.dot(q);
                        let t = tc - (c * a).sqrt();
                        let m = c.gt(F::s(0.0)) & t.gt(h.far) & t.lt(h.t) & act;
                        if m.any() {
                            keep(h, m, t);
                        }
                    }
                    Kind::Cube | Kind::Plate(_) => {
                        let inv = d.map(|x| x.abs().lt(F::s(1e-12)).sel(F::s(1e-12), x).rcp());
                        let (a, b) = ((V::s([-1.0; 3]) - o) * inv, (V::s([1.0; 3]) - o) * inv);
                        let mut near = a.0.min(b.0).max(a.1.min(b.1)).max(a.2.min(b.2));
                        let far = a.0.max(b.0).min(a.1.max(b.1)).min(a.2.max(b.2)).min(h.t);
                        let mut m = near.le(far) & far.gt(h.far) & act;
                        if !m.any() {
                            continue;
                        }
                        if let Kind::Plate(q) = p.kind {
                            let (n, tex) = &self.plates[q as usize];
                            let pace = (d.0 * d.0 + d.1 * d.1).sqrt().max(F::s(1e-6)).rcp();
                            let mut t = near.max(h.far);
                            let mut live = m;
                            for _ in 0..28 {
                                let s = sample16(tex, *n, o.0 + d.0 * t, o.1 + d.1 * t);
                                live = live & s.gt(F::s(0.0015)) & t.lt(far);
                                if !live.any() {
                                    break;
                                }
                                t = live.sel(t + s.max(F::s(0.003)) * pace, t);
                            }
                            m = m & !live & t.lt(far) & t.gt(h.far);
                            near = t;
                        } else {
                            m = m & near.gt(h.far);
                        }
                        m = m & near.lt(h.t);
                        if m.any() {
                            keep(h, m, near);
                        }
                    }
                    Kind::Mesh(q) => self.meshes[q as usize].hit(&Ray::new(o, d), h, act, any, mark),
                    Kind::Group(q) => {
                        let (inner, proxy, size) = &self.groups[q as usize];
                        let eye = eye.map(|e| apply(p.inv, crate::scene::sub(e, p.t)));
                        let near = eye.map_or_else(|| least(o.dot(o).sqrt(), act), |e| dot(e, e).sqrt());
                        if lv >= 2 || near * self.pix > *size {
                            self.meshes[*proxy as usize].hit(&Ray::new(o, d), h, act, any, |h, m| {
                                mark(h, m);
                                if lv < 2 {
                                    h.id[lv + 1] = m.seli(I::s(-1), h.id[lv + 1]);
                                }
                            });
                        } else {
                            let before = h.t;
                            inner.cast(&Ray::new(o, d), h, act, any, lv + 1, eye);
                            let m = !(h.t.ge(before)) & act;
                            mark(h, m);
                        }
                    }
                }
            }
        });
    }

    pub fn trace(&self, o: V, d: V, tmax: F, act: M) -> Hit {
        let mut h = Hit { t: act.sel(tmax, F::s(-1.0)), id: [I::s(-1); 3], tri: I::s(0), far: F::s(1e-4) };
        self.cast(&Ray::new(o, d), &mut h, act, false, 0, self.eye);
        h
    }

    pub fn shadow(&self, o: V, d: V, tmax: F, act: M) -> M {
        let mut h = Hit { t: act.sel(tmax, F::s(-1.0)), id: [I::s(-1); 3], tri: I::s(0), far: F::s(1e-4) };
        self.cast(&Ray::new(o, d), &mut h, act, true, 0, self.eye);
        h.t.lt(F::s(0.0)) & act
    }

    pub fn surf(&self, o: V, d: V, h: &Hit, act: M, paint: Paint) -> Surf {
        let z = V::s([0.0; 3]);
        let mut s =
            Surf { p: o + d * h.t, n: z, base: z, glow: z, rough: F::s(1.0), metal: F::s(0.0), coat: F::s(0.0) };
        self.dress(o, d, h, act, 0, paint, &mut s);
        s
    }

    fn dress(&self, o: V, d: V, h: &Hit, act: M, lv: usize, paint: Paint, s: &mut Surf) {
        let ids = h.id[lv].arr();
        let mut left = act.0;
        while left != 0 {
            let id = ids[left.trailing_zeros() as usize];
            let m = M(unsafe { core::arch::x86_64::_mm512_cmpeq_epi32_mask(h.id[lv].0, I::s(id).0) }) & M(left);
            left &= !m.0;
            let p = &self.prims[id as usize];
            let mat = &self.mats[p.mat as usize];
            let (lo, ld) = (p.point(o), p.dir(d));
            let l = lo + ld * h.t;
            let mut base = V::s([mat.base[0] * p.tint[0], mat.base[1] * p.tint[1], mat.base[2] * p.tint[2]]);
            let one = F::s(1.0);
            let nil = F::s(0.0);
            let mut lamp = one;
            let mut lit = V::s([1.0; 3]);
            let mut feel = (F::s(mat.rough), F::s(mat.metal), F::s(mat.coat));
            let n = match p.kind {
                Kind::Ball => l,
                Kind::Cube => {
                    let e = V(l.0 * F::s(p.size[0]), l.1 * F::s(p.size[1]), l.2 * F::s(p.size[2]));
                    let b = mat.bevel.max(1e-5);
                    let f = |x: F, s: f32| {
                        let k = ((x.abs() - F::s(s - b)) * F::s(1.0 / b)).sat();
                        x.lt(nil).sel(-k, k) * F::s(s)
                    };
                    V(f(e.0, p.size[0]), f(e.1, p.size[1]), f(e.2, p.size[2]))
                }
                Kind::Plate(q) => {
                    let (n, tex) = &self.plates[q as usize];
                    let g = |x: F, y: F| sample16(tex, *n, x, y);
                    let e = F::s(1.6 / *n as f32);
                    let c = g(l.0, l.1);
                    let (gx, gy) = (g(l.0 + e, l.1) - g(l.0 - e, l.1), g(l.0, l.1 + e) - g(l.0, l.1 - e));
                    let k = (gx * gx + gy * gy).sqrt().max(F::s(1e-6)).rcp();
                    let (gx, gy) = (gx * k, gy * k);
                    let front = l.2.abs().gt(F::s(0.985));
                    let up = l.2.lt(nil).sel(-one, one);
                    let b = (one + c * F::s(1.0 / mat.bevel.max(1e-5))).sat()
                        * F::s(if mat.bevel > 0.0 { 0.9 } else { 0.0 });
                    let edge = !front | c.gt(F::s(-mat.line));
                    base = edge.selv(V::s(mat.side), base);
                    lamp = edge.sel(nil, one);
                    let (w, i) = (F::s(p.size[2]), F::s(p.size[0]));
                    V(
                        front.sel(gx * b * i, gx * i),
                        front.sel(gy * b * i, gy * i),
                        front.sel(up * w * (one - b * F::s(0.55)), nil),
                    )
                }
                Kind::Mesh(q) => self.meshes[q as usize].normal(h.tri, m),
                Kind::Group(q) => {
                    let (sub, proxy, _) = &self.groups[q as usize];
                    let deep = if lv < 2 { h.id[lv + 1].gt(I::s(-1)) & m } else { M::NONE };
                    let mut inner = *s;
                    lit = V::s(mat.side);
                    if deep.any() {
                        sub.dress(lo, ld, h, deep, lv + 1, paint, &mut inner);
                        base = deep.selv(base * inner.base, base);
                        lit = deep.selv(inner.glow, V::s(mat.side));
                        feel = (
                            deep.sel(inner.rough, feel.0),
                            deep.sel(inner.metal, feel.1),
                            deep.sel(inner.coat, feel.2),
                        );
                    }
                    let flat = m & !deep;
                    if flat.any() {
                        inner.n = flat.selv(self.meshes[*proxy as usize].normal(h.tri, flat), inner.n);
                    }
                    inner.n
                }
            };
            let n = p.normal(n);
            let n = if matches!(p.kind, Kind::Mesh(_) | Kind::Group(_)) {
                n.dot(d).gt(nil).selv(n * F::s(-1.0), n)
            } else {
                n
            };
            s.n = m.selv(n, s.n);
            s.base = m.selv(base, s.base);
            s.glow = m.selv(
                V::s([mat.glow[0] * p.tint[0], mat.glow[1] * p.tint[1], mat.glow[2] * p.tint[2]]) * lit * lamp,
                s.glow,
            );
            s.rough = m.sel(feel.0, s.rough);
            s.metal = m.sel(feel.1, s.metal);
            s.coat = m.sel(feel.2, s.coat);
            if mat.paint > 0 {
                paint(mat.paint, p, l, ld, m, s);
            }
        }
    }
}

impl Mesh {
    fn normal(&self, tri: I, m: M) -> V {
        let t = tri.arr();
        let mut n = [[0f32; 16]; 3];
        for i in 0..16 {
            if m.on(i) {
                let [a, b, c] = self.tris[t[i] as usize];
                let v = unit(cross(sub(b, a), sub(c, a)));
                for k in 0..3 {
                    n[k][i] = v[k];
                }
            }
        }
        V(F::load(&n[0]), F::load(&n[1]), F::load(&n[2]))
    }
}

pub fn track(keys: &[[f32; 2]], t: f32) -> f32 {
    let n = keys.len();
    if t <= keys[0][0] {
        return keys[0][1];
    }
    if t >= keys[n - 1][0] {
        return keys[n - 1][1];
    }
    let i = (0..n - 1).find(|i| t < keys[i + 1][0]).unwrap();
    let slope = |i: usize| {
        if i == 0 || i == n - 1 {
            return 0.0;
        }
        let a = (keys[i][1] - keys[i - 1][1]) / (keys[i][0] - keys[i - 1][0]);
        let b = (keys[i + 1][1] - keys[i][1]) / (keys[i + 1][0] - keys[i][0]);
        if a * b <= 0.0 { 0.0 } else { 2.0 * a * b / (a + b) }
    };
    let ([t0, a], [t1, b]) = (keys[i], keys[i + 1]);
    let d = t1 - t0;
    let u = (t - t0) / d;
    let (u2, u3) = (u * u, u * u * u);
    a * (2.0 * u3 - 3.0 * u2 + 1.0)
        + slope(i) * d * (u3 - 2.0 * u2 + u)
        + b * (3.0 * u2 - 2.0 * u3)
        + slope(i + 1) * d * (u3 - u2)
}
