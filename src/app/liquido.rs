//! Testi a tempo in lettere di vetro: righe grandi che scorrono a molla e si accendono sillaba per sillaba.
use super::*;
use crate::vetro::{Punto, Riga};

#[derive(Default)]
pub struct Liquido {
    righe: Vec<Verso>,     // i versi con i puntini negli intermezzi
    molle: Vec<[f32; 2]>,  // posizione e velocità di ogni riga
    luci: Vec<f32>,        // 1 la riga di adesso
    aperte: Vec<f32>,      // i puntini occupano spazio solo quando servono
    alti: Vec<f32>,
    misura: [u32; 2],
    pub presenza: f32,     // 0 nascosti, 1 al loro posto
    pub posto: f32,        // 1 quando la galassia ha fatto spazio: tra una canzone e l'altra resta lì
    pub sopra: Option<usize>,
}

impl Liquido {
    pub fn metti(&mut self, v: &[Verso]) {
        *self = Self { righe: testi::con_pause(v), presenza: self.presenza, posto: self.posto, ..Self::default() };
    }
    pub fn morbida(&self) -> f32 { liscio(self.presenza) }
    pub fn prossimo(&self, t: f64) -> Option<f64> { testi::prossimo(&self.righe, t) }
    /// Per le prove: posizione delle righe rispetto a quella di adesso.
    pub fn stato(&self, t: f64) -> Value {
        let i = testi::attuale(&self.righe, t);
        json!({"righe": self.righe.len(), "adesso": i.map(|i| &self.righe[i].testo), "scarto": i.and_then(|i| self.molle.get(i)).map(|m| m[0]), "presenza": self.presenza, "posto": self.posto, "sopra": self.sopra})
    }
}

/// Molla smorzata, un passo di `dt` secondi. Restituisce true finché si muove.
fn molla(m: &mut [f32; 2], meta: f32, w: f32, dt: f32) -> bool {
    for _ in 0..2 {
        let h = dt / 2.;
        m[1] += (w * w * (meta - m[0]) - 2. * 0.84 * w * m[1]) * h;
        m[0] += m[1] * h;
    }
    let vivo = (meta - m[0]).abs() > 0.3 || m[1].abs() > 3.;
    if !vivo { *m = [meta, 0.]; }
    vivo
}

pub(super) fn liscio(k: f32) -> f32 { let k = k.clamp(0., 1.); k * k * (3. - 2. * k) }

/// Accende le lettere della riga: per ogni carattere luce a sinistra, luce a destra, quanto è già passata e bagliore.
fn accendi(v: &Verso, larghi: &[f32], morbido: f32, t: f64) -> Vec<[f32; 4]> {
    let mut out = Vec::with_capacity(larghi.len());
    let mut i = 0;
    for w in &v.parole {
        let n = w.testo.chars().count().min(larghi.len() - i);
        let suoi = &larghi[i..i + n];
        let q = ((t - w.da) / (w.a - w.da).max(0.06)).clamp(0., 1.) as f32;
        let fronte = q * (suoi.iter().sum::<f32>() + 2. * morbido) - morbido;
        let lunga = ((w.a - w.da) as f32 - 0.55) / 0.8;
        let bagliore = if v.testo == testi::PUNTINI { 0. } else { lunga.clamp(0., 1.) * (std::f32::consts::PI * q).sin() };
        let mut x = 0.;
        for l in suoi {
            out.push([(fronte - x) / morbido, (fronte - x - l) / morbido, liscio((fronte - x) / (2. * morbido)), bagliore]);
            x += l;
        }
        i += n;
    }
    out.resize(larghi.len(), [0.; 4]);
    out
}

impl App {
    /// Le righe nell'area data. Restituisce true se qualcosa si sta spostando.
    pub(super) fn parole_liquide(&mut self, ui: &Ui, area: Rect, a: f32, dt: f32) -> bool {
        let mut l = std::mem::take(&mut self.liquido);
        let salto = self.disegna_parole(&mut l, ui, area, a, dt);
        self.liquido = l;
        if let (_, Some(t)) = salto { self.seek(t); }
        salto.0
    }

    fn disegna_parole(&self, l: &mut Liquido, ui: &Ui, area: Rect, a: f32, dt: f32) -> (bool, Option<f64>) {
        l.sopra = None;
        if l.righe.is_empty() || a <= 0. || !area.is_positive() { return (false, None); }
        let t = self.adesso();
        let ppp = ui.ctx().pixels_per_point();
        let corpo = (area.width() / 11.5).clamp(26., 56.) * self.prefs.testi;
        let scrivi = |v: &Verso| {
            let mut j = egui::text::LayoutJob::simple(v.testo.clone(), font("titolo", corpo), Color32::WHITE, area.width());
            for s in &mut j.sections { s.format.line_height = Some(corpo * 1.06); }
            ui.painter().layout_job(j)
        };
        let n = l.righe.len();
        let misura = [corpo.to_bits(), area.width().to_bits()];
        let nuova = l.molle.len() != n;
        if nuova || l.misura != misura {
            l.misura = misura;
            l.alti = l.righe.iter().map(|v| scrivi(v).size().y).collect();
        }
        let ora = testi::attuale(&l.righe, t);
        let qui = ora.unwrap_or(0);
        if nuova {
            (l.molle, l.luci) = (vec![[0.; 2]; n], vec![0.; n]);
            l.aperte = l.righe.iter().enumerate().map(|(i, v)| if v.testo != testi::PUNTINI || i == qui { 1. } else { 0. }).collect();
        }
        let mut vivo = false;
        let mut verso = |x: &mut f32, meta: f32, tempo: f32| {
            *x = if self.still { meta } else { *x + (meta - *x).clamp(-dt / tempo, dt / tempo) };
            vivo |= *x != meta;
        };
        for i in 0..n {
            let accesa = ora == Some(i);
            verso(&mut l.luci[i], if accesa { 1. } else { 0. }, if accesa { 0.18 } else { 0.5 });
            if l.righe[i].testo == testi::PUNTINI { verso(&mut l.aperte[i], if accesa { 1. } else { 0. }, 0.4); }
        }
        // posti: uno sotto l'altro, con la riga di adesso a un terzo dell'area
        let aria = corpo * 0.62;
        let mut posti = Vec::with_capacity(n);
        let mut y = 0.;
        for i in 0..n {
            posti.push(y);
            y += (l.alti[i] + aria) * liscio(l.aperte[i]);
        }
        for i in 0..n {
            let meta = posti[i] - posti[qui];
            // chi sta sotto parte un po' dopo: la colonna si allunga e si ricompone
            let dopo = (i as f32 - qui as f32).clamp(0., 7.);
            if nuova || self.still { l.molle[i] = [meta, 0.] } else { vivo |= molla(&mut l.molle[i], meta, 13.5 - 1.05 * dopo, dt); }
        }
        let cima = area.top() + area.height() * 0.27;
        let mano = ui.input(|i| i.pointer.hover_pos()).filter(|p| area.contains(*p) && !self.nudo);
        let (mut punti, mut righe, mut salto): (Vec<Punto>, Vec<Riga>, _) = (vec![], vec![], None);
        for (i, v) in l.righe.iter().enumerate() {
            let (y, h, apre) = (cima + l.molle[i][0], l.alti[i], liscio(l.aperte[i]));
            if y + h < area.top() - 10. || y > area.bottom() + 10. || apre < 0.02 { continue; }
            let luce = l.luci[i];
            let galea = scrivi(v);
            let spazio = Rect::from_min_size(pos2(area.left(), y), vec2(galea.size().x, h)).expand2(vec2(10., 6.));
            let mut sopra = false;
            if mano.is_some() && v.testo != testi::PUNTINI && spazio.top() > area.top() - 20. {
                let resp = ui.interact(spazio.intersect(area), ui.scope_id().with(("verso", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                sopra = resp.hovered();
                if sopra { l.sopra = Some(i); }
                if resp.clicked() { salto = Some(v.da); }
            }
            let lontana = i.abs_diff(qui) as f32;
            let ferma = if sopra { 1. } else { (0.92 - 0.07 * lontana).max(0.5) };
            righe.push(Riga {
                r: Rect::from_min_max(pos2(area.left() - 34., y), pos2(area.right() + 34., y + h)),
                opaco: a * apre * (ferma + (1. - ferma) * luce),
                sfoca: if sopra || self.still { 0. } else { ((lontana - 0.4) * 0.62).clamp(0., 2.8) * (1. - luce) },
            });
            // le lettere, dall'atlante di egui
            let glifi: Vec<_> = galea.rows.iter().flat_map(|r| r.row.glyphs.iter().map(move |g| (r.pos.to_vec2(), g))).collect();
            let larghi: Vec<f32> = glifi.iter().map(|(_, g)| g.advance_width).collect();
            let luci = if v.parole.is_empty() { vec![[1., 1., 0., 0.]; larghi.len()] } else { accendi(v, &larghi, corpo * 0.45, if self.still { testi::a_scatti(v, t) } else { t }) };
            let scala = 0.95 + 0.05 * liscio(luce);
            let perno = pos2(area.left(), y + h / 2.);
            let respiro = if v.testo == testi::PUNTINI && !self.still { 1. + 0.06 * (t as f32 * 2.6).sin() } else { 1. };
            for ((dove, g), k) in glifi.iter().zip(luci) {
                if g.uv_rect.is_nothing() { continue; }
                let mut q = Rect::from_min_size(area.left_top() + *dove + g.pos.to_vec2() + g.uv_rect.offset, g.uv_rect.size);
                q = q.translate(vec2(0., y - area.top()));
                let gonfia = respiro * (1. + 0.07 * k[3] * luce);
                q = Rect::from_center_size(q.center(), q.size() * gonfia);
                if !self.still { q = q.translate(vec2(0., -0.055 * corpo * k[2] * luce)); }
                q = Rect::from_min_max(perno + (q.min - perno) * scala, perno + (q.max - perno) * scala);
                let (u0, v0, u1, v1) = (f32::from(g.uv_rect.min[0]), f32::from(g.uv_rect.min[1]), f32::from(g.uv_rect.max[0]), f32::from(g.uv_rect.max[1]));
                let p = |x: f32, y: f32, u: f32, v: f32, l: f32| [x * ppp, y * ppp, u, v, l * luce, k[3] * luce];
                let (a, b, c, d) = (p(q.left(), q.top(), u0, v0, k[0]), p(q.right(), q.top(), u1, v0, k[1]), p(q.left(), q.bottom(), u0, v1, k[0]), p(q.right(), q.bottom(), u1, v1, k[1]));
                punti.extend([a, b, c, c, b, d]);
            }
        }
        // ogni riga colora solo la sua fascia: il confine è a metà strada da quella dopo
        righe.sort_by(|a, b| a.r.top().total_cmp(&b.r.top()));
        for i in 0..righe.len() {
            let sotto = if let Some(b) = righe.get(i + 1) { (righe[i].r.bottom() + b.r.top()) / 2. } else { righe[i].r.bottom() + 34. };
            righe[i].r.max.y = sotto;
            if i == 0 { righe[0].r.min.y -= 34.; }
            if let Some(b) = righe.get_mut(i + 1) { b.r.min.y = sotto; }
        }
        for r in &mut righe { r.r = r.r * ppp; }
        if !punti.is_empty() {
            let (lente, aria, fascia) = (self.lente, self.aria(ppp), [area.top() * ppp, area.bottom() * ppp]);
            let p = ui.painter().with_clip_rect(area.expand2(vec2(34., 0.)));
            p.add(egui::PaintCallback { rect: ui.ctx().content_rect(), callback: Arc::new(egui_glow::CallbackFn::new(move |i, p| lente.testo(p, &i, &punti, &righe, fascia, aria))) });
        }
        (vivo, salto)
    }
}

#[cfg(test)]
mod prove {
    use super::*;
    use crate::testi::Parola;
    #[test]
    fn la_luce_passa_da_sinistra_a_destra() {
        let p = |da: f64, a: f64, t: &str| Parola { da, a, testo: t.into() };
        let v = Verso { da: 1., a: 4., testo: "ab cd".into(), parole: vec![p(1., 2., "ab "), p(2., 4., "cd")] };
        let larghi = [10.; 5];
        let spenta = accendi(&v, &larghi, 5., 0.5);
        assert!(spenta.len() == 5 && spenta.iter().all(|k| k[0] <= 0. && k[3] == 0.));
        let mezza = accendi(&v, &larghi, 5., 1.5);
        assert!(mezza[0][0] >= 1. && mezza[3][0] <= 0. && mezza.windows(2).take(2).all(|w| w[0][0] >= w[1][0]));
        assert!(accendi(&v, &larghi, 5., 5.).iter().all(|k| k[1] >= 0.999), "alla fine è tutta accesa");
        assert!(accendi(&v, &larghi, 5., 3.)[4][3] > 0.9, "la nota lunga brilla");
        // testo e sillabe che non tornano: niente panico
        assert_eq!(accendi(&v, &larghi[..2], 5., 3.).len(), 2);
        assert_eq!(accendi(&v, &[10.; 9], 5., 3.).len(), 9);
    }
    #[test]
    fn la_molla_arriva_e_si_ferma() {
        for (w, dt) in [(13.5, 0.016), (6., 0.068), (13.5, 0.068)] {
            let mut m = [0., 0.];
            let passi = (0..400).take_while(|_| molla(&mut m, 120., w, dt)).count();
            assert!(passi < 200 && m == [120., 0.], "{passi} passi, {m:?}");
        }
    }
}
