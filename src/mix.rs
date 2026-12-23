use crate::scene::{sm, track};
use crate::score::{END, MIX, On};
use crate::synth::*;
use crate::tone::len;
use crate::wide::par;
use std::f32::consts::TAU;

type Job = (On, f32, Box<dyn Fn() -> Clip + Send + Sync>);

const STOPS: [(f32, f32); 8] = [
    (23.0, 0.015),
    (41.25, 0.004),
    (54.0, 0.02),
    (65.5, 0.03),
    (72.0, 0.02),
    (108.6, 0.012),
    (126.8, 0.05),
    (139.0, 0.03),
];
const TAILS: [f32; 4] = [23.0, 41.25, 108.6, 129.5];

const SCENES: &[(f32, f32)] = &[
    (0.0, -26.0),
    (2.0, -20.0),
    (5.5, -16.0),
    (8.4, -24.0),
    (12.0, -18.0),
    (14.06, -22.5),
    (18.4, -19.5),
    (21.5, -17.5),
    (23.0, -16.5),
    (27.0, -14.5),
    (39.0, -14.0),
    (41.25, -18.0),
    (43.0, -16.5),
    (48.5, -13.2),
    (54.0, -14.5),
    (55.5, -21.5),
    (63.5, -19.5),
    (65.5, -20.0),
    (66.5, -99.0),
    (72.0, -21.0),
    (76.5, -18.5),
    (84.0, -19.0),
    (88.0, -16.0),
    (92.0, -13.2),
    (96.0, -22.0),
    (100.0, -10.8),
    (108.6, -99.0),
    (113.3, -20.0),
    (118.0, -17.5),
    (122.0, -15.2),
    (126.8, -31.0),
    (131.0, -15.0),
    (139.0, -19.0),
    (140.0, -21.0),
    (143.0, -18.5),
    (145.5, -27.0),
    (END, -99.0),
];

fn room(t: f32) -> [f32; 3] {
    const ROOMS: [(f32, [f32; 3]); 13] = [
        (0.0, [0.0, 0.8, 0.0]),
        (8.4, [1.0, 0.0, 0.0]),
        (14.1, [0.0, 0.0, 1.2]),
        (23.0, [0.12, 0.9, 0.0]),
        (39.0, [0.8, 0.5, 0.0]),
        (41.25, [0.0, 0.0, 0.0]),
        (48.5, [0.55, 0.7, 0.0]),
        (55.5, [0.35, 0.8, 0.0]),
        (72.0, [0.5, 0.6, 0.0]),
        (84.0, [1.0, 0.0, 0.0]),
        (110.0, [0.0, 0.0, 1.3]),
        (131.0, [0.35, 0.8, 0.0]),
        (139.5, [1.1, 0.0, 0.0]),
    ];
    ROOMS.iter().rfind(|r| t >= r.0).map_or([0.0; 3], |r| r.1)
}

fn echo(t: f32) -> f32 {
    let dip = |a: f32, b: f32, low: f32| 1.0 - (1.0 - low) * sm(a, b, t);
    if t < 23.0 {
        dip(22.1, 22.9, 0.0)
    } else if (126.8..129.5).contains(&t) {
        dip(126.8, 127.1, 0.22) * (1.0 - sm(127.4, 129.4, t))
    } else {
        1.0
    }
}

fn duck(on: On, t: f32) -> f32 {
    let deep = match on {
        On::Pad => 0.62,
        On::Bass | On::Sub => 0.50,
        On::Arp | On::Choir => 0.34,
        On::Bow | On::Horn => 0.22,
        _ => return 1.0,
    };
    let here = if (27.0..40.0).contains(&t) {
        1.0
    } else if (48.5..54.0).contains(&t) {
        0.8
    } else if (100.0..108.0).contains(&t) {
        0.55
    } else if (131.0..139.0).contains(&t) {
        0.35
    } else {
        return 1.0;
    };
    1.0 - deep * here * (-(t * 2.0).fract() * 0.5 / 0.12).exp()
}

fn ride(on: On, t: f32) -> f32 {
    let db: f32 = match on {
        On::Chip if t > 48.5 => -3.0,
        On::Blast if (100.0..108.6).contains(&t) => 2.0,
        On::Rattle if (100.0..108.6).contains(&t) => 4.0,
        On::Tick if (54.4..65.4).contains(&t) => 6.0,
        On::Tick if (113.0..126.9).contains(&t) => 9.0,
        On::Foley if (48.4..54.0).contains(&t) => -6.0,
        On::Foley if (8.4..12.0).contains(&t) => 3.0,
        On::Air if (23.0..28.6).contains(&t) => 6.0,
        On::Air if (47.6..48.6).contains(&t) => -3.0,
        On::Air if (84.0..96.0).contains(&t) => -2.0,
        On::Bell if (63.4..65.6).contains(&t) => -4.0,
        On::Pluck if (74.9..77.5).contains(&t) => -3.0,
        On::Brass if (92.0..96.0).contains(&t) => 2.0,
        On::Piano if (95.9..99.9).contains(&t) => 4.5,
        On::Piano if (138.9..139.9).contains(&t) => -4.0,
        On::Rattle if (138.9..140.8).contains(&t) => 6.0,
        On::Sung => 3.0,
        On::Air if (62.0..63.6).contains(&t) => -5.0,
        On::Air if (66.5..71.2).contains(&t) => -6.0,
        On::Sub if (113.3..126.8).contains(&t) => -5.0,
        On::Organ if t < 118.0 => 1.0,
        On::Bow if (8.0..14.0).contains(&t) => 2.0,
        _ => 0.0,
    };
    10f32.powf(db / 20.0)
}

fn muffle(on: On, t: f32) -> f32 {
    if !(14.05..23.0).contains(&t)
        || matches!(on, On::Foley | On::Whale | On::Bell | On::Sub | On::Blast | On::Thump | On::Air)
    {
        return 20000.0;
    }
    let dive = sm(14.05, 14.40, t);
    20000.0 * (0.055f32).powf(dive) * if t > 18.4 { 1.0 + 1.6 * sm(18.4, 21.4, t) } else { 1.0 }
}

fn wash(l: &mut [f32], r: &mut [f32], send: [Bus; 3]) {
    let rooms =
        [hall(3.4, 2.8, 2.3, 1.2, 0.22, 5), hall(1.5, 1.0, 1.15, 0.75, 0.32, 6), hall(7.0, 7.0, 5.2, 1.7, 0.10, 7)];
    let n = l.len();
    for (mut s, ir) in send.into_iter().zip(&rooms) {
        for x in [&mut s.l, &mut s.r] {
            let mut low = 0f32;
            for v in x.iter_mut() {
                low += (*v - low) * 0.020;
                *v -= low;
            }
        }
        let mut a = 0;
        for end in TAILS.iter().map(|t| len(*t)).chain([n]) {
            let end = end.min(n);
            let (sl, sr) = (&s.l[a..end], &s.r[a..end]);
            if sl.iter().any(|v| v.abs() > 1e-7) {
                let mixed: Vec<f32> = sl.iter().zip(sr).map(|(a, b)| a * 0.78 + b * 0.22).collect();
                let other: Vec<f32> = sl.iter().zip(sr).map(|(a, b)| a * 0.22 + b * 0.78).collect();
                let (wl, wr) = (convolve(&mixed, &ir[0]), convolve(&other, &ir[1]));
                for i in a..end {
                    let g = echo(i as f32 / SR) * ease((end - i) as f32 / 480.0);
                    l[i] += wl[i - a] * g;
                    r[i] += wr[i - a] * g;
                }
            }
            a = end;
        }
    }
}

fn crush(l: &mut [f32], r: &mut [f32]) {
    let (from, to) = (len(40.5), len(41.75));
    let mut held = [0f32; 2];
    let mut left = 0usize;
    for i in from..to.min(l.len()) {
        let t = i as f32 / SR;
        let k = ((t - 40.5) * 8.0).floor() as usize;
        let (hold, bits) = [
            (3, 64.0),
            (6, 32.0),
            (12, 16.0),
            (20, 9.0),
            (28, 6.0),
            (40, 4.0),
            (40, 4.0),
            (24, 8.0),
            (12, 16.0),
            (4, 48.0),
        ][k.min(9)];
        if left == 0 {
            held = [(l[i] * bits).round() / bits, (r[i] * bits).round() / bits];
            left = hold;
        }
        left -= 1;
        l[i] = held[0];
        r[i] = held[1];
    }
}

fn gain(l: &mut [f32], r: &mut [f32], a: f32, b: f32, target: f32) -> f32 {
    let (i, j) = (len(a).min(l.len()), len(b).min(l.len()));
    if j < i + len(0.45) {
        return 1.0;
    }
    let (now, _) = loudness(&l[i..j], &r[i..j]);
    if !now.is_finite() || now < -60.0 { 1.0 } else { 10f32.powf((target - now) / 20.0) }
}

fn level(l: &mut [f32], r: &mut [f32]) {
    let mut steps: Vec<(f32, f32)> = vec![];
    for w in SCENES.windows(2) {
        if w[0].1 > -90.0 {
            let g = gain(l, r, w[0].0, w[1].0, w[0].1);
            eprint!("{}:{:+.1} ", w[0].0, 20.0 * g.log10());
            steps.push((w[0].0, g));
        } else {
            steps.push((w[0].0, 1.0));
        }
    }
    eprintln!();
    let mut k = 0;
    let mut g = steps[0].1;
    for i in 0..l.len() {
        let t = i as f32 / SR;
        while k + 1 < steps.len() && t >= steps[k + 1].0 - 0.004 {
            k += 1;
        }
        g += (steps[k].1 - g) * 0.0035;
        l[i] *= g;
        r[i] *= g;
    }
}

fn insert(l: &mut [f32], r: &mut [f32], at: f32, mut a: Vec<f32>, mut b: Vec<f32>, target: f32) {
    let (now, _) = loudness(&a, &b);
    if !now.is_finite() || now < -65.0 {
        return;
    }
    let g = 10f32.powf((target - now) / 20.0);
    let i = len(at);
    for v in a.iter_mut().chain(b.iter_mut()) {
        *v *= g;
    }
    for (o, x) in l[i..].iter_mut().zip(&a) {
        *o += x;
    }
    for (o, x) in r[i..].iter_mut().zip(&b) {
        *o += x;
    }
}

fn rewind(l: &mut [f32], r: &mut [f32]) {
    let map = |t: f32| {
        track(
            &[
                [66.5, 65.45],
                [67.0, 64.9],
                [68.0, 55.0],
                [68.6, 46.0],
                [69.3, 31.0],
                [70.0, 15.0],
                [70.6, 5.0],
                [71.0, 1.4],
            ],
            t,
        )
    };
    let total = |x: &[f32]| {
        let mut s = 0f64;
        let mut v = Vec::with_capacity(x.len() + 1);
        v.push(0.0);
        for a in x {
            s += *a as f64;
            v.push(s);
        }
        v
    };
    let end = len(65.5);
    let sums = [total(&l[..end]), total(&r[..end])];
    let at = |s: &Vec<f64>, p: f64| {
        let p = p.clamp(0.0, (s.len() - 2) as f64);
        let i = p as usize;
        s[i] + (s[i + 1] - s[i]) * (p - i as f64)
    };
    let n = len(4.5);
    let mut out = [vec![0f32; n], vec![0f32; n]];
    let hop = 64;
    for i in (0..n).step_by(hop) {
        let t = 66.5 + i as f32 / SR;
        let (p, q) = (map(t) as f64 * SR as f64, map(t + hop as f32 / SR) as f64 * SR as f64);
        let v = (q - p) / hop as f64;
        let wide = v.abs().max(1.0);
        let g = ease((t - 66.5) / 0.12)
            * (1.0 - ease((t - 70.93) / 0.06))
            * (0.75 + 0.25 * (t * 63.0).sin() * sm(67.0, 67.6, t));
        for k in 0..hop.min(n - i) {
            let c = p + v * k as f64;
            for (o, s) in out.iter_mut().zip(&sums) {
                o[i + k] = ((at(s, c + wide * 0.5) - at(s, c - wide * 0.5)) / wide) as f32 * g * wide.powf(0.25) as f32;
            }
        }
    }
    let [a, b] = out;
    insert(l, r, 66.5, a, b, -20.5);
}

fn freeze(l: &mut [f32], r: &mut [f32]) {
    let (a, b) = (len(107.98), len(108.58));
    let src = [l[a..b].to_vec(), r[a..b].to_vec()];
    let n = len(1.52);
    let grain = len(0.17);
    let mut out = [vec![0f32; n + grain], vec![0f32; n + grain]];
    let mut rng = Rng::new(1086);
    let mut i = 0;
    while i < n {
        let k = (rng.unit() * (b - a - grain) as f32) as usize;
        for (o, s) in out.iter_mut().zip(&src) {
            for j in 0..grain {
                o[i + j] += s[k + j] * ease(2.0 * (j.min(grain - j)) as f32 / grain as f32);
            }
        }
        i += grain / 7;
    }
    for o in &mut out {
        let mut f = [Svf::default(); 2];
        for (i, v) in o.iter_mut().enumerate() {
            let t = i as f32 / SR;
            let cut = 7500.0 * (-t / 0.45).exp() + 520.0;
            let y = f[0].run(*v, cut, 0.7)[0];
            *v = f[1].run(y, cut, 0.7)[0]
                * (0.9 * (-t / 0.42).exp() + 0.10)
                * ease(t / 0.004)
                * (1.0 - ease((t - 1.36) / 0.06));
        }
    }
    let [x, y] = out;
    insert(l, r, 108.6, x, y, -27.0);
}

fn swallow(l: &mut [f32], r: &mut [f32]) {
    let n = len(3.2);
    let from = len(108.5) as f64;
    let src = [l[..len(108.55)].to_vec(), r[..len(108.55)].to_vec()];
    let mut out = [vec![0f32; n], vec![0f32; n]];
    let mut f = [[Svf::default(); 2]; 2];
    let mut p = from;
    let mut turn = 0f32;
    for i in 0..n {
        let u = i as f32 / n as f32;
        p -= (0.28 + 1.9 * u.powf(1.5)) as f64;
        turn += (0.4 + 3.4 * u * u) / SR;
        let (k, x) = (p as usize, p.fract() as f32);
        let cut = 260.0 * (22.0f32).powf(u);
        let g = u.powf(1.3) * ease(u / 0.05) * (1.0 - ease((u - 0.985) / 0.015));
        let pan = 0.8 * (turn * TAU).sin();
        for c in 0..2 {
            let v = src[c][k] * (1.0 - x) + src[c][k + 1] * x;
            let v = f[c][0].run(v, cut, 0.8)[0];
            out[c][i] = f[c][1].run(v, cut, 0.8)[0] * g * if c == 0 { 1.0 - pan } else { 1.0 + pan };
        }
    }
    let [a, b] = out;
    insert(l, r, 110.1, a, b, -18.5);
}

pub fn render(path: &str, jobs: Vec<Job>, sea: Bus, n: usize, span: (f32, f32), clock: std::time::Instant) {
    let mut dry = Bus::new(n);
    let mut send: [Bus; 3] = core::array::from_fn(|_| Bus::new(n));
    let mut sea = Some(sea);
    let solo: Vec<String> = std::env::var("SOLO").map(|s| s.split(',').map(String::from).collect()).unwrap_or_default();
    for (on, target, wet) in MIX {
        if !solo.is_empty() && !solo.contains(&format!("{on:?}")) {
            continue;
        }
        let mut bus = if on == On::Sea { sea.take().unwrap() } else { Bus::new(n) };
        let mine: Vec<&Job> = jobs.iter().filter(|j| j.0 == on).collect();
        for set in mine.chunks(64) {
            let clips = par(set.to_vec(), |_, j| (j.1, (j.2)()));
            for (at, mut c) in clips {
                if let Some((stop, fade)) = STOPS.iter().find(|s| s.0 > at + 0.002) {
                    let (a, k) = (len(stop - at), len(*fade));
                    if c.l.len() > a + k {
                        c.l.truncate(a + k);
                        c.r.truncate(a + k);
                        for i in 0..k {
                            let g = 1.0 - ease(i as f32 / k as f32);
                            c.l[a + i] *= g;
                            c.r[a + i] *= g;
                        }
                    }
                }
                bus.add(at, &c);
            }
        }
        let (now, _) = loudness(&bus.l, &bus.r);
        if !now.is_finite() || now < -80.0 {
            continue;
        }
        let g = 10f32.powf((target - now) / 20.0);
        let mut f = [[Svf::default(); 2]; 2];
        let mut dc = [0f32; 2];
        for i in (0..n).step_by(32) {
            let t = i as f32 / SR;
            let k = ride(on, t) * duck(on, t) * g;
            let cut = muffle(on, t);
            let w = room(t).map(|x| x * wet);
            for q in i..(i + 32).min(n) {
                let mut x = [bus.l[q] * k, bus.r[q] * k];
                if on == On::Chip {
                    for (x, d) in x.iter_mut().zip(&mut dc) {
                        *d += (*x - *d) * 0.004;
                        *x -= *d;
                    }
                }
                if cut < 19000.0 {
                    for (x, f) in x.iter_mut().zip(&mut f) {
                        let y = f[0].run(*x, cut, 0.7)[0];
                        *x = f[1].run(y, cut, 0.7)[0];
                    }
                }
                dry.l[q] += x[0];
                dry.r[q] += x[1];
                for (s, w) in send.iter_mut().zip(w) {
                    if w > 0.0 {
                        s.l[q] += x[0] * w;
                        s.r[q] += x[1] * w;
                    }
                }
            }
        }
        if let Ok(w) = std::env::var("SCENE") {
            let w: Vec<usize> = w.split(',').map(|v| len(v.parse().unwrap())).collect();
            let v: Vec<String> = w
                .windows(2)
                .map(|w| {
                    let part =
                        |x: &[f32]| (w[0]..w[1]).map(|i| x[i] * g * ride(on, i as f32 / SR)).collect::<Vec<f32>>();
                    let (now, _) = loudness(&part(&bus.l), &part(&bus.r));
                    if now.is_finite() && now > -60.0 { format!("{now:6.0}") } else { "     .".into() }
                })
                .collect();
            eprintln!("{:8}{}", format!("{on:?}"), v.join(""));
        } else {
            eprint!("{on:?} {}n {now:.1} | ", mine.len());
        }
    }
    eprintln!("\nplayed {:.1?}", clock.elapsed());
    let (mut l, mut r) = (dry.l, dry.r);
    wash(&mut l, &mut r, send);
    eprintln!("rooms {:.1?}", clock.elapsed());
    crush(&mut l, &mut r);
    if solo.is_empty() {
        level(&mut l, &mut r);
        rewind(&mut l, &mut r);
        freeze(&mut l, &mut r);
        swallow(&mut l, &mut r);
    }
    for x in [&mut l, &mut r] {
        let (mut s, mut air) = (Svf::default(), Svf::default());
        for v in x.iter_mut() {
            *v = s.run(*v, 25.0, 0.707)[2];
            let high = air.run(*v, 3600.0, 0.6)[2];
            *v += high * 0.32;
        }
    }
    let mut env = 0f32;
    for i in 0..n {
        let e = l[i] * l[i] + r[i] * r[i];
        env += (e - env) * if e > env { 0.0010 } else { 0.00008 };
        let db = 10.0 * env.max(1e-9).log10();
        let g = 10f32.powf(-((db + 10.0).max(0.0) * 0.35) / 20.0);
        l[i] *= g;
        r[i] *= g;
    }
    let (now, _) = loudness(&l, &r);
    let g = 10f32.powf((-15.0 - now) / 20.0);
    for i in 0..n {
        let k = g * (1.0 - ease((i as f32 / SR - (END - 0.45)) / 0.42));
        l[i] *= k;
        r[i] *= k;
    }
    limit(&mut l, &mut r, 0.86);
    let (now, short) = loudness(&l, &r);
    eprintln!("master {now:.1} LUFS {:.1?}", clock.elapsed());
    for t in span.0 as usize..span.1 as usize {
        let e = short[(t * 10).min(short.len() - 1)..(t * 10 + 10).min(short.len())]
            .iter()
            .map(|d| 10f32.powf(d / 10.0))
            .sum::<f32>()
            / 10.0;
        eprint!("{t}:{:.0} ", 10.0 * e.max(1e-9).log10());
    }
    eprintln!();
    let (a, b) = (len(span.0), len(span.1).min(n));
    wav(path, &l[a..b], &r[a..b]);
}
