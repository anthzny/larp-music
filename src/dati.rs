//! Righe dell'elenco e memoria su disco.
use serde_json::{Map, Value, json};
use std::path::PathBuf;

#[derive(Clone, Default, PartialEq)]
pub struct Row {
    pub id: String,
    pub ty: String,
    pub play: String, // vuoto: non si può suonare
    pub song: bool,
    pub name: String,
    pub sub: String,
    pub ms: f64,
    pub art: String,
}

fn s(v: &Value) -> String {
    v.as_str().unwrap_or("").to_owned()
}

impl Row {
    /// Da un oggetto dell'API di Apple Music.
    pub fn api(x: &Value) -> Self {
        let (a, ty) = (&x["attributes"], s(&x["type"]));
        let pp = &a["playParams"];
        let mut sub = s(&a["artistName"]);
        if sub.is_empty() {
            sub = s(&a["curatorName"]);
        }
        let play = [&pp["catalogId"], &pp["id"]].into_iter().find_map(Value::as_str).unwrap_or("");
        Self {
            id: s(&x["id"]),
            song: ty.contains("song") || ty.contains("music-video"),
            ty,
            play: play.to_owned(),
            name: a["name"].as_str().unwrap_or("Senza titolo").to_owned(),
            sub,
            ms: a["durationInMillis"].as_f64().unwrap_or(0.),
            art: s(&a["artwork"]["url"]),
        }
    }
    /// Dal lettore (brano in ascolto o coda).
    pub fn item(x: &Value) -> Self {
        Self {
            id: s(&x["id"]), play: s(&x["id"]), ty: "songs".into(), song: true, name: s(&x["name"]),
            sub: s(&x["artist"]), ms: x["ms"].as_f64().unwrap_or(0.), art: s(&x["art"]),
        }
    }
    fn save(&self) -> Value {
        json!([self.id, self.ty, self.play, self.song, self.name, self.sub, self.ms, self.art])
    }
    fn load(v: &Value) -> Self {
        Self {
            id: s(&v[0]), ty: s(&v[1]), play: s(&v[2]), song: v[3] == true, name: s(&v[4]), sub: s(&v[5]),
            ms: v[6].as_f64().unwrap_or(0.), art: s(&v[7]),
        }
    }
    pub fn kind(&self) -> &'static str {
        if self.song { "" } else if self.ty.contains("playlist") { "playlist" } else { "album" }
    }
}

pub fn rows(v: &Value) -> Vec<Row> {
    v.as_array().into_iter().flatten().map(Row::api).collect()
}

/// Un solo file JSON, riscritto in modo atomico.
pub struct Store {
    path: PathBuf,
    v: Map<String, Value>,
    dirty: bool,
}

impl Store {
    pub fn open(path: PathBuf) -> Self {
        let v = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Self { path, v, dirty: false }
    }
    pub fn get(&self, k: &str) -> &Value {
        self.v.get(k).unwrap_or(&Value::Null)
    }
    pub fn set(&mut self, k: &str, v: Value) {
        if self.v.get(k) != Some(&v) {
            self.v.insert(k.to_owned(), v);
            self.dirty = true;
        }
    }
    pub fn rows(&self, k: &str) -> Vec<Row> {
        self.get(k).as_array().into_iter().flatten().map(Row::load).collect()
    }
    pub fn set_rows(&mut self, k: &str, r: &[Row]) {
        self.set(k, r.iter().take(300).map(Row::save).collect());
    }
    /// Senza tetto: per la galassia, che sta in un file suo.
    pub fn set_tutte(&mut self, k: &str, r: &[Row]) {
        self.set(k, r.iter().map(Row::save).collect());
    }
    /// Tutte le canzoni passate di qui.
    pub fn viste(&self) -> Vec<Row> {
        self.v.iter().filter(|(k, _)| k.starts_with("c:") || *k == "coda").flat_map(|(_, v)| v.as_array()).flatten().map(Row::load).filter(|r| r.song).collect()
    }
    pub fn flush(&mut self) {
        if !std::mem::take(&mut self.dirty) {
            return;
        }
        let tmp = self.path.with_extension("tmp");
        let ok = serde_json::to_vec(&self.v).is_ok_and(|b| std::fs::write(&tmp, b).is_ok());
        if ok {
            let _ = std::fs::rename(tmp, &self.path);
        }
    }
}

pub fn tempo(sec: f64) -> String {
    let s = sec.max(0.) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn riga_dall_api_e_dal_disco() {
        let r = Row::api(&json!({"id":"i.1","type":"library-songs","attributes":{"name":"Uno","artistName":"A","durationInMillis":61000,"playParams":{"id":"i.1","catalogId":"99"}}}));
        assert!(r.song && r.play == "99" && r.kind().is_empty());
        assert!(Row::load(&r.save()) == r);
        assert_eq!(tempo(r.ms / 1000.), "1:01");
        let p = Row::api(&json!({"id":"p.1","type":"library-playlists","attributes":{"name":"Mia"}}));
        assert!(!p.song && p.play.is_empty() && p.kind() == "playlist");
    }
    #[test]
    fn memoria_rovinata_non_blocca() {
        let p = std::env::temp_dir().join(format!("larp-prova-{}.json", std::process::id()));
        std::fs::write(&p, "{rotto").unwrap();
        let mut s = Store::open(p.clone());
        assert!(s.get("x").is_null());
        s.set("x", json!(1));
        s.flush();
        assert_eq!(Store::open(p.clone()).get("x"), &json!(1));
        std::fs::remove_file(p).unwrap();
    }
}
