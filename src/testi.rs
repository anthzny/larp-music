//! Testi a tempo (TTML di Apple Music).

#[derive(Clone, Debug, PartialEq)]
pub struct Verso {
    pub da: f64,
    pub a: f64,
    pub testo: String,
    pub parole: Vec<Parola>, // vuoto se il testo ha solo i tempi dei versi
}

#[derive(Clone, Debug, PartialEq)]
pub struct Parola {
    pub da: f64,
    pub a: f64,
    pub testo: String, // con lo spazio finale, se c'è
}

/// «12.5», «1:02.5», «1:00:02.5», anche con la s finale.
fn secondi(t: &str) -> Option<f64> {
    t.trim_end_matches('s').split(':').try_fold(0., |acc, p| Some(acc * 60. + p.parse::<f64>().ok()?)).filter(|v: &f64| v.is_finite() && *v >= 0.)
}

fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let i = tag.find(&format!(" {name}=\""))? + name.len() + 3;
    tag[i..].split('"').next()
}

fn pulito(x: &str) -> String {
    let mut out = String::new();
    let mut dentro = false;
    for c in x.chars() {
        match c {
            '<' => dentro = true,
            '>' => dentro = false,
            _ if !dentro => out.push(c),
            _ => {}
        }
    }
    for (a, b) in [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&apos;", "'"), ("&#39;", "'"), ("&amp;", "&")] {
        out = out.replace(a, b);
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn parole(x: &str) -> Vec<Parola> {
    let mut v: Vec<Parola> = x.split("<span").skip(1).filter_map(|b| {
        let (tag, resto) = b.split_once('>')?;
        let (dentro, dopo) = resto.split_once("</span>").unwrap_or((resto, ""));
        let mut testo = pulito(dentro);
        if testo.is_empty() {
            return None; // contenitore di altri span
        }
        if dentro.ends_with(char::is_whitespace) || dopo.starts_with(char::is_whitespace) {
            testo.push(' ');
        }
        let da = secondi(attr(tag, "begin")?)?;
        Some(Parola { da, a: attr(tag, "end").and_then(secondi).unwrap_or(da + 0.4).max(da), testo })
    }).collect();
    v.sort_by(|a, b| a.da.total_cmp(&b.da));
    v
}

pub fn leggi(ttml: &str) -> Vec<Verso> {
    let mut v: Vec<Verso> = ttml.split("<p ").skip(1).filter_map(|b| {
        let (tag, resto) = b.split_once('>')?;
        let tag = format!(" {tag}");
        let corpo = resto.split("</p>").next()?;
        let (mut testo, mut parole) = (pulito(corpo), parole(corpo));
        if parole.len() < 2 {
            parole.clear();
        } else {
            testo = parole.iter().map(|p| p.testo.as_str()).collect::<String>().trim().to_owned();
        }
        let da = secondi(attr(&tag, "begin")?)?;
        let a = attr(&tag, "end").and_then(secondi).unwrap_or(da + 5.);
        (!testo.is_empty()).then_some(Verso { da, a, testo, parole })
    }).collect();
    v.sort_by(|x, y| x.da.total_cmp(&y.da));
    v
}

/// L'ultimo verso già iniziato.
pub fn attuale(v: &[Verso], t: f64) -> Option<usize> {
    v.partition_point(|x| x.da <= t).checked_sub(1)
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn legge_i_versi_a_tempo() {
        let x = r#"<tt><body><div><p begin="12.5" end="14.0" itunes:key="L1"><span begin="12.5" end="13">riga</span> <span>uno &amp; mezzo</span></p>
            <p begin="1:02.25" end="1:04">riga due</p><p begin="5s">prima</p><p begin="x">rotta</p><p itunes:key="L9">senza tempo</p><p begin="9" end="10"></p></div></body></tt>"#;
        let v = leggi(x);
        assert_eq!(v.iter().map(|v| v.testo.as_str()).collect::<Vec<_>>(), ["prima", "riga uno & mezzo", "riga due"]);
        assert_eq!((v[0].da, v[0].a, v[2].da), (5., 10., 62.25));
        assert_eq!([0., 5., 13., 70.].map(|t| attuale(&v, t)), [None, Some(0), Some(1), Some(2)]);
        assert!(v[1].parole.is_empty(), "una sola parola a tempo non basta");
        let p = leggi(r#"<p begin="1" end="4"><span begin="1" end="1.5">can</span><span begin="1.5" end="2">to</span> <span begin="2" end="3">forte</span> <span ttm:role="x-bg"><span begin="3" end="4">(oh)</span></span></p>"#);
        assert_eq!(p[0].testo, "canto forte (oh)");
        assert_eq!(p[0].parole.iter().map(|w| (w.da, w.testo.as_str())).collect::<Vec<_>>(), [(1., "can"), (1.5, "to "), (2., "forte "), (3., "(oh)")]);
        assert!(leggi("").is_empty() && leggi("<p begin=").is_empty() && leggi("<html>404").is_empty());
    }
}
