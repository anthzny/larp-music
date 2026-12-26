//! Immagini prese fuori dal filo dell'interfaccia: copertina, volto dell'artista, miniature.
use super::*;
use std::path::Path;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Per { Copertina, Volto, Mini }

pub struct Arrivo { per: Per, url: String, px: Vec<u8> } // px vuoto: non si è potuta avere

pub struct Mini { tela: Option<egui::TextureHandle>, uso: u64 }

const LATO: u32 = 640; // copertina e volto sulla scheda video
const LATO_MINI: u32 = 96;
const TANTE: usize = 48; // miniature tenute in memoria
/// Ogni tanto una richiesta si incanta: si aspetta poco e si riprova da capo, invece di tenere la copertina vecchia per 10 secondi.
const TENTATIVI: [Duration; 2] = [Duration::from_secs(4), Duration::from_secs(11)];

/// Uno solo per tutta l'app: la connessione resta aperta da un'immagine all'altra.
fn agente() -> &'static ureq::Agent {
    static A: OnceLock<ureq::Agent> = OnceLock::new();
    A.get_or_init(|| ureq::Agent::new_with_defaults())
}

fn dalla_rete(url: &str, tentativi: &[Duration]) -> Option<Vec<u8>> {
    tentativi.iter().find_map(|t| {
        let r = agente().get(url).config().timeout_global(Some(*t)).build().call();
        r.and_then(|mut r| r.body_mut().read_to_vec()).ok()
    })
}

fn prendi(url: &str, lato: u32, file: Option<&Path>) -> Option<Vec<u8>> {
    let b = if let Some(b) = file.and_then(|f| std::fs::read(f).ok()) { b } else {
        let b = dalla_rete(&art_url(url, lato), &TENTATIVI)?;
        if let Some(f) = file {
            let _ = f.parent().map(std::fs::create_dir_all);
            let _ = std::fs::write(f, &b);
        }
        b
    };
    let Ok(im) = image::load_from_memory(&b) else {
        let _ = file.map(std::fs::remove_file); // rovinata: la prossima volta si riscarica
        return None;
    };
    Some(im.resize_exact(lato, lato, image::imageops::FilterType::Triangle).into_rgba8().into_raw())
}

impl App {
    pub(super) fn scarica(&self, per: Per, url: &str, lato: u32, file: Option<PathBuf>) {
        let (tx, url, ctx) = (self.arts.0.clone(), url.to_owned(), self.remote.ctx.clone());
        std::thread::spawn(move || {
            let px = prendi(&url, lato, file.as_deref()).unwrap_or_default();
            let _ = tx.send(Arrivo { per, url, px });
            if let Some(c) = ctx.get() { c.request_repaint(); }
        });
    }

    pub(super) fn arrivate(&mut self, ctx: &egui::Context) {
        while let Ok(a) = self.arts.1.try_recv() {
            match a.per {
                Per::Copertina if a.url == self.art && !a.px.is_empty() => {
                    // i colori vengono sempre dall'album che suona, mai dal volto
                    let t = Tema::da_pixel(&a.px);
                    self.store.set("tinte", t.scrivi());
                    self.tema_album = Some(t);
                    (self.pixel, self.pixel_di, self.has_art) = (a.px, a.url, true);
                }
                Per::Volto => if let Some(p) = &mut self.pagina && p.chi.art == a.url { p.ritratto = Some(a.px); },
                Per::Mini => if let Some(m) = self.mini.get_mut(&a.url) && !a.px.is_empty() {
                    let lato = LATO_MINI as usize;
                    m.tela = Some(ctx.load_texture(&a.url, egui::ColorImage::from_rgba_unmultiplied([lato, lato], &a.px), egui::TextureOptions::LINEAR));
                },
                Per::Copertina => {}
            }
        }
    }

    /// Decide quale immagine sta sulla scheda video. L'unico posto che la cambia: copertina e volto non si rincorrono.
    pub(super) fn scegli_immagine(&mut self, gl: &glow::Context, in_pagina: bool) {
        let volto = self.pagina.as_ref().filter(|_| in_pagina).and_then(|p| Some((&p.chi.art, p.ritratto.as_ref().filter(|x| !x.is_empty())?)));
        let rifai = std::mem::take(&mut self.rifai) && !in_pagina;
        let (url, px) = volto.unwrap_or((&self.pixel_di, &self.pixel));
        if px.is_empty() || (*url == self.mostrata && !rifai) { return; }
        self.gfx.cover(gl, LATO, px);
        self.mostrata = url.clone();
        self.immagine_at = Instant::now();
    }

    /// Miniatura per una riga; None finché non arriva.
    pub(super) fn mini(&mut self, url: &str) -> Option<egui::TextureId> {
        if url.is_empty() { return None; }
        if let Some(m) = self.mini.get_mut(url) {
            m.uso = self.frames;
            return m.tela.as_ref().map(egui::TextureHandle::id);
        }
        if self.mini.len() >= TANTE && let Some(k) = self.mini.iter().min_by_key(|(_, m)| m.uso).map(|(k, _)| k.clone()) { self.mini.remove(&k); }
        self.mini.insert(url.to_owned(), Mini { tela: None, uso: self.frames });
        self.scarica(Per::Mini, url, LATO_MINI, None);
        None
    }
}

#[cfg(test)]
mod prove {
    use super::*;
    use std::io::{Read, Write};

    /// Un server che lascia appesa la prima richiesta e risponde alle altre.
    fn incantato() -> String {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/a.jpg", l.local_addr().unwrap());
        std::thread::spawn(move || {
            let mut appese = vec![];
            for (i, c) in l.incoming().enumerate() {
                let mut c = c.unwrap();
                if i == 0 { appese.push(c); continue; }
                let _ = c.read(&mut [0; 2048]);
                let _ = c.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nciao");
            }
        });
        url
    }

    #[test]
    fn una_richiesta_incantata_si_riprova() {
        let (breve, lunga) = (Duration::from_millis(200), Duration::from_secs(5));
        assert_eq!(dalla_rete(&incantato(), &[breve]), None, "un tentativo solo resta appeso");
        assert_eq!(dalla_rete(&incantato(), &[breve, lunga]).as_deref(), Some(&b"ciao"[..]));
    }
}
