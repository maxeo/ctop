# Avanzamento del codice

Diario del passaggio Codice (metodo spec-driven) per ctop-rs. Piano in 5 fasi: 1 fondamenta, 2 elenco con filtro,
ordinamento e colonne, 3 menu, azioni e vista log, 4 vista singola e shell, 5 connettori veri, aggiornamento e
installazione, controllo finale dei REQ. Ogni fase aggiorna la sezione "Stato".

## Come si compila e si prova

Toolchain (Windows): rustup con `stable-x86_64-pc-windows-gnu` predefinita, `clippy`, `rustfmt`, più MinGW
(WinLibs, `winget install BrechtSanders.WinLibs.POSIX.MSVCRT --scope user`) perché il crate `windows-sys` usato da
crossterm e jiff chiede `dlltool`. winget aggiunge `mingw64\bin` al PATH dell'utente: serve un terminale aperto dopo
l'installazione (in una shell già aperta aggiungerlo a mano al PATH).

```
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
cargo run -- -connector mock          # interfaccia senza motore (REQ-205)
cargo run -- -connector mock -lang it # in italiano
cargo run -- -connector docker        # motore vero (Docker Desktop su Windows via named pipe)
```

Risposte registrate (REQ-206) in `crates/ctop-engine/tests/registrate/<motore>/`: si rifanno con il test ignorato
`crates/ctop-engine/tests/registra_risposte.rs` (`CTOP_RS_REGISTRA=<indirizzo>`, `CTOP_RS_CARTELLA=<motore>`,
`cargo test -p ctop-engine --test registra_risposte -- --ignored registra`). Usa solo container il cui nome
comincia con `ctop-rs-prova`, da creare prima a mano (vedi il commento in testa al file). `prova_motore_vero`, nello
stesso file, prova il connettore contro il motore della macchina e stampa solo i container `ctop-rs-prova*`.
Risposte di GitHub per `update` in `crates/ctop-core/tests/registrate/github/`.

## Architettura

Workspace Cargo con tre crate, il nucleo senza I/O e due anelli intorno.

| Crate | Cosa contiene | Cosa non contiene |
|---|---|---|
| `crates/ctop-core` | Modello (`model`), applicazione come macchina a stati (`app`), schermate (`screens`), connessione (`connect`), configurazione (`config`), riga di comando (`cli`), lingue (`i18n`), segreti (`redact`), registro di debug in memoria (`debuglog`), confini verso l'I/O (`engine`, `clock`, `env`), aiuti dei test (`testkit`), aiuti di disegno (`ui`), logica di `ctop-rs update` (`update`, rete e disco dietro il trait `UpdateHost`). | Terminale, thread, disco, rete, `std::env`. |
| `crates/ctop-engine` | Connettori dietro il trait `ctop_core::engine::Connector`: `mock`, ricerca dell'indirizzo (`endpoint`, con il sistema dietro `HostProbe`), ping (`ping`), `docker`/`podman` (`docker.rs`), client HTTP/1.1 con unix socket, TCP, TLS e named pipe (`http/`), chiamate all'API Docker/Podman (`api/`: elenco, eventi, statistiche, inspect, log, azioni, exec), shell da riga di comando su Windows (`cli_shell.rs`). | Interfaccia. |
| `crates/ctop-rs` | L'eseguibile: `main.rs` legge ambiente e file e chiama `ctop_core::cli::startup`; `runtime/` ha terminale (`terminal.rs`, ripristino garantito), tasti (`input.rs`), orologio di sistema (`clock.rs`), disco (`fs.rs`), chiamate al connettore in thread (`engine_worker.rs`), server del registro (`debug_server.rs`), segnali (`signals.rs`) e il ciclo principale (`mod.rs`); `update_host.rs` è l'`UpdateHost` vero (HTTPS verso GitHub, disco, installatore). | Logica dell'interfaccia. |

**Flusso.** Il ciclo principale manda al nucleo `app::Input` (tasto, secondo con l'ora, evento del motore, esito
del salvataggio, browser che non parte); `App::update` restituisce `app::Effect` (`Connect`, `SaveConfig`, `Quit`,
`Action`, `OpenBrowser`, `LogOpen`, `LogLoad`, `LogClose`, `Inspect`, `Shell`) che il ciclo esegue; dopo ogni ingresso il ciclo chiede
`App::wants_mouse(windows)` e cattura o lascia il mouse (`runtime/terminal.rs::set_mouse`);
poi `App::render(area, buffer)` disegna su un `Buffer` di ratatui. Il nucleo non chiama mai il connettore: chiede
un effetto e riceve il risultato come `engine::EngineEvent`. Un'azione nuova verso l'esterno (azioni sui container,
log, shell, browser) si aggiunge così: una variante in `Effect`, la sua esecuzione in `runtime/mod.rs` (in un
thread se blocca), il risultato come variante di `Input` o di `EngineEvent`.

**Dove va cosa nelle fasi successive.**
- Elenco, pannelli, barra dei tasti, aiuto, riga di stato: `ctop-core/src/screens/list/` (fatto nella fase 2):
  `state.rs` (`ListState`: cursore per ID, aiuto, `Panel` aperto, scorrimento), `sort.rs` (container mostrati,
  filtro, ordinamento), `cells.rs` (testi delle celle, byte, durate), `layout.rs`, `header.rs`, `rows.rs`,
  `keybar.rs`, `panels.rs`, `keys.rs`. `App::update` chiama `screens::list::sync` dopo ogni ingresso, così il
  cursore torna alla prima riga se il container sparisce. La prima riga visibile e la pagina di `PgUp`/`PgDn`
  stanno in `Cell` dentro `ListState` perché solo il disegno conosce l'altezza del terminale.
- Agganci dall'elenco: `Enter` chiama `screens::menu::open(app, id)`, `l`/`←` `screens::log::open(app, id)`
  (restituisce l'effetto `LogOpen`), `o`/`→` `screens::single::open(app, id)` (effetto `Inspect`), `e`
  `screens::shell::open(app, id)` (effetto `Shell`), `w`
  `screens::menu::open_in_browser`. La fase 4 deve usare le stesse funzioni: `m` nella vista singola e l'uscita
  dalla shell (REQ-149) chiamano `menu::open`, `l` nella vista singola `log::open` (mai `app.screen = Screen::Log`
  a mano: lo stato della vista è in `App::log`). Per tornare all'elenco basta `app.screen = Screen::List`. La riga
  di stato si scrive con `app.set_status(testo, errore)` e la disegna l'elenco.
- Menu e conferme: `screens/menu/` (fatto, fase 3); vista log: `screens/log/` (fatto, fase 3); vista singola:
  `screens/single/` (fatto, fase 4); shell: `screens/shell.rs` (fatto, fase 4) con l'effetto `Shell` eseguito
  dal `runtime` (`run_shell` in `runtime/mod.rs`).
- `Screen` (in `screens/mod.rs`) dice quale schermata è attiva; `screens::render` e `screens::on_key` smistano.
- Colori: sempre da `ui::Theme` (REQ-49 inverte i colori lì, in un posto solo).
- Testi a schermo: mai scritti nel codice. Ogni testo è una riga in `i18n/texts.rs` (identificativo e inglese
  esatto dell'SRS, dati come `{nome}`) e una in `i18n/it.rs`; nel codice `t!(lang, Identificativo, nome = valore)`.
  Il test `req_223_*` in `tests/cap11_lingue.rs` fallisce se manca una traduzione o se cambiano i segnaposto; il
  match di `it.rs` è esaustivo, quindi una voce mancante non compila neppure.
- Connettori veri (fase 5): `ctop-engine/src/docker.rs` (`EngineConnector`) usa `api::EngineApi` sopra un
  `http::Dialer` (vero: `http::EndpointDialer`; nei test `Replay` con risposte registrate). Il ping crea una
  `api::Table`: apre il flusso degli eventi (thread), legge l'elenco, fa l'inspect dei container nuovi o
  cambiati, applica gli eventi dopo gli inspect (`api/events.rs::classify`, nomi Docker e Podman) e tiene un
  flusso di statistiche per container in esecuzione (`api/stats.rs::StatsReader`, CPU sul tempo tra due campioni,
  così vale anche il ritmo di 5 secondi di Podman). `containers()` restituisce la fotografia; un flusso degli
  eventi chiuso o un errore fanno ripartire la connessione (REQ-9). Log: `api/logs.rs::EngineLogs` (`LogSource`,
  intestazioni di 8 byte solo senza TTY, orario di `timestamps=1`, raccoglitori di `engine/logwindow.rs`). Shell
  su Linux e macOS: `api/exec.rs::ApiShell` (exec con TTY, avvio con `Upgrade: tcp`, ridimensionamento, esito);
  su Windows `cli_shell.rs`. Il connettore non tiene lucchetti durante le chiamate lente: log e shell aprono
  connessioni proprie.
- Vista singola (fase 4), `screens/single/`: `state.rs` (`SingleView`: pannello selezionato, modo, filtro Env,
  scorrimenti, storia, dettagli), `history.rs` (storia di 1024 letture per CPU, MEM, NET, IO, presa a ogni
  `EngineEvent::Containers`), `layout.rs` (pannelli come `layoutPanels` del mockup, pagina del dettaglio),
  `charts.rs` e `draw.rs` (grafici e intestazione), `kvlist.rs` (elenchi chiave/valore con filtro e scorrimento,
  Env e dettagli), `details/` (sezioni dei dettagli), `keybar.rs`, `keys.rs`, `render.rs`. `single::open` chiede
  l'effetto `Inspect`; la risposta torna come `EngineEvent::Details`. La barra dei tasti usa
  `list::render_keys`, la stessa dell'elenco.
- Shell (fase 4), `screens/shell.rs`: sceglie il comando (`CTOP_SHELL`, REQ-150/151) e chiede `Effect::Shell`;
  il runtime ferma la lettura dei tasti (`runtime/input.rs::InputGate`), sospende lo schermo
  (`terminal.rs::suspend`/`resume`), presta il terminale (`runtime/tty.rs::RealTty`, trait
  `engine::shell::ShellTty`) e chiama `ShellExec::run`; l'esito torna come `Input::ShellDone` e
  `shell::on_done` riapre il menu con `menu::open` (il messaggio va in `App::after_menu` e si scrive nella riga
  di stato quando il menu si chiude).
- Trait `Connector` (fase 4): `details(id) -> Result<Option<ContainerDetails>, String>` (`model/details.rs`, orari
  come `Moment` che il runtime rende locali, `engine_worker.rs::inspect`) e `shell(id) -> Box<dyn ShellExec>`
  (`engine/shell.rs`). Docker e Podman riempiono `ContainerDetails` dall'inspect (`api/parse.rs::details`).
  `ShellTty::begin` va chiamato appena il comando parte: il runtime ridisegna e pulisce lo schermo solo se è
  stato chiamato.
- File oltre le 500-700 righe: dividerli per responsabilità in moduli della stessa cartella.

**Come si scrive un test di schermata.** I test di integrazione stanno in `crates/<crate>/tests/capNN_<tema>.rs`,
un file per capitolo, e ogni test ha `req_<n>` nel nome (REQ-203). Lo schema:

```rust
use ctop_core::engine::EngineEvent;
use ctop_core::i18n::Lang;
use ctop_core::testkit::{Harness, SCREEN_SIZES, OVERLAP_SIZES, assert_shows, fg_at, for_each_lang, row_text};

#[test]
fn req_8_esempio() {
    for_each_lang(|lang| {                         // REQ-224: ogni lingua
        let mut h = Harness::new(lang);            // App con impostazioni predefinite, ore 21:14:05 CET
        h.engine(EngineEvent::Attempting { endpoint: "unix:///var/run/docker.sock".into() });
        h.tick(2);                                 // due secondi simulati, un Tick ciascuno
        let buf = h.render(80, 24);                // terminale simulato (ratatui TestBackend)
        let (x, y) = assert_shows(&buf, "unix:///var/run/docker.sock");
        assert_eq!(fg_at(&buf, x, y), ratatui::style::Color::Reset);
        for (w, hgt) in SCREEN_SIZES { let _ = h.render(w, hgt); }   // REQ-207: nessuna dimensione va in errore
    });
}
```

`Harness::connected(lang, containers)` parte già collegato con un elenco; per la vista log `testkit::MemLog` è un
log in memoria che risponde agli effetti `LogOpen` e `LogLoad` (`h.serve_logs(&mut log)`), `h.log_arrive(righe)`
porta righe nuove dal flusso, `testkit::numbered_lines` costruisce le righe (aiuti condivisi in
`tests/comune_log/mod.rs`); `testkit::sample_containers()` dà 12
container con tutti gli stati e le salute (come quelli del mockup) e `testkit::ContainerBuilder` ne costruisce
altri; per la vista singola `testkit::nextcloud()`/`nextcloud_details()`, `h.readings(n, passo)` (letture una al secondo)
e `h.answer_inspect(dettagli)` (aiuti in `tests/comune_singola/mod.rs`); `h.shown_names()`, `h.selected_name()`, `h.keys(&[...])`, `h.type_text("...")`, `cells_text`, `reversed_at`
aiutano a leggere elenco e celle. `Harness` raccoglie gli effetti (`h.effects`, `h.connects()`), manda tasti (`h.key(Key::Char('q'))`) ed eventi
(`h.engine(...)`); `Harness::with_settings` parte da impostazioni date. Per i container di prova si costruiscono
`model::Container` (vedere `some_containers` in `cap01_connessione.rs`) o si usa `ctop_engine::mock::MockConnector`
con un `clock::FakeClock`. Per controllare un testo in italiano scrivere la stringa attesa per intero: è il
catalogo approvato sul mockup.

Le cose verificabili solo a mano vanno in `docs/spec/verifica-manuale.md` con il motivo (REQ-203, REQ-204).

## Stato

### Fase 1 - fondamenta (fatta)

**Requisiti coperti, con i test.**

| Requisito | Stato | Test |
|---|---|---|
| REQ-1 | fatto: Docker se c'è, poi Podman | `ctop-engine/tests/connettori.rs` `req_1_*`; motore vero in verifica-manuale |
| REQ-2 | fatto, tranne TLS (fase 5) | `connettori.rs` `req_2_*` |
| REQ-3, REQ-4, REQ-5 | fatti | `connettori.rs` `req_3_*`, `req_4_*`, `req_5_*`; `cap01_connessione.rs` `req_3_req_5_req_10_*` |
| REQ-6 | fatto (client minimo, sostituito nella fase 5) | `connettori.rs` `req_6_*` |
| REQ-7 - REQ-13 | fatti | `ctop-core/tests/cap01_connessione.rs` |
| REQ-14 | fatto | `cap08_opzioni_configurazione.rs` `req_14_*`, `ctop-rs/tests/cli.rs` `req_14_*` |
| REQ-15 | fatto (Drop, hook dei panici, segnali su Unix) | verifica-manuale |
| REQ-16 | fatto il connettore; la risposta `action not implemented` nella riga di stato arriva con il menu (fase 3), le righe di log con la vista log (fase 3) | `connettori.rs` `req_16_*` |
| REQ-18 | fatta l'intestazione (posizioni del mockup); il conteggio dopo il filtro e `H` nella fase 2 | `cap12_infrastruttura.rs`, `cap01_connessione.rs` `req_7_*` |
| REQ-44 | in parte: `q`, `Esc`, `Ctrl+C` chiudono il programma; l'aiuto da chiudere prima e l'`Esc` di 50 ms nella fase 2 | `ctop-rs/src/runtime/input.rs` |
| REQ-156 - REQ-166 | fatti (`update` è della fase 5; `-i` ha il tema pronto in `ui::Theme`, i colori dell'elenco nella fase 2) | `cap08_opzioni_configurazione.rs`, `cli.rs` |
| REQ-167 | fatto il salvataggio (`config::save_settings`, effetto `SaveConfig`, messaggio `wrote config to ...` o errore rosso); il tasto `S` e la riga di stato a schermo nella fase 2 | `cap08_opzioni_configurazione.rs` `req_167_*` |
| REQ-193 | fatto (`redact::redact`) | `cap10_segreti_registro.rs` |
| REQ-194 | in parte: registro di debug; pannello Env, etichette e filtri nella fase 4 | `cap10_segreti_registro.rs` |
| REQ-195 - REQ-199 | fatti; `D` sull'elenco (REQ-198) ha `debuglog::dump_container` pronto, il tasto va collegato nella fase 2 | `cap10_segreti_registro.rs`, `ctop-rs/src/runtime/debug_server.rs`; permessi e porta in verifica-manuale |
| REQ-208 - REQ-212 | fatti | `cap11_lingue.rs`, `cli.rs` |
| REQ-213 - REQ-222 | fatti per i testi di questa fase; ogni fase aggiunge i suoi testi al catalogo | `cap11_lingue.rs` |
| REQ-223 | fatto | `cap11_lingue.rs` `req_223_*` |
| REQ-200, REQ-203, REQ-205, REQ-207, REQ-224 | infrastruttura pronta (`testkit`, `verifica-manuale.md`) | `cap12_infrastruttura.rs`, `cap01_connessione.rs` `req_207_req_224_*` |

**Rimandati.**
- REQ-17, REQ-19 - REQ-62 (elenco, filtro, ordinamento, colonne): fase 2. REQ-63 - REQ-116: fase 3.
  REQ-117 - REQ-155: fase 4.
- REQ-168 - REQ-192 (`update`, installatori, release) e REQ-201, REQ-202, REQ-206: fase 5. Oggi `ctop-rs update`
  scrive `ctop-rs update: not available in this build` e termina con codice 1.
- TLS di `DOCKER_TLS_VERIFY`/`DOCKER_CERT_PATH` (REQ-2), elenco, eventi, statistiche dei connettori veri: fase 5.

**Scelte prese dove l'SRS lasciava spazio.**
- Aiuto di `-h` e errori delle opzioni nella forma del pacchetto `flag` di Go usato da ctop: riga vuota dopo
  `options:`, opzioni di una lettera con `TAB`, le altre con `-nome string` e la descrizione sotto,
  `(default "docker")` per `-connector`, riga vuota prima di `available connectors:`. Errori: `flag provided but
  not defined: -x`, `flag needs an argument: -s`, `bad flag syntax: ---x`, `invalid boolean value "x" for -a:
  parse error`, seguiti da `Usage of ctop-rs:` e dall'elenco delle opzioni. `-help` scrive l'elenco e termina con 0,
  come Go. Argomenti dopo il primo che non è un'opzione: ignorati, come in ctop.
- `invalid sort field` e `invalid language` vanno sull'errore standard (ctop scriveva il primo sull'uscita
  standard; il mockup mostra l'errore standard per la lingua).
- Con `-lang` non valida, il messaggio è nella lingua che darebbero le altre fonti (file, `CTOP_LANG`, sistema).
- File di configurazione: un valore di tipo sbagliato in `[options]` o `[toggles]` fa ignorare tutto il file (come
  ctop); un `sortField` sconosciuto nel file lascia `state`; un nome di colonna sconosciuto si salta e uno
  ripetuto conta una volta (D2 ancora aperta). Il file salvato ha le chiavi in ordine alfabetico rientrate di due
  spazi, come quello di ctop, più `lang`.
- Percorso del file su Windows: come ctop, serve `HOME` (D5 aperta): senza `HOME` il file non si legge e `S`
  darà `$HOME not set`.
- Registro: se il socket o la porta 9000 non si aprono il programma parte senza server e scrive l'errore nel
  registro (D12 aperta; ctop terminava). Su Windows il socket è un socket Unix (AF_UNIX) e l'uid nel nome della
  cartella temporanea è `-1`, come in Go.
- `-v`: l'identificativo della build viene dalla variabile `CTOP_RS_BUILD` al momento della compilazione,
  altrimenti `dev`.
- Connettore mock: nomi `aggettivo_cognome` casuali (seme casuale nel programma, fisso nei test), stati iniziali
  con le proporzioni di ctop (30% exited, 10% paused, 60% running), immagine vuota come nel mockup, uptime e
  metriche casuali, salute del ciclo comune ai 4 container. La risposta delle azioni è la costante
  `ACTION_NOT_IMPLEMENTED`: la fase 3 la mostra con il testo tradotto `ActionNotImplemented`.
- Connettori `docker`/`podman`: fino alla fase 5 `containers()` rifà il ping (così una caduta si vede, REQ-9) e
  restituisce un elenco vuoto.
- Colore normale del testo: quello predefinito del terminale (`Color::Reset`, come `default` nel mockup); con `-i`
  nero.
- Dimensioni dei test di REQ-207: 0x0, 20x5, 40x16, 80x24, 109x30, 110x30, 135x40 (l'SRS non dà le righe per 109,
  110 e 135 colonne).
- Traduzioni italiane non presenti nel mockup, da approvare: aiuto di `-h` (`visualizzatore interattivo dei
  container`, `uso:`, `opzioni:`, descrizioni delle opzioni, `testo` al posto di `string`, `(predefinito ...)`,
  `connettori disponibili:`), errori delle opzioni (`opzione non definita: -x`, `l'opzione richiede un valore`,
  `campo di ordinamento non valido`, `errore: tipo di connettore non valido`), errori del salvataggio
  (`$HOME non impostata`, `impossibile creare la cartella della configurazione [...]: ...`).

**Differenze tra SRS e mockup.**
- REQ-16: l'SRS vuole nomi casuali, il mockup usa 20 nomi fissi per avere una demo ripetibile. Seguito l'SRS.
- REQ-18: l'SRS mette `<n> containers` alla colonna 24 (misura di ctop, nome più corto); il mockup lo mette subito
  dopo l'ora (`3 + larghezza di "ctop-rs - HH:MM:SS CET"`, colonna 25 contando da 0) e il filtro alla colonna 40 o
  dopo il conteggio. Seguito il mockup, perché con il nome `ctop-rs` alla colonna 24 il conteggio coprirebbe l'ora.

### Fase 2 - elenco, filtro, ordinamento e colonne (fatta)

**Requisiti coperti, con i test.** I test sono in `crates/ctop-core/tests/cap02_elenco.rs` (un test `req_<n>_*` per
ogni requisito da REQ-17 a REQ-49), `cap03_filtro_colonne.rs` (REQ-50 - REQ-62, REQ-167, REQ-198, REQ-213,
REQ-216, REQ-219, REQ-222, REQ-207/REQ-224), `crates/ctop-engine/tests/elenco_mock.rs` (elenco sul connettore
`mock`), `crates/ctop-rs/src/runtime/input.rs` (REQ-44, REQ-45). Tutti in inglese e in italiano dove c'è testo.

| Requisito | Stato | Note |
|---|---|---|
| REQ-17 - REQ-19, REQ-22 - REQ-29, REQ-31, REQ-33 - REQ-46, REQ-49 | fatti | |
| REQ-20 | fatto nel nucleo (l'elenco segue ogni `Containers` del motore; il cursore segue il container) e col `mock` | nome definitivo dei container di `docker compose` e container che si sta fermando: dati del connettore vero, fase 5 |
| REQ-21 | rimandato alla fase 5 | il ritmo di 5 secondi lo dà il connettore Podman; il nucleo non mostra nessun messaggio per questo |
| REQ-30, REQ-32 | fatti a schermo | il calcolo della memoria senza cache e la lettura cgroup v1/v2 sono del connettore vero, fase 5 |
| REQ-44 | fatto: aiuto chiuso prima del programma, `Esc` di 50 ms nel runtime | verifica-manuale per il terminale vero |
| REQ-45 | fatto: Home, Fine e tasti sconosciuti non fanno nulla; una sequenza spezzata dopo `Esc` si scarta | verifica-manuale |
| REQ-47 | fatto | verifica-manuale per il ridimensionamento vero |
| REQ-48 | fatto: rotella come frecce nell'elenco e nei pannelli; mouse catturato solo su Windows (`runtime/terminal.rs`) | verifica-manuale |
| REQ-50 - REQ-62 | fatti | |
| REQ-167 | fatto: `S` chiede `Effect::SaveConfig` con le impostazioni in uso, l'esito va nella riga di stato | |
| REQ-198 | fatto: `D` scrive `debuglog::dump_container` nel registro (livello `DEBU`), nulla a schermo | |
| REQ-213, REQ-216, REQ-219, REQ-222, REQ-224 | fatti per i testi dell'elenco e dei pannelli | |

**Rimandati.** REQ-21 e le parti di REQ-20, REQ-30, REQ-32 che dipendono dal connettore vero: fase 5. La risposta
`action not implemented` del mock (REQ-16) e `w` (REQ-74 - REQ-79): fase 3, dal menu e da
`screens::menu::open_in_browser`.

**Scelte prese dove l'SRS lasciava spazio.**
- Ordinamento `uptime`: si confronta la durata mostrata (una sola unità, come il mockup), quindi due container a
  `3 weeks` sono pari merito e decide il nome. `cpu` ordina per CPU di un processore (stesso ordine della
  percentuale sull'host). I container non in esecuzione valgono 0 in tutte le metriche, come nel mockup.
- `state`: created e gli stati diversi (restarting, dead) sono pari merito e li ordina il nome.
- Un filtro che non è un'espressione regolare valida (possibile solo da `-f` o dal file) non filtra, come il
  mockup (D3 aperta). La sintassi è quella del crate `regex`, quasi uguale a RE2 di Go.
- La casella Filter tiene la barra dei tasti dell'elenco (o l'aiuto, se era aperto), come nel mockup; con la
  casella aperta ogni tasto è testo, anche `S` e `q`.
- `PgUp`/`PgDn` spostano cursore e prima riga di una pagina come nel mockup; prima del primo disegno la pagina vale 1.
- Le righe in fondo (pannello, riga di stato, barra) si cancellano prima di disegnarle: su un terminale piccolo
  coprono intestazione e titoli senza mescolare i testi.
- `Esc` di 50 ms (REQ-44): se dopo un `Esc` arriva un tasto entro 50 ms, si scartano l'`Esc` e tutti i tasti che
  seguono a meno di 50 ms l'uno dall'altro (così la `H` di `\e[H` non nasconde l'intestazione); il rilascio
  dell'`Esc` su Windows non conta; mouse e ridimensionamento non si perdono.
- Mouse catturato su Windows per tutto il programma: la fase 3 deve decidere se rilasciarlo nella vista log
  (REQ-98 e seguenti sulla selezione del testo).
- La shell di aggancio (`screens/shell.rs`) torna all'elenco con un tasto qualunque finché la fase 4 non apre la
  shell vera: prima restava su uno schermo vuoto senza uscita.
- Barre: una percentuale positiva riempie almeno una cella; l'etichetta è centrata e prende i colori della barra
  dove la copre (come `Term.gauge` del mockup).
- Testi italiani nuovi, tutti presi dal mockup (`IT_CORE`): barra dei tasti, aiuto, titoli dei pannelli
  (`Filtro`, `Ordina per`, `Colonne`) e tasti dei pannelli.

**Differenze tra SRS e mockup.**
- REQ-40: l'SRS vuole colonne dell'aiuto larghe 28 celle; il mockup divide la larghezza in parti uguali (29 celle a
  120 colonne, 39 a 80). Seguito l'SRS: le colonne sono di 28 celle e a destra resta spazio vuoto.
- REQ-23 e REQ-18: le righe dell'elenco cominciano dalla cella 1 (contando da 0), l'intestazione dalla cella 2,
  entrambe "dalla colonna 2" nell'SRS. Seguite le posizioni del mockup.
- REQ-61: su terminali molto bassi (40x10 nel mockup, 20x5 nei test) il pannello copre l'elenco, i titoli e anche
  l'intestazione; il mockup dice che il comportamento va chiarito nell'SRS. Fatto come il mockup.
- REQ-62 (D2): senza colonne visibili le righe restano vuote e il cursore si vede come una barra, come nel mockup.

### Fase 3 - menu del container, azioni e vista log (fatta)

**Requisiti coperti, con i test.** Test in `crates/ctop-core/tests/cap04_menu.rs` (REQ-63 - REQ-79, REQ-16,
REQ-207/REQ-224), `cap05_log_vista.rs` (REQ-80 - REQ-98, REQ-115, REQ-116, REQ-207/REQ-224), `cap05_log_ricerca.rs`
(REQ-99 - REQ-110), `cap05_log_selezione.rs` (REQ-111 - REQ-114); test unitari in `screens/log/search.rs`
(REQ-103), `layout.rs` (REQ-83), `stamp.rs` (REQ-84), `engine/logtext.rs` e `ctop-engine/src/demux.rs` (REQ-82),
`ctop-rs/src/runtime/mod.rs` (REQ-115); `crates/ctop-engine/tests/log_mock.rs` (log e azioni del `mock`, REQ-16).
Tutti in inglese e in italiano dove c'è testo; REQ-223 copre i testi nuovi del catalogo.

| Requisito | Stato | Note |
|---|---|---|
| REQ-16 | fatto: le azioni del `mock` rispondono `ActionError::NotImplemented`, mostrato come `action not implemented` (tradotto) in rosso; il log del `mock` riceve una riga ogni 250 ms con cronologia a pagine | |
| REQ-63 - REQ-69, REQ-72, REQ-73 | fatti | |
| REQ-70 | fatto nel nucleo e nel runtime (dopo un'azione riuscita l'elenco si rilegge subito) | i 3 secondi e remove senza forzare sono parametri del connettore vero (fase 5), in verifica-manuale |
| REQ-71 | fatto | le cause vengono dal motore (fase 5) |
| REQ-74 - REQ-79 | fatti | browser vero, SSH e Linux senza grafica in verifica-manuale |
| REQ-80 - REQ-116 | fatti sul `mock` e sul log in memoria dei test | log veri di Docker e Podman (intestazioni, ANSI, container fermo) nella fase 5; terminali veri in verifica-manuale |

**Rimandati.** Lettura vera dei log, azioni e commit di Docker e Podman: fase 5 (il trait è pronto, vedi
"Architettura"). `m` della vista singola, `l` della vista singola e riapertura del menu dopo la shell: fase 4, con
`menu::open` e `log::open`.

**Scelte prese dove l'SRS lasciava spazio.**
- **Mouse su Windows nella vista log**: si rilascia nella selezione del testo, come su Linux e macOS. REQ-111 dice
  che `s`, `Ctrl+S` o un clic "lasciano il mouse al terminale" senza eccezioni per Windows, e così trascinando si
  seleziona senza Maiusc. Nel modo normale della vista log il mouse è catturato ovunque (REQ-98); sull'elenco e
  nei menu resta la regola di REQ-48 (solo Windows). Tutto in `App::wants_mouse`, applicato dal runtime dopo ogni
  ingresso.
- Azioni: il connettore riceve `ActionRequest` (azione o commit) e risponde `ActionError` (`NotImplemented`,
  `Inspect`, `Engine { cause, stop }`); per stop + remove `stop: true` dice che è fallito lo stop (`cannot stop
  container`), altrimenti `cannot remove container`. Il commit riuscito mostra `committed ...` non in rosso; le
  azioni riuscite non scrivono nulla (lo stato cambia nell'elenco). Dopo la conferma si torna all'elenco subito,
  l'esito arriva dopo.
- Se il container sparisce mentre il menu è aperto, il tasto successivo torna all'elenco.
- Commit: `:` al primo posto non separa il tag (`:x` diventa `:x:latest`), come il mockup; i caratteri ammessi
  sono quelli del filtro (REQ-52).
- Browser: Windows `rundll32 url.dll,FileProtocolHandler`, macOS `open`, Linux `xdg-open`, con entrata e uscite a
  vuoto; `BrowserEnv` (SSH, server SSH, Linux senza grafica) si legge all'avvio dall'ambiente.
- Vista log: porta fedele di `logview.go`/`loghistory.go` di ctop 0.8.19 e del modulo log del mockup: lo
  scorrimento conta le righe di schermo sotto il bordo in basso; un caricamento alla volta (`Home`, `End` e la
  ricerca nell'intero log mostrano `(loading...)`, le pagine scorrendo no); le righe nuove arrivate mentre la vista
  è staccata vanno da parte e si aggiungono, se più nuove dell'ultima riga caricata, quando la vista torna alla
  coda. Le righe nuove arrivano dal runtime a gruppi ogni 50 ms al più.
- Le righe vuote del log non occupano righe a schermo (domanda D11, come ctop e il mockup); con `t` una riga vuota
  mostra il suo orario.
- La ricerca nell'intero log trova la corrispondenza con 100 righe prima e fino a 100 dopo, senza superare le
  righe che erano già caricate (come ctop).
- Errori delle espressioni: `error parsing regexp: <causa>: `<espressione>``, con la causa del crate `regex`
  (in inglese, come i messaggi del motore). La sintassi è quella del crate `regex`, della famiglia RE2.
- Una sequenza sconosciuta (`Key::Unknown`) non chiude la vista log (REQ-95 vince su "ogni tasto senza
  significato" di REQ-96).
- REQ-115: il runtime scarta i tasti già in coda quando la vista log si chiude e quelli che arrivano entro 150 ms.
- Barre dei tasti della vista log a tutta larghezza dalla colonna 0 (quelle dell'elenco partono dalla 1), come il
  mockup.

**Differenze tra SRS e mockup.**
- REQ-72: l'SRS scrive `committed <nome> as <immagine>:<tag>`; il mockup usa i segnaposto `{repo}` e `{tag}`.
  Stesso testo a schermo; seguiti i nomi del mockup.
- REQ-105: l'SRS dice "con fino a 100 righe prima e 100 dopo"; come il mockup e ctop, dopo la corrispondenza
  trovata tra le righe più vecchie si arriva al più fino alla prima riga caricata (può essere meno di 100).
- REQ-109/REQ-105: dopo `no match` la riga di stato mostra anche la ricerca rimasta attiva
  (`no match   Search [Base]: "..."`), come il mockup.
- REQ-87: con poche righe caricate (meno di uno schermo), il primo `↑` carica la pagina e la vista si riempie
  (le righe si spostano in giù), come nel mockup; da lì la riga in cima resta ferma a ogni pagina.

### Fase 4 - vista singola e shell (fatta)

**Requisiti coperti, con i test.** Test in `crates/ctop-core/tests/cap06_vista_pannelli.rs` (REQ-117 - REQ-129,
REQ-144, REQ-207/REQ-219/REQ-224, REQ-213/216/217), `cap06_vista_tasti.rs` (REQ-130 - REQ-133, REQ-136, REQ-137,
REQ-145, REQ-147, REQ-148, REQ-194, REQ-215), `cap06_vista_dettagli.rs` (REQ-134, REQ-135, REQ-138 - REQ-143,
REQ-146, REQ-193), `cap07_shell.rs` (REQ-149 - REQ-152, REQ-154, REQ-155); test unitari in
`screens/single/history.rs` (REQ-126, REQ-128), `layout.rs` (REQ-120, REQ-133), `charts.rs` (REQ-124, REQ-125),
`kvlist.rs` (REQ-129, REQ-135, REQ-137), `details/` (REQ-129, REQ-138, REQ-143), `model/details.rs` (REQ-138),
`ctop-engine/src/cli_shell.rs` (REQ-154); `crates/ctop-engine/tests/singola_shell_mock.rs` (vista singola e shell
sul `mock`: REQ-117, REQ-146, REQ-155). Le schermate sono provate alle dimensioni di REQ-207 in inglese e in
italiano; REQ-223 copre i circa 150 testi nuovi del catalogo.

| Requisito | Stato | Note |
|---|---|---|
| REQ-117 - REQ-137, REQ-143 - REQ-148, REQ-193, REQ-194 | fatti sul `mock` e con i container dei test | ritmo con un motore vero e terminali veri (REQ-147) in verifica-manuale |
| REQ-138 - REQ-142 | fatti nel nucleo con dettagli costruiti nei test | il `mock` e Docker/Podman rispondono ancora "nessun dettaglio" (si vede la sezione di REQ-146): l'inspect vero è della fase 5 |
| REQ-149 - REQ-152, REQ-155 | fatti | schermo e tasti con un terminale vero in verifica-manuale |
| REQ-153 | rimandato | API exec di Docker e Podman su Linux e macOS: fase 5 (il terminale prestato `RealTty` è pronto); in verifica-manuale |
| REQ-154 | fatto (`cli_shell.rs`, usato da `docker.rs` su Windows) | prova con i comandi veri in verifica-manuale |

**Rimandati.** Inspect vero (`Connector::details`) e shell con l'API exec su Linux e macOS (`Connector::shell`) di
Docker e Podman: fase 5, il trait è pronto (vedi "Architettura"). Su Linux e macOS oggi `docker.rs` rifiuta la
shell con `not available yet`.

**Scelte prese dove l'SRS lasciava spazio.**
- Storia delle metriche: una lettura per ogni `EngineEvent::Containers` (una al secondo), 1024 letture tenute;
  la CPU è la percentuale sull'host arrotondata, le velocità di rete e disco sono la differenza dei totali tra due
  letture (una lettura con totali più bassi, per esempio dopo un riavvio, riparte senza velocità). Quando il
  container non è in esecuzione la storia si azzera.
- I dettagli si chiedono all'apertura della vista e a ogni cambio di container (`PgUp`/`PgDn`) e all'apertura del
  dettaglio con `Enter`; un errore dell'inspect si scrive nel registro di debug e la vista mostra la sezione
  "nessun dettaglio" di REQ-146.
- Il `mock` rifiuta la shell con `exec not implemented` (il messaggio `cannot open a shell: ...` compare quando il
  menu si chiude) e ha come ambiente `PATH` e `HOSTNAME`; i CPU dell'host del `mock` sono 8.
- Rete dell'host (nota sotto NET): riconosciuta dagli indirizzi del container con rete `host`.
- La propagazione di un mount si mostra solo se non è vuota né `rw`/`ro`.
- Restano in inglese, come nel mockup, lo stato `unknown` e la politica di riavvio `no`.
- Su Windows `docker` è preferito a `podman` se ci sono tutti e due; `DOCKER_HOST` si passa solo a `docker` e solo
  se non è già impostata.
- Durante la shell il terminale resta in modalità grezza (la shell la gestisce da sé) e la lettura dei tasti del
  programma è ferma; alla ripresa gli eventi rimasti in coda si scartano, così nessun tasto arriva due volte.
- Testi italiani nuovi non presenti nel mockup, da approvare: `IPv6`, `gateway IPv6`, `{cpus} (quota)`.

**Differenze tra SRS e mockup.**
- La nota della rete dell'host: il mockup la ricava solo dal modo di rete dei dettagli e non la mostra mai sul
  `mock`; qui la dà anche l'elenco degli indirizzi (REQ-126 dice "se il container usa la rete dell'host").
- L'ambiente dei container del `mock` del mockup è di fantasia; qui il `mock` ha solo `PATH` e `HOSTNAME`, e i
  test usano un container completo (`testkit::nextcloud`) con segreti in chiaro per provare l'oscuramento.
- PIDs a `-` quando il container non è in esecuzione.
- `/` apre il filtro anche con il pannello Env nascosto, come il mockup.

### Fase 5 - connettori veri, aggiornamento, installazione e controllo finale (fatta)

**Requisiti coperti, con i test.**

| Requisito | Stato | Test |
|---|---|---|
| REQ-2 | fatto anche il TLS: `DOCKER_TLS_VERIFY` (verifica con `ca.pem`), `DOCKER_CERT_PATH` o `~/.docker`, certificato del client se c'è; `https://` senza `DOCKER_TLS_VERIFY` non verifica | `ctop-engine/src/http/tls.rs` `req_2_*`, `http/dial.rs` `req_2_*`; motore TLS vero in verifica-manuale |
| REQ-6, REQ-9, REQ-10 | fatti col client HTTP vero (ping, caduta del flusso degli eventi, errore del motore) | `http/mod.rs` `req_6_*`, `ping.rs` `req_6_*`, `tests/motori_registrati.rs` `req_206_req_6_*`, `req_206_req_9_*`, `req_206_req_10_*` |
| REQ-20 | fatto: elenco con inspect, eventi Docker e Podman (anche `health_status` senza esito di Podman 4.9, `died`, `remove`, `rename`) | `api/events.rs` `req_20_*`, `motori_registrati.rs` `req_206_req_20_*`, `req_206_recorded_events_are_classified` |
| REQ-21 | fatto: CPU sul tempo vero tra due campioni, quindi giusta anche ogni 5 secondi | `api/stats.rs` `req_21_*`, `motori_registrati.rs` `req_206_req_21_*` (campioni sintetici, vedi sotto) |
| REQ-27, REQ-30, REQ-32 | fatti: memoria senza `total_inactive_file`/`inactive_file`/`cache` (cgroup v1 e v2), dischi da `blkio` senza distinzione di maiuscole, rete sommata | `api/stats.rs` `req_30_req_32_*`, `api/parse.rs` `req_27_*`, `motori_registrati.rs` `req_206_req_30_req_32_*` |
| REQ-70 - REQ-72 | fatti: start (con inspect prima), stop e restart con `t=3`, pause, unpause, remove senza `force` (ferma prima se in esecuzione), commit con repo e tag | `motori_registrati.rs` `req_206_req_70_req_71_*`, `req_206_req_71_*`, `api/mod.rs` `req_72_*` |
| REQ-81, REQ-82, REQ-87 - REQ-90 | fatti sui log veri, con e senza TTY | `tests/motori_log_shell.rs` |
| REQ-138 - REQ-142 | fatti dall'inspect di Docker e Podman | `api/parse.rs` `req_138_*`, `motori_registrati.rs` `req_206_req_138_req_142_*` |
| REQ-153 | fatto (Linux e macOS, Docker e Podman) | `motori_log_shell.rs` `req_206_req_153_*`; terminale vero in verifica-manuale |
| REQ-155 | fatto anche per l'exec dell'API | `motori_log_shell.rs` `req_206_req_155_*` |
| REQ-168 - REQ-176, REQ-220 | fatti: `update`, `update --check`, `-h`, Homebrew, nome diverso, cartella non scrivibile, installatore | `ctop-core/tests/cap09_aggiornamento.rs` |
| REQ-177 - REQ-187 | fatto `install.sh` | `ctop-rs/tests/cap09_install_sh.rs` (bash di Git, `curl` e `uname` finti) |
| REQ-188 - REQ-192 | fatto `install.ps1` | `ctop-rs/tests/cap09_install_ps1.rs` (PowerShell 5.1, `Invoke-WebRequest` finto) |
| REQ-178, REQ-201, REQ-202 | fatti workflow, `Dockerfile` e `.cargo/config.toml` (non eseguiti) | `ctop-rs/tests/cap12_release.rs` |
| REQ-200, REQ-203 | fatto il controllo di copertura: ogni REQ-1 - REQ-224 ha un test `req_<n>` o una riga in `verifica-manuale.md` | `ctop-core/tests/cap12_copertura.rs` |
| REQ-206 | fatto: risposte registrate di Docker 29 (API 1.57), Podman 4.9.4 rootful e rootless | `ctop-engine/tests/motori_*.rs`, `tests/registrate/` |
| REQ-221 | aggiunto il test del `lang` salvato | `cap11_lingue.rs` `req_221_*` |

File di test divisi per argomento: `cap02_elenco.rs` (REQ-17 - REQ-38) e `cap02_elenco_tasti.rs` (REQ-39 -
REQ-49); `cap04_menu.rs` (REQ-63 - REQ-72) e `cap04_menu_web.rs` (REQ-73 - REQ-79, REQ-16, REQ-207). Nessun file di
test supera 505 righe.

**Prova a mano con Docker Desktop (Windows 11, Docker 29.10.1).** `cargo run -- -connector docker` in una
finestra a parte con `CTOP_DEBUG_FILE`: `connecting to npipe:////./pipe/docker_engine`, `connected` dopo 90 ms, il
programma resta aperto senza errori. Con `prova_motore_vero` (stessa strada del programma, risultati stampati):
ping 2,9 ms, primo elenco di 8 container in 61 ms, CPU, memoria, rete e PIDs dei container in esecuzione, porte
IPv4 e IPv6, dettagli e 200 righe di log di `ctop-rs-prova`. Le azioni sono state provate solo sui container di
prova (`ctop-rs-prova`, `ctop-rs-prova-tty`, `ctop-rs-prova-podman`), poi rimossi. `cargo run -- update --check`
raggiunge GitHub in TLS e, finché il repository non esiste, risponde `impossibile trovare l'ultima release: ...:
404` con codice 1.

**Scelte prese dove l'SRS lasciava spazio.**
- Repository: la proposta dell'SRS `maxeo/ctop-rs`, ramo `main`, scritta in un solo punto del codice
  (`ctop_core::update::REPO` e `BRANCH`); i due installatori hanno lo stesso valore come predefinito e il test
  `req_168_*` di `cap09_install_sh.rs` controlla che coincidano. Da confermare (D aperta nell'SRS).
- Client HTTP proprio in `ctop-engine::http` (niente runtime asincrono): risposte a lunghezza, a pezzi o fino alla
  chiusura, letture che riprendono dopo un timeout, così eventi e statistiche si fermano entro 250 ms. Lo usa
  anche `update`. TLS con rustls e `ring` (niente compilatore C in più su Windows), radici di `webpki-roots` per
  GitHub.
- Named pipe di Windows aperta come file: niente timeout di lettura (in verifica-manuale). I flussi lunghi girano
  in thread propri e si chiudono con il pipe.
- Eventi applicati dopo gli inspect pendenti, così uno stato arrivato con un evento non viene coperto da un
  inspect più vecchio. `health_status` senza esito (Podman 4.9) fa rifare l'inspect.
- Uptime calcolato all'inspect da `State.StartedAt` e fatto avanzare dal nucleo.
- Start fa prima un inspect (come ctop); un errore lì diventa `ActionError::Inspect`. Remove di un container in
  esecuzione lo ferma prima (errore di stop riportato come tale), poi rimuove senza `force`.
- Statistiche di Podman provate con campioni sintetici nel formato del collector di Podman: il Podman registrato
  (dentro Docker Desktop, cgroup v1) risponde `container does not have a cgroup`, e questa risposta d'errore
  registrata è provata a sua volta.
- Shell su Windows sempre dalla riga di comando (REQ-154); l'API exec solo su Linux e macOS.
- `update -h` scrive l'uso sull'errore standard con codice 0 (come `flag` di Go); un argomento sconosciuto dà
  `flag provided but not defined` e codice 2. Il testo d'uso elenca `--check`.
- Release: Linux con musl (`cross`), ARMv6 con `target-cpu=arm1176jzf-s`, Windows MSVC con `+crt-static`, macOS
  sulle macchine Intel e Apple di GitHub; il tag deve coincidere con la versione di `Cargo.toml`; immagine
  `ghcr.io/<repository>` da `scratch` con l'eseguibile musl.
- Testi italiani nuovi da approvare: tutte le voci `Update*` di `i18n/it.rs`.
- I test sui connettori non aspettano tempi fissi: ripetono la fotografia finché eventi, inspect e campioni sono
  arrivati (al massimo 10 secondi), così restano stabili anche con tutta la suite in parallelo.

**Differenze tra SRS e mockup.** Nessuna nuova: il mockup non copre `update`, installatori e connettori veri.

## Stato finale

- `cargo build`, `cargo test --workspace` (327 test verdi in più giri di fila, 2 ignorati che si lanciano a mano),
  `cargo clippy --all-targets -- -D warnings` e `cargo fmt --check` passano su Windows con la toolchain GNU.
- Requisiti: REQ-1 - REQ-224 hanno tutti un test `req_<n>` o una voce in `verifica-manuale.md`; lo controlla
  `cap12_copertura.rs` (REQ-203).
- Solo a mano (`verifica-manuale.md`): motore vero e TLS (REQ-1, REQ-2, REQ-9, REQ-20), statistiche Podman su
  cgroup v2 (REQ-21, REQ-30, REQ-32), named pipe senza timeout (REQ-6), terminali veri (REQ-13, REQ-15, REQ-44,
  REQ-45, REQ-47, REQ-48, REQ-95, REQ-98, REQ-111, REQ-112, REQ-114 - REQ-116, REQ-147, REQ-149, REQ-153,
  REQ-154), browser (REQ-75 - REQ-78), tempi di stop (REQ-70), log nel tempo (REQ-81, REQ-82), dettagli a
  schermo (REQ-138 - REQ-142), Podman lento (REQ-8), permessi e porta del registro (REQ-195 - REQ-197),
  `update` e installatori su sistemi veri (REQ-168 - REQ-192), build di release (REQ-178, REQ-201, REQ-202).
- Differenze tra SRS e mockup di tutte le fasi (dettagli nelle sezioni delle fasi): REQ-16 nomi casuali (SRS);
  REQ-18 conteggio dopo l'ora (mockup); REQ-40 colonne dell'aiuto di 28 celle (SRS); REQ-23/REQ-18 colonne di
  partenza (mockup); REQ-61 pannello che copre l'intestazione sui terminali bassi (mockup); REQ-62 righe vuote
  senza colonne (mockup); REQ-72 segnaposto `{repo}` e `{tag}` (mockup); REQ-105 fino alla prima riga caricata
  (mockup); REQ-109 ricerca attiva dopo `no match` (mockup); REQ-87 prima pagina che riempie la vista (mockup);
  nota della rete dell'host anche dagli indirizzi; ambiente del `mock` ridotto; PIDs a `-` se non in esecuzione;
  `/` apre il filtro con Env nascosto (mockup).
- Decisioni ancora aperte nell'SRS: D2, D5, D12 (vedi le fasi 1 e 2), testi italiani nuovi da approvare
  (fasi 4 e 5).

## Beta di ctop: `update --beta` e `update --install` (2026-12-14)

- D1 risolta: l'eseguibile si chiama `ctop` (`[[bin]]` del crate `ctop-rs`, `PROG` in `main.rs`), le release
  sono su `maxeo/ctop` come pre-release `v0.9.0-beta<n>`; la prima pubblicata è `0.9.0-beta3` (versione del workspace). I tag `v0.9.0-beta1` e `v0.9.0-beta2` sono
  rimasti senza release: il primo si è fermato sui test di `install.sh` su Linux (programmi finti non
  eseguibili), il secondo sui runner `macos-13` e `macos-14`, non più disponibili (ora `macos-latest` per tutti e
  due i target macOS).
- `update --beta` (REQ-225): release più alta dall'elenco dell'API, se non risponde dal feed `releases.atom`.
  `update --install <versione>` (REQ-226): controlla la pagina della release e installa anche una versione
  più vecchia. Confronto con le pre-release (REQ-169) in `update/version.rs`, uguale a quello di ctop Go 0.8.21.
- Gli installatori si scaricano dal ramo `master` di `maxeo/ctop` (quelli di ctop Go, che installano ogni
  versione): così dalla beta si torna al Go con `ctop update --install 0.8.20`. File di release `ctop-X-...`
  come quelli del Go. Workflow (REQ-227): pre-release per i tag con `-`, `latest` dell'immagine solo per le
  stabili.
- Test: `cap09_aggiornamento.rs` (`req_225_*`, `req_226_*`), `cap12_release.rs` (`req_227_*`). I test degli
  installatori tolgono dal PATH le cartelle che hanno già un `ctop`: con il nome nuovo, `install.ps1` aveva
  trovato e sostituito il `ctop.exe` installato davvero (rimesso con la release Go 0.8.20).
- Prova a mano su Windows con GitHub vero: `update --check`, `--check --beta`, `--install 9.9.9`, e downgrade
  dalla build 0.9.0-beta1 al Go 0.8.20 riuscito. 334 test passati, 2 ignorati; clippy e fmt puliti.

## Suggerimenti per le parole scritte male (2026-12-14)

- REQ-228 in `cli/suggest.rs`: distanza di Damerau-Levenshtein ristretta (come git), al massimo 2 modifiche e
  meno di metà delle lettere della parola suggerita; solo le parole alla distanza più piccola. Il programma
  suggerisce e non esegue mai la parola suggerita.
- Usata in `cli/startup.rs` (opzioni, campo di ordinamento, connettore, comando simile a `update`, che ora è
  un errore con codice 2 invece di aprire l'interfaccia) e in `update/mod.rs` (opzioni di `update`).
  Tradotto anche il segnaposto di `--install` (`version`, `versione`).
- Test: `cap08_suggerimenti.rs` (`req_228_*`). 340 test passati, 2 ignorati; clippy e fmt puliti.
