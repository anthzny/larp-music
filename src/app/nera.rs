//! Pannello della scatola nera: solo ascolti veri, solo su questo computer.
use super::*;

pub fn unix() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

pub(super) fn durata(s: f64) -> String {
    let m = (s / 60.) as u64;
    match (m / 60, m % 60) {
        (0, 0) if s < 1.5 => "1 second".into(),
        (0, 0) => format!("{s:.0} seconds"),
        (0, 1) => "1 minute".into(),
        (0, m) => format!("{m} minutes"),
        (1, m) => format!("1 hour {m} min"),
        (h, m) => format!("{h} hours {m} min"),
    }
}

/// Quanto pesa una riga: filo sfumato, oppure capsula piena dentro una capsula vuota.
fn riga_piena(p: &egui::Painter, vetro: bool, da: Pos2, w: f32, k: f32, colori: &[Color32]) {
    if !vetro { return sfuma(p, Rect::from_min_size(da, vec2(w * k, 2.)), colori); }
    let b = |w: f32| Rect::from_min_size(da, vec2(w, 4.));
    p.rect_filled(b(w), 2, lastre::bianco(0.14));
    p.rect_filled(b((w * k).max(4.)), 2, lastre::bianco(0.88));
}

impl App {
    pub(super) fn segui_ascolto(&mut self) {
        let suona = self.playing && self.ready;
        self.scatola.segui(&self.now, suona, Instant::now(), unix());
    }

    pub(super) fn scatola_nera(&mut self, ui: &mut Ui, r: Rect) {
        self.titolo_pannello(ui, r, "Black box");
        if self.conti.as_ref().is_none_or(|(t, _)| t.elapsed() >= Duration::from_secs(1)) {
            self.conti = Some((Instant::now(), self.scatola.conti(unix())));
        }
        let c = self.conti.as_ref().unwrap().1.clone();
        let fondo = r.bottom() - 34.;
        if c.totale < 1. {
            let t = if self.prefs.scatola { "Empty. It fills up as you listen." } else { "Empty, and switched off." };
            line(ui, pos2(r.left(), 124.), Align2::LEFT_TOP, t, font("testo", 18.), dim(), r.width());
        } else {
            self.quadrante(ui, r, &c, fondo - 34.);
        }
        // accesa o spenta, e la cancellazione in due colpi
        let stato = if self.prefs.scatola { "stop recording" } else { "start recording" };
        let a = self.parola(ui, pos2(r.left(), fondo), stato, true);
        if a.1 { let si = !self.prefs.scatola; self.cambia_prefs(|p| p.scatola = si); self.conti = None; }
        let sicuro = self.cancella_at.is_some_and(|t| t.elapsed() < Duration::from_secs(4));
        let b = self.parola(ui, pos2(a.0.right() + 28., fondo), if sicuro { "press again to erase it all" } else { "erase it all" }, c.totale > 0.);
        if b.1 {
            if sicuro { self.svuota_scatola(); } else { self.cancella_at = Some(Instant::now()); }
        }
        if sicuro { ui.ctx().request_repaint_after(Duration::from_secs(1)); }
        line(ui, pos2(r.right() - 10., fondo), Align2::RIGHT_CENTER, "only on this computer", font("testo", 13.), dim().gamma_multiply(0.8), (r.right() - b.0.right() - 40.).max(1.));
    }

    pub(super) fn svuota_scatola(&mut self) {
        self.cancella_at = None;
        self.conti = None;
        match self.scatola.cancella() {
            Ok(()) => self.say("black box erased"),
            Err(e) => self.say(format!("black box not erased: {e}")),
        }
    }

    fn quadrante(&self, ui: &Ui, r: Rect, c: &Conti, fondo: f32) {
        let p = ui.painter();
        let top = 112.;
        line(ui, pos2(r.left(), top), Align2::LEFT_TOP, &durata(c.totale), font("titolo", (r.width() / 11.).clamp(34., 58.)), fg(), r.width());
        let conta = |n: usize, uno: &str, tanti: &str| format!("{n} {}", if n == 1 { uno } else { tanti });
        let ascolti = if c.ascolti > 0 { format!("{}, ", conta(c.ascolti as usize, "play", "plays")) } else { String::new() };
        let sotto = format!("{ascolti}{}, {}{}", conta(c.brani, "song", "songs"), conta(c.artisti, "artist", "artists"),
            c.dal.as_ref().map(|d| format!(", since {d}")).unwrap_or_default());
        line(ui, pos2(r.left(), top + 68.), Align2::LEFT_TOP, &sotto, font("testo", 16.), dim(), r.width());

        // orologio di 24 ore: raggi lunghi quanto si è ascoltato
        let y0 = top + 108.;
        let lato = (r.width() * 0.46).min((fondo - y0) * 0.74).max(120.);
        let o = pos2(r.left() + lato / 2., y0 + lato / 2.);
        let (dentro, fuori) = (lato * 0.17, lato * 0.41);
        let max = c.ore.iter().copied().fold(1., f64::max);
        let vetro = self.vetro();
        if vetro { // una capsula per ora, piena quanto si è ascoltato
            let capsula = |a: Vec2, fine: f32, col: Color32| {
                // un contorno solo: le parti trasparenti non si sommano
                let giro = |c: f32, da: f32| (0..=8).map(move |i| o + a * c + Vec2::angled(a.angle() + da + std::f32::consts::PI * i as f32 / 8.) * lato * 0.015);
                let bordo = giro(fine, -std::f32::consts::FRAC_PI_2).chain(giro(dentro, std::f32::consts::FRAC_PI_2)).collect();
                p.add(egui::Shape::convex_polygon(bordo, col, egui::Stroke::NONE));
            };
            for h in 0..24 {
                let (a, v) = (Vec2::angled((h as f32 + 0.5) / 24. * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2), (c.ore[h] / max) as f32);
                capsula(a, fuori, lastre::bianco(0.13));
                if v > 0. { capsula(a, dentro + (fuori - dentro) * v.max(0.04), rampa(0.35 + 0.65 * v).lerp_to_gamma(fg(), 0.55)); }
            }
        }
        for i in if vetro { 0..0 } else { 0..96 } {
            let ora = i / 4;
            let v = (c.ore[ora] / max) as f32;
            let a = (i as f32 + 0.5) / 96. * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
            let d = Vec2::angled(a);
            p.line_segment([o + d * dentro, o + d * (dentro + 3.)], egui::Stroke::new(1.5, fg().gamma_multiply(0.18)));
            if v > 0. {
                let tacche = ((v * 14.).ceil() as usize).max(1);
                for t in 0..tacche {
                    let (q0, q1) = (dentro + (fuori - dentro) * t as f32 / 14., dentro + (fuori - dentro) * (t as f32 + 0.62) / 14.);
                    p.line_segment([o + d * q0, o + d * q1], egui::Stroke::new(q1 * 0.048, rampa(t as f32 / 13.)));
                }
            }
        }
        for h in [0, 6, 12, 18] {
            let a = h as f32 / 24. * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
            p.text(o + Vec2::angled(a) * (lato * 0.465), Align2::CENTER_CENTER, h, font("mono", 12.), dim());
        }
        let punta = (0..24).max_by(|a, b| c.ore[*a].total_cmp(&c.ore[*b])).unwrap_or(0);
        p.text(o, Align2::CENTER_CENTER, format!("{punta:02}:00"), font("mono", 13.), fg());

        // ultimi quattordici giorni
        let gr = Rect::from_min_max(pos2(r.left(), y0 + lato + 26.), pos2(r.left() + lato, fondo - 20.));
        if gr.height() > 24. {
            let max = c.giorni.iter().map(|g| g.1).fold(60., f64::max);
            let w = gr.width() / c.giorni.len().max(1) as f32;
            for (i, (_, s)) in c.giorni.iter().enumerate() {
                let h = ((s / max) as f32 * gr.height()).max(1.5);
                let b = Rect::from_min_max(pos2(gr.left() + w * i as f32, gr.bottom() - h), pos2(gr.left() + w * (i as f32 + 0.7), gr.bottom()));
                let col = if vetro { lastre::bianco(if *s > 0. { 0.92 } else { 0.22 }) } else if *s > 0. { rampa((s / max) as f32) } else { fg().gamma_multiply(0.18) };
                p.rect_filled(b, if vetro { (b.width().min(b.height()) / 2.).min(7.) as u8 } else { 0 }, col);
            }
            if let (Some(a), Some(b)) = (c.giorni.first(), c.giorni.last()) {
                p.text(gr.left_bottom() + vec2(0., 4.), Align2::LEFT_TOP, &a.0, font("mono", 11.), dim());
                p.text(gr.right_bottom() + vec2(-w * 0.3, 4.), Align2::RIGHT_TOP, &b.0, font("mono", 11.), dim());
            }
        }

        // canzoni e artisti
        let x = r.left() + lato + 34.;
        let w = r.right() - 10. - x;
        let righe = c.top.len() + c.top_artisti.len() + 2;
        let gap = ((fondo - y0) / righe as f32).clamp(20., 38.);
        let mut y = y0;
        let mut barra = |nome: &str, sub: &str, s: f64, max: f64, n: Option<u32>| {
            if y + gap > fondo + 8. { return; }
            let v = if let Some(n) = n.filter(|n| *n > 0) { format!("{n}×  {}", tempo(s)) } else { tempo(s) };
            let nr = line(ui, pos2(x, y + gap * 0.42), Align2::LEFT_CENTER, nome, font("testo", 15.5), fg(), w * 0.52);
            if !sub.is_empty() { line(ui, pos2(nr.right() + 8., y + gap * 0.42), Align2::LEFT_CENTER, sub, font("testo", 13.), dim(), (w - nr.width() - 92.).max(1.)); }
            p.text(pos2(x + w, y + gap * 0.42), Align2::RIGHT_CENTER, v, font("mono", 12.), dim());
            let k = (s / max.max(1.)) as f32;
            riga_piena(p, vetro, pos2(x, y + gap - 5.), w, k, &[pieno(), rampa(k * 0.5), rampa(k)]);
            y += gap;
        };
        for v in &c.top { barra(&v.nome, &v.artista, v.secondi, c.top[0].secondi, Some(v.ascolti)); }
        if let Some(primo) = c.top_artisti.first() {
            y += gap * 0.6;
            let max = primo.1;
            let mut barra = |nome: &str, s: f64| {
                if y + gap > fondo + 8. { return; }
                line(ui, pos2(x, y + gap * 0.42), Align2::LEFT_CENTER, nome, font("testo", 15.5), fg(), w * 0.7);
                p.text(pos2(x + w, y + gap * 0.42), Align2::RIGHT_CENTER, tempo(s), font("mono", 12.), dim());
                let k = (s / max.max(1.)) as f32;
                riga_piena(p, vetro, pos2(x, y + gap - 5.), w, k, &[pieno(), rampa(k)]);
                y += gap;
            };
            for (n, s) in &c.top_artisti { barra(n, *s); }
        }
    }
}

#[cfg(test)]
mod prove {
    #[test]
    fn durate_a_parole() {
        for (s, t) in [(1.2, "1 second"), (12., "12 seconds"), (61., "1 minute"), (3599., "59 minutes"), (3700., "1 hour 1 min"), (7300., "2 hours 1 min")] { assert_eq!(super::durata(s), t); }
    }
}
