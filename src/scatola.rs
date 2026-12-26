//! La scatola nera: le statistiche d'ascolto, solo su questo PC, in righe JSON aggiunte in coda.
use crate::dati::Row;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const BUCO: Duration = Duration::from_secs(5); // oltre, il PC era sospeso
const PEZZO: f64 = 60.;
const SOGLIA: u64 = 200; // decimi di secondo per valere un ascolto
const GIORNI: i64 = 14;

#[derive(Default, Clone)]
pub struct Voce {
    pub nome: String,
    pub artista: String,
    pub art: String,
    pub ascolti: u32,
    pub secondi: f64,
}

#[derive(Default, Clone)]
pub struct Conti {
    pub totale: f64,
    pub ascolti: u32,
    pub brani: usize,
    pub artisti: usize,
    pub ore: [f64; 24],             // secondi ascoltati per ora del giorno locale
    pub giorni: Vec<(String, f64)>, // ultimi 14 giorni fino a oggi: («24/12», secondi)
    pub top: Vec<Voce>,
    pub top_artisti: Vec<(String, f64)>,
    pub dal: Option<String>,
}

type Chiave = (String, String); // nome e artista in minuscolo

struct Brano {
    voce: Voce, // i secondi stanno in `decimi`
    decimi: u64,
    corrente: u64, // decimi sentiti nell'ultimo ascolto
}

/// L'aggregato di tutto quello che è nel file. Si conta in decimi interi: rileggendo torna uguale.
#[derive(Default)]
struct Somma {
    totale: u64,
    ascolti: u32,
    ore: [u64; 24],
    giorni: HashMap<u32, u64>, // aaaammgg
    indice: HashMap<Chiave, usize>,
    brani: Vec<Brano>,
    artisti: HashMap<String, (String, u64)>,
    primo: Option<i64>,
}

/// Il pezzo di ascolto non ancora scritto.
struct Pezzo {
    t: i64,
    decimi: u64,
    nuovo: bool,
}

struct Corrente {
    chiave: Chiave,
    nome: String,
    artista: String,
    art: String,
    inizio: i64,
    secondi: f64, // non ancora scritti
    nuovo: bool,
}

impl Corrente {
    fn pezzo(&self) -> Option<Pezzo> {
        (self.secondi >= 1.).then(|| Pezzo { t: self.inizio, decimi: (self.secondi * 10.).round() as u64, nuovo: self.nuovo })
    }
}

fn soglia(prima: u64, decimi: u64) -> bool {
    prima < SOGLIA && prima + decimi >= SOGLIA
}

impl Somma {
    fn aggiungi(&mut self, p: Pezzo, chiave: &Chiave, nome: &str, artista: &str, art: &str) {
        let (giorno, ora) = locale(p.t);
        self.totale += p.decimi;
        self.ore[ora] += p.decimi;
        *self.giorni.entry(giorno).or_default() += p.decimi;
        self.primo = Some(self.primo.map_or(p.t, |x| x.min(p.t)));
        if !artista.is_empty() {
            self.artisti.entry(chiave.1.clone()).or_insert_with(|| (artista.to_owned(), 0)).1 += p.decimi;
        }
        let i = *self.indice.entry(chiave.clone()).or_insert_with(|| {
            let voce = Voce { nome: nome.to_owned(), artista: artista.to_owned(), ..Voce::default() };
            self.brani.push(Brano { voce, decimi: 0, corrente: 0 });
            self.brani.len() - 1
        });
        let b = &mut self.brani[i];
        if p.nuovo {
            b.corrente = 0;
        }
        if soglia(b.corrente, p.decimi) {
            b.voce.ascolti += 1;
            self.ascolti += 1;
        }
        b.corrente += p.decimi;
        b.decimi += p.decimi;
        if !art.is_empty() && b.voce.art != art {
            b.voce.art = art.to_owned();
        }
    }

    fn riga(&mut self, riga: &[u8]) {
        let Ok(v) = serde_json::from_slice::<Value>(riga) else { return };
        let (Some(t), Some(s), Some(nome)) = (v["t"].as_i64(), v["s"].as_f64(), v["nome"].as_str()) else { return };
        if nome.is_empty() || !(0. ..86400.).contains(&s) {
            return;
        }
        let artista = v["artista"].as_str().unwrap_or("");
        let p = Pezzo { t, decimi: (s * 10.).round() as u64, nuovo: v["n"] == 1 };
        self.aggiungi(p, &chiave(nome, artista), nome, artista, v["art"].as_str().unwrap_or(""));
    }
}

fn chiave(nome: &str, artista: &str) -> Chiave {
    (nome.to_lowercase(), artista.to_lowercase())
}

/// Giorno (aaaammgg) e ora nel fuso del PC.
pub fn locale(t: i64) -> (u32, usize) {
    let t = t as libc::time_t;
    // SAFETY: localtime_r scrive solo in `tm`, che è nostra; una `tm` tutta a zero è un valore valido.
    let tm = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        tm
    };
    let giorno = (tm.tm_year + 1900) as u32 * 10000 + (tm.tm_mon + 1) as u32 * 100 + tm.tm_mday as u32;
    (giorno, (tm.tm_hour as usize).min(23))
}

/// I primi `n` secondo `ordine`, senza ordinare tutto il resto.
fn primi<T>(mut v: Vec<T>, n: usize, ordine: impl Fn(&T, &T) -> std::cmp::Ordering) -> Vec<T> {
    if v.len() > n {
        v.select_nth_unstable_by(n, &ordine);
        v.truncate(n);
    }
    v.sort_by(ordine);
    v
}

pub struct Scatola {
    pub accesa: bool,
    file: PathBuf,
    somma: Somma,
    ora: Option<Corrente>,
    ultimo: Option<(Instant, i64)>, // ultima chiamata in cui suonava
    monca: bool,                    // il file finisce a metà riga
}

impl Scatola {
    /// File mancante = vuota; le righe rovinate si saltano.
    pub fn apri(file: PathBuf, accesa: bool) -> Self {
        let dati = std::fs::read(&file).unwrap_or_default();
        let mut somma = Somma::default();
        for riga in dati.split(|&c| c == b'\n') {
            somma.riga(riga);
        }
        let monca = dati.last().is_some_and(|&c| c != b'\n');
        Self { accesa, file, somma, ora: None, ultimo: None, monca }
    }

    /// Somma al brano di prima il tempo passato da quando lo si è visto suonare.
    fn avanza(&mut self, ora: Instant) {
        if let (Some(c), Some((prima, unix))) = (&mut self.ora, self.ultimo.take()) {
            if c.secondi == 0. {
                c.inizio = unix;
            }
            c.secondi += ora.saturating_duration_since(prima).min(BUCO).as_secs_f64();
        }
    }

    fn scrivi(&mut self) {
        let Some(c) = &mut self.ora else { return };
        let Some(p) = c.pezzo() else { return };
        let v = json!({"t": p.t, "s": p.decimi as f64 / 10., "n": u8::from(p.nuovo), "nome": c.nome, "artista": c.artista, "art": c.art});
        let riga = format!("{}{v}\n", if self.monca { "\n" } else { "" });
        let file = std::fs::OpenOptions::new().append(true).create(true).mode(0o600).open(&self.file);
        // se il disco rifiuta, il pezzo resta almeno in memoria fino all'uscita
        self.monca = file.and_then(|mut f| f.write_all(riga.as_bytes())).is_err();
        self.somma.aggiungi(p, &c.chiave, &c.nome, &c.artista, &c.art);
        c.secondi = 0.;
        c.nuovo = false;
    }

    /// Da chiamare a ogni cambio di stato e circa una volta al secondo mentre suona.
    pub fn segui(&mut self, r: &Row, suona: bool, ora: Instant, unix: i64) {
        if !self.accesa {
            return;
        }
        let suonava = self.ultimo.is_some();
        self.avanza(ora);
        let k = chiave(&r.name, &r.sub);
        if self.ora.as_ref().is_none_or(|c| c.chiave != k) {
            self.scrivi();
            self.ora = (!r.name.is_empty()).then(|| Corrente {
                chiave: k,
                nome: r.name.clone(),
                artista: r.sub.clone(),
                art: r.art.clone(),
                inizio: unix,
                secondi: 0.,
                nuovo: true,
            });
        } else {
            if let Some(c) = &mut self.ora
                && !r.art.is_empty()
                && c.art != r.art
            {
                c.art.clone_from(&r.art);
            }
            if (suonava && !suona) || self.ora.as_ref().is_some_and(|c| c.secondi >= PEZZO) {
                self.scrivi();
            }
        }
        self.ultimo = suona.then_some((ora, unix));
    }

    /// Scrive quello che è rimasto (uscita, spegnimento).
    pub fn chiudi(&mut self, ora: Instant) {
        if self.accesa {
            self.avanza(ora);
            self.scrivi();
        }
    }

    pub fn accendi(&mut self, si: bool, ora: Instant) {
        if si != self.accesa {
            self.chiudi(ora);
            self.accesa = si;
            self.ora = None;
            self.ultimo = None;
        }
    }

    pub fn cancella(&mut self) -> std::io::Result<()> {
        match std::fs::remove_file(&self.file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        self.somma = Somma::default();
        self.monca = false;
        self.ultimo = None;
        if let Some(c) = &mut self.ora {
            c.secondi = 0.;
            c.nuovo = true;
        }
        Ok(())
    }

    /// Secondi ascoltati di un artista. Solo se almeno uno di questi brani è passato di qui: il nome da solo non distingue gli omonimi.
    pub fn di(&self, nome: &str, brani: &[Row]) -> Option<f64> {
        if !brani.iter().any(|r| self.somma.indice.contains_key(&chiave(&r.name, &r.sub))) { return None; }
        let nome = nome.to_lowercase();
        let d: u64 = self.somma.artisti.values().filter(|(n, _)| crate::galassia::principale(n).to_lowercase() == nome).map(|(_, d)| d).sum();
        (d > 0).then_some(d as f64 / 10.)
    }

    /// Comprende anche l'ascolto in corso non ancora scritto.
    pub fn conti(&self, unix: i64) -> Conti {
        let s = &self.somma;
        let sec = |d: u64| d as f64 / 10.;
        let vivo = self.ora.as_ref().and_then(|c| c.pezzo().map(|p| (c, p)));
        let (mut totale, mut ascolti, mut ore, mut dal) = (s.totale, s.ascolti, s.ore, s.primo);
        let (mut brani, mut artisti) = (s.brani.len(), s.artisti.len());
        // il brano e l'artista in corso, con il pezzo non scritto già sommato
        let (mut indice, mut voce, mut artista, mut giorno_vivo) = (None, None, None, (0, 0));
        if let Some((c, p)) = &vivo {
            let (giorno, h) = locale(p.t);
            giorno_vivo = (giorno, p.decimi);
            totale += p.decimi;
            ore[h] += p.decimi;
            dal = Some(dal.map_or(p.t, |x| x.min(p.t)));
            indice = s.indice.get(&c.chiave).copied();
            let b = indice.map(|i| &s.brani[i]);
            let mut v = b.map_or_else(|| Voce { nome: c.nome.clone(), artista: c.artista.clone(), ..Voce::default() }, |b| b.voce.clone());
            if soglia(b.filter(|_| !p.nuovo).map_or(0, |b| b.corrente), p.decimi) {
                v.ascolti += 1;
                ascolti += 1;
            }
            if !c.art.is_empty() {
                v.art.clone_from(&c.art);
            }
            brani += usize::from(b.is_none());
            voce = Some((b.map_or(0, |b| b.decimi) + p.decimi, v));
            if !c.artista.is_empty() {
                let a = s.artisti.get(&c.chiave.1);
                artisti += usize::from(a.is_none());
                artista = Some(a.map_or_else(|| (c.artista.as_str(), p.decimi), |(n, d)| (n.as_str(), d + p.decimi)));
            }
        }
        let chiave_artista = vivo.as_ref().map(|(c, _)| c.chiave.1.as_str());

        let mut v: Vec<(u64, &Voce)> = s.brani.iter().enumerate().filter(|(i, _)| Some(*i) != indice).map(|(_, b)| (b.decimi, &b.voce)).collect();
        v.extend(voce.as_ref().map(|(d, v)| (*d, v)));
        let top = primi(v, 8, |a, b| (b.0, b.1.ascolti, &a.1.nome).cmp(&(a.0, a.1.ascolti, &b.1.nome)));

        let mut a: Vec<(&str, u64)> =
            s.artisti.iter().filter(|(k, _)| artista.is_none() || Some(k.as_str()) != chiave_artista).map(|(_, (n, d))| (n.as_str(), *d)).collect();
        a.extend(artista);
        let top_artisti = primi(a, 6, |a, b| (b.1, a.0).cmp(&(a.1, b.0)));

        // si parte dal mezzogiorno di oggi: il cambio dell'ora non fa saltare giorni
        let mezzogiorno = unix + (12 - locale(unix).1 as i64) * 3600;
        let giorni = (0..GIORNI)
            .rev()
            .map(|i| {
                let g = locale(mezzogiorno - i * 86400).0;
                let d = s.giorni.get(&g).copied().unwrap_or(0) + if g == giorno_vivo.0 { giorno_vivo.1 } else { 0 };
                (giorno(g), sec(d))
            })
            .collect();

        Conti {
            totale: sec(totale),
            ascolti,
            brani,
            artisti,
            ore: ore.map(sec),
            giorni,
            top: top.into_iter().map(|(d, v)| Voce { secondi: sec(d), ..v.clone() }).collect(),
            top_artisti: top_artisti.into_iter().map(|(n, d)| (n.to_owned(), sec(d))).collect(),
            dal: dal.map(|t| {
                let g = locale(t).0;
                format!("{} {}", giorno(g), g / 10000)
            }),
        }
    }
}

/// «23 Dec» da un giorno scritto come 20261223.
fn giorno(g: u32) -> String {
    let mese = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][(g / 100 % 100) as usize - 1];
    format!("{} {mese}", g % 100)
}

#[cfg(test)]
mod prove {
    use super::*;
    const T: i64 = 1_798_110_000; // dicembre 2026

    struct Banco {
        s: Scatola,
        t0: Instant,
    }
    impl Banco {
        fn nuovo(nome: &str) -> Self {
            let p = file(nome);
            let _ = std::fs::remove_file(&p);
            Self { s: Scatola::apri(p, true), t0: Instant::now() }
        }
        fn a(&mut self, sec: f64, r: &Row, suona: bool) {
            self.s.segui(r, suona, self.t0 + Duration::from_secs_f64(sec), T + sec as i64);
        }
        /// Suona `r` da `da` per `per` secondi, una chiamata al secondo.
        fn suona(&mut self, da: u32, per: u32, r: &Row) {
            for i in da..=da + per {
                self.a(i as f64, r, true);
            }
        }
        fn fine(&mut self, sec: f64) {
            self.s.chiudi(self.t0 + Duration::from_secs_f64(sec));
        }
        fn riletta(&self) -> Scatola {
            Scatola::apri(self.s.file.clone(), true)
        }
    }
    fn file(nome: &str) -> PathBuf {
        std::env::temp_dir().join(format!("scatola-{}-{nome}.jsonl", std::process::id()))
    }
    fn brano(nome: &str, artista: &str) -> Row {
        Row { name: nome.into(), sub: artista.into(), art: "u".into(), ..Row::default() }
    }
    fn testo(c: &Conti) -> String {
        let top: Vec<_> = c.top.iter().map(|v| (&v.nome, &v.artista, &v.art, v.ascolti, v.secondi)).collect();
        format!("{:?}", (c.totale, c.ascolti, c.brani, c.artisti, c.ore, &c.giorni, top, &c.top_artisti, &c.dal))
    }

    #[test]
    fn conta_il_tempo_vero_col_tetto_dei_cinque_secondi() {
        let mut b = Banco::nuovo("tetto");
        let r = brano("Uno", "A");
        b.a(0., &r, true);
        b.a(1.5, &r, true);
        b.a(3600., &r, true); // sospeso: solo 5
        assert_eq!(b.s.conti(T).totale, 6.5);
        b.a(3601., &r, false);
        b.a(3700., &r, false);
        assert_eq!(b.s.conti(T).totale, 7.5);
        assert_eq!(b.riletta().conti(T).totale, 7.5);
    }

    #[test]
    fn pausa_non_raddoppia_e_soglia_dei_venti() {
        let mut b = Banco::nuovo("soglia");
        let (r, maiusc) = (brano("Uno", "A"), brano("UNO", "a"));
        b.suona(0, 12, &r);
        b.a(13., &r, false);
        assert_eq!(b.s.conti(T).ascolti, 0);
        b.suona(100, 10, &maiusc);
        assert_eq!(b.s.conti(T).ascolti, 1); // non ancora scritto
        b.a(111., &r, false);
        b.suona(200, 30, &r);
        b.suona(231, 19, &brano("Due", "A")); // il cambio brano dà un secondo a Uno, poi 19 a Due
        b.fine(250.);
        let c = b.riletta().conti(T);
        assert_eq!((c.ascolti, c.brani, c.artisti, c.totale), (1, 2, 1, 74.));
        assert_eq!((c.top[0].nome.as_str(), c.top[0].secondi, c.top[0].ascolti), ("Uno", 55., 1));
        assert_eq!(c.top_artisti, [("A".to_owned(), 74.)]);
        b.suona(300, 20, &r); // di nuovo Uno dopo Due: secondo ascolto
        assert_eq!(b.s.conti(T).ascolti, 2);
    }

    #[test]
    fn scrive_ogni_minuto_e_rilegge_uguale() {
        let mut b = Banco::nuovo("minuto");
        b.suona(0, 130, &brano("Uno", "A"));
        assert_eq!(b.riletta().conti(T).totale, 120.);
        b.suona(131, 40, &brano("Due", "B"));
        b.suona(172, 7, &brano("Tre", ""));
        let prima = b.s.conti(T + 200);
        assert_eq!((prima.brani, prima.artisti, prima.top.len()), (3, 2, 3));
        b.fine(179.);
        assert_eq!(testo(&prima), testo(&b.s.conti(T + 200)));
        assert_eq!(testo(&prima), testo(&b.riletta().conti(T + 200)));
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&b.s.file).unwrap().permissions().mode() & 0o777, 0o600);
    }

    #[test]
    fn spenta_non_scrive_e_cancella_riparte() {
        let mut b = Banco::nuovo("spenta");
        let r = brano("Uno", "A");
        b.s.accendi(false, b.t0);
        b.suona(0, 100, &r);
        b.fine(100.);
        assert!(!b.s.file.exists() && b.s.conti(T).totale == 0.);
        b.s.cancella().unwrap(); // senza file va bene
        b.s.accendi(true, b.t0);
        b.suona(200, 30, &r);
        b.s.accendi(false, b.t0 + Duration::from_secs(230));
        b.suona(231, 30, &r);
        assert_eq!(b.riletta().conti(T).totale, 30.);
        b.s.accendi(true, b.t0);
        b.suona(300, 70, &r);
        b.s.cancella().unwrap();
        assert!(!b.s.file.exists() && b.s.conti(T).totale == 0.);
        b.suona(371, 25, &r);
        b.fine(396.);
        let c = b.riletta().conti(T);
        assert_eq!((c.totale, c.ascolti), (25., 1));
    }

    #[test]
    fn brano_senza_nome_e_pezzi_brevi() {
        let mut b = Banco::nuovo("vuoto");
        b.suona(0, 30, &brano("", "A"));
        b.a(31., &brano("Uno", "A"), true);
        b.a(31.5, &brano("Due", "A"), true);
        b.fine(32.);
        assert!(!b.s.file.exists() && b.s.conti(T).totale == 0.);
    }

    #[test]
    fn righe_rovinate_e_giorni_a_zero() {
        let p = file("rotte");
        let buona = |t: i64| format!(r#"{{"t":{t},"s":30.5,"n":1,"nome":"Uno","artista":"A","art":""}}"#);
        std::fs::write(&p, format!("boh\n\n{}\n[1]\n{{\"t\":1}}\n{}\n{{\"t\":17", buona(T - 3 * 86400), buona(T - 40 * 86400))).unwrap();
        let mut s = Scatola::apri(p.clone(), true);
        let c = s.conti(T);
        assert_eq!((c.totale, c.ascolti, c.giorni.len()), (61., 2, 14));
        assert_eq!(c.giorni.iter().map(|g| g.1).sum::<f64>(), 30.5);
        assert_eq!(c.giorni[10].1, 30.5);
        assert_eq!(c.ore.iter().sum::<f64>(), 61.);
        let g = locale(T - 40 * 86400).0;
        assert_eq!(c.dal.unwrap(), format!("{} {}", giorno(g), g / 10000));
        let g = locale(T).0;
        assert_eq!(c.giorni[13], (giorno(g), 0.));
        // dopo la riga monca si va a capo
        let t0 = Instant::now();
        s.segui(&brano("Due", "B"), true, t0, T);
        s.chiudi(t0 + Duration::from_secs(3));
        assert_eq!(Scatola::apri(p.clone(), true).conti(T).totale, 64.);
        std::fs::remove_file(p).unwrap();
    }

    #[test]
    fn cinquantamila_righe_svelte() {
        for (nome, diversi) in [("molte", 3000), ("tutte", 50_000)] {
            let p = file(nome);
            let testo: String = (0..50_000)
                .map(|i| {
                    let (k, t) = (i % diversi, T - i * 600);
                    format!("{{\"t\":{t},\"s\":60.0,\"n\":1,\"nome\":\"Canzone numero {k}\",\"artista\":\"Artista {}\",\"art\":\"https://is1-ssl.mzstatic.com/image/thumb/Music/v4/ab/cd/ef/{k}/{{w}}x{{h}}bb.jpg\"}}\n", k % 400)
                })
                .collect();
            std::fs::write(&p, testo).unwrap();
            let t = Instant::now();
            let s = Scatola::apri(p.clone(), true);
            let apri = t.elapsed();
            let t = Instant::now();
            let c = s.conti(T);
            let conti = t.elapsed();
            eprintln!("{nome}: apri {apri:?}, conti {conti:?}");
            assert_eq!((c.ascolti, c.brani, c.top.len(), c.top_artisti.len()), (50_000, diversi as usize, 8, 6));
            if !cfg!(debug_assertions) {
                assert!(apri < Duration::from_millis(200) && conti < Duration::from_millis(10));
            }
            std::fs::remove_file(p).unwrap();
        }
    }
}
