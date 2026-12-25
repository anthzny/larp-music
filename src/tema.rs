//! Colori: cinque tinte dal buio alla luce, più fondo e testo. Gli stessi per shader e interfaccia.
use eframe::egui::Color32;
use std::cell::Cell;

type Rgb = [f32; 3];

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tema {
    pub tinte: [Rgb; 5], // ombra, base, medio, caldo, luce
    pub fondo: Rgb,
    pub pieno: Rgb,   // pulsanti
    pub accento: Rgb, // scritte attive
    pub testo: Rgb,
    pub tenue: Rgb,
}

/// Gli ultimi due si calcolano dalla copertina; con «glass» cambia anche il materiale di tutta l'interfaccia.
pub const NOMI: [&str; 7] = ["ember", "violet", "matrix", "ice", "blood", "cover", "glass"];
pub const COPERTINA: usize = 5;
pub const VETRO: usize = 6;

/// I colori del vetro finché non c'è un album: viola, rosa e pesca.
const AURORA: Tema = Tema {
    tinte: [[0.10, 0.07, 0.30], [0.34, 0.24, 0.86], [0.86, 0.34, 0.66], [1., 0.64, 0.46], [1., 0.95, 0.90]],
    fondo: [0.036, 0.032, 0.056], pieno: h(0x6d3bff), accento: h(0xd9ccff), testo: [1.; 3], tenue: h(0xc9c5d4),
};

const fn h(v: u32) -> Rgb {
    [(v >> 16) as f32 / 255., ((v >> 8) & 255) as f32 / 255., (v & 255) as f32 / 255.]
}

const FISSI: [Tema; 5] = [
    Tema {
        tinte: [[0.17, 0.06, 0.34], [0.45, 0.17, 0.92], [0.95, 0.27, 0.52], [1., 0.58, 0.26], [1., 0.92, 0.78]],
        fondo: [0.052, 0.036, 0.062], pieno: h(0x6d3bff), accento: h(0xa27bff), testo: h(0xfbf1e9), tenue: h(0xb8a5b6),
    },
    Tema {
        tinte: [[0.10, 0.05, 0.30], [0.36, 0.16, 0.92], [0.56, 0.34, 1.], [0.76, 0.62, 1.], [0.95, 0.92, 1.]],
        fondo: [0.043, 0.036, 0.068], pieno: h(0x6d3bff), accento: h(0xa27bff), testo: h(0xf3f0fb), tenue: h(0xaaa3c0),
    },
    Tema {
        tinte: [[0.02, 0.13, 0.06], [0.03, 0.44, 0.19], [0.10, 0.80, 0.34], [0.55, 1., 0.50], [0.90, 1., 0.86]],
        fondo: [0.022, 0.040, 0.030], pieno: h(0x0f7a3c), accento: h(0x5cf285), testo: h(0xe9fbee), tenue: h(0x94b59e),
    },
    Tema {
        tinte: [[0.04, 0.10, 0.24], [0.09, 0.33, 0.70], [0.22, 0.65, 0.93], [0.62, 0.90, 1.], [0.95, 0.99, 1.]],
        fondo: [0.026, 0.038, 0.056], pieno: h(0x1c67b8), accento: h(0x7cc8f5), testo: h(0xeef6fc), tenue: h(0x9db2c4),
    },
    Tema {
        tinte: [[0.20, 0.02, 0.05], [0.58, 0.04, 0.10], [0.92, 0.12, 0.14], [1., 0.42, 0.26], [1., 0.88, 0.76]],
        fondo: [0.056, 0.026, 0.030], pieno: h(0xb0162a), accento: h(0xff6a5e), testo: h(0xfdeeea), tenue: h(0xc2a0a0),
    },
];

thread_local!(static ADESSO: Cell<Tema> = const { Cell::new(FISSI[0]) });

pub fn adesso() -> Tema { ADESSO.get() }
pub fn metti(t: Tema) { ADESSO.set(t) }

pub fn col(c: Rgb) -> Color32 {
    let b = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
    Color32::from_rgb(b(c[0]), b(c[1]), b(c[2]))
}
pub fn pieno() -> Color32 { col(adesso().pieno) }
pub fn acc() -> Color32 { col(adesso().accento) }
pub fn fg() -> Color32 { col(adesso().testo) }
pub fn dim() -> Color32 { col(adesso().tenue) }
pub fn medio() -> Color32 { col(adesso().tinte[2]) }
pub fn caldo() -> Color32 { col(adesso().tinte[3]) }
/// Il fondo dei pannelli, coperto da 0 a 1.
pub fn buio(a: f32) -> Color32 {
    let f = adesso().fondo;
    col([f[0] * 0.62, f[1] * 0.62, f[2] * 0.85]).gamma_multiply(a)
}
/// La stessa rampa della scena, senza ombra e luce.
pub fn rampa(k: f32) -> Color32 {
    let k = k.clamp(0., 1.);
    if k < 0.5 { pieno().lerp_to_gamma(medio(), k * 2.) } else { medio().lerp_to_gamma(caldo(), k * 2. - 1.) }
}

fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k) }

impl Tema {
    pub fn verso(&self, b: &Tema, k: f32) -> Tema {
        if k >= 1. { return *b }
        Tema {
            tinte: std::array::from_fn(|i| mix(self.tinte[i], b.tinte[i], k)),
            fondo: mix(self.fondo, b.fondo, k), pieno: mix(self.pieno, b.pieno, k), accento: mix(self.accento, b.accento, k),
            testo: mix(self.testo, b.testo, k), tenue: mix(self.tenue, b.tenue, k),
        }
    }
    /// Il tema numero n; per la copertina servono i suoi pixel, altrimenti resta brace.
    pub fn numero(n: usize, copertina: Option<&Tema>) -> Tema {
        if n == VETRO { return copertina.map_or(AURORA, Tema::vetro) }
        FISSI.get(n).copied().or(copertina.copied()).unwrap_or(FISSI[0])
    }
    /// Il vetro non ha un colore suo: scritte bianche, e l'album si vede attraverso.
    fn vetro(&self) -> Tema {
        Tema { accento: mix(self.accento, [1.; 3], 0.55), testo: [1.; 3], tenue: porta(mix(self.tenue, [1.; 3], 0.45), 0.79), ..*self }
    }
    pub fn scrivi(&self) -> serde_json::Value {
        let mut v = self.tinte.to_vec();
        v.extend([self.fondo, self.pieno, self.accento, self.testo, self.tenue]);
        serde_json::json!(v)
    }
    pub fn leggi(v: &serde_json::Value) -> Option<Tema> {
        let c: Vec<Rgb> = serde_json::from_value(v.clone()).ok()?;
        let [a, b, m, d, e, fondo, pieno, accento, testo, tenue] = c.try_into().ok()?;
        let t = Tema { tinte: [a, b, m, d, e], fondo, pieno, accento, testo, tenue };
        c_sta(&t).then_some(t)
    }
    /// Colori presi dall'album: le due tinte che contano di più, la più scura nelle ombre.
    pub fn da_pixel(px: &[u8]) -> Tema {
        const N: usize = 36;
        let (mut peso, mut vivi) = ([0_f32; N], vec![]);
        for c in px.chunks_exact(4).step_by(37) {
            let (t, s, v) = hsv([c[0] as f32 / 255., c[1] as f32 / 255., c[2] as f32 / 255.]);
            peso[(t * N as f32) as usize % N] += s * s * v;
            vivi.push(s * v);
        }
        let liscio: [f32; N] = std::array::from_fn(|i| peso[i] * 2. + peso[(i + 1) % N] + peso[(i + N - 1) % N]);
        let forte = |ok: &dyn Fn(usize) -> bool| (0..N).filter(|i| ok(*i)).max_by(|a, b| liscio[*a].total_cmp(&liscio[*b])).unwrap_or(0);
        let a = forte(&|_| true);
        let lontano = |i: usize| { let d = i.abs_diff(a); d.min(N - d) };
        let b = forte(&|i| lontano(i) >= 4);
        let tinta = |i: usize| (i as f32 + 0.5) / N as f32;
        // in bianco e nero restano argento e avorio; conta il decimo più acceso, non la media: molte copertine sono quasi tutte nere
        vivi.sort_unstable_by(|a, b| b.total_cmp(a));
        let decimo = vivi.len().div_ceil(10).max(1);
        let vivo = ((vivi.iter().take(decimo).sum::<f32>() / decimo as f32 - 0.06) / 0.16).clamp(0., 1.);
        let (ta, tb) = (tinta(a), if liscio[b] > liscio[a] * 0.12 { tinta(b) } else { (tinta(a) + 0.03).fract() });
        let luce = |t: f32| lum(rgb(t, 1., 1.));
        let (scura, chiara) = if luce(ta) <= luce(tb) { (ta, tb) } else { (tb, ta) };
        let mut d = chiara - scura;
        if d.abs() > 0.5 { d -= d.signum() }
        let mezzo = (scura + d * 0.5).rem_euclid(1.);
        // luminosità fissata a mano: la rampa deve salire con qualsiasi tinta
        let su = |t: f32, s: f32, l: f32| porta(rgb(t, s * vivo, 1.), l);
        let testo = su(chiara, 0.07, 0.94);
        Tema {
            tinte: [su(scura, 0.85, 0.09), su(scura, 0.80, 0.27), su(mezzo, 0.74, 0.46), su(chiara, 0.66, 0.67), su(chiara, 0.16, 0.92)],
            fondo: su(scura, 0.45, 0.040), pieno: su(scura, 0.74, 0.30), accento: su(chiara, 0.52, 0.64),
            testo, tenue: su(scura, 0.16, 0.66),
        }
    }
}

fn c_sta(t: &Tema) -> bool { t.tinte.iter().chain([&t.fondo, &t.pieno, &t.accento, &t.testo, &t.tenue]).flatten().all(|v| (0. ..=1.).contains(v)) }

fn lum(c: Rgb) -> f32 { c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11 }

/// Porta un colore alla luminosità voluta: scurisce, oppure schiarisce verso il bianco.
fn porta(c: Rgb, l: f32) -> Rgb {
    let k = lum(c);
    if k >= l { c.map(|v| v * l / k) } else { mix(c, [1.; 3], (l - k) / (1. - k)) }
}

fn hsv(c: Rgb) -> (f32, f32, f32) {
    let (max, min) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    let d = max - min;
    if d <= 0. { return (0., 0., max) }
    let t = if max == c[0] { (c[1] - c[2]) / d } else if max == c[1] { (c[2] - c[0]) / d + 2. } else { (c[0] - c[1]) / d + 4. };
    ((t / 6.).rem_euclid(1.), d / max, max)
}

fn rgb(t: f32, s: f32, v: f32) -> Rgb {
    [5_f32, 3., 1.].map(|n| {
        let k = (n + t * 6.).rem_euclid(6.);
        v - v * s * k.min(4. - k).clamp(0., 1.)
    })
}

#[cfg(test)]
mod prove {
    use super::*;
    fn tinta_unita(c: [u8; 3]) -> Vec<u8> { [c[0], c[1], c[2], 255].repeat(640 * 40) }
    #[test]
    fn la_rampa_sale_sempre_e_il_fondo_resta_quasi_nero() {
        let mut temi = FISSI.to_vec();
        for c in [[200, 30, 30], [250, 230, 20], [20, 40, 220], [10, 200, 90], [0, 0, 0], [255, 255, 255], [120, 120, 120]] {
            temi.push(Tema::da_pixel(&tinta_unita(c)));
        }
        temi.push(AURORA);
        temi.extend(temi.clone().iter().map(Tema::vetro));
        for t in temi {
            assert!(t.tinte.windows(2).all(|w| lum(w[0]) < lum(w[1])), "{t:?}");
            assert!(lum(t.fondo) < 0.05 && lum(t.testo) > 0.85, "{t:?}");
            // testo chiaro sui pulsanti e scritte attive sul fondo devono restare leggibili
            assert!(lum(t.testo) - lum(t.pieno) > 0.5 && lum(t.accento) > 0.35, "{t:?}");
            assert!(t.tinte.iter().flatten().all(|v| (0. ..=1.).contains(v)));
        }
    }
    #[test]
    fn i_colori_vengono_dall_album() {
        let blu = Tema::da_pixel(&tinta_unita([20, 40, 220]));
        assert!(blu.tinte[1][2] > blu.tinte[1][0]);
        let grigio = Tema::da_pixel(&tinta_unita([120, 120, 120])).tinte[2];
        assert!((grigio[0] - grigio[2]).abs() < 0.02);
        assert_eq!(Tema::da_pixel(&[]).tinte.len(), 5);
        let (t, s, v) = hsv(rgb(0.4, 0.6, 0.8));
        assert!((t - 0.4).abs() < 1e-3 && (s - 0.6).abs() < 1e-3 && (v - 0.8).abs() < 1e-3);
    }
    /// Il 24/12 nove copertine della classifica su 21 uscivano grigie: scure, con pochi colori vivi.
    #[test]
    fn una_copertina_scura_tiene_i_suoi_colori() {
        let px: Vec<u8> = (0..640 * 640).flat_map(|i| if i % 640 < 58 { [210, 30, 40, 255] } else { [12, 11, 12, 255] }).collect();
        let t = Tema::da_pixel(&px).tinte[2];
        assert!(t[0] > t[1] + 0.3, "rosso spento: {t:?}");
        // un album di un colore solo resta di quel colore, senza virare all'arancione
        let t = Tema::da_pixel(&tinta_unita([200, 10, 12])).accento;
        assert!(t[0] - t[1] > 0.3 && t[1] - t[2] < 0.15, "rosso virato: {t:?}");
        let bn: Vec<u8> = (0..640 * 640).flat_map(|i| if i % 640 < 58 { [250, 250, 250, 255] } else { [12, 12, 13, 255] }).collect();
        let t = Tema::da_pixel(&bn).tinte[2];
        assert!((t[0] - t[2]).abs() < 0.05, "il bianco e nero resta argento: {t:?}");
    }
    #[test]
    fn passaggio_tra_due_temi() {
        assert_eq!(FISSI[0].verso(&FISSI[2], 1.).fondo, FISSI[2].fondo);
        assert_eq!(Tema::numero(5, None), FISSI[0]);
        assert_eq!((NOMI.len(), NOMI[COPERTINA], NOMI[VETRO]), (FISSI.len() + 2, "cover", "glass"));
        assert_eq!(Tema::numero(VETRO, None), AURORA);
        assert_eq!(Tema::numero(VETRO, Some(&FISSI[2])).tinte, FISSI[2].tinte);
        assert_eq!(Tema::leggi(&FISSI[3].scrivi()), Some(FISSI[3]));
        assert_eq!(Tema::leggi(&serde_json::json!([[1, 2, 3]])), None);
    }
}
