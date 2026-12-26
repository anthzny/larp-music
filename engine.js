// Gira dentro la pagina ufficiale di Apple, nascosta. Comanda il suo lettore.
(() => {
  if (window.top !== window || location.host !== 'music.apple.com') return;
  const send = o => { try { larpSend(JSON.stringify(o)); } catch {} };
  let mk = null, lastSec = -1;
  let want = false, hold = 0; // cosa ha chiesto l'utente; hold: fino a quando il lettore sta cambiando brano

  // Nastro: velocità vera del lettore = vel * giri, oppure quella della mano sul disco.
  let vel = 1, giri = 1, freno = 900, mano = null;
  let timer = 0, frena = false, daAvviare = false;
  let loop = null, salto = false; // pezzo da ripetere, in secondi
  const media = () => document.querySelectorAll('audio,video');
  // Chrome accetta 0 oppure da 0,0625 in su.
  const passo = () => mano !== null ? (mano < .0625 ? 0 : Math.min(mano, 4)) : Math.max(.0625, vel * giri);
  function applica() {
    const v = passo();
    for (const a of media()) {
      if (a.preservesPitch) a.preservesPitch = false; // l'intonazione segue la velocità
      if (a.defaultPlaybackRate !== v) a.defaultPlaybackRate = v; // resta anche quando si carica un altro brano
      if (a.playbackRate !== v) a.playbackRate = v;
    }
  }
  // MusicKit aggiorna la posizione ogni quarto di secondo, l'elemento audio sempre; se non coincidono vale MusicKit.
  function ora() {
    const t = mk.currentPlaybackTime, a = media()[0]?.currentTime;
    return a > 0 && Math.abs(a - t) < .6 ? a : t;
  }
  const adesso = () => mano !== null ? passo() : vel * giri;
  const dillo = () => send({ ev: 'giri', v: adesso() });
  // Porta i giri ad `a`; una rampa nuova sostituisce quella in corso e parte da dove si era.
  function rampa(a, ms, fatto) {
    clearInterval(timer);
    const da = giri, t0 = performance.now();
    let n = 0;
    timer = setInterval(() => {
      const k = ms > 0 ? Math.min(1, (performance.now() - t0) / ms) : 1;
      giri = da + (a - da) * (a < da ? k : 1 - (1 - k) * (1 - k));
      applica();
      if (n++ % 2 === 0 || k === 1) dillo();
      if (k < 1) return;
      clearInterval(timer);
      timer = 0;
      if (fatto) fatto(); else state();
    }, 25);
  }
  function diritto() { // subito a velocità piena, senza rampe in corso
    clearInterval(timer);
    timer = 0; frena = false; daAvviare = false; mano = null;
    if (giri !== 1) { giri = 1; dillo(); }
    applica();
  }
  // Se nel frattempo è stato premuto play, la pausa arrivata tardi non deve vincere.
  const ancoraVoluto = () => want ? mk.play() : undefined;
  function ferma(ms) { // il disco rallenta, e solo quando è fermo il lettore va in pausa
    want = false; daAvviare = false;
    if (mano !== null) { giri = Math.min(1.5, mano / vel); mano = null; } // si frena da dove lo teneva la mano
    if (!mk.isPlaying || !(ms > 0)) { clearInterval(timer); timer = 0; frena = false; state(); return Promise.resolve(mk.pause()).then(ancoraVoluto); }
    frena = true;
    rampa(0, ms * giri, async () => {
      frena = false; // prima della pausa: chi preme play adesso deve far ripartire il lettore
      if (want) return;
      try { await mk.pause(); await ancoraVoluto(); } finally { state(); }
    });
    state();
  }
  function parti() { // il lettore ha ricominciato: il disco prende giri
    if (!daAvviare || !want) return;
    daAvviare = false;
    rampa(1, freno * .8);
  }
  let guardia = 0;
  function segna(l) { // ripete il pezzo segnato; la guardia gira solo se c'è un pezzo
    loop = l;
    clearInterval(guardia);
    if (loop) guardia = setInterval(() => {
      if (!mk.isPlaying || salto || mano !== null || ora() < loop.b) return;
      salto = true;
      Promise.resolve(mk.seekToTime(loop.a)).catch(() => {}).finally(() => { salto = false; });
    }, 40);
  }

  const item = x => {
    const a = x?.attributes || {};
    return x && { id: x.id, name: a.name, artist: a.artistName, album: a.albumName, ms: a.durationInMillis, art: a.artwork?.url };
  };
  const state = () => mk && send({
    ev: 'state', auth: mk.isAuthorized, playing: want, st: mk.playbackState,
    now: item(mk.nowPlayingItem), t: ora(), d: mk.currentPlaybackDuration,
    vol: document.querySelector('audio,video')?.volume ?? mk.volume, shuffle: mk.shuffleMode, repeat: mk.repeatMode,
    preview: !!mk.nowPlayingItem && !mk.isAuthorized,
    vel, giri: adesso(), passo: media()[0]?.playbackRate, tono: media()[0]?.preservesPitch, frena, loop: loop && [loop.a, loop.b],
  });

  const ready = () => send({ ev: 'ready', version: String(window.MusicKit.version).split('/').pop(), auth: mk.isAuthorized, sf: mk.storefrontId, bitrate: mk.bitrate });

  const go = () => { diritto(); want = true; hold = Date.now() + 2500; setTimeout(settle, 2600); };
  // Riallinea: il lettore non suona se non gliel'hai chiesto, e a fine coda risulta fermo.
  function settle() {
    const st = mk.playbackState; // 1 e 8: sta caricando, 6: si sposta, 7: attende
    if (mk.isPlaying && !want) { if (!frena) mk.pause(); }
    else if (!mk.isPlaying && want && Date.now() > hold && ![1, 6, 7, 8].includes(st)) want = false;
    state();
  }

  // Se un brano non è più su Apple Music, setQueue rifiuta tutta la coda e dice quali mancano.
  function spariti(e, ids) {
    const nomi = Array.isArray(e?.data) ? e.data.map(x => String(x?.id)) : (String(e?.message).split('could not be resolved:')[1] || '').split(',').map(x => x.trim());
    return new Set(ids.filter(x => nomi.includes(String(x))));
  }
  let turno = 0; // l'ultimo play chiesto

  const cmds = {
    hello: () => { ready(); state(); },
    api: m => mk.api.music(m.path, m.params || {}).then(r => r.data),
    async play(m) {
      const io = ++turno;
      go();
      if (mk.isPlaying) await mk.stop();
      let ids = m.ids, da = m.start || 0, at = m.at;
      for (;;) {
        try { await mk.setQueue({ songs: ids, startWith: da }); break; }
        catch (e) {
          if (io !== turno) return; // nel frattempo è stato chiesto altro
          const via = spariti(e, ids);
          if (!via.size) { want = false; state(); throw e; }
          const fine = ids.slice(da).every(x => via.has(x));
          send({ ev: 'saltati', ids: [...via], fine });
          if (fine) { want = false; return state(); }
          if (via.has(ids[da])) at = 0; // si passa al primo che c'è, dall'inizio
          da = ids.slice(0, da).filter(x => !via.has(x)).length;
          ids = ids.filter(x => !via.has(x));
          if (want) { hold = Date.now() + 2500; setTimeout(settle, 2600); }
        }
      }
      if (io !== turno) return;
      if (at) await mk.seekToTime(at).catch(() => {});
      await mk.play();
    },
    toggle() {
      if (want) return ferma(freno);
      const ancora = frena && mk.isPlaying, da = giri; // frenava ancora: non si è mai fermato
      if (ancora) giri = 1; // go() non deve annunciare un salto a velocità piena
      go();
      if (freno > 0) {
        giri = ancora ? da : .08;
        applica();
        if (ancora) rampa(1, freno * .5 * (1 - da));
        else daAvviare = true;
      }
      state();
      if (!ancora) return Promise.resolve(mk.play()).then(parti);
    },
    pausa: m => ferma(m.ms ?? freno),
    nastro(m) { vel = Math.min(1.5, Math.max(.5, +m.v || 1)); applica(); state(); },
    freno: m => { freno = Math.max(0, +m.ms || 0); },
    mano(m) { // disco tenuto con la mano: v è la velocità, senza v lo lascia andare
      if (!want || !mk.isPlaying) { if (mano !== null) { mano = null; diritto(); } return; }
      clearInterval(timer); timer = 0; daAvviare = false;
      if (m.v != null) { mano = Math.max(0, +m.v || 0); applica(); return dillo(); }
      giri = Math.min(1.5, Math.max(.08, (mano ?? vel) / vel)); mano = null;
      rampa(1, 450);
    },
    loop(m) { segna(m.b > m.a + .4 ? { a: Math.max(0, m.a), b: m.b } : null); state(); },
    next() { go(); return mk.skipToNextItem(); },
    prev() { go(); return mk.currentPlaybackTime > 4 ? mk.seekToTime(0) : mk.skipToPreviousItem(); },
    seek: m => mk.seekToTime(m.t),
    vol: m => { mk.volume = m.v * m.v; state(); }, // l'orecchio non è lineare
    shuffle: () => { mk.shuffleMode = mk.shuffleMode ? 0 : 1; state(); },
    repeat: () => { mk.repeatMode = (mk.repeatMode + 2) % 3; state(); },
    queue: () => (mk.queue?.items || []).map(item),
  };

  window.larpDo = async m => {
    if (!mk) { if (m.rid) send({ ev: 'reply', rid: m.rid, error: 'player not ready' }); return; }
    try {
      const data = await cmds[m.cmd](m);
      if (m.rid) send({ ev: 'reply', rid: m.rid, data });
    } catch (e) {
      const error = String(e?.message || e?.name || e);
      send(m.rid ? { ev: 'reply', rid: m.rid, error } : { ev: 'log', text: 'error: ' + error });
    }
  };

  const wait = setInterval(() => {
    let i = null;
    try { i = window.MusicKit?.getInstance?.(); } catch {}
    if (!i) return;
    clearInterval(wait);
    mk = i;
    let brano;
    mk.addEventListener('nowPlayingItemDidChange', () => { // il pezzo segnato vale solo per il suo brano
      const id = mk.nowPlayingItem?.id;
      if (id !== brano) { brano = id; segna(null); }
      applica();
    });
    for (const e of ['loadedmetadata', 'ratechange', 'play']) document.addEventListener(e, applica, true); // il lettore di Apple rimette 1
    document.addEventListener('playing', () => { applica(); parti(); }, true);
    for (const e of ['nowPlayingItemDidChange', 'authorizationStatusDidChange', 'shuffleModeDidChange', 'repeatModeDidChange', 'playbackDurationDidChange', 'playbackVolumeDidChange'])
      mk.addEventListener(e, state);
    mk.addEventListener('playbackStateDidChange', settle);
    mk.addEventListener('playbackTimeDidChange', () => {
      const s = Math.floor(mk.currentPlaybackTime);
      if (s !== lastSec) { lastSec = s; send({ ev: 'time', t: ora(), d: mk.currentPlaybackDuration }); }
    });
    mk.addEventListener('playbackBitrateDidChange', () => { send({ ev: 'bitrate', v: mk.bitrate }); send({ ev: 'log', text: 'bitrate ' + mk.bitrate + ' kbps' }); });
    mk.addEventListener('mediaPlaybackError', e => send({ ev: 'log', text: 'playback error: ' + (e?.message || e?.name || e) }));
    ready();
    state();
  }, 50);
})();
