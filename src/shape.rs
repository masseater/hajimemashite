use crate::wide::par;
use std::sync::Arc;

fn edt(f: &mut [f32], stride: usize, n: usize, v: &mut [usize], z: &mut [f32], d: &mut [f32]) {
    let at = |f: &[f32], q: usize| f[q * stride];
    let mut k = 0usize;
    v[0] = 0;
    z[0] = f32::MIN;
    z[1] = f32::MAX;
    for q in 1..n {
        loop {
            let p = v[k];
            let s = ((at(f, q) + (q * q) as f32) - (at(f, p) + (p * p) as f32)) / (2.0 * (q - p) as f32);
            if s <= z[k] && k > 0 {
                k -= 1;
                continue;
            }
            k += 1;
            v[k] = q;
            z[k] = s;
            z[k + 1] = f32::MAX;
            break;
        }
    }
    k = 0;
    for q in 0..n {
        while z[k + 1] < q as f32 {
            k += 1;
        }
        let p = v[k];
        d[q] = (q as f32 - p as f32).powi(2) + at(f, p);
    }
    for q in 0..n {
        f[q * stride] = d[q];
    }
}

fn spread(mask: &[bool], n: usize, want: bool) -> Vec<f32> {
    let mut f: Vec<f32> = mask.iter().map(|m| if *m == want { 0.0 } else { 1e8 }).collect();
    let (mut v, mut z, mut d) = (vec![0usize; n + 1], vec![0f32; n + 2], vec![0f32; n]);
    for x in 0..n {
        edt(&mut f[x..], n, n, &mut v, &mut z, &mut d);
    }
    for y in 0..n {
        edt(&mut f[y * n..], 1, n, &mut v, &mut z, &mut d);
    }
    f
}

pub type Plate = (usize, Arc<Vec<f32>>);

pub fn cut(n: usize, inside: impl Fn(f32, f32) -> bool + Sync) -> Plate {
    let m = n * 2;
    let g = |i: usize| (i as f32 + 0.5) / m as f32 * 2.0 - 1.0;
    let mask: Vec<bool> = (0..m * m).map(|k| inside(g(k % m), g(k / m))).collect();
    let (a, b) = (spread(&mask, m, true), spread(&mask, m, false));
    let s = 2.0 / m as f32;
    let fine: Vec<f32> =
        a.iter().zip(&b).map(|(a, b)| if *a > 0.0 { (a.sqrt() - 0.5) * s } else { -(b.sqrt() - 0.5) * s }).collect();
    let out = (0..n * n)
        .map(|k| {
            let (x, y) = (k % n * 2, k / n * 2);
            (fine[y * m + x] + fine[y * m + x + 1] + fine[y * m + m + x] + fine[y * m + m + x + 1]) * 0.25
        })
        .collect();
    (n, Arc::new(out))
}

pub fn cuts(list: Vec<(usize, Box<dyn Fn(f32, f32) -> bool + Sync + Send>)>) -> Vec<Plate> {
    par(list, |_, (n, f)| cut(n, f))
}
