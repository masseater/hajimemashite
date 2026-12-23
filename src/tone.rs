use crate::synth::*;
use std::f32::consts::{PI, TAU};

pub fn len(s: f32) -> usize {
    (s.max(0.0) * SR) as usize
}

fn blep(p: f32, d: f32) -> f32 {
    if p < d {
        let x = p / d;
        x + x - x * x - 1.0
    } else if p > 1.0 - d {
        let x = (p - 1.0) / d;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

pub struct Osc(pub f32);

impl Osc {
    fn go(&mut self, f: f32) -> f32 {
        let d = (f / SR).min(0.4);
        self.0 += d;
        if self.0 >= 1.0 {
            self.0 -= 1.0;
        }
        d
    }

    pub fn saw(&mut self, f: f32) -> f32 {
        let d = self.go(f);
        2.0 * self.0 - 1.0 - blep(self.0, d)
    }

    pub fn pulse(&mut self, f: f32, w: f32) -> f32 {
        let d = self.go(f);
        let q = (self.0 + 1.0 - w).fract();
        (if self.0 < w { 1.0 } else { -1.0 }) + blep(self.0, d) - blep(q, d) - (2.0 * w - 1.0)
    }

    pub fn sine(&mut self, f: f32) -> f32 {
        self.go(f);
        (self.0 * TAU).sin()
    }
}

#[derive(Clone, Copy)]
pub struct Patch {
    pub saws: usize,
    pub wide: f32,
    pub pulse: f32,
    pub sub: f32,
    pub base: f32,
    pub env: f32,
    pub fall: f32,
    pub q: f32,
    pub amp: [f32; 4],
    pub drive: f32,
    pub vib: f32,
}

pub fn synth(p: &Patch, m: f32, from: f32, dur: f32, vel: f32, open: f32, seed: u64) -> Clip {
    let mut r = Rng::new(seed);
    let k = p.saws;
    let mut set: Vec<(Osc, f32, f32, f32)> = (0..k)
        .map(|i| {
            let u = if k > 1 { i as f32 * 2.0 / (k - 1) as f32 - 1.0 } else { 0.0 };
            let pan = if i % 2 == 0 { u } else { -u } * 0.8;
            let a = (pan + 1.0) * PI / 4.0;
            (Osc(r.unit()), (u * p.wide / 1200.0).exp2(), a.cos(), a.sin())
        })
        .collect();
    let (mut sq, mut low) = (Osc(r.unit()), Osc(0.0));
    let mut f = [[Svf::default(); 2]; 2];
    let [a, d, s, rel] = p.amp;
    let total = len(dur + rel);
    let mut c = Clip { l: Vec::with_capacity(total), r: Vec::with_capacity(total) };
    let g = 0.42 / (k.max(1) as f32).sqrt();
    let (mut f0, mut cut) = (0.0, 0.0);
    for i in 0..total {
        let t = i as f32 / SR;
        if i % 16 == 0 {
            let slide = (from - m) * (-t / 0.035).exp();
            let vib = p.vib * ease((t - 0.18) / 0.35) * (TAU * 5.6 * t).sin();
            f0 = hz(m + slide + vib);
            cut = ((p.base + p.env * vel * (-t / p.fall).exp()) * open + f0 * 0.5).clamp(40.0, 16000.0);
        }
        let mut e = if t < a { t / a } else { s + (1.0 - s) * (-(t - a) / d).exp() };
        if t > dur {
            e *= (1.0 - (t - dur) / rel).max(0.0).powi(2);
        }
        let mid = if p.pulse > 0.0 { sq.pulse(f0, 0.5) * p.pulse * 0.3 } else { 0.0 }
            + if p.sub > 0.0 { low.sine(f0 * 0.5) * p.sub * 0.45 } else { 0.0 };
        let mut x = [mid; 2];
        for (o, ratio, l, rr) in &mut set {
            let v = o.saw(f0 * *ratio) * g;
            x[0] += v * *l;
            x[1] += v * *rr;
        }
        for (x, f) in x.iter_mut().zip(&mut f) {
            let y = f[0].run(*x, cut, p.q)[0];
            let y = f[1].run(y, cut, 0.6)[0] * e;
            *x = (y * p.drive).tanh() / p.drive * vel;
        }
        c.l.push(x[0]);
        c.r.push(x[1]);
    }
    c
}

pub fn glide(dur: f32, tones: &[f32], pitch: impl Fn(f32) -> f32, amp: impl Fn(f32) -> f32) -> Vec<f32> {
    let (mut ph, mut f, mut to, mut a) = (0f32, 0f32, 0f32, 0f32);
    (0..len(dur))
        .map(|i| {
            if i % 16 == 0 {
                let t = i as f32 / SR;
                f = hz(pitch(t));
                to = amp(t);
            }
            a += (to - a) * 0.006;
            ph = (ph + f / SR).fract();
            a * tones
                .iter()
                .enumerate()
                .map(|(k, g)| if (k + 1) as f32 * f < 18000.0 { g * (TAU * ph * (k + 1) as f32).sin() } else { 0.0 })
                .sum::<f32>()
        })
        .collect()
}

pub fn noise(dur: f32, seed: u64, f: impl Fn(f32) -> [f32; 3]) -> Vec<f32> {
    let mut r = Rng::new(seed);
    let mut s = [Svf::default(); 2];
    let (mut set, mut a) = ([0f32; 3], 0f32);
    (0..len(dur))
        .map(|i| {
            if i % 16 == 0 {
                set = f(i as f32 / SR);
            }
            a += (set[0] - a) * 0.02;
            let x = s[0].run(r.bell(), set[1], set[2])[1];
            s[1].run(x, set[1] * 1.1, set[2])[1] * a
        })
        .collect()
}

pub fn kick(vel: f32, tone: f32, life: f32, seed: u64) -> Vec<f32> {
    let mut ph = 0f32;
    let mut x: Vec<f32> = (0..len(life * 5.0))
        .map(|i| {
            let t = i as f32 / SR;
            ph += (tone + tone * 2.6 * (-t / 0.030).exp() + 700.0 * (-t / 0.0035).exp()) / SR;
            ((ph * TAU).sin() * (-t / life).exp() * ease(t / 0.0007) * 1.8).tanh() * 0.62 * vel
        })
        .collect();
    blend(&mut x, &burst(0.02, 3200.0, 0.8, 0.0025, seed), 0.35 * vel);
    x
}

pub fn snare(vel: f32, gate: f32, seed: u64) -> Clip {
    let mut c = Clip::default();
    let set = [
        Part { f: 186.0, a: 0.42, d: 0.075 },
        Part { f: 331.0, a: 0.24, d: 0.050 },
        Part { f: 512.0, a: 0.08, d: 0.03 },
    ];
    c.seat(&ring(&set, 0.4, 0.0008, seed, |t| 1.0 + 0.35 * (-t / 0.012).exp()), 0.0, vel, 0.0);
    for side in [-1.0f32, 1.0] {
        let s = seed ^ (side as i64 as u64).wrapping_mul(97);
        let mut x = burst(0.5, 2300.0, 0.45, 0.085, s);
        blend(&mut x, &burst(0.4, 6800.0, 0.6, 0.060, s ^ 1), 0.9);
        if gate > 0.0 {
            let y = noise(0.30, s ^ 7, |t| {
                [ease((t - 0.004) / 0.02) * (1.0 - 0.35 * t / 0.2) * (1.0 - ease((t - 0.185) / 0.03)), 1700.0, 0.5]
            });
            blend(&mut x, &y, gate * 1.3);
        }
        c.seat(&x, side * 0.55, vel * 0.34, 0.0);
    }
    c
}

pub fn hat(vel: f32, life: f32, seed: u64) -> Vec<f32> {
    let mut o: Vec<Osc> = (0..6).map(|i| Osc(0.137 * i as f32)).collect();
    let fs = [2.0f32, 3.0, 4.16, 5.43, 6.79, 8.21];
    let mut r = Rng::new(seed);
    let mut s = [Svf::default(); 2];
    (0..len(life * 6.0 + 0.01))
        .map(|i| {
            let t = i as f32 / SR;
            let x: f32 =
                o.iter_mut().zip(fs).map(|(o, f)| o.pulse(f * 543.0, 0.5)).sum::<f32>() * 0.10 + r.both() * 0.35;
            let y = s[0].run(x, 7600.0, 0.8)[2];
            s[1].run(y, 6200.0, 0.7)[2] * (-t / life).exp() * ease(t / 0.0006) * vel * 0.5
        })
        .collect()
}

pub fn clap(vel: f32, seed: u64) -> Clip {
    let mut c = Clip::default();
    for (k, d) in [0.0f32, 0.010, 0.021, 0.031].into_iter().enumerate() {
        let life = if k == 3 { 0.075 } else { 0.006 };
        for side in [-1.0f32, 1.0] {
            let x = burst(0.35, 1250.0 + 90.0 * k as f32, 1.1, life, seed ^ (k as u64 * 31 + (side + 2.0) as u64));
            c.seat(&x, side * 0.6, vel * 0.9, d);
            let x = burst(0.25, 3100.0, 0.8, life * 0.7, seed ^ (k as u64 * 57 + (side + 9.0) as u64));
            c.seat(&x, side * 0.6, vel * 0.35, d);
        }
    }
    c
}

pub fn snap(vel: f32, seed: u64) -> Vec<f32> {
    let mut x = burst(0.12, 2350.0, 6.0, 0.012, seed);
    blend(&mut x, &burst(0.1, 1400.0, 3.0, 0.009, seed ^ 3), 0.6);
    blend(&mut x, &burst(0.05, 5200.0, 1.0, 0.003, seed ^ 5), 0.5);
    x.iter_mut().for_each(|v| *v *= vel * 1.6);
    x
}

pub fn wood(midi: f32, vel: f32, seed: u64) -> Vec<f32> {
    let f0 = hz(midi);
    let life = 0.42 * (f0 / 262.0).powf(-0.55);
    let set = [
        Part { f: f0, a: 0.36 * vel, d: life },
        Part { f: f0 * 1.0009, a: 0.10 * vel, d: life * 1.4 },
        Part { f: f0 * 3.93, a: 0.13 * vel * vel, d: life * 0.22 },
        Part { f: f0 * 9.42, a: 0.05 * vel * vel, d: life * 0.08 },
    ];
    let mut x = ring(&set, life * 6.0, 0.0012, seed, |_| 1.0);
    blend(&mut x, &burst(0.04, (f0 * 1.7).min(2600.0), 1.2, 0.005, seed ^ 5), 0.22 * vel);
    x
}

pub fn comb(midi: f32, vel: f32, seed: u64) -> Vec<f32> {
    let f0 = hz(midi);
    let life = 1.35 * (f0 / 1000.0).powf(-0.45);
    let set = [
        Part { f: f0, a: 0.26 * vel, d: life },
        Part { f: f0 * 1.0011, a: 0.09 * vel, d: life * 1.3 },
        Part { f: f0 * 2.004, a: 0.035 * vel, d: life * 0.45 },
        Part { f: f0 * 3.01, a: 0.018 * vel, d: life * 0.25 },
        Part { f: f0 * 6.27, a: 0.040 * vel, d: life * 0.06 },
        Part { f: f0 * 17.5, a: 0.012 * vel, d: 0.012 },
    ];
    let mut x = ring(&set, life * 5.0, 0.0010, seed, |_| 1.0);
    blend(&mut x, &burst(0.05, 430.0, 3.0, 0.012, seed ^ 5), 0.10 * vel);
    blend(&mut x, &burst(0.01, 5200.0, 1.2, 0.0018, seed ^ 8), 0.05 * vel);
    x
}

pub fn keys(midi: f32, vel: f32, dur: f32) -> Vec<f32> {
    let f0 = hz(midi);
    let life = 1.7 * (f0 / 262.0).powf(-0.4);
    let mut x: Vec<f32> = (0..len(dur + 0.25))
        .map(|i| {
            let t = i as f32 / SR;
            let a = TAU * (f0 * t).fract();
            let tine = 0.75
                * vel
                * (-t / 0.035).exp()
                * (TAU * (f0 * 14.0 * t).fract()).sin()
                * if f0 * 14.0 < 16000.0 { 1.0 } else { 0.0 };
            let bark = (0.35 + 1.1 * vel) * (-t / 0.55).exp() * a.sin();
            ((a + bark).sin() * 0.8 + (a + tine).sin() * 0.35) * (-t / life).exp() * ease(t / 0.002) * vel * 0.26
        })
        .collect();
    damp(&mut x, dur, 0.22);
    x
}

pub fn organ(midi: f32, dur: f32, vel: f32, attack: f32, seed: u64) -> Clip {
    let mut r = Rng::new(seed);
    let f0 = hz(midi);
    let mut c = Clip::default();
    for (rank, (k, g)) in
        [(0.5f32, 0.55f32), (1.0, 0.75), (1.0, 0.45), (2.0, 0.50), (3.0, 0.20), (4.0, 0.26), (6.0, 0.10), (8.0, 0.12)]
            .into_iter()
            .enumerate()
    {
        let off = ((3.2 * r.both()) / 1200.0).exp2();
        let set: Vec<Part> = (1..=9)
            .map(|h| {
                let h = h as f32;
                Part {
                    f: f0 * k * off * h,
                    a: g * h.powf(-1.75) * (1.0 + 0.3 * r.both()) * vel * 0.16 / (1.0 + (f0 * k * h / 5200.0).powi(2)),
                    d: 90.0,
                }
            })
            .collect();
        let mut x = ring(&set, dur + 0.45, attack * (0.7 + 0.6 * r.unit()), r.next(), |_| 1.0);
        damp(&mut x, dur, 0.40);
        c.seat(&x, if rank % 2 == 0 { -0.45 } else { 0.45 }, 1.0, 0.004 * rank as f32);
    }
    c
}

pub fn strike(midi: f32, vel: f32, seed: u64) -> Vec<f32> {
    let f0 = hz(midi);
    let set: Vec<Part> = [
        (0.5f32, 0.50f32, 7.0f32),
        (1.0, 0.62, 5.0),
        (1.19, 0.44, 3.6),
        (1.5, 0.22, 2.4),
        (2.0, 0.50, 2.2),
        (2.51, 0.18, 1.3),
        (2.66, 0.20, 1.1),
        (3.01, 0.22, 0.9),
        (4.17, 0.16, 0.55),
        (5.43, 0.10, 0.35),
        (6.79, 0.07, 0.22),
        (8.21, 0.05, 0.14),
    ]
    .iter()
    .flat_map(|(k, a, d)| {
        [Part { f: f0 * k, a: a * 0.16 * vel, d: *d }, Part { f: f0 * k * 1.0016, a: a * 0.07 * vel, d: d * 1.1 }]
    })
    .collect();
    let mut x = ring(&set, 9.0, 0.0015, seed, |_| 1.0);
    blend(&mut x, &burst(0.06, 1900.0, 0.8, 0.008, seed ^ 3), 0.25 * vel);
    x
}

pub fn plop(midi: f32, vel: f32, big: f32, seed: u64) -> Vec<f32> {
    let f0 = hz(midi);
    let life = 0.10 + 0.16 * big;
    let mut ph = 0f32;
    let mut x: Vec<f32> = (0..len(life * 6.0))
        .map(|i| {
            let t = i as f32 / SR;
            let up = 1.0 - (0.42 + 0.20 * big) * (-t / (0.012 + 0.014 * big)).exp();
            ph = (ph + f0 * up / SR).fract();
            ((ph * TAU).sin() + 0.10 * (ph * TAU * 2.0).sin()) * (-t / life).exp() * ease(t / 0.0025) * vel * 0.42
        })
        .collect();
    blend(&mut x, &burst(0.02, 2600.0, 1.0, 0.0022, seed), 0.10 * vel);
    if big > 0.5 {
        let low =
            glide(0.4, &[1.0], |t| midi - 24.0 + 9.0 * (t / 0.10).min(1.0), |t| (-t / 0.07).exp() * ease(t / 0.004));
        blend(&mut x, &low, 0.5 * vel);
    }
    x
}

pub fn bubble(f: f32, life: f32, vel: f32) -> Vec<f32> {
    let mut ph = 0f32;
    (0..len(life * 5.0))
        .map(|i| {
            let t = i as f32 / SR;
            ph = (ph + f * (1.0 + 0.35 * t / life) / SR).fract();
            (ph * TAU).sin() * (-t / life).exp() * ease(t / 0.0015) * vel
        })
        .collect()
}

pub fn fizz(count: usize, over: f32, low: f32, high: f32, vel: f32, seed: u64) -> Clip {
    let mut r = Rng::new(seed);
    let mut c = Clip::default();
    for _ in 0..count {
        let u = r.unit().powf(1.7);
        let f = low * (high / low).powf(r.unit());
        let x = bubble(f, 0.010 + 9.0 / f * (0.6 + r.unit()), vel * (0.25 + 0.75 * r.unit().powi(2)) * (1.0 - 0.6 * u));
        c.seat(&x, 0.9 * r.both(), 1.0, u * over);
    }
    c
}

pub fn splash(size: f32, seed: u64) -> Clip {
    let mut c = Clip::default();
    for side in [-1.0f32, 1.0] {
        let s = seed ^ if side > 0.0 { 5 } else { 11 };
        let k = size.sqrt();
        let x = noise(0.5 + 1.3 * k, s, |t| {
            [
                ease(t / 0.006) * ((-t / (0.10 * k)).exp() + 0.35 * (-t / (0.42 * k)).exp()),
                420.0 + 900.0 * (-t / 0.09).exp(),
                0.55,
            ]
        });
        c.seat(&x, side * 0.6, 0.9 * k, 0.0);
        let x = noise(0.6 + 1.4 * k, s ^ 77, |t| {
            [ease((t - 0.012) / 0.05) * (-t / (0.34 * k)).exp(), 2600.0 + 2300.0 * (-t / 0.2).exp(), 0.6]
        });
        c.seat(&x, side * 0.8, 0.55 * k, 0.0);
    }
    let low = glide(0.5, &[1.0], |t| 30.0 + 22.0 * (-t / 0.05).exp(), |t| ease(t / 0.004) * (-t / 0.11).exp());
    c.seat(&low, 0.0, 0.7 * size.min(1.4), 0.0);
    let f = fizz((40.0 * size) as usize + 10, 0.35 + 0.5 * size, 380.0, 2600.0, 0.10, seed ^ 3);
    c.seat(&f.l, -0.7, 1.0, 0.03);
    c.seat(&f.r, 0.7, 1.0, 0.03);
    c
}

pub fn boom(size: f32, seed: u64) -> Clip {
    let mut c = Clip::default();
    let k = size;
    let x = glide(
        1.6 + k,
        &[1.0, 0.25],
        |t| 32.0 + 12.0 * (-t / 0.10).exp() - 3.5 * k,
        |t| ease(t / 0.003) * (-t / (0.22 + 0.22 * k)).exp(),
    );
    c.seat(&x, 0.0, 0.55 * k, 0.0);
    for side in [-1.0f32, 1.0] {
        let s = seed ^ if side > 0.0 { 21 } else { 43 };
        let x = noise(2.0 + k, s, |t| {
            [
                ease(t / 0.0015) * (0.9 * (-t / (0.13 + 0.10 * k)).exp() + 0.18 * (-t / (0.6 + 0.4 * k)).exp()),
                105.0 + 260.0 * (-t / 0.030).exp(),
                0.55,
            ]
        });
        c.seat(&x, side * 0.45, 2.1 * k, 0.0);
        let x = noise(0.9, s ^ 5, |t| {
            [ease(t / 0.0008) * (-t / (0.030 + 0.02 * k)).exp(), 900.0 + 1800.0 * (-t / 0.012).exp(), 0.5]
        });
        c.seat(&x, side * 0.6, 0.85 * k.sqrt(), 0.0);
    }
    c
}

pub fn sizzle(over: f32, count: usize, low: f32, high: f32, delay: f32, seed: u64) -> Clip {
    let mut r = Rng::new(seed);
    let mut c = Clip::default();
    for _ in 0..count {
        let u = r.unit().powf(1.3);
        let mut x =
            burst(0.02, low * (high / low).powf(r.unit()), 1.2 + 2.5 * r.unit(), 0.0010 + 0.004 * r.unit(), r.next());
        let g = (0.15 + 0.85 * r.unit().powi(2)) * (1.0 - 0.8 * u);
        x.iter_mut().for_each(|v| *v *= g);
        c.seat(&x, 0.85 * r.both(), 1.0, delay + u * over);
    }
    c
}

pub fn clank(f: f32, life: f32, vel: f32, seed: u64) -> Vec<f32> {
    let mut r = Rng::new(seed);
    let set: Vec<Part> = [1.0f32, 1.51, 2.32, 2.76, 3.49, 4.41, 5.40, 6.67, 8.93, 11.3]
        .iter()
        .enumerate()
        .map(|(i, k)| Part {
            f: f * k * (1.0 + 0.03 * r.both()),
            a: 0.20 * vel * (0.5 + r.unit()) * (i as f32 + 1.0).powf(-0.5),
            d: life * (0.4 + 0.9 * r.unit()) / (1.0 + 0.35 * i as f32),
        })
        .collect();
    let mut x = ring(&set, life * 5.0, 0.0008, seed, |_| 1.0);
    blend(&mut x, &burst(0.03, 3800.0, 0.7, 0.003, seed ^ 9), 0.5 * vel);
    x
}

pub fn tick(low: f32, vel: f32, seed: u64) -> Vec<f32> {
    let set = [
        (1880.0f32, 0.17f32, 0.010f32),
        (3150.0, 0.13, 0.007),
        (4680.0, 0.09, 0.005),
        (7300.0, 0.05, 0.003),
        (690.0, 0.13, 0.018),
        (305.0, 0.12, 0.024),
    ]
    .map(|(f, a, d)| Part { f: f * low, a: a * vel, d });
    let mut x = ring(&set, 0.16, 0.0004, seed, |_| 1.0);
    blend(&mut x, &burst(0.01, 5200.0, 0.8, 0.0012, seed), 0.22 * vel);
    x
}

pub fn bead(f: f32, vel: f32, seed: u64) -> Vec<f32> {
    let set = [(1.0f32, 1.0f32, 0.022f32), (2.63, 0.55, 0.010), (4.9, 0.30, 0.005)].map(|(k, a, d)| Part {
        f: f * k,
        a: a * 0.22 * vel,
        d,
    });
    ring(&set, 0.12, 0.0004, seed, |_| 1.0)
}

pub fn beep(
    dur: f32,
    vol: f32,
    note: impl Fn(usize) -> f32,
    duty: impl Fn(usize) -> f32,
    env: impl Fn(usize) -> f32,
) -> Vec<f32> {
    let mut o = Osc(0.0);
    let total = len(dur);
    (0..total)
        .map(|i| {
            let k = i / 800;
            let v = (env(k).clamp(0.0, 1.0) * 15.0).round() / 15.0;
            o.pulse(hz(note(k)), duty(k)) * v * vol * 0.22 * ease((total - i) as f32 / 60.0)
        })
        .collect()
}

pub fn stair(dur: f32, vol: f32, note: impl Fn(usize) -> f32) -> Vec<f32> {
    let mut p = 0f32;
    let total = len(dur);
    (0..total)
        .map(|i| {
            p = (p + hz(note(i / 800)) / SR).fract();
            let s = (p * 32.0) as i32;
            let v = if s < 16 { s } else { 31 - s } as f32 / 7.5 - 1.0;
            v * 0.34 * vol * ease((total - i) as f32 / 90.0)
        })
        .collect()
}

pub fn static_(dur: f32, vol: f32, short: bool, rate: impl Fn(usize) -> f32, env: impl Fn(usize) -> f32) -> Vec<f32> {
    let (mut reg, mut acc) = (1u32, 0f32);
    let mut held = 0f32;
    (0..len(dur))
        .map(|i| {
            acc += rate(i / 800) / SR;
            let mut sum = 0.0;
            let mut n = 0.0;
            while acc >= 1.0 {
                let bit = (reg ^ (reg >> if short { 6 } else { 1 })) & 1;
                reg = (reg >> 1) | (bit << 14);
                acc -= 1.0;
                held = if reg & 1 == 0 { 1.0 } else { -1.0 };
                sum += held;
                n += 1.0;
            }
            let x = if n > 0.0 { sum / n } else { held };
            x * (env(i / 800).clamp(0.0, 1.0) * 15.0).round() / 15.0 * vol * 0.20
        })
        .collect()
}

pub fn reversed(mut c: Clip, keep: f32) -> Clip {
    let k = len(keep).min(c.l.len());
    c.l.truncate(k);
    c.r.truncate(k);
    c.l.reverse();
    c.r.reverse();
    for i in 0..k.min(960) {
        let g = ease(i as f32 / 960.0);
        c.l[i] *= g;
        c.r[i] *= g;
    }
    c
}

const A: [f32; 4] = [880.0, 1380.0, 2850.0, 3900.0];
const I: [f32; 4] = [330.0, 2720.0, 3350.0, 4200.0];
const E: [f32; 4] = [540.0, 2260.0, 2950.0, 4000.0];
const MM: [f32; 4] = [270.0, 1050.0, 2250.0, 3500.0];

type Shape = (f32, [f32; 4], [f32; 4], f32);

const WORDS: &[Shape] = &[
    (0.02, A, [0.0, 0.0, 0.0, 0.0], 4000.0),
    (0.08, A, [0.0, 0.45, 0.0, 0.0], 4000.0),
    (0.17, A, [0.10, 0.60, 0.0, 0.0], 4000.0),
    (0.22, A, [0.95, 0.16, 0.0, 0.0], 4000.0),
    (0.30, A, [1.0, 0.03, 0.0, 0.0], 4000.0),
    (0.575, A, [1.0, 0.03, 0.0, 0.0], 4000.0),
    (0.615, [420.0, 1950.0, 2850.0, 3900.0], [0.16, 0.0, 0.0, 0.0], 3900.0),
    (0.645, [300.0, 2300.0, 3050.0, 4000.0], [0.12, 0.0, 0.08, 0.0], 3900.0),
    (0.657, [300.0, 2350.0, 3100.0, 4000.0], [0.25, 0.0, 0.62, 0.0], 3900.0),
    (0.695, [320.0, 2550.0, 3250.0, 4100.0], [0.50, 0.05, 0.36, 0.0], 3900.0),
    (0.73, I, [1.0, 0.03, 0.02, 0.0], 3900.0),
    (1.085, I, [1.0, 0.03, 0.0, 0.0], 3900.0),
    (1.115, MM, [0.42, 0.0, 0.0, 1.0], 3900.0),
    (1.185, MM, [0.42, 0.0, 0.0, 1.0], 3900.0),
    (1.205, [430.0, 1750.0, 2550.0, 3700.0], [0.85, 0.0, 0.0, 0.2], 3900.0),
    (1.255, E, [1.0, 0.03, 0.0, 0.0], 3900.0),
    (1.585, E, [1.0, 0.03, 0.0, 0.0], 3900.0),
    (1.615, MM, [0.42, 0.0, 0.0, 1.0], 3900.0),
    (1.685, MM, [0.42, 0.0, 0.0, 1.0], 3900.0),
    (1.705, [620.0, 1080.0, 2450.0, 3700.0], [0.85, 0.0, 0.0, 0.2], 3900.0),
    (1.755, A, [1.0, 0.03, 0.0, 0.0], 3900.0),
    (2.045, A, [1.0, 0.03, 0.0, 0.0], 4200.0),
    (2.085, [500.0, 1900.0, 2950.0, 4000.0], [0.12, 0.10, 0.30, 0.0], 4200.0),
    (2.11, I, [0.0, 0.05, 0.75, 0.0], 4300.0),
    (2.17, I, [0.0, 0.05, 0.75, 0.0], 4300.0),
    (2.20, I, [0.60, 0.10, 0.18, 0.0], 4300.0),
    (2.235, I, [1.0, 0.03, 0.0, 0.0], 4300.0),
    (2.595, I, [1.0, 0.03, 0.0, 0.0], 4300.0),
    (2.625, [310.0, 2250.0, 3050.0, 4000.0], [0.0, 0.0, 0.0, 0.0], 4600.0),
    (2.678, [360.0, 1950.0, 2850.0, 3900.0], [0.0, 0.0, 0.0, 0.0], 4600.0),
    (2.682, [380.0, 1950.0, 2850.0, 3900.0], [0.0, 0.10, 1.0, 0.0], 4600.0),
    (2.696, [420.0, 2000.0, 2880.0, 3950.0], [0.10, 0.36, 0.20, 0.0], 4600.0),
    (2.722, [500.0, 2130.0, 2920.0, 4000.0], [0.92, 0.12, 0.0, 0.0], 4600.0),
    (2.77, E, [1.0, 0.03, 0.0, 0.0], 4600.0),
    (3.02, E, [0.95, 0.04, 0.0, 0.0], 4600.0),
    (3.32, E, [0.0, 0.0, 0.0, 0.0], 4600.0),
];

pub const LEAD: f32 = 0.20;

pub fn greeting(notes: &[f32; 6], size: f32, cents: f32, seed: u64) -> Vec<f32> {
    let mut r = Rng::new(seed);
    let mut o = Osc(r.unit());
    let mut tube = [Svf::default(); 8];
    let mut teeth = [Svf::default(); 3];
    let mut nose = Svf::default();
    let (mut shape, mut live, mut hiss, mut f0) = ([0f32; 4], [0f32; 4], 4000.0f32, 0f32);
    let (mut soft, mut drift) = (0f32, 0f32);
    (0..len(3.4))
        .map(|i| {
            let t = i as f32 / SR;
            if i % 16 == 0 {
                let j = WORDS.iter().position(|w| w.0 > t).unwrap_or(WORDS.len());
                let (a, b) = (&WORDS[j.saturating_sub(1)], &WORDS[j.min(WORDS.len() - 1)]);
                let u = if b.0 > a.0 { ease((t - a.0) / (b.0 - a.0)) } else { 0.0 };
                shape = core::array::from_fn(|k| a.1[k] + (b.1[k] - a.1[k]) * u);
                live = core::array::from_fn(|k| a.2[k] + (b.2[k] - a.2[k]) * u);
                hiss = a.3 + (b.3 - a.3) * u;
                let x = ((t - LEAD + 0.055) / 0.5).max(0.0);
                let k = (x as usize).min(5);
                let from = if k > 0 { notes[k - 1] } else { notes[0] - 1.5 };
                let into = (x - k as f32) * 0.5;
                let m = notes[k] + (from - notes[k]) * (1.0 - ease(into / 0.075));
                drift += (r.bell() * 7.0 - drift) * 0.004;
                let vib = 20.0 * ease((into - 0.16) / 0.20) * (TAU * 5.4 * t).sin();
                f0 = hz(m + (cents + drift + vib) / 100.0);
            }
            let saw = o.saw(f0);
            soft += (saw - soft) * 0.55;
            let air = r.bell();
            let open = 0.35 + 0.65 * (o.0 < 0.6) as i32 as f32;
            let mut x = soft * live[0] * 0.30 + air * (live[1] * 0.10 + live[0] * 0.006) * open;
            let wide = [80.0, 105.0, 160.0, 240.0];
            let still = live[3];
            for k in 0..4 {
                let f = shape[k] * size;
                x = tube[k].run(x, f, f / (wide[k] * (1.0 + 2.2 * still)))[0];
            }
            for (k, f) in [4950.0f32, 6000.0, 7100.0, 8300.0].into_iter().enumerate() {
                x = tube[4 + k].run(x, f * size, 9.0 - k as f32 * 2.0)[0];
            }
            let hum = nose.run(x, 1300.0, 0.6)[0];
            x += (hum - x) * 0.75 * still;
            let s = teeth[0].run(air, hiss * size, 1.7)[1] + 0.55 * teeth[1].run(air, hiss * size * 1.55, 2.0)[1];
            x * 0.55 + teeth[2].run(s, 2300.0, 0.7)[2] * live[2] * 0.34
        })
        .collect()
}
