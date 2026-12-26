# larp-music

**Apple Music for Linux in a native Rust window, with your library as a 3D galaxy.**

![Rust](https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white)
![Linux](https://img.shields.io/badge/Linux-FCC624?style=for-the-badge&logo=linux&logoColor=black)
![License](https://img.shields.io/badge/license-MIT-8b3dff?style=for-the-badge)

![Galaxy: every star is a song, grouped by artist](docs/galassia.jpg)

[README in italiano](README.it.md).

## What it does that a normal player doesn't

- **Galaxy** (`u`): your music as 3D stars grouped by artist. Drag to turn, scroll to zoom, click a star to play it. The queue goes on with the nearest stars and draws a constellation.
- **Artist pages** (`a`, or search a name with `/`): the face drawn in characters, the top songs, and the whole career on one time axis, where album bars are as tall as their track count. Hop to similar artists and `esc` walks back the way you came.
- **Tape** (`<` `>`, `0` to reset): speed from 0.5 to 1.5 with pitch following it. Slowed and nightcore, live.
- **Turntable brake**: pause slows the record down to a stop, play spins it back up. In the full-window vinyl scene you can hold and drag the record with the mouse.
- **A-B loop** (`o`, or drag on the progress bar with the right button).
- **Self-destruct** (`z`): a sleep timer that ends with a tape stop and a CRT switch-off.
- **Black box** (`x`): your real listening stats, stored only on your computer. You can turn it off and wipe it.
- **Showcase** (`w`): the app performs by itself. Any key stops it and puts everything back.
- **Share** (`y`, or `share` next to the artist): copies the song's Apple Music link, ready to paste in any chat. Right-click a song in the list to share that one.
- **Glass lyrics** (`t`): synced lyrics in big glass letters that light up syllable by syllable, right next to the galaxy. Click a line to jump there. They need an Apple Music account and a song that has them.
- **Glass theme** (`:theme glass`): the whole interface turns into real refracting glass, tinted by the album you're playing.
- **Seven scenes** (`v`), seven themes (`,`), a terminal (`:`), live telemetry (`d`) and postcards (`e`).

| | |
|---|---|
| ![Helix scene, matrix theme](docs/elica.jpg) | ![City scene, ice theme](docs/citta.jpg) |
| ![Glass theme with synced lyrics](docs/vetro.jpg) | ![Synced lyrics next to the galaxy](docs/testi.jpg) |
| ![Settings with live preview](docs/impostazioni.jpg) | Press `?` in the app for every key. |

## Install

You need Google Chrome (`google-chrome` in your `PATH`, it provides Widevine) and a recent [Rust](https://rustup.rs) toolchain. An Apple Music subscription is required for full songs: without signing in you get 90-second previews.

```bash
git clone https://github.com/anthzny/larp-music.git
cd larp-music
./installa.sh
larp-music
```

`installa.sh` builds the app and copies it to `~/.local/bin`, with an icon and a menu entry. No sudo. Developed and tested on Ubuntu with GNOME on Wayland; other setups are untested.

`larp-music play`, `next` and `prev` control the running app. Media keys work through MPRIS.

## How it works

A hidden Chrome opens the official music.apple.com page and the app drives the MusicKit player already in it, over two private pipes. Everything you see is drawn by Rust and OpenGL shaders.

- Sign-in happens in Apple's own window. The app never sees your password and does not extract Apple's tokens.
- The audio stays protected. The app does not decrypt, record or analyse it, so the scenes do not react to the sound.
- It depends on Apple's web page and can break when Apple changes it.

| Path | What's inside |
|---|---|
| `src/engine.rs`, `engine.js` | Chrome control and the code that runs in the page |
| `src/app.rs`, `src/app/` | interface (egui) and the newer features |
| `src/gfx.rs`, `src/vetro.rs`, `src/*.glsl` | scenes, glass and shaders |
| `src/artista.rs`, `src/app/artista.rs` | artist data and page |
| `src/galassia.rs`, `src/scatola.rs`, `src/tema.rs` | galaxy, listening stats, themes |

## Tests

Run them one at a time, they are heavy. The last two need `xvfb-run`, `xdotool` and Node.

```bash
cargo test --release
node prova/motore.mjs
node prova/prova.mjs /tmp/larp sola
node prova/novita.mjs /tmp/larp suono    # then: vista, vetro, artista
```

## License

Code under [MIT](LICENSE). The bundled fonts keep [their own licenses](font/LICENSES.txt).

Unofficial project, not affiliated with or endorsed by Apple. Apple Music is a trademark of Apple Inc.

---

Developed by [anthzny](https://github.com/anthzny) <3

If it made you smile, [leave a star](https://github.com/anthzny/larp-music).
