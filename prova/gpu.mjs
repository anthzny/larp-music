// Consumi sul desktop vero, muto. uso: node prova/gpu.mjs <cartella> [scena… galassia]   (senza scene le misura tutte)
import { spawn, execSync } from 'node:child_process';
import { connect } from 'node:net'; import { mkdirSync } from 'node:fs';
const out = process.argv[2], sock = out + '/s.sock', sleep = ms => new Promise(r => setTimeout(r, ms)); mkdirSync(out, { recursive: true });
const cmd = c => new Promise(r => { let b = ''; const s = connect(sock, () => s.write(c + '\n')); s.on('data', d => b += d).on('end', () => r(b.trim())).on('error', () => r('')); });
const st = async () => { try { return JSON.parse(await cmd('stato')); } catch { return {}; } };
const until = async f => { for (let i = 0; i < 150; i++) { const s = await st(); if (f(s)) return s; await sleep(70); } };
const sh = c => execSync(c + ' 2>/dev/null || true', { shell: '/bin/bash' }).toString();
const p = spawn('./target/release/larp-music', [], { stdio: 'inherit', env: { ...process.env, LARP_DATA: out + '/dati', LARP_SOCK: sock, LARP_PROVA: '1', LARP_MPRIS: 'larp_prova', LARP_CHROME: '--mute-audio' } });
const cpu = q => { const f = sh(`cat /proc/${q}/stat`).split(') ')[1]?.split(' '); return f ? +f[11] + +f[12] : 0; };
const all = () => sh(`pgrep -f -- "user-data-di[r]=${out}/dati/chrome"`).split('\n').filter(Boolean);
const gpu = () => +sh('cat /sys/class/drm/card*/device/gpu_busy_percent | sort -n | tail -1');
const mem = q => +(sh(`cat /proc/${q}/smaps_rollup`).match(/^Pss:\s+(\d+)/m)?.[1] ?? 0) / 1024;
async function m(n) { const a = cpu(p.pid), c = all().reduce((s, q) => s + cpu(q), 0), s0 = await st(), f = s0.fotogrammi; let g = 0; for (let i = 0; i < 8; i++) { await sleep(500); g += gpu() / 8; }
  const s1 = await st(); console.log(n, `mouse ${((s1.mosse - s0.mosse) / 4).toFixed(0)}/s`, s1.cause.join(' ; ').slice(0, 160), `CPU app ${((cpu(p.pid) - a) / 4).toFixed(1)}% chrome ${((all().reduce((s, q) => s + cpu(q), 0) - c) / 4).toFixed(1)}% | GPU totale ${g.toFixed(0)}% | ${(((await st()).fotogrammi - f) / 4).toFixed(0)} fps | RAM app ${mem(p.pid).toFixed(0)} + chrome ${all().reduce((s, q) => s + mem(q), 0).toFixed(0)} MB`); }
await until(s => s.righe > 20); await sleep(3000); await m('fermo:   ');
await cmd('tasto:invio'); await until(s => s.suona && s.pos > 2); await m('ascolto: ');
await cmd('tasto:f'); await sleep(800); for (const x of process.argv[3] ? process.argv.slice(3) : ['ascii', 'tunnel', 'vinile', 'ologramma', 'globo', 'elica', 'città', 'galassia']) { await cmd(x === 'galassia' ? 'comando:galassia' : 'comando:modo ' + x); await m('largo ' + x + ':'); }
const done = new Promise(r => p.on('exit', r)); await cmd('chiudi'); console.log('uscita', await done);
process.exit(0);
