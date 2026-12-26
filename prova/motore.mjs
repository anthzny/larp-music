// Prova engine.js senza browser: pagina, elemento audio e MusicKit finti, un ambiente per caso.
// uso: node prova/motore.mjs   (ENGINE=<file> per provare una copia modificata)
import vm from 'node:vm';
import { readFileSync } from 'node:fs';
const src = new vm.Script(readFileSync(process.env.ENGINE || new URL('../engine.js', import.meta.url), 'utf8'), { filename: 'engine.js' });
const sleep = ms => new Promise(r => setTimeout(r, ms)), ambienti = [];
const finche = async (f, ms = 3000) => { const e = performance.now() + ms; while (!f()) { if (performance.now() > e) return false; await sleep(5); } return true; };

function ambiente(ritardi = {}) {
  const d = { play: 20, pause: 5, stop: 5, setQueue: 30, load: 40, seek: 15, skip: 30, ...ritardi };
  const errori = [], msg = [], chiamate = [], timer = new Set(), doc = [], suMk = {};
  const prova = f => { try { f(); } catch (e) { errori.push(e.name + ': ' + e.message); } };
  const emettiDoc = tipo => setTimeout(() => doc.forEach(([t, f, c]) => t === tipo && c && prova(() => f({ type: tipo, target: audio }))), 0);

  // Elemento audio come in Chrome: limiti di velocità, ratechange asincrono, currentTime che segue la velocità.
  let rate = 1, def = 1, base = 0, da = performance.now(), fermo = true;
  const valida = v => { if (!(v === 0 || (v >= .0625 && v <= 16))) throw new DOMException('velocità ' + v, 'NotSupportedError'); };
  const ora = () => base + (fermo ? 0 : (performance.now() - da) / 1000 * rate);
  const fissa = () => { base = ora(); da = performance.now(); };
  const audio = {
    preservesPitch: true, volume: 1,
    get playbackRate() { return rate; },
    set playbackRate(v) { valida(v); if (v === rate) return; fissa(); rate = v; emettiDoc('ratechange'); },
    get defaultPlaybackRate() { return def; },
    set defaultPlaybackRate(v) { valida(v); def = v; },
    get currentTime() { return ora(); },
    set currentTime(t) { base = t; da = performance.now(); },
    get paused() { return fermo; },
    suona(si) { fissa(); fermo = !si; if (si) { emettiDoc('play'); emettiDoc('playing'); } },
    carica() { base = 0; da = performance.now(); fermo = true; this.playbackRate = def; emettiDoc('loadedmetadata'); },
  };

  // MusicKit: ogni comando ha effetto dopo il suo ritardo; durante il caricamento pause() si perde.
  let coda = [], i = -1, st = 0, caricando = false, caricato = false;
  const emetti = (e, x) => (suMk[e] || []).forEach(f => prova(() => f(x)));
  const stato = s => { if (s === st) return; st = s; if (s !== 2 && !audio.paused) audio.suona(false); else if (s === 2) audio.suona(true); emetti('playbackStateDidChange'); };
  const brano = k => { i = k; caricato = false; audio.carica(); emetti('nowPlayingItemDidChange'); };
  const suona = async () => {
    if (caricato) return stato(2);
    caricando = true; stato(1);
    await sleep(d.load);
    caricando = false; caricato = true; stato(2);
  };
  const mk = {
    isAuthorized: true, storefrontId: 'it', bitrate: 256, volume: 1, shuffleMode: 0, repeatMode: 0,
    get playbackState() { return st; },
    get isPlaying() { return st === 2; },
    get nowPlayingItem() { return coda[i] && { id: coda[i], attributes: { name: coda[i] } }; },
    get currentPlaybackTime() { return audio.currentTime; },
    currentPlaybackDuration: 200,
    addEventListener: (e, f) => (suMk[e] ||= []).push(f),
    async play() { chiamate.push(['play', performance.now()]); await sleep(d.play); if (i >= 0 && st !== 2 && !caricando) await suona(); },
    async pause() {
      chiamate.push(['pause', performance.now()]); mk.suPausa?.();
      if (caricando) return;
      await sleep(d.pause);
      if (!caricando && [2, 6, 7, 8].includes(st)) stato(3);
    },
    async stop() { await sleep(d.stop); stato(4); },
    async setQueue({ songs, startWith = 0 }) {
      await sleep(d.setQueue);
      const via = songs.filter(x => x.startsWith('!')); // come Apple: ne manca uno e rifiuta tutta la coda
      if (via.length) throw Object.assign(Error('[mk-007] NOT_FOUND; One or more items could not be resolved: ' + via.join(', ')), mk.senzaDati ? {} : { data: via.map(id => ({ id, kind: 'song' })) });
      coda = songs; brano(startWith);
    },
    async seekToTime(t) {
      chiamate.push(['seek', performance.now(), t]);
      const prima = st;
      if (prima === 2) stato(6);
      await sleep(d.seek);
      audio.currentTime = t;
      if (prima === 2 && st === 6) stato(2);
    },
    async skipToNextItem() { return salta(1); },
    async skipToPreviousItem() { return salta(-1); },
  };
  async function salta(n) {
    const andava = st === 2;
    await sleep(d.skip);
    if (!coda[i + n]) return stato(5);
    brano(i + n);
    if (andava) await suona(); else stato(3);
  }

  const traccia = (crea, togli) => [(f, ms) => { const h = crea(() => prova(f), ms); timer.add(h); return h; }, h => { timer.delete(h); togli(h); }];
  const ctx = {
    location: { host: 'music.apple.com' }, performance, Date,
    MusicKit: { version: '3.0.0', getInstance: () => mk },
    larpSend: s => msg.push({ ...JSON.parse(s), q: performance.now() }),
    document: {
      querySelector: () => audio, querySelectorAll: () => [audio],
      addEventListener: (t, f, c) => doc.push([t, f, c === true || !!c?.capture]),
    },
  };
  [ctx.setTimeout, ctx.clearTimeout] = traccia(setTimeout, clearTimeout);
  [ctx.setInterval, ctx.clearInterval] = traccia(setInterval, clearInterval);
  ctx.window = ctx.top = ctx;
  vm.createContext(ctx);
  src.runInContext(ctx);

  const a = {
    mk, audio, msg, errori, chiamate,
    cmd: (cmd, x = {}) => { const p = ctx.larpDo({ cmd, ...x }); p.catch(e => errori.push(String(e))); return p; },
    stato: () => msg.findLast(m => m.ev === 'state'),
    quante: (n, dopo = 0) => chiamate.filter(c => c[0] === n && c[1] >= dopo).length,
    finisci: () => stato(5),
    avanza: () => { brano(i + 1); caricato = true; st = 3; stato(2); }, // passaggio naturale
    chiudi: () => timer.forEach(h => { clearTimeout(h); clearInterval(h); }),
  };
  ambienti.push(a);
  return a;
}

// Ambiente con un brano che suona a regime.
async function acceso(freno = 300, ritardi) {
  const a = ambiente(ritardi);
  if (!await finche(() => a.msg.some(m => m.ev === 'ready'))) throw Error('niente ready');
  a.cmd('freno', { ms: freno });
  a.cmd('play', { ids: ['a', 'b', 'c'] });
  if (!await finche(() => a.mk.isPlaying)) throw Error('non parte');
  await sleep(20);
  return a;
}
// Campiona la velocità vera ogni 8 ms finché f è falsa (o per ms).
async function campiona(a, ms, f = () => false) {
  const v = [a.audio.playbackRate], e = performance.now() + ms;
  while (!f() && performance.now() < e) { await sleep(8); v.push(a.audio.playbackRate); }
  return v;
}
const cala = v => v.every((x, i) => !i || x <= v[i - 1] + 1e-9), sale = v => v.every((x, i) => !i || x >= v[i - 1] - 1e-9);
const f2 = v => +v.toFixed(3);
const com = a => `isPlaying=${a.mk.isPlaying} st=${a.mk.playbackState} playing=${a.stato()?.playing} v=${f2(a.audio.playbackRate)}`;
const giusto = (a, suona) => a.mk.isPlaying === suona && a.stato().playing === suona && (!suona || a.audio.playbackRate === 1);

const casi = [];
const caso = (nome, f) => casi.push([nome, f]);

caso('pausa col freno', async ok => {
  const a = await acceso(400), t0 = performance.now();
  a.cmd('toggle');
  ok('lo stato dice subito playing false', a.stato().playing === false && a.stato().q >= t0 && a.mk.isPlaying, com(a));
  const v = await campiona(a, 1500, () => !a.mk.isPlaying), durata = performance.now() - t0;
  ok('rallenta in modo monotono', cala(v) && v.length > 15 && v.at(-1) < .2, v.map(f2).join(' '));
  ok('va in pausa solo alla fine', a.quante('pause') === 1 && a.chiamate.find(c => c[0] === 'pause')[1] - t0 > 370 && !a.mk.isPlaying, `dopo ${durata | 0} ms`);
  await sleep(100);
  ok('dopo la frenata resta fermo', giusto(a, false) && !a.stato().frena, com(a));
});

caso('play durante la frenata', async ok => {
  const a = await acceso(600);
  a.cmd('toggle');
  await sleep(350);
  const prima = a.audio.playbackRate, n = a.msg.length, t0 = performance.now();
  let fermato = false;
  a.cmd('toggle');
  const subito = a.audio.playbackRate, v = await campiona(a, 700, () => (fermato ||= !a.mk.isPlaying, false));
  ok('nessun mk.pause e mai fermo', !fermato && !a.quante('pause', t0), com(a));
  ok('risale da dove era senza saltare', Math.abs(subito - prima) < .02 && prima < .8 && sale(v) && v.at(-1) === 1, `prima ${f2(prima)} poi ${v.slice(0, 8).map(f2)}`);
  const g = a.msg.slice(n).filter(m => m.ev === 'giri').map(m => m.v);
  ok('i messaggi giri non saltano alla velocità piena', g[0] < prima + .2 && sale(g), `prima ${f2(prima)}, messaggi ${g.slice(0, 5).map(f2)}`);
});

// Raffiche: [numero di pressioni, intervalli in ms]. Pari = torna com'era.
for (const [lenta, ritardi] of [[false, {}], [true, { pause: 150 }]])
  for (const [freno, n, passi] of [[300, 6, [30, 50, 80]], [300, 7, [80, 30, 50]], [60, 10, [70, 40]], [60, 11, [40, 70]], [0, 8, [30, 60]], [0, 9, [60, 30]]])
    caso(`raffica ${n} freno ${freno}${lenta ? ' pause() lenta' : ''}`, async ok => {
      const a = await acceso(freno, ritardi);
      for (let k = 0; k < n; k++) { a.cmd('toggle'); await sleep(passi[k % passi.length]); }
      await sleep(freno + 500);
      ok('stato finale', giusto(a, n % 2 === 0), com(a));
    });

for (const [nome, ritardi] of [['', { pause: 5 }], [' con pause() lenta', { pause: 150 }]])
  caso('play alla fine della frenata' + nome, async ok => {
    // Istanti: ms dal primo toggle, oppure "+n" = n ms dopo la chiamata a mk.pause.
    const istanti = [170, 190, 200, 210, 220, 230, 250, '+0', '+2', '+15', '+60', '+120', '+170'], male = [];
    await Promise.all(istanti.map(async q => {
      const a = await acceso(200, ritardi);
      let chiesto;
      const arrivato = new Promise(r => { if (typeof q === 'string') a.mk.suPausa = () => { a.mk.suPausa = null; setTimeout(r, +q); }; else chiesto = r; });
      a.cmd('toggle');
      if (chiesto) setTimeout(chiesto, q);
      await arrivato;
      a.cmd('toggle');
      await sleep(700);
      if (!giusto(a, true)) male.push(`[${q}: ${com(a)}]`);
    }));
    ok('resta in play a velocità piena', !male.length, male.join(' '));
  });

for (const [quando, ms] of [['in setQueue', 10], ['nel caricamento', 130]]) {
  caso('pausa ' + quando, async ok => {
    const a = await acceso(300, { load: 250, setQueue: 80 });
    a.cmd('play', { ids: ['x'] });
    await sleep(ms);
    a.cmd('toggle');
    await sleep(800);
    ok('finisce in pausa', giusto(a, false), com(a));
    a.cmd('toggle');
    await sleep(500);
    ok('il play dopo riparte', giusto(a, true), com(a));
  });
  caso('pausa e play ' + quando, async ok => {
    const a = await acceso(300, { load: 250, setQueue: 80 });
    a.cmd('play', { ids: ['x'] });
    await sleep(ms);
    a.cmd('toggle'); await sleep(30); a.cmd('toggle');
    await sleep(800);
    ok('finisce in play', giusto(a, true), com(a));
  });
}

for (const [nome, cmd, x, id] of [['next', 'next', {}, 'b'], ['prev', 'prev', {}, 'a'], ['play di un altro brano', 'play', { ids: ['z'] }, 'z']])
  caso(nome + ' durante la frenata', async ok => {
    const a = await acceso(500);
    if (cmd === 'prev') { a.cmd('next'); await finche(() => a.mk.nowPlayingItem.id === 'b' && a.mk.isPlaying); }
    a.cmd('toggle');
    await sleep(300);
    const t0 = performance.now();
    a.cmd(cmd, x);
    ok('subito a velocità piena', a.audio.playbackRate === 1, com(a));
    await sleep(700);
    ok('suona il brano giusto', giusto(a, true) && a.mk.nowPlayingItem.id === id, com(a) + ' id=' + a.mk.nowPlayingItem.id);
    ok('la vecchia frenata non mette in pausa', cmd === 'play' || !a.quante('pause', t0));
  });

caso('freno a 0', async ok => {
  const a = await acceso(0);
  a.cmd('toggle');
  ok('mk.pause subito', a.quante('pause') === 1 && a.audio.playbackRate === 1 && a.stato().playing === false, com(a));
  await sleep(50);
  a.cmd('toggle');
  const v = await campiona(a, 150);
  ok('riparte a velocità piena', v.every(x => x === 1) && a.mk.isPlaying, v.join(' '));
});

caso('comando pausa con ms', async ok => {
  const a = await acceso(100);
  let t0 = performance.now();
  a.cmd('pausa', { ms: 500 });
  await finche(() => !a.mk.isPlaying);
  ok('dura quanto chiesto', performance.now() - t0 > 470 && performance.now() - t0 < 900, `${(performance.now() - t0) | 0} ms`);
  a.cmd('pausa', { ms: 500 });
  await sleep(100);
  ok('già in pausa resta in pausa', giusto(a, false), com(a));
  a.cmd('toggle');
  await sleep(300);
  a.cmd('pausa', { ms: 0 });
  await sleep(30);
  ok('ms 0 è immediata', giusto(a, false) && a.audio.playbackRate === 1, com(a));
});

caso('nastro', async ok => {
  const a = await acceso();
  a.cmd('nastro', { v: .8 });
  const bene = () => a.audio.playbackRate === .8 && a.audio.defaultPlaybackRate === .8 && a.audio.preservesPitch === false;
  ok('0,8 e intonazione non conservata', bene() && a.stato().vel === .8, com(a));
  a.cmd('next');
  await finche(() => a.mk.nowPlayingItem.id === 'b' && a.mk.isPlaying);
  await sleep(30);
  ok('resta dopo next', bene(), com(a));
  a.avanza();
  await sleep(30);
  ok('resta al cambio brano naturale', bene() && a.mk.nowPlayingItem.id === 'c', com(a));
  a.audio.playbackRate = 1;
  await sleep(20);
  ok('Apple rimette 1: torna 0,8', bene(), com(a));
  a.audio.defaultPlaybackRate = 1; a.audio.playbackRate = 1; a.audio.preservesPitch = true;
  await sleep(20);
  ok('Apple rimette tutto: torna 0,8', bene(), com(a));
  a.cmd('toggle'); await sleep(450); a.cmd('toggle'); await sleep(400);
  ok('dopo pausa e play torna a 0,8', bene() && a.mk.isPlaying, com(a));
  a.cmd('nastro', { v: 9 }); const alto = a.audio.playbackRate;
  a.cmd('nastro', { v: .1 }); const basso = a.audio.playbackRate;
  ok('limiti 0,5 e 1,5', alto === 1.5 && basso === .5, `${alto} ${basso}`);
});

caso('mano sul disco', async ok => {
  const a = await acceso();
  a.cmd('mano', { v: 0 });
  const t = a.audio.currentTime;
  await sleep(150);
  ok('ferma il disco senza pausa', a.audio.playbackRate === 0 && a.mk.isPlaying && Math.abs(a.audio.currentTime - t) < .01 && !a.quante('pause'), com(a));
  a.cmd('mano', { v: .03 }); const lento = a.audio.playbackRate;
  a.cmd('mano', { v: 10 }); const forte = a.audio.playbackRate;
  a.cmd('mano', { v: 0 });
  ok('limiti della mano', lento === 0 && forte === 4, `${lento} ${forte}`);
  a.cmd('mano');
  const v = await campiona(a, 700);
  ok('lasciato riprende giri', sale(v) && v[0] < .2 && v.at(-1) === 1, v.map(f2).join(' '));
});

caso('mano mentre è in pausa o frena', async ok => {
  const a = await acceso(400);
  a.cmd('toggle');
  await sleep(100);
  a.cmd('mano', { v: 2 }); a.cmd('mano');
  const v = await campiona(a, 600);
  ok('in frenata non fa nulla', cala(v) && !a.mk.isPlaying, v.map(f2).join(' '));
  const prima = a.audio.playbackRate, t0 = performance.now();
  a.cmd('mano', { v: 2 }); a.cmd('mano');
  await sleep(100);
  ok('in pausa non fa nulla', a.audio.playbackRate === prima && !a.mk.isPlaying && !a.quante('play', t0), com(a));
});

caso('pausa con la mano sul disco', async ok => {
  const a = await acceso(400);
  a.cmd('mano', { v: 0 });
  await sleep(50);
  a.cmd('toggle');
  const v = await campiona(a, 700);
  ok('il disco fermo non riparte per frenare', Math.max(...v) <= .0625 && !a.mk.isPlaying, v.slice(0, 10).map(f2).join(' '));
});

async function conLoop() {
  const a = await acceso(150);
  await a.cmd('seek', { t: 1 });
  a.cmd('loop', { a: 1, b: 1.5 });
  return a;
}
caso('loop', async ok => {
  const a = await conLoop();
  let max = 0;
  await campiona(a, 1300, () => (max = Math.max(max, a.audio.currentTime), false));
  ok('torna ad A', a.quante('seek') >= 3 && max < 1.65 && a.mk.isPlaying && a.stato().playing, `salti ${a.quante('seek') - 1} max ${f2(max)}`);
  a.cmd('next');
  await finche(() => a.mk.nowPlayingItem.id === 'b' && a.mk.isPlaying);
  const t0 = performance.now();
  await sleep(1800);
  ok('sparisce al cambio brano', a.stato().loop === null && !a.quante('seek', t0), JSON.stringify(a.stato().loop));
});
caso('loop non valido', async ok => {
  const a = await conLoop();
  for (const x of [{ a: 2, b: 2.3 }, { a: 3, b: 1 }, {}]) {
    a.cmd('loop', { a: 1, b: 1.5 });
    a.cmd('loop', x);
    ok('toglie il pezzo ' + JSON.stringify(x), a.stato().loop === null);
  }
  const t0 = performance.now();
  await sleep(800);
  ok('nessun salto', !a.quante('seek', t0));
});
caso('pausa con un loop', async ok => {
  const a = await conLoop();
  await sleep(200);
  a.cmd('toggle');
  await sleep(400);
  const t0 = performance.now();
  await sleep(600);
  ok('in pausa e nessun salto', giusto(a, false) && !a.quante('seek', t0), com(a));
  a.cmd('toggle');
  await sleep(1000);
  ok('al play il loop riprende', giusto(a, true) && a.quante('seek', t0) >= 1 && a.audio.currentTime < 1.65, com(a) + ' t=' + f2(a.audio.currentTime));
});

// Brani tolti da Apple Music (id con «!»): si saltano, il resto della coda suona.
for (const [nome, ids, start, at, id, t] of [
  ['uno sparito più avanti', ['a', 'b', '!x', 'c'], 1, 40, 'b', 40],
  ['uno sparito prima di quello scelto', ['!x', 'a', 'b', 'c'], 2, 0, 'b', 0],
  ['sparito quello scelto', ['a', '!x', '!y', 'b'], 1, 40, 'b', 0],
])
  for (const senzaDati of [false, true])
    caso(nome + (senzaDati ? ', id solo nel messaggio' : ''), async ok => {
      const a = await acceso(300, { setQueue: 60 });
      a.mk.senzaDati = senzaDati;
      a.cmd('play', { ids, start, at });
      await sleep(600);
      ok('suona il brano giusto', giusto(a, true) && a.mk.nowPlayingItem.id === id, com(a) + ' id=' + a.mk.nowPlayingItem.id);
      ok('parte dal punto giusto', a.audio.currentTime >= t && a.audio.currentTime < t + 1, 't=' + a.audio.currentTime);
      const m = a.msg.findLast(m => m.ev === 'saltati');
      ok('dice quali ha saltato', JSON.stringify(m?.ids) === JSON.stringify(ids.filter(x => x[0] === '!')), JSON.stringify(m));
      ok('nessun errore nel registro', !a.msg.some(m => m.ev === 'log' && /error/.test(m.text)));
    });
caso('spariti tutti da quello scelto in poi', async ok => {
  const a = await acceso(300);
  a.cmd('play', { ids: ['a', '!x', '!y'], start: 1 });
  await sleep(300);
  ok('resta fermo e lo dice subito', giusto(a, false) && a.msg.findLast(m => m.ev === 'saltati')?.fine === true, com(a));
});
caso('coda lenta con uno sparito', async ok => {
  const a = await acceso(300, { setQueue: 1500 });
  a.cmd('play', { ids: ['!x', 'z'], start: 1 });
  await sleep(4200);
  ok('la seconda prova non viene messa in pausa', giusto(a, true) && a.mk.nowPlayingItem.id === 'z', com(a));
});
caso('play di un altro brano mentre salta', async ok => {
  const a = await acceso(300, { setQueue: 80 });
  a.cmd('play', { ids: ['!x', 'b'], start: 1 });
  await sleep(40);
  a.cmd('play', { ids: ['z'] });
  await sleep(700);
  ok('vince l\'ultimo chiesto', giusto(a, true) && a.mk.nowPlayingItem.id === 'z', com(a) + ' id=' + a.mk.nowPlayingItem.id);
});

caso('fine coda', async ok => {
  const a = await acceso();
  await sleep(2700);
  a.finisci();
  ok('playing torna false', giusto(a, false), com(a));
});
caso('fine coda appena partito', async ok => {
  const a = await acceso();
  a.finisci();
  await sleep(2800);
  ok('playing torna false entro 2,6 s', giusto(a, false), com(a));
});

let male = 0;
await Promise.all(casi.map(async ([nome, f]) => {
  const righe = [], mie = ambienti.length;
  const ok = (n, v, x = '') => { if (!v) male++; righe.push(`${v ? 'ok ' : 'NO '} ${nome}: ${n}${v ? '' : '  ' + x}`); };
  let limite;
  try { await Promise.race([f(ok), new Promise((_, no) => limite = setTimeout(() => no(Error('tempo scaduto')), 10000))]); }
  catch (e) { ok('il caso finisce', false, e.message); }
  clearTimeout(limite);
  console.log(righe.join('\n'));
}));
const errori = [...new Set(ambienti.flatMap(a => a.errori))];
if (errori.length) male++;
console.log(errori.length ? 'NO ' : 'ok ', 'nessun errore (velocità rifiutate comprese)', errori.slice(0, 5).join(' | '));
ambienti.forEach(a => a.chiudi());
console.log(male ? `${male} controlli falliti` : 'tutto a posto');
process.exit(male ? 1 : 0);
