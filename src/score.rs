use crate::scene::{hash, sm};
use crate::synth::*;
use crate::tone::*;
use crate::*;
use std::f32::consts::TAU;

pub const END: f32 = 148.0;
const M: [f32; 6] = [-5.0, 2.0, 4.0, 7.0, 4.0, 2.0];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum On {
    Wood,
    Thump,
    Bow,
    Pluck,
    Choir,
    Horn,
    Brass,
    Piano,
    Bell,
    Comb,
    Organ,
    Pad,
    Arp,
    Lead,
    Bass,
    Kick,
    Snare,
    Hat,
    Chip,
    Taiko,
    Metal,
    Sub,
    Keys,
    Plop,
    Sung,
    Whale,
    Foley,
    Blast,
    Tick,
    Rattle,
    Sea,
    Air,
}
use On::*;

pub const MIX: [(On, f32, f32); 32] = [
    (Wood, -18.0, 0.22),
    (Thump, -19.0, 0.06),
    (Bow, -20.0, 0.38),
    (Pluck, -24.0, 0.30),
    (Choir, -22.0, 0.55),
    (Horn, -21.5, 0.45),
    (Brass, -22.0, 0.40),
    (Piano, -20.0, 0.34),
    (Bell, -26.0, 0.55),
    (Comb, -20.0, 0.30),
    (Organ, -17.0, 0.45),
    (Pad, -22.0, 0.35),
    (Arp, -24.0, 0.30),
    (Lead, -19.5, 0.30),
    (Bass, -18.5, 0.04),
    (Kick, -17.5, 0.03),
    (Snare, -20.0, 0.18),
    (Hat, -28.0, 0.08),
    (Chip, -17.0, 0.0),
    (Taiko, -18.0, 0.30),
    (Metal, -25.0, 0.30),
    (Sub, -20.0, 0.0),
    (Keys, -21.5, 0.22),
    (Plop, -19.0, 0.35),
    (Sung, -19.0, 0.15),
    (Whale, -18.0, 0.60),
    (Foley, -19.0, 0.25),
    (Blast, -16.5, 0.35),
    (Tick, -22.0, 0.22),
    (Rattle, -19.0, 0.22),
    (Sea, -24.0, 0.05),
    (Air, -24.0, 0.15),
];

type Job = (On, f32, Box<dyn Fn() -> Clip + Send + Sync>);

struct Bodies {
    violin: Vec<Body>,
    viola: Vec<Body>,
    cello: Vec<Body>,
    bass: Vec<Body>,
    horn: Body,
    brass: Body,
    ah: [Body; 2],
    oo: [Body; 2],
}

pub fn midi(s: &str) -> f32 {
    let b = s.as_bytes();
    let base = [9, 11, 0, 2, 4, 5, 7][(b[0] - b'A') as usize];
    let (shift, i) = match b[1] {
        b'#' => (1, 2),
        b'b' => (-1, 2),
        _ => (0, 1),
    };
    let oct: i32 = s[i..].parse().unwrap();
    ((oct + 1) * 12 + base + shift) as f32
}

fn notes(s: &str) -> Vec<f32> {
    s.split_whitespace().map(midi).collect()
}

fn tune(from: f32, s: &str) -> Vec<(f32, f32, f32)> {
    let mut t = from;
    let mut v = vec![];
    for w in s.split_whitespace().filter(|w| *w != "|") {
        let (n, d) = w.split_once(':').unwrap();
        let d = d.parse::<f32>().unwrap() * 0.5;
        if n != "-" {
            v.push((t, d, midi(n)));
        }
        t += d;
    }
    v
}

fn lin(p: &[(f32, f32)], t: f32) -> f32 {
    match p.iter().position(|k| k.0 > t) {
        None => p[p.len() - 1].1,
        Some(0) => p[0].1,
        Some(i) => {
            let (a, b) = (p[i - 1], p[i]);
            a.1 + (b.1 - a.1) * (t - a.0) / (b.0 - a.0)
        }
    }
}

struct Chord {
    t: f32,
    d: f32,
    low: f32,
    pad: Vec<f32>,
}

fn chords(s: &str) -> Vec<Chord> {
    s.lines()
        .map(|l| {
            let mut p = l.split('|');
            let head: Vec<f32> = p.next().unwrap().split_whitespace().map(|x| x.parse().unwrap()).collect();
            Chord { t: head[0], d: head[1], low: midi(p.next().unwrap().trim()), pad: notes(p.next().unwrap()) }
        })
        .collect()
}

#[derive(Clone, Copy)]
struct Desk {
    kind: u8,
    players: usize,
    pan: f32,
    spread: f32,
}

const FIRST: Desk = Desk { kind: 0, players: 8, pan: -0.42, spread: 0.34 };
const SECOND: Desk = Desk { kind: 0, players: 5, pan: -0.08, spread: 0.36 };
const VIOLA: Desk = Desk { kind: 1, players: 5, pan: 0.24, spread: 0.26 };
const CELLO: Desk = Desk { kind: 2, players: 5, pan: 0.40, spread: 0.24 };
const BASSO: Desk = Desk { kind: 3, players: 3, pan: 0.16, spread: 0.12 };

const PADS: Patch = Patch {
    saws: 7,
    wide: 17.0,
    pulse: 0.0,
    sub: 0.0,
    base: 700.0,
    env: 1500.0,
    fall: 0.7,
    q: 0.7,
    amp: [0.05, 0.8, 0.75, 0.35],
    drive: 1.0,
    vib: 0.0,
};
const ARPS: Patch = Patch {
    saws: 2,
    wide: 7.0,
    pulse: 0.7,
    sub: 0.0,
    base: 500.0,
    env: 4200.0,
    fall: 0.070,
    q: 1.6,
    amp: [0.002, 0.10, 0.18, 0.09],
    drive: 1.2,
    vib: 0.0,
};
const BASE: Patch = Patch {
    saws: 2,
    wide: 9.0,
    pulse: 0.5,
    sub: 0.8,
    base: 150.0,
    env: 1900.0,
    fall: 0.085,
    q: 1.3,
    amp: [0.002, 0.16, 0.55, 0.04],
    drive: 2.2,
    vib: 0.0,
};
const LEADS: Patch = Patch {
    saws: 5,
    wide: 11.0,
    pulse: 0.55,
    sub: 0.0,
    base: 2300.0,
    env: 2600.0,
    fall: 0.30,
    q: 0.9,
    amp: [0.008, 0.35, 0.72, 0.14],
    drive: 1.5,
    vib: 0.16,
};

struct Band {
    jobs: Vec<Job>,
    b: &'static Bodies,
    seed: u64,
}

impl Band {
    fn seed(&mut self) -> u64 {
        self.seed += 1;
        self.seed * 7919
    }

    fn put(&mut self, on: On, t: f32, f: impl Fn() -> Clip + Send + Sync + 'static) {
        self.jobs.push((on, t, Box::new(f)));
    }

    fn mono(&mut self, on: On, t: f32, pan: f32, gain: f32, f: impl Fn() -> Vec<f32> + Send + Sync + 'static) {
        self.put(on, t, move || {
            let mut c = Clip::default();
            c.seat(&f(), pan, gain, 0.0);
            c
        });
    }

    fn bow(&mut self, desk: Desk, t: f32, dur: f32, m: f32, vel: f32, attack: f32, release: f32) {
        let (bodies, seed) = (self.b, self.seed());
        self.put(Bow, t, move || {
            let mut c = Clip::default();
            let mut r = Rng::new(seed);
            let k = desk.kind as usize;
            for i in 0..desk.players {
                let set = [&bodies.violin, &bodies.viola, &bodies.cello, &bodies.bass][k];
                let (depth, rate) = [(21.0, 5.7), (19.0, 5.4), (15.0, 5.1), (5.0, 4.6)][k];
                let short = dur < 0.3;
                let x = sustain(&Voice {
                    midi: m,
                    dur: dur * (1.0 + 0.03 * r.both()),
                    attack: attack * (1.0 + 0.3 * r.both()),
                    release: release * (1.0 + 0.2 * r.both()),
                    body: &set[i % set.len()],
                    tilt: 0.95,
                    cut: 2300.0 + 6400.0 * vel * vel + hz(m),
                    vib: [rate, if short { 0.0 } else { depth * (0.5 + 0.6 * vel) }, 0.18 + 0.12 * r.unit()],
                    wander: 7.0,
                    swell: if short { 0.0 } else { 0.14 },
                    breath: 0.35,
                    scoop: if short { 0.0 } else { 12.0 * r.unit() },
                    seed: r.next(),
                });
                let pan = desk.pan + desk.spread * (2.0 * (i as f32 + 0.5) / desk.players as f32 - 1.0);
                c.seat(
                    &x,
                    pan,
                    vel * (0.8 + 0.4 * r.unit()) / (desk.players as f32).sqrt(),
                    r.unit() * if short { 0.010 } else { 0.026 },
                );
            }
            c
        });
    }

    fn sing(&mut self, open: bool, t: f32, dur: f32, m: f32, vel: f32) {
        let (bodies, seed) = (self.b, self.seed());
        self.put(Choir, t, move || {
            let mut c = Clip::default();
            let mut r = Rng::new(seed);
            let men = (m < 57.0) as usize;
            for i in 0..10 {
                let x = sustain(&Voice {
                    midi: m,
                    dur,
                    attack: (0.20 + 0.10 * r.unit()) * (1.3 - 0.5 * vel),
                    release: 0.34,
                    body: if open { &bodies.ah[men] } else { &bodies.oo[men] },
                    tilt: 1.05,
                    cut: 3000.0 + 6000.0 * vel,
                    vib: [5.3, 24.0, 0.30 + 0.2 * r.unit()],
                    wander: 11.0,
                    swell: 0.16,
                    breath: 0.7,
                    scoop: 34.0 * r.unit(),
                    seed: r.next(),
                });
                c.seat(
                    &x,
                    -0.78 + 1.56 * (i as f32 + 0.5) / 10.0,
                    vel * (0.7 + 0.5 * r.unit()) * 0.32,
                    r.unit() * 0.035,
                );
            }
            c
        });
    }

    fn blow(&mut self, on: On, t: f32, dur: f32, m: f32, vel: f32) {
        let (bodies, seed) = (self.b, self.seed());
        self.put(on, t, move || {
            let mut c = Clip::default();
            let mut r = Rng::new(seed);
            let high = on == Brass;
            for i in 0..if high { 3 } else { 5 } {
                let x = sustain(&Voice {
                    midi: m,
                    dur,
                    attack: if high { 0.035 } else { 0.075 } + 0.02 * r.unit(),
                    release: if high { 0.10 } else { 0.20 },
                    body: if high { &bodies.brass } else { &bodies.horn },
                    tilt: if high { 0.42 } else { 0.55 },
                    cut: if high { 1100.0 + 5200.0 * vel * vel } else { 640.0 + 3000.0 * vel * vel },
                    vib: [4.8, if high { 9.0 } else { 3.0 }, 0.4],
                    wander: 5.0,
                    swell: 0.10,
                    breath: 0.12,
                    scoop: 26.0 * r.unit(),
                    seed: r.next(),
                });
                c.seat(
                    &x,
                    if high { 0.10 + 0.22 * i as f32 } else { -0.40 + 0.16 * i as f32 },
                    vel * 0.45,
                    r.unit() * 0.016,
                );
            }
            c
        });
    }

    fn piano(&mut self, t: f32, m: f32, vel: f32, hold: f32) {
        let seed = self.seed();
        self.put(Piano, t, move || {
            let mut c = Clip::default();
            let pan = ((m - 66.0) / 70.0).clamp(-0.4, 0.4);
            c.seat(&piano(m, vel, hold, seed), pan - 0.26, 0.72, 0.0);
            c.seat(&piano(m, vel, hold, seed ^ 0xABCD), pan + 0.26, 0.72, 0.0);
            c
        });
    }

    fn harp(&mut self, t: f32, m: f32, vel: f32, hold: f32, pan: f32) {
        let seed = self.seed();
        self.mono(Pluck, t, pan, 1.0, move || pluck(m, vel, hold, seed));
    }

    fn bell(&mut self, t: f32, m: f32, vel: f32, pan: f32) {
        let seed = self.seed();
        self.mono(Bell, t, pan, 1.0, move || chime(m, vel, seed));
    }

    fn wood(&mut self, t: f32, m: f32, vel: f32, pan: f32) {
        let seed = self.seed();
        self.mono(Wood, t, pan, 1.0, move || wood(m, vel, seed));
    }

    fn comb(&mut self, t: f32, m: f32, vel: f32) {
        let seed = self.seed();
        self.mono(Comb, t, ((m - 78.0) / 30.0).clamp(-0.5, 0.5), 1.0, move || comb(m, vel, seed));
    }

    fn play(&mut self, on: On, p: Patch, t: f32, dur: f32, m: f32, from: f32, vel: f32, open: f32) {
        let seed = self.seed();
        self.put(on, t, move || synth(&p, m, from, dur, vel, open, seed));
    }

    fn arp(&mut self, t: f32, dur: f32, m: f32, vel: f32, open: f32, pan: f32) {
        let seed = self.seed();
        self.put(Arp, t, move || {
            let x = synth(&ARPS, m, m, dur, vel, open, seed);
            let y: Vec<f32> = x.l.iter().zip(&x.r).map(|(a, b)| a + b).collect();
            let mut c = Clip::default();
            for (k, g) in [1.0f32, 0.38, 0.20, 0.10].into_iter().enumerate() {
                c.seat(&y, if k % 2 == 0 { pan } else { -pan }, g * 0.7, 0.375 * k as f32);
            }
            c
        });
    }

    fn lead(&mut self, line: &[(f32, f32, f32)], vel: f32, open: f32, echo: f32) {
        let mut from = line[0].2;
        for &(t, d, m) in line {
            let (seed, f) = (self.seed(), from);
            self.put(Lead, t, move || {
                let x = synth(&LEADS, m, f, d * 0.94, vel, open, seed);
                let mut c = x.clone();
                for (k, g) in [0.34f32, 0.16, 0.07].into_iter().enumerate() {
                    let side = if k % 2 == 0 { -0.8 } else { 0.8 };
                    let y: Vec<f32> = x.l.iter().zip(&x.r).map(|(a, b)| (a + b) * 0.7).collect();
                    c.seat(&y, side, g * echo, 0.375 * (k + 1) as f32);
                }
                c
            });
            from = m;
        }
    }

    fn kick(&mut self, t: f32, vel: f32) {
        let seed = self.seed();
        self.mono(Kick, t, 0.0, 1.0, move || kick(vel, 47.0, 0.17, seed));
    }

    fn snare(&mut self, t: f32, vel: f32, gate: f32) {
        let seed = self.seed();
        self.put(Snare, t, move || snare(vel, gate, seed));
    }

    fn clap(&mut self, t: f32, vel: f32) {
        let seed = self.seed();
        self.put(Snare, t, move || clap(vel, seed));
    }

    fn hat(&mut self, t: f32, vel: f32, life: f32) {
        let seed = self.seed();
        self.mono(Hat, t, 0.28, 1.0, move || hat(vel, life, seed));
    }

    fn taiko(&mut self, t: f32, kind: u8, vel: f32) {
        let seed = self.seed();
        self.put(Taiko, t, move || {
            let mut c = Clip::default();
            match kind {
                0 => {
                    c.seat(&drum(54.0, vel, 0.62, 0.7, seed), -0.05, 1.15, 0.0);
                    c.seat(&drum(61.0, vel, 0.50, 0.9, seed ^ 3), 0.12, 0.55, 0.006);
                }
                1 => c.seat(&drum(92.0, vel, 0.34, 1.0, seed), 0.30, 0.62, 0.0),
                2 => c.seat(&drum(150.0, vel, 0.20, 1.0, seed), -0.36, 0.5, 0.0),
                _ => {
                    let mut x = burst(0.12, 1750.0, 5.0, 0.016, seed);
                    blend(&mut x, &burst(0.12, 2900.0, 6.0, 0.010, seed ^ 1), 0.7);
                    c.seat(&x, 0.46, 0.55 * vel, 0.0);
                }
            }
            c
        });
    }

    fn crash(&mut self, peak: f32, rise: f32, fall: f32, vel: f32) {
        let seed = self.seed();
        self.put(Metal, peak - rise, move || cymbal(rise.max(0.004), fall, vel, seed));
    }

    fn sub(&mut self, t: f32, dur: f32, m: f32, vel: f32) {
        self.mono(Sub, t, 0.0, vel, move || {
            glide(dur + 0.12, &[1.0, 0.18], move |_| m, move |u| 0.32 * ease(u / 0.02) * (1.0 - ease((u - dur) / 0.10)))
        });
    }

    fn boom(&mut self, t: f32, size: f32, pan: f32, vel: f32) {
        let seed = self.seed();
        self.put(Blast, t, move || {
            let b = boom(size, seed);
            let mut c = Clip::default();
            c.seat(&b.l, (pan - 0.5).max(-1.0), vel, 0.0);
            c.seat(&b.r, (pan + 0.5).min(1.0), vel, 0.0);
            c
        });
    }

    fn rush(
        &mut self,
        on: On,
        t: f32,
        dur: f32,
        vel: f32,
        pan: [f32; 2],
        f: impl Fn(f32) -> [f32; 3] + Send + Sync + Copy + 'static,
    ) {
        let seed = self.seed();
        self.put(on, t, move || {
            let (a, b) = (noise(dur, seed, f), noise(dur, seed ^ 99, f));
            let mut c = Clip { l: a, r: b };
            for i in 0..c.l.len() {
                let u = i as f32 / c.l.len() as f32;
                let p = pan[0] + (pan[1] - pan[0]) * u;
                c.l[i] *= (1.0 - p).min(1.0) * vel;
                c.r[i] *= (1.0 + p).min(1.0) * vel;
            }
            c
        });
    }

    fn fall(&mut self, t: f32) {
        self.mono(Foley, t, 0.0, 0.16, || {
            glide(
                0.64,
                &[1.0, 0.10, 0.03],
                |u| 93.0 - 26.0 * (u / 0.64).powi(2),
                |u| ease(u / 0.05) * (0.35 + 0.65 * u / 0.64) * (1.0 - ease((u - 0.62) / 0.018)),
            )
        });
    }
}

fn pentatonic(k: i32) -> f32 {
    let set = [0.0, 2.0, 4.0, 7.0, 9.0];
    set[k.rem_euclid(5) as usize] + 12.0 * k.div_euclid(5) as f32
}

fn opening(b: &mut Band) {
    b.mono(Foley, 0.5, 0.0, 0.5, || {
        glide(0.22, &[1.0, 0.12], |u| 71.0 + 12.0 * (u / 0.045).min(1.0), |u| ease(u / 0.003) * (-u / 0.045).exp())
    });
    b.fall(1.36);
    let mut r = Rng::new(3);
    for k in 0..=17usize {
        let t = balls::beat(k);
        let oct = [0.0, 12.0, 24.0, 12.0][(k / 6).min(3)];
        let lead = 72.0 + M[k % 6] + if k < 12 { oct } else { 12.0 };
        let loud = 0.62 + 0.02 * k as f32;
        b.wood(t, lead, loud, 0.0);
        if k >= 2 {
            b.wood(t, lead - 12.0, loud * 0.7, -0.1);
        }
        if k >= 6 {
            b.bell(t, lead + 12.0, 0.30 + 0.02 * k as f32, 0.2);
        }
        let many = (1usize << k.min(6)) - 1;
        for _ in 0..many {
            let mid = 5.0 + 0.62 * k as f32;
            let m = 48.0 + pentatonic((mid + 5.5 * r.both()) as i32);
            let late = r.unit().powi(2) * (0.012 + 0.0065 * k as f32);
            b.wood(
                t + late,
                m,
                0.95 / (many as f32).powf(0.36) * (0.5 + 0.5 * r.unit()),
                0.9 * r.both() * (k as f32 / 6.0).min(1.0),
            );
        }
        let (heavy, seed) = (0.95 - 0.015 * k as f32, r.next());
        b.mono(Thump, t, 0.0, heavy, move || kick(0.9, 50.0 + 1.2 * k as f32, 0.13 - 0.003 * k as f32, seed));
        if k >= 9 {
            let v = 0.10 + 0.045 * (k - 9) as f32;
            b.rush(Foley, t, 0.24, v, [0.0, 0.0], |u| [ease(u / 0.002) * (-u / 0.05).exp(), 4200.0, 0.6]);
        }
    }
    for (t, d, low, pad) in [
        (4.0, 1.0, "A2", "A3 C4 E4"),
        (5.0, 1.0, "F2", "A3 C4 E4"),
        (6.0, 1.0, "G2", "B3 D4 G4"),
        (7.0, 1.32, "G2", "C4 D4 G4 A4"),
    ] {
        let v = 0.30 + 0.13 * (t - 4.0);
        for m in notes(pad) {
            b.bow(if m < 60.0 { VIOLA } else { SECOND }, t, d, m, v, 0.12, 0.12);
        }
        for i in 0..(d * 4.0) as usize {
            b.bow(CELLO, t + 0.25 * i as f32, 0.16, midi(low), v + 0.12, 0.02, 0.06);
            b.sub(t + 0.25 * i as f32, 0.17, midi(low) - 12.0, v);
        }
    }
    b.crash(8.32, 2.3, 0.20, 0.62);
    b.rush(Air, 5.6, 2.85, 0.55, [0.0, 0.0], |u| {
        [(u / 2.7).powi(3) * (1.0 - ease((u - 2.66) / 0.16)), 500.0 + 5200.0 * (u / 2.7).powi(2), 0.7]
    });
}

fn sunset(b: &mut Band) {
    for (t, d, set, v) in [
        (8.30, 2.25, "F2 C3 A3 E4 G4 C5", 0.42),
        (10.5, 1.65, "G2 D3 B3 D4 A4 B4", 0.40),
        (12.0, 2.5, "A2 E3 C4 E4 B4", 0.42),
    ] {
        for (i, m) in notes(set).into_iter().enumerate() {
            b.bow([CELLO, CELLO, VIOLA, SECOND, FIRST, FIRST][i], t, d, m, v, 0.30, 0.45);
        }
        b.sub(t, d, notes(set)[0], 0.35);
    }
    for (i, m) in notes("F3 C4 E4 G4 A4 C5 E5 G5 C6").into_iter().enumerate() {
        b.harp(8.42 + 0.055 * i as f32, m, 0.42 + 0.02 * i as f32, 2.4, -0.4 + 0.1 * i as f32);
    }
    for (t, m, v) in [(9.5, "G5", 0.42), (10.0, "E5", 0.40), (10.5, "D5", 0.42), (11.25, "B4", 0.26)] {
        b.piano(t, midi(m), v, 1.6);
        b.piano(t, midi(m) - 12.0, v * 0.6, 1.6);
    }
    b.rush(Foley, 8.98, 1.7, 1.25, [-0.25, -0.05], |u| {
        [
            ease(u / 0.035) * (0.85 * (-u / 0.26).exp() + 0.15 * (-u / 0.6).exp()),
            900.0 + 1300.0 * (-u / 0.12).exp(),
            0.55,
        ]
    });
    b.mono(Foley, 8.98, -0.15, 0.10, || {
        glide(0.7, &[1.0, 0.5, 0.35, 0.2], |u| 52.0 - 9.0 * u, |u| ease(u / 0.03) * (-u / 0.16).exp())
    });
    b.rush(Foley, 9.45, 1.5, 0.35, [-0.1, 0.1], |u| [ease(u / 0.25) * (-u / 0.45).exp(), 3400.0 - 1200.0 * u, 0.6]);
    let s = b.seed();
    b.put(Foley, 9.62, move || fizz(70, 1.1, 700.0, 3200.0, 0.045, s));
    let s = b.seed();
    b.put(Foley, 10.92, move || splash(0.28, s));
    b.mono(Lead, 10.8, 0.0, 0.42, || {
        glide(
            1.22,
            &[1.0, 0.22, 0.10, 0.05],
            |u| {
                lin(&[(0.0, 71.0), (0.30, 79.0), (0.42, 79.0), (0.60, 76.0), (1.2, 45.0)], u)
                    + 0.18 * (TAU * 6.0 * u).sin()
            },
            |u| 0.30 * ease(u / 0.06) * (1.0 - ease((u - 1.12) / 0.08)),
        )
    });
    for (k, s) in sea::SKIPS.iter().enumerate() {
        let near = k as f32 / 4.0;
        let (pan, seed) = ((s[1] / 60.0).clamp(-0.5, 0.5), b.seed());
        b.put(Foley, s[0], move || {
            let x = splash(0.32 + 0.85 * near * near + 0.2 * near, seed);
            let mut c = Clip::default();
            c.seat(&x.l, pan - 0.45, 0.62 + 0.45 * near, 0.0);
            c.seat(&x.r, pan + 0.45, 0.62 + 0.45 * near, 0.0);
            c
        });
        let m = 72.0 + M[k];
        b.wood(s[0], m, 0.80 + 0.15 * near, pan);
        b.wood(s[0], m - 12.0, 0.75, pan);
        b.bell(s[0], m + 12.0, 0.50, pan);
        b.taiko(s[0], 0, 0.40 + 0.45 * near);
    }
    for i in 0..16 {
        let t = 12.0 + 0.125 * i as f32;
        let v = 0.24 + 0.034 * i as f32 + if i % 4 == 0 { 0.12 } else { 0.0 };
        b.bow(CELLO, t, 0.085, midi(["A2", "A2", "E3", "A2"][i % 4]), v, 0.012, 0.05);
        b.bow(VIOLA, t, 0.085, midi(["E4", "C4", "E4", "B3"][i % 4]), v * 0.8, 0.012, 0.05);
    }
}

fn underwater(b: &mut Band) {
    let s = b.seed();
    b.put(Foley, 14.05, move || splash(1.9, s));
    let s = b.seed();
    b.put(Foley, 14.15, move || fizz(150, 1.9, 160.0, 1500.0, 0.20, s));
    b.rush(Foley, 14.05, 2.4, 1.5, [0.3, -0.3], |u| {
        [ease(u / 0.10) * (-u / 0.55).exp(), 110.0 + 420.0 * (-u / 0.35).exp(), 0.6]
    });
    b.wood(14.5, 72.0 + M[5], 0.9, 0.0);
    b.bell(14.5, 84.0 + M[5], 0.55, 0.0);
    for (t, d, set, v) in [(14.3, 2.3, "A2 E3 C4 E4 B4", 0.46), (16.5, 2.05, "F2 C3 A3 E4 B4", 0.50)] {
        for m in notes(set) {
            b.sing(false, t, d, m, v);
        }
        for (i, m) in notes(set).into_iter().enumerate().take(3) {
            b.bow([BASSO, CELLO, VIOLA][i], t, d, m, 0.34, 0.5, 0.6);
        }
        b.sub(t, d, notes(set)[0] - 12.0, 0.55);
    }
    for (i, m) in notes("E6 B5 A5 C6 E6 G6 A6 E6 B6 A6 E6 G6 C7 B6 E7 B6").into_iter().enumerate() {
        let t = 14.75 + 0.25 * i as f32;
        if t < 18.4 {
            b.bell(t, m, 0.32 + 0.016 * i as f32, 0.8 * (t * 2.4).sin());
        }
    }
    b.put(Air, 14.7, || {
        let run = |side: f32, seed: u64| {
            noise(4.05, seed, move |u| {
                let t = 14.7 + u;
                let a = TAU * (0.42 * u + 0.05 * u * u);
                let near = 0.5 + 0.5 * (a + side * 0.9).cos();
                [
                    0.42 * sm(14.7, 17.2, t)
                        * near
                        * near
                        * (0.6 + 0.4 * (t * 47.0).sin() * (t * 31.0).sin())
                        * (1.0 - sm(18.5, 18.72, t)),
                    5200.0 + 1500.0 * near,
                    0.9,
                ]
            })
        };
        Clip { l: run(-1.0, 71), r: run(1.0, 72) }
    });
    b.rush(Foley, 18.44, 0.95, 1.15, [0.0, 0.0], |u| {
        [ease(u / 0.05) * (-u / 0.20).exp(), 1500.0 + 4200.0 * (u / 0.25).min(1.0), 0.8]
    });
    for (i, m) in notes("E5 F5 A5 B5 C6").into_iter().enumerate() {
        b.bow(FIRST, 18.5 + 0.012 * i as f32, 0.10, m, 0.85, 0.008, 0.10);
    }
    for i in 0..24 {
        let t = 18.75 + 0.115 * i as f32;
        let v = 0.10 + 0.034 * i as f32;
        b.bow(CELLO, t, 0.09, midi("A2") + 0.5 * (i / 8) as f32 * 2.0, v, 0.02, 0.06);
        b.bow(BASSO, t, 0.09, midi("A1") + (i / 8) as f32, v, 0.02, 0.06);
        if i > 8 {
            b.bow(SECOND, t, 0.08, midi(["E5", "F5"][i % 2]) + (i / 8) as f32, v * 0.55, 0.012, 0.05);
        }
    }
    for (t, v) in [
        (19.5, 0.34),
        (19.66, 0.22),
        (20.0, 0.48),
        (20.16, 0.30),
        (20.5, 0.62),
        (20.66, 0.40),
        (21.0, 0.78),
        (21.16, 0.52),
        (21.25, 0.62),
        (21.375, 0.74),
    ] {
        b.taiko(t, 0, v);
    }
    b.mono(Sub, 18.9, 0.0, 0.8, || {
        glide(
            2.6,
            &[1.0, 0.35, 0.12],
            |u| 27.0 + 6.5 * (u / 2.6).powi(2),
            |u| 0.42 * (u / 2.5).powf(1.5).min(1.0) * (1.0 - ease((u - 2.55) / 0.04)),
        )
    });
    let call = |points: &'static [(f32, f32)], amps: &'static [(f32, f32)], dur: f32, seed: u64| {
        move || {
            let mut r = Rng::new(seed);
            let k = r.unit() * 6.0;
            let tones: Vec<f32> = (1..=14)
                .map(|h| {
                    let f = h as f32;
                    (0.9 / f.powf(0.75))
                        * (0.35 + (-((f - 3.0) / 1.6).powi(2)).exp() + 0.5 * (-((f - 8.0) / 2.0).powi(2)).exp())
                })
                .collect();
            glide(
                dur,
                &tones,
                move |u| lin(points, u) + 0.22 * (TAU * 3.1 * u + k).sin(),
                move |u| lin(amps, u) * (0.82 + 0.18 * (TAU * 23.0 * u).sin()) * 0.22,
            )
        }
    };
    b.mono(
        Whale,
        19.0,
        0.10,
        1.0,
        call(
            &[(0.0, 36.0), (0.5, 45.0), (1.1, 52.0), (1.5, 53.5), (2.1, 47.0), (2.5, 38.0)],
            &[(0.0, 0.0), (0.35, 0.7), (1.2, 1.0), (2.0, 0.9), (2.45, 0.0)],
            2.6,
            5,
        ),
    );
    b.mono(
        Whale,
        19.35,
        -0.35,
        0.45,
        call(
            &[(0.0, 55.0), (0.4, 64.0), (0.9, 71.0), (1.3, 66.0), (1.9, 60.0)],
            &[(0.0, 0.0), (0.3, 0.6), (0.9, 0.9), (1.8, 0.0)],
            2.0,
            9,
        ),
    );
    b.mono(
        Whale,
        16.9,
        0.55,
        0.20,
        call(
            &[(0.0, 60.0), (0.5, 69.0), (1.0, 67.0), (1.5, 62.0)],
            &[(0.0, 0.0), (0.3, 0.7), (1.0, 0.8), (1.6, 0.0)],
            1.7,
            13,
        ),
    );
    b.boom(21.5, 1.5, 0.0, 1.0);
    b.taiko(21.5, 0, 1.0);
    b.mono(Sub, 21.5, 0.0, 1.0, || {
        glide(1.3, &[1.0, 0.2], |u| 24.0 + 14.0 * (-u / 0.08).exp(), |u| 0.6 * ease(u / 0.004) * (-u / 0.38).exp())
    });
    let s = b.seed();
    b.put(Foley, 21.5, move || fizz(130, 1.1, 170.0, 1700.0, 0.20, s));
    b.mono(Whale, 21.62, 0.0, 0.42, || {
        glide(
            1.35,
            &[1.0, 0.45, 0.25, 0.12, 0.06],
            |u| 52.0 - 19.0 * ease(u / 1.2),
            |u| 0.30 * ease(u / 0.12) * (1.0 - ease((u - 0.5) / 0.8)),
        )
    });
    for (t, v) in [(22.0, 0.36), (22.15, 0.24), (22.5, 0.22), (22.65, 0.14)] {
        b.mono(Thump, t, 0.0, v, || kick(0.9, 40.0, 0.10, 4));
    }
    b.mono(Bell, 22.25, 0.0, 0.5, || {
        glide(0.76, &[1.0], |_| 88.0, |u| 0.16 * (u / 0.7).powi(2) * (1.0 - ease((u - 0.72) / 0.025)))
    });
}

const NEON: &str = "23.0 2.0|A1|C4 E4 G4 B4
25.0 2.0|F1|E4 G4 A4 C5
27.0 2.0|A1|E4 G4 A4 C5
29.0 2.0|F1|F4 A4 C5 E5
31.0 2.0|C2|E4 G4 C5 D5
33.0 2.0|G1|D4 G4 B4 D5
35.0 2.0|F1|F4 A4 C5 G5
37.0 2.0|G1|G4 B4 D5 F5
39.0 2.25|A1|A4 C#5 E5 B5";

fn neon(b: &mut Band) {
    b.boom(23.0, 1.35, 0.0, 0.9);
    b.crash(23.0, 0.004, 1.7, 0.95);
    b.kick(23.0, 1.0);
    b.mono(Sub, 23.0, 0.0, 0.8, || {
        glide(2.0, &[1.0, 0.3], |u| 33.0 + 12.0 * (-u / 0.05).exp(), |u| 0.5 * ease(u / 0.004) * (-u / 0.8).exp())
    });
    for i in 0..24 {
        let m = 57.0 + [0.0, 3.0, 7.0, 10.0, 12.0, 14.0][i % 6] + 12.0 * (i / 6) as f32;
        b.arp(
            23.02 + 0.0625 * i as f32,
            0.05,
            m,
            0.75 - 0.012 * i as f32,
            0.9 + 0.03 * i as f32,
            (i as f32 / 24.0) * if i % 2 == 0 { 1.0 } else { -1.0 },
        );
    }
    b.rush(Air, 23.0, 5.6, 0.9, [0.0, 0.0], |u| {
        [0.10 + 0.55 * sm(1.0, 4.6, u) * (1.0 - sm(4.9, 5.5, u)), 320.0 + 1500.0 * sm(0.0, 4.8, u), 0.55]
    });
    for c in &chords(NEON) {
        let open =
            lin(&[(23.0, 0.75), (25.0, 0.7), (26.9, 1.3), (27.0, 1.15), (33.0, 1.3), (35.0, 1.5), (39.0, 2.1)], c.t);
        for m in &c.pad {
            b.play(Pad, PADS, c.t, c.d - 0.03, *m, *m, 0.62, open);
            if c.t > 34.0 {
                b.play(Pad, PADS, c.t, c.d - 0.03, *m + 12.0, *m + 12.0, 0.36, open);
            }
        }
        let set: Vec<f32> = c.pad.iter().copied().chain(c.pad.iter().map(|m| m + 12.0)).collect();
        let n = (c.d / 0.125 + 0.5) as usize;
        for i in 0..n {
            let t = c.t + 0.125 * i as f32;
            if t >= 24.5 {
                let k = [0usize, 2, 1, 3, 4, 2, 5, 3, 6, 4, 7, 5, 4, 3, 2, 1][i % 16];
                let v = if i % 4 == 0 { 0.85 } else { 0.62 } * sm(24.0, 26.8, t).max(0.35);
                b.arp(
                    t,
                    0.085,
                    set[k],
                    v,
                    open * lin(&[(24.5, 0.45), (27.0, 1.0), (39.0, 1.2)], t),
                    if i % 2 == 0 { 0.65 } else { -0.65 },
                );
            }
            if (25.0..27.0).contains(&t) && i % 2 == 0 {
                b.play(Bass, BASE, t, 0.20, c.low + 12.0, c.low + 12.0, 0.55 + 0.02 * i as f32, 0.45 + 0.05 * i as f32);
            }
            if t >= 27.0 && t < 39.0 {
                let up = [0.0, 0.0, 12.0, 0.0, 0.0, 12.0, 0.0, 12.0][i % 8];
                let v = [1.0, 0.0, 0.85, 0.8, 0.95, 0.0, 0.85, 0.75][i % 8];
                if v > 0.0 {
                    b.play(Bass, BASE, t, 0.105, c.low + 12.0 + up, c.low + 12.0 + up, v, open * 0.95);
                }
            }
        }
        if c.t < 25.0 || c.t >= 39.0 {
            b.play(Bass, BASE, c.t, c.d - 0.05, c.low + 12.0, c.low + 12.0, 0.95, 0.9);
            b.sub(c.t, c.d - 0.05, c.low + 12.0, 0.8);
        }
    }
    for i in 0..56 {
        let t = 25.0 + 0.25 * i as f32;
        if t < 39.0 {
            b.hat(
                t,
                if i % 2 == 0 { 0.42 } else { 0.72 } * sm(24.6, 27.0, t).max(0.4),
                if i % 2 == 1 && t >= 27.0 { 0.085 } else { 0.026 },
            );
            if t >= 29.0 {
                b.hat(t + 0.125, 0.34, 0.020);
            }
        }
    }
    for i in 0..24 {
        let t = 27.0 + 0.5 * i as f32;
        b.kick(t, 1.0);
        if i % 2 == 1 {
            b.snare(t, 0.95, 1.0);
            b.clap(t, 0.35);
        }
    }
    for (i, t) in [26.5, 26.625, 26.75, 26.8125, 26.875, 26.9375].into_iter().enumerate() {
        b.snare(t, 0.45 + 0.09 * i as f32, 0.0);
    }
    for (i, t) in [32.5, 32.625, 32.75, 32.875, 36.75, 36.875, 38.5, 38.625, 38.75, 38.875].into_iter().enumerate() {
        let m = [180.0, 150.0, 120.0, 95.0, 150.0, 110.0, 190.0, 150.0, 120.0, 90.0][i];
        let seed = b.seed();
        b.mono(Taiko, t, 0.5 - 0.25 * (i % 4) as f32, 0.8, move || drum(m, 0.85, 0.16, 0.5, seed));
    }
    for (t, v) in [(27.0, 0.9), (31.0, 0.55), (35.0, 0.75), (39.0, 1.0)] {
        b.crash(t, 0.004, 1.3, v);
    }
    b.crash(39.0, 1.6, 0.05, 0.6);
    b.lead(&tune(29.0, "G4:1 D5:1 E5:2 | G5:1 E5:1 D5:2 | D5:1 G5:1 A5:1.5 B5:.5"), 0.80, 1.0, 1.0);
    b.lead(&tune(35.0, "C5:1 G5:1 A5:1 C6:1 | B5:1 A5:.5 G5:.5 A5:1 B5:1"), 0.90, 1.2, 1.0);
    b.lead(&tune(39.0, "E5:.5 B5:.5 C#6:.5 E6:.5 C#6:.5 B5:2"), 0.95, 1.4, 1.0);
    b.kick(39.0, 1.0);
    b.boom(39.0, 0.8, 0.0, 0.5);
    b.snare(40.0, 0.95, 1.0);
    b.kick(40.25, 0.8);
    for m in notes("A3 E4 A4 C#5 E5") {
        b.sing(true, 39.0, 2.2, m, 0.62);
    }
    for (i, m) in notes("A5 E6 A6 C#7 E7").into_iter().enumerate() {
        b.bell(39.0 + 0.06 * i as f32, m, 0.6, 0.5 - 0.2 * i as f32);
    }
    let mut r = Rng::new(88);
    for i in 0..13 {
        let t = 28.9 + 0.34 * i as f32 + 0.1 * r.unit();
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        let v = 0.55 + 0.3 * r.unit();
        b.rush(Air, t, 0.62, v, [side * 0.25, side], |u| {
            [(-((u - 0.26) / 0.085).powi(2)).exp(), 1500.0 - 950.0 * sm(0.20, 0.34, u), 0.8]
        });
    }
}

const FIGHT: [(f32, f32, [f32; 3], f32); 5] = [
    (0.0, 2.0, [0.0, 3.0, 7.0], 40.0),
    (2.0, 1.0, [8.0, 12.0, 15.0], 36.0),
    (3.0, 1.0, [10.0, 14.0, 17.0], 38.0),
    (4.0, 1.0, [12.0, 15.0, 19.0], 40.0),
    (5.0, 0.5, [7.0, 11.0, 14.0], 35.0),
];
const FIGHTER: &str =
    "D5:.5 A5:.5 B5:.5 D6:.5 B5:.5 A5:1 G5:.5 | E5:.5 G5:.5 C6:1 D6:.5 C6:.5 A5:1 | B5:.5 A5:.5 G5:.5 A5:.5 B5:1";

fn arcade(b: &mut Band) {
    let on = |b: &mut Band, t: f32, pan: f32, f: Box<dyn Fn() -> Vec<f32> + Send + Sync>| b.mono(Chip, t, pan, 1.0, f);
    for (i, m) in notes("E5 G5 B5 E6 G6 B6 E7").into_iter().enumerate() {
        let d = if i == 6 { 0.5 } else { 0.058 };
        on(
            b,
            41.25 + 0.0585 * i as f32,
            0.0,
            Box::new(move || beep(d, 0.8, |_| m, |_| 0.5, |k| 1.0 - k as f32 / if d > 0.1 { 30.0 } else { 9.0 })),
        );
    }
    for i in 0..3 {
        on(
            b,
            41.75 + 0.375 * i as f32,
            0.0,
            Box::new(move || {
                beep(
                    0.30,
                    0.62,
                    move |k| 50.0 + 5.0 * i as f32 - 0.45 * k as f32 + if k % 4 < 2 { 0.0 } else { 7.0 },
                    |_| 0.25,
                    |k| 1.0 - k as f32 / 22.0,
                )
            }),
        );
        on(
            b,
            41.75 + 0.375 * i as f32,
            0.0,
            Box::new(move || stair(0.26, 0.9, move |k| 40.0 + 5.0 * i as f32 - 0.3 * k as f32)),
        );
    }
    for i in 0..6 {
        on(
            b,
            42.625 + 0.0625 * i as f32,
            0.0,
            Box::new(move || static_(0.055, 0.5 + 0.08 * i as f32, false, |_| 9000.0, |k| 1.0 - k as f32 / 5.0)),
        );
    }
    for part in 0..2 {
        let (from, up) = [(43.0, 0.0), (48.5, 3.0)][part];
        let soft = if part == 0 { 1.0 } else { 0.55 };
        let melody = tune(from, FIGHTER);
        for (n, &(t, d, m)) in melody.iter().enumerate() {
            let m = m + up;
            for (late, v, duty, pan) in [(0.0, 0.72, 0.25, 0.0), (0.1875, 0.24, 0.125, 0.0)] {
                if t + late < 54.0 {
                    let slide = n % 5 == 4;
                    on(
                        b,
                        t + late,
                        pan,
                        Box::new(move || {
                            beep(
                                d * 0.96,
                                v * soft,
                                move |k| {
                                    m + if slide && k < 3 { -1.0 } else { 0.0 }
                                        + if k > 10 { 0.22 * ((k as f32) * 0.62).sin() } else { 0.0 }
                                },
                                move |_| duty,
                                move |k| {
                                    if k < 2 { 1.0 } else { (0.86 - k as f32 / (d * 60.0) * 0.45).max(0.2) }
                                },
                            )
                        }),
                    );
                }
            }
        }
        for (at, d, tri, low) in FIGHT {
            for i in 0..(d * 8.0) as usize {
                let t = from + at + 0.125 * i as f32;
                let v = if i % 2 == 0 { 0.36 } else { 0.24 };
                on(
                    b,
                    t,
                    0.0,
                    Box::new(move || {
                        beep(0.118, v * soft, move |k| 64.0 + up + tri[k % 3], |_| 0.125, |k| 1.0 - k as f32 / 9.0)
                    }),
                );
                if i % 2 == 0 {
                    let hop = [0.0, 0.0, 12.0, 0.0][(i / 2) % 4];
                    on(
                        b,
                        t,
                        0.0,
                        Box::new(move || {
                            stair(0.21, 0.95 * soft, move |k| low + up + hop + if k == 0 { 12.0 } else { 0.0 })
                        }),
                    );
                }
            }
        }
        if part == 0 {
            for i in 0..22 {
                let t = from + 0.25 * i as f32;
                if i % 2 == 0 {
                    on(b, t, 0.0, Box::new(|| stair(0.085, 1.25, |k| 62.0 - 7.0 * k as f32)));
                }
                if i % 4 == 2 {
                    on(
                        b,
                        t,
                        0.0,
                        Box::new(|| {
                            static_(
                                0.17,
                                0.80,
                                false,
                                |k| 14000.0 - 500.0 * k as f32,
                                |k| (1.0 - k as f32 / 10.0).powi(2),
                            )
                        }),
                    );
                } else {
                    on(b, t, 0.0, Box::new(|| static_(0.04, 0.32, false, |_| 44000.0, |k| 1.0 - k as f32 / 3.0)));
                }
                on(b, t + 0.125, 0.0, Box::new(|| static_(0.03, 0.22, false, |_| 44000.0, |k| 1.0 - k as f32 / 2.0)));
            }
        }
    }
    for k in 0..4 {
        on(
            b,
            43.0 + 0.5 * k as f32,
            0.0,
            Box::new(move || {
                beep(
                    0.20,
                    0.42,
                    |k| 92.0 - 2.7 * k as f32,
                    |k| if k % 2 == 0 { 0.5 } else { 0.25 },
                    |k| 1.0 - k as f32 / 12.0,
                )
            }),
        );
    }
    for k in 0..16 {
        on(
            b,
            45.0 + 0.125 * k as f32,
            0.0,
            Box::new(move || {
                beep(0.05, 0.26, move |j| 79.0 + k as f32 + 4.0 * j as f32, |_| 0.5, |k| 1.0 - k as f32 / 4.0)
            }),
        );
    }
    for k in 0..6 {
        on(
            b,
            47.0 + 0.25 * k as f32,
            0.0,
            Box::new(move || {
                beep(
                    0.20,
                    0.36,
                    move |j| 74.0 + 2.0 * k as f32 + if j % 2 == 0 { 0.0 } else { 12.0 },
                    |_| 0.125,
                    |k| 1.0 - k as f32 / 12.0,
                )
            }),
        );
    }
    b.rush(Air, 47.7, 0.85, 1.0, [0.0, 0.0], |u| {
        [(u / 0.8).powi(2) * (1.0 - ease((u - 0.8) / 0.04)), 700.0 + 6000.0 * (u / 0.8).powi(2), 0.7]
    });
    b.crash(48.5, 0.9, 1.6, 0.95);
    b.boom(48.5, 1.2, 0.0, 0.8);
    let melody: Vec<(f32, f32, f32)> = tune(48.5, FIGHTER).iter().map(|(t, d, m)| (*t, *d, m + 3.0)).collect();
    b.lead(&melody, 0.95, 1.5, 0.8);
    for &(t, d, m) in &melody {
        b.bow(FIRST, t, d * 0.9, m, 0.85, 0.03, 0.10);
        b.bow(SECOND, t, d * 0.9, m - 12.0, 0.8, 0.03, 0.10);
        b.blow(Brass, t, d * 0.85, m - 12.0, 0.80);
    }
    for (at, d, tri, low) in FIGHT {
        let t0 = 48.5 + at;
        for x in tri {
            let m = 64.0 + 3.0 + x;
            b.play(Pad, PADS, t0, d - 0.03, m, m, 0.6, 1.7);
            b.sing(true, t0, d - 0.02, m - 12.0, 0.7);
            for i in 0..(d * 2.0) as usize {
                b.blow(Horn, t0 + 0.5 * i as f32, 0.16, m - 12.0, 0.75);
            }
        }
        for i in 0..(d * 8.0) as usize {
            let t = t0 + 0.125 * i as f32;
            let hop = [0.0, 0.0, 12.0, 0.0, 0.0, 12.0, 0.0, 12.0][i % 8];
            b.play(Bass, BASE, t, 0.105, low + 3.0 + hop, low + 3.0 + hop, if i % 2 == 0 { 1.0 } else { 0.78 }, 1.4);
            let m = 64.0 + 3.0 + tri[[0, 1, 2, 1][i % 4]] + 12.0;
            b.bow(VIOLA, t, 0.08, m - 12.0, 0.7, 0.012, 0.05);
            b.arp(t, 0.08, m, 0.6, 1.3, if i % 2 == 0 { 0.7 } else { -0.7 });
        }
    }
    for i in 0..11 {
        let t = 48.5 + 0.5 * i as f32;
        b.kick(t, 1.0);
        b.kick(t + 0.375, 0.6);
        if i % 2 == 1 {
            b.snare(t, 1.0, 1.0);
        }
        b.taiko(t, 0, 0.75);
        b.taiko(t + 0.25, 1, 0.55);
        for k in 0..4 {
            b.hat(t + 0.125 * k as f32, [0.6, 0.35, 0.7, 0.35][k], if k == 2 { 0.07 } else { 0.022 });
        }
        b.boom(t, 0.45, 0.6 * (i as f32 * 2.1).sin(), 0.35);
        b.rush(Foley, t, 0.42, 0.5, [0.0, 0.0], |u| {
            [ease(u / 0.004) * (-u / 0.10).exp(), 5200.0 * (-u / 0.16).exp() + 500.0, 1.6]
        });
    }
    for (i, t) in [53.5, 53.625, 53.75, 53.8125, 53.875, 53.9375].into_iter().enumerate() {
        b.snare(t, 0.6 + 0.07 * i as f32, 0.0);
        b.taiko(t, 2, 0.8);
    }
    b.boom(54.0, 1.7, 0.0, 1.15);
    b.crash(54.0, 0.004, 2.0, 1.0);
    b.kick(54.0, 1.0);
    b.rush(Blast, 54.0, 2.4, 1.0, [0.0, 0.0], |u| {
        [ease(u / 0.002) * (-u / 0.55).exp(), 260.0 + 2600.0 * (-u / 0.22).exp(), 0.5]
    });
    b.mono(Lead, 54.0, 0.0, 0.40, || {
        glide(
            1.1,
            &[1.0, 0.5, 0.33, 0.25, 0.2, 0.16, 0.14],
            |u| 77.0 - 40.0 * (u / 1.0).powf(0.7),
            |u| 0.24 * ease(u / 0.004) * (1.0 - ease((u - 0.3) / 0.75)),
        )
    });
    let mut r = Rng::new(540);
    for i in 0..30 {
        let u = r.unit().powf(1.4);
        let (f, v, pan, seed) = (
            240.0 * (r.unit() * 2.6).exp2(),
            0.55 * (1.0 - 0.6 * u) * (0.4 + 0.6 * r.unit()),
            0.85 * r.both(),
            r.next(),
        );
        b.mono(Tick, 54.03 + 1.35 * u, pan, 1.0, move || clank(f, 0.10 + 0.10 * hash(i), v, seed));
    }
}

const WHEELS: &str = "55.5 2.0|G2|D4 G4 A4 B4
57.5 2.0|G2|D4 G4 B4
59.5 2.0|E2|E4 G4 B4 D5
61.5 2.0|C3|E4 G4 B4 D5
63.5 2.0|D3|D4 G4 A4 C5";

fn clockwork(b: &mut Band) {
    for i in 0..43 {
        let t = 54.5 + 0.25 * i as f32;
        let main = i % 2 == 0;
        let near = lin(&[(54.5, 0.35), (55.5, 0.9), (57.0, 1.0), (63.0, 1.0), (65.0, 0.9)], t);
        let (low, v, pan) = if !main {
            (1.62, 0.20, 0.5)
        } else if i % 4 == 0 {
            (1.0, 0.95, -0.16)
        } else {
            (0.80, 0.85, 0.16)
        };
        let seed = b.seed();
        b.mono(Tick, t, pan, near, move || tick(low, v, seed));
        if main && t < 65.4 {
            let seed = b.seed();
            b.mono(Tick, t + 0.012, -pan, near * 0.55, move || {
                clank(if i % 4 == 0 { 210.0 } else { 172.0 }, 0.055, 0.5, seed)
            });
        }
        for q in 1..2 {
            let seed = b.seed();
            b.mono(Tick, t + 0.125 * q as f32, -0.6, near, move || tick(2.3, 0.10, seed));
        }
    }
    for c in &chords(WHEELS) {
        for (i, m) in c.pad.iter().enumerate() {
            b.bow([VIOLA, SECOND, SECOND, FIRST][i], c.t, c.d, *m, 0.26, 0.5, 0.4);
        }
        b.harp(c.t, c.low, 0.62, 1.4, -0.2);
        b.harp(c.t + 1.0, c.low + 7.0, 0.42, 0.9, -0.2);
        for i in 0..8 {
            let m = c.pad[[0, 2, 1, 2, 0, 1, 2, 1][i] % c.pad.len()] + 12.0;
            if c.t + 0.25 * (i as f32) < 65.4 {
                b.comb(c.t + 0.25 * i as f32, m, 0.32);
            }
        }
    }
    let up = 7.0;
    for (t, k, v) in [(57.5, 0, 0.8), (58.0, 1, 0.8), (58.5, 2, 0.85), (59.5, 3, 0.9), (60.0, 4, 0.8), (60.5, 5, 0.85)]
    {
        b.comb(t, 84.0 + up + M[k], v);
        b.comb(t, 72.0 + up + M[k], v * 0.45);
    }
    for (i, k) in [0, 1, 2, 3, 4, 5, 2, 3].into_iter().enumerate() {
        b.comb(61.5 + 0.25 * i as f32, 84.0 + up + M[k], 0.8);
    }
    for (i, k) in [0, 1, 2, 3, 4].into_iter().enumerate() {
        let t = 63.5 + 0.375 * i as f32 + if i > 2 { 0.125 } else { 0.0 };
        b.comb(t, 84.0 + up + M[k], 0.95);
        b.comb(t, 72.0 + up + M[k], 0.60);
        b.bell(t, 84.0 + up + M[k], 0.4, 0.0);
    }
    for (i, t) in [62.35, 62.7, 63.05].into_iter().enumerate() {
        let side = [-0.9, 0.9, 0.0][i];
        b.rush(Air, t, 0.7, 0.9, [side, 0.0], |u| {
            [(u / 0.42).min(1.0).powi(2) * (1.0 - ease((u - 0.42) / 0.12)), 700.0 + 2600.0 * (u / 0.42).min(1.0), 0.9]
        });
    }
    for (t, f, v) in [(62.80, 330.0, 0.6), (63.15, 280.0, 0.7), (63.5, 190.0, 1.0)] {
        let seed = b.seed();
        b.mono(Tick, t, 0.0, 1.2, move || clank(f, 0.16, v, seed));
    }
    let seed = b.seed();
    b.mono(Bell, 63.5, 0.0, 2.6, move || strike(midi("G3"), 0.95, seed));
    let seed = b.seed();
    b.mono(Bell, 64.5, 0.0, 2.2, move || strike(midi("G3"), 0.85, seed));
    for (t, v) in [(65.5, 1.0), (66.0, 0.75)] {
        let seed = b.seed();
        b.mono(Tick, t, 0.0, 1.5, move || {
            let mut x = clank(135.0, 0.20, v, seed);
            blend(&mut x, &kick(0.9, 58.0, 0.10, seed), 0.8 * v);
            blend(&mut x, &clank(610.0, 0.07, v, seed ^ 5), 0.6);
            x
        });
        let spring = move || {
            glide(
                0.55,
                &[0.5, 0.4, 0.5, 0.2, 0.3, 0.1, 0.2],
                |u| 55.0 + 3.5 * (TAU * 14.0 * u).sin() * (-u / 0.12).exp(),
                |u| 0.20 * ease(u / 0.002) * (-u / 0.14).exp(),
            )
        };
        b.mono(Tick, t, 0.3, v, spring);
    }
    b.mono(Comb, 65.5, 0.0, 0.8, || {
        glide(
            0.55,
            &[1.0, 0.15, 0.08, 0.0, 0.0, 0.10],
            |u| 93.0 - 7.0 * (u / 0.5).powf(1.5),
            |u| 0.24 * ease(u / 0.001) * (-u / 0.22).exp(),
        )
    });
    b.put(Tick, 65.62, || {
        let mut r = Rng::new(9);
        let mut c = Clip::default();
        let mut t = 0.0;
        while t < 0.86 {
            let gap = 0.030 - 0.020 * (t / 0.86) + 0.006 * r.both();
            let x = clank(380.0 + 260.0 * t, 0.012, 0.16 + 0.12 * t, r.next());
            c.seat(&x, 0.25 * r.both(), 1.0, t);
            t += gap;
        }
        c
    });
}

fn rewinding(b: &mut Band) {
    b.mono(Air, 66.6, 0.0, 0.5, || {
        glide(
            4.45,
            &[1.0, 0.45, 0.35, 0.2, 0.15],
            |u| {
                lin(&[(0.0, 33.0), (0.8, 55.0), (1.6, 63.0), (3.6, 66.0), (4.4, 38.0)], u) + 0.3 * (TAU * 9.0 * u).sin()
            },
            |u| 0.12 * ease(u / 0.3) * (1.0 - ease((u - 4.2) / 0.22)),
        )
    });
    b.rush(Air, 66.9, 4.1, 0.55, [0.0, 0.0], |u| {
        [
            0.4 * ease(u / 0.4) * (1.0 - ease((u - 3.95) / 0.12)) * (0.8 + 0.2 * (TAU * 11.0 * u).sin()),
            5200.0 + 900.0 * (TAU * 0.9 * u).sin(),
            0.8,
        ]
    });
    for (t, v) in [(67.0, 0.55), (71.0, 1.0)] {
        let seed = b.seed();
        b.mono(Tick, t, 0.0, 1.1, move || {
            let mut x = tick(0.55, v, seed);
            blend(&mut x, &clank(300.0, 0.03, 0.6 * v, seed), 0.8);
            blend(&mut x, &kick(0.6, 80.0, 0.04, seed), 0.6 * v);
            x
        });
    }
    b.fall(71.36);
}

const WET: &str = "74.0 2.0|F2|A3 C4 G4
76.0 2.0|Bb1|D4 F4 A4 C5
78.0 2.0|A1|C4 E4 G4 B4
80.0 2.0|G1|Bb3 D4 F4 A4
82.0 1.0|A1|D4 E4 G4 A4
83.0 1.0|A1|C#4 E4 G4 A4";

fn marble(b: &mut Band) {
    let up = 5.0;
    for k in 0..6 {
        let t = 72.0 + 0.5 * k as f32;
        let (m, seed) = (60.0 + up + M[k], b.seed());
        let big = [1.0, 0.92, 0.84, 0.8, 0.76, 0.6][k];
        b.mono(Plop, t, 0.0, 1.0, move || plop(m, 0.95, big, seed));
        b.mono(Plop, t + 0.012, 0.0, 0.35, move || plop(m + 12.0, 0.8, 0.4, seed ^ 7));
        b.bell(t + 0.01, m + 24.0, 0.18, 0.0);
    }
    let spots = [-1.10f32, 1.05, -0.62, 0.72, -1.42, 1.48, 0.36, -0.34];
    for n in 0..4 {
        for (k, x) in spots.iter().enumerate() {
            let t = 73.25 + 0.125 * k as f32 + 0.5 * n as f32;
            let m = 65.0 + pentatonic([0, 5, 3, 7, 1, 6, 4, 8][k] + if n > 1 { 2 } else { 0 });
            let (v, seed) = (0.50 - 0.05 * n as f32, b.seed());
            b.mono(Plop, t, x * 0.6, 1.0, move || plop(m, v, 0.28, seed));
        }
    }
    let mut r = Rng::new(17);
    for k in 0..26 {
        let (x, m, seed) = (3.4 * hash(k + 500) - 1.7, 89.0 + pentatonic((r.unit() * 6.0) as i32), r.next());
        b.mono(Plop, 75.0 + 0.0625 * k as f32, x * 0.55, 0.32, move || plop(m, 0.7, 0.05, seed));
    }
    for (i, (t, d)) in [(75.0, 0.9), (75.8, 0.9), (76.5, 0.8)].into_iter().enumerate() {
        let down = i == 1;
        for k in 0..18 {
            let u = k as f32 / 17.0;
            let step = if down { 17 - k } else { k } as i32;
            b.harp(
                t + d * u,
                53.0 + pentatonic(step),
                0.36 + 0.2 * u,
                1.2,
                if down { 0.8 - 1.6 * u } else { 1.6 * u - 0.8 },
            );
        }
        b.rush(Air, t, d + 0.15, 0.55, if down { [0.9, -0.9] } else { [-0.9, 0.9] }, |u| {
            [ease(u / 0.2) * (1.0 - ease((u - 0.7) / 0.3)), 900.0 + 1500.0 * u, 0.9]
        });
    }
    for c in &chords(WET) {
        let soft = if c.t < 76.0 { 0.40 } else { 0.62 };
        for (i, m) in c.pad.iter().enumerate() {
            let (m, pan) = (*m, -0.45 + 0.3 * i as f32);
            for (o, d) in [(0.0, 0.70), (0.875, 0.30), (1.25, 0.60)] {
                if o < c.d {
                    b.mono(Keys, c.t + o + 0.006 * i as f32, pan, 1.0, move || keys(m, soft, d));
                }
            }
            if c.t >= 76.0 {
                b.bow(if m < 62.0 { VIOLA } else { SECOND }, c.t, c.d, m, 0.24, 0.35, 0.3);
            }
        }
        if c.t >= 76.0 {
            for (o, x, v) in [
                (0.0, 12.0, 0.95),
                (0.375, 12.0, 0.6),
                (0.75, 19.0, 0.8),
                (1.0, 24.0, 0.85),
                (1.25, 19.0, 0.6),
                (1.5, 12.0, 0.8),
                (1.75, 10.0, 0.7),
            ] {
                if o < c.d {
                    let (m, seed) = (c.low + x, b.seed());
                    b.mono(Bass, c.t + o, 0.0, 1.0, move || {
                        let mut y = pluck(m, 0.35 * v + 0.2, 0.42, seed);
                        blend(
                            &mut y,
                            &glide(
                                0.42,
                                &[1.0, 0.3],
                                move |u| m - 0.6 * (-u / 0.02).exp(),
                                |u| 0.4 * ease(u / 0.006) * (-u / 0.22).exp(),
                            ),
                            v,
                        );
                        y
                    });
                }
            }
        }
    }
    for i in 0..12 {
        let t = 76.5 + 0.5 * i as f32;
        if t < 81.9 {
            if i % 2 == 0 {
                let seed = b.seed();
                b.mono(Snare, t, 0.3, 0.8, move || snap(0.85, seed));
            } else {
                b.kick(t, 0.55);
            }
            b.hat(t + 0.25, 0.42, 0.030);
            b.hat(t + 0.167, 0.22, 0.016);
        }
    }
    for (t, d, m) in
        tune(77.0, "C5:.75 G5:.75 A5:1.5 C6:1 | A5:.75 G5:.75 E5:1.5 D5:1 | F5:.75 C6:.75 D6:1.5 F6:1 | E6:1 C#6:1")
    {
        b.wood(t, m, 0.85, -0.15);
        b.wood(t, m + 12.0, 0.35, 0.25);
        b.mono(Keys, t, 0.15, 0.6, move || keys(m, 0.5, d * 0.8));
    }
    for (i, (t, d)) in [(81.0, 0.9), (82.0, 0.95), (83.0, 0.96), (84.0, 1.4)].into_iter().enumerate() {
        for (k, m) in
            notes(["D4 F4 A4 D5", "D4 E4 A4 E5", "C#4 E4 A4 E5", "D4 F#4 A4 E5 A5 D6"][i]).into_iter().enumerate()
        {
            let seed = b.seed();
            b.put(Keys, t - d, move || {
                let mut c = Clip::default();
                c.seat(&piano(m, 0.75, d + 0.2, seed), -0.4 + 0.2 * k as f32, 1.1, 0.0);
                reversed(c, d)
            });
        }
    }
    for k in 0..22 {
        let u = k as f32 / 21.0;
        let (m, seed) = (50.0 + [0.0, 2.0, 4.0, 7.0, 9.0][k % 5] + 12.0 * (k / 5) as f32, b.seed());
        b.put(Pluck, 82.6 + 1.3 * u.sqrt() - 0.10, move || {
            let mut c = Clip::default();
            c.seat(&pluck(m, 0.4 + 0.3 * u, 0.5, seed), 0.8 - 1.6 * u, 1.0, 0.0);
            reversed(c, 0.10 + 0.08 * u)
        });
    }
    b.crash(84.0, 1.9, 1.2, 0.75);
}

const FIFTHS: &str = "84.0 2.0|D2|D4 F#4 A4 E5
86.0 1.5|G1|D4 F#4 A4 B4
87.5 0.5|C2|E4 G4 C5
88.0 2.0|F1|C4 F4 A4 G5
90.0 1.5|Bb1|D4 F4 A4 C5
91.5 0.5|Eb2|Eb4 G4 Bb4
92.0 2.0|Ab1|Eb4 Ab4 C5 Bb5
94.0 1.5|Db2|F4 Ab4 C5 Eb5
95.5 0.5|Bb1|F4 Bb4 D5 F5";

fn cranes(b: &mut Band) {
    for c in &chords(FIFTHS) {
        let v = lin(&[(84.0, 0.42), (87.9, 0.55), (88.0, 0.66), (91.9, 0.78), (92.0, 0.88), (95.5, 1.0)], c.t);
        for (i, m) in c.pad.iter().enumerate() {
            b.bow([VIOLA, SECOND, SECOND, FIRST][i], c.t, c.d * 0.985, *m, v * 0.8, 0.12, 0.25);
            if c.t >= 88.0 {
                b.sing(c.t >= 92.0, c.t, c.d * 0.98, *m, v * 0.8);
            }
            if c.t >= 92.0 {
                b.blow(Horn, c.t, c.d * 0.95, *m - 12.0, 0.8);
            }
        }
        b.bow(CELLO, c.t, c.d * 0.97, c.low + 12.0, v, 0.08, 0.16);
        b.bow(BASSO, c.t, c.d * 0.97, c.low.max(28.0), v, 0.08, 0.16);
        b.sub(c.t, c.d * 0.97, if c.low < 31.0 { c.low + 12.0 } else { c.low }, v * 0.9);
        let set: Vec<f32> = [c.low + 24.0].into_iter().chain(c.pad.iter().copied()).collect();
        for i in 0..(c.d * 8.0) as usize {
            let t = c.t + 0.125 * i as f32;
            let k = [0usize, 2, 1, 3, 2, 1, 3, 2][i % 8].min(set.len() - 1);
            b.bow(VIOLA, t, 0.075, set[k], v * if i % 4 == 0 { 0.85 } else { 0.6 }, 0.012, 0.05);
            if c.t < 92.0 || i % 2 == 0 {
                b.harp(t, set[k] + 12.0, 0.34 * v + 0.12, 0.8, if i % 2 == 0 { -0.5 } else { 0.5 });
            }
        }
    }
    for (from, up, part) in [(84.0, 2.0, 0), (88.0, 5.0, 1), (92.0, 8.0, 2)] {
        for (o, d, k) in [(0.0, 0.5, 0), (0.5, 0.5, 1), (1.0, 1.0, 2), (2.0, 0.5, 3), (2.5, 0.5, 4), (3.0, 1.0, 5)] {
            let m = 72.0 + up + M[k];
            let t = from + o;
            match part {
                0 => {
                    b.blow(Horn, t, d * 0.96, m - 12.0, 0.72);
                    b.bow(CELLO, t, d * 0.96, m - 12.0, 0.70, 0.07, 0.14);
                    b.bell(t, m + 12.0, 0.26, 0.3);
                }
                1 => {
                    b.bow(FIRST, t, d * 0.97, m, 0.92, 0.06, 0.14);
                    b.bow(SECOND, t, d * 0.97, m - 12.0, 0.85, 0.06, 0.14);
                    b.blow(Horn, t, d * 0.96, m - 12.0, 0.85);
                }
                _ => {
                    b.bow(FIRST, t, d * 0.97, m + 12.0, 0.95, 0.05, 0.14);
                    b.bow(SECOND, t, d * 0.97, m, 1.0, 0.05, 0.14);
                    b.blow(Brass, t, d * 0.95, m, 0.92);
                    b.blow(Horn, t, d * 0.96, m - 12.0, 1.0);
                    b.sing(true, t, d * 0.97, m, 0.95);
                    b.bell(t, m + 12.0, 0.45, 0.3);
                }
            }
        }
    }
    for i in 0..48 {
        let t = 84.0 + 0.25 * i as f32;
        let v = lin(&[(84.0, 0.30), (87.9, 0.5), (88.0, 0.62), (91.9, 0.8), (92.0, 0.9), (96.0, 1.0)], t);
        match i % 8 {
            0 => b.taiko(t, 0, v),
            3 | 6 => b.taiko(t, 0, v * 0.7),
            4 => b.taiko(t, 1, v * 0.85),
            _ => b.taiko(t, 2, v * 0.45),
        }
        if t >= 92.0 {
            b.taiko(t + 0.125, 2, v * 0.4);
            b.taiko(t, 3, v * if i % 2 == 0 { 0.8 } else { 0.5 });
        }
    }
    for (t, v) in [(84.0, 0.45), (88.0, 0.75), (92.0, 0.95)] {
        b.crash(t, 0.004, 1.6, v);
        b.boom(t, 0.7 + 0.4 * v, 0.0, 0.55 * v);
    }
    for (t, d, v) in [(86.0, 2.0, 0.5), (89.6, 2.4, 0.7), (93.4, 2.5, 0.85)] {
        b.crash(t + d, d * 0.8, 0.10, v * 0.8);
    }
    for (t, d) in [(85.6, 2.4), (88.7, 3.2), (92.7, 3.2)] {
        b.rush(Air, t, d + 0.2, 0.85, [0.0, 0.0], move |u| {
            [sm(0.0, d * 0.75, u) * (1.0 - sm(d * 0.85, d + 0.15, u)), 350.0 + 2300.0 * (u / d).powi(2), 0.6]
        });
    }
    for i in 0..9 {
        let t = 84.05 + 0.46 * i as f32;
        b.rush(Foley, t, 0.30, 0.50 * (1.0 - 0.08 * i as f32), [0.2, -0.2], |u| {
            [(-((u - 0.10) / 0.055).powi(2)).exp(), 420.0 + 500.0 * (-u / 0.1).exp(), 0.7]
        });
    }
    for (t, d, set) in [(96.0, 2.0, "G3 C4 E4 G4 D5"), (98.0, 1.95, "G3 C4 D4 G4 D5")] {
        for m in notes(set) {
            b.sing(false, t, d, m, 0.55);
        }
        b.bow(FIRST, t, d, midi("G6") - if t > 97.0 { 5.0 } else { 0.0 }, 0.22, 0.4, 0.4);
        b.sub(t, d, midi("G1"), 0.5);
        b.bow(BASSO, t, d, midi("G1"), 0.4, 0.3, 0.3);
    }
    for (i, m) in [0, 1, 2, 3].into_iter().map(|k| 84.0 + M[k]).enumerate() {
        let t = 96.0 + i as f32;
        b.piano(t, m, 0.50, 2.2);
        b.piano(t, m - 12.0, 0.34, 2.2);
        b.bell(t, m + 12.0, 0.36, 0.25);
    }
    b.crash(99.98, 1.6, 0.05, 0.85);
    for i in 0..12 {
        b.taiko(98.75 + 1.25 * (i as f32 / 12.0).sqrt(), 0, 0.10 + 0.05 * i as f32);
    }
}

const SKY: &str = "100.0 1.0|F1|A3 C4 F4 G4
101.0 1.0|G1|B3 D4 G4 A4
102.0 1.0|E1|B3 D4 E4 G4
103.0 1.0|A1|C4 E4 G4 A4
104.0 1.0|D2|C4 F4 A4 D5
105.0 1.0|G1|B3 D4 G4 D5
106.0 1.0|E1|B3 D4 G#4 E5
107.0 1.0|A1|C4 E4 A4 E5
108.0 0.62|G1|C4 F4 G4 D5";

fn fireworks(b: &mut Band) {
    let shells = hanabi::Hanabi::new(&crane::build()).shells;
    for s in &shells {
        let pan = (s.at[0] / 260.0).clamp(-0.8, 0.8);
        let k = s.size / 98.0;
        let (size, v) = match s.kind {
            2 => (0.95, 0.75),
            4 => (1.05, 0.75),
            _ if s.t >= 108.0 => (1.9, 1.3),
            _ => (0.45 + 0.62 * k, 0.50 + 0.42 * k),
        };
        b.boom(s.t, size, pan, v);
        if s.rise > 1.05 && s.t < 105.0 {
            let (rise, seed) = (s.rise * 0.62, b.seed());
            b.mono(Foley, s.t - rise, pan, 0.035, move || {
                let top = 88.0 + 5.0 * hash(seed as u32);
                glide(
                    rise,
                    &[1.0, 0.2],
                    move |u| top - 12.0 + 12.0 * (u / rise).powf(0.6) + 0.4 * (TAU * 17.0 * u).sin(),
                    move |u| ease(u / 0.1) * (1.0 - ease((u - rise + 0.12) / 0.10)),
                )
            });
        }
        let seed = b.seed();
        match s.kind {
            0 => b.put(Rattle, s.t, move || sizzle(1.5, (260.0 * k) as usize, 2600.0, 9000.0, 0.10, seed)),
            3 => {
                let mut r = Rng::new(seed);
                for _ in 0..46 {
                    let (late, f, v, side, s2) = (
                        0.50 + 0.35 * r.unit(),
                        900.0 * (r.unit() * 1.6).exp2(),
                        0.5 + 0.5 * r.unit(),
                        (pan + 0.35 * r.both()).clamp(-1.0, 1.0),
                        r.next(),
                    );
                    b.mono(Rattle, s.t + late, side, 2.1 * v, move || {
                        let mut x = burst(0.10, f, 0.9, 0.012, s2);
                        blend(&mut x, &burst(0.05, f * 3.1, 0.8, 0.004, s2 ^ 3), 0.7);
                        x
                    });
                }
                b.put(Rattle, s.t + 0.6, move || sizzle(0.9, 160, 3000.0, 11000.0, 0.0, seed ^ 5));
            }
            4 => b.put(Rattle, s.t, move || sizzle(2.4, 330, 3200.0, 12000.0, 0.3, seed)),
            _ => {}
        }
    }
    for c in &chords(SKY) {
        let last = c.t >= 108.0;
        for (i, m) in c.pad.iter().enumerate() {
            b.bow(
                [VIOLA, SECOND, SECOND, FIRST][i],
                c.t,
                c.d * 0.985,
                *m + if i < 2 { 0.0 } else { 0.0 },
                0.92,
                0.05,
                0.12,
            );
            b.sing(true, c.t, c.d * 0.98, *m, 0.95);
            b.play(Pad, PADS, c.t, c.d - 0.02, *m + 12.0, *m + 12.0, 0.6, 2.4);
            b.blow(Horn, c.t, c.d * 0.9, *m - 12.0, 0.82);
        }
        b.bow(CELLO, c.t, c.d * 0.97, c.low + 12.0, 1.0, 0.04, 0.10);
        b.bow(BASSO, c.t, c.d * 0.97, c.low.max(28.0), 1.0, 0.04, 0.10);
        b.sub(c.t, c.d * 0.97, if c.low < 31.0 { c.low + 12.0 } else { c.low }, 1.0);
        for i in 0..(c.d * 8.0) as usize {
            let t = c.t + 0.125 * i as f32;
            let hop = [0.0, 0.0, 12.0, 0.0, 0.0, 12.0, 0.0, 12.0][i % 8];
            b.play(
                Bass,
                BASE,
                t,
                0.105,
                c.low + 12.0 + hop,
                c.low + 12.0 + hop,
                if i % 2 == 0 { 1.0 } else { 0.75 },
                1.5,
            );
            let m = c.pad[[0, 2, 1, 3][i % 4]] + 12.0;
            b.arp(t, 0.08, m + 12.0, 0.66, 1.6, if i % 2 == 0 { 0.7 } else { -0.7 });
            b.bow(VIOLA, t, 0.075, m, 0.8, 0.012, 0.05);
        }
        if !last {
            for i in 0..2 {
                let t = c.t + 0.5 * i as f32;
                b.kick(t, 1.0);
                b.taiko(t, 0, 0.95);
                b.taiko(t + 0.25, 1, 0.7);
                b.taiko(t + 0.375, 2, 0.55);
                if i == 1 {
                    b.snare(t, 1.0, 0.8);
                    b.clap(t, 0.5);
                }
                b.hat(t, 0.4, 0.025);
                b.hat(t + 0.25, 0.8, 0.09);
            }
        }
    }
    let melody = tune(
        100.0,
        "G4:1 D5:1 E5:1 G5:1 | E5:1 D5:2 B4:.5 C5:.5 | A4:1 E5:1 F5:1 A5:1 | B4:1 E5:.5 G#5:.5 A5:1 C6:.5 B5:.5 | D6:1.3",
    );
    for &(t, d, m) in &melody {
        b.bow(FIRST, t, d * 0.97, m + 12.0, 1.0, 0.04, 0.12);
        b.bow(SECOND, t, d * 0.97, m, 1.0, 0.04, 0.12);
        b.blow(Brass, t, d * 0.94, m, 1.0);
        b.blow(Brass, t, d * 0.94, m - 12.0, 0.8);
        b.sing(true, t, d * 0.96, m, 1.0);
        b.bell(t, m + 12.0, 0.62, 0.0);
        b.piano(t, m, 0.9, d + 0.3);
        b.piano(t, m + 12.0, 0.8, d + 0.3);
    }
    b.lead(&melody, 0.75, 1.5, 0.6);
    for (t, v) in [(100.0, 1.0), (102.0, 0.7), (104.0, 0.9), (106.0, 0.75), (108.0, 1.0)] {
        b.crash(t, 0.004, 1.8, v);
    }
    b.crash(108.0, 1.2, 0.05, 0.8);
    for i in 0..16 {
        b.snare(107.0 + 0.0625 * i as f32, 0.30 + 0.045 * i as f32, 0.0);
    }
    b.kick(108.0, 1.0);
    b.taiko(108.0, 0, 1.0);
}

fn abyss(b: &mut Band) {
    b.mono(Sub, 110.0, 0.0, 1.0, || {
        glide(2.2, &[1.0, 0.25], |u| 25.0 + 16.0 * (-u / 0.06).exp(), |u| 0.62 * ease(u / 0.004) * (-u / 0.6).exp())
    });
    b.boom(110.0, 1.0, 0.0, 0.45);
    b.put(Air, 110.1, || {
        let run = |side: f32, seed: u64| {
            noise(3.4, seed, move |u| {
                let spin = 0.5 + 0.5 * (TAU * (0.35 * u + 0.38 * u * u) + side * 1.4).cos();
                [
                    0.75 * (u / 3.2).powf(1.4) * (0.35 + 0.65 * spin) * (1.0 - ease((u - 3.2) / 0.12)),
                    2600.0 * (-u / 1.4).exp() + 160.0,
                    0.9,
                ]
            })
        };
        Clip { l: run(-1.0, 171), r: run(1.0, 172) }
    });
    b.mono(Lead, 110.2, 0.0, 0.30, || {
        glide(
            3.2,
            &[1.0, 0.5, 0.25, 0.12],
            |u| 74.0 - 44.0 * (u / 3.1).powf(1.6),
            |u| 0.20 * ease(u / 0.6) * (1.0 - ease((u - 3.0) / 0.15)),
        )
    });
    b.boom(113.3, 1.8, 0.0, 0.8);
    b.mono(Sub, 113.3, 0.0, 1.0, || {
        glide(
            11.5,
            &[1.0, 0.32, 0.10],
            |u| 24.0 + 9.0 * (-u / 0.10).exp() + 0.12 * (TAU * 0.21 * u).sin(),
            |u| {
                0.40 * ease(u / 0.01)
                    * (0.55 + 0.45 * (-u / 1.2).exp())
                    * (1.0 + 0.55 * sm(6.0, 11.0, u))
                    * (1.0 - ease((u - 11.2) / 0.25))
            },
        )
    });
    let blocks = [
        (113.75, 2.25, "C3 Eb3 G3 C4", "G4"),
        (116.0, 2.0, "G2 D3 Bb3 G4", "D5"),
        (118.0, 2.0, "A2 E3 C4 A4", "E5"),
        (120.0, 2.0, "Eb2 Bb2 Eb4 Bb4", "G5"),
        (122.0, 2.0, "C#3 G#3 E4 B4", "E5"),
        (124.0, 2.78, "Bb2 F3 Bb3 F4 A4", "D5"),
    ];
    for (n, (t, d, set, top)) in blocks.into_iter().enumerate() {
        let v = 0.58 + 0.08 * n as f32;
        for m in notes(set) {
            let seed = b.seed();
            b.put(Organ, t, move || organ(m, d, v, 0.10, seed));
        }
        for x in [0.0, 12.0] {
            let (m, seed) = (midi(top) + x, b.seed());
            b.put(Organ, t, move || organ(m, d, v * if x > 0.0 { 0.55 } else { 1.15 }, 0.05, seed));
        }
        if n >= 1 {
            for m in notes(set).into_iter().skip(1) {
                b.sing(n >= 3, t, d, m + if m < 53.0 { 12.0 } else { 0.0 }, 0.34 + 0.12 * n as f32);
            }
            b.sing(true, t, d, midi(top), 0.40 + 0.11 * n as f32);
            b.bow(FIRST, t, d, midi(top) + 12.0, 0.18 + 0.12 * n as f32, 0.35, 0.3);
        }
        let run = notes(set);
        for i in 0..(d * 8.0) as usize {
            let at = t + 0.125 * i as f32;
            if at >= 116.0 {
                let k = [0usize, 1, 2, 3, 2, 1, 3, 2][i % 8] % run.len();
                let (m, seed) = (run[k] + 24.0, b.seed());
                let w = 0.20 + 0.32 * sm(116.0, 125.0, at);
                b.put(Organ, at, move || organ(m, 0.10, w, 0.012, seed));
            }
        }
    }
    let (mut t, mut gap) = (115.0f32, 0.5f32);
    let mut n = 0;
    while t < 126.7 {
        let (v, seed) = (0.95 - 0.03 * n as f32, b.seed());
        let low = if n % 2 == 0 { 1.0 } else { 0.8 } * (0.5 / gap).powf(0.55);
        b.mono(Tick, t, if n % 2 == 0 { -0.2 } else { 0.2 }, 1.1, move || tick(low, v.max(0.3), seed));
        t += gap;
        gap *= lin(&[(115.0, 1.0), (118.0, 1.03), (121.0, 1.10), (124.0, 1.28), (126.0, 1.5)], t);
        n += 1;
    }
    b.rush(Air, 116.0, 10.8, 1.0, [0.0, 0.0], |u| {
        [
            0.16 + 0.32 * sm(1.0, 4.0, u) * (1.0 - sm(5.2, 7.5, u)) + 0.95 * sm(7.8, 10.6, u).powi(2),
            150.0 + 320.0 * sm(1.0, 4.0, u) * (1.0 - sm(5.0, 7.5, u)) + 1500.0 * sm(8.4, 10.7, u).powi(2),
            0.55,
        ]
    });
    for i in 0..5 {
        let base = 26.0 + 12.0 * i as f32;
        b.mono(Lead, 122.6, 0.0, 0.32, move || {
            glide(
                4.2,
                &[1.0, 0.4, 0.2],
                move |u| base + 11.5 * u / 4.2 * 1.7,
                move |u| {
                    let m = base + 11.5 * u / 4.2 * 1.7;
                    0.20 * (-((m - 58.0) / 17.0).powi(2)).exp()
                        * sm(0.0, 3.8, u).powi(2)
                        * (1.0 - ease((u - 4.16) / 0.03))
                },
            )
        });
    }
    b.crash(126.8, 3.2, 0.03, 0.95);
    for i in 0..26 {
        b.taiko(123.9 + 2.88 * (i as f32 / 26.0).powf(0.72), 0, 0.20 + 0.03 * i as f32);
    }
    b.mono(Bell, 126.82, 0.0, 1.0, || {
        glide(2.6, &[1.0, 0.04], |_| 86.0, |u| 0.13 * ease(u / 0.05) * (1.0 - sm(0.2, 2.5, u)))
    });
}

const HELLO: &str = "131.0 1.0|F2|A3 C4 E4 G4
132.0 1.0|G2|B3 D4 G4 A4
133.0 1.0|E2|B3 D4 G4 B4
134.0 1.0|A2|C4 E4 G4 B4
135.0 1.0|D2|C4 F4 A4 E5
136.0 1.0|G2|B3 D4 F4 A4
137.0 1.0|C3|Bb3 E4 G4 D5
138.0 1.0|F2|A3 C4 E4 G4";

fn hello(b: &mut Band) {
    b.fall(130.36);
    b.boom(131.0, 0.9, 0.0, 0.55);
    b.crash(131.0, 0.004, 1.5, 0.85);
    let mut r = Rng::new(831);
    for i in 0..64 {
        let u = i as f32 / 63.0;
        let m = 60.0 + pentatonic((22.0 * u.powf(0.8) + 2.0 * r.both()) as i32) + 5.0 * (i % 2) as f32 * 0.0;
        b.wood(131.0 + 0.62 * u.powf(1.25), m, 0.55 - 0.2 * u, 0.9 * r.both() * u.sqrt());
        if i % 3 == 0 {
            b.bell(131.02 + 0.8 * u, m + 12.0, 0.35, 0.8 * r.both());
        }
    }
    b.put(Rattle, 131.0, || {
        let mut r = Rng::new(5);
        let mut c = Clip::default();
        for _ in 0..420 {
            let u = r.unit().powf(1.6);
            let x = bead(1500.0 * (r.unit() * 1.7).exp2(), 0.16 * (1.0 - 0.7 * u) * (0.4 + 0.6 * r.unit()), r.next());
            c.seat(&x, 0.9 * r.both(), 1.0, 0.02 + 0.85 * u);
        }
        c
    });
    for c in &chords(HELLO) {
        for (i, m) in c.pad.iter().enumerate() {
            b.bow([VIOLA, SECOND, SECOND, FIRST][i], c.t, c.d * 0.96, *m, 0.48, 0.05, 0.14);
            for (o, v) in [(0.25, 0.5), (0.625, 0.36), (0.75, 0.46)] {
                b.wood(c.t + o + 0.003 * i as f32, *m + 12.0, v, -0.5 + 0.33 * i as f32);
            }
            b.piano(c.t, *m, 0.42, 0.5);
        }
        for (o, x, v) in [(0.0, 0.0, 0.95), (0.375, 0.0, 0.6), (0.5, 12.0, 0.8), (0.75, 7.0, 0.7)] {
            let m = c.low + x;
            b.play(Bass, BASE, c.t + o, 0.13, m, m, v * 0.85, 0.65);
        }
        b.kick(c.t, 0.85);
        b.clap(c.t + 0.5, 0.75);
        b.kick(c.t + 0.625, 0.5);
        for k in 0..4 {
            b.hat(c.t + 0.125 + 0.25 * k as f32, 0.40, 0.022);
        }
    }
    for (t, d, m) in tune(131.5, "E5:.5 G5:.5 A5:1 G5:.5 E5:.5 D5:1 E5:1") {
        b.wood(t, m, 0.85, 0.0);
        b.bow(FIRST, t, d * 0.9, m + 12.0, 0.45, 0.03, 0.1);
        b.bell(t, m + 12.0, 0.4, 0.0);
    }
    for (t, k) in [(134.5, 0), (134.75, 1), (135.0, 2), (137.0, 3), (137.25, 4), (137.5, 5)] {
        let m = 72.0 + M[k];
        b.wood(t, m, 1.0, 0.0);
        b.wood(t, m + 12.0, 0.6, 0.0);
        b.bow(FIRST, t, if k % 3 == 2 { 0.7 } else { 0.22 }, m + 12.0, 0.75, 0.02, 0.12);
        b.bow(SECOND, t, if k % 3 == 2 { 0.7 } else { 0.22 }, m, 0.75, 0.02, 0.12);
        b.bell(t, m + 12.0, 0.55, 0.0);
        b.piano(t, m, 0.72, 0.8);
        b.sing(true, t, if k % 3 == 2 { 0.7 } else { 0.24 }, m, 0.6);
    }
    for i in 0..8 {
        b.snare(138.5 + 0.0625 * i as f32, 0.25 + 0.07 * i as f32, 0.0);
    }
    b.rush(Air, 138.2, 0.8, 0.8, [0.0, 0.0], |u| {
        [(u / 0.78).powi(2) * (1.0 - ease((u - 0.78) / 0.02)), 900.0 + 3500.0 * u, 0.7]
    });
    b.put(Rattle, 139.0, || {
        let mut r = Rng::new(6);
        let mut c = Clip::default();
        for _ in 0..831 {
            let (pan, f) = (0.9 * r.both(), 1300.0 * (r.unit() * 1.8).exp2());
            let (mut t, mut v, mut gap) =
                (0.045 * r.unit().powi(2), 0.20 * (0.5 + 0.5 * r.unit()), 0.10 + 0.12 * r.unit());
            for _ in 0..4 {
                c.seat(&bead(f * (1.0 + 0.02 * r.both()), v, r.next()), pan, 1.0, t);
                t += gap;
                gap *= 0.55;
                v *= 0.45;
            }
        }
        c
    });
    b.mono(Thump, 139.0, 0.0, 0.9, || kick(0.9, 52.0, 0.12, 3));
    for m in notes("G2 D3 C4 F4 G4 D5") {
        b.piano(139.0, m, 0.62, 0.9);
    }
    for k in 0..6 {
        let t = greet::NOTE + 0.5 * k as f32;
        let m = 72.0 + M[k];
        b.piano(t, m, 0.66, 1.1);
        b.piano(t, m + 12.0, 0.42, 1.1);
        b.bell(t, m + 12.0, 0.34, 0.0);
    }
    for (t, set, d) in [
        (140.0, "F2 C3 A3 E4", 0.98),
        (141.0, "E2 B2 G3 D4", 0.98),
        (142.0, "D2 A2 F3 C4", 0.49),
        (142.5, "G2 D3 F3 B3", 0.49),
    ] {
        for m in notes(set) {
            b.piano(t, m, 0.36, d);
            b.bow(if m < 55.0 { CELLO } else { VIOLA }, t, d, m, 0.30, 0.10, 0.18);
        }
    }
    let low: [f32; 6] = core::array::from_fn(|k| 60.0 + M[k]);
    for (size, cents, pan, g, x) in [
        (1.0, 0.0, 0.0, 1.0, 0.0),
        (1.09, 7.0, -0.5, 0.40, 0.0),
        (0.93, -8.0, 0.5, 0.40, 0.0),
        (1.12, 4.0, 0.25, 0.16, 12.0),
    ] {
        let set = low.map(|m| m + x);
        b.mono(Sung, greet::NOTE - LEAD, pan, g, move || greeting(&set, size, cents, 40 + size.to_bits() as u64));
    }
    b.mono(Thump, 143.0, 0.0, 0.75, || kick(0.9, 58.0, 0.10, 8));
    for (i, m) in notes("C2 C3 G3 E4 G4 C5 D5 E5 C6").into_iter().enumerate() {
        b.piano(143.0 + 0.004 * i as f32, m, if i == 0 || i == 8 { 0.72 } else { 0.55 }, 4.2);
    }
    for (i, m) in notes("C3 G3 E4 G4 C5").into_iter().enumerate() {
        b.bow([CELLO, CELLO, VIOLA, SECOND, FIRST][i], 143.0, 2.4, m, 0.42, 0.12, 1.3);
        b.sing(false, 143.0, 2.4, m, 0.40);
    }
    b.sub(143.0, 2.0, midi("C2"), 0.5);
    for (i, m) in notes("C6 E6 G6 C7 D7 E7 G7").into_iter().enumerate() {
        b.bell(143.0 + 0.07 * i as f32, m, 0.42 - 0.03 * i as f32, -0.5 + 0.16 * i as f32);
    }
    let mut t = 143.0;
    for (i, h) in [0.95f32, 0.30, 0.09, 0.025].into_iter().enumerate() {
        let v = [1.0, 0.55, 0.32, 0.18][i];
        b.wood(t, 84.0, v, 0.35);
        t += 2.0 * (2.0 * h / (18.0 / 0.4096)).sqrt();
    }
    b.wood(t, 84.0, 0.10, 0.35);
    let seed = b.seed();
    b.mono(Tick, 145.5, 0.0, 1.3, move || {
        let mut x = tick(0.62, 0.95, seed);
        x.resize(len(0.4), 0.0);
        let y = tick(0.8, 0.45, seed ^ 3);
        for (i, v) in y.iter().enumerate() {
            x[i + len(0.055)] += v;
        }
        x
    });
    b.mono(Foley, 145.97, 0.35, 0.42, || {
        glide(
            0.16,
            &[1.0, 0.12],
            |u| 72.0 + 14.0 * (u / 0.10).min(1.0),
            |u| ease(u / 0.05) * (1.0 - ease((u - 0.085) / 0.02)),
        )
    });
    b.bell(146.05, 96.0, 0.28, 0.35);
}

fn swell(n: usize, seed: u64, f: impl Fn(f32) -> [f32; 4] + Sync) -> Bus {
    let mut out = crate::wide::par(vec![0u64, 1], |_, side| {
        let mut r = Rng::new(seed ^ (side * 991 + 7));
        let mut s = [[Svf::default(); 2]; 2];
        let mut set = [0f32; 4];
        let mut now = [0f32; 2];
        (0..n)
            .map(|i| {
                if i % 64 == 0 {
                    set = f(i as f32 / SR + side as f32 * 0.35);
                }
                let x = r.bell();
                let mut y = 0.0;
                for k in 0..2 {
                    now[k] += (set[k * 2] - now[k]) * 0.003;
                    if now[k] > 1e-6 {
                        let a = s[k][0].run(x, set[k * 2 + 1], 0.6)[1];
                        y += s[k][1].run(a, set[k * 2 + 1] * 1.12, 0.6)[1] * now[k];
                    }
                }
                y
            })
            .collect::<Vec<f32>>()
    });
    let r = out.pop().unwrap();
    Bus { l: out.pop().unwrap(), r }
}

fn waves(n: usize) -> Bus {
    swell(n, 202, |t| {
        let up = 0.55 + 0.45 * (TAU * t / 3.6 - 0.6).sin();
        let air = sm(7.9, 8.6, t) * (1.0 - sm(14.06, 14.3, t));
        let night = 1.0 - 0.35 * sm(11.4, 12.0, t);
        let deep = sm(14.1, 14.7, t) * (1.0 - sm(21.45, 21.6, t) * 0.75) * (1.0 - sm(22.7, 22.98, t));
        [
            air * night * (0.35 + 0.5 * up) + 1.3 * deep,
            480.0 - 380.0 * sm(14.06, 14.4, t),
            air * night * 0.42 * up * up,
            2500.0 + 900.0 * up,
        ]
    })
}

pub fn write(path: &str) {
    let clock = std::time::Instant::now();
    let n = (END * SR) as usize;
    let four = |scale: f32, seed: u64| (0..4).map(|i| Body::strings(scale, seed + i)).collect::<Vec<_>>();
    let bodies: &'static Bodies = Box::leak(Box::new(Bodies {
        violin: four(1.0, 10),
        viola: four(0.74, 20),
        cello: four(0.44, 30),
        bass: four(0.30, 40),
        horn: Body::horn(),
        brass: Body::vowel([
            [620.0, 700.0, -5.0],
            [1250.0, 900.0, 0.0],
            [2300.0, 1400.0, -4.0],
            [3600.0, 1900.0, -11.0],
            [6200.0, 3000.0, -20.0],
        ]),
        ah: [
            Body::vowel([
                [850.0, 100.0, 0.0],
                [1250.0, 120.0, -5.0],
                [2800.0, 170.0, -10.0],
                [3600.0, 200.0, -14.0],
                [4900.0, 260.0, -30.0],
            ]),
            Body::vowel([
                [690.0, 90.0, 0.0],
                [1090.0, 100.0, -6.0],
                [2550.0, 150.0, -10.0],
                [3200.0, 180.0, -13.0],
                [4100.0, 240.0, -30.0],
            ]),
        ],
        oo: [
            Body::vowel([
                [400.0, 90.0, 0.0],
                [900.0, 110.0, -13.0],
                [2700.0, 170.0, -30.0],
                [3500.0, 200.0, -34.0],
                [4800.0, 260.0, -44.0],
            ]),
            Body::vowel([
                [330.0, 80.0, 0.0],
                [780.0, 100.0, -13.0],
                [2400.0, 150.0, -30.0],
                [3000.0, 180.0, -34.0],
                [4000.0, 240.0, -44.0],
            ]),
        ],
    }));
    let mut band = Band { jobs: vec![], b: bodies, seed: 1 };
    for part in
        [opening, sunset, underwater, neon, arcade, clockwork, rewinding, marble, cranes, fireworks, abyss, hello]
    {
        part(&mut band);
    }
    let window = |k: usize, d: f32| std::env::args().nth(k).and_then(|s| s.parse::<f32>().ok()).unwrap_or(d);
    let (from, to) = (window(3, 0.0), window(4, END));
    band.jobs.retain(|j| j.1 > from - 5.0 && j.1 < to);
    eprintln!("jobs {}", band.jobs.len());
    crate::mix::render(path, band.jobs, waves(n), n, (from, to), clock);
}
