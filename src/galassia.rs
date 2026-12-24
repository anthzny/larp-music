//! La galassia: ogni canzone è una stella, gli artisti sono ammassi su una spirale a due bracci.
//! Logica pura e deterministica; il disco sta sul piano xz, raggio circa 1.
use crate::dati::Row;
use std::collections::{HashMap, HashSet};
use std::f32::consts::{PI, TAU};

pub struct Stella {
    pub riga: Row,
    pub p: [f32; 3],
    pub artista: usize,
    pub luce: f32,
}

pub struct Artista {
    pub nome: String,
    pub centro: [f32; 3],
    pub raggio: f32,
    pub n: usize,
}

#[derive(Default)]
pub struct Galassia {
    pub stelle: Vec<Stella>,
    pub artisti: Vec<Artista>,
}

struct Gruppo {
    chiave: String,
    forme: Vec<(String, usize)>,
    righe: Vec<Row>,
}

impl Gruppo {
    /// La forma più frequente del nome; a parità la prima vista.
    fn nome(&self) -> &str {
        let mut top = &self.forme[0];
        for f in &self.forme {
            if f.1 > top.1 {
                top = f;
            }
        }
        &top.0
    }
}

/// Il primo artista di una collaborazione.
fn principale(sub: &str) -> &str {
    let sub = sub.trim();
    let b = sub.to_ascii_lowercase(); // stessi indici di byte dell'originale
    let mut fine = [", ", " & ", " ft."].iter().filter_map(|t| b.find(t)).min().unwrap_or(sub.len());
    // " feat" solo se è la parola di collaborazione: non taglia "Little Feat"
    if let Some((i, _)) = b.match_indices(" feat").find(|(i, t)| {
        let resto = &b[i + t.len()..];
        resto.starts_with([' ', '.']) || resto.starts_with("uring ")
    }) {
        fine = fine.min(i);
    }
    match sub[..fine].trim() {
        "" if sub.is_empty() => "Sconosciuto",
        "" => sub,
        primo => primo,
    }
}

/// FNV-1a rimescolato: stabile fra un avvio e l'altro.
fn hash(s: &str) -> u64 {
    mescola(s.bytes().fold(0xcbf29ce484222325, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)))
}

fn mescola(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}

/// Il k-esimo numero in 0..1 ricavato da un seme.
fn caso(seme: u64, k: u64) -> f32 {
    (mescola(seme.wrapping_add(k.wrapping_mul(0x9e3779b97f4a7c15))) >> 40) as f32 / (1u64 << 24) as f32
}

fn uguali(a: &str, b: &str) -> bool {
    a.chars().flat_map(char::to_lowercase).eq(b.chars().flat_map(char::to_lowercase))
}

/// Allontana gli ammassi che si pestano (sul piano del disco), senza farli uscire dal raggio 1.
fn separa(c: &mut [[f32; 3]], r: &[f32]) {
    const ARIA: f32 = 1.25;
    let largo = 2. * ARIA * r.iter().fold(0f32, |a, &b| a.max(b));
    let mut ordine: Vec<usize> = (0..c.len()).collect();
    for _ in 0..40 {
        ordine.sort_by(|&a, &b| c[a][0].total_cmp(&c[b][0]));
        for (k, &a) in ordine.iter().enumerate() {
            for &b in &ordine[k + 1..] {
                let (dx, dz) = (c[b][0] - c[a][0], c[b][2] - c[a][2]);
                if dx > largo {
                    break;
                }
                let min = ARIA * (r[a] + r[b]);
                let d2 = dx * dx + dz * dz;
                if d2 >= min * min {
                    continue;
                }
                let d = d2.sqrt();
                let (ux, uz) = if d > 1e-6 { (dx / d, dz / d) } else { ((a as f32).cos(), (a as f32).sin()) };
                // si sposta di più il più piccolo
                let spinta = (min - d) * 0.6 / (r[a] + r[b]);
                c[a][0] -= ux * spinta * r[b];
                c[a][2] -= uz * spinta * r[b];
                c[b][0] += ux * spinta * r[a];
                c[b][2] += uz * spinta * r[a];
            }
        }
        for (p, &r) in c.iter_mut().zip(r) {
            let d = p[0].hypot(p[2]);
            if d > 1. - r {
                let s = (1. - r) / d;
                p[0] *= s;
                p[2] *= s;
            }
        }
    }
}

impl Galassia {
    pub fn nuova(righe: impl IntoIterator<Item = Row>) -> Self {
        let (mut suonate, mut titoli) = (HashSet::new(), HashSet::new());
        let mut indice = HashMap::new();
        let mut gruppi: Vec<Gruppo> = Vec::new();
        for r in righe {
            if !r.song || r.play.is_empty() || suonate.contains(&r.play) {
                continue;
            }
            if !titoli.insert((r.name.to_lowercase(), r.sub.to_lowercase())) {
                continue;
            }
            suonate.insert(r.play.clone());
            let nome = principale(&r.sub);
            let chiave: String = nome.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_lowercase).collect();
            let i = *indice.entry(chiave.clone()).or_insert_with(|| {
                gruppi.push(Gruppo { chiave, forme: Vec::new(), righe: Vec::new() });
                gruppi.len() - 1
            });
            let g = &mut gruppi[i];
            match g.forme.iter_mut().find(|f| f.0 == nome) {
                Some(f) => f.1 += 1,
                None => g.forme.push((nome.to_owned(), 1)),
            }
            g.righe.push(r);
        }
        gruppi.sort_by_cached_key(|g| (std::cmp::Reverse(g.righe.len()), g.nome().to_lowercase(), g.chiave.clone()));

        // raggi: gli ammassi insieme coprono circa un terzo abbondante del disco
        let pesi: Vec<f32> = gruppi.iter().map(|g| (g.righe.len() as f32).cbrt().powi(2)).collect();
        let totale: f32 = pesi.iter().sum();
        let k = (0.38 / totale).sqrt();
        let raggi: Vec<f32> = gruppi.iter().map(|g| (k * (g.righe.len() as f32).cbrt()).min(0.45)).collect();

        // i più grandi al centro, gli altri lungo i due bracci
        let mut prima = 0.;
        let mut centri: Vec<[f32; 3]> = Vec::with_capacity(gruppi.len());
        for (i, g) in gruppi.iter().enumerate() {
            if gruppi.len() == 1 {
                centri.push([0.; 3]);
                break;
            }
            let h = hash(&g.chiave);
            let t = (prima + pesi[i] * 0.5) / totale;
            prima += pesi[i];
            let u = if i == 0 { 0. } else { (t.powf(0.6) + (caso(h, 1) - 0.5) * 0.1).clamp(0., 1.) };
            let angolo = (i % 2) as f32 * PI + u * 1.3 * PI + (caso(h, 2) - 0.5) * 1.1;
            let d = u * (1. - raggi[i]);
            let y = (caso(h, 3) - 0.5) * 0.16 * (1. - 0.8 * u);
            centri.push([d * angolo.cos(), y, d * angolo.sin()]);
        }
        separa(&mut centri, &raggi);

        let mut gal = Self::default();
        for (a, g) in gruppi.into_iter().enumerate() {
            let (c, raggio, n) = (centri[a], raggi[a], g.righe.len());
            gal.artisti.push(Artista { nome: g.nome().to_owned(), centro: c, raggio, n });
            let fase = caso(hash(&g.chiave), 4) * TAU;
            for (j, riga) in g.righe.into_iter().enumerate() {
                let h = hash(&riga.play);
                // sfera di Fibonacci riempita in volume, un po' schiacciata
                let alto = 1. - (2 * j + 1) as f32 / n as f32;
                let giro = fase + j as f32 * 2.399_963;
                // l'ordine dei raggi è sparso (rapporto aureo) per non legarlo all'altezza
                let q = (j as f32 * 0.618_034 + 0.5).fract();
                let d = if n == 1 { 0. } else { raggio * q.cbrt() * (0.85 + 0.3 * caso(h, 1)) };
                let piano = (1. - alto * alto).max(0.).sqrt();
                let p = [c[0] + d * piano * giro.cos(), c[1] + d * alto * 0.7, c[2] + d * piano * giro.sin()];
                gal.stelle.push(Stella { riga, p, artista: a, luce: 0.35 + 0.65 * caso(h, 2) });
            }
        }
        gal
    }

    /// Costellazione d'ascolto: sempre la più vicina non visitata, cambiando artista dopo 4 di fila.
    pub fn rotta(&self, da: usize, n: usize) -> Vec<usize> {
        if n == 0 || da >= self.stelle.len() {
            return Vec::new();
        }
        let mut visitata = vec![false; self.stelle.len()];
        visitata[da] = true;
        let mut via = vec![da];
        let (mut qui, mut fila) = (da, 1);
        while via.len() < n {
            let s = &self.stelle[qui];
            let (mut vicina, mut altra) = ((f32::INFINITY, None), (f32::INFINITY, None));
            for (i, t) in self.stelle.iter().enumerate() {
                if visitata[i] {
                    continue;
                }
                let d: f32 = (0..3).map(|k| (t.p[k] - s.p[k]).powi(2)).sum();
                if d < vicina.0 {
                    vicina = (d, Some(i));
                }
                if d < altra.0 && t.artista != s.artista {
                    altra = (d, Some(i));
                }
            }
            let scelta = if fila >= 4 { altra.1.or(vicina.1) } else { vicina.1 };
            let Some(i) = scelta else { break };
            fila = if self.stelle[i].artista == s.artista { fila + 1 } else { 1 };
            visitata[i] = true;
            via.push(i);
            qui = i;
        }
        via
    }

    pub fn trova(&self, play: &str, nome: &str, artista: &str) -> Option<usize> {
        let per_play = self.stelle.iter().position(|s| !play.is_empty() && s.riga.play == play);
        per_play.or_else(|| self.stelle.iter().position(|s| uguali(&s.riga.name, nome) && uguali(&s.riga.sub, artista)))
    }
}

#[derive(Clone, Copy)]
pub struct Vista {
    pub giro: f32,
    pub alzata: f32,
    pub distanza: f32,
    pub centro: [f32; 3],
}

impl Vista {
    /// Posizione sullo schermo e profondità w. Stessa formula dello shader.
    pub fn proietta(&self, p: [f32; 3], centro_schermo: [f32; 2], lato: f32) -> Option<([f32; 2], f32)> {
        let q = [p[0] - self.centro[0], p[1] - self.centro[1], p[2] - self.centro[2]];
        let (sg, cg) = self.giro.sin_cos();
        let (sa, ca) = self.alzata.sin_cos();
        let x1 = cg * q[0] + sg * q[2];
        let z1 = -sg * q[0] + cg * q[2];
        let y2 = ca * q[1] - sa * z1;
        let z2 = sa * q[1] + ca * z1;
        let w = self.distanza - z2;
        if w <= 0.05 {
            return None;
        }
        Some(([centro_schermo[0] + x1 / w * lato, centro_schermo[1] - y2 / w * lato], w))
    }

    /// La stella sotto il puntatore; fra quelle quasi alla stessa distanza vince la più vicina alla camera.
    pub fn sotto(&self, g: &Galassia, punto: [f32; 2], centro_schermo: [f32; 2], lato: f32, raggio: f32) -> Option<usize> {
        let viste = || {
            g.stelle.iter().enumerate().filter_map(move |(i, s)| {
                let (q, w) = self.proietta(s.p, centro_schermo, lato)?;
                let d = (q[0] - punto[0]).hypot(q[1] - punto[1]);
                (d <= raggio).then_some((i, d, w))
            })
        };
        let minima = viste().map(|v| v.1).min_by(f32::total_cmp)?;
        viste().filter(|v| v.1 < minima + 3.).min_by(|a, b| a.2.total_cmp(&b.2)).map(|v| v.0)
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    fn riga(play: &str, name: &str, sub: &str) -> Row {
        Row { play: play.into(), name: name.into(), sub: sub.into(), song: true, ..Row::default() }
    }
    /// `brani` canzoni di `artisti` artisti, con pochi grandi e tanti piccoli.
    fn raccolta(brani: usize, artisti: usize) -> Vec<Row> {
        (0..brani)
            .map(|i| {
                let a = if i < artisti { i } else { (caso(i as u64, 0).powi(2) * artisti as f32) as usize };
                riga(&i.to_string(), &format!("brano {i}"), &format!("artista {a}"))
            })
            .collect()
    }
    fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
        (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt()
    }
    fn vista() -> Vista {
        Vista { giro: 0.7, alzata: 0.9, distanza: 2.5, centro: [0.1, 0., -0.1] }
    }

    #[test]
    fn doppioni_e_raggruppamento() {
        let mut no = riga("9", "Video", "Uno");
        no.song = false;
        let g = Galassia::nuova([
            riga("1", "A", "Mina Mia"),
            riga("2", "B", "mina  mia, Altro"),
            riga("3", "C", "Mina Mia feat. X"),
            riga("4", "D", "MINAMIA & Y"),
            riga("5", "E", "Little Feat"),
            riga("6", "F", "Zeta ft. Q"),
            riga("1", "G", "Zeta"),
            riga("7", "a", "MINA MIA"),
            riga("", "H", "Zeta"),
            no,
        ]);
        assert_eq!(g.stelle.len(), 6);
        let nomi: Vec<_> = g.artisti.iter().map(|a| (a.nome.as_str(), a.n)).collect();
        assert_eq!(nomi, [("Mina Mia", 4), ("Little Feat", 1), ("Zeta", 1)]);
        assert!(g.stelle.iter().all(|s| (0. ..=1.).contains(&s.luce)));
        assert_eq!(g.trova("3", "", ""), Some(2));
        assert_eq!(g.trova("no", "e", "little feat"), Some(4));
        assert_eq!(g.trova("", "nulla", "nessuno"), None);
    }

    #[test]
    fn deterministica_finita_e_nel_raggio() {
        for (b, a) in [(1, 1), (50, 1), (2, 2), (100, 80), (4000, 600), (3000, 3000), (5000, 3)] {
            let (g, h) = (Galassia::nuova(raccolta(b, a)), Galassia::nuova(raccolta(b, a)));
            assert_eq!(g.stelle.len(), b);
            assert!(g.stelle.iter().zip(&h.stelle).all(|(x, y)| x.p == y.p && x.luce == y.luce));
            for s in &g.stelle {
                assert!(s.p.iter().all(|v| v.is_finite()) && dist(s.p, [0.; 3]) <= 1.15, "{b}/{a} {:?}", s.p);
            }
        }
        assert_eq!(Galassia::nuova(raccolta(50, 1)).artisti[0].centro, [0.; 3]);
    }

    #[test]
    fn i_gruppi_si_distinguono() {
        for (b, a) in [(100, 80), (4000, 600)] {
            let g = Galassia::nuova(raccolta(b, a));
            let proprie = g.stelle.iter().filter(|s| {
                let mio = &g.artisti[s.artista];
                let d = dist(s.p, mio.centro) / mio.raggio;
                g.artisti.iter().all(|x| dist(s.p, x.centro) / x.raggio >= d)
            });
            let quota = proprie.count() as f32 / b as f32;
            let mut pestati = 0;
            for (i, x) in g.artisti.iter().enumerate() {
                pestati += g.artisti[i + 1..].iter().filter(|y| dist(x.centro, y.centro) < 0.85 * (x.raggio + y.raggio)).count();
            }
            println!("{b}/{a}: proprie {quota:.3}, coppie sovrapposte {pestati}");
            assert!(quota > 0.93 && pestati < a / 20);
        }
    }

    #[test]
    fn rotta_senza_ripetizioni_e_rapida() {
        let g = Galassia::nuova(raccolta(5000, 300));
        let t = std::time::Instant::now();
        let via = g.rotta(7, 60);
        let ms = t.elapsed().as_secs_f32() * 1000.;
        println!("rotta: {ms:.2} ms");
        assert!(ms < if cfg!(debug_assertions) { 100. } else { 10. });
        assert_eq!((via.len(), via[0]), (60, 7));
        assert_eq!(via.iter().collect::<HashSet<_>>().len(), 60);
        assert!(via.windows(5).all(|w| w.iter().any(|&i| g.stelle[i].artista != g.stelle[w[0]].artista)));
        let solo = Galassia::nuova(raccolta(6, 1));
        assert_eq!(solo.rotta(0, 60).len(), 6);
    }

    #[test]
    fn proietta_e_sotto_coerenti() {
        let (g, v, c) = (Galassia::nuova(raccolta(300, 40)), vista(), [400., 300.]);
        for s in &g.stelle {
            let (q, w) = v.proietta(s.p, c, 900.).unwrap();
            let i = v.sotto(&g, q, c, 900., 8.).unwrap();
            let (q2, w2) = v.proietta(g.stelle[i].p, c, 900.).unwrap();
            assert!((q[0] - q2[0]).hypot(q[1] - q2[1]) < 3. && w2 <= w);
        }
        assert_eq!(v.proietta(v.centro, c, 900.), Some((c, 2.5)));
        assert_eq!(v.sotto(&g, [-1e6, 0.], c, 900., 8.), None);
        let dietro = Vista { giro: 0., alzata: 0., distanza: 1., centro: [0.; 3] };
        assert!(dietro.proietta([0., 0., 1.], c, 900.).is_none());
    }

    #[test]
    fn casi_vuoti() {
        let g = Galassia::nuova([]);
        assert!(g.stelle.is_empty() && g.artisti.is_empty() && Galassia::default().stelle.is_empty());
        assert!(g.rotta(0, 10).is_empty() && g.trova("1", "a", "b").is_none());
        assert!(vista().sotto(&g, [0.; 2], [0.; 2], 1., 10.).is_none());
        let uno = Galassia::nuova([riga("1", "a", "")]);
        assert_eq!(uno.artisti[0].nome, "Sconosciuto");
        assert!(uno.rotta(0, 0).is_empty() && uno.rotta(5, 3).is_empty() && uno.rotta(0, 3) == [0]);
    }
}
