//! Nastro, pezzo da ripetere, mano sul disco e autodistruzione.
use super::*;
use crate::regia::Innesco;

pub struct Nastro {
    pub giri: f32, // velocità vera di adesso, frenate comprese
    pub frena: bool,
    pub passo: Option<f64>, // letta dall'elemento audio, per le prove
    pub tono: bool,
    pub a: Option<f64>,
    pub pezzo: Option<(f64, f64)>,
    pub segno: Option<(f64, f64)>, // mentre si trascina sulla barra
    pub disco: f32,
    pub mano: Option<Mano>,
    pub at: Option<Instant>, // ultimo cambio di velocità, per il numero grande
    pub bomba: Option<Bomba>,
    pub scoppio: Option<Instant>,
}

pub struct Mano {
    angolo: f32,
    quando: Instant,
    svelta: f32,
    mandato: (Instant, f32),
    indietro: f32,
}

#[derive(Clone, Copy)]
pub enum Bomba { Ora(Instant), Brano }

/// Radianti al secondo del disco sullo schermo quando la musica va a velocità normale.
pub const DISCO: f32 = 0.9;
const FRENATA: u64 = 2600;

impl Default for Nastro {
    fn default() -> Self {
        Self { giri: 1., frena: false, passo: None, tono: false, a: None, pezzo: None, segno: None, disco: 0., mano: None, at: None, bomba: None, scoppio: None }
    }
}

pub fn giri(v: f32) -> String { format!("{v:.2}") }

impl App {
    pub(super) fn manda_nastro(&self) {
        self.send(json!({"cmd": "freno", "ms": self.prefs.freno_ms()}));
        self.send(json!({"cmd": "nastro", "v": self.prefs.vel}));
    }

    pub(super) fn velocita(&mut self, v: f32) {
        let v = (v.clamp(0.5, 1.5) * 20.).round() / 20.;
        self.cambia_prefs(|p| p.vel = v);
        self.nastro.at = Some(Instant::now());
        self.say(format!("tape at {}", giri(v)));
    }

    /// Una volta segna l'inizio, la seconda la fine, la terza lo toglie.
    pub(super) fn loop_tasto(&mut self) {
        let t = self.adesso();
        if self.nastro.pezzo.is_some() {
            self.ripeti(None);
        } else if let Some(a) = self.nastro.a {
            self.ripeti(Some((a.min(t), a.max(t))));
        } else if self.dur > 0. {
            self.nastro.a = Some(t);
            self.say(format!("loop starts at {}, press again to end it", tempo(t)));
        }
    }

    pub(super) fn ripeti(&mut self, p: Option<(f64, f64)>) {
        self.nastro.a = None;
        // la fine del brano non si tocca: lì il lettore passerebbe al successivo
        let p = p.map(|(a, b)| (a.max(0.), b.min(self.dur - 0.6))).filter(|(a, b)| b - a >= 0.5);
        self.nastro.pezzo = p;
        match p {
            Some((a, b)) => {
                self.send(json!({"cmd": "loop", "a": a, "b": b}));
                self.say(format!("looping from {} to {}", tempo(a), tempo(b)));
            }
            None => {
                self.send(json!({"cmd": "loop"}));
                self.say("loop off");
            }
        }
    }

    /// Il vinile si prende con la mano: la musica va alla velocità del trascinamento.
    pub(super) fn mano(&mut self, ui: &Ui, c: &egui::Response, disco: Rect, scena: usize) {
        // basta appoggiarla e tenerla ferma: un tocco breve resta un clic
        let presa = c.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_down() && (i.pointer.is_decidedly_dragging() || i.pointer.press_start_time().is_some_and(|t| i.time - t > 0.16)));
        if c.is_pointer_button_down_on() { ui.ctx().request_repaint_after(self.passo()); }
        let tenuto = scena == 2 && presa && (self.playing || self.nastro.mano.is_some());
        let Some(p) = c.interact_pointer_pos().filter(|_| tenuto) else {
            if self.nastro.mano.take().is_some() { self.send(json!({"cmd": "mano"})); }
            return;
        };
        let v = p - disco.center();
        let (angolo, ora) = (v.angle(), Instant::now());
        let Some(m) = &mut self.nastro.mano else {
            self.nastro.mano = Some(Mano { angolo, quando: ora, svelta: DISCO * self.nastro.giri, mandato: (ora - Duration::from_secs(1), -1.), indietro: 0. });
            return;
        };
        let dt = (ora - m.quando).as_secs_f32().max(0.004);
        let d = (angolo - m.angolo + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        self.nastro.disco += d;
        m.svelta += (d / dt - m.svelta) * (dt * 14.).min(1.);
        (m.angolo, m.quando) = (angolo, ora);
        if d < 0. { m.indietro -= d; }
        let vel = (m.svelta / DISCO).clamp(0., 3.);
        let (quando, prima) = m.mandato;
        let mut salto = None;
        if quando.elapsed() > Duration::from_millis(45) && ((vel - prima).abs() > 0.03 || vel == 0. && prima != 0.) {
            m.mandato = (ora, vel);
            self.remote.engine.send(json!({"cmd": "mano", "v": vel}));
        }
        if m.indietro > 0.5 { salto = Some(f64::from(std::mem::take(&mut m.indietro) / DISCO)); }
        if let Some(s) = salto { self.seek(self.adesso() - s); }
        ui.ctx().request_repaint_after(self.passo());
    }

    pub(super) fn innesca(&mut self, i: Innesco) -> String {
        self.nastro.bomba = match i {
            Innesco::Mai => None,
            Innesco::Brano => Some(Bomba::Brano),
            Innesco::Tra(m) => Some(Bomba::Ora(Instant::now() + Duration::from_secs_f64(m * 60.))),
        };
        let t = match i {
            Innesco::Mai => "self-destruct cancelled".into(),
            Innesco::Brano => "self-destruct when this song ends".into(),
            Innesco::Tra(m) => format!("self-destruct in {}", tempo(m * 60.)),
        };
        self.say(t.clone());
        t
    }

    /// Un tasto solo: 15 minuti, 30, 60, fine del brano, annullata.
    pub(super) fn bomba_tasto(&mut self) {
        let m = match self.manca() {
            _ if matches!(self.nastro.bomba, Some(Bomba::Brano)) => Innesco::Mai,
            None => Innesco::Tra(15.),
            Some(s) if s <= 10. => Innesco::Mai, // all'ultimo momento il tasto salva
            Some(s) if s <= 900. => Innesco::Tra(30.),
            Some(s) if s <= 1800. => Innesco::Tra(60.),
            Some(_) => Innesco::Brano,
        };
        self.innesca(m);
    }

    /// Secondi veri che mancano all'autodistruzione.
    pub(super) fn manca(&self) -> Option<f64> {
        match self.nastro.bomba? {
            Bomba::Ora(t) => Some(t.saturating_duration_since(Instant::now()).as_secs_f64()),
            Bomba::Brano if self.playing && self.dur > 0. => Some(((self.dur - self.adesso()) / f64::from(self.prefs.vel) - 1.6).max(0.)),
            Bomba::Brano => Some(3600.),
        }
    }

    /// Gira anche a finestra nascosta.
    pub(super) fn miccia(&mut self, ctx: &egui::Context) {
        if let Some(t) = self.nastro.scoppio {
            let resta = Duration::from_millis(FRENATA + 150).saturating_sub(t.elapsed());
            if resta.is_zero() { ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
            ctx.request_repaint_after(resta.max(Duration::from_millis(30)));
            return;
        }
        let Some(s) = self.manca() else { return };
        if s <= 0. {
            self.nastro.bomba = None;
            self.nastro.scoppio = Some(Instant::now());
            self.say("self-destruct");
            if self.playing {
                self.playing = false;
                self.nastro.frena = true;
                self.send(json!({"cmd": "pausa", "ms": FRENATA}));
            } else {
                self.nastro.scoppio = Some(Instant::now() - Duration::from_millis(FRENATA));
            }
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(Duration::from_secs_f64((s % 1.).max(0.02))); // il conto scatta al secondo
        }
    }

    /// Gli ultimi dieci secondi si contano in grande.
    pub(super) fn conto(&self, ui: &mut Ui, s: Rect) {
        let Some(m) = self.manca().filter(|m| *m < 10. && *m > 0.) else { return };
        let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("autodistruzione"));
        let u = ui.new_child(egui::UiBuilder::new().max_rect(s).layer_id(layer));
        let (n, k) = (m.ceil(), if self.still { 0. } else { 1. - (m.ceil() - m) as f32 });
        let c = pos2(s.center().x, s.height() * 0.42);
        let vicino = 10. - m as f32;
        self.fondale(u.painter(), s, 0., Pasta::Velo, (0, 0.35 + 0.045 * vicino), if self.vetro() { 0.5 + 0.05 * vicino } else { 1. });
        if self.vetro() { // il numero sta in una goccia che si stringe a ogni secondo
            self.copia(u.painter());
            self.lastra(u.painter(), Rect::from_center_size(c, Vec2::splat(300. + 44. * k)), 200., Pasta::Pannello, 1., 0.35 + 0.65 * k); // opaco: dietro ci sono scritte
        }
        u.painter().text(c, Align2::CENTER_CENTER, format!("{n:.0}"), font("titolo", if self.vetro() { 170. + 24. * k * k } else { 250. + 50. * k * k }), if self.vetro() { fg() } else { rampa(1.).lerp_to_gamma(medio(), 1. - m as f32 / 10.) });
        u.painter().text(c + vec2(0., 190.), Align2::CENTER_CENTER, "z to cancel", font("testo", 20.), dim());
        if !self.still { u.ctx().request_repaint_after(self.passo()); }
    }

    /// Riga sotto la barra: solo quello che è fuori dal normale.
    pub(super) fn stato_nastro(&self) -> String {
        let mut v = vec![];
        if (self.prefs.vel - 1.).abs() > 0.001 { v.push(format!("tape {}", giri(self.prefs.vel))); }
        if let Some((a, b)) = self.nastro.pezzo { v.push(format!("loop {} {}", tempo(a), tempo(b))); }
        else if let Some(a) = self.nastro.a { v.push(format!("loop {} …", tempo(a))); }
        match self.nastro.bomba {
            Some(Bomba::Brano) => v.push("off when this song ends".into()),
            Some(Bomba::Ora(_)) => v.push(format!("off in {}", tempo(self.manca().unwrap_or(0.).ceil()))),
            None => {}
        }
        v.join("   ")
    }
}
