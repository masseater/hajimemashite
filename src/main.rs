mod balls;
mod city;
mod clean;
mod clock;
mod crane;
mod deep;
mod flock;
mod game;
mod glyph;
mod greet;
mod hanabi;
mod hole;
mod img;
mod ink;
mod mix;
mod post;
mod scene;
mod score;
mod sea;
mod shape;
mod shoot;
mod show;
mod sky;
mod spark;
mod synth;
mod tone;
mod whale;
mod wide;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let num = |i: usize, d: f32| a.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
    match a.get(1).map(String::as_str) {
        Some("still") => {
            let k = num(2, 1.0);
            let mut s =
                show::Show::new((1920.0 / k) as usize / 4 * 4, (1080.0 / k) as usize / 4 * 4, num(3, 8.0) as usize);
            for (i, t) in a[5..].iter().enumerate() {
                let at = std::time::Instant::now();
                if num(3, 8.0) < 1.0 {
                    s.spp = show::spp(t.parse().unwrap());
                }
                let f = s.frame(t.parse().unwrap());
                eprint!("{t}:{:.2}s ", at.elapsed().as_secs_f32());
                let px: Vec<u8> = f.iter().flat_map(|c| c.map(|v| (v * 255.0 + 0.5) as u8)).collect();
                img::ppm(&format!("{}{i:02}.ppm", a[4]), s.w, s.h, &px);
            }
            eprintln!();
        }
        Some("render") => {
            use std::io::Write;
            let (dir, from, to) = (&a[2], num(3, 0.0) as usize, num(4, 0.0) as usize);
            std::fs::create_dir_all(dir).unwrap();
            let mut s = show::Show::new(1920, 1080, 8);
            const RUN: usize = 60;
            for seg in from / RUN..to.div_ceil(RUN) {
                let done = format!("{dir}/{seg:03}.mkv");
                if std::path::Path::new(&done).exists() {
                    continue;
                }
                let at = std::time::Instant::now();
                let part = format!("{dir}/{seg:03}.part.mkv");
                let mut ff = std::process::Command::new("ffmpeg")
                    .args([
                        "-v",
                        "error",
                        "-y",
                        "-f",
                        "rawvideo",
                        "-pix_fmt",
                        "rgb24",
                        "-s",
                        "1920x1080",
                        "-r",
                        "30",
                        "-i",
                        "-",
                    ])
                    .args([
                        "-c:v",
                        "libx264",
                        "-preset",
                        "veryfast",
                        "-crf",
                        "7",
                        "-pix_fmt",
                        "yuv444p",
                        "-vf",
                        "scale=out_color_matrix=bt709:out_range=tv",
                        &part,
                    ])
                    .stdin(std::process::Stdio::piped())
                    .spawn()
                    .unwrap();
                let mut pipe = ff.stdin.take().unwrap();
                let end = ((seg + 1) * RUN).min(to);
                for f in seg * RUN..end {
                    let t = f as f32 / 30.0;
                    s.spp = show::spp(t);
                    let px: Vec<u8> = s.frame(t).iter().flat_map(|c| c.map(|v| (v * 255.0 + 0.5) as u8)).collect();
                    pipe.write_all(&px).unwrap();
                }
                drop(pipe);
                assert!(ff.wait().unwrap().success());
                std::fs::rename(&part, &done).unwrap();
                println!("segment {seg} frames {}..{end} {:.1?}", seg * RUN, at.elapsed());
            }
        }
        Some("clean") => clean::run(&a[2], &a[3], num(4, 0.0) as usize, num(5, 0.0) as usize, 74),
        Some("score") => score::write(&a[2]),
        _ => eprintln!("still SCALE SPP OUT T.. | render DIR FROM TO | clean DIR OUT FROM TO | score OUT.wav"),
    }
}
