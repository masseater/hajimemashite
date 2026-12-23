# はじめまして

場面が次々に入れ替わる2分28秒の短編映像。映像も音も、このリポジトリのRustのコードだけで計算して作っている。外部ライブラリ、画像、音源、フォントは使っていない。

![映像から選んだ12の場面](scenes.jpg)

[動画をダウンロードする](https://github.com/masseater/hajimemashite/raw/video/hajimemashite.mp4)（1920×1080、音つき、95 MB）

## 手元で動画を生成する

AVX-512に対応したx86-64のCPU、Rust、libx264を含むFFmpegが必要になる。

```sh
./make.sh
```

4 vCPU（Xeon 2.10 GHz、2026年12月に計測）で約5時間かかる。途中で止めても、もう一度実行すれば続きから再開する。

## 好きな1コマを画像にする

最後の数字に秒数を指定すると、`target/still/00.ppm` ができる。

```sh
mkdir -p target/still
cargo run --release -- still 1 0 target/still/ 86
```
