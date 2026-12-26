//! larp-music: Apple Music con una finestra nativa disegnata dalla scheda video.
#![recursion_limit = "256"] // il JSON delle prove è lungo
mod app;
mod artista;
mod dati;
mod engine;
mod galassia;
mod gfx;
mod regia;
mod scatola;
mod tema;
mod testi;
mod vetro;

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use eframe::egui;
use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig};

/// Quello che arriva all'interfaccia dagli altri thread.
pub enum Msg {
    Js(Value),
    Key(String),
    Prova(String, Sender<String>),
}

/// Comandi che devono funzionare anche a finestra nascosta.
#[derive(Clone)]
pub struct Remote {
    pub engine: engine::Handle,
    pub resume: Arc<AtomicBool>, // c'è una canzone della volta scorsa da riprendere
    pub ui: Sender<Msg>,
    pub ctx: Arc<OnceLock<egui::Context>>,
}

impl Remote {
    fn wake(&self) {
        if let Some(c) = self.ctx.get() {
            c.request_repaint();
        }
    }
    fn msg(&self, m: Msg) {
        let _ = self.ui.send(m);
        self.wake();
    }
    fn cmd(&self, c: &str) {
        if c == "toggle" && self.resume.load(Relaxed) {
            self.msg(Msg::Key(" ".into()));
        } else {
            self.engine.send(json!({"cmd": c}));
        }
    }
}

fn env(k: &str, def: PathBuf) -> PathBuf {
    std::env::var_os(k).map_or(def, PathBuf::from)
}

fn main() {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let run = std::env::var_os("XDG_RUNTIME_DIR").map_or_else(std::env::temp_dir, PathBuf::from);
    let data = env("LARP_DATA", home.join(".local/share/larp-music/v2"));
    let sock = env("LARP_SOCK", run.join("larp-music-2.sock"));
    let cmd = std::env::args().nth(1).unwrap_or("mostra".into());
    if !["mostra", "play", "next", "prev"].contains(&cmd.as_str()) {
        eprintln!("usage: larp-music [play|next|prev]");
        std::process::exit(2);
    }
    if let Ok(mut s) = UnixStream::connect(&sock) {
        let _ = writeln!(s, "{cmd}");
        return;
    }
    if cmd != "mostra" {
        eprintln!("larp-music is not running");
        std::process::exit(1);
    }
    if let Err(e) = serve(data, sock) {
        eprintln!("larp-music: {e}");
        std::process::exit(1);
    }
}

fn serve(data: PathBuf, sock: PathBuf) -> Result<(), Box<dyn std::error::Error>> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&data)?;
    let _ = std::fs::remove_file(&sock); // resto di una chiusura brusca: nessuno rispondeva
    let listener = UnixListener::bind(&sock)?;

    let (ui, rx) = channel();
    let ctx: Arc<OnceLock<egui::Context>> = Arc::default();
    let (media_tx, media_rx) = channel::<Value>();
    let (ui2, ctx2) = (ui.clone(), ctx.clone());
    let (engine, thread) = engine::spawn(
        data.join("chrome"),
        Box::new(move |v| {
            if v["ev"] == "state" {
                let _ = media_tx.send(v.clone());
            }
            let _ = ui2.send(Msg::Js(v));
            if let Some(c) = ctx2.get() {
                c.request_repaint();
            }
        }),
    );
    let remote = Remote { engine: engine.clone(), resume: Arc::default(), ui, ctx };
    let r = remote.clone();
    std::thread::spawn(move || media(r, media_rx));
    let r = remote.clone();
    std::thread::spawn(move || {
        for s in listener.incoming().flatten() {
            serve_one(&r, s);
        }
    });

    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../icona.png"))?;
    let mut glow = eframe::egui_glow::GlowConfiguration::default();
    glow.vsync = false; // a finestra nascosta il vsync bloccherebbe tutto; i fotogrammi li limita app.rs
    // LARP_MISURA=820x560 solo per le prove
    let misura = std::env::var("LARP_MISURA").ok().and_then(|m| { let (w, h) = m.split_once('x')?; Some([w.parse().ok()?, h.parse().ok()?]) }).unwrap_or([1180., 760.]);
    let opt = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("larp-music").with_app_id("larp-music").with_icon(icon)
            .with_decorations(false).with_inner_size(misura).with_min_inner_size([820., 560.]),
        glow_options: glow,
        persist_window: false,
        ..Default::default()
    };
    let res = eframe::run_native("larp-music", opt, Box::new(move |cc| {
        let _ = remote.ctx.set(cc.egui_ctx.clone());
        Ok(Box::new(app::App::new(cc, data, remote, rx)?))
    }));
    engine.quit();
    let _ = thread.join();
    let _ = std::fs::remove_file(sock);
    res.map_err(|e| e.to_string().into())
}

fn serve_one(r: &Remote, mut s: UnixStream) {
    let _ = s.set_read_timeout(Some(Duration::from_secs(1)));
    let mut l = String::new();
    if BufReader::new(&s).read_line(&mut l).is_err() {
        return;
    }
    match l.trim() {
        "mostra" => {
            if let Some(c) = r.ctx.get() {
                c.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                c.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
        }
        "play" => r.cmd("toggle"),
        c @ ("next" | "prev") => r.cmd(c),
        // Solo per le prove automatiche.
        c if std::env::var_os("LARP_PROVA").is_some() => {
            let (tx, rx) = channel();
            r.msg(Msg::Prova(c.to_owned(), tx));
            let _ = writeln!(s, "{}", rx.recv_timeout(Duration::from_secs(3)).unwrap_or("nessuna risposta".into()));
        }
        _ => {}
    }
}

/// Tasti multimediali e riquadro di GNOME (MPRIS).
fn media(r: Remote, rx: std::sync::mpsc::Receiver<Value>) {
    let name = std::env::var("LARP_MPRIS").unwrap_or("larp_music".into());
    let cfg = PlatformConfig { dbus_name: &name, display_name: "larp-music", hwnd: None };
    let Ok(mut c) = MediaControls::new(cfg) else { return };
    let r2 = r.clone();
    if c.attach(move |e| match e {
        MediaControlEvent::Play | MediaControlEvent::Pause | MediaControlEvent::Toggle => r2.cmd("toggle"),
        MediaControlEvent::Next => r2.cmd("next"),
        MediaControlEvent::Previous => r2.cmd("prev"),
        MediaControlEvent::Raise => {
            if let Some(c) = r2.ctx.get() {
                c.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
        }
        _ => {}
    }).is_err() {
        return;
    }
    let mut last = String::new();
    for v in rx {
        let n = &v["now"];
        let id = n["id"].as_str().unwrap_or("");
        if id.is_empty() {
            continue;
        }
        if id != last {
            last = id.to_owned();
            let art = app::art_url(n["art"].as_str().unwrap_or(""), 512);
            let _ = c.set_metadata(MediaMetadata {
                title: n["name"].as_str(), artist: n["artist"].as_str(), album: n["album"].as_str(),
                cover_url: (!art.is_empty()).then_some(art.as_str()),
                duration: v["d"].as_f64().filter(|d| *d > 0.).map(Duration::from_secs_f64),
            });
        }
        let progress = v["t"].as_f64().map(|t| MediaPosition(Duration::from_secs_f64(t.max(0.))));
        let _ = c.set_playback(if v["playing"] == true { MediaPlayback::Playing { progress } } else { MediaPlayback::Paused { progress } });
    }
}

/// Fotografa la finestra (solo per le prove).
pub fn foto(ctx: &egui::Context, path: String, tx: Sender<String>) {
    let cb = egui::ScreenshotCallback::new(move |im: Arc<egui::ColorImage>| {
        let px: Vec<u8> = im.pixels().iter().flat_map(|c| c.to_array()).collect();
        let r = image::save_buffer(&path, &px, im.resolution()[0] as u32, im.resolution()[1] as u32, image::ColorType::Rgba8);
        let _ = tx.send(r.map_or_else(|e| e.to_string(), |()| "ok".into()));
    });
    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(cb));
}
