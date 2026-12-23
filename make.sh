#!/bin/sh
set -e
cd "$(dirname "$0")"
cargo build --release
target/release/hajimemashite render target/film 0 4440
target/release/hajimemashite score target/score.wav
target/release/hajimemashite clean target/film target/clean 0 74
for f in target/clean/[0-9][0-9][0-9].mkv; do echo "file '$PWD/$f'"; done > target/list.txt
encode() {
  ffmpeg -nostdin -v error -y -f concat -safe 0 -i target/list.txt -i target/score.wav -map 0:v \
    -vf "scale=in_color_matrix=bt709:out_color_matrix=bt709:in_range=tv:out_range=tv:flags=lanczos+accurate_rnd,format=yuv420p" \
    -c:v libx264 -profile:v high -level 4.1 -preset veryslow -b:v "${RATE:-4860k}" -passlogfile target/x264 \
    -x264-params "ref=4:aq-mode=3:aq-strength=0.8:keyint=150:vbv-maxrate=30000:vbv-bufsize=45000:zones=2010,2129,b=0.7" \
    -color_range tv -colorspace bt709 -color_primaries bt709 -color_trc bt709 -t 148 "$@"
}
encode -pass 1 -an -f null /dev/null
encode -pass 2 -map 1:a -c:a aac -b:a 256k -movflags +faststart hajimemashite.mp4
