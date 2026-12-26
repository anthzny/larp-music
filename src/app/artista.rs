//! La pagina di un artista: il volto in caratteri, le canzoni pronte, i dischi sull'asse del tempo, gli artisti vicini.
use super::*;
use crate::artista::{Disco, Tipo, pertinenti, quando, richiesta};
use crate::galassia::principale;

const TANTI: usize = 60; // artisti tenuti su disco

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fuoco { Brani, Simili, Dischi }

pub struct Pagina {
    pub chi: Row,
    origine: Option<Row>, // la riga da cui si è partiti, finché non si sa di chi è
    altri: Vec<Row>,      // chi firma quella canzone
    dati: Option<Artista>,
    fuoco: Fuoco,
    simile: usize,
    primo: usize, // il primo nome visibile tra i simili
    disco: usize,
    mostrati: usize, // canzoni che ci stanno
    aperta: Instant,
    arrivati: Option<Instant>,
    pub ritratto: Option<Vec<u8>>, // vuoto: non c'è
    errore: String,
    ore: Option<f64>,
    stelle: usize,
    visto: Option<(usize, Instant)>, // il disco che si sta leggendo, e da quando
}

impl Pagina {
    fn nuova(chi: Row, altri: Vec<Row>, origine: Option<Row>) -> Self {
        Self { chi, origine, altri, dati: None, fuoco: Fuoco::Brani, simile: 0, primo: 0, disco: 0, mostrati: 7, aperta: Instant::now(), arrivati: None,
            ritratto: None, errore: String::new(), ore: None, stelle: 0, visto: None }
    }
    /// Messa da parte pesa poco: il volto si rilegge dal disco.
    pub fn posa(&mut self) { self.ritratto = None; }
    fn simili(&self) -> &[Row] { self.dati.as_ref().map_or(&[], |d| &d.simili) }
    fn dischi(&self) -> &[Disco] { self.dati.as_ref().map_or(&[], |d| &d.dischi) }
    /// Dopo le canzoni e prima di tornarci, saltando quello che non c'è.
    fn zone(&self) -> Vec<Fuoco> {
        let mut z = vec![Fuoco::Brani];
        if !self.simili().is_empty() { z.push(Fuoco::Simili); }
        if !self.dischi().is_empty() { z.push(Fuoco::Dischi); }
        z
    }
}

/// I dischi da mostrare: i suoi, oppure quelli dove è ospite se non ne ha.
fn suoi(d: &[Disco]) -> Vec<usize> {
    let ne_ha = d.iter().any(|d| d.tipo != Tipo::Ospite);
    (0..d.len()).filter(|i| !ne_ha || d[*i].tipo != Tipo::Ospite).collect()
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Segno { disco: usize, r: Rect }

/// Dove sta ogni uscita sull'asse: gli album salgono quanto sono lunghi, i singoli scendono in colonna.
fn segni(d: &[Disco], (da, a): (f32, f32), (x0, x1): (f32, f32), base: f32, compatto: bool) -> Vec<Segno> {
    let x = |q: f32| x0 + 4. + (q - da) / (a - da) * (x1 - x0 - 8.);
    let (mut v, mut prima) = (vec![], f32::INFINITY);
    let mut colonne: Vec<(f32, Vec<usize>)> = vec![];
    for i in suoi(d) {
        let c = x(d[i].quando);
        if d[i].tipo == Tipo::Singolo {
            match colonne.last_mut().filter(|(k, _)| (c - k).abs() < 6.) {
                Some((_, l)) => l.push(i),
                None => colonne.push((c, vec![i])),
            }
        } else { // due uscite vicine si affiancano, la più recente resta al suo posto
            let c = c.min(prima - 9.).max(x0 + 4.);
            prima = c;
            let h = (10. + 2. * d[i].tracce as f32).min(if compatto { 32. } else { 44. });
            v.push(Segno { disco: i, r: Rect::from_min_max(pos2(c - 4., base - h), pos2(c + 4., base)) });
        }
    }
    for (c, l) in colonne {
        let passo = (if compatto { 18. } else { 28. } / l.len() as f32).min(7.);
        let h = (passo - 1.).clamp(1., 5.);
        for (n, i) in l.into_iter().enumerate() {
            v.push(Segno { disco: i, r: Rect::from_min_size(pos2(c - 2.5, base + 5. + passo * n as f32), vec2(5., h)) });
        }
    }
    v
}

/// Ogni quanti anni si scrive l'anno, perché non si tocchino.
fn passo_anni(anni: f32, largo: f32) -> i32 {
    [1, 2, 5, 10, 20].into_iter().find(|p| largo / anni.max(1.) * *p as f32 >= 44.).unwrap_or(50)
}

/// Sull'asse basta il titolo: edizioni e ospiti si leggono per intero sotto al nome.
fn breve(t: &str) -> &str {
    [" (", " ["].iter().filter_map(|c| t.find(c)).min().map_or(t, |i| &t[..i])
}

fn oggi() -> f32 {
    let g = crate::scatola::locale(nera::unix()).0;
    quando(&format!("{}-{}-{}", g / 10000, g / 100 % 100, g % 100)).unwrap_or(2026.)
}

/// Testo appoggiato su una linea di base precisa.
fn su_base(ui: &Ui, x: f32, y: f32, t: &str, f: FontId, c: Color32, w: f32) -> Rect {
    let mut j = egui::text::LayoutJob::simple_singleline(t.to_owned(), f, c);
    j.wrap = egui::text::TextWrapping::truncate_at_width(w.max(1.));
    let g = ui.painter().layout_job(j);
    let su = g.rows.first().and_then(|r| r.glyphs.first().map(|l| r.pos.y + l.pos.y)).unwrap_or(g.size().y);
    let r = Rect::from_min_size(pos2(x, y - su), g.size());
    ui.painter().galley(r.min, g, c);
    r
}

/// Le misure della pagina: tutto pende dal basso.
struct Campo { compatto: bool, x: f32, alto: f32, riga: f32, n: usize, simili: f32, nome: f32, leggi: f32, base: f32, anni: f32 }

impl Campo {
    fn nuovo(s: Rect, giu: f32, ci_sono_simili: bool) -> Self {
        let (w, h) = (s.width(), s.height());
        let compatto = w < 1000. || h < 660.;
        let c = |a: f32, b: f32| if compatto { b } else { a };
        let nome = h - c(260., 216.) + giu * c(90., 70.);
        let (simili, alto, riga) = (nome - c(100., 74.), c(84., 78.), c(38., 34.));
        let fondo = if ci_sono_simili { simili - 16. } else { simili + 14. };
        Self { compatto, x: (w * 0.55).round(), alto, riga, n: (((fondo - alto) / riga) as usize).clamp(4, 12), simili, nome, leggi: nome + 16., base: h - c(110., 94.), anni: h - c(64., 60.) }
    }
}

enum Tocco { Riga(usize, bool), Simile(usize), Disco(usize), Copia(Row), Riprova }

impl App {
    /// La pagina si vede: niente pannelli sopra, né scena a tutta finestra.
    pub(super) fn in_pagina(&self) -> bool {
        self.dove == Dove::Elenco && self.pagina.is_some() && !self.wide && !self.nudo
    }

    /* ---------- arrivarci ---------- */
    pub(super) fn apri_artista(&mut self, chi: Row, altri: Vec<Row>) { self.apri_pagina(Pagina::nuova(chi, altri, None)); }

    fn apri_pagina(&mut self, p: Pagina) {
        if p.chi.name.is_empty() { return; }
        if self.in_pagina() && self.pagina.as_ref().is_some_and(|q| !q.chi.id.is_empty() && q.chi.id == p.chi.id) { return; }
        // da artista a artista il percorso si allunga: è la strada fatta
        let padre = if self.in_pagina() { self.path.clone() } else { "~/artists".into() };
        self.spingi();
        self.vai(&padre, &p.chi.name);
        self.mostra_pagina(p);
    }

    fn mostra_pagina(&mut self, p: Pagina) {
        self.token += 1;
        self.show(vec![], false);
        self.pagina = Some(p);
        self.chiedi_volto();
        self.carica_artista();
    }

    /// Tornati indietro è tutto già al suo posto, senza rifare l'entrata.
    pub(super) fn torna_artista(&mut self) {
        let fa = Instant::now().checked_sub(Duration::from_secs(9)).unwrap_or_else(Instant::now);
        let Some(p) = &mut self.pagina else { return };
        p.aperta = fa;
        if p.dati.is_some() { p.arrivati = Some(fa); }
        self.chiedi_volto();
        if self.pagina.as_ref().is_some_and(|p| p.dati.is_none()) { self.carica_artista(); }
    }

    fn file_artista(&self, id: &str, tipo: &str) -> Option<PathBuf> {
        (!id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())).then(|| self.cartella.join(format!("{id}.{tipo}")))
    }

    fn chiedi_volto(&self) {
        let Some(p) = &self.pagina else { return };
        if p.ritratto.is_none() && !p.chi.art.is_empty() && !p.chi.id.is_empty() {
            self.scarica(Per::Volto, &p.chi.art, 640, self.file_artista(&p.chi.id, "jpg"));
        }
    }

    /// Prima dal disco, poi da Apple se manca o è di ieri.
    pub(super) fn carica_artista(&mut self) {
        let Some(p) = &mut self.pagina else { return };
        p.errore.clear();
        let (id, vuota) = (p.chi.id.clone(), p.dati.is_none());
        let file = self.file_artista(&id, "json");
        if vuota && let Some(v) = file.as_ref().and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice::<Value>(&b).ok()) { self.arriva_artista(&v); }
        let fresco = file.and_then(|f| f.metadata().ok()?.modified().ok()?.elapsed().ok()).is_some_and(|e| e < Duration::from_secs(86_400));
        let Some(p) = &self.pagina else { return };
        if p.dati.is_some() && fresco { return; }
        if !self.ready {
            self.attesa.retain(|a| !matches!(a, Attesa::Artista));
            return self.attesa.push(Attesa::Artista);
        }
        if !id.is_empty() { return self.ask(Want::Artista { id: id.clone() }, richiesta(&self.sf, &id)); }
        let Some(r) = p.origine.clone() else { return };
        let (tipo, sua) = (if r.song { "songs" } else { "albums" }, r.id.starts_with("i.") || r.id.starts_with("l."));
        let numero = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        let path = match [&r.play, &r.id].into_iter().find(|s| numero(s)) {
            Some(c) => format!("/v1/catalog/{}/{tipo}/{c}", self.sf),
            None if sua => format!("/v1/me/library/{tipo}/{}/catalog", r.id),
            None => return self.non_trovato(),
        };
        self.ask(Want::Autori, json!({"cmd": "api", "path": path, "params": {"include": "artists", "l": "en-GB"}}));
    }

    fn non_trovato(&mut self) {
        if let Some(p) = &mut self.pagina { p.errore = "apple music does not say who this is".into(); }
    }

    /// Di chi è la canzone da cui si è partiti.
    pub(super) fn arrivano_autori(&mut self, m: &Value) {
        let l = rows(&m["data"]["data"][0]["relationships"]["artists"]["data"]);
        let Some(p) = &mut self.pagina else { return };
        let nome = p.chi.name.to_lowercase();
        let Some(chi) = l.iter().find(|r| r.name.to_lowercase() == nome).or(l.first()).cloned() else { return self.non_trovato() };
        (p.chi, p.altri, p.origine) = (chi, l, None);
        self.rinomina();
        self.chiedi_volto();
        self.carica_artista();
    }

    fn rinomina(&mut self) {
        let Some(p) = &self.pagina else { return };
        self.path.truncate(self.capo);
        self.path.push_str(&p.chi.name);
    }

    pub(super) fn risposta_artista(&mut self, id: &str, m: &Value) {
        let qui = self.pagina.as_ref().is_some_and(|p| p.chi.id == id);
        if let Some(e) = m["error"].as_str() {
            self.say(format!("artist not read: {e}"));
            if qui && let Some(p) = &mut self.pagina && p.dati.is_none() { p.errore = format!("could not load: {e}"); }
            return;
        }
        let x = &m["data"]["data"][0];
        if let Some(f) = self.file_artista(id, "json") {
            let _ = std::fs::create_dir_all(&self.cartella);
            let _ = std::fs::write(&f, x.to_string());
            self.sfoltisci();
        }
        if qui { self.arriva_artista(x); }
    }

    /// Restano gli artisti visti più di recente.
    fn sfoltisci(&self) {
        let mut l: Vec<_> = std::fs::read_dir(&self.cartella).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json"))
            .filter_map(|p| Some((p.metadata().ok()?.modified().ok()?, p))).collect();
        l.sort();
        for (_, p) in l.iter().take(l.len().saturating_sub(TANTI)) {
            let _ = std::fs::remove_file(p);
            let _ = std::fs::remove_file(p.with_extension("jpg"));
        }
    }

    fn arriva_artista(&mut self, x: &Value) {
        let Some(a) = Artista::api(x) else { return self.non_trovato() };
        if self.cielo.g.stelle.is_empty() { self.semina_da_disco(); }
        let g = &self.cielo.g;
        let in_cielo = a.brani.iter().any(|r| g.trova(&r.play, &r.name, &r.sub).is_some());
        let stelle = if in_cielo { g.artisti.iter().find(|t| t.nome.to_lowercase() == a.nome.to_lowercase()).map_or(0, |t| t.n) } else { 0 };
        let ore = self.scatola.di(&a.nome, &a.brani);
        let Some(p) = &mut self.pagina else { return };
        let prima = p.dati.is_none();
        if a.foto.is_empty() { p.ritratto = Some(vec![]); }
        if a.foto != p.chi.art {
            // foto cambiata, o mai vista: quella sul disco non vale più
            if !prima { let _ = std::fs::remove_file(self.cartella.join(format!("{}.jpg", p.chi.id))); }
            p.chi.art.clone_from(&a.foto);
            if !a.foto.is_empty() { p.ritratto = None; }
        }
        let scelto = p.dischi().get(p.disco).map(|d| d.riga.id.clone());
        p.disco = scelto.and_then(|id| a.dischi.iter().position(|d| d.riga.id == id)).unwrap_or_else(|| suoi(&a.dischi).first().copied().unwrap_or(0));
        p.simile = p.simile.min(a.simili.len().saturating_sub(1));
        p.chi.name.clone_from(&a.nome);
        (p.ore, p.stelle) = (ore, stelle);
        p.errore.clear();
        let brani = a.brani.clone();
        if prima {
            p.arrivati = Some(Instant::now());
            if brani.is_empty() && !a.dischi.is_empty() { p.fuoco = Fuoco::Dischi; }
        }
        p.dati = Some(a);
        self.show(brani, !prima);
        self.rinomina();
        self.chiedi_volto();
    }

    /// Dal nome sotto a una canzone alla sua pagina.
    pub(super) fn artista_di(&mut self, r: Row) {
        if r.artista() { return self.apri_artista(r, vec![]); }
        if r.ty.contains("playlist") || r.sub.is_empty() {
            self.lampo = Some((Instant::now(), if r.sub.is_empty() { "no artist here" } else { "a playlist has no single artist" }.into(), false));
            return;
        }
        let in_ascolto = r.id == self.now.id || !r.play.is_empty() && r.play == self.now.play;
        if in_ascolto && let Some(primo) = self.autori.first().cloned() { return self.apri_artista(primo, self.autori.clone()); }
        let chi = Row { ty: "artists".into(), name: principale(&r.sub).to_owned(), ..Row::default() };
        self.apri_pagina(Pagina::nuova(chi, vec![], Some(r)));
    }

    pub(super) fn artista_in_ascolto(&mut self) {
        if self.now.name.is_empty() { return self.say("nothing playing"); }
        self.artista_di(self.now.clone());
    }

    /// «a»: la riga scelta, la stella sotto il puntatore, oppure chi suona. Sulla pagina passa agli altri che firmano la canzone.
    pub(super) fn artista_qui(&mut self) {
        if self.in_pagina() {
            let Some(p) = &self.pagina else { return };
            let Some(i) = p.altri.iter().position(|r| r.id == p.chi.id).filter(|_| p.altri.len() > 1) else { return };
            let (altri, chi) = (p.altri.clone(), p.altri[(i + 1) % p.altri.len()].clone());
            self.path.truncate(self.capo);
            self.path.push_str(&chi.name);
            return self.mostra_pagina(Pagina::nuova(chi, altri, None));
        }
        let riga = match self.dove {
            Dove::Galassia => self.cielo.sopra.map(|i| self.cielo.g.stelle[i].riga.clone()),
            Dove::Elenco if !self.wide => self.rows.get(self.sel).cloned(),
            _ => None,
        };
        match riga { Some(r) => self.artista_di(r), None => self.artista_in_ascolto() }
    }

    pub(super) fn cerca_artista(&mut self, nome: String) {
        if !self.ready {
            self.attesa.push(Attesa::Nome(nome));
            return self.say("searching as soon as the player connects");
        }
        self.token += 1;
        let v = json!({"cmd": "api", "path": format!("/v1/catalog/{}/search", self.sf), "params": {"term": nome, "types": "artists", "limit": 5}});
        self.ask(Want::Nome(nome), v);
    }

    pub(super) fn trovato_artista(&mut self, nome: &str, l: Vec<Row>) {
        // Apple risponde sempre qualcosa: si apre solo se è davvero quel nome
        match pertinenti(l, nome).into_iter().next() {
            Some(r) => self.apri_artista(r, vec![]),
            None => self.say(format!("no artist called “{}”", nome.trim())),
        }
    }

    /// Dalla pagina alla galassia: la vista va sulle sue canzoni.
    pub(super) fn vola_dall_artista(&mut self) {
        if let Some(n) = self.pagina.as_ref().map(|p| p.chi.name.to_lowercase()) { self.vola_su(&n); }
    }

    /* ---------- tasti ---------- */
    pub(super) fn passo_pagina(&mut self, n: isize) {
        let Some(p) = &mut self.pagina else { return };
        let (zone, ultimo) = (p.zone(), p.mostrati.min(self.rows.len()).saturating_sub(1));
        if n.unsigned_abs() > 10 { // g e G
            (p.fuoco, self.sel) = if n < 0 { (Fuoco::Brani, 0) } else { (zone[zone.len() - 1], self.sel) };
            return;
        }
        if p.fuoco == Fuoco::Brani && !self.rows.is_empty() {
            let bordo = if n < 0 { self.sel == 0 } else { self.sel >= ultimo };
            if !bordo { self.sel = self.sel.saturating_add_signed(n).min(ultimo); return; }
        }
        let i = zone.iter().position(|z| *z == p.fuoco).unwrap_or(0);
        p.fuoco = zone[(i + zone.len()).saturating_add_signed(n.signum()) % zone.len()];
        if p.fuoco == Fuoco::Brani { self.sel = if n < 0 { ultimo } else { 0 }; }
    }

    /// Freccia di lato: tra i nomi e sull'asse sceglie, sulle canzoni resta il salto di dieci secondi.
    pub(super) fn di_lato(&mut self, d: isize) -> bool {
        let Some(p) = &mut self.pagina else { return false };
        match p.fuoco {
            Fuoco::Brani => return false,
            Fuoco::Simili => p.simile = p.simile.saturating_add_signed(d).min(p.simili().len().saturating_sub(1)),
            Fuoco::Dischi => { // l'elenco va dal più recente: a sinistra si torna indietro nel tempo
                let l = suoi(p.dischi());
                let i = l.iter().position(|i| *i == p.disco).unwrap_or(0);
                if let Some(n) = l.get(i.saturating_add_signed(-d)) { p.disco = *n; }
            }
        }
        true
    }

    /// true se l'invio è già servito; sulle canzoni ci pensa l'elenco.
    pub(super) fn invio_pagina(&mut self) -> bool {
        let Some(p) = &self.pagina else { return false };
        let r = match p.fuoco {
            Fuoco::Brani if p.dati.is_none() && !p.errore.is_empty() => { self.carica_artista(); return true; }
            Fuoco::Brani => return false,
            Fuoco::Simili => p.simili().get(p.simile).cloned(),
            Fuoco::Dischi => p.dischi().get(p.disco).map(|d| d.riga.clone()),
        };
        if let Some(r) = r { self.open(r); }
        true
    }

    pub(super) fn stato_pagina(&self) -> Value {
        let Some(p) = &self.pagina else { return Value::Null };
        json!({"nome": p.chi.name, "id": p.chi.id, "si_vede": self.in_pagina(), "pronta": p.dati.is_some(), "brani": p.dati.as_ref().map_or(0, |d| d.brani.len()), "dischi": p.dischi().len(), "simili": p.simili().len(),
            "fuoco": format!("{:?}", p.fuoco), "simile": p.simili().get(p.simile).map(|r| &r.name), "disco": p.dischi().get(p.disco).map(|d| (&d.riga.name, &d.data)), "altri": p.altri.len(),
            "volto": p.ritratto.as_ref().map(|v| !v.is_empty()), "ore": p.ore, "stelle": p.stelle, "errore": p.errore, "strada": self.trail.len()})
    }

    /* ---------- disegno ---------- */
    /// Dove sta il volto: un quadrato alto come la finestra che esce dal bordo sinistro.
    pub(super) fn posto_volto(s: Rect) -> Rect {
        let lato = s.height().min(s.width() * 0.66);
        Rect::from_min_size(pos2(-0.085 * lato, 0.), Vec2::splat(lato))
    }

    /// La parte del volto che si vede davvero: lì valgono mirino, onda e volume.
    pub(super) fn zona_volto(s: Rect) -> Rect {
        let c = Campo::nuovo(s, 0., true);
        Rect::from_min_max(pos2(0., 84.), pos2(s.width() * 0.52, c.nome - 96.))
    }

    pub(super) fn lastre_pagina(&self, ui: &Ui, s: Rect) {
        let (c, a) = (Campo::nuovo(s, self.scesa(ui), true), self.vetroso * liscio(self.volto));
        self.lastra(ui.painter(), Rect::from_min_max(pos2(c.x - 16., 72.), pos2(s.right() - 16., c.simili + 20.)), 28., Pasta::Pannello, a, 0.);
        self.lastra(ui.painter(), Rect::from_min_max(pos2(18., c.leggi - 6.), pos2(s.right() - 18., s.bottom() - 10.)), 28., Pasta::Pannello, a, 0.);
    }

    /// 1 se non c'è nessun disco: senza l'asse il nome scende.
    fn scesa(&self, ui: &Ui) -> f32 {
        let vuoto = self.pagina.as_ref().is_some_and(|p| p.dati.as_ref().is_some_and(|d| d.dischi.is_empty()));
        ui.ctx().animate_bool_with_time(ui.scope_id().with("senza dischi"), vuoto, if self.still { 0. } else { 0.3 })
    }

    pub(super) fn pagina_artista(&mut self, ui: &mut Ui, s: Rect) {
        let giu = self.scesa(ui);
        let Some(mut p) = self.pagina.take() else { return };
        let tocco = self.disegna_pagina(ui, s, giu, &mut p);
        self.pagina = Some(p);
        self.filo(ui, s);
        match tocco {
            Some(Tocco::Riga(i, suona)) => {
                self.sel = i;
                if let Some(p) = &mut self.pagina { p.fuoco = Fuoco::Brani; }
                if suona { self.enter(); }
            }
            Some(Tocco::Simile(i) | Tocco::Disco(i)) => {
                let Some(p) = &mut self.pagina else { return };
                if matches!(tocco, Some(Tocco::Simile(_))) { (p.fuoco, p.simile) = (Fuoco::Simili, i); } else { (p.fuoco, p.disco) = (Fuoco::Dischi, i); }
                self.invio_pagina();
            }
            Some(Tocco::Copia(r)) => self.condividi(Some(r)),
            Some(Tocco::Riprova) => self.carica_artista(),
            None => {}
        }
    }

    fn disegna_pagina(&mut self, ui: &mut Ui, s: Rect, giu: f32, p: &mut Pagina) -> Option<Tocco> {
        let c = Campo::nuovo(s, giu, p.dati.is_none() || !p.simili().is_empty());
        let (x0, x1, vetro) = (40., s.right() - 40., self.vetro());
        let da = p.aperta.elapsed().as_secs_f32();
        let t = if self.still { 9. } else { p.arrivati.map_or(0., |a| a.elapsed().as_secs_f32()) };
        let mut tocco = None;
        p.mostrati = c.n;

        // percorso: la strada fatta fin qui
        ui.painter().rect_filled(Rect::from_center_size(pos2(x0 + 4.5, if c.compatto { 58. } else { 62. }), vec2(9., 9.)), if vetro { 5 } else { 0 }, if self.ready { acc() } else { acc().gamma_multiply(0.35) });
        let mut strada = self.path[..self.capo.min(self.path.len())].to_owned();
        let largo = |t: &str| ui.painter().layout_no_wrap(t.to_owned(), font("mono", 15.), acc()).size().x;
        let mut resto = strada.as_str();
        while largo(resto) > s.width() * 0.46 && let Some((_, dopo)) = resto.split_once('/') { resto = dopo; }
        if resto.len() < strada.len() { strada = format!("../{resto}"); }
        line(ui, pos2(x0 + 20., if c.compatto { 58. } else { 62. }), Align2::LEFT_CENTER, &strada, font("mono", 15.), acc(), s.width() * 0.5);

        // canzoni
        let col = Rect::from_min_max(pos2(c.x, c.alto), pos2(s.right() - 24., c.alto + c.riga * c.n as f32));
        if self.rows.is_empty() {
            let (testo, sotto) = if !p.errore.is_empty() { (p.errore.as_str(), "enter to retry") } else if p.dati.is_some() { ("no songs here", "") } else if self.ready { ("reading apple music", "") } else { ("connecting to apple music", "") };
            line(ui, col.min + vec2(14., 12.), Align2::LEFT_TOP, testo, font("mono", 13.), dim(), col.width() - 28.);
            if !sotto.is_empty() && self.parola(ui, col.min + vec2(14., 46.), sotto, true).1 { tocco = Some(Tocco::Riprova); }
        }
        for (i, d) in self.rows.iter().take(c.n).enumerate() {
            let rr = Rect::from_min_size(col.min + vec2(0., c.riga * i as f32), vec2(col.width(), c.riga));
            let resp = ui.interact(rr, ui.scope_id().with(("canzone", i)), Sense::click());
            let secondo = if d.sub == p.chi.name { "" } else { d.sub.as_str() };
            self.riga(ui, rr, d, &Aspetto { n: i, scelta: p.fuoco == Fuoco::Brani && i == self.sel, sopra: resp.hovered(), k: (t - 0.028 * i as f32) / 0.32, secondo, mini: None, stretta: true });
            if resp.double_clicked() { tocco = Some(Tocco::Riga(i, true)); } else if resp.clicked() { tocco = Some(Tocco::Riga(i, false)); }
            if resp.secondary_clicked() { tocco = Some(Tocco::Copia(d.clone())); }
        }

        // artisti vicini: si salta da uno all'altro
        if !p.simili().is_empty() {
            let f = font("testo", 15.);
            let e = line(ui, pos2(c.x + 14., c.simili), Align2::LEFT_CENTER, "similar", font("testo", 14.), dim().gamma_multiply(0.7), 80.);
            let (inizio, fine) = (e.right() + 20., s.right() - 34.);
            let nomi: Vec<_> = p.simili().iter().map(|r| ui.painter().layout_no_wrap(self.strappo(&r.name, (t - 0.2) / 0.3), f.clone(), Color32::PLACEHOLDER)).collect();
            p.primo = p.primo.min(p.simile);
            while p.primo < p.simile && inizio + nomi[p.primo..=p.simile].iter().map(|g| g.size().x + 20.).sum::<f32>() - 20. > fine { p.primo += 1; }
            let mut x = inizio;
            for (i, g) in nomi.into_iter().enumerate().skip(p.primo) {
                let r = Rect::from_min_size(pos2(x, c.simili - g.size().y / 2.), g.size());
                if r.right() > fine { break; }
                let resp = ui.interact(r.expand2(vec2(10., 7.)), ui.scope_id().with(("simile", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                let scelto = p.fuoco == Fuoco::Simili && i == p.simile;
                if scelto { ui.painter().rect_filled(self.scivola(ui, "simili", Rect::from_min_max(pos2(r.left(), r.bottom() + 1.), pos2(r.right(), r.bottom() + 3.))), 0, acc()); }
                ui.painter().galley(r.min, g, if scelto || resp.hovered() { fg() } else { dim() });
                if resp.clicked() { tocco = Some(Tocco::Simile(i)); }
                x = r.right() + 20.;
            }
        }

        // il nome, grande quanto ci sta
        let senza_volto = p.ritratto.as_ref().is_some_and(Vec::is_empty);
        let misura = |b: f32, w: f32| b * (w / ui.painter().layout_no_wrap(p.chi.name.clone(), font("titolo", b), fg()).size().x.max(1.)).min(1.);
        let mut corpo = misura(if c.compatto { 68. } else { 104. }, x1 - x0).max(40.);
        if senza_volto { corpo = corpo.max(misura(150., c.x - x0 - 30.)); }
        su_base(ui, x0, c.nome, &self.strappo(&p.chi.name, (da - 0.06) / 0.37), font("titolo", corpo), fg(), x1 - x0);

        let visto = self.asse(ui, s, &c, p, t, &mut tocco);
        self.lettura(ui, &c, (x0, x1), p, t, visto);
        tocco
    }

    /// La carriera su una linea: ogni uscita al suo giorno. Restituisce il disco da leggere.
    fn asse(&self, ui: &Ui, s: Rect, c: &Campo, p: &Pagina, t: f32, tocco: &mut Option<Tocco>) -> Option<usize> {
        let (x0, x1, vetro) = (40., s.right() - 40., self.vetro());
        let d = p.dischi();
        let (primo, ultimo) = p.dati.as_ref()?.arco()?;
        let (inizio, ora) = (primo.floor(), oggi());
        let fine = ultimo.max(ora).max(inizio + 1.);
        let x = |q: f32| x0 + 4. + (q - inizio) / (fine - inizio) * (x1 - x0 - 8.);
        let segni = segni(d, (inizio, fine), (x0, x1), c.base, c.compatto);
        // si disegna da sinistra: la carriera si scrive in ordine
        let testa = x0 + (x1 - x0 + 60.) * liscio((t - 0.12) / 0.5);
        let g = ui.painter();
        g.hline(x0..=testa.min(x1), c.base + 0.5, egui::Stroke::new(1., fg().gamma_multiply(0.22)));
        let passo = passo_anni(fine - inizio, x1 - x0);
        let mut anno = inizio as i32;
        while anno as f32 <= fine {
            let q = x(anno as f32);
            if (anno % passo == 0 || passo == 1) && q <= testa && q < x1 - 8. {
                g.text(pos2(q.max(x0 + 14.), c.anni), Align2::CENTER_CENTER, anno, font("mono", 11.), dim().gamma_multiply(0.8));
            }
            anno += 1;
        }
        if x(ora) <= testa { g.rect_filled(Rect::from_center_size(pos2(x(ora), c.base), vec2(2., 12.)), 0, caldo()); }

        let zona = Rect::from_min_max(pos2(x0 - 10., c.base - if c.compatto { 40. } else { 62. }), pos2(x1 + 10., c.anni - 8.));
        let resp = ui.interact(zona, ui.scope_id().with("asse"), Sense::click());
        let sopra = resp.hover_pos().and_then(|q| segni.iter().map(|s| (s.r.distance_to_pos(q), s.disco)).filter(|(l, _)| *l < 14.).min_by(|a, b| a.0.total_cmp(&b.0))).map(|(_, i)| i);
        let scelto = sopra.or((p.fuoco == Fuoco::Dischi).then_some(p.disco));
        for q in &segni {
            let (disco, m) = (&d[q.disco], q.r.center().x);
            let k = ((testa - m) / 60.).clamp(0., 1.);
            if k <= 0. { continue; }
            let r = if disco.tipo == Tipo::Singolo { q.r } else { q.r.with_min_y(q.r.bottom() - q.r.height() * liscio(k)) };
            let col = if vetro { bianco(0.85) } else { rampa(0.18 + 0.62 * (disco.quando - inizio) / (fine - inizio)) };
            if scelto == Some(q.disco) {
                if !vetro { alone(g, r, 2, 18, caldo().gamma_multiply(0.9)); }
                g.rect_filled(r.expand(1.), 0, if vetro { acc() } else { fg() });
            } else if disco.tipo == Tipo::Vivo {
                g.rect_stroke(r, 0, egui::Stroke::new(1., col), egui::StrokeKind::Inside);
            } else {
                g.rect_filled(r, 0, if disco.tipo == Tipo::Singolo { col.gamma_multiply(0.8) } else { col });
            }
        }
        // i titoli degli album, dal più recente, solo dove non toccano altro
        let barre: Vec<&Segno> = segni.iter().filter(|q| d[q.disco].tipo != Tipo::Singolo).collect();
        let mut presi: Vec<Rect> = vec![];
        for q in &barre {
            let mut j = egui::text::LayoutJob::simple_singleline(breve(&d[q.disco].riga.name).to_owned(), font("testo", 12.5), Color32::PLACEHOLDER);
            j.wrap = egui::text::TextWrapping::truncate_at_width(140.);
            let l = g.layout_job(j);
            let a = (q.r.center().x - l.size().x / 2.).clamp(x0, x1 - l.size().x);
            let r = Rect::from_min_size(pos2(a, q.r.top() - 3. - l.size().y), l.size());
            if presi.iter().any(|b| b.expand2(vec2(10., 1.)).intersects(r)) || barre.iter().any(|b| b.disco != q.disco && b.r.expand2(vec2(3., 0.)).intersects(r)) { continue; }
            presi.push(r);
            let col = if scelto == Some(q.disco) { fg() } else { dim() };
            g.galley(r.min, l, col.gamma_multiply(((testa - q.r.center().x) / 60.).clamp(0., 1.)));
        }
        if let Some(i) = sopra {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            if resp.clicked() { *tocco = Some(Tocco::Disco(i)); }
            if resp.secondary_clicked() { *tocco = Some(Tocco::Copia(d[i].riga.clone())); }
        }
        scelto
    }

    /// Sotto al nome: chi è, oppure il disco che si sta guardando. A destra quello che sa solo questo computer.
    fn lettura(&mut self, ui: &Ui, c: &Campo, (x0, x1): (f32, f32), p: &mut Pagina, t: f32, visto: Option<usize>) {
        let (y1, y2) = if c.compatto { (c.leggi + 11., c.leggi + 33.) } else { (c.leggi + 14., c.leggi + 40.) };
        let a = ((t - 0.15) / 0.25).clamp(0., 1.);
        let f = font("testo", 15.);
        let mut destra = x1;
        let mut miei: Vec<String> = vec![];
        if let Some(s) = p.ore.filter(|s| *s >= 60.) { miei.push(format!("{} listened", nera::durata(s))); }
        if p.stelle > 0 { miei.push(format!("{} in your galaxy", p.stelle)); }
        if !c.compatto || visto.is_some() {
            for m in miei.iter().rev() { destra = line(ui, pos2(destra, y1), Align2::RIGHT_CENTER, m, f.clone(), caldo().gamma_multiply(a), 320.).left() - 22.; }
        }
        if visto != p.visto.map(|v| v.0) { p.visto = visto.map(|i| (i, Instant::now())); }
        if let Some((i, da)) = p.visto && let Some(d) = p.dischi().get(i).cloned() {
            let (lato, da) = (if c.compatto { 44. } else { 56. }, da.elapsed().as_secs_f32());
            let q = Rect::from_min_size(pos2(x0, c.leggi - 1.), Vec2::splat(lato));
            ui.painter().rect_filled(q, if self.vetro() { 8 } else { 0 }, fg().gamma_multiply(0.06));
            // la copertina si chiede solo se ci si ferma: scorrendo in fretta non parte niente
            if da > 0.15 {
                if let Some(id) = self.mini(&d.riga.art) { ui.painter().image(id, q, Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)), Color32::WHITE); }
            } else { ui.ctx().request_repaint_after(Duration::from_secs_f32(0.16 - da)); }
            if da < 0.2 && !self.still { ui.ctx().request_repaint_after(self.passo()); }
            line(ui, pos2(x0 + lato + 14., y1), Align2::LEFT_CENTER, &self.strappo(&d.riga.name, da / 0.2), font("testo", 17.), fg(), destra - x0 - lato - 34.);
            let tracce = match d.tracce { 0 => String::new(), 1 => "   1 track".into(), n => format!("   {n} tracks") };
            line(ui, pos2(x0 + lato + 14., y2), Align2::LEFT_CENTER, &format!("{}{tracce}   {}", d.data, d.etichetta), font("mono", 12.), dim(), destra - x0 - lato - 34.);
            return;
        }
        let Some(d) = &p.dati else { return };
        let nato = if d.anno.is_empty() || c.compatto { String::new() } else { format!("{} {}", if d.gruppo { "formed" } else { "born" }, d.anno) };
        let mut x = x0;
        for v in [&d.genere, &d.luogo, &nato] {
            if !v.is_empty() { x = line(ui, pos2(x, y1), Align2::LEFT_CENTER, v, f.clone(), dim().gamma_multiply(a), destra - x).right() + 22.; }
        }
        if c.compatto {
            let mut x = x0;
            for m in &miei { x = line(ui, pos2(x, y2), Align2::LEFT_CENTER, m, f.clone(), caldo().gamma_multiply(a), x1 - x).right() + 22.; }
        } else if !d.bio.is_empty() {
            let r = line(ui, pos2(x0, y2), Align2::LEFT_CENTER, &d.bio.replace('\n', " "), f, dim().gamma_multiply(0.85 * a), 700.);
            ui.interact(r, ui.scope_id().with("bio"), Sense::hover()).on_hover_text(&d.bio);
        }
    }

    /// Il lettore ridotto a un filo in fondo alla pagina.
    fn filo(&mut self, ui: &mut Ui, s: Rect) {
        let (x0, x1, y) = (40., s.right() - 40., s.bottom() - 26.);
        let track = Rect::from_min_max(pos2(x0, s.bottom() - 49.), pos2(x1, s.bottom() - 47.));
        let resp = ui.interact(track.expand2(vec2(0., 7.)), ui.scope_id().with("filo"), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::PointingHand);
        if let Some(q) = resp.interact_pointer_pos() { self.seeking = Some(((q.x - x0) / track.width()).clamp(0., 1.)); }
        let k = self.seeking.unwrap_or(if self.dur > 0. { (self.pos / self.dur) as f32 } else { 0. }).clamp(0., 1.);
        if self.seeking.is_some() && (resp.drag_stopped() || resp.clicked()) {
            self.seeking = None;
            self.seek(f64::from(k) * self.dur);
        }
        let su = if resp.hovered() || resp.dragged() { 1. } else { 0. };
        let (tr, qui) = (track.expand2(vec2(0., su)), x0 + track.width() * k);
        ui.painter().rect_filled(tr, 0, fg().gamma_multiply(0.14));
        if self.vetro() { ui.painter().rect_filled(tr.with_max_x(qui), 0, bianco(0.9)); } else { sfuma(ui.painter(), tr.with_max_x(qui), &[pieno(), medio(), caldo()]); }
        let tri = |c: Pos2, l: f32, col| egui::Shape::convex_polygon(vec![c + vec2(-l, -l.abs() * 1.15), c + vec2(l, 0.), c + vec2(-l, l.abs() * 1.15)], col, egui::Stroke::NONE);
        for (x, tasto, verso) in [(x0 + 6., "p", -1.), (x0 + 38., " ", 0.), (x0 + 70., "n", 1.)] {
            let m = pos2(x, y);
            let (hit, c) = self.button(ui, Rect::from_center_size(m, Vec2::splat(28.)), tasto, if tasto == " " { "space" } else { tasto });
            if verso != 0. {
                ui.painter().add(tri(m, 5. * verso, c));
                ui.painter().rect_filled(Rect::from_center_size(m + vec2(6.5 * verso, 0.), vec2(2., 11.)), 0, c);
            } else if self.playing {
                for dx in [-3.5, 3.5] { ui.painter().rect_filled(Rect::from_center_size(m + vec2(dx, 0.), vec2(3.5, 13.)), 0, if c == acc() { c } else { fg() }); }
            } else { ui.painter().add(tri(m + vec2(1., 0.), 6.5, if c == acc() { c } else { fg() })); }
            if hit { self.key(tasto); }
        }
        let ora = line(ui, pos2(x1, y), Align2::RIGHT_CENTER, &format!("{} / {}", tempo(f64::from(k) * self.dur), tempo(self.dur)), font("mono", 12.), dim(), 140.);
        let nome = if self.now.name.is_empty() { "nothing playing".into() } else { self.decoded(&self.now.name) };
        let t = line(ui, pos2(x0 + 106., y), Align2::LEFT_CENTER, &nome, font("testo", 15.), fg(), (ora.left() - x0 - 130.) * 0.6);
        line(ui, pos2(t.right() + 12., y), Align2::LEFT_CENTER, &self.now.sub, font("testo", 14.), dim(), ora.left() - t.right() - 36.);
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    fn disco(tipo: Tipo, quando: f32, tracce: u32) -> Disco {
        Disco { riga: Row { id: format!("{quando}{tracce}"), ..Row::default() }, tipo, data: String::new(), quando, tracce, etichetta: String::new() }
    }

    #[test]
    fn un_segno_per_uscita_senza_accavallarsi() {
        let mut d: Vec<Disco> = (0..80).map(|i| disco(Tipo::Album, 2020. - i as f32 * 0.05, i)).collect();
        d.extend((0..100).map(|i| disco(Tipo::Singolo, 2019. - i as f32 * 0.001, 1)));
        for (x1, compatto) in [(1140., false), (780., true)] {
            let s = segni(&d, (2016., 2021.), (40., x1), 650., compatto);
            assert_eq!(s.len(), 180);
            assert!(s.iter().all(|q| q.r.left() >= 39. && q.r.right() <= x1 + 1. && q.r.bottom() <= 650. + 34. && q.r.top() >= 650. - 44.));
            let barre: Vec<_> = s.iter().filter(|q| d[q.disco].tipo == Tipo::Album && q.r.left() > 41.).collect();
            assert!(barre.windows(2).all(|w| w[1].r.right() <= w[0].r.left() + 0.01));
        }
    }

    #[test]
    fn gli_ospiti_solo_se_non_c_e_altro() {
        let d = [disco(Tipo::Album, 2010., 9), disco(Tipo::Ospite, 2001., 9)];
        assert_eq!((suoi(&d), suoi(&d[1..])), (vec![0], vec![0]));
        assert_eq!(segni(&d[1..], (2001., 2026.), (40., 1140.), 650., false).len(), 1);
    }

    #[test]
    fn titoli_corti_sull_asse() {
        assert_eq!((breve("Homework (25th Anniversary Edition)"), breve("(What's the Story) Morning Glory?"), breve("23 6451"), breve("È [Live]")), ("Homework", "(What's the Story) Morning Glory?", "23 6451", "È"));
    }

    #[test]
    fn anni_leggibili() {
        assert_eq!((passo_anni(1., 1100.), passo_anni(25., 1100.), passo_anni(60., 1100.), passo_anni(60., 700.)), (1, 1, 5, 5));
        assert!((2026. ..2100.).contains(&oggi()));
    }

    #[test]
    fn la_pagina_ci_sta_nella_finestra_piccola() {
        for (w, h) in [(1180., 760.), (820., 560.), (1920., 1080.)] {
            let c = Campo::nuovo(Rect::from_min_size(Pos2::ZERO, vec2(w, h)), 0., true);
            assert!(c.alto + c.riga * c.n as f32 <= c.simili - 8., "{w}x{h}: canzoni sopra ai simili");
            assert!(c.simili < c.nome - 60. && c.leggi + 50. < c.base && c.base + 28. < c.anni + 1. && c.anni < h - 50., "{w}x{h}");
        }
    }
}
