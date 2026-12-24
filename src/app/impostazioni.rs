//! Impostazioni: anteprima dal vivo, salvate a ogni tocco, con ritorno a com'era.
use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Prefs {
    pub tema: usize,
    pub pioggia: f32,
    pub faville: f32,
    pub testi: f32,
    pub fps60: bool,
    pub vel: f32,
    pub freno: usize,
    pub riposo: usize,
    pub scatola: bool,
}

const FRENI: [u32; 4] = [0, 500, 900, 1800];
const RIPOSI: [u64; 5] = [0, 30, 60, 120, 300];

impl Default for Prefs {
    fn default() -> Self {
        Self { tema: 0, pioggia: 1., faville: 1., testi: 1., fps60: false, vel: 1., freno: 2, riposo: 2, scatola: true }
    }
}

impl Prefs {
    pub fn leggi(v: &Value) -> Self {
        let d = Self::default();
        let n = |k: &str, def: f32, min: f32, max: f32| v[k].as_f64().map_or(def, |x| (x as f32).clamp(min, max));
        let i = |k: &str, def: usize, len: usize| v[k].as_u64().map(|x| x as usize).filter(|x| *x < len).unwrap_or(def);
        Self {
            tema: i("tema", d.tema, tema::NOMI.len()), pioggia: n("pioggia", 1., 0., 1.5), faville: n("faville", 1., 0., 1.5),
            testi: n("testi", 1., 0.7, 1.6), fps60: v["fps60"] == true, vel: n("vel", 1., 0.5, 1.5),
            freno: i("freno", d.freno, FRENI.len()), riposo: i("riposo", d.riposo, RIPOSI.len()), scatola: v["scatola"] != false,
        }
    }
    pub fn scrivi(&self) -> Value {
        json!({"tema": self.tema, "pioggia": self.pioggia, "faville": self.faville, "testi": self.testi, "fps60": self.fps60,
            "vel": self.vel, "freno": self.freno, "riposo": self.riposo, "scatola": self.scatola})
    }
    pub fn freno_ms(&self) -> u32 { FRENI[self.freno] }
    pub fn riposo_s(&self) -> u64 { RIPOSI[self.riposo] }
}

/// Tutto quello che il pannello può cambiare.
#[derive(Clone, Copy, PartialEq)]
pub struct Scelte {
    prefs: Prefs,
    scena: usize,
    vera: bool,
    registro: bool,
    quiete: bool,
}

#[derive(Default)]
pub struct Pannello {
    pub riga: usize,
    pub prima: Option<Scelte>,
}

const VOCI: [&str; 13] = [
    "tema", "scena", "copertina vera", "pioggia di segni", "scintille", "grandezza testi", "fotogrammi",
    "velocità nastro", "freno", "riposo dopo", "scatola nera", "registro", "animazioni ridotte",
];
pub const RIGA_TESTI: usize = 5;
const NO_SI: &[&str] = &["no", "sì"];

enum Controllo {
    Scelte(&'static [&'static str], usize),
    Cursore(f32, String), // da 0 a 1
}

impl App {
    pub(super) fn scelte(&self) -> Scelte {
        Scelte { prefs: self.prefs, scena: self.regia.modo, vera: self.real, registro: self.show_log, quiete: self.still }
    }

    pub(super) fn rimetti(&mut self, s: Scelte) {
        self.real = s.vera;
        self.show_log = s.registro;
        self.still = s.quiete;
        self.regia.modo = s.scena;
        self.store.set("vera", s.vera.into());
        self.store.set("registro", s.registro.into());
        self.store.set("quiete", s.quiete.into());
        self.store.set("scena", s.scena.into());
        self.cambia_prefs(|p| *p = s.prefs);
    }

    /// Unico punto in cui le preferenze cambiano: si salvano e arrivano subito a chi le usa.
    pub(super) fn cambia_prefs(&mut self, f: impl FnOnce(&mut Prefs)) {
        let prima = self.prefs;
        f(&mut self.prefs);
        if self.prefs == prima { return; }
        self.store.set("prefs", self.prefs.scrivi());
        self.regia.riposo_dopo = self.prefs.riposo_s();
        if self.prefs.scatola != prima.scatola { self.scatola.accendi(self.prefs.scatola, Instant::now()); }
        if self.prefs.vel != prima.vel || self.prefs.freno != prima.freno { self.manda_nastro(); }
    }

    pub(super) fn apri(&mut self, d: Dove) {
        self.dove = if self.dove == d { Dove::Elenco } else { d };
        self.cancella_at = None;
        match self.dove {
            Dove::Impostazioni => {
                self.wide = false;
                self.imp.prima = Some(self.scelte());
            }
            Dove::Scatola => { self.wide = false; self.conti = None; }
            Dove::Galassia => self.entra_nel_cielo(),
            Dove::Elenco => {}
        }
    }

    fn controllo(&self, i: usize) -> Controllo {
        let p = &self.prefs;
        let si = |v: bool| Controllo::Scelte(NO_SI, v.into());
        let cento = |v: f32| format!("{:.0}%", v * 100.);
        match i {
            0 => Controllo::Scelte(&tema::NOMI, p.tema),
            1 => Controllo::Scelte(&MODI, self.regia.modo),
            2 => si(self.real),
            3 => Controllo::Cursore(p.pioggia / 1.5, cento(p.pioggia)),
            4 => Controllo::Cursore(p.faville / 1.5, cento(p.faville)),
            5 => Controllo::Cursore((p.testi - 0.7) / 0.9, cento(p.testi)),
            6 => Controllo::Scelte(&["30", "60"], p.fps60.into()),
            7 => Controllo::Cursore(p.vel - 0.5, nastro::virgola(p.vel)),
            8 => Controllo::Scelte(&["spento", "corto", "giradischi", "lungo"], p.freno),
            9 => Controllo::Scelte(&["mai", "30 s", "1 min", "2 min", "5 min"], p.riposo),
            10 => si(p.scatola),
            11 => si(self.show_log),
            _ => si(self.still),
        }
    }

    fn scegli(&mut self, i: usize, n: usize) {
        match i {
            0 => self.cambia_prefs(|p| p.tema = n),
            1 => self.scena(n),
            2 => { self.real = n == 1; self.store.set("vera", self.real.into()); }
            6 => self.cambia_prefs(|p| p.fps60 = n == 1),
            8 => self.cambia_prefs(|p| p.freno = n),
            9 => self.cambia_prefs(|p| p.riposo = n),
            10 => self.cambia_prefs(|p| p.scatola = n == 1),
            11 => { self.show_log = n == 1; self.store.set("registro", self.show_log.into()); }
            12 => self.quiete(n == 1),
            _ => {}
        }
    }

    fn scorri(&mut self, i: usize, v: f32) {
        let v = v.clamp(0., 1.);
        let passi = |x: f32, da: f32| (da + x * 20.).round() / 20.; // scatti di 0,05
        self.cambia_prefs(|p| match i {
            3 => p.pioggia = passi(v * 1.5, 0.),
            4 => p.faville = passi(v * 1.5, 0.),
            5 => p.testi = passi(0.7 + v * 0.9, 0.),
            _ => p.vel = passi(0.5 + v, 0.),
        });
    }

    /// Frecce nel pannello: su e giù scelgono la voce, destra e sinistra la cambiano.
    pub(super) fn frecce(&mut self, k: &str) {
        let n = VOCI.len();
        match k {
            "su" | "k" => self.imp.riga = (self.imp.riga + n - 1) % n,
            "giu" | "j" => self.imp.riga = (self.imp.riga + 1) % n,
            _ => {
                let d = if k == "sinistra" { -1. } else { 1. };
                let i = self.imp.riga;
                match self.controllo(i) {
                    Controllo::Scelte(l, v) => self.scegli(i, (v as isize + d as isize).rem_euclid(l.len() as isize) as usize),
                    Controllo::Cursore(v, _) => self.scorri(i, v + d * if i == 7 { 0.05 } else { 0.0556 }),
                }
            }
        }
    }

    pub(super) fn impostazioni(&mut self, ui: &mut Ui, r: Rect) {
        self.titolo_pannello(ui, r, "Impostazioni");
        let testa = r.top() + 116.;
        let gap = ((r.bottom() - 62. - testa) / (VOCI.len() as f32 + 0.7)).clamp(26., 45.);
        let lab = (r.width() * 0.29).clamp(128., 200.);
        let mut y = testa;
        for (i, voce) in VOCI.iter().enumerate() {
            let h = if i == 0 { gap * 1.7 } else { gap };
            let rr = Rect::from_min_size(pos2(r.left() - 14., y), vec2(r.width() + 14., h));
            let sopra = ui.interact(rr, ui.scope_id().with(("voce", i)), Sense::click());
            if sopra.clicked() { self.imp.riga = i; }
            if self.imp.riga == i {
                sfuma(ui.painter(), rr, &[medio().gamma_multiply(0.20), pieno().gamma_multiply(0.20), pieno().gamma_multiply(0.05)]);
                ui.painter().rect_filled(Rect::from_min_size(rr.min, vec2(3., h)), 0, caldo());
            }
            let cy = rr.center().y;
            line(ui, pos2(r.left(), cy), Align2::LEFT_CENTER, voce, font("testo", 15.5), if self.imp.riga == i { fg() } else { dim() }, lab - 10.);
            let c = Rect::from_min_max(pos2(r.left() + lab, rr.top()), pos2(r.right() - 10., rr.bottom()));
            match self.controllo(i) {
                Controllo::Scelte(l, v) => {
                    let n = if i == 0 { self.temi(ui, c, v) } else { self.segmenti(ui, c, i, l, v) };
                    if let Some(n) = n { self.imp.riga = i; self.scegli(i, n); }
                }
                Controllo::Cursore(v, t) => {
                    let b = Rect::from_min_max(pos2(c.left(), cy - 2.), pos2(c.right() - 60., cy + 2.));
                    let d = ui.interact(b.expand2(vec2(6., 11.)), ui.scope_id().with(("cursore", i)), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::PointingHand);
                    if let Some(p) = d.interact_pointer_pos() {
                        self.imp.riga = i;
                        self.scorri(i, (p.x - b.left()) / b.width());
                    }
                    let p = ui.painter();
                    p.rect_filled(b, 0, fg().gamma_multiply(0.14));
                    let x = b.left() + b.width() * v;
                    let zero = if i == 7 { b.left() + b.width() * 0.5 } else { b.left() }; // il nastro parte dal centro
                    sfuma(p, Rect::from_x_y_ranges(zero.min(x)..=zero.max(x), b.y_range()), &[pieno(), rampa(0.3 + 0.7 * v)]);
                    if i == 7 { p.rect_filled(Rect::from_center_size(pos2(zero, cy), vec2(1.5, 12.)), 0, dim()); }
                    p.rect_filled(Rect::from_center_size(pos2(x, cy), vec2(5., 16.)), 0, fg());
                    p.text(pos2(c.right(), cy), Align2::RIGHT_CENTER, t, font("mono", 13.), fg());
                }
            }
            y += h;
        }
        let diverso = self.imp.prima.is_some_and(|p| p != self.scelte());
        let y = r.bottom() - 34.;
        let a = self.parola(ui, pos2(r.left(), y), "rimetti com’era", diverso);
        if a.1 && let Some(p) = self.imp.prima { self.rimetti(p); }
        let b = self.parola(ui, pos2(a.0.right() + 28., y), "valori di partenza", true);
        if b.1 { self.rimetti(Scelte { prefs: Prefs::default(), scena: 0, vera: false, registro: true, quiete: false }); }
    }

    /// Titolo grande e modo per uscire, uguale in tutti i pannelli.
    pub(super) fn titolo_pannello(&mut self, ui: &mut Ui, r: Rect, t: &str) {
        line(ui, pos2(r.left(), 52.), Align2::LEFT_TOP, t, font("titolo", 38.), fg(), r.width() - 120.);
        let g = ui.painter().layout_no_wrap("esc chiudi".into(), font("testo", 14.), Color32::PLACEHOLDER);
        let b = Rect::from_min_size(pos2(r.right() - g.size().x - 10., 68.), g.size());
        let (hit, c) = self.button(ui, b.expand(8.), "chiudi pannello", "");
        ui.painter().galley(b.min, g, c);
        if hit { self.dove = Dove::Elenco; }
    }

    /// Pulsante di solo testo; restituisce lo spazio occupato e se è stato premuto.
    pub(super) fn parola(&self, ui: &Ui, at: Pos2, t: &str, attiva: bool) -> (Rect, bool) {
        let g = ui.painter().layout_no_wrap(t.to_owned(), font("testo", 15.), Color32::PLACEHOLDER);
        let b = Align2::LEFT_CENTER.anchor_size(at, g.size());
        let (hit, c) = self.button(ui, b.expand(7.), t, "");
        ui.painter().galley(b.min, g, if !attiva { dim().gamma_multiply(0.45) } else if c == acc() { fg() } else { acc() });
        (b, hit && attiva)
    }

    fn segmenti(&self, ui: &Ui, c: Rect, id: usize, l: &[&str], on: usize) -> Option<usize> {
        let largo = |size: f32| l.iter().map(|t| ui.painter().layout_no_wrap((*t).into(), font("testo", size), fg()).size().x).sum::<f32>();
        let n = l.len() as f32 - 1.;
        let (mut size, mut aria) = (15.5, 20.);
        if largo(size) + aria * n > c.width() {
            aria = 9.;
            size = (size * (c.width() - aria * n) / largo(size)).clamp(10., size);
        }
        let (mut x, mut hit) = (c.left(), None);
        for (i, t) in l.iter().enumerate() {
            let g = ui.painter().layout_no_wrap((*t).into(), font("testo", size), Color32::PLACEHOLDER);
            let b = Rect::from_min_size(pos2(x, c.center().y - g.size().y / 2.), g.size());
            let (h, col) = self.button(ui, b.expand2(vec2(aria / 2., 6.)), &format!("{id} {t}"), "");
            ui.painter().galley(b.min, g, if i == on { fg() } else { col });
            if i == on { ui.painter().rect_filled(Rect::from_min_max(pos2(b.left(), b.bottom() + 2.), pos2(b.right(), b.bottom() + 4.)), 0, acc()); }
            if h { hit = Some(i); }
            x = b.right() + aria;
        }
        hit
    }

    /// Ogni tema si mostra con la sua rampa.
    fn temi(&self, ui: &Ui, c: Rect, on: usize) -> Option<usize> {
        let n = tema::NOMI.len() as f32;
        let w = (c.width() - 8. * (n - 1.)) / n;
        let mut hit = None;
        for (i, nome) in tema::NOMI.iter().enumerate() {
            let r = Rect::from_min_size(pos2(c.left() + (w + 8.) * i as f32, c.top() + 9.), vec2(w, c.height() - 34.));
            let t = Tema::numero(i, self.tema_album.as_ref());
            let (h, col) = self.button(ui, Rect::from_min_max(r.min, pos2(r.right(), c.bottom())), nome, "");
            sfuma(ui.painter(), r, &t.tinte.map(tema::col));
            if i == on { ui.painter().rect_filled(Rect::from_min_max(pos2(r.left(), r.bottom() + 3.), pos2(r.right(), r.bottom() + 5.)), 0, fg()); }
            line(ui, pos2(r.left(), r.bottom() + 7.), Align2::LEFT_TOP, nome, font("testo", 13.), if i == on { fg() } else { col }, w + 6.);
            if h { hit = Some(i); }
        }
        hit
    }
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn preferenze_dal_disco() {
        let p = Prefs { tema: 3, vel: 0.8, testi: 1.25, freno: 0, scatola: false, ..Prefs::default() };
        assert_eq!(Prefs::leggi(&p.scrivi()), p);
        assert_eq!(Prefs::leggi(&Value::Null), Prefs::default());
        let q = Prefs::leggi(&json!({"tema": 99, "vel": 40, "freno": -1, "riposo": "x"}));
        assert!(q.tema == 0 && q.vel == 1.5 && q.freno == 2 && q.riposo == 2);
    }
}
