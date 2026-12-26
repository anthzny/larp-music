//! La galassia: la musica come stelle, da girare, avvicinare e suonare.
use super::*;
use crate::galassia::{Galassia, Vista};
use crate::gfx::Cielo;

pub struct Spazio {
    pub g: Galassia,
    da_mandare: bool, // i punti vanno rimessi sulla scheda video
    pub vista: Vista,
    meta: [f32; 3],
    lontano: f32, // distanza voluta, la vista ci arriva morbida
    spinta: Vec2,
    pub nata: Instant,
    pub rotta: Vec<usize>,
    rotta_at: Instant,
    pub sopra: Option<usize>,
    chiesta: bool,
    pub in_arrivo: Option<usize>,
    fonte: usize,
}

const PARTENZA: Vista = Vista { giro: 0.5, alzata: 0.72, distanza: 1.95, centro: [0.; 3] };
const PASSI: usize = 40; // canzoni in coda dopo un clic
const PAGINA: usize = 100;

impl Default for Spazio {
    fn default() -> Self {
        let now = Instant::now();
        Self { g: Galassia::default(), da_mandare: false, vista: PARTENZA, meta: [0.; 3], lontano: PARTENZA.distanza, spinta: Vec2::ZERO, nata: now, rotta: vec![], rotta_at: now,
            sopra: None, chiesta: false, in_arrivo: None, fonte: 0 }
    }
}

impl Spazio {
    /// Mette la camera in un punto preciso (prove).
    pub fn punta(&mut self, giro: f32, alzata: f32, distanza: f32) {
        self.vista = Vista { giro, alzata, distanza, centro: self.vista.centro };
        self.lontano = distanza;
    }
}

/// Numeri sparsi ma sempre uguali, per la polvere.
fn sparso(i: u32, k: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9e37_79b9) ^ k.wrapping_mul(0x85eb_ca6b);
    x = (x ^ (x >> 15)).wrapping_mul(0x2c1b_3c6d);
    x = (x ^ (x >> 12)).wrapping_mul(0x297a_2d39);
    ((x ^ (x >> 15)) >> 8) as f32 / (1 << 24) as f32
}

/// Canzoni, più polvere e nebbia lungo gli stessi bracci: quelle non sono canzoni e non si toccano.
fn punti(g: &Galassia) -> Vec<[f32; 7]> {
    let tinta = |p: [f32; 3], s: f32| (0.98 - 0.72 * p[0].hypot(p[2]).min(1.) + 0.16 * (s - 0.5)).clamp(0.12, 1.);
    let mut v = Vec::with_capacity(g.stelle.len() + 9000);
    for i in 0..9000_u32 {
        let r = |k| sparso(i, k);
        let largo = (r(3) + r(4) + r(5) - 1.5) * 0.9;
        let nebbia = i % 61 == 7;
        let (u, a) = if i % 5 == 0 {
            (r(1) * r(2) * 0.40, r(6) * std::f32::consts::TAU) // il nucleo
        } else {
            let u = r(1).sqrt() * 1.12;
            (u, (i % 2) as f32 * std::f32::consts::PI + u * 1.3 * std::f32::consts::PI + largo)
        };
        let p = [u * a.cos(), (r(7) + r(8) - 1.) * 0.13 * (1.15 - u).max(0.12), u * a.sin()];
        v.push([p[0], p[1], p[2], tinta(p, r(9)), if nebbia { 0.22 + 0.26 * r(2) } else { 0.35 + 0.65 * r(2) }, if nebbia { 2. } else { 0. }, r(9)]);
    }
    for (i, s) in g.stelle.iter().enumerate() {
        v.push([s.p[0], s.p[1], s.p[2], tinta(s.p, sparso(s.artista as u32, 1)), s.luce, 1., sparso(i as u32, 2)]);
    }
    v
}

impl App {
    pub(super) fn entra_nel_cielo(&mut self) {
        self.wide = false;
        self.cielo.nata = Instant::now();
        self.cielo.sopra = None;
        self.prepara_cielo();
    }

    pub(super) fn semina_da_disco(&mut self) {
        let mut righe = self.cielo_store.rows("brani");
        if self.auth {
            for k in ["c:brani", "c:recenti"] { righe.extend(self.store.rows(k)); }
        } else {
            righe.extend(self.store.viste());
        }
        if righe.len() != self.cielo.fonte { self.semina(righe); }
    }

    /// La vista va dove stanno le canzoni di un artista (nome in minuscolo).
    pub(super) fn vola_su(&mut self, nome: &str) {
        let z = &mut self.cielo;
        if let Some(a) = z.g.artisti.iter().find(|a| a.nome.to_lowercase() == nome) { (z.meta, z.lontano) = (a.centro, 0.7); }
    }

    /// Con l'account la libreria intera, altrimenti le canzoni già passate di qui.
    pub(super) fn prepara_cielo(&mut self) {
        self.semina_da_disco();
        if self.auth && self.ready && !self.cielo.chiesta {
            self.cielo.chiesta = true;
            self.pagina_cielo(0, vec![]);
        }
    }

    pub(super) fn semina(&mut self, righe: Vec<Row>) {
        let vecchia: Vec<Row> = self.cielo.rotta.iter().map(|i| self.cielo.g.stelle[*i].riga.clone()).collect();
        self.cielo.fonte = righe.len();
        self.cielo.g = Galassia::nuova(righe);
        self.cielo.da_mandare = true;
        self.cielo.sopra = None;
        // la rotta di prima, oppure quella dell'ultima volta
        let vecchia = if vecchia.is_empty() && self.store.get("coda_rotta") == true { self.store.rows("coda") } else { vecchia };
        self.cielo.rotta = vecchia.iter().filter_map(|r| self.cielo.g.trova(&r.play, &r.name, &r.sub)).collect();
    }

    fn pagina_cielo(&mut self, off: usize, acc: Vec<Row>) {
        self.cielo.in_arrivo = Some(acc.len());
        let v = json!({"cmd": "api", "path": "/v1/me/library/songs", "params": {"limit": PAGINA, "offset": off}});
        self.ask(Want::Cielo { off, acc }, v);
    }

    pub(super) fn arriva_cielo(&mut self, off: usize, mut acc: Vec<Row>, m: &Value) {
        if let Some(e) = m["error"].as_str() {
            self.cielo.chiesta = false;
            self.cielo.in_arrivo = None;
            return self.say(format!("library half read, trying again next time: {e}"));
        }
        acc.extend(rows(&m["data"]["data"]));
        if m["data"]["next"].is_string() && off + PAGINA < 10_000 {
            if off == 0 && self.cielo.g.stelle.len() < PAGINA { self.semina(acc.clone()); }
            return self.pagina_cielo(off + PAGINA, acc);
        }
        self.cielo.in_arrivo = None;
        self.cielo_store.set_tutte("brani", &acc);
        self.cielo_store.flush();
        self.prepara_cielo();
        self.say(format!("galaxy: {} songs, {} artists", self.cielo.g.stelle.len(), self.cielo.g.artisti.len()));
    }

    /// Suona la stella e mette in coda quelle vicine: la rotta.
    pub(super) fn suona_stella(&mut self, i: usize) {
        if i >= self.cielo.g.stelle.len() { return; }
        let rotta = self.cielo.g.rotta(i, PASSI);
        let q: Vec<Row> = rotta.iter().map(|i| self.cielo.g.stelle[*i].riga.clone()).collect();
        self.play_from(q, 0, 0.);
        self.store.set("coda_rotta", true.into());
        self.cielo.rotta = rotta.into_iter().filter(|i| !self.spariti.contains(&self.cielo.g.stelle[*i].riga.play)).collect();
        self.cielo.rotta_at = Instant::now();
        self.cielo.meta = self.cielo.g.stelle[i].p;
    }

    /// Sotto questa riga cominciano titolo e comandi.
    pub(super) fn fondo_cielo(s: Rect) -> f32 { s.bottom() - 226. }

    /// Le prime stelle sullo schermo, per le prove col mouse.
    pub(super) fn mappa(&self) -> Vec<(f32, f32, &str)> {
        let Some(s) = self.remote.ctx.get().map(|c| c.content_rect()).filter(|_| self.dove == Dove::Galassia) else { return vec![] };
        let (c, lato) = self.quadro_cielo(s);
        self.cielo.g.stelle.iter().take(40).filter_map(|t| self.cielo.vista.proietta(t.p, c, lato).map(|(p, _)| (p[0], p[1], t.riga.name.as_str()))).collect()
    }

    /// Centro e lato della galassia in punti dello schermo. Con i testi si sposta a sinistra e fa posto.
    pub(super) fn quadro_cielo(&self, s: Rect) -> ([f32; 2], f32) {
        let alto = Self::fondo_cielo(s) - 40.; // tra la barra e il titolo
        let k = liquido::liscio(self.liquido.posto);
        ([s.width() * egui::lerp(0.5..=0.33, k), 40. + alto * 0.52], (alto * 1.55).min(s.width() * egui::lerp(0.8..=0.72, k)))
    }

    pub(super) fn cielo_gl(&mut self, gl: Option<&glow::Context>, s: Rect, ppp: f32, vista: Vista, nasce: f32) -> Option<Cielo> {
        if std::mem::take(&mut self.cielo.da_mandare) && let Some(gl) = gl {
            self.gfx.stelle(gl, &punti(&self.cielo.g));
        }
        let (c, lato) = self.quadro_cielo(s);
        Some(Cielo { centro: vista.centro, vista: [vista.giro, vista.alzata, vista.distanza], schermo: [c[0] * ppp, c[1] * ppp, lato * ppp], nasce, basso: (Self::fondo_cielo(s) + 214. * self.vetroso) * ppp })
    }

    /// Quanto si è aperta: 1 quando il disco è al suo posto.
    pub(super) fn nascita(&self) -> f32 {
        if self.still { 1. } else { (self.cielo.nata.elapsed().as_secs_f32() / 1.5).min(1.) }
    }

    /// Trascinamento, rotella, inerzia. Restituisce true se si muove ancora.
    pub(super) fn guida(&mut self, ui: &Ui, area: Rect, s: Rect, dt: f32) -> bool {
        let c = ui.interact(area, ui.scope_id().with("cielo"), Sense::click_and_drag());
        let (centro, lato) = self.quadro_cielo(s);
        let z = &mut self.cielo;
        let mano = ui.input(|i| i.pointer.hover_pos()).filter(|p| area.contains(*p) && c.contains_pointer());
        let presa = c.dragged_by(egui::PointerButton::Primary);
        if presa {
            let d = c.drag_delta() * 0.0052;
            z.spinta = if dt > 0. { d / dt.max(0.008) } else { Vec2::ZERO };
            z.vista.giro += d.x;
            z.vista.alzata += d.y;
        } else {
            z.vista.giro += z.spinta.x * dt;
            z.vista.alzata += z.spinta.y * dt;
            z.spinta *= (-dt * 3.2).exp();
            if z.spinta.length() < 0.01 || self.still { z.spinta = Vec2::ZERO; }
        }
        z.vista.alzata = z.vista.alzata.clamp(-1.5, 1.5);
        z.sopra = if presa || self.liquido.sopra.is_some() { None } else { mano.and_then(|p| z.vista.sotto(&z.g, p.into(), centro, lato, 16.)) };
        let giro = ui.input(|i| if mano.is_some() { i.smooth_scroll_delta().y } else { 0. });
        if giro != 0. {
            z.lontano = (z.lontano * (-giro / 420.).exp()).clamp(0.32, 3.6);
            // avvicinandosi si va verso quello che c'è sotto il puntatore, allontanandosi si torna al centro
            if giro > 0. && let Some(i) = mano.and_then(|p| z.vista.sotto(&z.g, p.into(), centro, lato, 90.)) { z.meta = z.g.stelle[i].p; }
            if giro < 0. && z.lontano > 1.3 { z.meta = z.meta.map(|v| v * (-dt * 9.).exp()); }
        }
        let k = if self.still { 1. } else { 1. - (-dt * 6.).exp() };
        let mut scarto = (z.lontano - z.vista.distanza).abs();
        z.vista.distanza += (z.lontano - z.vista.distanza) * k;
        // il centro segue la meta solo da vicino: da lontano la galassia resta intera
        let quanto = ((2.0 - z.vista.distanza) / 1.0).clamp(0., 1.);
        for i in 0..3 {
            let d = z.meta[i] * quanto - z.vista.centro[i];
            scarto += d.abs();
            z.vista.centro[i] += d * k;
        }
        let nuova = c.clicked().then_some(z.sopra).flatten();
        if z.sopra.is_some() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
        let fermo = z.spinta == Vec2::ZERO && scarto < 0.002 && !presa;
        if let Some(i) = nuova { self.suona_stella(i); }
        !fermo || self.nascita() < 1. || (!self.still && self.cielo.rotta_at.elapsed().as_secs_f32() < 2.)
    }

    /// Rotta, nomi e puntatore sopra le stelle. `v` è la vista usata dallo shader in questo fotogramma.
    pub(super) fn carta(&self, ui: &Ui, s: Rect, v: &Vista, nudo: bool) {
        let a = ((self.nascita() - 0.72) / 0.28).clamp(0., 1.);
        if a <= 0. { return; }
        let (c, lato) = self.quadro_cielo(s);
        let z = &self.cielo;
        let dove = |i: usize| v.proietta(z.g.stelle[i].p, c, lato).map(|(p, w)| (Pos2::from(p), w));
        let p = ui.painter().with_clip_rect(Rect::from_min_max(s.min, pos2(s.right(), Self::fondo_cielo(s))));
        let qui = z.g.trova(&self.now.play, &self.now.name, &self.now.sub);
        let passo = qui.and_then(|q| z.rotta.iter().position(|i| *i == q));
        // la costellazione: accesa davanti, tenue dove si è già passati
        let tratti = if self.still { 99. } else { z.rotta_at.elapsed().as_secs_f32() * 26. };
        let k = if self.dur > 0. { (self.adesso() / self.dur).clamp(0., 1.) as f32 } else { 0. };
        for (n, w) in z.rotta.windows(2).enumerate() {
            let cresce = (tratti - n as f32).clamp(0., 1.);
            let (Some((x, _)), Some((y, _))) = (dove(w[0]), dove(w[1])) else { continue };
            if cresce <= 0. { break; }
            let avanti = n as f32 - passo.unwrap_or(0) as f32;
            let forza = if avanti < 0. { 0.10 } else { (0.85 - avanti * 0.035).max(0.12) } * a;
            let col = rampa(1. - (avanti.max(0.) / 14.).min(1.));
            p.line_segment([x, x + (y - x) * cresce], egui::Stroke::new(4., col.gamma_multiply(forza * 0.16)));
            p.line_segment([x, x + (y - x) * cresce], egui::Stroke::new(1.3, col.gamma_multiply(forza)));
            if avanti == 0. && passo.is_some() && cresce >= 1. {
                // la cometa arriva alla prossima stella quando finisce la canzone
                let t = x + (y - x) * k;
                p.line_segment([x, t], egui::Stroke::new(2.4, tema::col(tema::adesso().tinte[4]).gamma_multiply(0.9 * a)));
                alone(&p, Rect::from_center_size(t, vec2(4., 4.)), 2, 16, caldo().gamma_multiply(0.9 * a));
                p.circle_filled(t, 3., fg().gamma_multiply(a));
            }
        }
        if let Some((q, _)) = qui.and_then(dove) {
            let r = 13. + if self.playing && !self.still { 2.5 * (self.time * 1.6).sin() } else { 0. };
            p.circle_stroke(q, r, egui::Stroke::new(1.6, fg().gamma_multiply(0.9 * a)));
            p.circle_stroke(q, r + 6., egui::Stroke::new(1., caldo().gamma_multiply(0.45 * a)));
        }
        // nomi degli artisti: prima i più grandi e vicini, senza sovrapporsi
        let mut nomi: Vec<(f32, Pos2, &str)> = z.g.artisti.iter().filter_map(|t| {
            let (q, w) = v.proietta(t.centro, c, lato)?;
            let su = q[1] - t.raggio / w * lato - 10.;
            Some(((t.n as f32).sqrt() / w, pos2(q[0], su), t.nome.as_str()))
        }).filter(|(_, q, _)| s.shrink(50.).contains(*q) && q.y < Self::fondo_cielo(s) - 24.).collect();
        nomi.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut presi: Vec<Rect> = vec![Rect::from_min_max(pos2(0., 0.), pos2(330., 96.))]; // lì c'è il conto delle canzoni
        if self.liquido.presenza > 0. { presi.push(Rect::from_min_max(pos2(s.width() * 0.55, 0.), s.max)); }
        let gia = presi.len();
        let vicino = ((2.6 - v.distanza) / 1.4).clamp(0., 1.);
        for (peso, q, nome) in nomi.into_iter().take(60) {
            if presi.len() - gia > 8 + (16. * vicino) as usize { break; }
            let f = font("testo", (12.5 + peso * 0.9).min(18.));
            let g = p.layout_no_wrap(nome.to_owned(), f, Color32::PLACEHOLDER);
            let r = Align2::CENTER_BOTTOM.anchor_size(q, g.size());
            if r.top() < 44. || presi.iter().any(|b| b.expand2(vec2(12., 5.)).intersects(r)) { continue; }
            presi.push(r);
            p.galley(r.min + vec2(0., 1.), g.clone(), buio(0.8 * a));
            p.galley(r.min, g, dim().gamma_multiply((0.50 + 0.12 * peso).min(0.95) * a));
        }
        if nudo { return; }
        if let Some(i) = z.sopra && let Some((q, _)) = dove(i) {
            let r = &z.g.stelle[i].riga;
            p.circle_stroke(q, 11., egui::Stroke::new(1.6, acc()));
            let t = p.layout_no_wrap(r.name.clone(), font("titolo", 21.), fg());
            let b = p.layout_no_wrap(r.sub.clone(), font("testo", 14.5), dim());
            let m = vec2(t.size().x.max(b.size().x), t.size().y + b.size().y);
            let x = if q.x + 28. + m.x > s.right() - 20. { q.x - 28. - m.x } else { q.x + 28. };
            let o = pos2(x.max(12.), (q.y - m.y / 2.).max(50.));
            self.fondale(&p, Rect::from_min_size(o, m).expand2(vec2(14., 8.)), 18., Pasta::Barra, (4, 0.90), 1.);
            p.galley(o, t.clone(), fg());
            p.galley(o + vec2(0., t.size().y), b, dim());
        }
        let n = z.g.stelle.len();
        let (nota, y) = (font("mono", 13.), 62.);
        let t = match z.in_arrivo {
            Some(k) => format!("reading your library, {k} songs"),
            None if n == 0 => "no songs yet: search for one or sign in".into(),
            None => format!("{n} songs, {} artists", z.g.artisti.len()),
        };
        p.text(pos2(28., y), Align2::LEFT_CENTER, t, nota.clone(), acc().gamma_multiply(a));
        if !self.auth && n > 0 { p.text(pos2(28., y + 20.), Align2::LEFT_CENTER, "sign in and your library shows up here", nota, dim().gamma_multiply(0.8 * a)); }
    }
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn un_punto_per_canzone_piu_la_polvere() {
        let r = |i: usize| Row { play: i.to_string(), name: format!("b{i}"), sub: format!("a{}", i % 9), song: true, ..Row::default() };
        let g = Galassia::nuova((0..50).map(r));
        let p = punti(&g);
        assert_eq!(p.iter().filter(|p| p[5] == 1.).count(), 50);
        assert!(p.iter().flatten().all(|v| v.is_finite()));
        assert!(p.iter().all(|p| p[0].hypot(p[2]) < 1.3 && (0. ..=1.).contains(&p[3])));
    }
}
