//! Vetrina (l'app si esibisce da sola) e cartolina (la scena salvata in un'immagine).
use super::*;
use crate::galassia::Vista;

struct Atto { fino: f32, scena: usize, tema: usize, cielo: bool }
const fn atto(fino: f32, scena: usize, tema: usize) -> Atto { Atto { fino, scena, tema, cielo: false } }
/// Non tocca nessuna scelta: ogni atto vale solo per il disegno, quindi alla fine è già tutto com'era.
const ATTI: [Atto; 9] = [
    atto(4.5, 0, 0), atto(9., 1, 1), atto(13.5, 2, 3), atto(18., 4, 2),
    Atto { fino: 26., scena: 0, tema: 0, cielo: true },
    atto(30., 3, 5), atto(33.5, 5, 4), atto(37., 6, 1), atto(41., 0, 0),
];
const SPINTA: f32 = 36.5; // da qui l'overdrive
pub const DURATA: f32 = 41.;

pub struct Quadro {
    pub scena: usize,
    pub tema: usize,
    pub cielo: Option<Vista>,
    pub nasce: f32,
    pub boost: f32,
    pub boot: f32,
}

fn quadro(t: f32) -> Quadro {
    let i = ATTI.iter().position(|a| t < a.fino).unwrap_or(ATTI.len() - 1);
    let da = if i == 0 { 0. } else { ATTI[i - 1].fino };
    let (a, k) = (&ATTI[i], t - da);
    let cielo = a.cielo.then(|| {
        // arriva da lontano, passa radente e risale
        let u = (k / (a.fino - da)).clamp(0., 1.);
        let e = u * u * (3. - 2. * u);
        Vista { giro: 0.3 + 1.9 * e, alzata: 1.15 - 0.85 * (std::f32::consts::PI * e).sin().powi(2) - 0.35 * e, distanza: 3.2 - 1.95 * e, centro: [0.10 * e, 0., -0.05 * e] }
    });
    Quadro {
        scena: a.scena, tema: a.tema, cielo, nasce: (k / 1.6).min(1.),
        boost: ((t - SPINTA) / 0.7).clamp(0., 1.) * ((DURATA - t) / 0.8).clamp(0., 1.),
        boot: t.min(1.),
    }
}

impl App {
    pub(super) fn vetrina_si(&mut self) {
        if !self.has_art {
            return self.say("the showcase needs a cover: play a song");
        }
        self.regia.console = false;
        self.regia.tasti = false;
        self.info_at = None;
        self.prepara_cielo();
        self.vetrina = Some(Instant::now());
        self.say("showcase, any key stops it");
    }

    pub(super) fn vetrina_no(&mut self) {
        if self.vetrina.take().is_some() {
            self.regia.sveglia();
            self.say("showcase over");
        }
    }

    /// L'atto in corso; con poche stelle la galassia lascia il posto all'ologramma.
    pub(super) fn quadro_vetrina(&mut self) -> Option<Quadro> {
        let t = self.vetrina?.elapsed().as_secs_f32();
        if t >= DURATA {
            self.vetrina_no();
            return None;
        }
        let mut q = quadro(t);
        if q.cielo.is_some() && self.cielo.g.stelle.len() < 5 { (q.cielo, q.scena) = (None, 3); }
        if self.still { (q.boost, q.boot, q.nasce) = (0., 1., 1.); }
        Some(q)
    }

    pub(super) fn cartolina_si(&mut self, tx: Option<Sender<String>>) {
        if !self.has_art && self.dove != Dove::Galassia {
            return self.say("the postcard needs a cover: play a song");
        }
        self.cartolina = Some((tx, 0));
    }

    /// Firma della cartolina: titolo, artista e, se il catalogo li dà, album e anno.
    pub(super) fn firma(&self, ui: &Ui, s: Rect) {
        let w = s.width() - 112.;
        let largo = |z: f32| ui.painter().layout_no_wrap(self.now.name.clone(), font("titolo", z), fg()).size().x;
        let max = (s.height() * 0.15).min(120.);
        let size = (max * w / largo(max).max(1.)).clamp(34., max);
        let y = s.bottom() - 92.;
        line(ui, pos2(56., y), Align2::LEFT_BOTTOM, &self.now.name, font("titolo", size), fg(), w);
        let a = line(ui, pos2(58., y + 6.), Align2::LEFT_TOP, &self.now.sub, font("testo", 24.), fg().gamma_multiply(0.86), w * 0.55);
        let dato = |k: &str| self.info.iter().find(|i| i.0 == k).map(|i| i.1.as_str());
        let mut album = dato("album").unwrap_or("").to_owned();
        if let Some(anno) = dato("released").and_then(|u| u.get(..4)) { album = format!("{album}, {anno}"); }
        line(ui, pos2(s.right() - 56., y + 10.), Align2::RIGHT_TOP, album.trim_start_matches(", "), font("testo", 18.), dim(), (w - a.width() - 40.).max(1.));
        sfuma(ui.painter(), Rect::from_min_size(pos2(58., s.bottom() - 34.), vec2(w, 3.)), &[pieno(), medio(), caldo()]);
    }

    /// Fotografa questo fotogramma e lo salva senza fermare l'interfaccia.
    pub(super) fn scatta(&mut self, ctx: &egui::Context, risposta: Option<Sender<String>>) {
        let base = std::env::var_os("LARP_FOTO").map_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Pictures/larp-music"), PathBuf::from);
        if let Err(e) = std::fs::create_dir_all(&base) {
            return self.say(format!("postcard not saved: {e}"));
        }
        let nome = nome_file(&self.now.sub, &self.now.name);
        let path = (1..).map(|n| base.join(if n == 1 { format!("{nome}.png") } else { format!("{nome} {n}.png") })).find(|p| !p.exists()).unwrap();
        let (ui, c2) = (self.remote.ui.clone(), ctx.clone());
        let cb = egui::ScreenshotCallback::new(move |im: Arc<egui::ColorImage>| {
            let (ui, path, risposta, c2) = (ui.clone(), path.clone(), risposta.clone(), c2.clone());
            std::thread::spawn(move || {
                let px: Vec<u8> = im.pixels().iter().flat_map(|c| [c.r(), c.g(), c.b()]).collect();
                let r = image::save_buffer(&path, &px, im.resolution()[0] as u32, im.resolution()[1] as u32, image::ColorType::Rgb8);
                let casa = std::env::var("HOME").unwrap_or_default();
                let t = match r {
                    Ok(()) => format!("postcard saved: {}", path.display().to_string().replacen(&casa, "~", 1)),
                    Err(e) => format!("postcard not saved: {e}"),
                };
                let _ = ui.send(Msg::Js(json!({"ev": "cartolina", "text": t})));
                if let Some(tx) = risposta { let _ = tx.send(path.display().to_string()); }
                c2.request_repaint();
            });
        });
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(cb));
    }

    /// Copia il link di una riga, oppure del brano in ascolto (se non suona niente, della riga scelta).
    pub(super) fn condividi(&mut self, riga: Option<Row>) {
        let ora = Some(&self.now).filter(|r| !r.name.is_empty()).cloned();
        let Some(mut r) = riga.or(ora).or_else(|| self.rows.get(self.sel).cloned()) else { return self.say("nothing to share yet") };
        if r.id == self.info_id && let Some((_, c)) = self.info.iter().find(|i| i.0 == "catalog") { r.play.clone_from(c); } // brani della libreria
        let testo = match (r.link(&self.sf), self.remote.ctx.get()) {
            (Some(url), Some(ctx)) => {
                ctx.copy_text(url.clone());
                self.say(url);
                format!("link copied: {}", r.name)
            }
            _ => format!("“{}” has no public link", r.name),
        };
        self.lampo = Some((Instant::now(), testo, false));
    }

    /// Avviso in alto, col lampo se è una foto: compare quando il file è già su disco.
    pub(super) fn flash(&mut self, ui: &mut Ui, s: Rect) {
        let Some((t, testo, foto)) = &self.lampo else { return };
        let k = t.elapsed().as_secs_f32() / 2.6;
        if k >= 1. { self.lampo = None; return; }
        let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("lampo"));
        let u = ui.new_child(egui::UiBuilder::new().max_rect(s).layer_id(layer));
        let a = (1. - k * 8.).max(0.);
        if a > 0. && *foto && !self.still { u.painter().rect_filled(s, 0, fg().gamma_multiply(a * 0.55)); }
        let b = ((1. - k) * 3.).min(1.);
        let g = u.painter().layout_no_wrap(testo.clone(), font("testo", 17.), fg());
        let r = Align2::CENTER_CENTER.anchor_size(pos2(s.center().x, 70.), g.size());
        self.fondale(u.painter(), r.expand2(vec2(18., 10.)), 22., Pasta::Barra, (5, 0.92), b);
        u.painter().galley(r.min, g, fg());
        u.ctx().request_repaint_after(self.passo());
    }
}

/// Un nome di file leggibile, senza barre né caratteri strani e mai troppo lungo.
fn nome_file(artista: &str, titolo: &str) -> String {
    let t = if artista.is_empty() { titolo.to_owned() } else { format!("{artista} - {titolo}") };
    let t: String = t.chars().map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) { ' ' } else { c }).take(90).collect();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    let t = t.trim_matches(['.', ' ']);
    if t.is_empty() { "larp-music".into() } else { t.into() }
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn nomi_di_file_sicuri() {
        assert_eq!(nome_file("AC/DC", "T.N.T."), "AC DC - T.N.T");
        assert_eq!(nome_file("", "../../x"), "x");
        assert_eq!(nome_file("", "///"), "larp-music");
        assert!(nome_file("a", &"è".repeat(300)).chars().count() <= 90);
    }
    #[test]
    fn la_vetrina_ha_un_ordine() {
        assert!(ATTI.windows(2).all(|w| w[0].fino < w[1].fino) && ATTI.last().unwrap().fino == DURATA);
        assert!((38. ..45.).contains(&DURATA));
        for i in 0..410 {
            let q = quadro(i as f32 / 10.);
            assert!(q.scena < MODI.len() && q.tema < tema::NOMI.len() && (0. ..=1.).contains(&q.boost));
        }
        assert!(quadro(39.).boost > 0.9 && quadro(20.).boost == 0. && quadro(22.).cielo.is_some());
    }
}
