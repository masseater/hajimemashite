use crate::wide::{F, par};
use std::f32::consts::PI;

pub const SR: f32 = 48000.0;
const BLOCK: usize = 32;

pub struct Rng(u64);

impl Rng {
    pub fn new(s: u64) -> Rng {
        let mut r = Rng(s.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        for _ in 0..4 {
            r.next();
        }
        r
    }

    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    pub fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / 16777216.0
    }

    pub fn both(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }

    pub fn bell(&mut self) -> f32 {
        (self.both() + self.both() + self.both()) * 0.577
    }
}

pub fn hz(midi: f32) -> f32 {
    440.0 * ((midi - 69.0) / 12.0).exp2()
}

pub fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    0.5 - 0.5 * (x * PI).cos()
}

#[derive(Default, Clone)]
pub struct Clip {
    pub l: Vec<f32>,
    pub r: Vec<f32>,
}

impl Clip {
    pub fn seat(&mut self, m: &[f32], pan: f32, gain: f32, delay: f32) {
        let a = (pan.clamp(-1.0, 1.0) + 1.0) * PI / 4.0;
        let (gl, gr) = (a.cos() * gain, a.sin() * gain);
        let lead = (pan * 0.00028 * SR) as isize;
        let d = (delay * SR) as usize;
        let (dl, dr) = (d + lead.max(0) as usize, d + (-lead).max(0) as usize);
        let n = m.len() + d + lead.unsigned_abs();
        if self.l.len() < n {
            self.l.resize(n, 0.0);
            self.r.resize(n, 0.0);
        }
        for (o, x) in self.l[dl..].iter_mut().zip(m) {
            *o += x * gl;
        }
        for (o, x) in self.r[dr..].iter_mut().zip(m) {
            *o += x * gr;
        }
    }
}

pub struct Bus {
    pub l: Vec<f32>,
    pub r: Vec<f32>,
}

impl Bus {
    pub fn new(n: usize) -> Bus {
        Bus { l: vec![0.0; n], r: vec![0.0; n] }
    }

    pub fn add(&mut self, at: f32, c: &Clip) {
        let i = (at * SR).round().max(0.0) as usize;
        if i >= self.l.len() {
            return;
        }
        for (o, x) in self.l[i..].iter_mut().zip(&c.l) {
            *o += x;
        }
        for (o, x) in self.r[i..].iter_mut().zip(&c.r) {
            *o += x;
        }
    }
}

pub struct Body(Vec<f32>);

impl Body {
    fn make(f: impl Fn(f32) -> f32) -> Body {
        Body((0..5200).map(|i| f(i as f32 * 4.0)).collect())
    }

    pub fn at(&self, f: f32) -> f32 {
        let x = (f * 0.25).min(5190.0);
        let i = x as usize;
        self.0[i] + (self.0[i + 1] - self.0[i]) * (x - i as f32)
    }

    pub fn strings(scale: f32, seed: u64) -> Body {
        let mut r = Rng::new(seed);
        let modes: Vec<[f32; 3]> = (0..90)
            .map(|i| {
                let f = 200.0 * (i as f32 / 90.0 * 5.2).exp2() * (1.0 + 0.03 * r.both());
                [f, 0.012 + 0.022 * r.unit(), r.both() * 5.5]
            })
            .collect();
        Body::make(move |f| {
            let f = (f / scale).max(1.0);
            let peak = |c: f32, w: f32, db: f32| db * (-((f / c).log2() / w).powi(2)).exp();
            let mut db = peak(285.0, 0.16, 6.0)
                + peak(460.0, 0.12, 6.0)
                + peak(560.0, 0.12, 5.0)
                + peak(1000.0, 0.5, 0.0)
                + peak(2500.0, 0.55, 6.0)
                - peak(1450.0, 0.3, 3.0);
            for m in &modes {
                db += peak(m[0], m[1] * 1.6, m[2]);
            }
            db -= 10.0 * (1.0 + (190.0 / f).powi(4)).log10();
            db -= 10.0 * (1.0 + (f / 4300.0).powi(4)).log10();
            10f32.powf(db / 20.0)
        })
    }

    pub fn vowel(formants: [[f32; 3]; 5]) -> Body {
        Body::make(move |f| {
            let mut a = 0.0;
            for [c, w, db] in formants {
                a += 10f32.powf(db / 20.0) / (1.0 + ((f - c) / (w * 0.5)).powi(2)).sqrt();
            }
            a + 0.004
        })
    }

    pub fn horn() -> Body {
        Body::make(|f| {
            let peak = |c: f32, w: f32, db: f32| db * (-((f.max(1.0) / c).log2() / w).powi(2)).exp();
            let db = peak(420.0, 0.7, 7.0) + peak(1150.0, 0.35, 3.0) - 10.0 * (1.0 + (f / 2600.0).powi(4)).log10();
            10f32.powf(db / 20.0)
        })
    }
}

pub struct Voice<'a> {
    pub midi: f32,
    pub dur: f32,
    pub attack: f32,
    pub release: f32,
    pub body: &'a Body,
    pub tilt: f32,
    pub cut: f32,
    pub vib: [f32; 3],
    pub wander: f32,
    pub swell: f32,
    pub breath: f32,
    pub scoop: f32,
    pub seed: u64,
}

pub fn sustain(v: &Voice) -> Vec<f32> {
    let mut rng = Rng::new(v.seed);
    let f0 = hz(v.midi);
    let count = ((15500.0 / f0) as usize).clamp(1, 64);
    let g = count.div_ceil(16);
    let total = ((v.dur + v.release) * SR) as usize;
    let mut out = Vec::with_capacity(total + BLOCK);
    let src: Vec<f32> = (1..=64).map(|n| if n <= count { (n as f32).powf(-v.tilt) } else { 0.0 }).collect();
    let level = |f: f32, cut: f32| -> f32 {
        (1..=count)
            .map(|n| (src[n - 1] * v.body.at(n as f32 * f) * (-(n as f32 - 1.0) * f / cut).exp()).powi(2))
            .sum::<f32>()
    };
    let norm = 0.12 / (level(f0, v.cut) * 0.5).sqrt().max(1e-6);
    let mut re = [F::s(0.0); 4];
    let mut im = [F::s(0.0); 4];
    for k in 0..4 {
        let ph = F::from_fn(|_| rng.unit() * 2.0 * PI);
        re[k] = ph.cos();
        im[k] = ph.sin();
    }
    let mut amp = [F::s(0.0); 4];
    let (rate, depth, wait) = (v.vib[0] * (1.0 + 0.07 * rng.both()), v.vib[1] * (1.0 + 0.25 * rng.both()), v.vib[2]);
    let vph = rng.unit() * 2.0 * PI;
    let detune = rng.bell() * v.wander;
    let (mut drift, mut goal, mut tremor, mut shake) = (0.0f32, 0.0f32, 1.0f32, 1.0f32);
    let mut hush = [0.0f32; 2];
    let mut i = 0;
    while i < total {
        let t = i as f32 / SR;
        if i % (BLOCK * 60) == 0 {
            goal = rng.bell() * v.wander * 0.7;
            shake = 1.0 + 0.10 * rng.bell();
        }
        drift += (goal - drift) * 0.012;
        tremor += (shake - tremor) * 0.02;
        let vib = depth * ease((t - wait) / 0.5) * (2.0 * PI * rate * t + vph).sin();
        let slide = -v.scoop * (-t / 0.035).exp();
        let f = f0 * ((detune + drift + vib + slide) / 1200.0).exp2();
        let env = ease(t / v.attack)
            * (1.0 - ease((t - v.dur) / v.release))
            * (1.0 + v.swell * (PI * (t / v.dur).min(1.0)).sin());
        let e = env * tremor;
        let cut = v.cut * (0.30 + 0.70 * env.min(1.4));
        let w = 2.0 * PI * f / SR;
        let (c1, s1) = (w.cos(), w.sin());
        let (mut cr, mut ci) = ([0f32; 64], [0f32; 64]);
        let mut to = [0f32; 64];
        let (mut c, mut s) = (c1, s1);
        for n in 0..count {
            cr[n] = c;
            ci[n] = s;
            let nf = (n + 1) as f32 * f;
            to[n] = if nf < 17000.0 { src[n] * v.body.at(nf) * (-(n as f32) * f / cut).exp() * e * norm } else { 0.0 };
            (c, s) = (c * c1 - s * s1, s * c1 + c * s1);
        }
        let pick = |a: &[f32; 64], k: usize| F::from_fn(|j| a[k * 16 + j]);
        let (mut rr, mut ri, mut step) = ([F::s(0.0); 4], [F::s(0.0); 4], [F::s(0.0); 4]);
        for k in 0..g {
            rr[k] = pick(&cr, k);
            ri[k] = pick(&ci, k);
            step[k] = (pick(&to, k) - amp[k]) * F::s(1.0 / BLOCK as f32);
            let fix = F::s(1.5) - (re[k] * re[k] + im[k] * im[k]) * F::s(0.5);
            re[k] = re[k] * fix;
            im[k] = im[k] * fix;
        }
        for _ in 0..BLOCK {
            let mut sum = F::s(0.0);
            for k in 0..g {
                amp[k] = amp[k] + step[k];
                sum = sum + im[k] * amp[k];
                let r = re[k] * rr[k] - im[k] * ri[k];
                im[k] = im[k] * rr[k] + re[k] * ri[k];
                re[k] = r;
            }
            let white = rng.both();
            hush[0] += (white - hush[0]) * 0.35;
            hush[1] += (hush[0] - hush[1]) * 0.06;
            out.push(sum.sum() + (hush[0] - hush[1]) * v.breath * e * 0.12);
        }
        i += BLOCK;
    }
    out
}

#[derive(Clone, Copy)]
pub struct Part {
    pub f: f32,
    pub a: f32,
    pub d: f32,
}

pub fn ring(parts: &[Part], dur: f32, attack: f32, seed: u64, bend: impl Fn(f32) -> f32) -> Vec<f32> {
    let mut rng = Rng::new(seed);
    let total = (dur * SR) as usize;
    let mut out = vec![0f32; total + BLOCK];
    let parts: Vec<Part> = parts.iter().copied().filter(|p| p.f < 19000.0 && p.a.abs() > 1e-7).collect();
    for set in parts.chunks(16) {
        let get = |f: &dyn Fn(&Part) -> f32, z: f32| F::from_fn(|j| set.get(j).map_or(z, f));
        let ph = F::from_fn(|_| rng.unit() * 0.6);
        let (mut re, mut im) = (ph.cos(), ph.sin());
        let a = get(&|p| p.a, 0.0);
        re = re * a;
        im = im * a;
        let w = get(&|p| 2.0 * PI * p.f / SR, 0.0);
        let k = get(&|p| (-1.0 / (p.d * SR)).exp(), 0.0);
        let mut i = 0;
        while i < total {
            let x = w * F::s(bend(i as f32 / SR));
            let (c, s) = (x.cos() * k, x.sin() * k);
            for o in &mut out[i..i + BLOCK] {
                *o += im.sum();
                let r = re * c - im * s;
                im = im * c + re * s;
                re = r;
            }
            i += BLOCK;
        }
    }
    let rise = (attack * SR).max(1.0) as usize;
    for (i, o) in out.iter_mut().take(rise).enumerate() {
        *o *= ease(i as f32 / rise as f32);
    }
    out
}

pub fn damp(x: &mut Vec<f32>, at: f32, over: f32) {
    let (a, n) = ((at * SR) as usize, (over * SR) as usize);
    x.truncate(a + n);
    for (i, o) in x.iter_mut().enumerate().skip(a) {
        *o *= 1.0 - ease((i - a) as f32 / n as f32);
    }
}

#[derive(Default, Clone, Copy)]
pub struct Svf {
    a: f32,
    b: f32,
}

impl Svf {
    pub fn run(&mut self, x: f32, f: f32, q: f32) -> [f32; 3] {
        let g = (PI * (f / SR).min(0.45)).tan();
        let k = 1.0 / q;
        let h = (x - (g + k) * self.a - self.b) / (1.0 + g * (g + k));
        let band = g * h + self.a;
        let low = g * band + self.b;
        self.a = g * h + band;
        self.b = g * band + low;
        [low, band, h]
    }
}

pub fn burst(dur: f32, f: f32, q: f32, decay: f32, seed: u64) -> Vec<f32> {
    let mut r = Rng::new(seed);
    let mut s = Svf::default();
    (0..(dur * SR) as usize)
        .map(|i| {
            let t = i as f32 / SR;
            s.run(r.both(), f, q)[1] * (-t / decay).exp() * ease(t / 0.0012)
        })
        .collect()
}

pub fn blend(a: &mut Vec<f32>, b: &[f32], g: f32) {
    if a.len() < b.len() {
        a.resize(b.len(), 0.0);
    }
    for (o, x) in a.iter_mut().zip(b) {
        *o += x * g;
    }
}

pub fn piano(midi: f32, vel: f32, hold: f32, seed: u64) -> Vec<f32> {
    let f0 = hz(midi);
    let mut parts = vec![];
    let mut r = Rng::new(seed);
    let b = 0.00022 * ((midi - 48.0) / 13.0).exp2().max(0.4);
    let warm = 520.0 + 2700.0 * vel * vel + f0 * 1.2;
    let life = 3.6 * (f0 / 130.0).powf(-0.62);
    for (s, (g, d, cents)) in [(0.52f32, 0.42f32, 0.0f32), (0.34, 1.05, 0.55), (0.24, 1.45, -0.45)].iter().enumerate() {
        for n in 1..=44 {
            let k = n as f32;
            let f = k * f0 * (1.0 + b * k * k).sqrt() * ((cents + 0.12 * r.both()) / 1200.0).exp2();
            let strike = (k * PI * 0.118).sin().abs() * 0.92 + 0.08;
            let a = strike * k.powf(-0.72) * (-(f - f0) / warm).exp() * g * (1.0 + 0.18 * r.both());
            parts.push(Part {
                f,
                a: if s == 2 && n % 2 == 0 { -a } else { a },
                d: life * d / (1.0 + (f / 1700.0).powf(1.15)),
            });
        }
    }
    let power: f32 = parts.iter().map(|p| p.a * p.a).sum::<f32>().sqrt();
    let g = 0.30 / power * vel.powf(1.15);
    for p in &mut parts {
        p.a *= g;
    }
    let mut x = ring(&parts, (hold + 0.5).min(life * 5.0 + 0.5), 0.0035, seed, |_| 1.0);
    blend(&mut x, &burst(0.10, 210.0, 0.9, 0.018, seed ^ 5), 0.10 * vel);
    blend(&mut x, &burst(0.05, 1300.0, 0.7, 0.006, seed ^ 6), 0.035 * vel * vel);
    damp(&mut x, hold, 0.32);
    x
}

pub fn pluck(midi: f32, vel: f32, hold: f32, seed: u64) -> Vec<f32> {
    let f0 = hz(midi);
    let mut r = Rng::new(seed);
    let life = 1.75 * (f0 / 220.0).powf(-0.55);
    let bright = 2400.0 + 5600.0 * vel;
    let mut parts = vec![];
    let spot = 0.17 + 0.03 * r.both();
    for n in 1..=40 {
        let k = n as f32;
        let f = k * f0 * (1.0 + 0.00006 * k * k).sqrt();
        let a = ((k * PI * spot).sin().abs() * 0.95 + 0.05) * k.powf(-0.62) * (-(f - f0) / bright).exp();
        parts.push(Part { f, a, d: life / (1.0 + (f / 1500.0).powf(1.25)) });
        parts.push(Part { f: f * 1.0007, a: a * 0.35, d: life * 1.5 / (1.0 + (f / 1500.0).powf(1.25)) });
    }
    let power: f32 = parts.iter().map(|p| p.a * p.a).sum::<f32>().sqrt();
    for p in &mut parts {
        p.a *= 0.30 / power * vel;
    }
    let mut x = ring(&parts, (hold + 0.3).min(life * 5.0), 0.0012, seed, |t| {
        ((14.0 * vel * (-t / 0.045).exp()) / 1200.0).exp2()
    });
    blend(&mut x, &burst(0.03, 3100.0, 1.2, 0.0035, seed ^ 9), 0.10 * vel);
    blend(&mut x, &burst(0.06, 330.0, 2.0, 0.014, seed ^ 3), 0.07 * vel);
    damp(&mut x, hold, 0.22);
    x
}

pub fn chime(midi: f32, vel: f32, seed: u64) -> Vec<f32> {
    let f0 = hz(midi);
    let life = 2.6 * (f0 / 1000.0).powf(-0.5);
    let set = [
        (1.0, 1.0, 1.0),
        (1.0012, 0.4, 1.3),
        (2.0, 0.10, 0.6),
        (2.756, 0.24 * vel, 0.36),
        (5.404, 0.10 * vel, 0.13),
        (8.93, 0.03 * vel, 0.06),
    ];
    let parts: Vec<Part> = set.iter().map(|(k, a, d)| Part { f: f0 * k, a: a * 0.2 * vel, d: life * d }).collect();
    ring(&parts, life * 3.5, 0.0025, seed, |_| 1.0)
}

pub fn drum(f0: f32, vel: f32, life: f32, snap: f32, seed: u64) -> Vec<f32> {
    let mut r = Rng::new(seed);
    let ratio = [1.0, 1.594, 2.136, 2.296, 2.653, 2.918, 3.156, 3.501, 3.652, 4.060, 4.601, 5.132];
    let mut parts = vec![];
    for (i, k) in ratio.iter().enumerate() {
        let a = (i as f32 + 1.0).powf(-0.85) * (0.35 + 0.65 * vel).powi(i as i32 / 2) * (1.0 + 0.2 * r.both());
        parts.push(Part { f: f0 * k * (1.0 + 0.006 * r.both()), a: a * 0.42 * vel, d: life / f32::powf(*k, 1.35) });
        parts.push(Part { f: f0 * k * 1.012, a: a * 0.14 * vel, d: life * 0.8 / f32::powf(*k, 1.35) });
    }
    let mut x = ring(&parts, life * 6.0, 0.0016, seed, move |t| 1.0 + 0.30 * vel * (-t / 0.022).exp());
    blend(&mut x, &burst(0.16, f0 * 5.5, 0.7, 0.028, seed ^ 11), 0.34 * vel * vel * snap);
    blend(&mut x, &burst(0.06, 2400.0, 0.8, 0.007, seed ^ 12), 0.22 * vel * vel * snap);
    x
}

pub fn cymbal(rise: f32, fall: f32, peak: f32, seed: u64) -> Clip {
    let mut r = Rng::new(seed);
    let total = ((rise + fall * 2.2) * SR) as usize;
    let mut fs: Vec<f32> = (0..768).map(|_| 320.0 * (r.unit() * 5.35).exp2()).collect();
    fs.sort_by(f32::total_cmp);
    let sets: Vec<(usize, Vec<f32>)> = fs.chunks(16).map(|c| c.to_vec()).enumerate().collect();
    let parts = par(sets, |i, (_, fs)| {
        let mut r = Rng::new(seed ^ (i as u64 * 7919 + 13));
        let mid = fs[8];
        let w = F::from_fn(|j| 2.0 * PI * fs[j] / SR);
        let ph = F::from_fn(|_| r.unit() * 2.0 * PI);
        let amps = F::from_fn(|_| 0.4 + 0.6 * r.unit());
        let (mut re, mut im) = (ph.cos() * amps, ph.sin() * amps);
        let (c, s) = (w.cos(), w.sin());
        let shape = (mid / 900.0).powf(0.25) / (1.0 + (mid / 9000.0).powi(2));
        let mut out = Vec::with_capacity(total + BLOCK);
        let mut g = 0.0f32;
        while out.len() < total {
            let t = out.len() as f32 / SR;
            let up = if t < rise {
                let x = t / rise;
                x.powf(2.2 + 1.5 * (mid / 3000.0).min(2.0))
            } else {
                1.0
            };
            let down = if t > rise { (-(t - rise) / (fall * (1500.0 / mid.max(700.0)).powf(0.55))).exp() } else { 1.0 };
            let to = up * down * shape;
            let step = (to - g) / BLOCK as f32;
            for _ in 0..BLOCK {
                g += step;
                out.push(im.sum() * g);
                let q = re * c - im * s;
                im = im * c + re * s;
                re = q;
            }
        }
        (out, r.both())
    });
    let mut clip = Clip::default();
    for (x, pan) in &parts {
        clip.seat(x, pan * 0.8, 0.010 * peak, 0.0);
    }
    clip
}

fn fft(re: &mut [f32], im: &mut [f32], tw: &[[f32; 2]], inverse: bool) {
    let n = re.len();
    let bits = n.trailing_zeros();
    for i in 0..n {
        let j = i.reverse_bits() >> (usize::BITS - bits);
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let sign = if inverse { -1.0 } else { 1.0 };
    let mut half = 1;
    while half < n {
        let hop = n / (2 * half);
        for a in (0..n).step_by(2 * half) {
            let (r0, r1) = re[a..a + 2 * half].split_at_mut(half);
            let (i0, i1) = im[a..a + 2 * half].split_at_mut(half);
            for k in 0..half {
                let [c, s] = tw[k * hop];
                let s = s * sign;
                let (x, y) = (r1[k] * c - i1[k] * s, r1[k] * s + i1[k] * c);
                r1[k] = r0[k] - x;
                i1[k] = i0[k] - y;
                r0[k] += x;
                i0[k] += y;
            }
        }
        half *= 2;
    }
}

pub fn convolve(x: &[f32], h: &[f32]) -> Vec<f32> {
    let n = (h.len() * 3).next_power_of_two();
    let hop = n - h.len();
    let tw: Vec<[f32; 2]> = (0..n / 2)
        .map(|k| {
            let a = -2.0 * std::f64::consts::PI * k as f64 / n as f64;
            [a.cos() as f32, a.sin() as f32]
        })
        .collect();
    let (mut hr, mut hi) = (h.to_vec(), vec![0f32; n]);
    hr.resize(n, 0.0);
    fft(&mut hr, &mut hi, &tw, false);
    let parts = par((0..x.len().div_ceil(hop)).collect::<Vec<_>>(), |_, b| {
        let mut re = x[b * hop..((b + 1) * hop).min(x.len())].to_vec();
        re.resize(n, 0.0);
        let mut im = vec![0f32; n];
        fft(&mut re, &mut im, &tw, false);
        for k in 0..n {
            let (a, c) = (re[k], im[k]);
            re[k] = (a * hr[k] - c * hi[k]) / n as f32;
            im[k] = (a * hi[k] + c * hr[k]) / n as f32;
        }
        fft(&mut re, &mut im, &tw, true);
        re
    });
    let mut out = vec![0f32; x.len()];
    for (b, p) in parts.iter().enumerate() {
        for (o, v) in out[b * hop..].iter_mut().zip(p) {
            *o += v;
        }
    }
    out
}

pub fn hall(seconds: f32, low: f32, mid: f32, high: f32, early: f32, seed: u64) -> [Vec<f32>; 2] {
    let n = (seconds * SR) as usize;
    let mut r = Rng::new(seed);
    let taps: Vec<[f32; 3]> = (0..18).map(|_| [0.009 + 0.075 * r.unit().powf(0.8), r.both(), r.both()]).collect();
    let common: Vec<f32> = (0..n).map(|_| r.bell()).collect();
    core::array::from_fn(|side| {
        let mut r = Rng::new(seed ^ (77 + side as u64 * 1999));
        let own: Vec<f32> = (0..n).map(|_| r.bell()).collect();
        let edges = [180.0f32, 500.0, 1400.0, 3600.0, 8000.0];
        let decays = [low, low * 0.5 + mid * 0.5, mid, mid * 0.55 + high * 0.45, high, high * 0.5];
        let mut rest = own;
        let mut out = vec![0f32; n];
        let mut lows = common.clone();
        for k in 0..6 {
            let (band, next) = if k < 5 {
                let a = 1.0 - (-2.0 * PI * edges[k] / SR).exp();
                let split = |v: &[f32]| {
                    let (mut p, mut q) = (0f32, 0f32);
                    v.iter()
                        .map(|x| {
                            p += (x - p) * a;
                            q += (p - q) * a;
                            q
                        })
                        .collect::<Vec<f32>>()
                };
                let mut lo = split(&rest);
                let hi: Vec<f32> = rest.iter().zip(&lo).map(|(a, b)| a - b).collect();
                if k == 0 {
                    lows = split(&lows);
                    for (a, b) in lo.iter_mut().zip(&lows) {
                        *a = *a * 0.55 + b * 0.85;
                    }
                }
                (lo, hi)
            } else {
                (core::mem::take(&mut rest), vec![])
            };
            let d = decays[k] / 6.91;
            let gain = [0.75, 0.95, 1.0, 0.9, 0.7, 0.4][k];
            for (i, (o, x)) in out.iter_mut().zip(&band).enumerate() {
                let t = i as f32 / SR;
                *o += x * (-t / d).exp() * ease((t - 0.012) / 0.05) * gain;
            }
            rest = next;
        }
        let e: f32 = out.iter().map(|x| x * x).sum::<f32>().sqrt();
        for x in &mut out {
            *x /= e;
        }
        for tap in &taps {
            let i = ((tap[0] + 0.004 * tap[1] * (side as f32 - 0.5)) * SR) as usize;
            let g = early
                * (0.4 + 0.6 * tap[2].abs())
                * (1.0 - (tap[1] - (side as f32 * 2.0 - 1.0)).abs() * 0.35)
                * (1.0 - tap[0] * 7.0);
            for (k, w) in [0.25, 0.5, 0.25].iter().enumerate() {
                out[i + k] += g * w * tap[2].signum();
            }
        }
        out
    })
}

fn weigh(x: &[f32]) -> Vec<f32> {
    let stage = |x: &[f32], b: [f64; 3], a: [f64; 2]| {
        let (mut p, mut q) = (0f64, 0f64);
        x.iter()
            .map(|x| {
                let w = *x as f64 - a[0] * p - a[1] * q;
                let y = b[0] * w + b[1] * p + b[2] * q;
                q = p;
                p = w;
                y as f32
            })
            .collect::<Vec<f32>>()
    };
    let y = stage(x, [1.53512485958697, -2.69169618940638, 1.19839281085285], [-1.69065929318241, 0.73248077421585]);
    stage(&y, [1.0, -2.0, 1.0], [-1.99004745483398, 0.99007225036621])
}

pub fn loudness(l: &[f32], r: &[f32]) -> (f32, Vec<f32>) {
    let (a, b) = (weigh(l), weigh(r));
    let hop = (SR * 0.1) as usize;
    let cells: Vec<f64> = a
        .chunks(hop)
        .zip(b.chunks(hop))
        .map(|(x, y)| {
            (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() + y.iter().map(|v| (*v as f64).powi(2)).sum::<f64>())
                / hop as f64
        })
        .collect();
    let blocks: Vec<f64> = cells.windows(4).map(|w| w.iter().sum::<f64>() / 4.0).collect();
    let db = |e: f64| -0.691 + 10.0 * e.max(1e-12).log10();
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
    let on: Vec<f64> = blocks.iter().copied().filter(|e| db(*e) > -70.0).collect();
    let gate = db(mean(&on)) - 10.0;
    let kept: Vec<f64> = on.into_iter().filter(|e| db(*e) > gate).collect();
    (db(mean(&kept)) as f32, blocks.iter().map(|e| db(*e) as f32).collect())
}

pub fn limit(l: &mut [f32], r: &mut [f32], ceiling: f32) {
    let n = l.len();
    let taps: Vec<[f32; 16]> = (1..4)
        .map(|p| {
            core::array::from_fn(|k| {
                let x = k as f32 - 7.0 - p as f32 / 4.0;
                let w = 0.5 + 0.5 * (x * PI / 8.5).cos();
                if x.abs() < 1e-6 { 1.0 } else { (PI * x).sin() / (PI * x) * w }
            })
        })
        .collect();
    let peak = |x: &[f32], i: usize| {
        let mut m = x[i].abs();
        if i >= 7 && i + 9 <= n && m > ceiling * 0.5 {
            for t in &taps {
                m = m.max(x[i - 7..i + 9].iter().zip(t).map(|(a, b)| a * b).sum::<f32>().abs());
            }
        }
        m
    };
    let need: Vec<f32> = (0..n).map(|i| (ceiling / peak(l, i).max(peak(r, i)).max(1e-9)).min(1.0)).collect();
    let look = (0.006 * SR) as usize;
    let mut held = vec![1f32; n];
    let mut q = std::collections::VecDeque::<usize>::new();
    for i in 0..n + look {
        if i < n {
            while q.back().is_some_and(|k| need[*k] >= need[i]) {
                q.pop_back();
            }
            q.push_back(i);
        }
        while q.front().is_some_and(|k| k + 2 * look < i) {
            q.pop_front();
        }
        if i >= look {
            held[i - look] = q.front().map_or(1.0, |k| need[*k]);
        }
    }
    let mut slow = 1f32;
    for g in &mut held {
        slow = if *g < slow { *g } else { slow + (*g - slow) * (1.0 / (0.16 * SR)) };
        *g = slow;
    }
    let mut acc: f64 = (0..look).map(|i| held[i.min(n - 1)] as f64).sum();
    acc += held[0] as f64 * look as f64;
    for i in 0..n {
        let g = (acc / (2 * look) as f64) as f32;
        l[i] *= g;
        r[i] *= g;
        acc += held[(i + look).min(n - 1)] as f64 - held[i.saturating_sub(look)] as f64;
    }
}

pub fn wav(path: &str, l: &[f32], r: &[f32]) {
    let bytes = l.len() as u32 * 8;
    let mut v = Vec::with_capacity(bytes as usize + 64);
    v.extend(b"RIFF");
    v.extend((36 + bytes).to_le_bytes());
    v.extend(b"WAVEfmt ");
    v.extend(16u32.to_le_bytes());
    v.extend(3u16.to_le_bytes());
    v.extend(2u16.to_le_bytes());
    v.extend((SR as u32).to_le_bytes());
    v.extend((SR as u32 * 8).to_le_bytes());
    v.extend(8u16.to_le_bytes());
    v.extend(32u16.to_le_bytes());
    v.extend(b"data");
    v.extend(bytes.to_le_bytes());
    for (a, b) in l.iter().zip(r) {
        v.extend(a.to_le_bytes());
        v.extend(b.to_le_bytes());
    }
    std::fs::write(path, v).unwrap();
}
