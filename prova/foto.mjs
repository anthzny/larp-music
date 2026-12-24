// Foto veloci sullo schermo finto. uso: node prova/foto.mjs <cartella> scena [scena…] [nome=comando;comando;900 …]
// Un numero aspetta quei millisecondi, gli altri comandi sono quelli del socket di prova (tasto:u, comando:theme matrix…).
import { spawn } from 'node:child_process'; import { connect } from 'node:net'; import { mkdirSync } from 'node:fs';
const [out, ...modi] = process.argv.slice(2), sock = out + '/s.sock', sleep = ms => new Promise(r => setTimeout(r, ms)); mkdirSync(out, { recursive: true });
const cmd = c => new Promise(r => { let b = ''; const s = connect(sock, () => s.write(c + '\n')); s.on('data', d => b += d).on('end', () => r(b.trim())).on('error', () => r('')); });
const until = async f => { for (let i = 0; i < 200; i++) { try { if (f(JSON.parse(await cmd('stato')))) return; } catch {} await sleep(60); } throw 'mai pronto: ' + f + (await cmd('stato')).replace(/.*"brano"/, '"brano"'); };
const env = { ...process.env, LARP_DATA: out + '/dati', LARP_SOCK: sock, LARP_PROVA: '1', LARP_MPRIS: 'larp_foto', LARP_CHROME: '--mute-audio' }; delete env.WAYLAND_DISPLAY;
const p = spawn('xvfb-run', ['-a', '-s', '-screen 0 1400x900x24', './target/release/larp-music'], { stdio: 'inherit', env }), done = new Promise(r => p.on('exit', r));
try {
  await until(s => s.righe > 20); await cmd('cerca:' + (process.env.CERCA || 'random access memories')); await until(s => s.percorso === '~/search'); await cmd('tasto:invio'); await until(s => s.suona && s.pos > 1 && s.copertina);
  for (const m of modi) {
    if (m.includes('=')) { const [n, l] = m.split(/=(.*)/s); for (const c of l.split(';')) /^\d+$/.test(c) ? await sleep(+c) : await cmd(c); await cmd(`foto:${out}/${n}.png`); continue; }
    await cmd('comando:mode ' + m); await sleep(900); await cmd(`foto:${out}/${m}-piccola.png`); await cmd('tasto:f'); await sleep(1100); await cmd(`foto:${out}/${m}.png`); await cmd('tasto:f'); await sleep(600); }
} finally { await cmd('chiudi'); await Promise.race([done, sleep(6000)]); p.kill(); }
