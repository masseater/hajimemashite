use crate::post::srgb;
use crate::scene::*;
use crate::shoot::*;
use crate::wide::*;

pub const LAND: f32 = 2.0;
pub const LEVELS: usize = 17;

pub fn beat(k: usize) -> f32 {
    LAND + if k <= 8 { 0.5 * k as f32 } else { 4.0 + 0.25 * (k as f32 - 8.0) }
}
fn grid(k: usize) -> (usize, usize) {
    (1 << k.div_ceil(2), 1 << (k / 2))
}

fn radius(k: usize) -> f32 {
    let (nx, nz) = grid(k);
    (0.485 * (16.0 / nx as f32).min(9.0 / nz as f32)).min(1.5 * 0.87f32.powi(k as i32))
}

fn mips(img: &[C3], w: usize, h: usize) -> Vec<Vec<C3>> {
    (0..=LEVELS)
        .map(|k| {
            let (nx, nz) = grid(k);
            let mut v = vec![[0f32; 3]; nx * nz];
            let mut n = vec![0f32; nx * nz];
            for y in 0..h {
                for x in 0..w {
                    let q = y * nz / h * nx + x * nx / w;
                    v[q] = add(v[q], img[y * w + x]);
                    n[q] += 1.0;
                }
            }
            v.iter().zip(&n).map(|(c, n)| mul(*c, 1.0 / n.max(1.0))).collect()
        })
        .collect()
}

const RED: u32 = 0xE60F12;

pub fn stage(t: f32) -> Scene {
    let mut s = Scene::default();
    let lit = sm(5.0, 8.0, t);
    s.mats.push(Mat {
        base: [0.93 - 0.4 * lit; 3],
        glow: [0.42 * lit; 3],
        rough: 0.08,
        coat: 1.0 - 0.8 * lit,
        ..Mat::default()
    });
    s.mats.push(Mat { base: srgb(RED), rough: 0.22, coat: 0.55, paint: 1, ..Mat::default() });
    s.prims.push(Prim::new(Kind::Cube, 1, [0.0, -0.05, 0.0], EYE, [400.0, 0.05, 400.0]));
    s
}

pub fn first(t: f32) -> Prim {
    let u = ((t - 1.36) / (LAND - 1.36)).clamp(0.0, 1.0);
    let r = radius(0);
    let born = (1.0 - (-(t - 0.5).max(0.0) * 16.0).exp() * ((t - 0.5) * 24.0).cos()).max(1e-3)
        * if t < 0.5 { 1e-3 } else { 1.0 };
    Prim::new(Kind::Ball, 0, [0.0, 6.2 + (r - 6.2) * u * u, 0.0], EYE, [r * born; 3])
}

fn scene(t: f32, mip: &[Vec<C3>]) -> Scene {
    let mut s = stage(t);
    let k = (0..LEVELS).rev().find(|k| t >= beat(*k)).map_or(0, |k| k + 1);
    if k == 0 {
        s.prims.push(first(t));
        return s.ready();
    }
    let (t0, t1) = (beat(k - 1), if k == LEVELS { beat(k - 1) + 0.25 } else { beat(k) });
    let u = ((t - t0) / (t1 - t0)).clamp(0.0, 1.0);
    let (nx, nz) = grid(k);
    let (px, pz) = grid(k - 1);
    let (ra, rb) = (radius(k - 1), radius(k));
    let r = ra + (rb - ra) * sm(0.0, 0.35, u);
    let near = (u.min(1.0 - u) * (t1 - t0) / 0.055).min(1.0);
    let flat = if k == LEVELS && u >= 1.0 { 1.0 } else { 0.70 + 0.30 * near };
    let wide = 1.0 / flat.sqrt();
    let peak = 3.6 * 0.86f32.powi(k as i32 - 1);
    let hue = sm(1.0, 6.0, k as f32 + u);
    for j in 0..nz {
        for i in 0..nx {
            let (x, z) = ((i as f32 + 0.5) / nx as f32 * 16.0 - 8.0, (j as f32 + 0.5) / nz as f32 * 9.0 - 4.5);
            let (pi, pj) = (i * px / nx, j * pz / nz);
            let (x0, z0) = ((pi as f32 + 0.5) / px as f32 * 16.0 - 8.0, (pj as f32 + 0.5) / pz as f32 * 9.0 - 4.5);
            let id = (j * nx + i) as u32;
            let hop = peak * (0.62 + 0.76 * hash(id * 7 + k as u32 * 977));
            let c = mix(mip[k - 1][pj * px + pi], mip[k][id as usize], u);
            let c = mix([1.0; 3], mul(c, 1.10), hue);
            let y = r * flat + hop * 4.0 * u * (1.0 - u);
            s.prims.push(
                Prim::new(
                    Kind::Ball,
                    0,
                    [x0 + (x - x0) * u, y, z0 + (z - z0) * u],
                    EYE,
                    [r * wide, r * flat, r * wide],
                )
                .tint(c),
            );
        }
    }
    s.ready()
}

pub fn pose(t: f32) -> (C3, C3) {
    let up = sm(3.6, 7.2, t);
    let el = (2.0 + 7.0 * sm(1.2, 2.6, t) + 81.0 * up).to_radians();
    let far = 16.795 + 5.0 * sm(1.4, 3.0, t) * (1.0 - sm(4.4, 7.2, t));
    let look = [0.0, (6.2 - 3.9 * sm(1.36, 2.6, t)) * (1.0 - sm(3.4, 6.0, t)), 0.0];
    let swing = 0.62 * sm(1.2, 3.0, t) * (1.0 - sm(3.2, 7.2, t));
    (add(look, mul([el.cos() * swing.sin(), el.sin(), el.cos() * swing.cos()], far)), look)
}

pub fn camera(t: f32) -> Cam {
    let (pos, look) = pose(t);
    let mut c = Cam::look(pos, look, 0.0, 30.0);
    if t >= 7.2 {
        (c.x, c.y, c.z) = ([1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, -1.0, 0.0]);
    }
    c
}

pub const KEYS: [Key; 1] = [Key { at: [-7.0, 13.0, 6.0], size: 3.2, glow: [14.0; 3] }];

fn wall(t: f32) -> (C3, f32) {
    let dark = sm(5.0, 7.5, t);
    (mix(mul(srgb(RED), 0.80), [0.01, 0.012, 0.02], dark), dark)
}

pub fn sky(t: f32) -> impl Fn(V, F) -> V + Sync {
    let (wall, _) = wall(t);
    let roof = add(mul(wall, 0.7), [0.36; 3]);
    move |d: V, _: F| V::s(wall).mix(V::s(roof), d.1.sstep(0.0, 0.9))
}

pub fn paint(t: f32) -> impl Fn(u8, &Prim, V, V, M, &mut Surf) + Sync {
    let (wall, dark) = wall(t);
    let matte = 1.0 - sm(3.6, 6.0, t);
    move |_: u8, _: &Prim, l: V, _: V, m: M, s: &mut Surf| {
        let r = (l.0 * l.0 + l.2 * l.2).sqrt() * F::s(400.0);
        let k = r.sstep(9.0, 34.0);
        let one = F::s(1.0);
        let base = s.base.mix(V::s([0.01, 0.012, 0.02]), F::s(dark)) * ((one - k) * F::s(0.86));
        s.base = m.selv(base, s.base);
        s.glow = m.selv(V::s(wall) * k, s.glow);
        s.coat = m.sel(s.coat * (one - k) * F::s(matte), s.coat);
    }
}

pub fn shoot(t: f32, f: &mut Frame, spp: usize, img: &(Vec<C3>, usize, usize)) {
    let mip = mips(&img.0, img.1, img.2);
    let (sky, paint, keys) = (sky(t), paint(t), KEYS);
    for s in 0..spp {
        let at = t + ((s as f32 + 0.5) / spp as f32 - 0.5) * 0.5 / 30.0;
        let (sc, cam) = (scene(at, &mip), camera(at));
        let st = Studio { scene: &sc, keys: &keys, sky: &sky, paint: &paint, deep: 3, gloss: 1.0 };
        f.pass(s, 1.0 / spp as f32, (t * 997.0) as u32, |x, y, r| {
            let (o, d) = cam.ray(x, y, F::s(0.0), F::s(0.0));
            st.light(o, d, r)
        });
    }
}
