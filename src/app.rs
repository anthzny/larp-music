//! Interfaccia.
use crate::artista::Artista;
use crate::dati::{Row, Store, rows, tempo};
use crate::gfx::{Gfx, Params};
use crate::scatola::{Conti, Scatola};
use crate::tema::{self, Tema, acc, buio, caldo, dim, fg, medio, pieno, rampa};
use crate::{Msg, Remote};
use crate::testi::{self, Verso};
use crate::vetro::Vetro;
use crate::regia::{Regia, Comando, MODI};
use eframe::egui::{self, Align2, Color32, FontFamily, FontId, Key, Pos2, Rect, Sense, Ui, Vec2, pos2, vec2};
use eframe::{egui_glow, glow};
use eframe::glow::HasContext as _;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

mod artista;
mod cielo;
mod impostazioni;
mod lastre;
mod liquido;
mod nastro;
mod nera;
mod immagini;
mod tessere;
mod vetrina;

use artista::Pagina;
use immagini::Per;
use impostazioni::{Pannello, Prefs};
use liquido::liscio;
use lastre::{Pasta, bianco};

const ROW: f32 = 44.;

/// Cosa occupa la finestra.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Dove { Elenco, Impostazioni, Scatola, Galassia }

struct View {
    key: &'static str,
    name: &'static str,
    path: &'static str,
    mine: bool,
    limit: usize,
}
const VIEWS: [View; 7] = [
    View { key: "playlist", name: "playlists", path: "/v1/me/library/playlists", mine: true, limit: 100 },
    View { key: "aggiunti", name: "recently added", path: "/v1/me/library/recently-added", mine: true, limit: 25 },
    View { key: "recenti", name: "history", path: "/v1/me/recent/played/tracks", mine: true, limit: 30 },
    View { key: "album", name: "albums", path: "/v1/me/library/albums", mine: true, limit: 100 },
    View { key: "brani", name: "songs", path: "/v1/me/library/songs", mine: true, limit: 100 },
    View { key: "classifica", name: "charts", path: "", mine: false, limit: 100 },
    View { key: "coda", name: "queue", path: "", mine: false, limit: 0 },
];

/// Cosa fare con la risposta a una richiesta.
enum Want {
    Page { key: String, path: String, limit: usize, off: usize, acc: Vec<Row> },
    Chart { key: String },
    Search { term: String, t0: Instant },
    Queue,
    Info(String),
    Testi { id: String, cat: String, parole: bool },
    Cielo { off: usize, acc: Vec<Row> },
    Artista { id: String },
    Autori,       // di chi è la riga da cui si è aperta la pagina
    Nome(String), // artista cercato per nome dal terminale
}

enum Attesa {
    Cerca,
    Suona(Vec<Row>, usize, f64),
    Artista,
    Nome(String),
}

struct Back {
    rows: Vec<Row>,
    sel: usize,
    path: String,
    capo: usize,
    top: f32,
    dove: Dove,
    pagina: Option<Pagina>,
}

/// Come si disegna una riga.
struct Aspetto<'a> { n: usize, scelta: bool, sopra: bool, k: f32, secondo: &'a str, mini: Option<egui::TextureId>, stretta: bool }

pub fn art_url(u: &str, n: u32) -> String {
    let n = n.to_string();
    u.replace("{w}", &n).replace("{h}", &n).replace("{c}", "bb").replace("{f}", "jpg")
}

pub struct App {
    rx: Receiver<Msg>,
    remote: Remote,
    store: Store,
    punto: Store, // a che secondo si è: cambia di continuo, sta in un file suo
    gfx: Gfx,
    lente: Vetro,
    vetroso: f32, // 1 col tema di vetro
    barra_x: f32, // dove finiscono le voci in alto
    liquido: liquido::Liquido,
    t0: Instant,
    first: Option<u128>,
    log: VecDeque<(f32, String)>,
    // lettore
    ready: bool,
    auth: bool,
    sf: String,
    playing: bool,
    shuffle: bool,
    repeat: u64,
    pos: f64,
    dur: f64,
    vol: f32,
    muto: bool,
    vol_vero: f32,
    vol_at: Option<Instant>,
    pos_at: Instant,
    versi: Vec<Verso>,
    versi_si: bool,
    testi_at: Option<Instant>, // quando si è chiesto il testo che non è ancora arrivato
    info: Vec<(&'static str, String)>,
    info_id: String,
    info_at: Option<Instant>,
    caricato: Instant,
    pixel: Vec<u8>,
    now: Row,
    preview: bool,
    // elenco
    view: String,
    path: String,
    capo: usize, // da qui comincia l'ultimo pezzo del percorso, quello scritto in grande
    rows: Vec<Row>,
    sel: usize,
    trail: Vec<Back>,
    pagina: Option<Pagina>,
    volto: f32, // 0 la copertina, 1 il volto dell'artista
    autori: Vec<Row>, // artisti del brano in ascolto
    cartella: PathBuf,
    note: String,
    top: f32,
    page: f32,
    jump: Option<f32>,
    wants: HashMap<u64, (u64, Want)>,
    rid: u64,
    token: u64,
    q: String,
    search_at: Option<Instant>,
    attesa: Vec<Attesa>, // chiesto prima che il lettore fosse pronto
    spariti: HashSet<String>, // brani che Apple Music non ha più, scoperti provando a suonarli
    focus_q: bool,
    cerca_viva: bool, // la ricerca è partita e non è ancora tornata
    invio_dopo: bool, // invio premuto prima dei risultati
    seeking: Option<f32>,
    // scena
    arts: (Sender<immagini::Arrivo>, Receiver<immagini::Arrivo>),
    mini: HashMap<String, immagini::Mini>,
    art: String,
    pixel_di: String, // la copertina che sta in `pixel`
    mostrata: String, // l'immagine che sta sulla scheda video
    immagine_at: Instant,
    rifai: bool, // brano nuovo con la stessa copertina: si decripta su sé stessa
    attiva: bool, // la finestra ha il fuoco
    has_art: bool,
    changed: Instant,
    clicked: Instant,
    click: [f32; 2],
    mouse: Vec2,
    time: f32,
    last_frame: Instant,
    real: bool,
    wide: bool,
    show_log: bool,
    still: bool,
    shots: Vec<(String, Sender<String>)>,
    frames: u64,
    mosse: u64,         // per le prove: movimenti del mouse
    cause: Vec<String>, // e chi ha chiesto l'ultimo fotogramma
    regia: Regia,
    // scelte e pannelli
    prefs: Prefs,
    dove: Dove,
    imp: Pannello,
    tinta: (Tema, Tema, Instant), // da, a, quando
    tema_album: Option<Tema>,
    nastro: nastro::Nastro,
    cielo: cielo::Spazio,
    cielo_store: Store,
    scatola: Scatola,
    conti: Option<(Instant, Conti)>,
    cancella_at: Option<Instant>,
    vetrina: Option<Instant>,
    cartolina: Option<(Option<Sender<String>>, u8)>, // chi aspetta la risposta e fotogrammi già in posa
    lampo: Option<(Instant, String, bool)>, // da quando, testo, se è una foto
    a_cielo: bool, // in questo fotogramma si vede la galassia
    veste: f32, // 0 quando resta solo la scena, 1 con i comandi e le lastre
    nudo: bool, // solo scena e titolo: riposo, vetrina, cartolina
}

fn font(f: &str, size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(f.into()))
}

fn setup(ctx: &egui::Context) {
    let mut d = egui::FontDefinitions::empty();
    for (n, b) in [
        ("titolo", include_bytes!("../font/bricolage-grotesque.ttf").as_slice()),
        ("testo", include_bytes!("../font/hanken-grotesk.ttf")),
        ("mono", include_bytes!("../font/mono.ttf")),
    ] {
        d.font_data.insert(n.into(), Arc::new(egui::FontData::from_static(b)));
        d.families.insert(FontFamily::Name(n.into()), vec![n.into(), "testo".into(), "mono".into()]);
    }
    d.families.insert(FontFamily::Proportional, vec!["testo".into(), "mono".into()]);
    d.families.insert(FontFamily::Monospace, vec!["mono".into(), "testo".into()]);
    ctx.set_fonts(d);
    ctx.set_theme(egui::Theme::Dark);
    colora(ctx);
}

/// I colori del tema dentro i pezzi di egui: selezione e cursore.
fn colora(ctx: &egui::Context) {
    ctx.all_styles_mut(|s| {
        s.visuals.selection.bg_fill = pieno().gamma_multiply(0.6);
        s.visuals.selection.stroke.color = fg();
        s.visuals.text_cursor.stroke.color = acc();
        s.visuals.text_cursor.blink = false;
        s.visuals.extreme_bg_color = Color32::TRANSPARENT;
        s.visuals.widgets.inactive.bg_fill = pieno().gamma_multiply(0.7);
        s.visuals.widgets.hovered.bg_fill = pieno();
        s.visuals.widgets.active.bg_fill = acc();
        s.visuals.widgets.inactive.fg_stroke.color = pieno();
        s.visuals.widgets.hovered.fg_stroke.color = acc();
        s.visuals.widgets.active.fg_stroke.color = acc();
    });
}

/// Rettangolo sfumato in orizzontale lungo i colori dati.
fn sfuma(p: &egui::Painter, r: Rect, col: &[Color32]) {
    let mut m = egui::Mesh::default();
    for (i, c) in col.iter().enumerate() {
        let x = r.left() + r.width() * i as f32 / (col.len() - 1) as f32;
        m.colored_vertex(pos2(x, r.top()), *c);
        m.colored_vertex(pos2(x, r.bottom()), *c);
        if i > 0 {
            let n = i as u32 * 2;
            m.add_triangle(n - 2, n - 1, n);
            m.add_triangle(n - 1, n + 1, n);
        }
    }
    p.add(m);
}

/// Alone morbido attorno a un rettangolo.
fn alone(p: &egui::Painter, r: Rect, raggio: u8, blur: u8, c: Color32) {
    p.add(egui::Shadow { offset: [0, 0], blur, spread: 0, color: c }.as_shape(r, raggio));
}

/// Testo su una riga, tagliato con i puntini.
fn line(ui: &Ui, pos: Pos2, a: Align2, text: &str, f: FontId, c: Color32, w: f32) -> Rect {
    let mut j = egui::text::LayoutJob::simple_singleline(text.to_owned(), f, c);
    j.wrap = egui::text::TextWrapping::truncate_at_width(w.max(1.));
    let g = ui.painter().layout_job(j);
    let r = a.anchor_size(pos, g.size());
    ui.painter().galley(r.min, g, c);
    r
}

/// La coda senza i brani spariti, da dove parte e se è ancora il brano scelto. None: da lì in poi non resta nulla.
fn senza(mut q: Vec<Row>, start: usize, spariti: &HashSet<String>) -> Option<(Vec<Row>, usize, bool)> {
    let c_e = |r: &Row| !spariti.contains(&r.play);
    let uguale = q.get(start).is_some_and(c_e);
    let i = q.iter().take(start).filter(|r| c_e(r)).count();
    q.retain(c_e);
    (i < q.len()).then_some((q, i, uguale))
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, data: PathBuf, remote: Remote, rx: Receiver<Msg>) -> Result<Self, String> {
        setup(&cc.egui_ctx);
        let gl = cc.gl.as_ref().ok_or("the graphics card gives no OpenGL context")?;
        let store = Store::open(data.join("memoria.json"));
        let punto = Store::open(data.join("posizione.json"));
        let now = Instant::now();
        // finché non lo sceglie nelle impostazioni, vale quello di GNOME
        let still = store.get("quiete").as_bool().unwrap_or_else(|| std::process::Command::new("gsettings")
            .args(["get", "org.gnome.desktop.interface", "enable-animations"])
            .output().is_ok_and(|o| o.stdout.starts_with(b"false")));
        let prefs = Prefs::leggi(store.get("prefs"));
        // i colori dell'ultimo album valgono anche prima che arrivi una copertina
        let tema_album = Tema::leggi(store.get("tinte"));
        let tinta = Tema::numero(prefs.tema, tema_album.as_ref());
        tema::metti(tinta);
        colora(&cc.egui_ctx);
        let mut a = Self {
            rx, remote, gfx: Gfx::new(gl)?, lente: Vetro::new(gl)?, vetroso: if prefs.tema == tema::VETRO { 1. } else { 0. }, barra_x: 0., liquido: liquido::Liquido::default(), t0: now, first: None, log: VecDeque::new(), punto, ready: false,
            auth: store.get("auth") == true, sf: "it".into(), playing: false, shuffle: false, repeat: 0, pos: 0., dur: 0.,
            vol: store.get("vol").as_f64().unwrap_or(1.) as f32, muto: false, vol_vero: 1., vol_at: None, pos_at: now,
            versi: vec![], versi_si: store.get("testi") != false, testi_at: None, info: vec![], info_id: String::new(), info_at: None, caricato: now, pixel: vec![], now: Row::default(), preview: false,
            view: String::new(), path: "~".into(), capo: 0, rows: vec![], sel: 0, trail: vec![], pagina: None, volto: 0., autori: vec![], cartella: data.join("artisti"), note: "Connecting to Apple Music…".into(),
            top: 0., page: 400., jump: None, wants: HashMap::new(), rid: 0, token: 0, q: String::new(), search_at: None, attesa: vec![], spariti: HashSet::new(),
            focus_q: false, cerca_viva: false, invio_dopo: false, seeking: None, arts: channel(), mini: HashMap::new(), art: String::new(), pixel_di: String::new(), mostrata: String::new(), immagine_at: now, rifai: false, attiva: true, has_art: false, changed: now,
            clicked: now - Duration::from_secs(9), click: [0.5; 2], mouse: Vec2::ZERO, time: 0., last_frame: now,
            real: store.get("vera") == true, wide: false, show_log: store.get("registro") != false, still, shots: vec![], frames: 0, mosse: 0, cause: vec![], store, regia: Regia::new(),
            prefs, dove: Dove::Elenco, imp: Pannello::default(), tinta: (tinta, tinta, now), tema_album, nastro: nastro::Nastro::default(), cielo: cielo::Spazio::default(),
            cielo_store: Store::open(data.join("galassia.json")), scatola: Scatola::apri(data.join("scatola-nera.jsonl"), prefs.scatola), conti: None, cancella_at: None,
            vetrina: None, cartolina: None, lampo: None, a_cielo: false, nudo: false, veste: 1.,
        };
        let last = a.store.rows("coda");
        if let Some(r) = last.get(a.store.get("coda_i").as_u64().unwrap_or(0) as usize) {
            a.dur = r.ms / 1000.;
            a.pos = a.punto.get("t").as_f64().or(a.store.get("coda_t").as_f64()).unwrap_or(0.);
            a.set_now(r.clone());
            a.remote.resume.store(true, Relaxed);
        }
        if let Some(v) = VIEWS.iter().find(|v| a.store.get("vista") == v.key) {
            let r = a.store.rows(&format!("c:{}", v.key));
            if !r.is_empty() {
                (a.view, a.rows, a.note) = (v.key.into(), r, String::new());
                a.vai("~", v.name);
            }
        }
        a.regia.scheda = unsafe { gl.get_parameter_string(glow::RENDERER) }; // SAFETY: contesto corrente
        a.regia.riposo_dopo = a.prefs.riposo_s();
        a.regia.modo = a.store.get("scena").as_u64().unwrap_or(0) as usize % MODI.len();
        a.say(format!("process {}, gpu {}", std::process::id(), a.regia.scheda));
        Ok(a)
    }

    fn say(&mut self, t: impl Into<String>) {
        if self.log.len() == 200 {
            self.log.pop_front();
        }
        self.log.push_back((self.t0.elapsed().as_secs_f32(), t.into()));
    }
    fn send(&self, v: Value) {
        self.remote.engine.send(v);
    }
    fn ask(&mut self, want: Want, mut v: Value) {
        self.rid += 1;
        v["rid"] = self.rid.into();
        self.wants.insert(self.rid, (self.token, want));
        self.send(v);
    }

    /* ---------- messaggi ---------- */
    fn on(&mut self, m: Value) {
        match m["ev"].as_str().unwrap_or("") {
            "log" => self.say(m["text"].as_str().unwrap_or("").to_owned()),
            "cartolina" => {
                let t = m["text"].as_str().unwrap_or("").to_owned();
                self.lampo = Some((Instant::now(), t.clone(), true));
                self.say(t);
            }
            "giri" => {
                self.pos = self.adesso(); // si riparte dal punto raggiunto alla velocità di prima
                self.pos_at = Instant::now();
                self.nastro.giri = m["v"].as_f64().unwrap_or(1.) as f32;
            }
            "down" => {
                (self.ready, self.playing) = (false, false);
                self.wants.clear();
                self.cerca_viva = false;
                self.segui_ascolto();
                self.nastro.frena = false;
                (self.cielo.in_arrivo, self.nastro.pezzo) = (None, None);
            }
            "ready" => {
                self.ready = true;
                self.regia.bitrate = m["bitrate"].as_u64().unwrap_or(0);
                self.set_auth(m["auth"] == true);
                if let Some(s) = m["sf"].as_str() {
                    self.sf = s.into();
                }
                self.say(format!("apple player {} ready, up to {} kbps", m["version"].as_str().unwrap_or("?"), m["bitrate"]));
                self.say(if self.auth { "account connected" } else { "no account: previews only" });
                self.send(json!({"cmd": "vol", "v": if self.muto { 0. } else { self.vol }}));
                self.manda_nastro();
                if self.dove == Dove::Galassia { self.prepara_cielo(); }
                let v = self.store.get("vista").as_str().unwrap_or("").to_owned();
                let attesa = std::mem::take(&mut self.attesa);
                if !attesa.iter().any(|a| matches!(a, Attesa::Cerca)) && self.trail.is_empty() {
                    let dove = self.dove; // chi ha già aperto un pannello ci resta
                    self.go(&v);
                    self.dove = dove;
                }
                for a in attesa {
                    match a {
                        Attesa::Cerca => self.search(),
                        Attesa::Suona(q, i, t) => self.play_from(q, i, t),
                        Attesa::Artista => self.carica_artista(),
                        Attesa::Nome(n) => self.cerca_artista(n),
                    }
                }
            }
            "state" => {
                self.set_auth(m["auth"] == true);
                self.playing = m["playing"] == true;
                self.shuffle = m["shuffle"].as_u64().unwrap_or(0) > 0;
                self.repeat = m["repeat"].as_u64().unwrap_or(0);
                self.vol_vero = m["vol"].as_f64().unwrap_or(1.) as f32;
                self.nastro.giri = m["giri"].as_f64().unwrap_or(1.) as f32;
                self.nastro.frena = m["frena"] == true;
                self.nastro.passo = m["passo"].as_f64();
                self.nastro.tono = m["tono"] == true;
                self.nastro.pezzo = m["loop"][0].as_f64().zip(m["loop"][1].as_f64());
                if m["now"]["name"].is_string() {
                    self.preview = m["preview"] == true;
                    let mut r = Row::item(&m["now"]);
                    if r.art.is_empty() && r.name == self.now.name {
                        r.art = self.now.art.clone();
                    }
                    self.set_now(r);
                    self.on_time(&m);
                }
                self.segui_ascolto();
            }
            "time" => self.on_time(&m),
            "saltati" => self.saltati(&m),
            "pid" => self.regia.chrome = m["pid"].as_u64().unwrap_or(0) as u32,
            "bitrate" => self.regia.bitrate = m["v"].as_u64().unwrap_or(0),
            "net" if m["drm"] == true => self.regia.licenza = m["ms"].as_f64(),
            "net" => {
                self.regia.kb += m["kb"].as_f64().unwrap_or(0.);
                self.regia.pezzi += 1;
            }
            "reply" => {
                let Some((tok, want)) = self.wants.remove(&m["rid"].as_u64().unwrap_or(0)) else { return };
                let want = match want {
                    Want::Cielo { off, acc } => return self.arriva_cielo(off, acc, &m),
                    Want::Artista { id } => return self.risposta_artista(&id, &m),
                    w => w,
                };
                if let Want::Info(id) | Want::Testi { id, .. } = &want {
                    if *id == self.info_id {
                        self.brano(&want, &m);
                    }
                    return;
                }
                if tok != self.token {
                    return;
                }
                self.cerca_viva &= !matches!(want, Want::Search { .. });
                if matches!(want, Want::Autori) { return self.arrivano_autori(&m); }
                if let Some(e) = m["error"].as_str() {
                    self.say(format!("error: {e}"));
                    if self.rows.is_empty() {
                        self.note = format!("Could not load: {e}");
                    }
                    return;
                }
                self.reply(want, &m["data"]);
            }
            _ => {}
        }
    }

    fn set_auth(&mut self, a: bool) {
        self.auth = a;
        self.store.set("auth", a.into());
    }

    fn on_time(&mut self, m: &Value) {
        self.pos = m["t"].as_f64().unwrap_or(0.);
        self.pos_at = Instant::now();
        self.dur = m["d"].as_f64().unwrap_or(0.);
        self.segui_ascolto();
        if self.playing && self.pos as u64 % 5 == 0 {
            if let Some(i) = self.store.rows("coda").iter().position(|r| r.name == self.now.name) {
                self.store.set("coda_i", i.into());
                self.punto.set("t", (self.pos as u64).into());
            }
        }
    }

    fn reply(&mut self, want: Want, d: &Value) {
        match want {
            Want::Page { key, path, limit, off, mut acc } => {
                let first = off == 0;
                acc.extend(rows(&d["data"]));
                let more = d["next"].is_string() && off + limit < 5000;
                if acc.len() >= self.rows.len() || !more {
                    self.show(acc.clone(), !first || !self.rows.is_empty());
                }
                if more {
                    self.page(key, path, limit, off + limit, acc);
                } else {
                    self.done(&key);
                }
            }
            Want::Chart { key } => {
                self.show(rows(&d["results"]["songs"][0]["data"]), true);
                self.done(&key);
            }
            Want::Queue => {
                self.show(d.as_array().into_iter().flatten().map(Row::item).collect(), false);
                self.done("coda");
            }
            Want::Info(_) | Want::Testi { .. } | Want::Cielo { .. } | Want::Artista { .. } | Want::Autori => {}
            Want::Nome(n) => self.trovato_artista(&n, rows(&d["results"]["artists"]["data"])),
            Want::Search { term, t0 } => {
                // prima gli artisti che si chiamano così, poi le canzoni
                let mut r = crate::artista::pertinenti(rows(&d["results"]["artists"]["data"]), &term);
                let artisti = r.len();
                r.extend(rows(&d["results"]["songs"]["data"]));
                for k in ["albums", "playlists"] {
                    r.extend(rows(&d["results"][k]["data"]).into_iter().take(10));
                }
                self.view.clear();
                self.trail.clear();
                self.pagina = None;
                self.vai("~", "search");
                self.say(format!("{} results for “{term}” in {} ms", r.len(), t0.elapsed().as_millis()));
                self.show(r, false);
                // il nome esatto di un artista apre la sua pagina, tutto il resto suona
                let suo = self.rows.first().is_some_and(|r| r.artista() && r.name.to_lowercase() == term.to_lowercase());
                self.sel = if suo || artisti == self.rows.len() { 0 } else { artisti };
                if self.rows.is_empty() {
                    self.note = format!("No results for “{term}”.");
                }
                if std::mem::take(&mut self.invio_dopo) { self.enter(); }
            }
        }
    }

    /// Scheda e testo del brano, chiesti a ogni cambio.
    fn chiedi_brano(&mut self) {
        let id = self.now.id.clone();
        if id.is_empty() || id == self.info_id || !self.ready {
            return;
        }
        self.info_id = id.clone();
        self.info.clear();
        self.autori.clear();
        self.metti_versi(vec![]);
        self.testi_at = Some(Instant::now());
        let path = if id.starts_with("i.") { format!("/v1/me/library/songs/{id}/catalog") } else { format!("/v1/catalog/{}/songs/{id}", self.sf) };
        self.ask(Want::Info(id), json!({"cmd": "api", "path": path, "params": {"include": "albums,artists", "l": "en-GB"}}));
    }

    fn brano(&mut self, want: &Want, m: &Value) {
        let err = m["error"].is_string();
        let x = &m["data"]["data"][0];
        let a = &x["attributes"];
        self.testi_at = None;
        match want {
            Want::Info(id) if !err => {
                self.autori = rows(&x["relationships"]["artists"]["data"]);
                let al = &x["relationships"]["albums"]["data"][0]["attributes"];
                let t = |v: &Value| match v {
                    Value::String(s) => s.clone(),
                    Value::Array(l) => l.iter().filter_map(Value::as_str).filter(|s| *s != "Music" && *s != "Musica").fold(vec![], |mut v, s| { if !v.contains(&s) { v.push(s); } v }).join(", "),
                    Value::Number(n) => n.to_string(),
                    _ => String::new(),
                };
                self.info = [
                    ("album", t(&a["albumName"])), ("released", t(&a["releaseDate"])), ("writers", t(&a["composerName"])), ("genre", t(&a["genreNames"])),
                    ("label", t(&al["recordLabel"])), ("track", t(&a["trackNumber"])), ("isrc", t(&a["isrc"])), ("upc", t(&al["upc"])),
                    ("audio", t(&a["audioTraits"])), ("language", t(&a["audioLocale"])), ("catalog", t(&x["id"])), ("rights", t(&al["copyright"])),
                ].into_iter().filter(|(_, v)| !v.is_empty()).collect();
                if let Some(i) = a["isrc"].as_str() {
                    self.say(format!("intercepted {i}, released {}", a["releaseDate"].as_str().unwrap_or("?")));
                }
                if self.auth && a["hasTimeSyncedLyrics"] != false && let Some(cat) = x["id"].as_str() {
                    self.chiedi_testo(id.clone(), cat.into(), true);
                }
            }
            Want::Testi { id, cat, parole } => {
                self.metti_versi(if err { vec![] } else { testi::leggi(a["ttml"].as_str().unwrap_or("")) });
                if !self.versi.is_empty() {
                    let modo = if self.versi.iter().any(|v| !v.parole.is_empty()) { "word by word" } else { "line by line" };
                    self.say(format!("lyrics decrypted {modo}, {} lines", self.versi.len()));
                } else if *parole {
                    self.chiedi_testo(id.clone(), cat.clone(), false); // senza sillabe: si prova quello a versi
                } else {
                    self.say(format!("no synced lyrics{}", m["error"].as_str().map(|e| format!(": {e}")).unwrap_or_default()));
                }
            }
            _ => {}
        }
    }

    fn metti_versi(&mut self, v: Vec<Verso>) {
        self.liquido.metti(&v);
        self.versi = v;
    }

    fn chiedi_testo(&mut self, id: String, cat: String, parole: bool) {
        let path = format!("/v1/catalog/{}/songs/{cat}/{}", self.sf, if parole { "syllable-lyrics" } else { "lyrics" });
        self.testi_at = Some(Instant::now());
        self.ask(Want::Testi { id, cat, parole }, json!({"cmd": "api", "path": path}));
    }

    /// Posizione continua: il lettore la manda una volta al secondo.
    fn adesso(&self) -> f64 {
        if self.playing || self.nastro.frena { self.pos + self.pos_at.elapsed().as_secs_f64().min(1.4) * f64::from(self.nastro.giri) } else { self.pos }
    }

    fn done(&mut self, key: &str) {
        if self.rows.is_empty() {
            self.note = "Nothing here.".into();
        }
        let r = std::mem::take(&mut self.rows);
        self.store.set_rows(&format!("c:{key}"), &r);
        self.rows = r;
    }

    fn show(&mut self, r: Vec<Row>, keep: bool) {
        self.rows = r;
        self.note.clear();
        if keep {
            self.sel = self.sel.min(self.rows.len().saturating_sub(1));
        } else {
            (self.sel, self.jump) = (0, Some(0.));
            self.caricato = Instant::now();
        }
    }

    /* ---------- navigazione ---------- */
    /// Il percorso: tutto tranne l'ultimo pezzo in piccolo, l'ultimo in grande.
    fn vai(&mut self, padre: &str, nome: &str) {
        self.path = format!("{padre}/{nome}");
        self.capo = padre.len() + 1;
    }
    /// Mette da parte quello che si vede, per poterci tornare.
    fn spingi(&mut self) {
        let mut pagina = self.pagina.take();
        if let Some(p) = &mut pagina { p.posa(); }
        self.trail.push(Back { rows: std::mem::take(&mut self.rows), sel: self.sel, path: self.path.clone(), capo: self.capo, top: self.top, dove: self.dove, pagina });
        (self.dove, self.wide) = (Dove::Elenco, false);
    }
    fn cached(&mut self, key: &str) {
        self.token += 1;
        let r = self.store.rows(&format!("c:{key}"));
        self.show(r, false);
        if self.rows.is_empty() {
            self.note = "Loading…".into();
        }
    }
    fn page(&mut self, key: String, path: String, limit: usize, off: usize, acc: Vec<Row>) {
        let v = json!({"cmd": "api", "path": path, "params": {"limit": limit, "offset": off}});
        self.ask(Want::Page { key, path, limit, off, acc }, v);
    }
    fn views(&self) -> impl Iterator<Item = &'static View> + use<> {
        let a = self.auth;
        VIEWS.iter().filter(move |v| a || !v.mine)
    }
    fn go(&mut self, key: &str) {
        let v = self.views().find(|v| v.key == key).or_else(|| self.views().next()).unwrap();
        let same = self.view == v.key && !self.rows.is_empty() && self.trail.is_empty();
        self.view = v.key.into();
        self.dove = Dove::Elenco;
        self.vai("~", v.name);
        self.pagina = None;
        self.trail.clear();
        self.store.set("vista", v.key.into());
        if same { self.token += 1 } else { self.cached(v.key) }
        if !self.ready {
            return;
        }
        match v.key {
            "coda" => self.ask(Want::Queue, json!({"cmd": "queue"})),
            "classifica" => {
                let v2 = json!({"cmd": "api", "path": format!("/v1/catalog/{}/charts", self.sf), "params": {"types": "songs", "limit": 100}});
                self.ask(Want::Chart { key: v.key.into() }, v2);
            }
            _ => self.page(v.key.into(), v.path.into(), v.limit, 0, vec![]),
        }
    }
    fn open(&mut self, r: Row) {
        if r.artista() { return self.apri_artista(r, vec![]); }
        self.spingi();
        let padre = std::mem::take(&mut self.path);
        self.vai(&padre, &r.name);
        let key = format!("{}{}", r.ty, r.id);
        self.cached(&key);
        if self.ready {
            let base = if r.ty.starts_with("library-") { "/v1/me/library".into() } else { format!("/v1/catalog/{}", self.sf) };
            let path = format!("{base}/{}/{}/tracks", r.ty.trim_start_matches("library-"), r.id);
            self.page(key, path, 100, 0, vec![]);
        }
    }
    fn back(&mut self) {
        if self.wide {
            self.wide = false;
        } else if let Some(b) = self.trail.pop() {
            self.token += 1;
            self.note.clear();
            (self.rows, self.sel, self.path, self.capo, self.jump) = (b.rows, b.sel, b.path, b.capo, Some(b.top));
            (self.dove, self.pagina) = (b.dove, b.pagina);
            self.torna_artista();
        }
    }
    fn step(&mut self, n: isize) {
        if self.in_pagina() { return self.passo_pagina(n); }
        self.sel = self.sel.saturating_add_signed(n).min(self.rows.len().saturating_sub(1));
        let y = self.sel as f32 * ROW;
        if y < self.top {
            self.jump = Some(y);
        } else if y + ROW > self.top + self.page {
            self.jump = Some(y + ROW - self.page);
        }
    }
    fn enter(&mut self) {
        if self.in_pagina() && self.invio_pagina() { return; }
        let Some(r) = self.rows.get(self.sel).cloned() else { return };
        if !r.song {
            return self.open(r);
        }
        if r.play.is_empty() {
            return self.say(format!("“{}” is not available", r.name));
        }
        let (from, to) = (self.sel.saturating_sub(20), (self.sel + 100).min(self.rows.len()));
        let ok = |r: &&Row| r.song && !r.play.is_empty();
        let start = self.rows[from..self.sel].iter().filter(ok).count();
        let q: Vec<Row> = self.rows[from..to].iter().filter(ok).cloned().collect();
        self.play_from(q, start, 0.);
    }
    fn play_from(&mut self, q: Vec<Row>, start: usize, at: f64) {
        if !self.ready {
            self.attesa.retain(|a| matches!(a, Attesa::Cerca));
            self.attesa.push(Attesa::Suona(q, start, at));
            return self.say("it starts as soon as the player connects");
        }
        let scelto = q[start].name.clone();
        let Some((q, start, uguale)) = senza(q, start, &self.spariti) else { return self.sparito(&scelto) };
        let at = if uguale { at } else { self.sparito(&scelto); 0. };
        self.store.set_rows("coda", &q);
        self.store.set("coda_rotta", false.into());
        self.cielo.rotta.clear();
        self.store.set("coda_i", start.into());
        self.punto.set("t", at.into());
        self.remote.resume.store(false, Relaxed);
        self.set_now(q[start].clone());
        (self.pos, self.dur) = (at, q[start].ms / 1000.);
        let ids: Vec<&str> = q.iter().map(|r| r.play.as_str()).collect();
        self.send(json!({"cmd": "play", "ids": ids, "start": start, "at": at}));
    }
    /// Il motore ha tolto dalla coda i brani che Apple Music non ha più: si tolgono anche qui.
    fn saltati(&mut self, m: &Value) {
        let q = self.store.rows("coda");
        let i = self.store.get("coda_i").as_u64().unwrap_or(0) as usize;
        self.spariti.extend(m["ids"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned));
        let via: Vec<&str> = q.iter().filter(|r| self.spariti.contains(&r.play)).map(|r| r.name.as_str()).collect();
        if !via.is_empty() { self.say(format!("skipped, no longer on apple music: {}", via.join(", "))); }
        let scelto = q.get(i).map(|r| r.name.clone()).unwrap_or_default();
        match senza(q, i, &self.spariti) {
            Some((q, i, uguale)) => {
                self.store.set_rows("coda", &q);
                self.store.set("coda_i", i.into());
                if !uguale { self.sparito(&scelto); }
            }
            None => self.sparito(&scelto),
        }
        let (g, spariti) = (&self.cielo.g, &self.spariti);
        self.cielo.rotta.retain(|i| !spariti.contains(&g.stelle[*i].riga.play));
    }
    fn sparito(&mut self, nome: &str) {
        self.lampo = Some((Instant::now(), format!("“{nome}” is no longer on apple music"), false));
    }
    fn toggle(&mut self) {
        if self.remote.resume.load(Relaxed) {
            let q = self.store.rows("coda");
            let i = self.store.get("coda_i").as_u64().unwrap_or(0) as usize;
            if i < q.len() {
                // è la stessa coda: se veniva dalla galassia resta una rotta
                let (era, rotta) = (self.store.get("coda_rotta") == true, std::mem::take(&mut self.cielo.rotta));
                self.play_from(q, i, self.pos);
                self.store.set("coda_rotta", era.into());
                self.cielo.rotta = rotta;
                return;
            }
        }
        self.pos = self.adesso();
        self.pos_at = Instant::now();
        self.playing = !self.playing;
        self.nastro.frena = !self.playing && self.prefs.freno > 0; // il motore conferma subito dopo
        self.send(json!({"cmd": "toggle"}));
    }
    fn seek(&mut self, t: f64) {
        self.pos = t.clamp(0., self.dur.max(0.));
        self.pos_at = Instant::now();
        self.send(json!({"cmd": "seek", "t": self.pos}));
    }
    fn set_vol(&mut self, v: f32) {
        self.vol = v.clamp(0., 1.);
        self.muto = false;
        self.store.set("vol", self.vol.into());
        self.send(json!({"cmd": "vol", "v": self.vol}));
    }
    /// Come set_vol, ma con il numero grande sulla scena.
    fn volume(&mut self, v: f32) {
        self.vol_at = Some(Instant::now());
        self.set_vol((v * 100.).round() / 100.);
    }
    fn volume_fine(&mut self, d: f32) {
        self.vol_at = Some(Instant::now());
        self.set_vol(self.vol + d);
    }
    fn zitto(&mut self) {
        self.muto = !self.muto;
        self.vol_at = Some(Instant::now());
        self.send(json!({"cmd": "vol", "v": if self.muto { 0. } else { self.vol }}));
    }
    fn testi_si(&mut self) {
        self.versi_si = !self.versi_si;
        self.store.set("testi", self.versi_si.into());
        self.say(if self.versi_si { "lyrics on, in full window and in the galaxy" } else { "lyrics off" });
    }

    fn set_now(&mut self, r: Row) {
        if r.name != self.now.name {
            self.changed = Instant::now();
            (self.nastro.a, self.nastro.segno) = (None, None);
        }
        let nuovo = r.name != self.now.name;
        if !r.art.is_empty() && r.art != self.art {
            self.art = r.art.clone();
            self.scarica(Per::Copertina, &r.art, 640, None);
        } else if nuovo {
            self.rifai = true;
        }
        self.now = r;
    }

    fn key(&mut self, k: &str) {
        if self.vetrina.is_some() { return self.vetrina_no(); }
        if self.regia.tasto(k) { return self.say("overdrive"); } // la sequenza finisce con «a», che da sola apre l'artista
        match k {
            "su" | "giu" | "sinistra" | "destra" | "j" | "k" if self.dove == Dove::Impostazioni => self.frecce(k),
            "u" => {
                let suo = self.in_pagina();
                self.apri(Dove::Galassia);
                if suo { self.vola_dall_artista(); }
            }
            "a" => self.artista_qui(),
            "A" => self.artista_in_ascolto(),
            "x" => self.apri(Dove::Scatola),
            "," => self.apri(Dove::Impostazioni),
            "w" => self.vetrina_si(),
            "e" => self.cartolina_si(None),
            "y" => self.condividi(None),
            "o" => self.loop_tasto(),
            "z" => self.bomba_tasto(),
            "<" => self.velocita(self.prefs.vel - 0.05),
            ">" => self.velocita(self.prefs.vel + 0.05),
            "0" => self.velocita(1.),
            ":" => { self.regia.console = true; self.regia.focus = true; }
            "v" => self.scena((self.regia.modo + 1) % MODI.len()),
            "?" => self.regia.tasti = !self.regia.tasti,
            "d" => self.dossier(),
            "su" => self.step(-1),
            "giu" => self.step(1),
            "sinistra" | "destra" if self.in_pagina() && self.di_lato(if k == "destra" { 1 } else { -1 }) => {}
            "sinistra" => self.seek(self.pos - 10.),
            "destra" => self.seek(self.pos + 10.),
            "/" => {
                if self.in_pagina() { // si cerca sopra le sue canzoni, esc riporta alla pagina
                    let sue = self.rows.clone();
                    self.spingi();
                    self.rows = sue;
                    self.vai("~", "search");
                }
                (self.focus_q, self.wide, self.dove) = (true, false, Dove::Elenco);
            }
            " " => self.toggle(),
            "n" => self.send(json!({"cmd": "next"})),
            "p" => self.send(json!({"cmd": "prev"})),
            "s" => self.send(json!({"cmd": "shuffle"})),
            "r" => self.send(json!({"cmd": "repeat"})),
            "j" => self.step(1),
            "k" => self.step(-1),
            "g" => self.step(-1_000_000),
            "G" => self.step(1_000_000),
            "h" => self.back(),
            "+" => self.volume(self.vol + 0.05),
            "-" => self.volume(self.vol - 0.05),
            "m" => self.zitto(),
            "t" => self.testi_si(),
            "i" => self.info_at = if self.info_at.is_some() { None } else { Some(Instant::now()) },
            "f" => {
                self.wide = self.dove != Dove::Elenco || !self.wide;
                self.dove = Dove::Elenco;
            }
            "c" => {
                self.real = !self.real;
                self.store.set("vera", self.real.into());
            }
            "l" => {
                self.show_log = !self.show_log;
                self.store.set("registro", self.show_log.into());
            }
            "invio" if self.dove == Dove::Galassia => if let Some(i) = self.cielo.sopra { self.suona_stella(i); },
            "invio" => if self.dove == Dove::Elenco { self.enter(); },
            "esc" if self.regia.console => {
                self.regia.console = false;
                if let Some(ctx) = self.remote.ctx.get() {
                    ctx.memory_mut(|m| { if let Some(id) = m.focused() { m.surrender_focus(id); } });
                }
            }
            "esc" if self.regia.tasti => self.regia.tasti = false,
            "esc" if self.info_at.is_some() => self.info_at = None,
            "esc" if self.dove != Dove::Elenco => self.dove = Dove::Elenco,
            "esc" => self.back(),
            _ => {
                let n = k.parse::<usize>().unwrap_or(0);
                if n > 0 && let Some(v) = self.views().nth(n - 1) {
                    self.wide = false;
                    self.go(v.key);
                }
            }
        }
    }

    fn keys(&mut self, ui: &Ui) {
        if self.vetrina.is_some() {
            let tocco = ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Text(_) | egui::Event::Key { pressed: true, .. } | egui::Event::PointerButton { pressed: true, .. })));
            if tocco {
                self.vetrina_no();
                ui.input_mut(|i| i.events.clear()); // il tasto che la ferma non fa altro
            }
            return;
        }
        if self.regia.console || ui.memory(|m| m.focused().is_some()) {
            return;
        }
        for e in ui.input(|i| i.events.clone()) {
            match e {
                egui::Event::Text(t) => {
                    self.key(&t);
                    if t == ":" {
                        ui.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Text(s) if s == ":")));
                    }
                },
                egui::Event::Key { key, pressed: true, modifiers, .. } if !modifiers.any() => match key {
                    Key::ArrowDown => self.key("giu"),
                    Key::ArrowUp => self.key("su"),
                    Key::PageDown => self.step(10),
                    Key::PageUp => self.step(-10),
                    Key::Home => self.step(-1_000_000),
                    Key::End => self.step(1_000_000),
                    Key::ArrowLeft => self.key("sinistra"),
                    Key::ArrowRight => self.key("destra"),
                    Key::Enter => self.key("invio"),
                    Key::Escape => self.key("esc"),
                    Key::Backspace => self.key("esc"),
                    _ => {}
                },
                _ => {}
            }
        }
    }

    fn scena(&mut self, n: usize) {
        self.regia.modo = n;
        self.regia.cambio = Some(Instant::now());
        self.store.set("scena", n.into());
        self.say(format!("scene {}", MODI[n]));
    }

    fn quiete(&mut self, si: bool) {
        self.still = si;
        self.store.set("quiete", si.into());
    }

    /// Riposo solo sull'elenco: nei pannelli e nella galassia si sta facendo altro.
    fn riposa(&self) -> bool {
        self.dove == Dove::Elenco && self.vetrina.is_none() && self.regia.riposo(self.playing)
    }

    /// Porta i colori verso il tema scelto; true finché cambiano.
    fn tinge(&mut self, ctx: &egui::Context, n: usize) -> bool {
        let meta = Tema::numero(n, self.tema_album.as_ref());
        if self.tinta.1 != meta { self.tinta = (tema::adesso(), meta, Instant::now()); }
        let (da, a, quando) = self.tinta;
        let k = if self.still { 1. } else { (quando.elapsed().as_secs_f32() / 0.6).min(1.) };
        let t = da.verso(&a, k * k * (3. - 2. * k));
        if t != tema::adesso() {
            tema::metti(t);
            colora(ctx);
        }
        k < 1.
    }

    /// Tempo tra due fotogrammi quando qualcosa si muove.
    fn passo(&self) -> Duration {
        Duration::from_millis(if self.prefs.fps60 { 16 } else if self.attiva { 34 } else { 50 })
    }

    fn dossier(&mut self) {
        self.regia.dossier = !self.regia.dossier;
        if self.regia.dossier {
            self.regia.campione = Instant::now();
            self.regia.frames = self.frames;
            self.regia.fps = None;
        }
    }

    fn comando(&mut self, text: &str) {
        if self.vetrina.is_some() { self.vetrina_no(); }
        self.regia.sveglia();
        let response = match crate::regia::parse(text) {
            Some(Comando::Modo(n)) => { self.scena(n); String::new() }
            Some(Comando::Volume(v)) => { self.volume(v); format!("volume {:.0}", v * 100.) }
            Some(Comando::Salto(t)) if self.dur > 0. => { self.seek(t); format!("jumping to {}", tempo(self.pos)) }
            Some(Comando::Salto(_)) => "no song with a known length".into(),
            Some(Comando::Galassia) => { self.regia.console = false; self.dove = Dove::Elenco; self.apri(Dove::Galassia); String::new() }
            Some(Comando::Impostazioni) => { self.regia.console = false; self.dove = Dove::Elenco; self.apri(Dove::Impostazioni); String::new() }
            Some(Comando::Scatola) => { self.regia.console = false; self.dove = Dove::Elenco; self.apri(Dove::Scatola); String::new() }
            Some(Comando::Vetrina) => { self.vetrina_si(); String::new() }
            Some(Comando::Cartolina) => { self.regia.console = false; self.cartolina_si(None); String::new() }
            Some(Comando::Condividi) => { self.regia.console = false; self.condividi(None); String::new() }
            Some(Comando::Nastro(v)) => { self.velocita(v); format!("tape at {}", nastro::giri(self.prefs.vel)) }
            Some(Comando::Loop(_)) if self.dur <= 0. => "no song with a known length".into(),
            Some(Comando::Loop(p)) => { self.ripeti(p); String::new() }
            Some(Comando::Bomba(i)) => { self.innesca(i); String::new() }
            Some(Comando::Tema(n)) => { self.cambia_prefs(|p| p.tema = n); format!("theme {}", tema::NOMI[n]) }
            Some(Comando::Quiete) => { self.quiete(!self.still); format!("reduced motion {}", if self.still { "on" } else { "off" }) }
            Some(Comando::Overdrive) => { self.regia.turbo = Some(Instant::now()); if self.still { "overdrive is off: reduced motion".into() } else { "overdrive".into() } }
            Some(Comando::Riposo) => {
                self.regia.riposo_ora = true;
                self.dove = Dove::Elenco;
                "idle while playing, move the mouse to leave".into()
            }
            Some(Comando::Dossier) => { self.dossier(); format!("dossier {}", if self.regia.dossier { "open" } else { "closed" }) }
            Some(Comando::Stella) => { self.stella(); "thank you <3".into() }
            Some(Comando::Aiuto) => "star, share, search <text>, artist <name>, mode ascii|tunnel|vinyl|hologram|globe|helix|city, volume 0-100, mute, lyrics, intercept, jump m:ss, overdrive, idle, dossier, calm, keys, galaxy, black box, showcase, postcard, settings, theme <name>, tape 0.5-1.5, loop m:ss m:ss, loop off, self-destruct <minutes>|song|cancel".into(),
            Some(Comando::Muto) => { self.zitto(); String::new() }
            Some(Comando::Testi) => { self.testi_si(); String::new() }
            Some(Comando::Intercetta) => { self.info_at = Some(Instant::now()); self.regia.console = false; String::new() }
            Some(Comando::Tasti) => { self.regia.tasti = true; self.regia.console = false; String::new() }
            Some(Comando::Artista(n)) => { self.regia.console = false; self.cerca_artista(n); String::new() }
            Some(Comando::Cerca(t)) => { self.q = t; self.search(); String::new() }
            None => format!("“{}” does not exist, try help", text.trim()),
        };
        if !response.is_empty() { self.say(response.clone()); }
        self.regia.risposta = response;
    }

    /// Terminale che cade dall'alto, con il registro intero.
    fn console(&mut self, ui: &mut Ui, s: Rect) {
        let k = ui.ctx().animate_bool_with_time(ui.scope_id().with("console"), self.regia.console, if self.still { 0. } else { 0.16 });
        if k <= 0. { return; }
        let h = (s.height() * 0.46).round();
        let r = Rect::from_min_size(pos2(0., -h * (1. - k)), vec2(s.width(), h));
        let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("terminale"));
        let vetro = self.vetro();
        let mut t = ui.new_child(egui::UiBuilder::new().max_rect(r).layer_id(layer));
        t.interact(r, t.scope_id().with("fondo"), Sense::click());
        let p = t.painter();
        self.fondale(p, if vetro { r.shrink2(vec2(10., 0.)).translate(vec2(0., 8.)) } else { r }, 28., Pasta::Pannello, (0, 0.95), 1.);
        if !vetro { p.rect_filled(Rect::from_min_max(pos2(0., r.bottom() - 2.), r.max), 0, acc()); }
        let rows = ((h - if vetro { 88. } else { 70. }) / 19.) as usize;
        for (i, (at, l)) in self.log.iter().rev().take(rows).enumerate() {
            let y = r.bottom() - 58. - 19. * i as f32;
            p.text(pos2(28., y), Align2::LEFT_BOTTOM, format!("{at:8.2}"), font("mono", 13.), pieno());
            line(&t, pos2(112., y), Align2::LEFT_BOTTOM, l, font("mono", 13.), if i == 0 { fg() } else { dim() }, s.width() - 140.);
        }
        if !self.regia.console { return; }
        let y = r.bottom() - 32.;
        t.painter().text(pos2(28., y), Align2::LEFT_CENTER, ":", font("mono", 18.), acc());
        // il completamento si vede in trasparenza prima di premere tab
        let hint = crate::regia::COMANDI.iter().find(|c| !self.regia.testo.is_empty() && c.starts_with(self.regia.testo.as_str()));
        if let Some(c) = hint {
            t.painter().text(pos2(46., y), Align2::LEFT_CENTER, c, font("mono", 18.), pieno().gamma_multiply(0.7));
        }
        let (tab, enter, esc) = t.input_mut(|i| (i.consume_key(egui::Modifiers::NONE, Key::Tab), i.key_pressed(Key::Enter), i.key_pressed(Key::Escape)));
        if tab { self.regia.completa(); }
        let id = t.scope_id().with("riga");
        let e = t.put(Rect::from_min_max(pos2(46., y - 14.), pos2(s.width() - 28., y + 14.)), egui::TextEdit::singleline(&mut self.regia.testo).id(id)
            .frame(egui::Frame::NONE).margin(0.).font(font("mono", 18.)).text_color(fg()).desired_width(f32::INFINITY).align(Align2::LEFT_CENTER));
        if tab {
            let mut st = egui::TextEdit::load_state(t.ctx(), id).unwrap_or_default();
            st.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(self.regia.testo.chars().count()))));
            st.store(t.ctx(), id);
        }
        if std::mem::take(&mut self.regia.focus) || tab { e.request_focus(); }
        if enter {
            let text = std::mem::take(&mut self.regia.testo);
            self.say(format!(": {}", text.trim()));
            self.comando(&text);
            self.regia.focus = true;
            if text.trim() == "idle" { self.regia.console = false; }
        }
        if esc { self.regia.console = false; }
        if !self.regia.console { e.surrender_focus(); }
    }

    /// Telemetria vera, sopra la scena.
    fn diagnostic(&mut self, ui: &mut Ui, s: Rect) {
        if !self.regia.dossier { return; }
        self.regia.campiona(self.frames);
        let layer = egui::LayerId::new(egui::Order::Middle, egui::Id::unique("telemetria"));
        let r = Rect::from_min_size(pos2(s.right() - 24. - 380., 48.), vec2(380., 392.));
        let t = ui.new_child(egui::UiBuilder::new().max_rect(r).layer_id(layer));
        let p = t.painter();
        self.fondale(p, r, 26., Pasta::Pannello, (0, 0.93), 1.);
        // angoli da mirino
        if !self.vetro() { for (c, dx, dy) in [(r.left_top(), 1., 1.), (r.right_top(), -1., 1.), (r.left_bottom(), 1., -1.), (r.right_bottom(), -1., -1.)] {
            let st = egui::Stroke::new(2., acc());
            p.line_segment([c, c + vec2(18. * dx, 0.)], st);
            p.line_segment([c, c + vec2(0., 18. * dy)], st);
        } }
        let g = &self.regia;
        let (x, w) = (r.left() + 20., r.width() - 40.);
        for (i, name) in ["app", "chrome"].into_iter().enumerate() {
            let y = r.top() + 16. + 84. * i as f32;
            let now = g.cpu[i].back().map_or("…".into(), |v| format!("{v:.1}%"));
            p.text(pos2(x, y), Align2::LEFT_TOP, name, font("mono", 13.), dim());
            p.text(pos2(x + w, y), Align2::RIGHT_TOP, format!("{:.0} MB", g.ram[i]), font("mono", 13.), dim());
            p.text(pos2(x + w * 0.5, y - 3.), Align2::CENTER_TOP, now, font("titolo", 19.), fg());
            let gr = Rect::from_min_size(pos2(x, y + 24.), vec2(w, 42.));
            p.hline(gr.x_range(), gr.bottom(), egui::Stroke::new(1., pieno().gamma_multiply(0.6)));
            let top = g.cpu[i].iter().copied().fold(10_f32, f32::max);
            for (n, v) in g.cpu[i].iter().rev().enumerate() {
                let (bw, h) = (w / 60., (v / top * gr.height()).max(1.));
                let b = Rect::from_min_max(pos2(gr.right() - bw * (n as f32 + 1.) + 1.5, gr.bottom() - h), pos2(gr.right() - bw * n as f32, gr.bottom()));
                p.rect_filled(b, 0, if n == 0 { fg() } else { acc().gamma_multiply(1. - n as f32 / 75.) });
            }
        }
        let audio = if g.kb > 0. { format!("{:.1} MB in {} chunks", g.kb / 1024., g.pezzi) } else { "waiting".into() };
        let drm = g.licenza.map_or_else(|| if self.preview { "not needed, it’s a preview".into() } else { "no license requested".into() }, |ms| format!("license in {ms:.0} ms"));
        for (i, (k, v)) in [
            ("gpu", g.scheda.clone()), ("frames", g.fps.map_or("…".into(), |v| format!("{v:.0} per second"))),
            ("audio", audio), ("bitrate", if g.bitrate > 0 { format!("{} kbps", g.bitrate) } else { "…".into() }), ("widevine", drm),
            ("account", if self.auth { "connected".into() } else { "previews only".into() }),
            ("processes", format!("{} and {}", std::process::id(), g.chrome)), ("session", tempo(self.t0.elapsed().as_secs_f64())),
        ].into_iter().enumerate() {
            let y = r.top() + 192. + 23. * i as f32;
            t.painter().text(pos2(x, y), Align2::LEFT_TOP, k, font("mono", 13.), pieno());
            line(&t, pos2(x + 96., y), Align2::LEFT_TOP, &v, font("mono", 13.), fg(), w - 96.);
        }
        t.ctx().request_repaint_after(Duration::from_secs(1));
    }

    fn legend(&mut self, ui: &mut Ui, s: Rect) {
        if !self.regia.tasti { return; }
        let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("tasti"));
        let t = ui.new_child(egui::UiBuilder::new().max_rect(s).layer_id(layer));
        if t.interact(s, t.scope_id().with("chiudi tasti"), Sense::click()).clicked() { self.regia.tasti = false; }
        self.fondale(t.painter(), s, 0., Pasta::Velo, (0, 0.97), 1.);
        t.painter().text(pos2(56., 60.), Align2::LEFT_TOP, "Keys", font("titolo", 44.), fg());
        for (i, (k, v)) in [
            ("u", "galaxy"), ("x", "black box"), ("w", "showcase"), (",", "settings"), ("e", "save a postcard"), ("y", "share: copy the song link"), ("right click", "share a song from the list"), ("<  >  0", "tape: slower, faster, normal"), ("o", "loop: start, end, off"), ("z", "self-destruct"),
            ("/", "search"), ("a  A", "open the artist: selected, playing"), (":", "terminal"), ("space", "play or pause"), ("n  p", "next, previous"), ("← →", "ten seconds"), ("+ - m", "volume, mute"),
            ("s  r", "shuffle, repeat"), ("j  k", "move through the list"), ("enter", "open or play"), ("esc", "back"), ("1-7", "sections"),
            ("f", "full window"), ("v", "change scene"), ("c", "real cover"), ("d", "telemetry"), ("t", "synced lyrics"), ("i", "intercept the song"), ("l", "log"), ("?", "this page"), ("↑↑↓↓←→←→ba", "try it"),
        ].into_iter().enumerate() {
            let (c, row) = ((i / 16) as f32, (i % 16) as f32);
            let at = pos2(56. + c * (s.width() - 112.) / 2., 140. + row * ((s.height() - 176.) / 16.).min(44.));
            t.painter().text(at, Align2::LEFT_TOP, k, font("mono", 16.), acc());
            line(&t, at + vec2(150., -1.), Align2::LEFT_TOP, v, font("testo", 17.), fg(), (s.width() - 112.) / 2. - 160.);
        }
    }

    /// Spegnimento da tubo catodico: la finestra si stringe in una riga, poi in un punto.
    fn crt(&self, ui: &mut Ui, s: Rect) {
        let Some(t) = self.regia.spento else { return };
        let k = (t.elapsed().as_secs_f32() / 0.42).min(1.);
        let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("crt"));
        let u = ui.new_child(egui::UiBuilder::new().max_rect(s).layer_id(layer));
        let (a, b) = ((k / 0.6).min(1.), ((k - 0.6) / 0.4).max(0.));
        let half = (s.height() / 2. * (1. - a * a * (3. - 2. * a))).max(1.5);
        let (c, black) = (s.center(), Color32::BLACK);
        u.painter().rect_filled(Rect::from_min_max(s.min, pos2(s.right(), c.y - half)), 0, black);
        u.painter().rect_filled(Rect::from_min_max(pos2(s.left(), c.y + half), s.max), 0, black);
        if a > 0.5 {
            u.painter().rect_filled(Rect::from_center_size(c, vec2(s.width(), half * 2.)), 0, fg().gamma_multiply((a - 0.5) * 2.));
        }
        let w = s.width() / 2. * (1. - b).powi(3);
        u.painter().rect_filled(Rect::from_min_max(pos2(s.left(), c.y - half - 1.), pos2(c.x - w, c.y + half + 1.)), 0, black);
        u.painter().rect_filled(Rect::from_min_max(pos2(c.x + w, c.y - half - 1.), pos2(s.right(), c.y + half + 1.)), 0, black);
        u.ctx().request_repaint();
    }

    fn search(&mut self) {
        let term = self.q.trim().to_owned();
        if !self.ready {
            self.attesa.retain(|a| !matches!(a, Attesa::Cerca));
            self.attesa.push(Attesa::Cerca);
            return self.say("searching as soon as the player connects");
        }
        self.token += 1;
        let v = json!({"cmd": "api", "path": format!("/v1/catalog/{}/search", self.sf), "params": {"term": term, "types": "songs,albums,playlists,artists", "limit": 25}});
        self.cerca_viva = true;
        self.ask(Want::Search { term, t0: Instant::now() }, v);
    }

    fn prova(&mut self, c: String, tx: Sender<String>) {
        let (k, v) = c.split_once(':').unwrap_or((&c, ""));
        match k {
            "tasto" => self.key(if v == "spazio" { " " } else { v }),
            "comando" => self.comando(v),
            "completa" => { self.regia.testo = v.into(); self.regia.completa(); }
            "inattivo" => {
                if let Ok(seconds) = v.parse::<u64>() {
                    self.regia.attivo = Instant::now() - Duration::from_secs(seconds.min(3600));
                }
            }
            "ttml" => self.metti_versi(testi::leggi(&std::fs::read_to_string(v).unwrap_or_default())),
            "stella" => if let Ok(i) = v.parse() { self.suona_stella(i); },
            "guarda" => { // giro, alzata, distanza
                let n: Vec<f32> = v.split(' ').filter_map(|x| x.parse().ok()).collect();
                if let [g, a, d] = n[..] { self.cielo.punta(g, a, d); }
            }
            "premi" => self.regia.sveglia(),
            "voce" => { self.imp.riga = v.parse().unwrap_or(0); }
            "mano" => self.send(json!({"cmd": "mano", "v": v.parse::<f32>().ok()})),
            "cartolina" => return self.cartolina_si(Some(tx)),
            "bomba" => if let Ok(s) = v.parse::<f64>() { self.innesca(crate::regia::Innesco::Tra(s / 60.)); },
            "avanti" => if let (Some(t), Ok(s)) = (self.vetrina, v.parse()) { self.vetrina = t.checked_sub(Duration::from_secs(s)); },
            "accensione" => self.regia.acceso = Instant::now(),
            "cerca" => {
                self.q = v.into();
                self.search();
            }
            "foto" => return self.shots.push((v.into(), tx)),
            "chiudi" => {
                if let Some(c) = self.remote.ctx.get() {
                    c.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            _ => {}
        }
        let _ = tx.send(json!({
            "modo": MODI[self.regia.modo], "console": self.regia.console, "quiete": self.still,
            "dossier": self.regia.dossier, "rss_kib": self.regia.rss, "fps": self.regia.fps, "letture_proc": self.regia.letture,
            "riposo": self.riposa(), "dove": format!("{:?}", self.dove), "tema": tema::NOMI[self.prefs.tema], "colore": tema::adesso().accento,
            "giri": self.nastro.giri, "frena": self.nastro.frena, "passo": self.nastro.passo, "tono": self.nastro.tono, "vel": self.prefs.vel, "pezzo": self.nastro.pezzo, "inizio_pezzo": self.nastro.a,
            "pid": std::process::id(), "manca": self.manca(), "vista": [self.cielo.vista.giro, self.cielo.vista.alzata, self.cielo.vista.distanza], "mappa": self.mappa(), "vetrina": self.vetrina.is_some(), "stelle": self.cielo.g.stelle.len(), "artisti": self.cielo.g.artisti.len(), "rotta": self.cielo.rotta.len(), "seconda": self.cielo.rotta.get(1).map(|i| &self.cielo.g.stelle[*i].riga.name), "sopra": self.cielo.sopra,
            "prefs": self.prefs.scrivi(), "ora": self.adesso(), "largo": self.wide, "vera": self.real, "ascoltato": self.scatola.conti(nera::unix()).totale, "cpu": [self.regia.cpu[0].back(), self.regia.cpu[1].back()], "ram": self.regia.ram, "kb": self.regia.kb, "tasti": self.regia.tasti, "overdrive": self.regia.boost(self.still),
            "turbo_attivato": self.regia.turbo.is_some_and(|t| t.elapsed().as_secs_f32() < 8.),
            "accensione": !self.still && self.regia.acceso.elapsed().as_secs_f32() < 1.,
            "frammenti": !self.still && self.immagine_at.elapsed().as_secs_f32() < 1.1, "pagina": self.stato_pagina(), "volto": self.volto,
            "risposta": self.regia.risposta, "comando_testo": self.regia.testo,
            "pronto": self.ready, "auth": self.auth, "suona": self.playing, "pos": self.pos, "dur": self.dur, "brano": self.now.name,
            "righe": self.rows.len(), "percorso": self.path, "primo": self.first, "fotogrammi": self.frames, "mosse": self.mosse, "cause": self.cause, "copertina": self.has_art,
            "prima": self.rows.first().map(|r| (r.name.clone(), r.song)), "album": self.rows.iter().position(|r| r.kind() == "album"),
            "registro": self.log.iter().map(|l| &l.1).collect::<Vec<_>>(), "sel": self.sel, "nota": self.note, "vol": self.vol, "vol_vero": self.vol_vero, "muto": self.muto, "info": self.info, "versi": self.versi.len(), "verso": testi::attuale(&self.versi, self.adesso()), "liquido": self.liquido.stato(self.adesso()), "vetro": self.vetroso, "veste": self.veste,
        }).to_string());
    }

    /* ---------- disegno ---------- */
    fn decoded(&self, text: &str) -> String {
        self.strappo(text, self.changed.elapsed().as_secs_f32() / 0.7)
    }

    /// Testo che si decripta: k da 0 (tutto cifrato) a 1 (leggibile).
    fn strappo(&self, text: &str, k: f32) -> String {
        if k >= 1. || self.still {
            return text.into();
        }
        const G: &[u8] = b"01<>/\\|=+*#%$&?;:{}[]";
        let n = text.chars().count() as f32 * k.max(0.);
        let seed = (self.time * 25.) as usize;
        text.chars().enumerate().map(|(i, c)| {
            if (i as f32) < n || c == ' ' { c } else { G[(i * 7919 + seed * 104_729 + i * seed) % G.len()] as char }
        }).collect()
    }

    fn button(&self, ui: &Ui, r: Rect, id: &str, tip: &str) -> (bool, Color32) {
        let resp = ui.interact(r, ui.scope_id().with(id), Sense::click());
        let resp = if tip.is_empty() { resp } else { resp.on_hover_text(tip) };
        (resp.clicked(), if resp.hovered() { acc() } else { dim() })
    }

    fn bar(&mut self, ui: &Ui, w: f32) {
        let r = Rect::from_min_size(Pos2::ZERO, vec2(w, 40.));
        let d = ui.interact(r, ui.scope_id().with("barra"), Sense::click_and_drag());
        if d.drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        let max = ui.input(|i| i.viewport().maximized.unwrap_or(false));
        if d.double_clicked() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
        }
        let mut x = 28.;
        let vetro = self.vetro();
        for (nome, k, d) in [("galaxy", "u", Some(Dove::Galassia)), ("black box", "x", Some(Dove::Scatola)), ("showcase", "w", None), ("settings", ",", Some(Dove::Impostazioni))] {
            let g = ui.painter().layout_no_wrap(nome.into(), font("testo", 14.5), Color32::PLACEHOLDER);
            let b = Rect::from_min_size(pos2(x, 21. - g.size().y / 2.), g.size());
            let (hit, c) = self.button(ui, b.expand2(vec2(9., 8.)), nome, k);
            let on = d == Some(self.dove);
            if on && vetro { ui.painter().rect_filled(self.scivola(ui, "voce", b.expand2(vec2(10., 4.))), 14, bianco(0.20)); }
            ui.painter().galley(b.min, g, if on { fg() } else { c });
            if on && !vetro { ui.painter().rect_filled(Rect::from_min_max(pos2(b.left(), b.bottom() + 1.), pos2(b.right(), b.bottom() + 3.)), 0, acc()); }
            if hit { self.key(k); }
            self.barra_x = b.right();
            x = b.right() + 22.;
        }
        for (i, id) in ["chiudi", "ingrandisci", "riduci"].into_iter().enumerate() {
            let b = Rect::from_center_size(pos2(w - 24. - 34. * i as f32, 21.), vec2(30., 30.));
            let (hit, c) = self.button(ui, b, id, "");
            let (m, s, p) = (b.center(), egui::Stroke::new(1.4, c), ui.painter());
            match i {
                0 => {
                    p.line_segment([m + vec2(-5., -5.), m + vec2(5., 5.)], s);
                    p.line_segment([m + vec2(5., -5.), m + vec2(-5., 5.)], s);
                }
                1 => { p.rect_stroke(Rect::from_center_size(m, vec2(9., 9.)), 0, s, egui::StrokeKind::Middle); }
                _ => { p.line_segment([m + vec2(-5., 4.), m + vec2(5., 4.)], s); }
            }
            if hit {
                ui.ctx().send_viewport_cmd(match i {
                    0 => egui::ViewportCommand::Close,
                    1 => egui::ViewportCommand::Maximized(!max),
                    _ => egui::ViewportCommand::Minimized(true),
                });
            }
        }
    }

    fn edges(&self, ui: &Ui, s: Rect) {
        use egui::{CursorIcon as C, ResizeDirection as D};
        let g = 6.;
        for (i, (r, d, c)) in [
            (Rect::from_min_max(s.left_top() + vec2(0., g), pos2(g, s.bottom() - g)), D::West, C::ResizeHorizontal),
            (Rect::from_min_max(pos2(s.right() - g, 40.), s.right_bottom() - vec2(0., g * 2.)), D::East, C::ResizeHorizontal),
            (Rect::from_min_max(pos2(g, 0.), pos2(s.right() - g, 4.)), D::North, C::ResizeVertical),
            (Rect::from_min_max(pos2(g, s.bottom() - g), pos2(s.right() - g * 2., s.bottom())), D::South, C::ResizeVertical),
            (Rect::from_min_max(s.right_bottom() - vec2(g * 2., g * 2.), s.right_bottom()), D::SouthEast, C::ResizeNwSe),
        ].into_iter().enumerate() {
            let e = ui.interact(r, ui.scope_id().with(("bordo", i)), Sense::drag()).on_hover_cursor(c);
            if e.drag_started() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::BeginResize(d));
            }
        }
    }

    /// Il corpo del titolo si adatta alla larghezza.
    fn corpo_titolo(&self, ui: &Ui, r: Rect, big: f32) -> f32 {
        let base = egui::lerp(if ui.ctx().content_rect().height() < 660. { 34. } else { 46. }..=if self.versi_si && !self.versi.is_empty() || self.a_cielo { 40. } else { 92. }, big);
        let t = if self.now.name.is_empty() { "Nothing playing" } else { &self.now.name };
        let full = ui.painter().layout_no_wrap(t.to_owned(), font("titolo", base), fg()).size().x;
        (base * (r.width() / full.max(1.))).clamp((22. + 18. * big).min(base), base)
    }

    /// Sotto al titolo. Col vetro a tutta finestra il volume va di fianco ai comandi, quindi si scende.
    fn riga_comandi(&self, r: Rect, big: f32) -> f32 { r.bottom() - 182. + 34. * big * liscio(self.vetroso) * liscio(self.veste) }

    /// La lastra che sta dietro ai comandi.
    fn lastra_comandi(&self, ui: &Ui, r: Rect, big: f32) -> Rect {
        let y = self.riga_comandi(r, big);
        Rect::from_min_max(pos2(r.left(), y - self.corpo_titolo(ui, r, big) * 1.22 - 12.), pos2(r.right(), r.bottom() + 10.)).expand2(vec2(10. + 14. * big, 0.))
    }

    /// Titolo, barra del tempo e comandi. `r` è lo spazio disponibile.
    fn deck(&mut self, ui: &mut Ui, r: Rect, big: f32) {
        let empty = self.now.name.is_empty();
        let title = if empty { "Nothing playing".into() } else { self.decoded(&self.now.name) };
        let (vetro, size, y) = (self.vetro(), self.corpo_titolo(ui, r, big), self.riga_comandi(r, big));
        line(ui, pos2(r.left(), y), Align2::LEFT_BOTTOM, &title, font("titolo", size), fg(), r.width());
        let f = font("testo", 16. + 4. * big);
        if empty {
            line(ui, pos2(r.left(), y + 2.), Align2::LEFT_TOP, "Pick a song and press Enter", f, dim(), r.width() - 64.);
        } else {
            let (b, hit) = self.nome_artista(ui, pos2(r.left(), y + 2.), Align2::LEFT_TOP, &self.now.sub, f.clone(), r.width() - if self.preview { 150. } else { 64. }, "chi suona");
            if self.preview { line(ui, pos2(b.right() + 8., y + 2.), Align2::LEFT_TOP, "(preview)", f, dim(), 90.); }
            if hit { self.artista_in_ascolto(); }
        }

        // tempo
        let track = Rect::from_min_size(pos2(r.left(), y + 42.), vec2(r.width(), 4.));
        let resp = ui.interact(track.expand2(vec2(0., 8.)), ui.scope_id().with("tempo"), Sense::click_and_drag());
        let secondo = egui::PointerButton::Secondary;
        if let Some(p) = resp.interact_pointer_pos() {
            let k = ((p.x - track.left()) / track.width()).clamp(0., 1.);
            if resp.dragged_by(secondo) || resp.drag_stopped_by(secondo) { // tasto destro: segna il pezzo da ripetere
                // l'inizio è dove si è premuto, non dove il puntatore è arrivato al primo fotogramma
                let tempo = |x: f32| f64::from(((x - track.left()) / track.width()).clamp(0., 1.)) * self.dur;
                let inizio = self.nastro.segno.map(|s| s.0).or_else(|| ui.input(|i| i.pointer.press_origin()).map(|o| tempo(o.x)));
                self.nastro.segno = Some((inizio.unwrap_or(tempo(p.x)), tempo(p.x)));
            } else if !resp.secondary_clicked() {
                self.seeking = Some(k);
            }
        }
        if resp.drag_stopped_by(secondo) && let Some((a, b)) = self.nastro.segno.take() { self.ripeti(Some((a.min(b), a.max(b)))); }
        if resp.secondary_clicked() && self.nastro.pezzo.is_some() { self.ripeti(None); }
        let k = self.seeking.unwrap_or(if self.dur > 0. { (self.pos / self.dur) as f32 } else { 0. }).clamp(0., 1.);
        if let Some(s) = self.seeking && (resp.drag_stopped() || resp.clicked()) {
            self.seeking = None;
            self.seek(f64::from(s) * self.dur);
        }
        let p = ui.painter();
        let x = track.left() + track.width() * k;
        if vetro {
            self.cursore_vetro(ui, track, track.left(), x, resp.id, (resp.hovered() || resp.dragged()) && !self.nudo);
        } else {
            p.rect_filled(track, 0, fg().gamma_multiply(0.14));
            sfuma(p, Rect::from_min_max(track.min, pos2(x, track.bottom())), &[pieno(), rampa(k * 0.5), rampa(k.max(0.35))]);
        }
        // pezzo segnato: due tacche con le lettere e la fascia in mezzo
        let segnato = self.nastro.segno.map(|(a, b)| (a.min(b), Some(a.max(b)))).or(self.nastro.pezzo.map(|(a, b)| (a, Some(b)))).or(self.nastro.a.map(|a| (a, None)));
        if let Some((a, b)) = segnato && self.dur > 0. {
            let qui = |t: f64| track.left() + track.width() * (t / self.dur).clamp(0., 1.) as f32;
            let (xa, xb) = (qui(a), qui(b.unwrap_or(self.adesso())));
            p.rect_filled(Rect::from_min_max(pos2(xa.min(xb), track.top() - 5.), pos2(xa.max(xb), track.bottom() + 5.)), 0, caldo().gamma_multiply(if b.is_some() { 0.34 } else { 0.18 }));
            for (x, l) in [(xa, "a"), (xb, "b")].into_iter().take(if b.is_some() { 2 } else { 1 }) {
                p.rect_filled(Rect::from_center_size(pos2(x, track.center().y), vec2(2., 22.)), 0, caldo());
                p.text(pos2(x, track.top() - 10.), Align2::CENTER_BOTTOM, l, font("mono", 12.), caldo());
            }
        }
        if !vetro {
            let testa = Rect::from_center_size(pos2(x, track.center().y), vec2(5., 16.));
            alone(p, testa, 2, 22, rampa(k.max(0.35)).gamma_multiply(0.75));
            p.rect_filled(testa, 0, fg());
        }
        let t = font("mono", 12.);
        p.text(pos2(track.left(), y + 54.), Align2::LEFT_TOP, tempo(f64::from(k) * self.dur), t.clone(), dim());
        p.text(pos2(track.right(), y + 54.), Align2::RIGHT_TOP, tempo(self.dur), t, dim());
        let nota = self.stato_nastro();
        if !nota.is_empty() { line(ui, pos2(track.center().x, y + 54.), Align2::CENTER_TOP, &nota, font("mono", 12.), caldo(), (track.width() - 110.).max(1.)); }

        if self.nudo {
            return;
        }
        if !empty {
            let at = pos2(r.right(), y + 13. + 2. * big);
            let (hit, c) = self.button(ui, Align2::RIGHT_CENTER.anchor_size(at, vec2(48., 26.)), "share", "y");
            ui.painter().text(at, Align2::RIGHT_CENTER, "share", font("testo", 14.), c);
            if hit { self.key("y") }
        }
        // comandi
        let w = r.width().min(egui::lerp(460.0..=360., big)); // tutto finisce sullo stesso bordo della barra
        let cy = y + 102.;
        let da = if vetro { egui::lerp(r.left() + (r.width() - w) / 2. * (1. - big)..=r.center().x - w / 2., big) } else { r.left() };
        let at = |i: f32| pos2(da + w * i, cy);
        let play = Rect::from_center_size(at(0.5), vec2(52., 52.));
        let (hit, c) = self.button(ui, play, "play", "space");
        let sopra = c == acc();
        if vetro {
            let k = ui.ctx().animate_bool_with_time(ui.scope_id().with("play gonfio"), sopra, if self.still { 0. } else { 0.16 });
            self.lastra(ui.painter(), play.expand(2. + 2. * k), 40., Pasta::Goccia, 1., 0.35 + 0.65 * k);
        } else {
        if self.playing || sopra {
            alone(ui.painter(), play, 7, 34, medio().gamma_multiply(if sopra { 0.60 } else { 0.38 }));
        }
        ui.painter().rect_filled(play, 7, pieno().lerp_to_gamma(medio(), if sopra { 0.55 } else { 0.28 }));
        }
        let m = play.center();
        let tri = |c: Pos2, s: f32, col| egui::Shape::convex_polygon(vec![c + vec2(-s, -s * 1.15), c + vec2(s, 0.), c + vec2(-s, s * 1.15)], col, egui::Stroke::NONE);
        if self.playing {
            for dx in [-5., 5.] {
                ui.painter().rect_filled(Rect::from_center_size(m + vec2(dx, 0.), vec2(5., 18.)), if vetro { 2 } else { 0 }, fg());
            }
        } else {
            ui.painter().add(tri(m + vec2(2., 0.), 9., fg()));
        }
        if hit { self.key(" ") }
        for (i, k, s) in [(0.29, "p", -1.), (0.71, "n", 1.)] {
            let b = Rect::from_center_size(at(i), vec2(40., 40.));
            let (hit, c) = self.button(ui, b, k, k);
            ui.painter().add(tri(b.center(), 7. * s, c));
            ui.painter().rect_filled(Rect::from_center_size(b.center() + vec2(9. * s, 0.), vec2(2.5, 16.)), 0, c);
            if hit { self.key(k) }
        }
        let rep = if self.repeat == 1 { "repeat 1" } else { "repeat" };
        for (a, x, k, text, on) in [(Align2::LEFT_CENTER, 0., "s", "shuffle", self.shuffle), (Align2::RIGHT_CENTER, 1., "r", rep, self.repeat > 0)] {
            let b = a.anchor_size(at(x), vec2(56., 32.));
            let (hit, c) = self.button(ui, b, k, k);
            ui.painter().text(at(x), a, text, font("testo", 14.), if on { acc() } else { c });
            if hit { self.key(k) }
        }
        let basso = Rect::from_min_size(pos2(da, y + 142.), vec2(w, 26.));
        self.barra_volume(ui, if vetro { // a tutta finestra sta a destra dei comandi
            let lato = Rect::from_min_size(pos2(r.right() - 250., cy - 13.), vec2(250., 26.));
            Rect::from_min_max(basso.min.lerp(lato.min, big), basso.max.lerp(lato.max, big))
        } else { basso });
    }

    fn barra_volume(&mut self, ui: &Ui, r: Rect) {
        let lab = Rect::from_min_size(r.min, vec2(58., r.height()));
        let (hit, c) = self.button(ui, lab, "muto", "m");
        ui.painter().text(lab.left_center(), Align2::LEFT_CENTER, if self.muto { "muted" } else { "volume" }, font("testo", 14.), if self.muto { acc() } else { c });
        if hit { self.zitto(); }
        let b = Rect::from_min_max(pos2(lab.right() + 6., r.top()), pos2(r.right() - 38., r.bottom()));
        let resp = ui.interact(b.expand2(vec2(4., 4.)), ui.scope_id().with("volume"), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::PointingHand);
        if let Some(p) = resp.interact_pointer_pos() {
            let v = ((p.x - b.left()) / b.width()).clamp(0., 1.);
            if (v - self.vol).abs() > 0.004 || self.muto { self.set_vol((v * 100.).round() / 100.); }
        }
        if self.vetro() {
            let x = b.left() + b.width() * if self.muto { 0. } else { self.vol };
            self.cursore_vetro(ui, b, b.left(), x, resp.id, resp.hovered() || resp.dragged());
        } else {
        // tacche che crescono come un segnale
        const N: usize = 36;
        let step = b.width() / N as f32;
        for i in 0..N {
            let k = (i as f32 + 1.) / N as f32;
            let on = !self.muto && self.vol >= k - 0.5 / N as f32;
            let h = 5. + (b.height() - 8.) * k;
            let t = Rect::from_min_max(pos2(b.left() + step * i as f32, b.bottom() - 2. - h), pos2(b.left() + step * (i as f32 + 0.62), b.bottom() - 2.));
            let lit = rampa(k * 1.05);
            ui.painter().rect_filled(t, 0, if on { lit } else { fg().gamma_multiply(if resp.hovered() { 0.20 } else { 0.12 }) });
        }
        }
        ui.painter().text(r.right_center(), Align2::RIGHT_CENTER, format!("{:.0}", if self.muto { 0. } else { self.vol * 100. }), font("mono", 13.), if self.muto { dim() } else { fg() });
    }

    /// Numero grande quando il volume cambia da tastiera o rotella.
    fn volume_grande(&mut self, ui: &mut Ui, area: Rect) {
        let nastro = self.nastro.at.is_some_and(|n| self.vol_at.is_none_or(|v| n > v));
        let Some(t) = (if nastro { self.nastro.at } else { self.vol_at }) else { return };
        let a = ((1.1 - t.elapsed().as_secs_f32()) / 0.35).clamp(0., 1.);
        if a <= 0. {
            (self.vol_at, self.nastro.at) = (None, None);
            return;
        }
        let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("volume grande"));
        let u = ui.new_child(egui::UiBuilder::new().max_rect(area).layer_id(layer));
        let (c, p) = (area.center(), u.painter());
        let (v, cosa) = if nastro { (self.prefs.vel - 0.5, nastro::giri(self.prefs.vel)) } else if self.muto { (0., "muted".into()) } else { (self.vol, format!("{:.0}", self.vol * 100.)) };
        self.fondale(p, Rect::from_center_size(c, vec2(300., 190.)), 44., Pasta::Barra, (0, 0.86), a);
        p.text(c - vec2(0., 18.), Align2::CENTER_CENTER, cosa, font("titolo", 112.), fg().gamma_multiply(a));
        for i in 0..40 {
            let on = v >= (i as f32 + 0.5) / 40.;
            let b = Rect::from_min_size(pos2(c.x - 130. + 6.5 * i as f32, c.y + 58.), vec2(4., 16.));
            p.rect_filled(b, if self.vetro() { 2 } else { 0 }, if on && self.vetro() { fg() } else if on { rampa(i as f32 / 39.) } else { fg().gamma_multiply(0.15) }.gamma_multiply(a));
        }
        u.ctx().request_repaint_after(self.passo());
    }

    /// Testo a tempo sopra la scena: il verso di adesso si decripta mentre arriva.
    fn testo(&self, ui: &mut Ui, s: Rect, wide: f32) {
        if !self.versi_si || self.versi.is_empty() || wide < 0.6 || self.vetro() || self.dove == Dove::Galassia || self.vetrina.is_some() { return; }
        let t = self.adesso();
        let i = testi::attuale(&self.versi, t);
        let a = (wide - 0.6) / 0.4;
        let area = Rect::from_min_max(pos2(48., 70.), pos2(s.right() - 48., s.bottom() - 330.));
        let c = area.center().y;
        let mut mesh = egui::Mesh::default(); // fascia scura sfumata, il testo resta leggibile su ogni scena
        for (n, (y, k)) in [(c - 190., 0.), (c - 80., 0.78), (c + 80., 0.78), (c + 190., 0.)].into_iter().enumerate() {
            let col = buio(1.).gamma_multiply(k * a);
            mesh.colored_vertex(pos2(0., y), col);
            mesh.colored_vertex(pos2(s.right(), y), col);
            if n > 0 {
                let b = 2 * n as u32;
                mesh.add_triangle(b - 2, b - 1, b);
                mesh.add_triangle(b - 1, b, b + 1);
            }
        }
        ui.painter().add(mesh);
        if let Some(v) = i.map(|i| &self.versi[i]) && t < v.a + 6. {
            let k = ((t - v.da) / 0.45) as f32;
            let size = (area.width() / v.testo.chars().count().max(1) as f32 * 1.85).clamp(30., 64.) * self.prefs.testi;
            let mut j = egui::text::LayoutJob::default();
            j.wrap.max_width = area.width();
            let intero = self.strappo(&v.testo, k);
            if v.parole.is_empty() || k < 0. {
                j.append(&intero, 0., egui::TextFormat::simple(font("titolo", size), if t <= v.a { fg() } else { dim() }.gamma_multiply(a)));
            } else {
                // le parole cantate restano accese, quella di adesso passa dal viola all'ambra e poi resta chiara
                let mut lettere = intero.chars();
                for w in &v.parole {
                    let q = if self.still { f32::from(t >= w.da) } else { ((t - w.da) / (w.a - w.da).max(0.08)).clamp(0., 1.) as f32 };
                    let col = if q < 0.5 { pieno().gamma_multiply(0.8).lerp_to_gamma(caldo(), q * 2.) } else { caldo().lerp_to_gamma(fg(), q * 2. - 1.) };
                    let pezzo: String = lettere.by_ref().take(w.testo.chars().count()).collect();
                    let mut f = egui::TextFormat::simple(font("titolo", size), col.gamma_multiply(a));
                    if q > 0. && q < 1. { f.underline = egui::Stroke::new(3., caldo().gamma_multiply(a)); }
                    j.append(&pezzo, 0., f);
                }
            }
            j.halign = egui::Align::Center;
            j.wrap.max_rows = 2;
            let g = ui.painter().layout_job(j);
            ui.painter().galley(pos2(area.center().x, c - g.size().y / 2.), g, fg());
        }
        let near = |d: isize| i.map_or((d == 1).then_some(0), |i| i.checked_add_signed(d)).and_then(|n| self.versi.get(n));
        let via = 104. * self.prefs.testi.max(0.9);
        for (d, y) in [(-1, c - via), (1, c + via)] {
            if let Some(v) = near(d) {
                line(ui, pos2(area.center().x, y), Align2::CENTER_CENTER, &v.testo, font("testo", 21. * self.prefs.testi), dim().gamma_multiply(0.75 * a), area.width());
            }
        }
    }

    /// Scheda del brano, battuta a macchina. Solo dati del catalogo Apple.
    fn intercetta(&mut self, ui: &mut Ui, s: Rect) {
        let Some(at) = self.info_at else { return };
        let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("intercetta"));
        let u = ui.new_child(egui::UiBuilder::new().max_rect(s).layer_id(layer));
        if u.interact(s, u.scope_id().with("chiudi scheda"), Sense::click()).clicked() { self.info_at = None; }
        self.fondale(u.painter(), s, 0., Pasta::Velo, (0, 0.97), 1.);
        let k = at.elapsed().as_secs_f32();
        line(&u, pos2(56., 56.), Align2::LEFT_TOP, &self.strappo(&self.now.name, k / 0.6), font("titolo", 52.), fg(), s.width() - 112.);
        line(&u, pos2(56., 122.), Align2::LEFT_TOP, &self.now.sub, font("testo", 20.), dim(), s.width() - 112.);
        if self.info.is_empty() {
            line(&u, pos2(56., 190.), Align2::LEFT_TOP, "no data for this song", font("mono", 16.), dim(), 600.);
        }
        let mut left = if self.still { usize::MAX } else { ((k - 0.25).max(0.) * 160.) as usize };
        let gap = ((s.height() - 230.) / self.info.len().max(1) as f32).min(40.);
        for (i, (n, v)) in self.info.iter().enumerate() {
            if left == 0 { break; }
            let y = 184. + gap * i as f32;
            let len = v.chars().count();
            let mut t: String = v.chars().take(left).collect();
            if left < len { t.push('█'); }
            left = left.saturating_sub(len);
            u.painter().text(pos2(56., y), Align2::LEFT_TOP, n, font("mono", 16.), pieno());
            line(&u, pos2(196., y), Align2::LEFT_TOP, &t, font("mono", 16.), fg(), s.width() - 252.);
        }
        if !self.still && k < 6. { u.ctx().request_repaint_after(self.passo()); }
    }

    /// Mirino sulla copertina: colore e coordinate veri del pixel sotto il puntatore.
    /// Colore e punto veri dell'immagine sotto il puntatore: `quadro` è dove sta l'immagine, `cov` la parte che si vede.
    fn mirino(&self, ui: &Ui, quadro: Rect, cov: Rect, pixel: &[u8]) {
        let Some(p) = ui.input(|i| i.pointer.hover_pos()).filter(|p| cov.contains(*p)) else { return };
        let q = (p - quadro.min) / quadro.size() * 639.;
        let (x, y) = (q.x as usize, q.y as usize);
        let Some(c) = pixel.get((y * 640 + x) * 4..).and_then(|c| c.get(..3)) else { return };
        let st = egui::Stroke::new(1., acc().gamma_multiply(0.55));
        let g = ui.painter();
        g.hline(cov.left()..=p.x - 12., p.y, st);
        g.hline(p.x + 12.0..=cov.right(), p.y, st);
        g.vline(p.x, cov.top()..=p.y - 12., st);
        g.vline(p.x, p.y + 12.0..=cov.bottom(), st);
        g.rect_stroke(Rect::from_center_size(p, vec2(24., 24.)), if self.vetro() { 12 } else { 0 }, egui::Stroke::new(1.5, fg()), egui::StrokeKind::Middle);
        let t = format!("#{:02x}{:02x}{:02x}  {x},{y}", c[0], c[1], c[2]);
        let (dx, a) = if p.x > cov.center().x { (-20., Align2::RIGHT_BOTTOM) } else { (20., Align2::LEFT_BOTTOM) };
        let at = p + vec2(dx, -18.);
        g.rect_filled(a.anchor_size(at, vec2(140., 16.)).expand(4.), if self.vetro() { 10 } else { 0 }, buio(1.));
        g.text(at, a, t, font("mono", 12.), fg());
    }

    /// Il nome di un artista si può sempre aprire: si sottolinea passandoci sopra.
    fn nome_artista(&self, ui: &Ui, at: Pos2, a: Align2, t: &str, f: FontId, w: f32, id: impl std::hash::Hash + std::fmt::Debug) -> (Rect, bool) {
        let mut j = egui::text::LayoutJob::simple_singleline(t.to_owned(), f, Color32::PLACEHOLDER);
        j.wrap = egui::text::TextWrapping::truncate_at_width(w.max(1.));
        let g = ui.painter().layout_job(j);
        let r = a.anchor_size(at, g.size());
        if self.nudo || t.is_empty() { ui.painter().galley(r.min, g, dim()); return (r, false); }
        let resp = ui.interact(r.expand2(vec2(4., 3.)), ui.scope_id().with(id), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        ui.painter().galley(r.min, g, if resp.hovered() { fg() } else { dim() });
        if resp.hovered() { ui.painter().hline(r.x_range(), r.bottom() + 0.5, egui::Stroke::new(1., fg().gamma_multiply(0.7))); }
        (r, resp.clicked())
    }

    /// Una riga, uguale nell'elenco e sulla pagina di un artista. true se è stato premuto il nome dell'artista.
    fn riga(&self, ui: &Ui, rr: Rect, d: &Row, a: &Aspetto) -> bool {
        let (p, vetro) = (ui.painter(), self.vetro());
        let now = d.song && !d.name.is_empty() && (d.play == self.now.play || (d.name == self.now.name && d.sub == self.now.sub));
        if vetro && (a.scelta || a.sopra) {
            p.rect_filled(rr.shrink2(vec2(5., 1.)), 13, bianco(if a.scelta { 0.15 } else { 0.06 }));
        } else if a.scelta {
            sfuma(p, rr, &[medio().gamma_multiply(0.24), pieno().gamma_multiply(0.26), Color32::TRANSPARENT]);
            p.rect_filled(Rect::from_min_size(rr.min, vec2(3., rr.height())), 0, caldo());
        } else if a.sopra {
            sfuma(p, rr, &[fg().gamma_multiply(0.06), Color32::TRANSPARENT]);
        }
        if now && self.dur > 0. { // la riga si riempie col brano
            let w = rr.width() * (self.pos / self.dur).clamp(0., 1.) as f32;
            if vetro {
                let b = Rect::from_min_max(pos2(rr.left() + 18., rr.bottom() - 5.), pos2(rr.right() - 18., rr.bottom() - 2.5));
                p.rect_filled(b.with_max_x(b.left() + b.width() * w / rr.width()), 2, bianco(0.75));
            } else {
                sfuma(p, Rect::from_min_size(pos2(rr.left(), rr.bottom() - 2.), vec2(w, 2.)), &[pieno(), medio(), caldo()]);
            }
        }
        let (x, y) = (rr.left() + 14., rr.center().y);
        let end = if d.song { tempo(d.ms / 1000.) } else { d.kind().into() };
        let e = line(ui, pos2(rr.right() - 16., y), Align2::RIGHT_CENTER, &end, font("mono", 12.), dim(), 80.);
        if d.artista() { // il volto al posto del numero: gli omonimi si distinguono a vista
            let q = Rect::from_center_size(pos2(x + 13., y), vec2(32., 32.));
            p.rect_filled(q, if vetro { 8 } else { 0 }, fg().gamma_multiply(0.07));
            if let Some(id) = a.mini { p.image(id, q, Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)), Color32::WHITE); }
        } else if now {
            let c = pos2(x + 4., y);
            p.add(egui::Shape::convex_polygon(vec![c + vec2(-4., -5.5), c + vec2(5., 0.), c + vec2(-4., 5.5)], caldo(), egui::Stroke::NONE));
        } else {
            line(ui, pos2(x, y), Align2::LEFT_CENTER, &(a.n + 1).to_string(), font("mono", 12.), dim().gamma_multiply(0.7), 36.);
        }
        let (x, w) = (x + 38., rr.width() - 14. - 38. - 90.);
        let nome = self.strappo(&d.name, a.k);
        let f = if d.artista() { font("titolo", 18.) } else { font("testo", 16.) };
        let col = if now { caldo() } else { fg() };
        if a.stretta { // il secondo testo segue il nome, senza colonna sua
            let n = line(ui, pos2(x, y), Align2::LEFT_CENTER, &nome, f, col, if a.secondo.is_empty() { e.left() - x - 16. } else { w * 0.62 });
            line(ui, pos2(n.right() + 12., y + 0.5), Align2::LEFT_CENTER, a.secondo, font("testo", 14.5), dim(), e.left() - n.right() - 28.);
            return false;
        }
        line(ui, pos2(x, y), Align2::LEFT_CENTER, &nome, f, col, w * 0.56);
        let at = pos2(x + w * 0.60, y);
        if d.artista() || d.kind() == "playlist" { line(ui, at, Align2::LEFT_CENTER, a.secondo, font("testo", 14.5), dim(), w * 0.40); return false; }
        self.nome_artista(ui, at, Align2::LEFT_CENTER, a.secondo, font("testo", 14.5), w * 0.40, ("di chi", a.n)).1
    }

    /// Dove si è, scritto in grande. La stessa riga è il campo di ricerca.
    fn testata(&mut self, ui: &mut Ui, r: Rect, basso: bool) {
        let c = |a: f32, b: f32| if basso { b } else { a };
        let sq = Rect::from_center_size(pos2(r.left() + 5., c(56., 52.)), vec2(9., 9.));
        ui.painter().rect_filled(sq, if self.vetro() { 5 } else { 0 }, if self.ready { acc() } else { acc().gamma_multiply(0.35) });
        let nella_ricerca = self.path == "~/search";
        let padre = if nella_ricerca { "~/search/" } else { &self.path[..self.capo.min(self.path.len())] }.to_owned();
        line(ui, pos2(r.left() + 20., sq.center().y), Align2::LEFT_CENTER, &padre, font("mono", 13.), acc(), r.width() * 0.5);
        if !basso { line(ui, pos2(r.right() - 10., sq.center().y), Align2::RIGHT_CENTER, "/ search   : terminal   ? keys", font("mono", 12.), dim().gamma_multiply(0.6), r.width() * 0.5); }

        let id = ui.scope_id().with("cerca");
        let scrive = ui.memory(|m| m.has_focus(id)) || self.focus_q;
        let campo = Rect::from_min_max(pos2(r.left() - 1., c(66., 62.)), pos2(r.right(), c(112., 94.)));
        let nome = &self.path[self.capo.min(self.path.len())..];
        let mostra = if scrive || nella_ricerca { self.q.as_str() } else { nome };
        let massimo = c(40., 28.);
        let largo = ui.painter().layout_no_wrap(mostra.to_owned(), font("titolo", massimo), fg()).size().x;
        let corpo = (massimo * (campo.width() - 14.) / largo.max(1.)).clamp(c(24., 20.), massimo);
        let (vuoto, col) = if scrive || nella_ricerca { ("search".to_owned(), dim().gamma_multiply(0.6)) } else { (self.strappo(nome, self.caricato.elapsed().as_secs_f32() / 0.32), fg()) };
        let mut niente = String::new(); // fuori dalla ricerca il campo è vuoto e al suo posto si legge il nome della sezione
        let testo = if scrive || nella_ricerca { &mut self.q } else { &mut niente };
        let resp = ui.put(campo, egui::TextEdit::singleline(testo).id(id).frame(egui::Frame::NONE).margin(0.).font(font("titolo", corpo)).text_color(fg())
            .desired_width(campo.width()).align(Align2::LEFT_CENTER));
        if !(scrive || nella_ricerca) || self.q.is_empty() { line(ui, campo.left_center(), Align2::LEFT_CENTER, &vuoto, font("titolo", corpo), col, campo.width()); }
        if std::mem::take(&mut self.focus_q) {
            resp.request_focus();
            let n = self.q.chars().count();
            let mut s = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
            s.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(n))));
            s.store(ui.ctx(), id);
        }
        if resp.changed() && scrive {
            self.search_at = (self.q.trim().chars().count() > 1).then(|| Instant::now() + Duration::from_millis(180));
        }
        if resp.has_focus() && ui.input(|i| i.key_pressed(Key::ArrowDown)) { resp.surrender_focus(); }
        // invio: apre il primo risultato, anche se deve ancora arrivare
        if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) && self.q.trim().chars().count() > 1 {
            if self.search_at.take().is_some() || self.cerca_viva || !nella_ricerca {
                self.invio_dopo = true;
                if !self.cerca_viva || resp.changed() { self.search(); }
            } else { self.enter(); }
        }
    }

    fn right(&mut self, ui: &mut Ui, r: Rect) {
        let vetro = self.vetro();
        let basso = r.height() < 660.;
        self.testata(ui, r, basso);
        // sezioni; se non ci stanno, quelle spente restano col solo numero
        let sy = if basso { 110. } else { 130. };
        let mut hit = None;
        let voci: Vec<_> = self.views().enumerate().map(|(i, v)| (v, i + 1, ui.painter().layout_no_wrap(v.name.into(), font("testo", 15.), Color32::PLACEHOLDER))).collect();
        let stretto = voci.iter().map(|(_, _, g)| g.size().x + 31.).sum::<f32>() - 18. > r.width() - if self.ready && !self.auth { 150. } else { 0. };
        let mut x = r.left();
        for (v, i, g) in voci {
            let on = self.view == v.key && !self.path.starts_with("~/artists/");
            let n = ui.painter().text(pos2(x, sy), Align2::LEFT_CENTER, i, font("mono", 12.), acc());
            let t = if on || !stretto { Rect::from_min_size(pos2(n.right() + 5., sy - g.size().y / 2.), g.size()) } else { n };
            let (h, c) = self.button(ui, n.union(t).expand(5.), v.key, if stretto { v.name } else { "" });
            if on && vetro { ui.painter().rect_filled(self.scivola(ui, "sezione", Rect::from_min_max(pos2(x - 9., sy - 12.), pos2(t.right() + 9., sy + 12.))), 12, bianco(0.18)); }
            if t != n { ui.painter().galley(t.min, g, if on { fg() } else { c }); }
            if on && !vetro { ui.painter().rect_filled(self.scivola(ui, "sezione", Rect::from_min_max(pos2(x, sy + 14.), pos2(t.right(), sy + 16.))), 0, acc()); }
            if h { hit = Some(v.key) }
            x = t.right() + 18.;
        }
        if let Some(k) = hit { self.go(k) }
        if self.ready && !self.auth {
            let g = ui.painter().layout_no_wrap("sign in with apple".into(), font("testo", 15.), fg());
            let b = Rect::from_min_size(pos2(x, sy - 15.), g.size() + vec2(24., 10.));
            let (h, c) = self.button(ui, b, "accedi", "");
            ui.painter().rect_filled(b, if vetro { 15 } else { 5 }, if vetro { bianco(if c == acc() { 0.34 } else { 0.22 }) } else if c == acc() { acc() } else { pieno() });
            ui.painter().galley(b.min + vec2(12., 5.), g, fg());
            if h { self.remote.engine.login() }
        }

        // elenco: si disegnano solo le righe visibili
        let foot = if self.show_log { 40. } else { 16. };
        let lr = Rect::from_min_max(pos2(r.left() - 14., sy + 24.), pos2(r.right(), r.bottom() - foot));
        self.page = lr.height();
        if !self.note.is_empty() && self.rows.is_empty() {
            line(ui, lr.min + vec2(14., 24.), Align2::LEFT_TOP, &self.note, font("testo", 16.), dim(), lr.width());
        }
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(lr));
        child.set_clip_rect(lr);
        child.spacing_mut().item_spacing = Vec2::ZERO;
        let mut area = egui::ScrollArea::vertical().auto_shrink([false, false]).id_salt("elenco");
        if let Some(y) = self.jump.take() {
            area = area.vertical_scroll_offset(y);
        }
        let volti: Vec<String> = self.rows.iter().take(3).filter(|r| r.artista()).map(|r| r.art.clone()).collect();
        let volti: Vec<_> = volti.iter().map(|u| self.mini(u)).collect();
        let (mut act, mut link, mut chi) = (None, None, None);
        let out = area.show_rows(&mut child, ROW, self.rows.len(), |ui, range| {
            let first = range.start;
            for i in range {
                let (rr, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
                let d = &self.rows[i];
                let k = (self.caricato.elapsed().as_secs_f32() - 0.028 * (i - first) as f32) / 0.32;
                if self.riga(ui, rr, d, &Aspetto { n: i, scelta: i == self.sel, sopra: resp.hovered(), k, secondo: &d.sub, mini: volti.get(i).copied().flatten(), stretta: false }) { chi = Some(i); }
                if resp.double_clicked() { act = Some((i, true)) } else if resp.clicked() { act = Some((i, false)) }
                if resp.secondary_clicked() { link = Some(i); }
            }
        });
        self.top = out.state.clamped_offset().y;
        if let Some((i, go)) = act {
            self.sel = i;
            if go { self.enter() }
        }
        if let Some(r) = chi.and_then(|i| self.rows.get(i).cloned()) { self.artista_di(r); }
        if let Some(i) = link { let r = self.rows.get(i).cloned(); self.condividi(r); }

        // registro: l'ultima riga, il resto sta nel terminale
        if self.show_log && let Some((t, testo)) = self.log.back() {
            let (y, nuova) = (r.bottom() - 20., self.t0.elapsed().as_secs_f32() - t);
            let n = ui.painter().text(pos2(r.left(), y), Align2::LEFT_CENTER, format!("{t:.2}"), font("mono", 12.), acc());
            line(ui, pos2(n.right() + 14., y), Align2::LEFT_CENTER, &self.strappo(testo, nuova / 0.4), font("mono", 12.), dim(), r.right() - n.right() - 24.);
            if nuova < 0.4 && !self.still { ui.ctx().request_repaint_after(self.passo()); }
        }
    }
}

impl eframe::App for App {
    /// Gira anche a finestra nascosta: qui si leggono i messaggi.
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Js(v) => self.on(v),
                Msg::Key(k) => self.key(&k),
                Msg::Prova(c, tx) => self.prova(c, tx),
            }
        }
        self.miccia(ctx);
        if ctx.input(|i| i.viewport().close_requested()) && !self.still && self.regia.spento.is_none_or(|t| t.elapsed().as_secs_f32() < 0.42) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if self.regia.spento.is_none() {
                self.regia.spento = Some(Instant::now());
                self.store.flush();
            }
        }
        if let Some(t) = self.regia.spento {
            if t.elapsed().as_secs_f32() >= 0.42 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            ctx.request_repaint_after(Duration::from_millis(16));
        }
        if let Some(t) = self.search_at {
            let left = t.saturating_duration_since(Instant::now());
            if left.is_zero() {
                self.search_at = None;
                self.search();
            } else {
                ctx.request_repaint_after(left);
            }
        }
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        self.chiedi_brano();
        // Ogni movimento del mouse chiede un fotogramma: senza vsync un tetto ci vuole.
        std::thread::sleep(Duration::from_millis(16).saturating_sub(self.last_frame.elapsed()));
        if ui.input(|i| i.viewport().visible() == Some(false)) { return; }
        if ui.input(|i| i.events.iter().any(|e| matches!(e,
            egui::Event::PointerMoved(_) | egui::Event::PointerButton { .. } | egui::Event::MouseWheel { .. }
            | egui::Event::Key { pressed: true, .. } | egui::Event::Text(_)))) {
            self.regia.sveglia();
        }
        let gl: Option<Arc<glow::Context>> = frame.gl().cloned();
        self.arrivate(ui.ctx());
        self.attiva = ui.input(|i| i.focused);
        self.keys(ui);

        let s = ui.ctx().content_rect();
        let dt = self.last_frame.elapsed().min(self.passo() * 2).as_secs_f32();
        self.last_frame = Instant::now();
        let still = self.still;
        let transition = |value: &mut f32, on: bool, duration: f32| {
            let target = if on { 1. } else { 0. };
            *value = if still { target } else { *value + (target - *value).clamp(-dt / duration, dt / duration) };
            *value != target
        };
        // vetrina, riposo e cartolina cambiano solo questo fotogramma, mai le scelte
        let atto = self.quadro_vetrina();
        let posa = self.cartolina.take();
        // la foto chiesta ora si scatta al fotogramma dopo: si resta in posa per due
        if let Some((tx, 0)) = &posa { self.cartolina = Some((tx.clone(), 1)); }
        let rest = self.riposa();
        self.nudo = rest || atto.is_some() || posa.is_some();
        let stelle = atto.as_ref().map_or(self.dove == Dove::Galassia, |a| a.cielo.is_some());
        let pagina = self.in_pagina();
        if let Some(gl) = &gl { self.scegli_immagine(gl, pagina); }
        self.a_cielo = stelle;
        let quale = atto.as_ref().map_or(self.prefs.tema, |a| a.tema);
        let tinge = self.tinge(ui.ctx(), quale) | transition(&mut self.vetroso, quale == tema::VETRO, 0.45);
        let expanded = self.wide || self.nudo || stelle;
        let wide_moving = transition(&mut self.regia.wide_mix, expanded, 0.45);
        let volto_moving = transition(&mut self.volto, pagina, if pagina { 0.45 } else { 0.35 });
        let real_moving = transition(&mut self.regia.real_mix, self.real, 0.3);
        let ease = |k: f32| k * k * (3. - 2. * k);
        let wide = if posa.is_some() { 1. } else { ease(self.regia.wide_mix) };
        let real = if atto.is_some() { 0. } else { self.regia.real_mix };
        let col = (s.width() * 0.36).clamp(280., 460.);
        let m = 28.;
        let side = (col - m).min(s.height() - 40. - 14. - 252.).max(120.);
        let small = Rect::from_min_size(pos2(m, 46.), Vec2::splat(side));
        let large = Rect::from_center_size(s.center(), Vec2::splat(s.width().max(s.height()) * 1.04));
        let cov = Rect::from_min_max(small.min.lerp(large.min, wide), small.max.lerp(large.max, wide));
        // da canzone ad artista: il quadrato della copertina cresce fino al volto
        let volto = if posa.is_some() || atto.is_some() { 0. } else { ease(self.volto) };
        let grande = Self::posto_volto(s);
        let cov = Rect::from_min_max(cov.min.lerp(grande.min, volto), cov.max.lerp(grande.max, volto));

        // tempo della scena: scorre solo se c'è qualcosa che si muove
        let ch = if posa.is_some() { 1. } else { (self.immagine_at.elapsed().as_secs_f32() / if pagina { 0.7 } else { 1.1 }).min(1.) };
        let (titolo, wave) = (self.changed.elapsed().as_secs_f32() < 1.1, (self.clicked.elapsed().as_secs_f32() / 0.9).min(1.));
        let boot = atto.as_ref().map_or(self.regia.acceso.elapsed().as_secs_f32().min(1.), |a| a.boot);
        let boost = atto.as_ref().map_or(self.regia.boost(self.still), |a| a.boost);
        let gira = self.playing || self.nastro.frena;
        let moving = !self.still && (gira || atto.is_some() || titolo || ch < 1. || wave < 1. || boot < 1. || boost > 0. || self.caricato.elapsed().as_secs_f32() < 1.);
        if moving {
            // la scena va alla velocità del nastro: rallenta e frena con la musica
            let giri = if gira { self.nastro.giri } else { 1. };
            self.time += dt * giri;
            if self.nastro.mano.is_none() && gira { self.nastro.disco = (self.nastro.disco + dt * giri * nastro::DISCO) % std::f32::consts::TAU; }
        }
        // i testi di vetro: nella galassia sempre, a tutta finestra solo col loro tema
        let cantano = self.versi_si && !self.versi.is_empty() && atto.is_none() && posa.is_none() && (stelle || self.vetro() && (self.wide || self.nudo));
        // la cartolina non ha né testi né lastre: valgono zero per i suoi fotogrammi, poi tutto riprende da dov'era
        let com_era = posa.is_some().then_some((self.liquido.presenza, self.liquido.posto, self.veste));
        let entra = if com_era.is_some() {
            (self.liquido.presenza, self.liquido.posto, self.veste) = (0., 0., 0.);
            false
        } else {
            // mentre arriva il testo della canzone nuova la galassia non si muove
            let aspetta = self.versi_si && self.versi.is_empty() && self.testi_at.is_some_and(|t| t.elapsed() < Duration::from_secs(4));
            transition(&mut self.liquido.presenza, cantano, if cantano { 0.6 } else { 0.16 })
                | (!aspetta && transition(&mut self.liquido.posto, cantano, 0.6))
                | transition(&mut self.veste, !self.nudo, 0.35)
        };
        let area = Rect::from_min_max(pos2(0., 40.), pos2(s.right(), s.bottom() - 208.));
        let guida = self.dove == Dove::Galassia && atto.is_none() && posa.is_none() && self.guida(ui, area, s, dt);
        if stelle && moving && !guida && atto.is_none() { self.cielo.vista.giro += dt * 0.035 * self.nastro.giri.min(1.5); }
        let vista = atto.as_ref().and_then(|a| a.cielo).unwrap_or(self.cielo.vista);
        let target = match ui.input(|i| i.pointer.hover_pos()) {
            Some(p) if !self.still => ((p - s.center()) / s.size() * 2.).clamp(Vec2::splat(-1.), Vec2::splat(1.)),
            _ => Vec2::ZERO,
        };
        let gap = target - self.mouse;
        self.mouse += gap * (dt * 7.).min(1.);
        if gap.length() < 0.004 {
            self.mouse = target;
        }

        let ppp = ui.ctx().pixels_per_point();
        let nasce = atto.as_ref().map_or(self.nascita(), |a| a.nasce);
        let cielo = if stelle { self.cielo_gl(gl.as_deref(), s, ppp, vista, nasce) } else { None };
        let scena = atto.as_ref().map_or(self.regia.scena(rest), |a| a.scena);
        let senza_volto = pagina && self.pagina.as_ref().is_some_and(|p| p.ritratto.as_ref().is_some_and(Vec::is_empty));
        let par = Params {
            tema: tema::adesso(), cielo, pioggia: if stelle { 0. } else { self.prefs.pioggia * if senza_volto { 1. } else { 1. - volto } }, faville: self.prefs.faville * if stelle { 0.35 } else { 1. - 0.5 * volto },
            ritratto: volto, barra: if stelle { 0. } else { wide.max(volto) * liscio(self.veste) },
            giro: self.nastro.disco,
            mouse: self.mouse.into(), click: self.click, cov: [cov.left() * ppp, cov.top() * ppp, cov.width() * ppp], time: self.time,
            change: if self.still { 1. } else { ch }, prog: if self.dur > 0. { (self.pos / self.dur) as f32 } else { 0. }, real, wide,
            mode: if stelle || volto > 0. { 0. } else { scena as f32 }, boost, boot: if self.still { 1. } else { boot },
            vetro: if stelle { 0. } else { self.vetroso }, scale: ppp, wave: if self.still { 1. } else { wave }, has: if self.has_art && !stelle && !senza_volto || pagina && !senza_volto && !self.mostrata.is_empty() { 1. } else { 0. }, list: egui::lerp(col..=s.width() * 0.55, volto) * ppp * (1. - wide),
        };
        if let Some(gl) = &gl { self.lente.misura(gl, [(s.width() * ppp).round() as i32, (s.height() * ppp).round() as i32]); }
        let g = self.gfx;
        ui.painter().add(egui::PaintCallback {
            rect: s,
            callback: Arc::new(egui_glow::CallbackFn::new(move |i, p| {
                let v = i.viewport_in_pixels();
                g.paint(p.gl(), [v.left_px as f32, v.from_bottom_px as f32], [v.width_px as f32, v.height_px as f32], &par);
            })),
        });

        if stelle { self.carta(ui, s, &vista, self.nudo); }
        let deck = Rect::from_min_max(pos2(m, small.bottom()), pos2(m + side.max(240.), s.bottom() - 22.));
        let wdeck = Rect::from_min_max(pos2(48., 0.), pos2(s.right() - 48., s.bottom() - 22.));
        let comandi = Rect::from_min_max(deck.min.lerp(wdeck.min, wide), deck.max.lerp(wdeck.max, wide));
        let lastra = self.lastra_comandi(ui, comandi, wide);
        let destra = Rect::from_min_max(pos2(col + 34., 0.), s.right_bottom() - vec2(24., 0.));
        let vetro = self.vetroso * self.veste > 0.;
        if vetro || self.liquido.presenza > 0. { self.copia(ui.painter()); }
        if vetro && pagina {
            self.lastre_alto(ui, s);
            self.lastre_pagina(ui, s);
        } else if vetro {
            self.lastre_alto(ui, s);
            self.lastre(ui, s, lastra, Rect::from_min_max(pos2(destra.left() - 16., 42.), pos2(destra.right() + 8., s.bottom() - 12.)), wide);
            self.copia(ui.painter()); // pulsanti e cursori vedono anche le lastre
        }
        if self.nudo {
            if posa.is_none() { ui.ctx().set_cursor_icon(egui::CursorIcon::None); }
        } else {
            self.bar(ui, s.width());
        }
        if !stelle && atto.is_none() {
            let hit = if self.wide { area } else if pagina { Self::zona_volto(s) } else { small };
            let c = ui.interact(hit, ui.scope_id().with("copertina"), Sense::click_and_drag());
            if let Some(p) = c.interact_pointer_pos() && c.clicked() {
                self.click = ((p - cov.min) / cov.size()).into();
                self.clicked = Instant::now();
            }
            if c.double_clicked() {
                self.key("f");
            }
            if !pagina { self.mano(ui, &c, cov, scena); }
            if scena == 2 && !pagina && c.hovered() && self.playing && !self.nudo {
                ui.ctx().set_cursor_icon(if self.nastro.mano.is_some() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
            }
        }
        let mut scorre = false;
        if self.liquido.presenza > 0. {
            let k = self.liquido.morbida() * if stelle { 1. } else { wide };
            let sotto = egui::lerp(s.bottom() - 250.0..=lastra.top(), liscio(self.veste));
            let posto = if stelle { Rect::from_min_max(pos2(s.width() * 0.565, 46.), pos2(s.width() * 0.96, sotto - 6.)) } else { Self::posto_testi(s, sotto) };
            scorre = self.parole_liquide(ui, posto.translate(vec2(if self.still { 0. } else { 40. * (1. - k) }, 0.)), k, dt);
        } else {
            self.liquido.sopra = None;
        }
        if posa.is_some() {
            self.firma(ui, s);
        } else if !pagina {
            self.deck(ui, comandi, wide);
        }
        if pagina && posa.is_none() {
            self.pagina_artista(ui, s);
        } else if wide < 0.02 {
            let r = destra;
            match self.dove {
                Dove::Impostazioni => self.impostazioni(ui, r),
                Dove::Scatola => self.scatola_nera(ui, r),
                _ => self.right(ui, r),
            }
            if self.dove == Dove::Impostazioni && self.imp.riga == impostazioni::RIGA_TESTI { // anteprima della grandezza
                let c = small.center();
                self.fondale(ui.painter(), Rect::from_center_size(c, vec2(small.width(), 92. * self.prefs.testi)), 24., Pasta::Barra, (0, 0.82), 1.);
                line(ui, c, Align2::CENTER_CENTER, "this is how they read", font("titolo", 44. * self.prefs.testi), fg(), small.width() - 20.);
            }
        }
        self.edges(ui, s);
        if let Some(t) = self.regia.cambio {
            let a = (2.2 - t.elapsed().as_secs_f32()).clamp(0., 1.);
            if a > 0. {
                ui.painter().text(pos2(ui.max_rect().center().x, 22.), Align2::CENTER_CENTER, MODI[self.regia.modo], font("mono", 14.), acc().gamma_multiply(a));
                ui.ctx().request_repaint_after(self.passo());
            } else {
                self.regia.cambio = None;
            }
        }
        if posa.is_none() { self.testo(ui, s, wide); }
        if wide < 0.02 && posa.is_none() {
            if pagina {
                if let Some(px) = self.pagina.as_ref().and_then(|p| p.ritratto.as_ref()) { self.mirino(ui, cov, Self::zona_volto(s), px); }
            } else if self.regia.modo == 0 && volto <= 0. { self.mirino(ui, small, small, &self.pixel); }
        }
        // rotella sulla copertina o sui comandi: volume
        let zona = if self.wide { s } else if pagina { Self::zona_volto(s) } else { Rect::from_min_max(s.min, pos2(col + 10., s.bottom())) };
        let giro = ui.input(|i| if i.pointer.hover_pos().is_some_and(|p| zona.contains(p)) { i.smooth_scroll_delta().y } else { 0. });
        if giro != 0. && !self.regia.console && self.dove != Dove::Galassia && !self.nudo { self.volume_fine(giro / 900.); }
        if posa.is_none() {
        self.volume_grande(ui, if expanded { Rect::from_min_max(s.min, pos2(s.right(), s.bottom() - 200.)) } else if pagina { Self::zona_volto(s) } else { small });
        self.diagnostic(ui, s);
        self.intercetta(ui, s);
        self.legend(ui, s);
        self.console(ui, s);
        self.conto(ui, s);
        self.flash(ui, s);
        }
        self.crt(ui, s);
        if let Some((tx, n)) = posa {
            if n == 0 { self.scatta(ui.ctx(), tx); }
            ui.ctx().request_repaint();
        }
        if let Some(c) = com_era { (self.liquido.presenza, self.liquido.posto, self.veste) = c; }

        for (path, tx) in self.shots.drain(..) {
            crate::foto(ui.ctx(), path, tx);
        }
        self.frames += 1;
        self.mosse += ui.input(|i| i.events.iter().filter(|e| matches!(e, egui::Event::PointerMoved(_))).count()) as u64;
        self.cause = ui.ctx().repaint_causes().iter().map(ToString::to_string).collect();
        if self.first.is_none() {
            self.first = Some(self.t0.elapsed().as_millis());
            self.say("window ready");
        }
        if moving || wide_moving || volto_moving || real_moving || tinge || guida || self.mouse != target {
            ui.ctx().request_repaint_after(self.passo());
        }
        if scorre || entra { ui.ctx().request_repaint_after(Duration::from_millis(16)); } // le molle vogliono 60 fotogrammi
        // con le animazioni ridotte nessun altro chiede il fotogramma della parola dopo
        if self.still && self.versi_si && (self.playing || self.nastro.frena) && (self.wide || self.nudo || stelle) && let Some(t) = self.liquido.prossimo(self.adesso()) {
            let fra = (t - self.adesso()) / f64::from(self.nastro.giri.max(0.1));
            ui.ctx().request_repaint_after(Duration::from_secs_f64(fra.clamp(0.016, 5.) + 0.004));
        }
        self.store.flush();
        self.punto.flush();
    }

    fn on_exit(&mut self, _: Option<&glow::Context>) {
        self.scatola.chiudi(Instant::now());
        self.punto.flush();
        self.store.flush();
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn coda_senza_i_brani_spariti() {
        let q = || ["a", "x", "b", "y"].map(|p| Row { play: p.into(), ..Row::default() }).to_vec();
        let via = HashSet::from(["x".to_owned(), "y".to_owned()]);
        let resto = |i| senza(q(), i, &via).map(|(q, i, u)| (q.iter().map(|r| r.play.clone()).collect::<String>(), i, u));
        assert_eq!(resto(0), Some(("ab".into(), 0, true)));
        assert_eq!(resto(1), Some(("ab".into(), 1, false))); // si passa al successivo
        assert_eq!(resto(2), Some(("ab".into(), 1, true)));
        assert_eq!(resto(3), None);
        assert_eq!(senza(q(), 3, &HashSet::new()).map(|x| (x.0.len(), x.1, x.2)), Some((4, 3, true)));
    }
}
