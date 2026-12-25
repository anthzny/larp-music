//! Tessere delle impostazioni: i temi come mosaico, le scene come piccoli disegni.
use super::*;
use std::f32::consts::{PI, TAU};

const BAYER: [[f32; 4]; 4] = [[0., 8., 2., 10.], [12., 4., 14., 6.], [3., 11., 1., 9.], [15., 7., 13., 5.]];
const LATO: usize = 640; // la copertina arriva sempre così

/// Quadratini che si sfaldano verso il basso. Con i pixel dell'album mostra la copertina vera.
fn mosaico(p: &egui::Painter, b: Rect, t: &Tema, px: Option<&[u8]>, luce: f32, raggio: f32) {
    const L: f32 = 7.;
    let (nx, ny) = ((b.width() / L).ceil().max(1.) as usize, (b.height() / L).ceil().max(1.) as usize);
    let grande = b.width().max(b.height());
    let mut m = egui::Mesh::default();
    for y in 0..ny {
        for x in 0..nx {
            let (u, v) = ((x as f32 + 0.5) / nx as f32, (y as f32 + 0.5) / ny as f32);
            let soglia = (BAYER[y % 4][x % 4] + 0.5) / 16.;
            if soglia > 1.35 - v * 1.7 { continue }
            let fuori = ((vec2(x as f32 + 0.5, y as f32 + 0.5) * L - b.size() / 2.).abs() - b.size() / 2. + Vec2::splat(raggio)).max(Vec2::ZERO);
            if fuori.length() > raggio - 2. && raggio > 0. { continue }
            let c = if let Some(px) = px {
                let dove = |k: f32, lato: f32| ((0.5 + (k - 0.5) * lato / grande) * LATO as f32) as usize;
                let (cx, cy) = (dove(u, b.width()), dove(v, b.height()));
                let mut s = [0_u32; 3];
                for (dx, dy) in [(0, 0), (9, 0), (0, 9), (9, 9)] {
                    let i = ((cy + dy).min(LATO - 1) * LATO + (cx + dx).min(LATO - 1)) * 4;
                    for (k, s) in s.iter_mut().enumerate() { *s += u32::from(px[i + k]); }
                }
                let [r, g, b] = s.map(|v| (v / 4) as u8);
                Color32::from_rgb(r, g, b)
            } else {
                let k = (u * 0.72 + (1. - v) * 0.34 + (soglia - 0.5) * 0.26).clamp(0., 1.) * 4.;
                let i = (k as usize).min(3);
                tema::col(t.tinte[i]).lerp_to_gamma(tema::col(t.tinte[i + 1]), k - i as f32)
            };
            let q = Rect::from_min_size(b.min + vec2(x as f32, y as f32) * L, vec2(L - 1., L - 1.)).intersect(b);
            m.add_colored_rect(q, c.gamma_multiply(luce));
        }
    }
    p.add(m);
}

/// Il disegno di una scena, fermo o al tempo dato.
fn icona(p: &egui::Painter, scena: usize, b: Rect, c: Color32, t: f32) {
    let (o, r) = (b.center(), b.height() / 2.);
    let s = |k: f32| egui::Stroke::new(1.3, c.gamma_multiply(k));
    let giro = |rx: f32, ry: f32| (0..=28).map(|i| { let a = i as f32 / 28. * TAU; o + vec2(a.cos() * rx, a.sin() * ry) }).collect::<Vec<_>>();
    match scena {
        0 => { // ascii: una palla illuminata che gira
            let (nx, ny) = (9, 5);
            for y in 0..ny {
                let riga: String = (0..nx).map(|x| {
                    let (u, v) = ((x as f32 + 0.5) / nx as f32 * 2. - 1., (y as f32 + 0.5) / ny as f32 * 2. - 1.);
                    let d = 1. - u * u - v * v;
                    if d < 0. { return ' ' }
                    let l = (u * t.cos() + d.sqrt() * 0.8 - v * 0.6).clamp(0., 1.2) / 1.2;
                    ['.', ':', '+', '*', '#'][(l * 4.99) as usize]
                }).collect();
                p.text(pos2(o.x, b.top() + (y as f32 + 0.5) * b.height() / ny as f32), Align2::CENTER_CENTER, riga, font("mono", b.height() / 4.4), c);
            }
        }
        1 => for i in 0..5 { // tunnel
            let k = ((i as f32 + t * 0.7) / 5.).fract();
            p.rect_stroke(Rect::from_center_size(o, vec2(b.width(), b.height()) * k * k), 0, s(0.25 + k * 0.75), egui::StrokeKind::Middle);
        },
        2 => { // vinile
            for k in [1., 0.76, 0.54] { p.circle_stroke(o, r * k, s(if k == 1. { 1. } else { 0.45 })); }
            p.circle_filled(o, r * 0.26, c);
            let a = t * 1.6;
            for a in [a, a + PI] { p.line_segment([o + egui::Vec2::angled(a) * r * 0.42, o + egui::Vec2::angled(a) * r * 0.92], s(0.8)); }
            p.line_segment([o + vec2(r * 1.25, -r), o + vec2(r * 0.62, r * 0.5)], s(1.));
        }
        3 => { // ologramma: un ottaedro
            let v = [[1., 0., 0.], [0., 0., 1.], [-1., 0., 0.], [0., 0., -1.], [0., 1., 0.], [0., -1., 0.]].map(|[x, y, z]: [f32; 3]| {
                let (sn, cs) = (t * 0.8).sin_cos();
                let (x, z) = (x * cs + z * sn, z * cs - x * sn);
                o + vec2(x * r * 1.05, y * r + z * r * 0.28)
            });
            for i in 0..4 {
                for j in [(i + 1) % 4, 4, 5] { p.line_segment([v[i], v[j]], s(if j < 4 { 1. } else { 0.6 })); }
            }
        }
        4 => { // globo
            p.circle_stroke(o, r, s(1.));
            for i in 0..3 { p.line(giro(r * (t * 0.6 + i as f32 * PI / 3.).cos(), r), s(0.55)); }
            for k in [-0.5, 0., 0.5_f32] { let w = r * (1. - k * k).sqrt(); p.line_segment([o + vec2(-w, k * r), o + vec2(w, k * r)], s(0.55)); }
        }
        5 => { // elica
            let y = |x: f32, f: f32| (x * 5.2 + t * 1.8 + f).sin() * r * 0.92;
            let x = |k: f32| b.left() + b.width() * k;
            for i in 0..9 { let k = (i as f32 + 0.5) / 9.; p.line_segment([pos2(x(k), o.y + y(k, 0.)), pos2(x(k), o.y + y(k, PI))], s(0.38)); }
            for f in [0., PI] { p.line((0..=30).map(|i| { let k = i as f32 / 30.; pos2(x(k), o.y + y(k, f)) }).collect(), s(1.)); }
        }
        _ => { // città
            let w = b.width() / 6.;
            for (i, h) in [0.46, 0.78, 0.58, 1., 0.70, 0.40].into_iter().enumerate() {
                let q = Rect::from_min_max(pos2(b.left() + w * i as f32 + 1., b.bottom() - b.height() * h), pos2(b.left() + w * (i as f32 + 1.) - 1., b.bottom()));
                p.rect_stroke(q, 0, s(0.8), egui::StrokeKind::Inside);
                for j in 0..(q.height() / 6.) as usize {
                    if (i * 7 + j * 3 + (t * 1.5) as usize).is_multiple_of(4) { continue }
                    p.rect_filled(Rect::from_center_size(pos2(q.center().x, q.top() + 5. + j as f32 * 6.), vec2(w * 0.36, 2.)), 0, c.gamma_multiply(0.7));
                }
            }
        }
    }
}

/// Una stella a cinque punte, piena da 0 a 1.
fn stella(p: &egui::Painter, o: Pos2, r: f32, piena: f32, c: Color32) {
    let punte: Vec<Pos2> = (0..10).map(|i| o + egui::Vec2::angled(i as f32 * PI / 5. - PI / 2.) * if i % 2 == 0 { r } else { r * 0.46 }).collect();
    let mut m = egui::Mesh::default();
    m.colored_vertex(o, c.gamma_multiply(piena));
    for (i, v) in punte.iter().enumerate() {
        m.colored_vertex(*v, c.gamma_multiply(piena));
        m.add_triangle(0, i as u32 + 1, (i as u32 + 1) % 10 + 1);
    }
    p.add(m);
    p.add(egui::Shape::closed_line(punte, egui::Stroke::new(1.3, c)));
}

const CASA: &str = "https://github.com/anthzny/larp-music";

impl App {
    /// Apre il progetto su GitHub nel browser; nelle prove lo dice soltanto.
    pub(super) fn stella(&mut self) {
        if std::env::var_os("LARP_PROVA").is_none() {
            std::thread::spawn(|| std::process::Command::new("xdg-open").arg(CASA).status());
        }
        self.say(format!("opening {CASA}"));
    }

    /// Chi l'ha fatta e l'invito a lasciare una stella; `da` è dove finiscono i pulsanti a sinistra.
    pub(super) fn autore(&mut self, ui: &Ui, destra: Pos2, da: f32) {
        let scritta = |t: &str, f: &str| ui.painter().layout_no_wrap(t.to_owned(), font(f, 14.5), Color32::PLACEHOLDER);
        let (invito, nome, cuore) = (scritta("leave a star", "testo"), scritta("developed by anthzny", "testo"), scritta("<3", "mono"));
        let b = Align2::RIGHT_CENTER.anchor_size(destra, invito.size());
        let o = pos2(b.left() - 15., destra.y - 1.);
        let resp = ui.interact(Rect::from_min_max(pos2(o.x - 12., b.top() - 6.), b.max + vec2(6., 6.)), ui.scope_id().with("stella"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("opens GitHub in your browser");
        let k = ui.ctx().animate_bool_with_time(ui.scope_id().with("stella piena"), resp.hovered(), if self.still { 0. } else { 0.18 });
        let p = ui.painter();
        if k > 0. { alone(p, Rect::from_center_size(o, vec2(6., 6.)), 3, 18, caldo().gamma_multiply(0.7 * k)); }
        stella(p, o, 8. + 2. * k, k, caldo());
        p.galley(b.min, invito, if resp.hovered() { fg() } else { acc() });
        let x = o.x - 26. - cuore.size().x;
        let q = x - 6. - nome.size().x;
        if q > da {
            p.galley(pos2(q, destra.y - nome.size().y / 2.), nome, dim());
            p.galley(pos2(x, destra.y - cuore.size().y / 2.), cuore, medio());
        }
        if resp.clicked() { self.stella(); }
    }

    /// I temi: quello scelto si allarga. Gli id hanno il prefisso, «copertina» da sola è già l'album a sinistra.
    pub(super) fn tessere_temi(&self, ui: &Ui, r: Rect, on: usize) -> Option<usize> {
        let n = tema::NOMI.len();
        let durata = if self.still { 0. } else { 0.22 };
        let peso: Vec<f32> = (0..n).map(|i| 1. + 1.5 * ui.ctx().animate_bool_with_time(ui.scope_id().with(("tema largo", i)), i == on, durata)).collect();
        let u = (r.width() - 6. * (n as f32 - 1.)) / peso.iter().sum::<f32>();
        let (mut x, mut hit) = (r.left(), None);
        let vetro = self.vetro();
        for (i, nome) in tema::NOMI.iter().enumerate() {
            let b = Rect::from_min_size(pos2(x, r.top()), vec2(u * peso[i], r.height()));
            x = b.right() + 6.;
            let resp = ui.interact(b, ui.scope_id().with(("tema", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.clicked() { hit = Some(i); }
            let (scelto, album, lente) = (i == on, i == tema::COPERTINA, i == tema::VETRO);
            let t = Tema::numero(i, self.tema_album.as_ref());
            let px = Some(&self.pixel[..]).filter(|p| album && self.has_art && p.len() == LATO * LATO * 4);
            let p = ui.painter();
            p.rect_filled(b, if vetro { 16 } else { 0 }, tema::col(t.fondo));
            if !album || self.tema_album.is_some() { mosaico(p, b, &t, px, if scelto || resp.hovered() { 1. } else { 0.72 }, if vetro { 16. } else { 0. }); }
            if lente { // due gocce vere sopra il mosaico
                self.copia(p);
                let d = (b.height() * 0.46).min(b.width() * 0.62);
                for (c, d) in [(pos2(b.left() + d * 0.72, b.top() + d * 0.68), d), (pos2(b.right() - d * 0.42, b.top() + d * 1.12), d * 0.52)] {
                    self.lastra(p, Rect::from_center_size(c, Vec2::splat(d)), d, Pasta::Goccia, 1., 0.3);
                }
            }
            let c = if scelto || resp.hovered() { tema::col(t.testo) } else { tema::col(t.tenue) };
            let k = (peso[i] - 1.) / 1.5;
            if scelto || u > 74. { line(ui, pos2(b.left() + 9., b.bottom() - 9.), Align2::LEFT_BOTTOM, nome, font("titolo", 14. + 8. * k), c, b.width() - 12.); }
            if scelto && vetro { p.rect_stroke(b, 16, egui::Stroke::new(2., bianco(0.9)), egui::StrokeKind::Inside); }
            else if scelto { p.rect_filled(Rect::from_min_max(pos2(b.left(), b.bottom() - 3.), b.max), 0, tema::col(t.accento)); }
            if album && self.tema_album.is_none() { line(ui, b.min + vec2(9., 10.), Align2::LEFT_TOP, "play something", font("testo", 12.5), dim(), b.width() - 14.); }
        }
        hit
    }

    /// Le sette scene, ognuna col suo disegno; si muove quella scelta (se suona) e quella sotto il puntatore.
    pub(super) fn tessere_scene(&self, ui: &Ui, r: Rect, on: usize) -> Option<usize> {
        let n = MODI.len() as f32;
        let w = (r.width() - 6. * (n - 1.)) / n;
        let mut hit = None;
        for (i, nome) in MODI.iter().enumerate() {
            let b = Rect::from_min_size(pos2(r.left() + (w + 6.) * i as f32, r.top()), vec2(w, r.height()));
            let resp = ui.interact(b, ui.scope_id().with(("scena", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.clicked() { hit = Some(i); }
            let (scelta, sopra) = (i == on, resp.hovered());
            let p = ui.painter();
            let vetro = self.vetro();
            if vetro { p.rect_filled(b, 16, bianco(if scelta { 0.22 } else if sopra { 0.12 } else { 0.06 })); }
            else { p.rect_filled(b, 0, if scelta { pieno().gamma_multiply(0.30) } else { fg().gamma_multiply(if sopra { 0.09 } else { 0.04 }) }); }
            let vivo = !self.still && (sopra || scelta && self.playing);
            let t = if vivo { (ui.input(|i| i.time) % 1000.) as f32 } else { 0.7 };
            if vivo { ui.ctx().request_repaint_after(self.passo()); }
            let q = Rect::from_center_size(pos2(b.center().x, b.top() + (b.height() - 20.) / 2.), vec2((w - 24.).min(60.), b.height() - 42.));
            icona(p, i, q, if scelta { caldo() } else if sopra { fg() } else { dim() }, t);
            line(ui, pos2(b.center().x, b.bottom() - 7.), Align2::CENTER_BOTTOM, nome, font("testo", 13.), if scelta || sopra { fg() } else { dim() }, w - 4.);
            if scelta && !vetro { p.rect_filled(Rect::from_min_max(pos2(b.left(), b.bottom() - 3.), b.max), 0, acc()); }
        }
        hit
    }

    /// Interruttore squadrato, come i cursori.
    pub(super) fn interruttore(&self, ui: &Ui, destra: Pos2, id: usize, on: bool) {
        let b = Rect::from_min_size(pos2(destra.x - 40., destra.y - 9.), vec2(40., 18.));
        let k = ui.ctx().animate_bool_with_time(ui.scope_id().with(("interruttore", id)), on, if self.still { 0. } else { 0.14 });
        let p = ui.painter();
        if self.vetro() {
            let b = b.expand2(vec2(1., 3.));
            p.rect_filled(b, 12, bianco(0.16));
            if k > 0. { p.rect_filled(b, 12, medio().lerp_to_gamma(Color32::WHITE, 0.12).gamma_multiply(0.9 * k)); }
            p.rect_filled(Rect::from_min_size(pos2(b.left() + 2.5 + 15. * k, b.top() + 2.5), vec2(b.width() - 20., b.height() - 5.)), 10, bianco(0.96));
            return;
        }
        p.rect_filled(b, 0, fg().gamma_multiply(0.14));
        if k > 0. { sfuma(p, Rect::from_min_max(b.min, pos2(b.left() + b.width() * k, b.bottom())), &[pieno(), medio()]); }
        p.rect_filled(Rect::from_min_size(pos2(b.left() + 3. + 22. * k, b.top() + 3.), vec2(12., 12.)), 0, if on { fg() } else { dim() });
    }
}
