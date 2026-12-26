//! Scene, terminale, riposo e telemetria: nessun accesso all'audio o alle credenziali.
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

pub const MODI: [&str; 7] = ["ascii", "tunnel", "vinyl", "hologram", "globe", "helix", "city"];
pub const COMANDI: [&str; 40] = ["share", "galaxy", "settings", "black box", "showcase", "postcard", "tape ", "loop ", "loop off", "self-destruct ", "self-destruct song", "self-destruct cancel", "theme ember", "theme violet", "theme matrix", "theme ice", "theme blood", "theme cover", "theme glass", "mute", "lyrics", "intercept", "search ", "artist ", "keys", "mode ascii", "mode tunnel", "mode vinyl", "mode hologram", "mode globe", "mode helix", "mode city", "volume ", "jump ", "calm", "overdrive", "idle", "dossier", "star", "help"];
const KONAMI: [&str; 10] = ["su", "su", "giu", "giu", "sinistra", "destra", "sinistra", "destra", "b", "a"];

#[derive(Debug, PartialEq)]
pub enum Comando { Modo(usize), Volume(f32), Salto(f64), Quiete, Overdrive, Riposo, Dossier, Stella, Aiuto, Tasti, Muto, Testi, Intercetta, Cerca(String), Artista(String), Galassia, Impostazioni, Scatola, Vetrina, Cartolina, Condividi, Nastro(f32), Loop(Option<(f64, f64)>), Bomba(Innesco), Tema(usize) }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Innesco { Tra(f64), Brano, Mai } // minuti

/// «m:ss» in secondi.
fn istante(t: &str) -> Option<f64> {
    let (m, s) = t.split_once(':')?;
    let s = s.parse::<u32>().ok().filter(|s| *s < 60)?;
    Some(f64::from(m.parse::<u32>().ok()?) * 60. + f64::from(s))
}
fn numero(t: &str, min: f32, max: f32) -> Option<f32> {
    t.replace(',', ".").parse::<f32>().ok().filter(|v| v.is_finite() && (min..=max).contains(v))
}

pub fn parse(s: &str) -> Option<Comando> {
    let words: Vec<_> = s.split_whitespace().collect();
    match words.as_slice() {
        ["mode", m] => MODI.iter().position(|v| v == m).map(Comando::Modo),
        ["volume", v] => v.parse::<f32>().ok().filter(|v| v.is_finite() && (0. ..=100.).contains(v)).map(|v| Comando::Volume(v / 100.)),
        ["jump", t] => istante(t).map(Comando::Salto),
        ["theme", t] => crate::tema::NOMI.iter().position(|v| v == t).map(Comando::Tema),
        ["tape", v] => numero(v, 0.5, 1.5).map(Comando::Nastro),
        ["loop", "off"] => Some(Comando::Loop(None)),
        ["loop", a, b] => Some((istante(a)?, istante(b)?)).filter(|(a, b)| b > a).map(|p| Comando::Loop(Some(p))),
        ["self-destruct", "cancel"] => Some(Comando::Bomba(Innesco::Mai)),
        ["self-destruct", "song"] => Some(Comando::Bomba(Innesco::Brano)),
        ["self-destruct", m] => numero(m, 0.1, 600.).map(|m| Comando::Bomba(Innesco::Tra(m.into()))),
        ["galaxy"] => Some(Comando::Galassia), ["settings"] => Some(Comando::Impostazioni),
        ["black", "box"] => Some(Comando::Scatola),
        ["showcase"] => Some(Comando::Vetrina), ["postcard"] => Some(Comando::Cartolina), ["share"] => Some(Comando::Condividi),
        ["search", rest @ ..] if !rest.is_empty() => Some(Comando::Cerca(rest.join(" "))),
        ["artist", rest @ ..] if !rest.is_empty() => Some(Comando::Artista(rest.join(" "))),
        ["mute"] => Some(Comando::Muto), ["lyrics"] => Some(Comando::Testi), ["intercept"] => Some(Comando::Intercetta),
        ["keys"] => Some(Comando::Tasti),
        ["calm"] => Some(Comando::Quiete), ["overdrive"] => Some(Comando::Overdrive),
        ["idle"] => Some(Comando::Riposo), ["dossier"] => Some(Comando::Dossier),
        ["star"] => Some(Comando::Stella), ["help"] => Some(Comando::Aiuto), _ => None,
    }
}

pub struct Regia {
    pub modo: usize,
    pub wide_mix: f32,
    pub real_mix: f32,
    pub console: bool,
    pub focus: bool,
    pub testo: String,
    pub risposta: String,
    pub dossier: bool,
    pub attivo: Instant,
    pub riposo_dopo: u64, // secondi, 0: mai
    pub riposo_ora: bool,
    pub turbo: Option<Instant>,
    pub acceso: Instant,
    pub campione: Instant,
    pub frames: u64,
    pub fps: Option<f32>,
    pub rss: Option<u64>,
    pub letture: u64,
    pub chrome: u32,
    pub cpu: [VecDeque<f32>; 2], // app, chrome: percento di un core
    pub ram: [f32; 2],
    prima: Option<[u64; 2]>,
    pub scheda: String,
    pub kb: f64,
    pub pezzi: u32,
    pub licenza: Option<f64>,
    pub bitrate: u64,
    pub tasti: bool,
    pub cambio: Option<Instant>,
    pub spento: Option<Instant>,
    sequenza: Vec<String>,
}
impl Regia {
    pub fn new() -> Self {
        let now = Instant::now();
        Self { modo: 0, wide_mix: 0., real_mix: 0., console: false, focus: false, testo: String::new(), risposta: String::new(), dossier: false,
            attivo: now, riposo_dopo: 60, riposo_ora: false, turbo: None, acceso: now, campione: now, frames: 0, fps: None, rss: None, letture: 0, chrome: 0, cpu: Default::default(), ram: [0.; 2], prima: None,
            scheda: String::new(), kb: 0., pezzi: 0, licenza: None, bitrate: 0, tasti: false, cambio: None, spento: None, sequenza: vec![] }
    }
    pub fn riposo(&self, playing: bool) -> bool {
        playing && !self.console && !self.dossier
            && (self.riposo_ora || self.riposo_dopo > 0 && self.attivo.elapsed() >= Duration::from_secs(self.riposo_dopo))
    }
    pub fn sveglia(&mut self) {
        (self.attivo, self.riposo_ora) = (Instant::now(), false);
    }
    /// A riposo le scene si alternano da sole ogni 40 secondi.
    pub fn scena(&self, playing: bool) -> usize {
        let n = if self.riposo(playing) { self.attivo.elapsed().as_secs().saturating_sub(if self.riposo_ora { 0 } else { self.riposo_dopo }) / 40 } else { 0 };
        (self.modo + n as usize) % MODI.len()
    }
    pub fn boost(&self, still: bool) -> f32 {
        if still { return 0.; }
        self.turbo.map_or(0., |t| {
            let t = t.elapsed().as_secs_f32();
            (t / 0.6).min(1.) * ((8. - t) / 2.).clamp(0., 1.)
        })
    }
    pub fn tasto(&mut self, k: &str) -> bool {
        self.sveglia();
        self.sequenza.push(k.into());
        if self.sequenza.len() > KONAMI.len() { self.sequenza.remove(0); }
        if self.sequenza.iter().map(String::as_str).eq(KONAMI) {
            self.sequenza.clear();
            self.turbo = Some(Instant::now());
            return true;
        }
        false
    }
    pub fn completa(&mut self) {
        if let Some(c) = COMANDI.iter().find(|c| c.starts_with(self.testo.trim_start())) {
            self.testo = (*c).into();
        }
    }
    pub fn campiona(&mut self, frames: u64) {
        let dt = self.campione.elapsed().as_secs_f32();
        if dt < 1. { return; }
        self.fps = Some((frames - self.frames) as f32 / dt);
        self.frames = frames;
        self.campione = Instant::now();
        self.rss = std::fs::read_to_string("/proc/self/status").ok().and_then(|s| rss(&s));
        self.letture += 1;
        let (cpu, ram) = processi(self.chrome);
        if let Some(p) = self.prima {
            for i in 0..2 {
                // un tick è un centesimo di secondo
                self.cpu[i].push_back(cpu[i].saturating_sub(p[i]) as f32 / dt);
                if self.cpu[i].len() > 60 { self.cpu[i].pop_front(); }
            }
        }
        self.prima = Some(cpu);
        self.ram = ram;
    }
}
/// Tick di CPU e MB di RAM di questo processo e di Chrome con tutti i suoi figli.
fn processi(chrome: u32) -> ([u64; 2], [f32; 2]) {
    let me = std::process::id();
    let mut all: HashMap<u32, (u32, u64)> = HashMap::new();
    for e in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Some(pid) = e.file_name().to_str().and_then(|n| n.parse().ok()) else { continue };
        let Ok(s) = std::fs::read_to_string(e.path().join("stat")) else { continue };
        let Some((_, r)) = s.rsplit_once(") ") else { continue };
        let f: Vec<&str> = r.split(' ').collect();
        let n = |i: usize| f.get(i).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
        all.insert(pid, (n(1) as u32, n(11) + n(12)));
    }
    let (mut cpu, mut ram) = ([0; 2], [0.; 2]);
    for (&pid, &(_, t)) in &all {
        let (mut p, mut hops) = (pid, 0);
        while p != chrome && p > 1 && hops < 12 {
            p = all.get(&p).map_or(0, |v| v.0);
            hops += 1;
        }
        let i = if pid == me { 0 } else if chrome > 0 && p == chrome { 1 } else { continue };
        cpu[i] += t;
        ram[i] += pss(pid);
    }
    (cpu, ram)
}
/// Memoria proporzionale: quella condivisa tra i processi si conta una volta sola.
fn pss(pid: u32) -> f32 {
    std::fs::read_to_string(format!("/proc/{pid}/smaps_rollup")).ok()
        .and_then(|s| s.lines().find_map(|l| l.strip_prefix("Pss:")?.split_whitespace().next()?.parse::<f32>().ok()))
        .unwrap_or(0.) / 1024.
}
fn rss(s: &str) -> Option<u64> {
    s.lines().find_map(|l| l.strip_prefix("VmRSS:").and_then(|v| v.split_whitespace().next()?.parse().ok()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn comandi_validati() {
        for (i, m) in MODI.iter().enumerate() { assert_eq!(parse(&format!("mode {m}")), Some(Comando::Modo(i))); }
        assert_eq!(parse("jump 1:05"), Some(Comando::Salto(65.)));
        assert_eq!(parse("volume 25"), Some(Comando::Volume(0.25)));
        for s in ["volume NaN", "volume inf", "volume -1", "volume 101", "jump 1:60", "jump -1:00", "mode fake", "calm extra", "search"] { assert_eq!(parse(s), None, "{s}"); }
        assert_eq!(parse("tape 0.8"), Some(Comando::Nastro(0.8)));
        assert_eq!(parse("loop 0:30 1:05"), Some(Comando::Loop(Some((30., 65.)))));
        assert_eq!(parse("loop off"), Some(Comando::Loop(None)));
        assert_eq!(parse("self-destruct 25"), Some(Comando::Bomba(Innesco::Tra(25.))));
        assert_eq!(parse("theme ice"), Some(Comando::Tema(3)));
        for s in ["tape 2", "tape x", "loop 1:00 0:30", "loop 1:00", "self-destruct -3", "self-destruct NaN", "theme fake"] { assert_eq!(parse(s), None, "{s}"); }
        assert_eq!(parse("search  daft punk"), Some(Comando::Cerca("daft punk".into())));
        let mut r = Regia::new();
        r.testo = "mode vi".into(); r.completa(); assert_eq!(r.testo, "mode vinyl");
        r.testo = "inesistente".into(); r.completa(); assert_eq!(r.testo, "inesistente");
        assert!(COMANDI.iter().filter(|s| !s.ends_with(' ')).all(|s| parse(s).is_some()));
    }
    #[test]
    fn sequenza_riposo_e_quiete() {
        let mut r = Regia::new();
        for k in KONAMI { r.tasto(k); }
        assert!(r.turbo.is_some());
        r.turbo = Some(Instant::now() - Duration::from_secs(2));
        assert_eq!(r.boost(false), 1.);
        assert_eq!(r.boost(true), 0.);
        r.turbo = Some(Instant::now() - Duration::from_secs(9));
        assert_eq!(r.boost(false), 0.);
        r.attivo = Instant::now() - Duration::from_secs(61);
        assert!(r.riposo(true)); assert!(!r.riposo(false));
        r.console = true; assert!(!r.riposo(true)); r.console = false;
        r.tasto("v"); assert!(!r.riposo(true));
        r.riposo_dopo = 0; r.attivo -= Duration::from_secs(4000); assert!(!r.riposo(true));
        r.riposo_ora = true; assert!(r.riposo(true)); r.sveglia(); assert!(!r.riposo(true));
    }
    #[test]
    fn memoria_e_campionamento() {
        assert_eq!(rss("Name: app\nVmRSS:\t1234 kB\n"), Some(1234));
        assert_eq!(rss("Name: app"), None);
        let mut r = Regia::new(); r.campiona(2); assert_eq!(r.letture, 0);
        r.campione -= Duration::from_secs(2); r.campiona(60);
        assert_eq!(r.letture, 1); assert!(r.fps.unwrap() <= 30.);
        r.campiona(61); assert_eq!(r.letture, 1);
    }
}
