//! Chrome invisibile con la pagina ufficiale di Apple, comandato su due pipe private.
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const APPLE: &str = "https://music.apple.com/it/search";
const LOGIN: &str = "https://music.apple.com/it/new";
const ENGINE_JS: &str = include_str!("../engine.js");
const BLOCKED: &[&str] = &[
    "*.mzstatic.com/*", "*.css", "*.css?*", "*.woff2", "*.woff", "*.jpg", "*.webp", "*.png",
    "*.svg", "*xp.apple.com*",
];

enum In {
    Event { gen_: u64, method: String, session: String, params: Value },
    Eof(u64),
    Do(Value),
    Login,
    Quit,
}

#[derive(Clone)]
pub struct Handle(Sender<In>);

impl Handle {
    pub fn send(&self, v: Value) {
        let _ = self.0.send(In::Do(v));
    }
    pub fn login(&self) {
        let _ = self.0.send(In::Login);
    }
    pub fn quit(&self) {
        let _ = self.0.send(In::Quit);
    }
}

type Pending = Arc<Mutex<HashMap<u64, Sender<Result<Value, String>>>>>;

struct Chrome {
    child: Child,
    w: File,
    pending: Pending,
    id: AtomicU64,
    gen_: u64,
}

fn pipe() -> std::io::Result<(OwnedFd, OwnedFd)> {
    let mut f = [0; 2];
    // SAFETY: f ha posto per i due descrittori; dopo il successo sono solo nostri.
    unsafe {
        if libc::pipe2(f.as_mut_ptr(), libc::O_CLOEXEC) != 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok((OwnedFd::from_raw_fd(f[0]), OwnedFd::from_raw_fd(f[1])))
    }
}

/// Sposta il descrittore sopra il 10, così il figlio può usare 3 e 4 senza conflitti.
fn high(fd: &OwnedFd) -> std::io::Result<OwnedFd> {
    // SAFETY: fd è valido; il duplicato è un descrittore nuovo.
    unsafe {
        let n = libc::fcntl(fd.as_raw_fd(), libc::F_DUPFD_CLOEXEC, 10);
        if n < 0 { Err(std::io::Error::last_os_error()) } else { Ok(OwnedFd::from_raw_fd(n)) }
    }
}

impl Chrome {
    fn start(data: &PathBuf, gen_: u64, extra: &[String], tx: Sender<In>) -> std::io::Result<Self> {
        let (in_r, in_w) = pipe()?;
        let (out_r, out_w) = pipe()?;
        let (cr, cw) = (high(&in_r)?, high(&out_w)?);
        let (r, w) = (cr.as_raw_fd(), cw.as_raw_fd());
        let mut cmd = Command::new(std::env::var("LARP_BIN").unwrap_or("google-chrome".into()));
        cmd.arg("--remote-debugging-pipe")
            .arg(format!("--user-data-dir={}", data.display()))
            .args([
                "--no-first-run", "--no-default-browser-check", "--disable-extensions",
                "--disable-component-extensions-with-background-pages", "--disable-sync",
                "--disable-default-apps", "--password-store=basic",
                "--autoplay-policy=no-user-gesture-required",
                "--disable-features=Translate,MediaRouter,OptimizationHints",
            ])
            .args(extra)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        // SAFETY: tra fork ed exec si chiama solo dup2, che è async-signal-safe.
        unsafe {
            cmd.pre_exec(move || {
                if libc::dup2(r, 3) < 0 || libc::dup2(w, 4) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let child = cmd.spawn()?;
        let pending: Pending = Arc::default();
        let p = pending.clone();
        std::thread::spawn(move || {
            let mut rd = BufReader::with_capacity(1 << 16, File::from(out_r));
            let mut b = Vec::new();
            loop {
                b.clear();
                match rd.read_until(0, &mut b) {
                    Ok(n) if n > 0 => {}
                    _ => break,
                }
                b.pop();
                let Ok(mut m) = serde_json::from_slice::<Value>(&b) else { continue };
                if let Some(id) = m["id"].as_u64() {
                    if let Some(tx) = p.lock().unwrap().remove(&id) {
                        let _ = tx.send(match m["error"]["message"].as_str() {
                            Some(e) => Err(e.to_owned()),
                            None => Ok(m["result"].take()),
                        });
                    }
                } else {
                    let _ = tx.send(In::Event {
                        gen_,
                        method: m["method"].as_str().unwrap_or("").into(),
                        session: m["sessionId"].as_str().unwrap_or("").into(),
                        params: m["params"].take(),
                    });
                }
            }
            p.lock().unwrap().clear(); // chi aspetta riceve subito l'errore
            let _ = tx.send(In::Eof(gen_));
        });
        Ok(Self { child, w: File::from(in_w), pending, id: AtomicU64::new(0), gen_ })
    }

    fn write(&self, id: u64, session: &str, method: &str, params: Value) -> bool {
        let mut m = json!({"id": id, "method": method, "params": params});
        if !session.is_empty() {
            m["sessionId"] = session.into();
        }
        let mut b = m.to_string().into_bytes();
        b.push(0);
        (&self.w).write_all(&b).is_ok()
    }

    fn post(&self, session: &str, method: &str, params: Value) {
        self.write(self.id.fetch_add(1, Relaxed) + 1, session, method, params);
    }

    fn call(&self, session: &str, method: &str, params: Value) -> Result<Value, String> {
        let id = self.id.fetch_add(1, Relaxed) + 1;
        let (tx, rx) = channel();
        self.pending.lock().unwrap().insert(id, tx);
        if !self.write(id, session, method, params) {
            return Err("chrome chiuso".into());
        }
        let r = rx.recv_timeout(Duration::from_secs(20));
        self.pending.lock().unwrap().remove(&id);
        r.map_err(|_| format!("{method}: chrome non risponde"))?
    }

    fn attach(&self, target: &str) -> Result<String, String> {
        let r = self.call("", "Target.attachToTarget", json!({"targetId": target, "flatten": true}))?;
        Ok(r["sessionId"].as_str().unwrap_or("").into())
    }

    /// Chiusura gentile, così il profilo (e l'accesso) finisce su disco.
    fn close(mut self) {
        self.post("", "Browser.close", json!({}));
        let end = Instant::now() + Duration::from_secs(4);
        while Instant::now() < end {
            if !matches!(self.child.try_wait(), Ok(None)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub type Sink = Box<dyn Fn(Value) + Send>;

/// Avvia il motore. `sink` riceve i messaggi del lettore e le righe del registro.
pub fn spawn(data: PathBuf, sink: Sink) -> (Handle, std::thread::JoinHandle<()>) {
    let (tx, rx) = channel();
    let h = Handle(tx.clone());
    (h, std::thread::spawn(move || supervise(data, tx, rx, sink)))
}

enum End {
    Quit,
    Login,
    Crash,
}

fn supervise(data: PathBuf, tx: Sender<In>, rx: Receiver<In>, sink: Sink) {
    let log = |t: String| sink(json!({"ev": "log", "text": t}));
    let mut gen_ = 0;
    loop {
        gen_ += 1;
        let mut extra = vec!["--headless=new".to_owned(), "about:blank".into()];
        extra.extend(std::env::var("LARP_CHROME").unwrap_or_default().split_whitespace().map(Into::into));
        let chrome = match Chrome::start(&data, gen_, &extra, tx.clone()) {
            Ok(c) => c,
            Err(e) => {
                log(format!("chrome non parte: {e}"));
                return;
            }
        };
        sink(json!({"ev": "pid", "pid": chrome.child.id()}));
        let end = play(&chrome, &rx, &sink, &log);
        chrome.close();
        sink(json!({"ev": "down"}));
        match end {
            End::Quit => return,
            End::Crash => {
                log("il lettore si è chiuso, lo riavvio".into());
                std::thread::sleep(Duration::from_secs(1));
            }
            End::Login => {
                gen_ += 1;
                if login(&data, gen_, &tx, &rx, &log) {
                    return;
                }
            }
        }
    }
}

fn play(c: &Chrome, rx: &Receiver<In>, sink: &Sink, log: &dyn Fn(String)) -> End {
    let setup = || -> Result<String, String> {
        let t = c.call("", "Target.createTarget", json!({"url": "about:blank"}))?;
        let s = c.attach(t["targetId"].as_str().unwrap_or(""))?;
        for (m, p) in [
            ("Runtime.enable", json!({})),
            ("Runtime.addBinding", json!({"name": "larpSend"})),
            ("Network.enable", json!({})),
            ("Network.setBlockedURLs", json!({"urls": BLOCKED})),
            ("Page.enable", json!({})),
            ("Page.addScriptToEvaluateOnNewDocument", json!({"source": ENGINE_JS})),
        ] {
            c.call(&s, m, p)?;
        }
        Ok(s)
    };
    let s = match setup() {
        Ok(s) => s,
        Err(e) => {
            log(e);
            return End::Crash;
        }
    };
    log("chrome invisibile agganciato, nessuna porta aperta".into());
    let mut load = Some(Instant::now());
    let (mut pronto, mut tentativi) = (false, 0);
    let mut net: HashMap<String, (&'static str, String, f64)> = HashMap::new();
    loop {
        if load.is_some_and(|t| t <= Instant::now()) {
            load = None;
            if tentativi > 0 {
                log(format!("apple non risponde, ricarico (tentativo {tentativi})"));
            }
            tentativi += 1;
            match c.call(&s, "Page.navigate", json!({"url": APPLE})) {
                Ok(r) if r["errorText"].as_str().is_none_or(str::is_empty) => {
                    if !pronto {
                        load = Some(Instant::now() + Duration::from_secs(12)); // se non risponde si ricarica
                    }
                }
                Ok(r) => {
                    log(format!("apple non raggiungibile ({}), riprovo tra 3 s", r["errorText"].as_str().unwrap_or("?")));
                    load = Some(Instant::now() + Duration::from_secs(3));
                }
                Err(e) => {
                    log(e);
                    return End::Crash;
                }
            }
        }
        let wait = load.map_or(Duration::from_secs(3600), |t| t.saturating_duration_since(Instant::now()));
        let (method, session, p) = match rx.recv_timeout(wait) {
            Ok(In::Do(v)) => {
                c.post(&s, "Runtime.evaluate", json!({"expression": format!("window.larpDo&&larpDo({v})")}));
                continue;
            }
            Ok(In::Login) => return End::Login,
            Ok(In::Quit) | Err(RecvTimeoutError::Disconnected) => return End::Quit,
            Ok(In::Eof(g)) if g == c.gen_ => return End::Crash,
            Ok(In::Event { gen_, method, session, params }) if gen_ == c.gen_ => (method, session, params),
            _ => continue,
        };
        if session != s {
            continue;
        }
        match method.as_str() {
            "Runtime.bindingCalled" => {
                if let Some(v) = p["payload"].as_str().and_then(|x| serde_json::from_str(x).ok()) {
                    let v: Value = v;
                    if v["ev"] == "ready" {
                        (pronto, load) = (true, None);
                    }
                    sink(v);
                }
            }
            "Network.requestWillBeSent" => {
                let u = p["request"]["url"].as_str().unwrap_or("");
                let host = u.split('/').nth(2).unwrap_or("");
                let kind = if u.contains("acquireWebPlaybackLicense") {
                    "licenza widevine"
                } else if host.starts_with("aod") || host.starts_with("audio-ssl") {
                    "audio"
                } else {
                    continue;
                };
                if net.len() > 500 {
                    net.clear();
                }
                net.insert(p["requestId"].to_string(), (kind, host.into(), p["timestamp"].as_f64().unwrap_or(0.)));
            }
            "Network.loadingFinished" => {
                if let Some((k, h, t)) = net.remove(&p["requestId"].to_string()) {
                    let kb = p["encodedDataLength"].as_f64().unwrap_or(0.) / 1024.;
                    let ms = (p["timestamp"].as_f64().unwrap_or(t) - t) * 1000.;
                    sink(json!({"ev": "net", "kb": kb, "ms": ms, "drm": k != "audio"}));
                    log(format!("{k}  {kb:.0} KB in {ms:.0} ms  {h}"));
                }
            }
            _ => {}
        }
    }
}

/// Finestra vera di Apple per l'accesso: da qui non passa nessuna password.
/// Restituisce true se nel frattempo l'app si è chiusa.
fn login(data: &PathBuf, gen_: u64, tx: &Sender<In>, rx: &Receiver<In>, log: &dyn Fn(String)) -> bool {
    let extra = [format!("--app={LOGIN}"), "--window-size=1100,760".into()];
    let c = match Chrome::start(data, gen_, &extra, tx.clone()) {
        Ok(c) => c,
        Err(e) => {
            log(format!("finestra di accesso non aperta: {e}"));
            return false;
        }
    };
    log("accedi nella finestra di apple, poi si chiude da sola".into());
    let mut session = String::new();
    let mut quit = false;
    loop {
        match rx.recv_timeout(Duration::from_secs(1)) {
            Ok(In::Quit) | Err(RecvTimeoutError::Disconnected) => {
                quit = true;
                break;
            }
            Ok(In::Eof(g)) if g == gen_ => {
                log("finestra di accesso chiusa".into());
                break;
            }
            Err(RecvTimeoutError::Timeout) => {}
            _ => continue,
        }
        if session.is_empty() {
            let Ok(l) = c.call("", "Target.getTargets", json!({})) else { continue };
            let page = l["targetInfos"].as_array().into_iter().flatten().find(|t| t["type"] == "page");
            let Some(page) = page else {
                log("finestra di accesso chiusa".into());
                break;
            };
            session = c.attach(page["targetId"].as_str().unwrap_or("")).unwrap_or_default();
            continue;
        }
        let js = "!!(window.MusicKit&&MusicKit.getInstance&&MusicKit.getInstance()?.isAuthorized)";
        match c.call(&session, "Runtime.evaluate", json!({"expression": js, "returnByValue": true})) {
            Ok(r) if r["result"]["value"] == true => {
                std::thread::sleep(Duration::from_secs(1)); // il sito finisce di salvare
                log("accesso riuscito".into());
                break;
            }
            Ok(_) => {}
            Err(_) => session.clear(),
        }
    }
    c.close();
    quit
}
