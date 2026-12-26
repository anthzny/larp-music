//! L'artista: quello che Apple ne sa, in una richiesta sola.
use crate::dati::{Row, rows};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tipo { Album, Singolo, Vivo, Ospite }

#[derive(Clone)]
pub struct Disco {
    pub riga: Row,
    pub tipo: Tipo,
    pub data: String, // AAAA-MM-GG, a volte solo l'anno
    pub quando: f32,  // anno con la virgola: 2013,37
    pub tracce: u32,
    pub etichetta: String,
}

#[derive(Clone, Default)]
pub struct Artista {
    pub nome: String,
    pub foto: String,
    pub genere: String,
    pub anno: String, // nascita o formazione
    pub luogo: String,
    pub gruppo: bool,
    pub bio: String,
    pub brani: Vec<Row>,
    pub dischi: Vec<Disco>, // dal più recente
    pub simili: Vec<Row>,
}

const VISTE: [(&str, Tipo); 4] = [("full-albums", Tipo::Album), ("live-albums", Tipo::Vivo), ("singles", Tipo::Singolo), ("appears-on-albums", Tipo::Ospite)];

/// Una richiesta porta tutta la pagina.
pub fn richiesta(sf: &str, id: &str) -> Value {
    json!({"cmd": "api", "path": format!("/v1/catalog/{sf}/artists/{id}"), "params": {
        "views": "top-songs,full-albums,singles,live-albums,appears-on-albums,similar-artists",
        "extend": "artistBio,bornOrFormed,origin,isGroup", "l": "en-GB",
        "limit[artists:top-songs]": 20, "limit[artists:full-albums]": 100, "limit[artists:singles]": 100, "limit[artists:similar-artists]": 20,
    }})
}

/// L'anno con la virgola; None se la data non si capisce.
pub fn quando(d: &str) -> Option<f32> {
    let mut p = d.split('-').map(|x| x.parse::<f32>().ok());
    let anno = p.next()??;
    let (m, g) = (p.next().flatten().unwrap_or(1.), p.next().flatten().unwrap_or(1.));
    (1000. ..3000.).contains(&anno).then(|| anno + ((m - 1.) * 30.44 + g - 1.) / 366.)
}

/// Apple scrive «17 marzo 2001» nella lingua del paese: resta solo l'anno.
fn anno(t: &str) -> String {
    t.split(|c: char| !c.is_ascii_digit()).find(|p| p.len() == 4).unwrap_or("").to_owned()
}

/// Lo stesso nome, o uno scritto con un refuso: una lettera sbagliata ogni quattro. Tutto in minuscolo.
fn somiglia(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let tollera = a.len().min(b.len()) / 4;
    if a.len().abs_diff(b.len()) > tollera { return false; }
    let mut riga: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut sopra = std::mem::replace(&mut riga[0], i + 1);
        for (j, y) in b.iter().enumerate() {
            let v = (sopra + usize::from(x != y)).min(riga[j] + 1).min(riga[j + 1] + 1);
            sopra = std::mem::replace(&mut riga[j + 1], v);
        }
    }
    riga[b.len()] <= tollera
}

/// Gli artisti che c'entrano con la ricerca, al massimo tre: prima chi si chiama proprio così.
pub fn pertinenti(mut l: Vec<Row>, cercato: &str) -> Vec<Row> {
    let c = cercato.trim().to_lowercase();
    l.retain(|r| { let n = r.name.to_lowercase(); !n.is_empty() && (n.contains(&c) || c.contains(&n) || somiglia(&n, &c)) });
    l.sort_by_key(|r| r.name.to_lowercase() != c);
    l.truncate(3);
    l
}

/// Titoli senza la coda che Apple aggiunge a singoli ed EP.
fn titolo(t: &str) -> &str {
    [" - Single", " - EP"].iter().find_map(|c| t.strip_suffix(c)).unwrap_or(t)
}

impl Artista {
    pub fn api(x: &Value) -> Option<Self> {
        let (a, v) = (&x["attributes"], &x["views"]);
        let s = |v: &Value| v.as_str().unwrap_or("").trim().to_owned();
        let nome = s(&a["name"]);
        if nome.is_empty() { return None; }
        let mut dischi: Vec<Disco> = vec![];
        for (vista, tipo) in VISTE {
            for d in v[vista]["data"].as_array().into_iter().flatten() {
                let (a, mut riga) = (&d["attributes"], Row::api(d));
                riga.name = titolo(&riga.name).to_owned();
                let data = s(&a["releaseDate"]);
                // la stessa uscita torna più volte: esplicita e pulita, album e singolo
                if dischi.iter().any(|x| x.riga.id == riga.id || x.riga.name == riga.name && x.data == data) { continue; }
                let Some(quando) = quando(&data) else { continue };
                dischi.push(Disco { riga, tipo, data, quando, tracce: a["trackCount"].as_u64().unwrap_or(0) as u32, etichetta: s(&a["recordLabel"]) });
            }
        }
        dischi.sort_by(|a, b| b.quando.total_cmp(&a.quando));
        Some(Self {
            nome, foto: s(&a["artwork"]["url"]), genere: s(&a["genreNames"][0]), anno: anno(&s(&a["bornOrFormed"])), luogo: s(&a["origin"]),
            gruppo: a["isGroup"] == true, bio: s(&a["artistBio"]), brani: rows(&v["top-songs"]["data"]), dischi, simili: rows(&v["similar-artists"]["data"]),
        })
    }

    /// Primo e ultimo anno del catalogo: i dischi dove è solo ospite non contano, se ce ne sono di suoi.
    pub fn arco(&self) -> Option<(f32, f32)> {
        let suoi = self.dischi.iter().any(|d| d.tipo != Tipo::Ospite);
        let q = || self.dischi.iter().filter(|d| !suoi || d.tipo != Tipo::Ospite).map(|d| d.quando);
        Some((q().reduce(f32::min)?, q().reduce(f32::max)?))
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    fn disco(id: &str, nome: &str, data: &str) -> Value {
        json!({"id": id, "type": "albums", "attributes": {"name": nome, "releaseDate": data, "trackCount": 3, "recordLabel": "L"}})
    }

    #[test]
    fn dalla_risposta_di_apple() {
        let a = Artista::api(&json!({"id": "1", "type": "artists", "attributes": {"name": "Uno", "bornOrFormed": "17 marzo 2001", "origin": "Italy", "genreNames": ["Pop"], "artwork": {"url": "u"}},
            "views": {
                "full-albums": {"data": [disco("a", "Vecchio", "1973"), disco("b", "Futuro", "2027-01-22"), disco("x", "Senza data", "")]},
                "singles": {"data": [disco("c", "Nuovo - Single", "2020-07-01"), disco("a", "Vecchio", "1973")]},
                "appears-on-albums": {"data": [disco("d", "Ospite", "1950-01-01")]},
                "top-songs": {"data": [{"id": "9", "type": "songs", "attributes": {"name": "Brano", "playParams": {"id": "9"}}}]},
                "similar-artists": {"data": [{"id": "2", "type": "artists", "attributes": {"name": "Due"}}]},
            }})).unwrap();
        assert_eq!(a.dischi.iter().map(|d| d.riga.id.as_str()).collect::<String>(), "bcad"); // dal più recente, senza doppioni né dischi senza data
        assert_eq!((a.dischi[1].riga.name.as_str(), a.dischi[1].tipo), ("Nuovo", Tipo::Singolo));
        assert_eq!((a.anno.as_str(), a.luogo.as_str(), a.brani.len(), a.simili[0].name.as_str()), ("2001", "Italy", 1, "Due"));
        let (da, fino) = a.arco().unwrap();
        assert!(da == 1973. && (2027. ..2027.1).contains(&fino), "{da} {fino}");
    }

    #[test]
    fn refusi_si_nomi_a_caso_no() {
        for (a, b) in [("daft pnk", "daft punk"), ("coldply", "coldplay"), ("sfera ebasta", "sfera ebbasta"), ("nas", "nas")] { assert!(somiglia(a, b), "{a}"); }
        for (a, b) in [("zzqxjw vvkq", "lil zzzquil"), ("nas", "nav"), ("", "abba"), ("mostro", "maestro")] { assert!(!somiglia(a, b), "{a}"); }
    }

    #[test]
    fn artisti_nella_ricerca() {
        let l = || ["Pink Floyd Redux", "Pink Floyd", "David Gilmour", "The Pink Floyd Show", "pink floyd"].map(|n| Row { name: n.into(), ..Row::default() }).to_vec();
        let nomi = |c| pertinenti(l(), c).iter().map(|r| r.name.clone()).collect::<Vec<_>>().join("|");
        assert_eq!(nomi("pink floyd "), "Pink Floyd|pink floyd|Pink Floyd Redux");
        assert_eq!(nomi("david gilmour live"), "David Gilmour");
        assert_eq!(nomi("time"), "");
    }

    #[test]
    fn artista_quasi_vuoto() {
        let a = Artista::api(&json!({"id": "1", "attributes": {"name": "thasup"}, "views": {"full-albums": {"data": []}}})).unwrap();
        assert!(a.arco().is_none() && a.dischi.is_empty() && a.anno.is_empty() && a.foto.is_empty());
        assert!(Artista::api(&Value::Null).is_none());
    }
}
