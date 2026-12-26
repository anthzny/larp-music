// Prova l'app vera su uno schermo finto, con un profilo usa e getta e senza account.
// uso: node prova/prova.mjs <cartella-risultati> [sola]   (sola = senza le novità, che durano altri 80 secondi)
import { spawn, execSync } from 'node:child_process';
import { mkdirSync, rmSync, existsSync, writeFileSync } from 'node:fs';
import { connect } from 'node:net';
const out = process.argv[2], data = out + '/dati', sock = out + '/s.sock', sleep = ms => new Promise(r => setTimeout(r, ms));
mkdirSync(out, { recursive: true }); rmSync(data, { recursive: true, force: true });
let bad = 0, pid = 0;
// Le novità (galassia, nastro, impostazioni…) si provano alla fine, una app per volta: insieme scaldano troppo il PC.
const novita = () => new Promise(r => spawn('node', [import.meta.dirname + '/novita.mjs', out + '/novita'], { stdio: 'inherit' }).on('exit', r));
 const check = (n, ok, x = '') => { if (!ok) bad++; console.log(ok ? 'ok  ' : 'NO  ', n, x ?? ''); };
const cmd = c => new Promise(r => { let b = ''; const s = connect(sock, () => s.write(c + '\n')); s.on('data', d => b += d).on('end', () => r(b.trim())).on('error', () => r('')); });
const st = async (c = 'stato') => { try { return JSON.parse(await cmd(c)); } catch { return {}; } };
const until = async (f, ms = 10000) => { const e = performance.now() + ms; let s; do { s = await st(); if (f(s)) return s; await sleep(60); } while (performance.now() < e); return null; };
const pids = () => execSync(`pgrep -f -- "user-data-di[r]=${data}/chrome" || true`, { shell: '/bin/bash' }).toString().split('\n').filter(Boolean).concat(pid || []);
const use = () => { const u = { pss: 0, app: 0, chrome: 0 }; for (const p of pids()) try { u.pss += +execSync(`cat /proc/${p}/smaps_rollup 2>/dev/null`).toString().match(/^Pss:\s+(\d+)/m)[1] / 1024; const s = execSync(`cat /proc/${p}/stat 2>/dev/null`).toString(); const f = s.split(') ')[1].split(' '); u[s.includes('(larp-music)') ? 'app' : 'chrome'] += +f[11] + +f[12]; } catch {} return u; };
async function run(fn) {
  const t0 = performance.now(), env = { ...process.env, LARP_DATA: data, LARP_SOCK: sock, LARP_PROVA: '1', LARP_MPRIS: 'larp_prova', LARP_CHROME: '--mute-audio' };
  delete env.WAYLAND_DISPLAY;
  const p = spawn('xvfb-run', ['-a', '-s', '-screen 0 1400x900x24', './target/release/larp-music'], { stdio: 'inherit', env });
  const done = new Promise(r => p.on('exit', c => r(c)));
  while (!existsSync(sock)) await sleep(20);
  await fn(() => Math.round(performance.now() - t0));
  await cmd('chiudi'); await sleep(150); await cmd(`foto:${out}/spegnimento.png`);
  check('chiusa la finestra si spegne tutto', await Promise.race([done, sleep(8000).then(() => 'bloccata')]) === 0 && !execSync(`pgrep -f -- "user-data-di[r]=${data}/chrome" || true`).toString());
}
await run(async since => {
  let s = await until(s => s.primo != null); check('finestra', s, s?.primo + ' ms'); pid = s.pid;
  if ((await st()).quiete) await cmd('comando:calm');
  check('accensione catodica comandabile', (await st('accensione')).accensione);
  s = await until(s => s.pronto); check('lettore pronto', s, since() + ' ms');
  s = await until(s => s.righe > 20); check('classifica', s, since() + ' ms');
  await cmd('cerca:one more time');
  s = await until(s => s.percorso === '~/search'); check('ricerca', s?.righe > 5, s?.registro.at(-1));
  await cmd('tasto:invio');
  s = await until(s => s.suona && s.pos >= 2 && s.copertina); check('suona, con copertina', s, s?.brano);
  check('riquadro di GNOME', execSync('busctl --user list --no-legend | grep -c larp_prova || true').toString().trim() === '1');
  await sleep(3000); check('foto', await cmd(`foto:${out}/ascolto.png`) === 'ok');
  const a = use(), f = (await st()).fotogrammi; await sleep(8000); const b = use(), g = (await st()).fotogrammi;
  check('ascolto entro circa 30 fps', (g - f) / 8 <= 32);
  console.log(`     in ascolto: PSS ${b.pss.toFixed(0)} MB, CPU chrome ${((b.chrome - a.chrome) / 8).toFixed(1)}%, ${((g - f) / 8).toFixed(0)} fotogrammi/s`);
  check('volume vero al 100', Math.abs((await st()).vol_vero - 1) < .01);
  await cmd('tasto:-'); await cmd('tasto:-'); await sleep(250); await cmd(`foto:${out}/volume.png`);
  s = await until(s => Math.abs(s.vol_vero - .81) < .01, 2000); check('volume giù: arriva fino all’audio', s && Math.abs(s.vol - .9) < .001, s?.vol_vero);
  await cmd('tasto:m'); check('muto', await until(s => s.muto && s.vol_vero === 0, 2000));
  await cmd('tasto:m'); check('di nuovo su', await until(s => !s.muto && Math.abs(s.vol_vero - .81) < .01, 2000));
  s = await until(s => s.info.length > 5, 4000); check('scheda del brano', s, s?.info.map(x => x[0]).join(' '));
  await cmd('tasto:i'); await sleep(3500); await cmd(`foto:${out}/intercetta.png`); await cmd('tasto:esc');
  await cmd('tasto:f'); await sleep(900); await cmd(`foto:${out}/largo.png`);
  writeFileSync(out + '/prova.ttml', '<tt><p begin="0" end="8">questo è un verso di prova</p><p begin="8" end="400">'+[...'ogni parola si accende mentre arriva'.split(' ')].map((w,i)=>`<span begin="${10+i*3}" end="${13+i*3}">${w}</span>`).join(' ')+'</p><p begin="400" end="500">il prossimo aspetta qui sotto</p></tt>');
  s = await st('ttml:' + out + '/prova.ttml'); check('testo a tempo', s.versi === 3 && s.verso === 1); await sleep(700); await cmd(`foto:${out}/testo.png`); await cmd('ttml:');
  for (const modo of ['ascii', 'tunnel', 'vinyl', 'hologram', 'globe', 'helix', 'city']) {
    check(`scena ${modo}`, (await st(`comando:mode ${modo}`)).modo === modo);
    await sleep(['ascii', 'tunnel', 'vinyl'].includes(modo) ? 120 : 700); check(`foto ${modo}`, await cmd(`foto:${out}/modo-${modo}.png`) === 'ok');
  }
  check('v cicla le scene', (await st('tasto:v')).modo === 'ascii');
  check('console si apre con :', (await st('tasto::')).console);
  check('tab completa', (await st('completa:mode vi')).comando_testo === 'mode vinyl');
  check('console rifiuta numeri invalidi', (await st('comando:volume NaN')).risposta.includes('does not exist'));
  check('console volume', Math.abs((await st('comando:volume 25')).vol - .25) < .001);
  check('console salto', (await st('comando:jump 0:10')).pos === 10);
  check('console risponde nel registro', (await st('comando:help')).registro.at(-1).includes('mode ascii'));
  await st('completa:over'); await sleep(250); await cmd(`foto:${out}/console.png`);
  check('console si chiude con esc', !(await st('tasto:esc')).console);
  await cmd('tasto:d');
  s = await until(s => s.letture_proc > 0 && s.rss_kib > 0 && s.fps != null, 2500);
  check('dossier con RAM e fps veri', s);
  await sleep(4200); s = await st(); check('telemetria di app e chrome', s.cpu.every(v => v != null) && s.ram.every(v => v > 10) && s.kb > 100, `${s.cpu.map(v => v?.toFixed(1))} %, ${s.ram.map(v => v.toFixed(0))} MB`);
  await cmd(`foto:${out}/dossier.png`);
  await cmd('tasto:d');
  const reads = (await st()).letture_proc;
  for (const key of ['su', 'su', 'giu', 'giu', 'sinistra', 'destra', 'sinistra', 'destra', 'b', 'a']) await cmd(`tasto:${key}`);
  check('konami attiva overdrive', (await st()).turbo_attivato);
  await sleep(650); await cmd(`foto:${out}/overdrive.png`);
  s = await st('comando:calm'); check('quiete ferma overdrive', s.quiete && s.overdrive === 0 && !s.frammenti);
  await cmd('comando:calm');
  check('riposo automatico dopo inattività', (await st('inattivo:61')).riposo);
  await sleep(500); await cmd(`foto:${out}/riposo.png`);
  check('input esce dal riposo', !(await st('tasto:v')).riposo);
  check('comando riposo', (await st('comando:idle')).riposo);
  await cmd('tasto:v'); await cmd('comando:mode ascii');
  check('nessuna lettura proc a pannello chiuso', (await st()).letture_proc === reads);
  await cmd('tasto:c'); await sleep(500); await cmd(`foto:${out}/vera.png`); await cmd('tasto:c'); await cmd('tasto:f');
  check('pagina dei tasti', (await st('tasto:?')).tasti); await sleep(100); await cmd(`foto:${out}/tasti.png`); check('esc la chiude', !(await st('tasto:esc')).tasti);
  const n = (await st()).brano; await cmd('comando:mode hologram'); await cmd('tasto:n');
  s = await until(s => s.brano !== n && s.frammenti); check('cambio a frammenti', s); await sleep(120); await cmd(`foto:${out}/cambio.png`); await cmd('comando:mode ascii');
  s = await until(s => s.brano !== n && s.suona); check('successiva', s, s?.brano); check('il volume resta', await until(s => Math.abs(s.vol_vero - s.vol ** 2) < .01, 2000));
  await cmd('tasto:spazio'); await sleep(1500); s = await st(); await sleep(1500); check('pausa', !s.suona && (await st()).pos === s.pos);
  await cmd('tasto:n'); await sleep(60); await cmd('tasto:spazio'); await sleep(3000); s = await st(); await sleep(1200); check('pausa durante il caricamento', !s.suona && (await st()).pos === s.pos, s.brano);
  await cmd('tasto:g');
  s = await st(); for (let i = 0; i < s.album; i++) await cmd('tasto:j');
  await cmd('tasto:invio'); s = await until(s => s.prima?.[1] && s.percorso !== '~/search'); check('album aperto', s, s?.percorso);
  await cmd('tasto:esc'); check('indietro', (await st()).percorso === '~/search');
  await sleep(5000); const c = use(), h = (await st()).fotogrammi; await sleep(4000); const d = use(), k = (await st()).fotogrammi;
  check('pausa senza animazione continua', k - h <= 3);
  console.log(`     in pausa: CPU app ${((d.app - c.app) / 4).toFixed(1)}%, chrome ${((d.chrome - c.chrome) / 4).toFixed(1)}%, ${k - h} fotogrammi in 4 s`);
});
await run(async () => {
  let s = await until(s => s.primo != null); check('secondo avvio: contenuto subito', s?.righe > 20 && s.brano, `${s?.primo} ms, ${s?.righe} righe, ${s?.brano}`);
  await cmd('tasto:,'); await until(s => s.pronto); await sleep(300); check('il lettore pronto non chiude le impostazioni', (await st()).dove === 'Impostazioni'); await cmd('tasto:esc'); await cmd('play');
  s = await until(s => s.suona); check('riprende l’ultima canzone', s, s?.brano);
});
if (process.argv[3] !== 'sola') { const n = await novita(); check('novità', n === 0); }
process.exit(bad ? 1 : 0);
