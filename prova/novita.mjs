// Prova le novità con mouse e tastiera veri su uno schermo finto. Senza account: anteprime da 90 secondi.
// uso: node prova/novita.mjs <cartella> [suono|vista|vetro|artista]   (senza gruppo li fa uno dopo l'altro: insieme scaldano troppo il PC)
import { spawn, execFileSync, execSync } from 'node:child_process';
import { mkdirSync, rmSync, existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { connect } from 'node:net';
const [radice, gruppo] = process.argv.slice(2);
if (!gruppo) {
  const esiti = []; for (const g of ['suono', 'vista', 'vetro', 'artista']) esiti.push(await new Promise(r => spawn('node', [process.argv[1], radice, g], { stdio: 'inherit' }).on('exit', r)));
  process.exit(esiti.some(Boolean) ? 1 : 0);
}
const out = `${radice}/${gruppo}`, data = out + '/dati', sock = out + '/s.sock', sleep = ms => new Promise(r => setTimeout(r, ms));
rmSync(data, { recursive: true, force: true }); rmSync(out + '/cartoline', { recursive: true, force: true }); mkdirSync(out, { recursive: true });
let bad = 0; const check = (n, ok, x = '') => { if (!ok) bad++; console.log(ok ? 'ok  ' : 'NO  ', `${gruppo}: ${n}`, x ?? ''); };
const cmd = c => new Promise(r => { let b = ''; const s = connect(sock, () => s.write(c + '\n')); s.on('data', d => b += d).on('end', () => r(b.trim())).on('error', () => r('')); });
const st = async (c = 'stato') => { try { return JSON.parse(await cmd(c)); } catch { return {}; } };
const until = async (f, ms = 8000) => { const e = performance.now() + ms; let s; do { s = await st(); if (f(s)) return s; await sleep(40); } while (performance.now() < e); return null; };
const foto = n => cmd(`foto:${out}/${n}.png`), quasi = (a, b, d) => Math.abs(a - b) <= d;
let schermo;
const x = (...a) => execFileSync('xdotool', a.map(String), { env: { ...process.env, DISPLAY: schermo[0], XAUTHORITY: schermo[1] } });
const clic = async (a, b, n = 1) => { x('mousemove', a, b); await sleep(120); x('click', n); await sleep(160); };
async function run(fn, chiudi = true) {
  const env = { ...process.env, LARP_DATA: data, LARP_SOCK: sock, LARP_PROVA: '1', LARP_MPRIS: 'larp_nov_' + gruppo, LARP_CHROME: '--mute-audio', LARP_FOTO: out + '/cartoline' };
  delete env.WAYLAND_DISPLAY; rmSync(out + '/schermo', { force: true });
  const p = spawn('xvfb-run', ['-a', '-s', '-screen 0 1400x900x24', 'sh', '-c', `echo "$DISPLAY $XAUTHORITY" > "${out}/schermo"; exec ./target/release/larp-music`], { stdio: 'inherit', env });
  const fine = new Promise(r => p.on('exit', r));
  while (!existsSync(sock) || !existsSync(out + '/schermo')) await sleep(20);
  schermo = readFileSync(out + '/schermo', 'utf8').trim().split(' ');
  await until(s => s.pronto && s.righe > 20, 15000);
  if ((await st()).quiete) await cmd('comando:calm');
  try { await fn(fine); } finally { if (chiudi) await cmd('chiudi'); }
  check('uscita pulita', await Promise.race([fine, sleep(9000).then(() => 'bloccata')]) === 0 && !execSync(`pgrep -f -- "user-data-di[r]=${data}/chrome" || true`).toString());
}
const suona = async q => { await cmd('cerca:' + q); await until(s => s.percorso === '~/search' && s.righe > 5); await cmd('tasto:invio'); return until(s => s.suona && s.pos > 1 && s.copertina && s.info.length, 12000); };

if (gruppo === 'suono') await run(async fine => {
  let s = await suona('one more time'); check('suona', s, s?.brano);
  // nastro
  await cmd('comando:tape 0.8'); s = await until(s => quasi(s.passo, .8, .001), 2000); check('nastro: arriva all’elemento audio, intonazione libera', s && !s.tono, s?.passo);
  await sleep(300); let a = await st(), t = performance.now(); await sleep(4000); let b = await st(); const v = (b.ora - a.ora) / ((performance.now() - t) / 1000);
  check('nastro: la canzone scorre davvero a 0,8', quasi(v, .8, .1), v.toFixed(2)); await foto('nastro');
  await cmd('tasto:>'); check('nastro: > accelera', quasi((await st()).vel, .85, .001)); await cmd('tasto:<'); await cmd('tasto:0'); check('nastro: 0 rimette normale', await until(s => s.vel === 1 && s.passo === 1, 1500));
  await cmd('comando:tape 1.2'); let n = (await st()).brano; await cmd('tasto:n');
  s = await until(s => s.brano !== n && s.suona && s.pos > 1); check('nastro: resta sul brano dopo', s && quasi(s.passo, 1.2, .001) && !s.tono, s?.passo);
  // freno
  await cmd('tasto:spazio'); s = await st(); check('freno: la pausa si vede subito', !s.suona && s.frena, s.giri);
  const giri = []; t = performance.now(); while ((s = await st()).frena && performance.now() - t < 4000) { giri.push(s.giri); await sleep(40); }
  const ms = performance.now() - t; check('freno: rallenta fino a fermarsi', giri.length > 5 && giri.every((g, i) => !i || g <= giri[i - 1] + .001) && giri.at(-1) < .4 && ms > 600 && ms < 1500, `${ms.toFixed(0)} ms, ${giri.map(g => g.toFixed(1)).join(' ')}`);
  s = await st(); await sleep(900); check('freno: poi è fermo', (await st()).pos === s.pos && !(await st()).suona);
  await cmd('tasto:spazio'); s = await until(s => s.suona && s.giri > .05 && s.giri < 1, 2500); check('play: riparte prendendo giri', s, s?.giri);
  check('play: arriva a velocità piena', await until(s => quasi(s.giri, 1.2, .001) && quasi(s.passo, 1.2, .001), 2500));
  a = await st(); await cmd('tasto:spazio'); await sleep(350); const meta = await st(); await cmd('tasto:spazio'); await sleep(60); const dopo = await st(); await sleep(1200); b = await st();
  check('play in frenata: riprende subito', meta.frena && dopo.suona && !dopo.frena && b.suona && quasi(b.giri, 1.2, .01) && b.ora - a.ora > .9, `${meta.giri.toFixed(2)} → ${dopo.giri.toFixed(2)} → ${b.giri.toFixed(2)}`);
  for (let i = 0; i < 7; i++) { await cmd('tasto:spazio'); await sleep(90); } await sleep(1800); s = await st(); await sleep(700); check('raffica di 7 play e pausa: finisce in pausa', !s.suona && (await st()).pos === s.pos);
  await cmd('tasto:spazio'); check('e riparte', await until(s => s.suona && quasi(s.giri, 1.2, .01), 3000)); await cmd('tasto:0');
  // loop
  await cmd('comando:loop 0:30 0:32'); await cmd('comando:jump 0:29'); await until(s => s.ora > 28.5 && s.ora < 31, 2500);
  let torna = 0, prima = 0, max = 0; for (t = performance.now(); performance.now() - t < 6500;) { s = await st(); if (s.ora < prima - 1) torna++; prima = s.ora; max = Math.max(max, s.ora); await sleep(50); }
  check('loop: ripete il pezzo', torna >= 2 && max < 33, `${torna} giri, massimo ${max.toFixed(1)}`); await foto('loop');
  await cmd('tasto:o'); check('loop: o lo toglie', (await until(s => !s.pezzo, 800)));
  await cmd('tasto:o'); check('loop: o segna l’inizio', (await st()).inizio_pezzo != null); await sleep(1300); await cmd('tasto:o'); s = await until(s => s.pezzo, 800); check('loop: o segna la fine', s && s.pezzo[1] - s.pezzo[0] > .9, s?.pezzo.map(v => v.toFixed(1)));
  await cmd('tasto:o'); x('mousemove', 120, 600, 'mousedown', 3); for (let i = 0; i < 8; i++) { x('mousemove', 120 + i * 14, 600); await sleep(40); } x('mouseup', 3); s = await until(s => s.pezzo, 1500);
  check('loop: tasto destro trascinato sulla barra', s && quasi(s.pezzo[0], (120 - 28) / 397 * s.dur, 1) && quasi(s.pezzo[1], (218 - 28) / 397 * s.dur, 1), s?.pezzo.map(v => v.toFixed(1)));
  await cmd('tasto:n'); check('loop: sparisce al cambio brano', await until(s => s.suona && !s.pezzo && s.pos > .5));
  // mano sul disco
  await cmd('comando:mode vinyl'); await cmd('tasto:f'); await sleep(700); const c = [590, 380], g = (k, r = 230) => [Math.round(c[0] + r * Math.cos(k)), Math.round(c[1] + r * Math.sin(k))];
  x('mousemove', ...g(-1.2)); await sleep(150); x('mousedown', 1); for (let i = 0; i < 4; i++) { x('mousemove', ...g(-1.2 + i * .012)); await sleep(50); } await sleep(900);
  a = await st(); await sleep(700); b = await st(); check('mano: il disco tenuto fermo ferma la musica', a.giri < .1 && b.passo === 0 && b.ora - a.ora < .15 && b.suona, `giri ${a.giri}, elemento audio ${b.passo}, avanzata ${(b.ora - a.ora).toFixed(2)}`); await foto('mano');
  const sv = []; for (let i = 0; i < 26; i++) { x('mousemove', ...g(-1.16 + i * .035)); await sleep(20); if (i > 10) sv.push((await st()).giri); } check('mano: trascinandolo la musica va con la mano', sv.some(v => v > .3 && v !== 1) && !sv.includes(1), sv.map(v => v.toFixed(1)).join(' '));
  x('mouseup', 1); check('mano: lasciato torna alla sua velocità', await until(s => s.giri === 1 && s.passo === 1 && s.suona, 2500)); await cmd('tasto:f');
  // autodistruzione
  s = await st('comando:self-destruct 25'); check('autodistruzione: conto', quasi(s.manca, 1500, 3), s.manca); await foto('conto'); check('autodistruzione: annulla', (await st('comando:self-destruct cancel')).manca == null);
  await cmd('tasto:z'); check('autodistruzione: tasto z', quasi((await st()).manca, 900, 2)); await cmd('bomba:8'); await sleep(200); await foto('conto-grande'); check('autodistruzione: z salva all’ultimo', (await st('tasto:z')).manca == null);
  await cmd('bomba:1.5'); await sleep(2300); s = await st(); check('autodistruzione: il nastro frena', !s.suona && s.giri < .9, s.giri);
  t = performance.now(); check('autodistruzione: si spegne da sola', await Promise.race([fine.then(() => true), sleep(6000)]), `${(performance.now() - t).toFixed(0)} ms`);
}, false);

if (gruppo === 'vista') {
  let salvate;
  await run(async () => {
    let s = await suona('one more time'); check('suona', s, s?.brano);
    // condividere: il link deve essere davvero negli appunti
    const appunti = () => execFileSync('python3', ['-c', "import gi; gi.require_version('Gtk', '3.0'); from gi.repository import Gtk, Gdk; print(Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD).wait_for_text())"], { env: { ...process.env, DISPLAY: schermo[0], XAUTHORITY: schermo[1], GDK_BACKEND: 'x11' }, stdio: ['ignore', 'pipe', 'ignore'] }).toString().trim();
    const mio = 'https://music.apple.com/it/song/' + s.info.find(i => i[0] === 'catalog')[1];
    await cmd('tasto:y'); await sleep(200); check('condividi: y copia il link del brano', appunti() === mio, mio); await foto('condividi');
    await clic(640, 237, 3); const altro = appunti(); check('condividi: tasto destro copia la riga, senza suonarla', /\/song\/\d+$/.test(altro) && altro !== mio && (await st()).brano === s.brano, altro);
    await clic(410, 568); check('condividi: la scritta share', appunti() === mio); check('condividi: comando', (await st('comando:share')).registro.at(-1) === mio);
    // galassia: pulsante, mouse, rotta
    await clic(53, 22); s = await until(s => s.dove === 'Galassia', 1500); check('galassia: pulsante', s && s.stelle >= 100 && s.artisti > 20, `${s?.stelle} stelle, ${s?.artisti} artisti`); await sleep(1700); await foto('galassia');
    const vol = s.vol; await cmd('guarda:0.5 0.9 1.7'); await sleep(500); s = await st();
    x('mousemove', 640, 200, 'mousedown', 1); for (let i = 1; i < 9; i++) { x('mousemove', 640 + i * 15, 200 + i * 4); await sleep(25); } x('mouseup', 1); let b = await st(); check('galassia: trascinando gira', b.vista[0] - s.vista[0] > .3 && b.vista[1] > s.vista[1], (b.vista[0] - s.vista[0]).toFixed(2));
    for (let i = 0; i < 5; i++) { x('click', 4); await sleep(50); } await sleep(900); s = await st(); check('galassia: la rotella avvicina e non tocca il volume', s.vista[2] < b.vista[2] - .1 && s.vol === vol, s.vista[2].toFixed(2));
    await cmd('comando:calm'); await cmd('guarda:0.5 1.2 1.95'); await sleep(500); s = await st(); // ferma: così le stelle non scappano dal mouse
    const m = s.mappa.find(([a, b, n], i) => a > 380 && a < 1100 && b > 110 && b < 480 && n !== s.brano && s.mappa.every(([c, d], j) => i === j || Math.hypot(a - c, b - d) > 26));
    x('mousemove', Math.round(m[0]), Math.round(m[1])); s = await until(s => s.sopra != null, 1500); check('galassia: passando sopra si legge il titolo', s, m[2]); await sleep(150); await foto('sopra');
    x('click', 1); s = await until(s => s.suona && s.brano === m[2] && s.pos > .3, 9000); check('galassia: il clic suona quella stella', s, s?.brano); check('galassia: la rotta è in coda', s?.rotta === 40, s?.rotta); await cmd('comando:calm'); await sleep(1800); await foto('rotta');
    const n = (await st()).seconda; await cmd('tasto:n'); check('galassia: poi suona la stella vicina', await until(s => s.brano === n && s.suona, 8000), n);
    check('galassia: esc esce', (await st('tasto:esc')).dove === 'Elenco'); check('galassia: comando', (await st('comando:galaxy')).dove === 'Galassia'); await cmd('tasto:u');
    // impostazioni
    await clic(288, 22); s = await until(s => s.dove === 'Impostazioni', 1500); check('impostazioni: pulsante', s); await until(v => v.fotogrammi > s.fotogrammi + 3, 3000); const com = JSON.stringify([s.prefs, s.modo, s.vera, s.quiete]);
    await clic(777, 170); s = await until(s => s.tema === 'matrix' && s.colore[1] > .9, 2000); check('impostazioni: tema dal vivo', s, s?.colore.map(v => v.toFixed(2)) ?? JSON.stringify([(await st()).tema, (await st()).dove, (await st()).colore])); await foto('impostazioni');
    await clic(1025, 170); s = await until(s => s.tema === 'cover', 1500); check('impostazioni: il tema copertina si sceglie col mouse', s); await sleep(800); await foto('impostazioni-copertina');
    await clic(1104, 170); s = await until(s => s.tema === 'glass' && s.vetro === 1, 2500); check('impostazioni: il tema di vetro si sceglie col mouse', s); await sleep(400); await foto('impostazioni-vetro'); await clic(1025, 170); await until(s => s.tema === 'cover' && s.vetro === 0, 2500);
    x('mousemove', 673, 397, 'mousedown', 1); x('mousemove', 500, 397); await sleep(120); x('mouseup', 1); await sleep(100); check('impostazioni: cursore', (await st()).prefs.pioggia < .3, (await st()).prefs.pioggia);
    const voci = [[1, 'modo'], [2, 'vera'], [4, 'faville'], [5, 'testi'], [6, 'fps60'], [7, 'vel'], [8, 'freno'], [9, 'riposo'], [10, 'scatola'], [12, 'quiete']], leggi = (s, k) => k in s.prefs ? s.prefs[k] : s[k], ferme = [];
    for (const [i, k] of voci) { s = await st('voce:' + i); const d = leggi(s, k), e = leggi(await st('tasto:destra'), k); if (d === e) ferme.push(k); } check('impostazioni: ogni voce cambia con le frecce', !ferme.length, ferme.join(' '));
    s = await until(s => quasi(s.passo, s.vel, .001) && s.vel > 1, 1500); check('impostazioni: il nastro si sente subito', s, s?.passo); await foto('impostazioni-cambiate');
    await clic(1100, 726); check('impostazioni: la stella apre il progetto', (await st()).registro.some(t => t === 'opening https://github.com/anthzny/larp-music'));
    await clic(505, 726); s = await st(); check('impostazioni: rimetti com’era', JSON.stringify([s.prefs, s.modo, s.vera, s.quiete]) === com); await sleep(700); await cmd('tasto:esc');
    // vetrina
    await cmd('comando:theme blood'); await cmd('comando:mode helix'); await sleep(700); const diverso = (a, b) => a === b ? '' : JSON.parse(a).map((v, i) => [v, JSON.parse(b)[i]].map(v => JSON.stringify(v))).filter(([a, b]) => a !== b).join(' invece di '), chi = s => JSON.stringify([s.prefs, s.modo, s.vera, s.largo, s.dove, s.vista, s.vel, s.pezzo, s.vol, s.colore]); let prima = chi(await st());
    await clic(226, 22); s = await st(); check('vetrina: pulsante', s.vetrina); await sleep(700); await foto('vetrina-1'); await cmd('avanti:20'); await sleep(900); await foto('vetrina-2'); await cmd('avanti:16'); await sleep(900); s = await st(); await foto('vetrina-3');
    x('search', '--name', '^larp-music$', 'windowfocus'); await sleep(150); x('key', 'f'); await sleep(900); s = await st(); check('vetrina: un tasto la ferma e non fa altro', !s.vetrina && chi(s) === prima, diverso(chi(s), prima));
    await cmd('comando:showcase'); check('vetrina: comando', (await st()).vetrina); await cmd('avanti:40'); await sleep(1900); s = await st(); check('vetrina: finisce da sola e tutto è com’era', !s.vetrina && chi(s) === prima);
    // cartolina
    const p = await cmd('cartolina'), q = await cmd('cartolina'); check('cartolina: salvata, e la seconda non copre la prima', existsSync(p) && existsSync(q) && p !== q && readdirSync(out + '/cartoline').length === 2, p.split('/').pop());
    const png = readFileSync(p); check('cartolina: immagine intera', png.readUInt32BE(16) === 1180 && png.readUInt32BE(20) === 760 && png.length > 1e5, `${png.readUInt32BE(16)}x${png.readUInt32BE(20)}`); check('dopo la cartolina la finestra è quella di prima', chi(await st()) === prima);
    // scatola nera
    await clic(141, 22); s = await until(s => s.dove === 'Scatola', 1500); check('scatola nera: pulsante, conta ascolti veri', s && s.ascoltato > 10 && s.ascoltato < 120, s?.ascoltato); await foto('scatola');
    await cmd('tasto:spazio'); await sleep(1500); const file = data + '/scatola-nera.jsonl', r = readFileSync(file, 'utf8').trim().split('\n').map(JSON.parse); check('scatola nera: righe sul disco', r.length >= 3 && r.every(r => r.nome && r.s >= 1), `${r.length} righe`);
    s = await st(); await sleep(1200); check('scatola nera: in pausa non conta', (await st()).ascoltato === s.ascoltato);
    await clic(620, 726); check('scatola nera: un clic solo non cancella', existsSync(file)); await clic(620, 726); s = await st(); check('scatola nera: due clic cancellano tutto', !existsSync(file) && s.ascoltato === 0, s.ascoltato);
    await clic(520, 726); await cmd('tasto:spazio'); await sleep(2500); s = await st(); check('scatola nera: spenta non conta', !s.prefs.scatola && s.suona && s.ascoltato === 0 && !existsSync(file)); await cmd('tasto:esc');
    await cmd('comando:theme ice'); await cmd('comando:tape 0.9'); await until(s => quasi(s.passo, .9, .001), 1500); salvate = JSON.stringify((await st()).prefs);
  });
  await run(async () => {
    let s = await st(); check('riavvio: scelte ricordate', JSON.stringify(s.prefs) === salvate && s.modo === 'helix' && s.colore[2] > .9, s.tema);
    await cmd('tasto:spazio'); s = await until(s => s.suona && s.pos > 0 && quasi(s.passo, .9, .001), 9000); check('riavvio: il nastro vale da subito', s, s?.passo);
    s = await st('tasto:u'); check('riavvio: ritrova la costellazione', s.rotta >= 35, s.rotta); await sleep(1700); await foto('riavvio');
  });
}
if (gruppo === 'vetro') await run(async () => {
  let s = await suona('one more time'), t = 1, parole = 0; check('suona', s, s?.brano);
  // un testo inventato, con le sillabe a tempo e una pausa in mezzo
  const frasi = ['Lights go down on the edge of town', 'I can hear the city breathing slow', 'Every window holds a different sound', 'And the night is letting go', 'We were running through the static', '', 'Hold on to the glow', 'Even when the signal fades', 'Turn it up and let it show', 'All the colours that we made', 'Falling like a satellite', 'Drawing circles in the rain'];
  const ttml = '<tt><body><div>' + frasi.map(f => { if (!f) { t += 8; return ''; } const da = t, w = f.split(' ').map(p => { const a = t; t += .3; parole++; return `<span begin="${a.toFixed(2)}" end="${t.toFixed(2)}">${p}</span>`; }).join(' '); t += .5; return `<p begin="${da.toFixed(2)}" end="${(t - .5).toFixed(2)}">${w}</p>`; }).join('') + '</div></body></tt>';
  writeFileSync(out + '/prova.ttml', ttml); const testo = () => cmd(`ttml:${out}/prova.ttml`), fermo = s => s.liquido.presenza === 1 && Math.abs(s.liquido.scarto) < 6; // la riga è alta 60: sullo schermo finto la molla ha pochi fotogrammi
  // tutta finestra
  await cmd('comando:theme glass'); check('tema', await until(s => s.tema === 'glass' && s.vetro === 1, 2500));
  await cmd('tasto:f'); await testo(); await cmd('comando:jump 0:05'); s = await until(fermo, 8000); check('testi a tutta finestra', s && s.liquido.righe === 12, JSON.stringify(s?.liquido)); await foto('largo');
  await cmd('comando:jump 0:01'); await until(s => s.ora < 3 && fermo(s), 3000); await sleep(400); await clic(200, 330); s = await st(); check('un clic su un verso ci salta', s.ora > 3.5 && s.ora < 20, s.ora?.toFixed(1));
  // riposo: le lastre sfumano, niente salti
  const passa = async (via, fine) => { const v = [], e = performance.now() + 2500; await cmd(via); do { v.push((await st()).veste); await sleep(15); } while (v.at(-1) !== fine && performance.now() < e); return v; };
  const giu = await passa('inattivo:61', 0), su = await passa('premi', 1), dolce = v => v.some(k => k > .05 && k < .95);
  check('riposo: i comandi sfumano e tornano', giu.at(-1) === 0 && su.at(-1) === 1 && dolce(giu) && dolce(su), `${giu.length} e ${su.length} letture`); await cmd('tasto:f');
  // galassia
  await cmd('tasto:u'); await testo(); await cmd('comando:jump 0:05'); s = await until(s => fermo(s) && s.liquido.posto === 1, 4000); check('galassia: fa posto ai testi', s); await sleep(500); await foto('galassia');
  const chi = s => JSON.stringify([s.liquido.presenza, s.liquido.posto, s.veste, s.dove]), prima = chi(await st()), p = await cmd('cartolina'); check('cartolina: salvata, poi tutto è dov’era', existsSync(p) && chi(await st()) === prima, p);
  // cambio di canzone: finché il testo nuovo non ha risposto la galassia non si muove
  await cmd('tasto:n'); const attesa = []; for (let e = performance.now() + 5000; performance.now() < e;) { s = await st(); if (s.versi === 0 && !s.info.length) attesa.push(s.liquido.posto); if (s.info.length && attesa.length) break; await sleep(8); }
  check('galassia: ferma mentre arriva il testo', attesa.length && attesa.every(k => k === 1), `${attesa.length} letture, minimo ${Math.min(...attesa)}`);
  check('galassia: senza testo torna al centro', await until(s => s.liquido.posto === 0, 3000));
  // animazioni ridotte: un fotogramma per parola, non uno al secondo
  await until(s => s.suona && s.pos > .5, 9000); await cmd('comando:calm'); await testo(); await cmd('comando:jump 0:01'); await sleep(900); let a = await st(); await sleep(3000); let b = await st();
  check('animazioni ridotte: le parole arrivano in tempo', b.quiete && b.fotogrammi - a.fotogrammi >= 9, `${b.fotogrammi - a.fotogrammi} fotogrammi in 3 secondi`); await foto('ridotte'); await cmd('comando:calm'); await cmd('tasto:u');
  // il resto dell'interfaccia
  await cmd('tasto:x'); await sleep(2200); await foto('scatola'); await cmd('tasto:esc'); await cmd('bomba:7.5'); await sleep(350); await foto('conto'); check('autodistruzione: z annulla', (await st('tasto:z')).manca == null);
  await cmd('tasto:?'); await sleep(500); await foto('tasti'); await cmd('tasto:esc'); await cmd('comando:theme ember'); check('si torna indietro', await until(s => s.vetro === 0 && s.tema === 'ember', 2500));
});
if (gruppo === 'artista') await run(async () => {
  const pagina = (n, ms = 12000) => until(s => s.pagina?.si_vede && s.pagina.pronta && (!n || s.pagina.nome.toLowerCase() === n), ms), tasti = async (t, n) => { for (let i = 0; i < n; i++) await cmd('tasto:' + t); };
  let s = await suona('one more time'); check('suona', s, s?.brano); const brano = s.brano;
  // cercarlo: con il nome esatto l'invio apre la sua pagina
  await cmd('cerca:daft punk'); s = await until(s => s.percorso === '~/search' && s.prima?.[0] === 'Daft Punk' && !s.prima[1]); check('ricerca: l’artista è in cima', s, s?.prima?.[0]); await sleep(900); await foto('ricerca');
  await cmd('tasto:invio'); s = await pagina('daft punk'); check('pagina: si apre', s && s.pagina.brani >= 10 && s.pagina.dischi >= 5 && s.pagina.simili > 3, JSON.stringify(s?.pagina)); check('pagina: il percorso dice dove si è', s?.percorso === '~/artists/Daft Punk', s?.percorso);
  check('pagina: la musica continua', s?.suona && s.brano === brano); check('pagina: arriva il volto', await until(s => s.pagina.volto && s.volto === 1, 6000)); await sleep(900); await foto('pagina');
  const id = s.pagina.id; check('pagina: resta sul disco', existsSync(`${data}/artisti/${id}.json`) && existsSync(`${data}/artisti/${id}.jpg`));
  // le frecce: canzoni, simili, dischi, e da capo
  await cmd('tasto:G'); s = await st(); check('tasti: G va ai dischi', s.pagina.fuoco === 'Dischi', s.pagina.fuoco); const recente = s.pagina.disco, pos = s.pos;
  await tasti('sinistra', 3); s = await st(); check('tasti: a sinistra si torna indietro negli anni', s.pagina.disco[1] < recente[1] && s.pos >= pos - .5, `${recente[1]} → ${s.pagina.disco[1]}`); await sleep(500); await foto('disco');
  await cmd('tasto:giu'); check('tasti: dopo i dischi si ricomincia', (await st()).pagina.fuoco === 'Brani'); await cmd('tasto:su'); check('tasti: e viceversa', (await st()).pagina.fuoco === 'Dischi');
  // un disco e ritorno, tutto dov'era
  const disco = (await st()).pagina.disco; await cmd('tasto:invio'); s = await until(s => !s.pagina && s.righe > 0 && s.prima?.[1]); check('disco: si apre', s, s?.percorso); await foto('album');
  await cmd('tasto:esc'); s = await pagina('daft punk', 1500); check('disco: esc torna allo stesso punto', s && s.pagina.fuoco === 'Dischi' && s.pagina.disco[0] === disco[0], JSON.stringify(s?.pagina.disco));
  // da un artista all'altro
  await cmd('tasto:su'); await cmd('tasto:destra'); s = await st(); const vicino = s.pagina.simile; check('simili: si scelgono con le frecce', s.pagina.fuoco === 'Simili', vicino);
  await cmd('tasto:invio'); s = await pagina(vicino.toLowerCase()); check('simili: si salta alla pagina', s && s.percorso === `~/artists/Daft Punk/${vicino}`, s?.percorso); await until(s => s.pagina?.volto != null, 6000); await sleep(900); await foto('vicino');
  const t = performance.now(); await cmd('tasto:esc'); s = await pagina('daft punk', 1500); check('indietro è immediato', s && performance.now() - t < 250, `${(performance.now() - t).toFixed(0)} ms`);
  // le altre schermate e ritorno
  await cmd('tasto:f'); s = await st(); check('f: tutta finestra', s.largo && !s.pagina.si_vede); await cmd('tasto:f'); check('f: ritorno', (await st()).pagina.si_vede);
  await cmd('tasto:x'); check('scatola nera', (await st()).dove === 'Scatola'); await cmd('tasto:esc'); check('scatola nera: ritorno', (await st()).pagina?.si_vede);
  await cmd('tasto:u'); s = await st(); check('galassia dalla pagina', s.dove === 'Galassia' && s.stelle > 0, s.stelle); await sleep(1500); await foto('galassia'); await cmd('tasto:esc'); check('galassia: ritorno', (await st()).pagina?.si_vede);
  // una canzone sua
  await cmd('tasto:g'); await tasti('giu', 2); const prima = (await st()).brano; await cmd('tasto:invio'); s = await until(s => s.suona && s.brano !== prima && s.pos > .3); check('canzone: invio la suona e la pagina resta', s?.pagina?.si_vede, s?.brano);
  const m = s.brano; await cmd('tasto:n'); check('canzone: poi viene la prossima della pagina', await until(s => s.suona && s.brano !== m && s.pagina?.si_vede));
  // col mouse: un disco sull'asse, e il nome sotto al titolo
  await sleep(600); x('mousemove', 300, 640); await sleep(200); let preso = 0; for (let a = 60; a < 1140 && !preso; a += 12) { x('mousemove', a, 640); await sleep(30); x('click', 1); await sleep(60); preso = !(await st()).pagina?.si_vede && a; } check('mouse: un clic sull’asse apre il disco', preso, preso);
  await until(s => s.righe > 0 && s.prima?.[1]); await cmd('tasto:esc'); await pagina('daft punk', 1500); await cmd('tasto:esc'); s = await until(s => s.percorso === '~/search'); check('esc: si torna alla ricerca', s && !s.pagina, s?.percorso);
  await sleep(500); await clic(50, 569); s = await pagina(); check('mouse: il nome sotto al titolo apre chi suona', s, s?.pagina.nome); await cmd('tasto:esc');
  await cmd('cerca:one more time'); s = await until(s => s.percorso === '~/search' && s.righe > 5 && s.registro.at(-1).includes('one more time')); await sleep(300); await cmd('tasto:giu'); await cmd('tasto:a'); s = await pagina(); check('a: apre l’artista della riga', s && s.percorso.startsWith('~/artists/'), s?.percorso);
  // casi difficili
  await cmd('comando:artist thasup'); s = await pagina('thasup'); check('senza album: mostra dove è ospite', s && s.pagina.brani > 5, s?.pagina.dischi); await sleep(700); await foto('senza-album');
  const p = (await st()).percorso; await cmd('comando:artist zzqxjw vvkq'); s = await until(s => s.registro.some(t => t.startsWith('no artist called')), 5000); check('nome inventato: lo dice e non si muove', s && s.percorso === p, (await st()).percorso);
  // leggera: in pausa non disegna niente
  await cmd('tasto:spazio'); await sleep(3500); const f = (await st()).fotogrammi; await sleep(3000); const g = (await st()).fotogrammi; check('in pausa la pagina è ferma', g - f <= 3, `${g - f} fotogrammi in 3 s`);
  await cmd('comando:theme glass'); await until(s => s.vetro === 1, 2500); await sleep(700); await foto('vetro');
});
process.exit(bad ? 1 : 0);
