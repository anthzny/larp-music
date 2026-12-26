# larp-music
[README in English](README.md)

Apple Music per Linux: finestra nativa in Rust disegnata dalla scheda video, Chrome invisibile dietro solo per l'audio protetto (Widevine). Servono Google Chrome e, per le canzoni intere, un abbonamento Apple Music. L'interfaccia e i comandi sono in inglese.

`./installa.sh` compila e installa. `larp-music play|next|prev` comanda l'app aperta.

Tasti: `/` cerca · `j` `k` o frecce · Invio apre o suona · Esc indietro · spazio pausa · `n` `p` · ← → 10 secondi · `+` `-` o rotella volume · `m` muto · `s` casuale · `a` artista · `r` ripeti · `f` copertina a tutta finestra · `c` copertina vera o ASCII · `l` registro · `1`-`7` sezioni.

- `src/engine.rs` Chrome su due pipe private, `engine.js` dentro la pagina di Apple
- `src/app.rs` interfaccia (egui), `src/gfx.rs`, `src/scena.glsl` e `src/nuvola.glsl` scena, `src/regia.rs` effetti e telemetria
- `src/vetro.rs`, `src/vetro.glsl`, `src/lastra.glsl`, `src/lettere.glsl` il vetro; `src/app/lastre.rs` dove sta nell'interfaccia, `src/app/liquido.rs` i testi
- `src/app/` funzioni nuove (nastro, cielo, impostazioni, vetrina, nera), `src/galassia.rs`, `src/scatola.rs`, `src/tema.rs`, `src/stelle.glsl`
- `src/artista.rs` i dati di un artista, `src/app/artista.rs` la sua pagina, `src/app/immagini.rs` volti e copertine piccole
- `src/testi.rs` lettura dei testi TTML
- `src/dati.rs` righe e memoria su disco, `src/main.rs` avvio, tasti multimediali, istanza unica

Prove, una per volta (sono pesanti): `cargo test --release`, `node prova/motore.mjs`, e dopo la compilazione `node prova/prova.mjs <cartella> sola` e `node prova/novita.mjs <cartella> suono`, `vista`, `vetro` o `artista` (schermo finto, senza account). `node prova/gpu.mjs <cartella>` misura i consumi veri aprendo una finestra muta.

Funzioni (tutte anche nella barra in alto o nel terminale):
- **Galassia** (`u`): la tua musica come stelle 3D, raggruppate per artista. Trascina per girare, rotella per lo zoom, passa sopra per leggere, clic per suonare. La coda prosegue con le stelle vicine e la rotta si vede come una costellazione. Senza account mostra la classifica.
- **Pagina artista** (`a`, il nome cercato con `/`, il nome sotto al titolo o `:artist <nome>`): il volto in caratteri, le canzoni più ascoltate e tutta la carriera su un asse del tempo, dove ogni album è alto quanto il numero dei suoi brani. Da lì si salta agli artisti simili, ed Esc ripercorre la strada all'indietro.
- **Nastro** (`<` `>`, `0` normale, `:tape 0.8`): velocità da 0,5 a 1,5, l'intonazione la segue. La pausa frena come un giradischi e il play riparte prendendo giri. Nella scena vinile a tutta finestra il disco si ferma e si trascina con la mano.
- **Loop** (`o` inizio, `o` fine, `o` via; oppure tasto destro trascinato sulla barra; `:loop 0:30 0:42`).
- **Autodistruzione** (`z`, `:self-destruct 25`, `:self-destruct song`): conto alla rovescia, frenata e spegnimento da tubo catodico. `z` la annulla.
- **Scatola nera** (`x`): statistiche d'ascolto vere, solo su questo computer. Si spegne e si cancella da lì.
- **Vetrina** (`w`): circa 40 secondi in cui l'app si esibisce da sola. Qualsiasi tasto la ferma e tutto torna com'era.
- **Cartolina** (`e`): salva scena e titolo in `~/Pictures/larp-music`.
- **Condividi** (`y`, `:share` o la scritta `share` accanto all'artista): copia il link Apple Music della canzone. Col tasto destro su una riga dell'elenco si copia quella.
- **Impostazioni** (`,`): temi (ember, violet, matrix, ice, blood, cover, glass), scena, pioggia, scintille, testi, 30 o 60 fotogrammi, nastro e freno, riposo, scatola nera, registro, animazioni ridotte. Anteprima dal vivo e «undo changes».

Chicche:
- `v` cambia scena: ascii, tunnel, vinyl e quattro nuvole 3D di 40.000 glifi: hologram, globe, helix, city. Resta quella scelta anche al riavvio.
- `:` terminale con completamento (`Tab`): `galaxy`, `settings`, `black box`, `showcase`, `postcard`, `share`, `theme`, `tape`, `loop`, `self-destruct`, `search`, `artist`, `mode`, `volume`, `mute`, `lyrics`, `intercept`, `jump`, `overdrive`, `idle`, `dossier`, `calm`, `star`, `keys`, `help`.
- `d` telemetria vera, una lettura al secondo e solo a pannello aperto: CPU e RAM di app e Chrome da `/proc`, audio scaricato, bitrate, licenza Widevine, scheda video.
- `t` testi a tempo, a tutta finestra e nella galassia (servono l'account e un brano che li abbia). Nella galassia e nel tema `glass` sono lettere di vetro che si accendono sillaba per sillaba; un clic su un verso porta lì.
- `:theme glass`: tutta l'interfaccia diventa vetro che rifrange la scena, con i colori dell'album.
- `i` intercetta: scheda del brano dal catalogo Apple (autori, etichetta, ISRC, UPC, formati).
- `?` pagina dei tasti. Codice Konami o `:overdrive`: caleidoscopio per 8 secondi.
- Dopo 60 secondi senza toccare nulla (si cambia nelle impostazioni), mentre suona, parte il riposo: resta solo il titolo e le scene si alternano ogni 40 secondi.
- `:calm` riduce le animazioni (all'avvio segue GNOME). In pausa non si disegna nulla di continuo.

Le scene non reagiscono al suono: l'audio è protetto e non si può analizzare.

Il test `node prova/prova.mjs <cartella>` controlla le chicche e salva `modo-ascii.png`, `modo-tunnel.png`, `modo-vinyl.png`, `modo-hologram.png`, dossier, overdrive e riposo. Il socket di prova (`LARP_PROVA=1`) accetta anche `comando:...`, `completa:...`, `inattivo:61`, `accensione`; il JSON espone modo, console, quiete, riposo, overdrive, accensione, frammenti e misure del dossier. `inattivo` modifica solo l’orologio dell’inattività per evitare un minuto aggiuntivo nel test.

`python3 prova/shader.py` compila e collega lo shader in OpenGL 3.3 core e OpenGL ES 3.0 con EGL surfaceless/Mesa, senza aprire finestre o socket.

---

Developed by [anthzny](https://github.com/anthzny) <3

Se ti ha fatto sorridere, [lascia una stella](https://github.com/anthzny/larp-music).
