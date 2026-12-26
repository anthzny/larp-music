//! Il tema di vetro sull'interfaccia: di cosa sono fatte le lastre e dove stanno.
use super::*;
use super::liquido::liscio;
use crate::vetro::{Aria, Lastra};

#[derive(Clone, Copy, PartialEq)]
pub enum Pasta {
    Pannello, // grande e lattiginoso, ci si legge sopra
    Barra,    // capsule con poche scritte
    Goccia,   // quello che si tocca: limpido, fa da lente
    Velo,     // copre tutta la finestra
}

pub fn bianco(a: f32) -> Color32 { Color32::WHITE.gamma_multiply(a) }

impl App {
    /// Il materiale di adesso è il vetro.
    pub(super) fn vetro(&self) -> bool { self.vetroso > 0.5 }

    /// Luce dall'alto a sinistra, che gira col puntatore.
    pub(super) fn aria(&self, ppp: f32) -> Aria {
        let a = -2.15 + self.mouse.x * 0.95 - self.mouse.y * 0.35;
        Aria { luce: [a.cos(), a.sin()], scala: ppp, tinta: tema::adesso().tinte[3] }
    }

    /// Da qui in poi il vetro vede anche quello che è stato disegnato finora.
    pub(super) fn copia(&self, p: &egui::Painter) {
        let v = self.lente;
        p.add(egui::PaintCallback { rect: p.ctx().content_rect(), callback: Arc::new(egui_glow::CallbackFn::new(move |_, p| v.copia(p.gl()))) });
    }

    pub(super) fn lastra(&self, p: &egui::Painter, r: Rect, raggio: f32, pasta: Pasta, opaco: f32, lampo: f32) {
        if opaco <= 0. || !r.is_positive() { return; }
        let ppp = p.ctx().pixels_per_point();
        let f = tema::adesso().fondo;
        let corto = r.width().min(r.height());
        let (bordo, sfoca, tinta, ombra) = match pasta {
            Pasta::Pannello => (22., 20., [f[0], f[1], f[2], 0.34], 0.40),
            Pasta::Barra => (corto * 0.36, 7., [f[0], f[1], f[2], 0.24], 0.30),
            Pasta::Goccia => (corto * 0.40, 1.2, [1., 1., 1., 0.10], 0.28),
            Pasta::Velo => (1., 30., [f[0], f[1], f[2], 0.66], 0.),
        };
        let l = Lastra { r: r * ppp, raggio: raggio * ppp, bordo: bordo * ppp, sfoca: sfoca * ppp, tinta, ombra, opaco, lampo };
        let (v, a) = (self.lente, self.aria(ppp));
        p.add(egui::PaintCallback { rect: p.ctx().content_rect(), callback: Arc::new(egui_glow::CallbackFn::new(move |i, p| v.lastra(p.gl(), &i, &l, a))) });
    }

    /// Fondo di un pannello che si apre sopra il resto: vetro, oppure il buio di sempre.
    pub(super) fn fondale(&self, p: &egui::Painter, r: Rect, raggio: f32, pasta: Pasta, (vecchio, buio_a): (u8, f32), a: f32) {
        if self.vetro() {
            self.copia(p);
            self.lastra(p, r, raggio, pasta, a, 0.);
        } else {
            p.rect_filled(r, vecchio, buio(buio_a).gamma_multiply(a));
        }
    }

    /// Un rettangolo che scivola verso il suo posto: il lato davanti parte prima e quello dietro lo raggiunge, come una goccia.
    pub(super) fn scivola(&self, ui: &Ui, id: &str, r: Rect) -> Rect {
        if self.still { return r; }
        let (a, b, m) = (ui.scope_id().with((id, "a")), ui.scope_id().with((id, "b")), ui.scope_id().with((id, "meta")));
        // il verso si decide quando cambia la meta e vale per tutto il viaggio
        let (meta, verso) = ui.data(|d| d.get_temp::<(f32, bool)>(m)).unwrap_or((r.left(), true));
        let verso = if meta == r.left() { verso } else { r.left() > meta };
        ui.data_mut(|d| d.insert_temp(m, (r.left(), verso)));
        let (sinistra, destra) = if verso { (0.26, 0.13) } else { (0.13, 0.26) };
        let (x0, x1) = (ui.ctx().animate_value_with_time(a, r.left(), sinistra), ui.ctx().animate_value_with_time(b, r.right(), destra));
        Rect::from_min_max(pos2(x0.min(x1 - 8.), r.top()), pos2(x1, r.bottom()))
    }

    /// Cursore di vetro: capsula piena fino a `x`, e una goccia che si gonfia quando la tocchi.
    pub(super) fn cursore_vetro(&self, ui: &Ui, b: Rect, da: f32, x: f32, id: egui::Id, vivo: bool) {
        let k = ui.ctx().animate_bool_with_time(id.with("goccia"), vivo, if self.still { 0. } else { 0.16 });
        let p = ui.painter();
        let g = Rect::from_x_y_ranges(b.x_range(), b.center().y - 3. - k..=b.center().y + 3. + k);
        p.rect_filled(g, 4, bianco(0.17));
        if (x - da).abs() > 1. { p.rect_filled(Rect::from_x_y_ranges(da.min(x)..=da.max(x), g.y_range()), 4, bianco(0.90)); }
        let c = pos2(x, b.center().y);
        if k > 0. {
            self.copia(p); // la goccia ingrandisce la barra che ha sotto
            self.lastra(p, Rect::from_center_size(c, vec2(14. + 22. * k, 12. + 12. * k)), 12., Pasta::Goccia, k, 0.5);
        }
        p.circle_filled(c, 6., bianco(1. - k));
    }

    /// Lo spazio dei testi a tutta finestra, sopra i comandi.
    pub(super) fn posto_testi(s: Rect, sotto: f32) -> Rect {
        Rect::from_min_max(pos2(58., 48.), pos2(58. + (s.width() * 0.56).clamp(420., 900.), sotto - 10.))
    }

    /// Le capsule della barra in alto.
    pub(super) fn lastre_alto(&self, ui: &Ui, s: Rect) {
        let (a, p) = (self.vetroso * liscio(self.veste), ui.painter());
        self.lastra(p, Rect::from_min_max(pos2(14., 5.), pos2(self.barra_x + 14., 37.)), 16., Pasta::Barra, a, 0.);
        self.lastra(p, Rect::from_min_max(pos2(s.right() - 112., 5.), pos2(s.right() - 8., 37.)), 16., Pasta::Barra, a, 0.);
    }

    /// Dove stanno le lastre grandi: comandi, elenco o pannello.
    pub(super) fn lastre(&self, ui: &Ui, s: Rect, comandi: Rect, elenco: Rect, wide: f32) {
        let (a, p) = (self.vetroso * liscio(self.veste), ui.painter());
        self.lastra(p, comandi, 28., Pasta::Pannello, a, 0.);
        // a tutta finestra i testi hanno la loro lastra: sopra la copertina in caratteri non si leggerebbero
        let k = self.liquido.morbida() * wide;
        if !self.a_cielo && k > 0. { self.lastra(p, Self::posto_testi(s, comandi.top()).expand2(vec2(34., 0.)), 28., Pasta::Pannello, a * k, 0.); }
        if wide < 1. { self.lastra(p, elenco, 28., Pasta::Pannello, a * (1. - wide / 0.6).max(0.), 0.); }
    }
}
