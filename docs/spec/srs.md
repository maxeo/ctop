# SRS · ctop-rs (nome provvisorio)

ctop-rs è un programma da terminale che mostra in tempo reale i container di Docker e di Podman con le loro metriche (CPU, memoria, rete, disco), i log, i dettagli di ciascuno, e permette di avviarli, fermarli, rimuoverli e di aprire una shell al loro interno. È una riscrittura nuova, non un fork: nasce dalle funzionalità di **ctop 0.8.19** (sorgente in `D:\ctop`) e deve offrire le stesse funzionalità, viste da chi lo usa.

**Convenzioni del documento.** L'interfaccia esiste in più lingue (capitolo 11). I testi a schermo riportati in questo documento sono quelli inglesi, la lingua di base, esatti tra apici inversi; ogni testo ha la sua traduzione in ogni lingua supportata. Le traduzioni non sono scritte qui: stanno in un catalogo dei testi che l'utente approva sul mockup; il capitolo 11 contiene solo un glossario dei termini ricorrenti. `<comando>` indica il nome dell'eseguibile, ancora da decidere (provvisorio: `ctop-rs`); dove un testo a schermo di ctop contiene `ctop` come nome del programma, qui è scritto `<comando>`. `<nome>` è il nome del container, `<versione>` il numero di versione del programma. "Riga di stato" è la riga dei messaggi sopra la barra dei tasti (REQ-43).

**Da confermare** (ogni punto è marcato `(da confermare)` nel requisito):
- nome del progetto e dell'eseguibile (`<comando>`) e repository delle release (`<repo>`);
- tasti identici a ctop 0.8.19;
- file di configurazione con lo stesso percorso e lo stesso formato di ctop;
- prefisso `CTOP_` delle variabili d'ambiente;
- connettore finto `mock` disponibile anche nelle versioni pubblicate;
- runC fuori dalla prima versione;
- immagine container pubblicata come in ctop;
- formato di `-v` senza la versione del compilatore;
- sintassi delle espressioni regolari della ricerca nei log;
- lingue della prima versione (inglese e italiano), nome dell'opzione `-lang` e della voce `lang`, comportamento con una lingua non valida, testi tradotti e non tradotti, formati, salvataggio della lingua, glossario italiano.

## 1. Avvio e connessione

- **REQ-1** - Avviato senza argomenti, il programma si collega da solo al motore dei container: Docker se c'è, altrimenti Podman, senza opzioni obbligatorie.
- **REQ-2** - Connettore `docker` (quello predefinito): se la variabile `DOCKER_HOST` è impostata usa quell'indirizzo, con `DOCKER_TLS_VERIFY` e `DOCKER_CERT_PATH` come fa il client Docker. Su Linux, senza `DOCKER_HOST`, prova nell'ordine `/var/run/docker.sock`, `$XDG_RUNTIME_DIR/docker.sock` (Docker rootless), l'indirizzo in `CONTAINER_HOST`, poi i socket di Podman nell'ordine di REQ-4. Su macOS e Windows, senza `DOCKER_HOST`, usa l'indirizzo predefinito di Docker per la piattaforma.
  - Un percorso conta solo se esiste ed è un socket: un file normale con quel nome viene saltato.
  - Nessun socket trovato: il programma prova comunque `/var/run/docker.sock` e continua a riprovare (REQ-10) finché un motore risponde.
- **REQ-3** - Connettore `podman` (`-connector podman`): usa `CONTAINER_HOST`, altrimenti `DOCKER_HOST`, altrimenti il primo socket di Podman trovato (solo su Linux). Se non ne trova nessuno mostra l'errore `no Podman API socket found (tried <socket provati, separati da ", ">); enable it with "systemctl --user enable --now podman.socket" (rootless) or "systemctl enable --now podman.socket" (root), or set CONTAINER_HOST` e riprova come in REQ-10.
- **REQ-4** - Ordine dei socket di Podman per un utente normale: `$XDG_RUNTIME_DIR/podman/podman.sock` (se la variabile è impostata), `/run/user/<uid>/podman/podman.sock`, `/run/podman/podman.sock`. Per l'utente root: `/run/podman/podman.sock` per primo, poi `$XDG_RUNTIME_DIR/podman/podman.sock`. Un percorso che compare due volte si prova una volta sola.
- **REQ-5** - `CONTAINER_HOST` è accettato solo con gli schemi `unix://`, `tcp://`, `http://` e `https://`. Con un altro schema (per esempio `ssh://`) il programma non si collega e mostra l'errore `CONTAINER_HOST="<valore>" is not supported: use a unix:// or tcp:// address (ssh:// is not)`, con qualunque connettore.
- **REQ-6** - Per verificare che il motore risponda il programma usa soltanto la richiesta di ping del motore (`/_ping`) e mai `/info` o `/version`, che Podman serve eseguendo `podman info` (decine di secondi su un Raspberry Pi Zero).
- **REQ-7** - Una connessione in corso ha 2 secondi di tolleranza: per i primi 2 secondi resta a schermo l'elenco (vuoto all'avvio, con `0 containers` nell'intestazione) e, se la connessione arriva entro quel tempo, l'elenco si riempie appena il motore risponde, senza aspettare l'aggiornamento successivo.
- **REQ-8** - Passati i 2 secondi senza connessione compare la schermata di connessione: un riquadro su tutto il terminale con il titolo ` <comando> - connecting ` nei colori normali del testo e una riga `[HH:MM:SS <fuso>] connecting to <indirizzo>`. La riga è visibile dal primo disegno della schermata (mai un riquadro vuoto) e si aggiorna sul posto ogni secondo.
  - Dal secondo 2 in poi la riga termina con ` (<n>s)`, i secondi di attesa.
  - Se l'indirizzo contiene `podman`, dopo i secondi si aggiunge ` - waiting for the Podman API service to start (socket activation); on slow devices this takes up to a minute`.
- **REQ-9** - Se la connessione cade mentre il programma è aperto, vale la stessa tolleranza di 2 secondi (l'elenco resta) e poi la schermata di REQ-8 con il testo `connection lost, reconnecting to <indirizzo>` al posto di `connecting to <indirizzo>`.
- **REQ-10** - Se il tentativo fallisce con un errore (socket rifiutato, indirizzo non valido, nessun socket di Podman), il titolo diventa ` <comando> - error ` in giallo, il testo diventa giallo e si aggiunge la riga `[HH:MM:SS <fuso>] <causa> (retrying in 3s)`. Il programma riprova ogni 3 secondi.
  - Ogni messaggio diverso si aggiunge sotto i precedenti, separato da una riga vuota; il messaggio di un tentativo in corso aggiorna la propria riga invece di aggiungerne una al secondo.
  - Si vedono i messaggi più recenti che entrano nel riquadro, il più nuovo in basso; il programma ne tiene al massimo 24.
- **REQ-11** - Appena il motore risponde, la schermata di connessione si chiude e compare l'elenco dei container.
- **REQ-12** - Nella schermata di connessione `q`, `Esc` e `Ctrl+C` chiudono il programma; gli altri tasti non fanno nulla.
- **REQ-13** - Il riquadro della schermata di connessione occupa tutto il terminale lasciando 2 colonne a sinistra e a destra e 1 riga sopra e sotto, e segue il ridimensionamento. Su un terminale piccolo, anche di dimensione 0x0, il riquadro resta di almeno 20x5 celle e il programma non va in errore.
- **REQ-14** - Con un nome di connettore che non esiste (`-connector pippo`) il programma termina scrivendo `error: invalid connector type "pippo"` sull'errore standard, con codice di uscita 1, e lascia il terminale com'era.
- **REQ-15** - In qualunque modo il programma termini (tasto di uscita, errore, segnale), il terminale torna com'era prima dell'avvio: schermo, cursore e modalità di input.
- **REQ-16** - Connettore finto `mock` (`-connector mock`), disponibile anche nelle versioni pubblicate, per provare il programma senza un motore di container (da confermare): mostra 20 container inventati con nomi casuali, di cui 4 con controllo di salute che passa da `starting` a `healthy` a `unhealthy` ogni 12 secondi; ogni 15 secondi uno a caso cambia stato (running, exited, paused); le metriche cambiano ogni secondo; il log di ciascuno riceve una riga di testo fisso ogni 250 ms; le azioni del menu rispondono con l'errore `action not implemented` nella riga di stato.
  - Il connettore `mock` compare nell'elenco dei connettori di `-h` (REQ-158).

Fuori da questa funzione: i contesti di Docker (`docker context`) non vengono letti, vale solo `DOCKER_HOST`; gli indirizzi `ssh://`; il connettore runC, che in ctop esiste solo su Linux (da confermare).

## 2. Elenco dei container

- **REQ-17** - L'elenco occupa tutto il terminale e, dall'alto in basso, contiene: l'intestazione (1 riga, se attiva), i titoli delle colonne (1 riga seguita da 1 riga vuota), una riga per container, l'eventuale pannello aperto sotto l'elenco (capitolo 3), l'eventuale riga di stato (REQ-43) e la barra dei tasti (REQ-39).
- **REQ-18** - Intestazione: una barra a tutta larghezza con lo sfondo bianco e il testo nero che contiene, dalla colonna 2, `<comando> - HH:MM:SS <fuso>` con l'ora locale aggiornata ogni secondo; dalla colonna 24 `<n> containers`, dove n è il numero di container mostrati dopo il filtro; dalla colonna 40 `filter: <testo>` quando c'è un filtro; a destra `v<versione>`, che finisce 4 colonne prima del bordo.
- **REQ-19** - `H` nasconde e mostra l'intestazione; l'elenco sale o scende di una riga.
- **REQ-20** - L'elenco si aggiorna ogni secondo: metriche, stati, container nuovi e container rimossi. I cambiamenti fatti fuori dal programma (avvio, arresto, pausa, riavvio, rimozione, cambio di nome, cambio della salute) compaiono senza intervento dell'utente, sia con gli eventi di Docker sia con quelli di Podman.
  - Un container ricreato da `docker compose` mostra il nome definitivo, non quello provvisorio `<id>_<nome>`.
  - Un container che si sta fermando conserva nome e ID nell'elenco, senza mostrare `-`.
- **REQ-21** - Con Podman le metriche si aggiornano ogni 5 secondi, il ritmo con cui Podman le fornisce; non è un errore e non compare alcun messaggio.
- **REQ-22** - Ogni container occupa una riga; le colonne compaiono nell'ordine configurato. Colonne attive di partenza: indicatore di stato, NAME, CID, CPU, MEM, NET RX/TX, IO R/W, PIDS, UPTIME. Le colonne disponibili sono quelle della tabella sotto.

| Nome nella configurazione | Titolo | Voce nel pannello Columns | Larghezza |
|---|---|---|---|
| `status` | (nessuno) | `Status Indicator` | 3 |
| `name` | `NAME` | `Container Name` | 30 |
| `id` | `CID` | `Container ID` | 12 |
| `image` | `IMAGE` | `Image name` | variabile |
| `ports` | `PORTS` | `Exposed ports` | variabile |
| `IPs` | `IPs` | `Exposed IPs` | variabile |
| `created` | `CREATED` | `Date created` | 19 |
| `cpu` | `CPU` | `CPU Usage` | variabile |
| `cpus` | `CPUS` | `CPU Usage (% of system total)` | variabile |
| `mem` | `MEM` | `Memory Usage` | variabile |
| `net` | `NET RX/TX` | `Network RX/TX` | variabile |
| `io` | `IO R/W` | `Disk IO Read/Write` | variabile |
| `pids` | `PIDS` | `Container PID Count` | 4 |
| `uptime` | `UPTIME` | `Running uptime duration` | variabile |
| `health` | `HEALTH` | `Health Check Status` | 10 |
| `restarts` | `RESTARTS` | `Restart Count` | 8 |

- **REQ-23** - Larghezza delle colonne: quelle a larghezza fissa (tabella di REQ-22) hanno sempre quella larghezza; quelle variabili si dividono in parti uguali lo spazio che resta; tra due colonne c'è una colonna vuota e la riga comincia dalla colonna 2 del terminale. Un testo più lungo della larghezza fissa viene tagliato.
- **REQ-24** - Indicatore di stato (3 celle, senza titolo): nella prima cella il simbolo della salute, nella terza quello dello stato.
  - Stato: running `▶` verde, exited `■` rosso, paused `‖` nel colore normale, created `◉` nel colore normale; uno stato diverso lascia la cella vuota.
  - Salute: healthy `☼` verde, unhealthy `⚠` rosso, starting `◌` giallo; un container senza controllo di salute lascia la cella vuota.
- **REQ-25** - NAME mostra il nome del container senza la `/` iniziale; CID i primi 12 caratteri dell'ID; IMAGE l'immagine come è stata indicata alla creazione.
- **REQ-26** - PORTS elenca prima le porte esposte e non pubblicate (`80/tcp`), poi quelle pubblicate (`<IP host>:<porta host> -> 80/tcp`); IPs elenca `<rete>:<IP>` per ogni rete, in ordine alfabetico, e il solo nome della rete quando il container non ha un indirizzo proprio (rete host). Nella riga si vede solo la prima voce dell'elenco (da confermare, vedi domanda D8).
- **REQ-27** - CREATED mostra data e ora di creazione nella forma `Thu Nov 26 07:44:03` (senza l'anno), nel fuso orario in cui il motore la restituisce.
- **REQ-28** - CPU è una barra con l'etichetta `<n>%`, dove n è la CPU usata in percentuale di un singolo processore (250% = due processori e mezzo, come `docker stats`). La barra è piena al più al 100%. Il colore della barra dipende dalla percentuale sul totale dell'host: verde fino a 70, giallo da 71 a 90, rosso oltre 90.
- **REQ-29** - CPUS è come CPU ma l'etichetta e la barra mostrano la percentuale sul totale dei processori dell'host.
- **REQ-30** - MEM è una barra verde con l'etichetta `<usata> / <limite>` e riempita in proporzione. La memoria usata è quella che mostra `docker stats`: l'uso meno la cache di file inattiva (`inactive_file` con cgroup v2, `total_inactive_file` con cgroup v1), sia con Docker sia con Podman.
- **REQ-31** - Una barra (CPU, CPUS, MEM) sotto il 5% viene disegnata comunque al 5% in nero, per far vedere la struttura della colonna.
- **REQ-32** - NET RX/TX mostra `<ricevuti> / <inviati>`, i totali dall'avvio del container sommati su tutte le reti; IO R/W mostra `<letti> / <scritti>`, i totali dei dischi, letti sia con cgroup v1 sia con cgroup v2.
- **REQ-33** - Le quantità in byte nell'elenco sono un numero intero seguito dall'unità `B`, `K`, `M`, `G`, `T` o `P` (multipli di 1024), arrotondato: `0B`, `512M`, `2G`.
- **REQ-34** - PIDS mostra il numero di processi del container.
- **REQ-35** - UPTIME mostra, per un container in esecuzione, il tempo dall'avvio; per uno fermo, quanto è rimasto acceso (dall'avvio all'arresto). Si usa una sola unità in inglese: `45 seconds`, `2 hours`, `1 day`, `3 weeks`. Il valore si aggiorna quando il programma rilegge i dati del container, non ogni secondo.
- **REQ-36** - HEALTH mostra `healthy` in verde, `unhealthy` in rosso, `starting` in giallo, `-` senza controllo di salute. RESTARTS mostra il numero di riavvii: 0 nel colore normale, da 1 a 5 in giallo, oltre 5 in rosso, `-` se non è noto.
- **REQ-37** - Per un container non in esecuzione le colonne delle metriche (CPU, CPUS, MEM, NET RX/TX, IO R/W, PIDS) mostrano `-` e la barra vuota; nome, ID, immagine, porte, uptime, salute e riavvii restano.
- **REQ-38** - Cursore: un container alla volta è selezionato e la sua riga è evidenziata per intero (sfondo bianco, testo nero), oppure solo nella seconda colonna quando l'opzione `fullRowCursor` è `false`. All'avvio è selezionata la prima riga. Il cursore segue il container, non la posizione: se l'ordine cambia resta sullo stesso container; se il container sparisce (rimosso o escluso dal filtro) passa alla prima riga.
- **REQ-39** - Barra dei tasti: le ultime 2 righe del terminale, come in nano, con il tasto in video inverso seguito dall'etichetta, in colonne di uguale larghezza riempite dall'alto in basso. Contenuto esatto, in quest'ordine: `Enter` Menu, `l ←` Logs, `o →` Details, `e` Shell, `f` Filter, `s` Sort, `a` All containers, `c` Columns, `h` Help, `q Esc` Quit.
- **REQ-40** - `h` o `?` mostrano sotto l'elenco tutti i tasti, in colonne larghe 28 celle (quante ne entrano, almeno 2 righe). Contenuto esatto, in quest'ordine: `Enter` Container menu, `↑ ↓` Select container, `PgUp PgDn` Page up / down, `l ←` Logs, `o →` Single view, `e` Shell, `w` Open in browser, `f` Filter, `s` Sort field, `r` Reverse sort, `a` All containers, `c` Columns, `H` Header, `S` Save config, `h Esc` Hide help, `q Esc ^C` Quit. `h` o `?` di nuovo, `Esc` o `Ctrl+C` tornano alla barra di 2 righe.
- **REQ-41** - Tasti dell'elenco (da confermare: identici a ctop 0.8.19): `↑` o `k` e `↓` o `j` spostano il cursore di una riga (fermo in cima e in fondo); `PgUp` o `Ctrl+↑` e `PgDn` o `Ctrl+↓` lo spostano di una pagina (le righe visibili); `Enter` apre il menu del container (capitolo 4); `l` o `←` la vista log (capitolo 5); `o` o `→` la vista singola (capitolo 6); `e` la shell (capitolo 7); `w` apre nel browser (REQ-74); `a` alterna tutti i container e solo quelli in esecuzione; `r` inverte l'ordine; `f` filtro, `s` ordinamento, `c` colonne (capitolo 3); `S` salva la configurazione (REQ-167); `H` intestazione (REQ-19); `h` o `?` aiuto (REQ-40).
- **REQ-42** - L'elenco scorre in modo che il container selezionato sia sempre visibile; le righe in fondo riservate a pannello, riga di stato e barra dei tasti non vengono mai coperte dalle righe dei container.
- **REQ-43** - Riga di stato: i messaggi (esiti delle azioni, errori, configurazione salvata, apertura nel browser) compaiono per 10 secondi in una riga sopra la barra dei tasti, con lo sfondo dell'intestazione; gli errori hanno il testo rosso. Il messaggio non prende il tasto successivo: l'elenco continua a rispondere ai tasti mentre è visibile. Con più messaggi arrivati insieme si vede l'ultimo.
- **REQ-44** - Uscita dall'elenco: `q` chiude il programma. `Esc` e `Ctrl+C` nascondono prima l'aiuto completo, se è aperto, altrimenti chiudono il programma.
  - Un `Esc` seguito entro 50 ms da un altro tasto è l'inizio di una sequenza del terminale e non chiude il programma.
- **REQ-45** - Le sequenze dei tasti Home e Fine che alcuni terminali mandano (`\e[H`, `\e[F`, `\e[1~`, `\e[4~`, `\e[7~`, `\e[8~`, `\eOH`, `\eOF`, per esempio PuTTY, MobaXterm, rxvt, tmux) sull'elenco non hanno effetto: in particolare la `H` di `\e[H` non nasconde l'intestazione.
- **REQ-46** - Elenco vuoto (nessun container, o nessuno che passa il filtro): restano intestazione, titoli e barra dei tasti; `Enter`, `l`, `←`, `o`, `→`, `e` e `w` non fanno nulla.
- **REQ-47** - Al ridimensionamento del terminale tutto si ridispone per la nuova dimensione e il container selezionato resta visibile. Nessuna dimensione, nemmeno 0x0, fa andare in errore il programma.
- **REQ-48** - Su Windows la rotella del mouse funziona come `↑` e `↓` nell'elenco, nei pannelli sotto l'elenco, nei menu e nella vista singola; il testo si seleziona con Maiusc + trascinamento. Su Linux e macOS il programma non cattura il mouse nell'elenco, nei pannelli e nei menu: la rotella arriva come frecce dal terminale.
- **REQ-49** - Con l'opzione `-i` tutti i testi e i bordi che normalmente sono chiari diventano neri e il testo della riga selezionata diventa bianco, per i terminali a sfondo chiaro.

Fuori da questa funzione: la selezione di un container con il clic del mouse; l'ordinamento per salute o per riavvii (non esiste in ctop).

## 3. Filtro, ordinamento e colonne

- **REQ-50** - `f` apre la casella `Filter` in basso, sopra la riga di stato e la barra dei tasti, con il bordo azzurro, il titolo verde e il filtro attuale già scritto. La casella è larga 20 caratteri più i margini.
- **REQ-51** - Il filtro si applica mentre si scrive: a ogni modifica del testo l'elenco e la scritta `filter: <testo>` dell'intestazione si aggiornano.
- **REQ-52** - Nella casella si possono scrivere solo lettere `a-z` e `A-Z`, cifre e i caratteri `-` `_` `.` `/` `:` `@`, fino a 20 caratteri; gli altri tasti sono ignorati. Backspace (inviato come 0x08 o 0x7F) cancella l'ultimo carattere; `Ctrl+U` cancella tutto.
- **REQ-53** - Un container è mostrato quando il suo nome contiene il testo del filtro, letto come espressione regolare e con distinzione tra maiuscole e minuscole (quindi `.` vale qualunque carattere). L'ID non conta (vedi domanda D3).
  - Filtro vuoto: tutti i container.
  - Il filtro si combina con `a`: con solo i container in esecuzione, il filtro si applica a quelli.
- **REQ-54** - `Enter` chiude la casella e tiene il filtro. `Esc` o `Ctrl+C` cancellano il filtro (tornano tutti i container) e chiudono la casella.
- **REQ-55** - `s` apre sotto l'elenco il pannello `Sort Field`, largo quanto il terminale, con i campi in ordine alfabetico: `cpu`, `id`, `io`, `mem`, `mem %`, `name`, `net`, `pids`, `state`, `uptime`; il cursore parte sul campo attuale. Mentre il pannello è aperto la barra dei tasti contiene esattamente: `↑ ↓` Sort field, `r` Reverse, `Enter` Keep, `Esc` Cancel.
- **REQ-56** - Nel pannello `Sort Field` spostare il cursore (`↑`, `↓`, `k`, `j`, rotella su Windows) riordina subito l'elenco per quel campo; `r` inverte subito l'ordine; `Enter` o `s` chiudono il pannello tenendo campo e verso; `Esc`, `q` e `Ctrl+C` lo chiudono rimettendo il campo e il verso che c'erano all'apertura.
- **REQ-57** - Regole di ordinamento: `cpu`, `mem` (memoria usata), `mem %`, `net` (ricevuti + inviati), `io` (letti + scritti), `pids` e `uptime` dal valore più alto; `id` e `name` in ordine crescente, con le maiuscole prima delle minuscole; `state` nell'ordine running, paused, exited, poi created e gli altri. A parità di valore decide il nome, in ordine crescente. L'ordine inverso rovescia tutto l'elenco.
  - `uptime` confronta la durata e non il testo: `25 weeks` viene prima di `3 weeks`, che viene prima di `2 hours`.
- **REQ-58** - Ordinamento di partenza: `state`, non invertito.
- **REQ-59** - `c` apre sotto l'elenco il pannello `Columns` con una riga per ognuna delle 16 colonne, nell'ordine attuale: la voce della tabella di REQ-22, spazi fino alla voce più lunga più 2, poi `[X]` se la colonna è visibile o `[ ]` se è nascosta. Mentre il pannello è aperto la barra dei tasti contiene esattamente: `↑ ↓` Select column, `Enter` Show / hide, `PgUp` Move left, `PgDn` Move right, `Esc` Close.
- **REQ-60** - Nel pannello `Columns`: `↑`, `↓`, `k`, `j` (e la rotella su Windows) spostano il cursore; `Enter`, `Spazio` o `x` mostrano o nascondono la colonna; `PgUp` o `Ctrl+↑` spostano la colonna di un posto a sinistra (in su nel pannello) e il cursore la segue; `PgDn` o `Ctrl+↓` la spostano a destra. Ogni modifica compare subito nell'elenco. `Esc`, `q`, `Ctrl+C` o `c` chiudono il pannello tenendo le modifiche, che valgono fino all'uscita se non si salva la configurazione (REQ-167).
- **REQ-61** - Mentre un pannello (`Sort Field` o `Columns`) è aperto l'elenco resta visibile sopra di esso e continua ad aggiornarsi ogni secondo; il container selezionato resta visibile.
- **REQ-62** - Nessuna combinazione di colonne fa terminare il programma: con una sola colonna visibile, con sole colonne a larghezza fissa o con nessuna colonna l'elenco continua a funzionare (da confermare, vedi domanda D2).

Fuori da questa funzione: filtrare per immagine, stato o etichette.

## 4. Menu del container e azioni

- **REQ-63** - `Enter` sull'elenco apre il menu del container selezionato: un riquadro con il bordo azzurro e il titolo verde `Menu`, in alto a sinistra sopra l'elenco. La voce sotto il cursore è evidenziata (testo nero su sfondo bianco); il cursore parte dalla prima voce.
- **REQ-64** - Voci del menu, in quest'ordine:
  - sempre: `[o] single view`, `[l] log view`;
  - container in esecuzione: `[s] stop`, `[p] pause`, `[r] restart`, `[X] stop + remove`, `[e] exec shell`, e `[w] open in browser` solo se ha una porta TCP pubblicata;
  - container exited o created: `[s] start`, `[R] remove`;
  - container in pausa: `[p] unpause`;
  - sempre, in fondo: `[C] commit to image`, `[c] cancel`.
  - Un container in un altro stato (per esempio restarting o dead) ha solo le voci "sempre".
- **REQ-65** - Nel menu `↑`, `↓`, `k`, `j` (e la rotella su Windows) spostano il cursore; `Enter` esegue la voce sotto il cursore.
- **REQ-66** - Scorciatoie del menu: `o` vista singola, `l` vista log, `C` commit, `c` chiude il menu. `s` ferma un container in esecuzione e avvia uno exited o created; `p` mette in pausa uno in esecuzione e riprende uno in pausa; `r` riavvia, `e` apre la shell e `w` apre nel browser solo per un container in esecuzione (`w` solo con una porta pubblicata). `R` (remove) e `X` (stop + remove) funzionano in ogni stato (da confermare, vedi domanda D9).
- **REQ-67** - Qualunque altro tasto, compresi `Esc`, `q` e `Ctrl+C`, chiude il menu senza fare nulla e torna all'elenco.
- **REQ-68** - Start, stop, remove, pause, unpause, restart e stop + remove chiedono conferma in un riquadro con il titolo `Confirm`, il testo `<azione> container <nome>?` (azione: `start`, `stop`, `remove`, `pause`, `unpause`, `restart`, `stop and remove`) e le voci `[c]ancel` e `[y]es`, con il cursore su `[c]ancel`.
  - `y`, oppure `Enter` su `[y]es`, eseguono l'azione.
  - `c`, `q`, `Esc`, `Ctrl+C`, oppure `Enter` su `[c]ancel`, annullano.
  - `↑`, `↓`, `k`, `j` (e la rotella su Windows) spostano il cursore.
- **REQ-69** - Dopo la conferma (eseguita o annullata) si torna all'elenco, non al menu.
- **REQ-70** - Effetto delle azioni: stop ferma il container concedendogli 3 secondi prima di forzarlo; restart lo riavvia con gli stessi 3 secondi; start lo avvia; pause e unpause lo mettono in pausa e lo riprendono; remove lo rimuove senza forzare; stop + remove lo ferma (se è in esecuzione) e poi lo rimuove. Dopo un'azione riuscita lo stato nell'elenco cambia subito.
- **REQ-71** - Un'azione che fallisce lascia il container com'è e mostra nella riga di stato, in rosso, `cannot <verbo> container: <causa del motore>` con verbo `start`, `stop`, `remove`, `pause`, `unpause`, `restart` o `commit`; se lo start non riesce a leggere il container il testo è `cannot inspect container: <causa>`.
  - Esempio: remove di un container in esecuzione (scorciatoia `R`) mostra l'errore del motore.
- **REQ-72** - Commit: la voce `[C] commit to image` apre in basso la casella `Commit as Image`, lunga 60 caratteri, con già scritto `<nome>-snapshot` (le `/` del nome diventano `-`). Si scrive come nella casella del filtro (REQ-52, fino a 60 caratteri).
  - `Enter` con la casella vuota non fa nulla e torna all'elenco.
  - `Enter` con un testo: la parte dopo l'ultimo `:` (se il `:` non è il primo carattere) è il tag, il resto il nome dell'immagine; senza `:` il tag è `latest`. Segue la conferma `commit <nome> as <immagine>:<tag>?` con le voci di REQ-68.
  - Confermato: si crea l'immagine e la riga di stato mostra `committed <nome> as <immagine>:<tag>`.
  - `Esc` o `Ctrl+C` nella casella annullano.
  - Il commit è disponibile in ogni stato del container.
- **REQ-73** - Le voci `[o] single view`, `[l] log view` e `[e] exec shell` aprono la vista singola (capitolo 6), la vista log (capitolo 5) e la shell (capitolo 7) del container.
- **REQ-74** - Apri nel browser (voce `[w]` del menu o tasto `w` sull'elenco): l'indirizzo è `http://<host>:<porta>/` con la porta TCP pubblicata sull'host più bassa del container; a parità di porta vale l'indirizzo IPv4; se l'indirizzo dell'host è vuoto, `0.0.0.0` o `::` si usa `localhost`; un indirizzo IPv6 va tra parentesi quadre. Le porte UDP non contano.
- **REQ-75** - Il browser predefinito del sistema si apre in background e quello che scrive non compare mai sullo schermo del programma.
- **REQ-76** - In una sessione SSH (variabile `SSH_CONNECTION` o `SSH_TTY` impostata) il browser non si apre: la riga di stato mostra `open <indirizzo> in your browser`, con `localhost` sostituito dall'indirizzo del server SSH (il terzo campo di `SSH_CONNECTION`).
- **REQ-77** - Su Linux senza sessione grafica (né `DISPLAY` né `WAYLAND_DISPLAY`) il browser non si apre e la riga di stato mostra `open <indirizzo> in your browser`.
- **REQ-78** - Se il browser non si può avviare la riga di stato mostra `cannot open a browser here, open <indirizzo>`.
- **REQ-79** - `w` sull'elenco per un container senza porte TCP pubblicate mostra nella riga di stato `<nome> has no published TCP port to open`.

Fuori da questa funzione: kill, rimozione forzata, rinomina, gestione delle immagini e dei volumi.

## 5. Vista log

- **REQ-80** - La vista log si apre per il container selezionato con `l` o `←` sull'elenco, con la voce `[l] log view` del menu e con `l` nella vista singola. Occupa tutto il terminale: in alto una barra in video inverso con ` Logs [<nome>]`; sotto, le righe del log a tutta larghezza, senza bordo, così che il testo selezionato nel terminale contenga solo righe di log; in fondo la riga di stato della vista (in video inverso quando non è vuota) e la barra dei tasti su 2 righe, su 3 quando i tasti del modo attuale non entrano in 2 alla larghezza attuale.
- **REQ-81** - All'apertura la vista mostra le ultime 20 righe del log e segue quelle nuove man mano che arrivano (come `tail -f`). Un container fermo mostra le sue ultime righe e la cronologia, senza righe nuove.
- **REQ-82** - Il log contiene uscita standard ed errore standard. Le intestazioni binarie che Docker aggiunge ai log dei container senza TTY non compaiono mai nel testo, anche per righe lunghe 10 o 32 byte; le sequenze ANSI (colori, movimenti del cursore) sono tolte.
- **REQ-83** - Le righe lunghe vanno a capo in base alle celle del terminale: i caratteri larghi (cinesi, giapponesi, la maggior parte delle emoji) contano 2 celle, un carattere non viene mai spezzato, le lettere accentate restano intere e un carattere largo che non entra passa alla riga sotto.
- **REQ-84** - Un orario all'inizio di una riga è in azzurro (ciano): data e ora ISO 8601 con spazio o `T`, frazione di secondo facoltativa (con `.` o `,`), fuso facoltativo (`Z` o `±hh:mm` o `±hhmm`), anche tra parentesi quadre; se ci sono due orari consecutivi (quello di REQ-85 e quello dell'applicazione) sono in azzurro entrambi.
- **REQ-85** - `t` mostra e nasconde davanti a ogni riga l'orario registrato dal motore, nella forma `2026-11-17 08:49:09.250` in ora locale.
- **REQ-86** - Scorrimento: `↑` o `k` e `↓` o `j` di una riga; la rotella di 3 righe; `PgUp` o `Ctrl+↑` e `PgDn` o `Ctrl+↓` di una schermata (le righe di testo visibili).
- **REQ-87** - Arrivati in cima alle righe caricate, continuare a salire carica le 200 righe precedenti; la riga sullo schermo resta ferma e si sale per vedere le nuove. In cima al log non si carica più nulla.
- **REQ-88** - Scendendo oltre l'ultima riga compaiono righe vuote sotto di essa per far posto a quelle nuove, lasciando a schermo almeno 20 righe di log (o tutte, se sono meno o se lo schermo è più basso); le righe nuove riempiono lo spazio vuoto e poi la vista le segue.
- **REQ-89** - Quando la vista non è in fondo, le righe nuove non la spostano; tornando in fondo la vista le segue di nuovo.
- **REQ-90** - `Home` mostra l'inizio del log: le prime 200 righe; scendendo si caricano le 200 successive alla volta, finché la vista raggiunge le righe più recenti e torna a seguire quelle nuove. Se il log intero sta in 200 righe, le mostra tutte e segue quelle nuove. Se l'inizio del log è già caricato, porta solo in cima.
- **REQ-91** - `End` mostra le righe più recenti e torna a seguire quelle nuove, come se si fosse scesi oltre la fine: le ultime 20 righe in alto e lo spazio per le nuove sotto. Se la vista mostrava una parte vecchia del log, ricarica le ultime 200 righe più quelle arrivate nel frattempo.
- **REQ-92** - Mentre si carica l'inizio o la fine del log, o si cerca nell'intero log, la barra del titolo mostra ` Logs [<nome>] (loading...)`.
- **REQ-93** - Caricando pagine precedenti o successive nessuna riga viene saltata o ripetuta, anche quando più righe hanno lo stesso orario.
- **REQ-94** - Memoria limitata: la vista tiene al massimo 50.000 righe (più un margine del 10% prima di scartare); le righe più lontane dallo schermo vengono scartate e ricaricate dal motore quando si torna a esse. Mentre si guarda una parte vecchia del log, le righe nuove arrivate vengono tenute da parte fino a 10.000 (oltre, si scartano le più vecchie di queste, che verranno ricaricate). La ricerca nell'intero log legge il log come flusso e tiene in memoria solo le righe intorno alla corrispondenza: la memoria usata non cresce con la dimensione del log.
- **REQ-95** - `Home` e `End` funzionano anche con le sequenze di REQ-45 (PuTTY, MobaXterm, rxvt, tmux); una sequenza sconosciuta viene ignorata e non chiude la vista.
- **REQ-96** - Tasti nel modo normale (nessuna ricerca, nessuna selezione): `Ctrl+F` o `/` aprono la ricerca; `t` orari; `s` o `Ctrl+S` o un clic del mouse passano alla selezione del testo; `q`, `←`, `→` e qualunque tasto senza un significato in questo modo (compresi `Enter` e `Tab`) chiudono la vista. La barra dei tasti contiene esattamente: `^F` Search, `t` Timestamps, `Home` Start of log, `End` Newest lines, `PgUp` Page up, `PgDn` Page down, `s ^S` Select text, `Click` Select text, `q` Close, `← →` Close.
- **REQ-97** - Chiudendo la vista log si torna sempre all'elenco dei container, da dovunque sia stata aperta.
- **REQ-98** - Nel modo normale il programma cattura il mouse, così la rotella fa scorrere il log in ogni terminale, anche su Linux e macOS.
- **REQ-99** - Ricerca: `Ctrl+F` o `/` aprono nella riga di stato il campo `Search (Tab) [Base] All words Regex: <testo>_`, con il modo attuale tra parentesi quadre. La barra dei tasti contiene esattamente: `Enter` Search, `Tab` Mode: <modo>, `n N` after Enter, `Esc` Cancel, `^U` Clear, `↑ ↓` Scroll, `PgUp` Page up, `PgDn` Page down, `Home` Start of log, `End` Newest lines, `^S Click` Select text.
- **REQ-100** - Mentre si scrive, la ricerca si ripete a ogni tasto sulle righe caricate: le corrispondenze sono evidenziate (testo nero su giallo) e la vista va alla riga corrispondente più vicina, la prima sopra la posizione di partenza, altrimenti la prima sotto, mettendola al centro dello schermo; quella riga ha le corrispondenze in nero su verde.
  - Nessuna riga caricata corrisponde: la vista torna dov'era all'apertura del campo e il campo termina con `   (no match in the loaded lines, Enter searches the whole log)`.
- **REQ-101** - Nel campo si scrive qualunque carattere singolo, compresi spazio, lettere accentate e caratteri larghi; anche `t`, `k`, `j`, `n`, `q`, `s` sono testo e non comandi. Backspace (0x08 o 0x7F) cancella l'ultimo carattere intero; `Ctrl+U` cancella tutto.
- **REQ-102** - `Tab` cambia il modo, a giro: Base, All words, Regex, di nuovo Base, e la ricerca si ripete.
- **REQ-103** - Modi di ricerca, tutti senza distinzione tra maiuscole e minuscole:
  - Base: il testo come è scritto, spazi compresi, in qualunque punto della riga;
  - All words: le parole separate da spazi, tutte presenti nella riga, in qualunque ordine e anche dentro parole più lunghe, ognuna evidenziata (`warn power main` trova `WARNING (MainThread) ... power state`);
  - Regex: un'unica espressione regolare, spazi compresi, nella sintassi di ctop 0.8.19, cioè la famiglia RE2 senza riferimenti all'indietro né lookaround (da confermare).
  - Un testo vuoto o di soli spazi non cerca nulla.
- **REQ-104** - Un'espressione non valida (per esempio scritta a metà) non evidenzia nulla e il campo termina con `   (<messaggio dell'errore>)`; `Enter` con un'espressione non valida lascia il campo aperto con l'errore.
- **REQ-105** - `Enter` nel campo: con il testo vuoto chiude il campo senza ricerca; se una riga caricata corrisponde, chiude il campo e tiene la ricerca; se nessuna riga caricata corrisponde cerca nell'intero log, prima nelle righe più vecchie e poi in quelle più nuove, e mostra la corrispondenza trovata con fino a 100 righe prima e 100 dopo; se non la trova, la riga di stato mostra `no match`.
- **REQ-106** - `Esc` o `Ctrl+C` nel campo annullano la ricerca e tolgono l'evidenziazione: se l'utente non ha fatto scorrere la vista mentre scriveva, la vista torna dov'era; se l'ha fatta scorrere, resta dove si trova.
- **REQ-107** - Mentre il campo è aperto `↑`, `↓`, `PgUp`, `PgDn`, `Ctrl+↑`, `Ctrl+↓`, `Home`, `End` e la rotella fanno scorrere il log senza chiudere il campo; il carattere scritto dopo cerca a partire dalla nuova posizione.
- **REQ-108** - Con una ricerca attiva (dopo `Enter`) la riga di stato mostra `Search [<modo>]: "<testo>"` e la barra dei tasti contiene esattamente: `n` Older match, `N` Newer match, `Enter` Next, same way, `Tab` Mode: <modo>, `^F` New search, `Esc` End search, `Home` Start of log, `End` Newest lines, `PgUp` Page up, `PgDn` Page down, `q` Close, `← →` Close.
- **REQ-109** - Con una ricerca attiva: `n` va alla corrispondenza più vecchia successiva, `N` a quella più nuova; `Enter` alla successiva nella direzione dell'ultimo spostamento (su, `n`, `End` o rotella in su: più vecchia; giù, `N`, `Home` o rotella in giù: più nuova). La prima ricerca parte dalle righe sullo schermo.
  - Nessuna riga caricata corrisponde in quella direzione: per le più vecchie si cerca nella parte del log prima di quella caricata; per le più nuove si cerca nel resto del log solo quando la vista mostra una parte vecchia del log. Se non c'è, la riga di stato mostra `no older match` o `no newer match`.
- **REQ-110** - Con una ricerca attiva `Tab` ripete la stessa ricerca nel modo successivo; se il testo non è un'espressione valida per il modo Regex, la riga di stato mostra `not a valid regex: <errore>` e si passa al modo dopo Regex (Base). `Ctrl+F` o `/` aprono una ricerca nuova con il campo vuoto; `Esc` o `Ctrl+C` terminano la ricerca e tolgono l'evidenziazione.
- **REQ-111** - Selezione del testo: un clic (qualunque tasto del mouse), `s` o `Ctrl+S` lasciano il mouse al terminale, così trascinando si seleziona e si copia il testo. La riga di stato mostra `SELECTION: drag with the mouse to select, the terminal copies` (seguito da `   Search [<modo>]: "<testo>"` se c'è una ricerca attiva). La barra dei tasti contiene esattamente: `Esc` Back, `s ^S` Back, `^F` Search, `PgUp` Page up, `PgDn` Page down, `Home` Start of log, `End` Newest lines, `q` Close, `← →` Close; con una ricerca attiva sono preceduti da `n` Older match, `N` Newer match, `Enter` Next, same way, `Tab` Mode: <modo>.
- **REQ-112** - Nella selezione: `s`, `Ctrl+S`, `Esc` e `Ctrl+C` tornano al modo normale; i tasti di scorrimento della tastiera, `t` e i tasti della ricerca funzionano come nel modo normale; `q`, `←`, `→` chiudono la vista; gli altri tasti non fanno nulla, così le scorciatoie di copia (per esempio `Ctrl+Insert`) non chiudono la vista.
- **REQ-113** - Mentre il campo di ricerca è aperto, `Ctrl+S` o un clic passano alla selezione e il campo resta aperto; `Ctrl+S` di nuovo torna al modo normale.
- **REQ-114** - `Esc` e `Ctrl+C` tornano indietro di un livello alla volta, in quest'ordine: chiudono il campo di ricerca, poi la selezione, poi la ricerca attiva, e solo alla fine chiudono la vista log. `Esc` seguito entro 50 ms da un altro tasto è l'inizio di una sequenza e non conta come `Esc`.
- **REQ-115** - Più tasti premuti in fretta chiudono al massimo la vista log: non chiudono mai il programma.
- **REQ-116** - Al ridimensionamento del terminale le righe vanno di nuovo a capo per la nuova larghezza.

Fuori da questa funzione: salvare il log su file, seguire i log di più container insieme, filtrare per stdout o stderr.

## 6. Vista singola

- **REQ-117** - La vista singola si apre per il container selezionato con `o` o `→` sull'elenco e con la voce `[o] single view` del menu. Occupa tutto il terminale e si aggiorna ogni secondo.
- **REQ-118** - Con un terminale più piccolo di 40 colonne o di 16 righe la vista mostra solo `screen too small!` in alto a sinistra; i tasti funzionano lo stesso e, allargando il terminale, la vista ricompare.
- **REQ-119** - Disposizione, dall'alto: il riquadro dell'intestazione; i pannelli CPU, MEM, NET e IO; il pannello Env con le variabili d'ambiente nelle righe che restano (solo se sono almeno 3); la barra dei tasti nelle ultime 2 righe. Da 110 colonne in su CPU e MEM stanno affiancati (metà larghezza ciascuno) e sotto di loro NET e IO; sotto 110 colonne i quattro pannelli stanno uno sopra l'altro a tutta larghezza.
- **REQ-120** - Altezze dei pannelli (minima, preferita, massima). Da 110 colonne: riga CPU|MEM 5, 10, 14; riga NET|IO 6, 6, 10. Sotto 110 colonne: CPU 5, 8, 12; MEM 4, 5, 9; NET 6, 6, 10; IO 6, 6, 10. I pannelli prendono prima l'altezza preferita lasciando a Env almeno 5 righe (o il numero di variabili più 2, se è minore); salgono oltre la preferita, fino alla massima, solo se Env non ha bisogno delle righe (Env vuole il numero di variabili più 2 righe, almeno 3). Le righe in più si danno una per volta a ogni pannello a turno.
- **REQ-121** - Intestazione: riquadro con il titolo ` <nome> `. Prima riga: l'immagine in grassetto a sinistra e `● <stato>` in grassetto a destra, colorato come in REQ-123 (`unknown` se lo stato non è noto). Sotto, i campi `id`, `uptime`, `created`, `health`, `restarts`, `pids`, `IPs`, `ports`, in quest'ordine, disposti da sinistra a destra in 1 colonna (meno di 64 colonne di terminale), 2 colonne (da 64 a 134) o 3 colonne (da 135); il nome del campo è nel colore secondario (verde), il valore nel colore normale.
- **REQ-122** - Valori dei campi dell'intestazione: `id` i primi 12 caratteri; `uptime` per un container in esecuzione aggiornato ogni secondo, con una sola unità come in REQ-35; `created` come nell'elenco; `health` colorato come in REQ-123 e `N/A` senza controllo di salute; `pids` il numero attuale; `IPs` le voci `<rete>:<IP>` separate da `, ` e, per la rete host, `host`; `ports` le voci separate da `, ` oppure `none`; un altro campo vuoto mostra `-`. Un valore che non entra viene tagliato con `…`.
- **REQ-123** - Colori di stato e salute nella vista singola: running e healthy verde; paused, starting, created e restarting giallo; exited, dead, unhealthy e destroyed rosso; gli altri nel colore normale.
- **REQ-124** - Pannello CPU: titolo `CPU` finché non ci sono dati, poi `CPU <attuale>% · avg <media>% · peak <massimo>%`, calcolati sui valori visibili nel grafico. Il grafico a barre verticali è verde, ha un valore per colonna, il più recente sul bordo destro, e riempie tutta la larghezza. In alto a destra la scala `<massimo della scala>%`, che è il più piccolo tra 5, 10, 25, 50 e 100 non inferiore al picco (oltre 100, il multiplo di 100 successivo). I valori sono la percentuale sul totale dell'host (da confermare, vedi domanda D7).
- **REQ-125** - Pannello MEM: titolo `MEM` finché non ci sono dati, poi `MEM · peak <massimo>`. Prima riga: `<usata> / <limite>` a sinistra e `<percentuale>%` con una cifra decimale, in grassetto, a destra; colore verde sotto 70%, giallo da 70% a meno di 90%, rosso da 90%. Seconda riga: una barra di `█` nel colore della percentuale per la parte usata e `░` per il resto, con almeno una cella piena se la memoria usata è maggiore di zero. Con almeno 4 righe interne, sotto c'è lo storico in blu, misurato da un livello sotto il minimo così che il valore più basso sia un quarto del più alto; uno storico piatto è alto un quarto. Limite 0: `0.0%`.
- **REQ-126** - Pannelli NET e IO: ognuno è diviso in due metà. NET: `↓ RX <velocità>/s   peak <velocità>/s` con `↓ RX` verde, e `↑ TX ...` con `↑ TX` giallo; IO: `↓ read` verde e `↑ write` giallo. Sotto ogni titolo il grafico della velocità nel suo colore, più recente a destra, a tutta larghezza. La velocità è la differenza tra due totali consecutivi; quando il totale diminuisce (contatore azzerato) quel punto si salta. Con Podman vedi domanda D6.
- **REQ-127** - Container sulla rete host: quando entrambe le velocità di NET sono zero e il pannello ha almeno 3 righe interne, compare `host network: the traffic is not counted per container` nel colore secondario.
- **REQ-128** - Gli storici dei grafici tengono 1024 valori, abbastanza per riempire la larghezza di qualunque terminale usuale.
- **REQ-129** - Pannello Env: titolo `Env (<numero>)`, variabili ordinate per nome senza distinzione tra maiuscole e minuscole e con i numeri confrontati per valore (`VAR_2` prima di `VAR_10`); ogni riga è `<nome>` in azzurro, `=` nel colore secondario e il valore. La colonna dei nomi è larga quanto il nome più lungo, al massimo 32 celle e al massimo un terzo della larghezza. I valori troppo lunghi sono tagliati con `…`. I valori segreti sono oscurati (REQ-193). Senza variabili: `no environment variables`.
  - Quando le righe non entrano tutte, il titolo aggiunge ` · lines <prima>-<ultima> of <totale>` e sul bordo destro compaiono `▲` (c'è altro sopra) e `▼` (c'è altro sotto).
- **REQ-130** - La vista ha tre modi: nessun pannello selezionato, un pannello selezionato, vista di dettaglio. La barra dei tasti contiene esattamente:
  - nessuna selezione: `Enter` Select panel, `PgUp/Dn` Container, `↑ ↓` Scroll env, `/` Filter env, `l` Logs, `m` Menu, `e` Shell, `Esc ← →` List;
  - pannello selezionato: `Enter` Details, `← → ↑ ↓` Move, `PgUp/Dn` Container, `Esc` Unselect, `l` Logs, `q` List;
  - vista di dettaglio: `↑ ↓ PgUp/Dn` Scroll, `← →` Other panel, `/` Filter, `Home End` Top/end, `Esc` Back, `q` List;
  - mentre si scrive un filtro: `Enter` Keep filter, `Esc` Clear filter, `^U` Clear text, `↑ ↓` Scroll.
- **REQ-131** - In ogni modo, tranne mentre si scrive un filtro: `l` apre la vista log, `m` il menu del container, `e` la shell, `q` torna all'elenco.
- **REQ-132** - Nessun pannello selezionato: `↑` o `k` e `↓` o `j` fanno scorrere Env di una riga; `Home` e `End` portano all'inizio e alla fine di Env; `PgUp` e `PgDn` mostrano il container precedente e successivo dell'elenco (fermi al primo e all'ultimo); `←` e `→` tornano all'elenco; `Enter` seleziona il pannello dell'intestazione; `/` o `Ctrl+F` aprono il filtro di Env; `Esc` o `Ctrl+C` tornano all'elenco.
- **REQ-133** - Pannello selezionato: il bordo e il titolo del pannello sono azzurri in grassetto. `↑`/`k`, `↓`/`j`, `←`/`h` e `→` selezionano il pannello più vicino in quella direzione, preferendo quelli allineati; se non ce n'è, la selezione resta. `PgUp` e `PgDn` cambiano container; `Enter` apre la vista di dettaglio del pannello; `Esc` o `Ctrl+C` tolgono la selezione.
- **REQ-134** - Vista di dettaglio: l'intestazione resta in alto. Per CPU, MEM, NET e IO sotto l'intestazione c'è il pannello in grande a tutta larghezza, alto 2/5 dello spazio libero (tra 6 e 18 righe), e sotto un elenco con il titolo `<pannello> details (<numero di righe>)` (pannello: `Container`, `CPU`, `MEM`, `NET`, `IO`). Per l'intestazione c'è solo l'elenco `Container details`. Per Env c'è l'elenco delle variabili su tutto lo spazio, con i valori lunghi che vanno a capo invece di essere tagliati.
- **REQ-135** - L'elenco della vista di dettaglio è diviso in sezioni: il titolo della sezione in giallo grassetto, una riga vuota tra due sezioni, le righe `<nome> = <valore>` come in Env. Le righe con il valore vuoto e le sezioni senza righe non compaiono.
- **REQ-136** - Nella vista di dettaglio: `↑`/`k` e `↓`/`j` scorrono di una riga; `PgUp`, `PgDn` e `Spazio` di una pagina (le righe visibili meno una); `Home` e `End` vanno all'inizio e alla fine; `←` e `→` mostrano il dettaglio del pannello precedente e successivo nell'ordine Container, CPU, MEM, NET, IO, Env (fermi al primo e all'ultimo) e tolgono il filtro; `/` o `Ctrl+F` aprono il filtro; `Esc` o `Ctrl+C` tornano ai pannelli con lo stesso pannello selezionato.
- **REQ-137** - Filtro (di Env o dell'elenco di dettaglio): mentre si scrive il titolo mostra ` (<righe mostrate> of <totale>)` e ` · filter: <testo>█`; sono mostrate le righe il cui `<nome>=<valore>` contiene il testo, senza distinzione tra maiuscole e minuscole, e le sezioni intere il cui titolo lo contiene; senza risultati compare `nothing matches the filter`. L'elenco riparte dall'inizio a ogni modifica.
  - Si scrive qualunque carattere singolo, compresi spazio e `q`, `l`, `m`, `e`; Backspace cancella l'ultimo carattere; `Ctrl+U` cancella il testo; `↑`, `↓`, `PgUp`, `PgDn` fanno scorrere.
  - `Enter` tiene il filtro (il titolo mostra ` · filter: <testo>` senza `█`) e i tasti tornano quelli del modo.
  - `Esc` o `Ctrl+C` tolgono il filtro, sia mentre si scrive sia dopo `Enter`.
- **REQ-138** - Dettaglio `Container`, sezioni e righe in quest'ordine:
  - `Container`: name, id, image, image id, platform, created, hostname (con il dominio, se c'è);
  - `State`: status, started; per un container fermo finished ed exit code; pid on host; `OOM killed` = `yes` se il container è stato ucciso per memoria; error; restart policy (`no` se manca, con ` (max <n> retries)` se c'è un limite); restarts;
  - `Process`: command (eseguibile e argomenti), entrypoint, cmd (solo se diverso da command), working dir, user, stop signal, `tty` = `yes`, `init` = `yes`;
  - `Health`: status, check, interval, timeout, retries, failing streak, last check, last exit code, last output; senza controllo di salute la sola riga `status` = `N/A (no healthcheck)`;
  - `Security`: privileged (`yes`), read-only rootfs (`yes`), cap add, cap drop;
  - `Logging`: driver, path, e le opzioni del driver;
  - `Labels`: le etichette in ordine alfabetico, con i valori segreti oscurati (REQ-193).
  - Date nella forma `2026-11-17 08:49:09` in ora locale; argomenti con spazi o virgolette tra virgolette.
- **REQ-139** - Dettaglio `CPU`: sezione `Usage` con now, host CPUs e le righe dei periodi (REQ-143); sezione `Limits` con CPUs (`no limit`, il numero impostato con `--cpus`, oppure `<quota/periodo con 2 decimali> (quota)`), CPU set, CPU shares, pids limit.
- **REQ-140** - Dettaglio `MEM`: sezione `Usage` con used, limit, used of limit (percentuale con un decimale) e le righe dei periodi; sezione `Limits` con limit (`none` se non c'è), reservation (`none` se non c'è), memory + swap (`unlimited` o il valore), swappiness.
- **REQ-141** - Dettaglio `NET`: sezioni `↓ RX` e `↑ TX` con now, total (dall'avvio) e le righe dei periodi; sezione `Network` con mode; una sezione `Network <nome>` per ogni rete con IP (con `/prefisso`), gateway, MAC, IPv6, IPv6 gateway, aliases, DNS names, oppure la sola riga IP = `the host's`; sezione `Ports` con una riga per porta (`80/tcp` = `published on 0.0.0.0:8080` o `exposed, not published`) oppure ports = `none`; sezione `DNS` con DNS servers ed extra hosts.
- **REQ-142** - Dettaglio `IO`: sezioni `↓ read` e `↑ write` come per NET; poi una sezione per ogni mount, intitolata con il percorso nel container, con source, type (`bind`, oppure `volume <nome>` con ` (<driver>)` se il driver non è `local`) e mode (`read-write` o `read-only`, seguito dalla propagazione se diversa da rw e ro); senza mount la sezione `Mounts` con mounts = `none`.
- **REQ-143** - Righe dei periodi (CPU, MEM, NET, IO): `last minute`, `last 5 minutes`, `last 15 minutes`, ognuna con `avg <media> · low <minimo> · peak <massimo>`. Con meno dati del periodo la riga si chiama `last <durata>` (per esempio `last 42s`, `last 1m30s`) e i periodi più lunghi non compaiono. Senza dati nessuna riga.
- **REQ-144** - Le quantità in byte nella vista singola usano il formato di REQ-33; le velocità aggiungono `/s`.
- **REQ-145** - Cambiando container con `PgUp` o `PgDn` la vista si riapre per il nuovo container senza pannelli selezionati, e il cursore dell'elenco si sposta su di esso.
- **REQ-146** - Con un connettore che non fornisce i dettagli (per esempio `mock`), il dettaglio `Container` mostra la sola sezione `Container` con name, image, state e i campi dell'intestazione.
- **REQ-147** - `Home` e `End` funzionano anche con le sequenze di REQ-45; su Windows la rotella vale come `↑` e `↓` nel modo attuale.
- **REQ-148** - `l` apre la vista log, che chiusa torna all'elenco; `m` apre il menu del container (capitolo 4); `e` apre la shell (capitolo 7).

## 7. Shell nel container

- **REQ-149** - `e` sull'elenco, la voce `[e] exec shell` del menu ed `e` nella vista singola aprono una shell interattiva nel container selezionato: lo schermo del programma viene lasciato alla shell e, quando la shell termina, il programma ridisegna il suo schermo e riapre il menu dello stesso container. Dopo la shell ogni tasto arriva una volta sola (per esempio `Esc` chiude il menu e non anche il programma).
- **REQ-150** - Shell predefinita (configurata come `/bin/sh`, `sh` o vuota): la prima disponibile nel container tra `fish`, `zsh`, `bash` e `sh`, avviata come shell di login (`-l`). Con un'altra shell configurata si esegue `<shell> -l`.
- **REQ-151** - Shell ammesse: `sh`, `bash`, `zsh`, `fish`, `/bin/sh`, `/bin/bash`, `/bin/zsh`, `/bin/fish`, `/usr/bin/sh`, `/usr/bin/bash`, `/usr/bin/zsh`, `/usr/bin/fish`, `/usr/local/bin/bash`, `/usr/local/bin/zsh`, `/usr/local/bin/fish`. Con un'altra shell configurata non si apre nulla, il menu si riapre e, quando si chiude, la riga di stato mostra in rosso `shell not allowed: <shell> (allowed: sh, bash, zsh, fish, or absolute paths under /bin/ /usr/bin/)`.
- **REQ-152** - La shell si sceglie, in ordine di precedenza: opzione `-shell`, variabile `CTOP_SHELL` (da confermare il prefisso), opzione `shell` del file di configurazione, `/bin/sh`.
- **REQ-153** - Su Linux e macOS la shell passa per la stessa connessione al motore usata dal programma: funziona con Docker e con Podman, anche rootless, senza i comandi `docker` o `podman` installati. Il terminale è in modalità grezza, la variabile `TERM` passa alla shell e la dimensione della shell segue i ridimensionamenti del terminale.
- **REQ-154** - Su Windows la shell si apre con `docker exec -it -- <id> <comando>`, o con `podman` se è installato solo Podman; se `DOCKER_HOST` non è impostata, al comando `docker` si passa l'indirizzo del motore usato dal programma. Senza nessuno dei due comandi la riga di stato mostra `cannot open a shell: neither the docker nor the podman command is in PATH; install one of them`.
- **REQ-155** - Errori della shell, mostrati nella riga di stato quando il menu si chiude: se la shell termina entro 1 secondo con codice 127, `<shell> not found in the container (exit code 127)`; con codice 126, `cannot run <shell> in the container (exit code 126)` (`<shell>` è `sh` con la shell predefinita); se il motore rifiuta (per esempio container non in esecuzione), `cannot open a shell: <causa>`. Dopo una sessione di almeno 1 secondo il codice di uscita non è un errore.

Fuori da questa funzione: eseguire un comando qualunque nel container, collegarsi al processo principale (attach).

## 8. Opzioni della riga di comando e file di configurazione

- **REQ-156** - Opzioni: `-a` solo i container in esecuzione; `-f <testo>` filtro iniziale; `-h` aiuto; `-i` colori invertiti (REQ-49); `-r` ordine inverso; `-s <campo>` campo di ordinamento iniziale; `-v` versione; `-connector <nome>` connettore (`docker` predefinito, `podman`, `mock`); `-shell <shell>` shell per il container; `-lang <lingua>` lingua dell'interfaccia (capitolo 11, da confermare il nome). Ogni opzione si scrive con uno o con due trattini (`-connector` e `--connector`). `update` come primo argomento avvia l'aggiornamento (capitolo 9).
- **REQ-157** - `-v` scrive `<comando> version <versione>, build <identificativo della build>` e termina con codice 0 (da confermare: ctop aggiunge in fondo la versione di Go). Gli installatori leggono la versione da questa riga.
- **REQ-158** - `-h` scrive l'aiuto e termina con codice 0: `<comando> - interactive container viewer`, una riga vuota, `usage: <comando> [options]`, `       <comando> update [--check]   update to the latest release (--check: only tell)`, una riga vuota, `options:`, l'elenco delle opzioni con queste descrizioni (`-a` show active containers only, `-connector` container connector to use, con il valore predefinito `docker`, `-f` filter containers, `-h` display this help dialog, `-i` invert default colors, `-lang` interface language (en, it), `-r` reverse container sort order, `-s` select container sort field, `-shell` shell to exec in containers (default: /bin/sh), `-v` output version information and exit) e infine `available connectors: <nomi in ordine alfabetico, separati da ", ">`.
- **REQ-159** - `-s` con un campo che non esiste scrive `invalid sort field: <campo>` e termina con codice 1 prima di aprire l'interfaccia. I campi validi sono quelli di REQ-55.
- **REQ-160** - Un'opzione sconosciuta scrive l'errore e l'aiuto delle opzioni e termina con codice 2 prima di aprire l'interfaccia.
- **REQ-161** - `-a` e `-r` invertono il valore che viene dalla configurazione (`allContainers`, `sortReversed`): con i valori predefiniti `-a` mostra solo i container in esecuzione e `-r` inverte l'ordine (da confermare, vedi domanda D4).
- **REQ-162** - Precedenza dei valori: opzioni della riga di comando, poi variabili d'ambiente (`CTOP_SHELL`), poi file di configurazione, poi valori predefiniti. Fa eccezione la lingua, che ha il suo ordine (REQ-209): opzione, file, `CTOP_LANG`, lingua del sistema.
- **REQ-163** - Percorso del file di configurazione, lo stesso di ctop (da confermare): se nell'ambiente c'è almeno una variabile il cui nome comincia con `XDG`, `$XDG_CONFIG_HOME/ctop/config` oppure, senza `XDG_CONFIG_HOME`, `$HOME/.config/ctop/config`; altrimenti `$HOME/.ctop`. Su Windows vedi domanda D5.
- **REQ-164** - Formato del file, lo stesso di ctop (da confermare): TOML con una tabella `[options]` di testi e una tabella `[toggles]` di valori vero/falso. Un file scritto da ctop 0.8.19 viene letto senza modifiche.
  - `[options]`: `filterStr` (filtro, predefinito vuoto), `sortField` (predefinito `state`), `columns` (colonne visibili in ordine, separate da virgole, predefinito `status,name,id,cpu,mem,net,io,pids,uptime`), `shell` (predefinito `/bin/sh`), `lang` (lingua dell'interfaccia, predefinito vuoto = scelta automatica, REQ-209; da confermare il nome).
  - Un file con la voce `lang` resta leggibile da ctop 0.8.19, che ignora le chiavi che non conosce.
  - `[toggles]`: `sortReversed` (predefinito `false`), `allContainers` (predefinito `true`), `fullRowCursor` (predefinito `true`, REQ-38), `enableHeader` (predefinito `true`, REQ-19).
- **REQ-165** - Il file si legge all'avvio. Se non c'è o non si riesce a leggere, il programma parte con i valori predefiniti senza messaggi a schermo. Le chiavi sconosciute sono ignorate.
- **REQ-166** - Nell'opzione `columns` gli spazi intorno ai nomi si ignorano e le voci vuote si saltano; le colonne elencate sono visibili nell'ordine indicato, le altre nascoste e messe dopo, nel loro ordine. Un nome di colonna sconosciuto non fa terminare il programma (da confermare, vedi domanda D2).
- **REQ-167** - `S` sull'elenco salva la configurazione attuale (filtro, campo e verso di ordinamento, colonne con ordine e visibilità, shell, `allContainers`, `fullRowCursor`, intestazione, lingua come in REQ-221): crea la cartella se manca, sostituisce il file, lo rende leggibile e scrivibile solo dal proprietario, e mostra nella riga di stato `wrote config to <percorso>`.
  - Errore: la riga di stato mostra la causa in rosso, per esempio `$HOME not set` o `failed to create config dir [<cartella>]: <causa>`.

## 9. Aggiornamento e installazione

- **REQ-168** - `<comando> update` cerca l'ultima release su `<repo>` (da confermare) chiedendola all'API di GitHub e, se non risponde (per esempio per il limite di 60 richieste all'ora), leggendo il rinvio di `https://github.com/<repo>/releases/latest`. Ogni richiesta ha un tempo massimo di 60 secondi.
- **REQ-169** - Confronto delle versioni: numeri `x.y.z` confrontati come numeri, ignorando una `v` iniziale e quello che segue `-` o `+`. Una versione che non è un numero (build di sviluppo) è sempre considerata da aggiornare.
- **REQ-170** - Versione già aggiornata: scrive `<comando> <attuale> is up to date (latest release: <ultima>)` e termina con codice 0.
- **REQ-171** - `<comando> update --check` non modifica nulla e termina con codice 0: con una release più nuova scrive `a new version of <comando> is available: <attuale> -> <ultima> (run "<comando> update")`; con una build di sviluppo scrive `this <comando> is a development build (<attuale>); the latest release is <ultima>`.
- **REQ-172** - Ultima release non trovata: scrive sull'errore standard `<comando> update: cannot find the latest release: <causa>` e termina con codice 1.
- **REQ-173** - L'aggiornamento sostituisce l'eseguibile in esecuzione, seguendo i collegamenti simbolici fino al file vero, nella sua cartella.
  - Installato con Homebrew (percorso che contiene `/Cellar/` o `/linuxbrew/`): `<comando> update: this <comando> was installed by Homebrew: update it with "brew upgrade"`, codice 1.
  - Eseguibile con un nome diverso da `<comando>` (o `<comando>.exe`): `<comando> update: the running binary is <percorso>, not <comando>: the installer writes <cartella>/<nome installato>; rename it or install with --dir`, codice 1.
- **REQ-174** - Cartella non scrivibile dall'utente: scrive sull'errore standard `<comando> update: <cartella> is not writable by this user.` e, tranne su Windows, `Run it again with the needed permissions:` e `  sudo <percorso dell'eseguibile> update`; termina con codice 1. Non chiede mai una password.
- **REQ-175** - Altrimenti scrive `updating <comando> <attuale> -> <ultima> in <cartella>`, scarica in una cartella temporanea l'installatore ufficiale (`install.sh`, su Windows `install.ps1`) e lo esegue con il terminale collegato (`--version <ultima> --dir <cartella>`; su Windows `-Version <ultima> -Dir <cartella> -NoPath`), segnalandogli che si tratta di un aggiornamento (variabile `CTOP_UPDATE=1`, da confermare il prefisso) perché salti le note della prima installazione. La cartella temporanea si cancella alla fine.
  - Installatore fallito: `<comando> update: <install.sh o install.ps1> failed: <causa>` e `Releases: https://github.com/<repo>/releases`, codice 1.
- **REQ-176** - `<comando> update` con argomenti in più scrive l'uso e termina con codice 2; con `-h` scrive l'uso e termina con codice 0. Testo dell'uso: `usage: <comando> update [--check]`, una riga vuota, `Updates <comando> to the latest GitHub release of <repo> with the official`, `installer (install.sh, or install.ps1 on Windows), in place of the`, `running binary.`, una riga vuota, `options:` e la descrizione di `--check`: `only tell whether a newer release exists`.
- **REQ-177** - Ogni release pubblica, per la versione X, questi file e il file `sha256sums.txt` con le loro impronte SHA256: `<comando>-X-linux-amd64`, `<comando>-X-linux-arm64`, `<comando>-X-linux-arm` (ARMv6, funziona anche su ARMv7), `<comando>-X-darwin-amd64`, `<comando>-X-darwin-arm64`, `<comando>-X-windows-amd64.exe`.
- **REQ-178** - Un'immagine container del programma è pubblicata per linux/amd64 e linux/arm64 con i tag della versione e `latest`, e funziona montando il socket del motore in `/var/run/docker.sock` (da confermare).
- **REQ-179** - `install.sh` funziona con la shell POSIX `sh` e con `curl` oppure `wget` (senza entrambi: `curl or wget is required`), anche su sistemi minimi senza `awk` (Debian, Ubuntu, Fedora, RHEL, Alpine, Arch, Raspberry Pi OS, macOS). Opzioni: `-v`/`--version X`, `-d`/`--dir DIR`, `-a`/`--arch ARCH` (`amd64`, `arm64` o `arm`), `-r`/`--repo O/N`, `--no-verify`, `--uninstall`, `-h`/`--help`. Un'opzione sconosciuta scrive l'uso e `install.sh: unknown option: <opzione>`. Ogni errore si scrive sull'errore standard con il prefisso `install.sh: ` e termina con codice 1 senza installare nulla.
- **REQ-180** - Cartella di destinazione di `install.sh`: quella indicata con `--dir` (con `~/` espanso), altrimenti quella dove `<comando>` è già nel PATH, altrimenti `/usr/local/bin`.
- **REQ-181** - Piattaforma: sistema `Linux` o `Darwin`, altrimenti `unsupported OS: <sistema> (Windows: use install.ps1 in PowerShell, see the README)`. Architettura da `uname -m`: `x86_64` e `amd64` diventano `amd64`; `aarch64` e `arm64` diventano `arm64`; `armv6*`, `armv7*`, `armv8l`, `armhf` e `arm` diventano `arm`; altrimenti `unsupported architecture: <valore> (override with --arch)`. Un `--arch` non valido dà `unsupported --arch: <valore> (amd64, arm64 or arm)`; macOS con `arm` dà `no darwin/arm build`.
- **REQ-182** - Senza `--version`, `install.sh` scrive `looking up the latest release of <repo>...` e cerca l'ultima release prima dal rinvio di `releases/latest` e poi dall'API; se non la trova: `could not determine the latest release of <repo> (is github.com reachable? or pass --version)`.
- **REQ-183** - Se nella destinazione c'è già la stessa versione, `install.sh` scrive `<comando> X is already installed in <percorso>` e termina con codice 0. Altrimenti scrive `updating <percorso>: <versione attuale o unknown> -> X` oppure `installing <comando> X (<os>/<arch>) into <percorso>`, poi `downloading <indirizzo>`; se lo scaricamento fallisce: `download failed: <indirizzo>`. Le richieste di rete hanno un tempo massimo, così una rete bloccata dà un errore invece di restare ferma.
- **REQ-184** - `install.sh` verifica l'impronta SHA256 con `sha256sums.txt` (righe `<impronta> <file>` o `<impronta> *<file>`), usando `sha256sum` o `shasum`. Si ferma se il file non è elencato (`<file> is not listed in <indirizzo>/sha256sums.txt, so it cannot be verified (--no-verify installs it anyway)`), se manca lo strumento (`sha256sum or shasum is needed to verify the download (--no-verify installs it anyway)`) o se l'impronta è diversa (`checksum mismatch for <file> (expected <attesa>, got <calcolata>)`). `--no-verify` salta la verifica.
- **REQ-185** - `install.sh` installa con permessi 755 copiando il file accanto alla destinazione e poi rinominandolo, così funziona anche con il programma in esecuzione. Usa `sudo` (o `doas`) solo se la cartella non è scrivibile e l'utente non è root; senza nessuno dei due: `<cartella> is not writable and neither sudo nor doas is available (try --dir ~/.local/bin)`. Alla fine scrive l'uscita di `<comando> -v` e, se la cartella non è nel PATH, `note: <cartella> is not in PATH`.
- **REQ-186** - Nota su Podman di `install.sh`, solo su Linux, solo alla prima installazione (non quando l'aggiornamento è segnalato come in REQ-175), solo se `podman` è installato, non c'è `/var/run/docker.sock` e non esiste nessun socket di Podman utilizzabile (`/run/podman/podman.sock`, `$XDG_RUNTIME_DIR/podman/podman.sock`, `/run/user/<uid>/podman/podman.sock` dell'utente, o, per root senza sudo, quello di qualunque utente). Sotto `sudo` l'utente è quello che ha lanciato sudo.
  - Utente normale: `note: Podman found but its API socket /run/user/<uid>/podman/podman.sock is missing; enable it with:` e `  systemctl --user enable --now podman.socket`; sotto sudo la seconda riga aggiunge `   (as <utente>, without sudo)`.
  - Root senza sudo: `note: Podman found but its API socket /run/podman/podman.sock is missing; enable it with:` e `  systemctl enable --now podman.socket   (or, for rootless Podman: systemctl --user enable --now podman.socket)`.
- **REQ-187** - `install.sh --uninstall` rimuove `<comando>` dalla cartella (o da dove si trova) e scrive `removed <percorso>`; se non c'è: `<comando> not found in <cartella>`.
- **REQ-188** - `install.ps1` funziona in Windows PowerShell 5.1 (anche dove TLS 1.2 non è attivo di predefinito) e in PowerShell 7, senza diritti di amministratore, con `irm <indirizzo>/install.ps1 | iex`; un errore non chiude mai la finestra di PowerShell. Opzioni e variabili d'ambiente equivalenti: `-Version X` (`CTOP_VERSION`), `-Dir DIR` (`CTOP_DIR`), `-Repo O/N` (`CTOP_REPO`), `-NoVerify` (`CTOP_NO_VERIFY=1`), `-NoPath` (`CTOP_NO_PATH=1`), `-Uninstall` (`CTOP_UNINSTALL=1`), `-Help` (prefisso da confermare). Gli errori hanno il prefisso `install.ps1: `.
- **REQ-189** - Cartella di destinazione di `install.ps1`: `-Dir`, altrimenti quella dove `<comando>.exe` è già nel PATH, altrimenti `%LOCALAPPDATA%\Programs\<comando>`. Su Windows a 32 bit: `install.ps1: <comando> needs a 64-bit Windows`. Si installa sempre la versione amd64 (Windows su ARM la esegue in emulazione).
- **REQ-190** - `install.ps1` cerca la versione, scarica `<comando>-X-windows-amd64.exe`, verifica l'impronta e scrive i messaggi come `install.sh` (REQ-182, REQ-183, REQ-184, con `-NoVerify` al posto di `--no-verify`). Un `<comando>.exe` in esecuzione viene sostituito: il vecchio si rinomina `<comando>.exe.old`, il nuovo prende il suo posto e il vecchio si cancella se possibile. Alla fine scrive l'uscita di `<comando>.exe -v`.
- **REQ-191** - `install.ps1` aggiunge la cartella al PATH dell'utente se non è già nel PATH dell'utente o del sistema, scrivendo `added <cartella> to the user's PATH (open a new terminal to use it everywhere)`; con `-NoPath`, se la cartella non è nel PATH, scrive `note: <cartella> is not in PATH`.
- **REQ-192** - `install.ps1 -Uninstall` rimuove `<comando>.exe` e `<comando>.exe.old`, scrive `removed <percorso>`, toglie la cartella dal PATH dell'utente (`removed <cartella> from the user's PATH`) e cancella la cartella se è rimasta vuota; se l'eseguibile non c'è: `install.ps1: <comando>.exe not found in <cartella>`.

Fuori da questa funzione: Homebrew (ctop non ha un tap proprio), pacchetti apt/rpm/snap.

## 10. Segreti oscurati e log di debug

- **REQ-193** - Un valore viene sostituito da `[REDACTED]` quando il nome contiene, senza distinzione tra maiuscole e minuscole, `secret`, `passwd`, `password`, `token`, `api_key` o `apikey`, `access_key` o `accesskey`, `private_key` o `privatekey`, `credential`, `auth`, `dsn`, `cert`, `cookie` o `jwt`, oppure quando il valore contiene credenziali in un indirizzo (`://<utente>:<password>@`), qualunque sia il nome. Un valore vuoto resta vuoto.
- **REQ-194** - L'oscuramento vale per il pannello Env e il suo dettaglio, per le etichette nel dettaglio `Container` e per il registro di debug (REQ-198). Il filtro di Env e dei dettagli cerca nel testo oscurato: un segreto non si trova cercandolo.
- **REQ-195** - Con `CTOP_DEBUG=1` (prefisso da confermare) il programma scrive un registro dettagliato e lo rende leggibile da un socket locale: `$XDG_RUNTIME_DIR/<comando>.sock` oppure, senza quella variabile, `$TMPDIR/<comando>-<uid>/<comando>.sock`, in una cartella accessibile solo all'utente (permessi 0700) e con il socket 0600; un socket rimasto da un'esecuzione precedente viene rimosso. Chi si collega riceve gli ultimi 1024 messaggi e poi quelli nuovi; alla chiusura del programma riceve `bye`.
- **REQ-196** - Con `CTOP_DEBUG=1` e `CTOP_DEBUG_TCP=1` il registro si legge da `127.0.0.1:9000` invece che dal socket, senza autenticazione.
- **REQ-197** - Con `CTOP_DEBUG_FILE=<percorso>` il registro si aggiunge anche a quel file, leggibile e scrivibile solo dal proprietario; se il file non si può aprire il programma scrive `unable to create log file: <causa>` sull'errore standard e continua. Senza `CTOP_DEBUG=1` il file riceve i messaggi informativi, non quelli di debug.
- **REQ-198** - Ogni messaggio del registro è `HH:MM:SS.mmm ▶ <livello> <messaggio>` con il livello di 4 lettere (`DEBU`, `INFO`, `WARN`, `ERRO`). `D` sull'elenco scrive nel registro lo stato del container selezionato (metadati e metriche, con le variabili d'ambiente oscurate) e non mostra nulla a schermo.
- **REQ-199** - Il registro di debug non compare mai sullo schermo del programma. Senza `CTOP_DEBUG=1` non si apre nessun socket e nessuna porta.

## 11. Lingue dell'interfaccia

- **REQ-208** - L'interfaccia è disponibile in inglese, la lingua di base, e in italiano (da confermare). Ogni testo che il programma mostra esiste in ogni lingua supportata.
- **REQ-209** - La lingua si sceglie una volta all'avvio, dalla prima di queste fonti che ha un valore: l'opzione `-lang <lingua>` (da confermare il nome); la voce `lang` del file di configurazione; la variabile d'ambiente `CTOP_LANG`; la lingua del sistema, cioè su Linux e macOS la prima non vuota tra `LC_ALL`, `LC_MESSAGES` e `LANG`, su Windows la lingua dell'interfaccia dell'utente. Senza nessun valore la lingua è l'inglese.
- **REQ-210** - Un valore di lingua si riconosce senza distinzione tra maiuscole e minuscole dalla parte prima di `_`, `-`, `.` o `@`: `it`, `IT`, `it_IT`, `it-IT`, `it_IT.UTF-8` e `it_IT@euro` indicano l'italiano, `en`, `en_US.UTF-8` l'inglese; `C` e `POSIX` indicano l'inglese.
- **REQ-211** - Una lingua non disponibile o non riconosciuta che viene dal file di configurazione, da `CTOP_LANG` o dal sistema (per esempio `fr_FR.UTF-8`, `xx`) fa usare l'inglese: il programma parte normalmente, senza messaggi a schermo e senza passare alla fonte successiva (da confermare, vedi domanda D16).
- **REQ-212** - Una lingua non disponibile o non riconosciuta passata con `-lang` fa scrivere `invalid language: <valore> (available: en, it)` e terminare il programma con codice 1 prima di aprire l'interfaccia, come `-s` con un campo non valido (da confermare, vedi domanda D15).
- **REQ-213** - Si traducono tutti i testi che il programma disegna: intestazione, titoli delle colonne, barre dei tasti e aiuto completo, pannelli `Sort Field` e `Columns` con le voci delle colonne, casella del filtro, menu del container, conferme, casella del commit, messaggi della riga di stato (escluso quello che viene dal motore, REQ-214), schermata di connessione, vista log (titolo, campo e stato della ricerca, nomi dei modi di ricerca, modo selezione, messaggi), vista singola (titoli dei pannelli, nomi dei campi, nomi delle sezioni e delle righe dei dettagli, messaggi come `screen too small!` e `no environment variables`), messaggi della shell.
- **REQ-214** - Non si traducono e restano uguali in tutte le lingue:
  - i dati dei container: nomi, immagini, ID, porte, indirizzi, variabili d'ambiente, etichette, comandi, percorsi dei mount;
  - il contenuto dei log;
  - le cause degli errori restituite dal motore: in `cannot stop container: <causa>` si traduce la parte prima dei due punti, non la causa;
  - i valori di stato e di salute che vengono dal motore (`running`, `exited`, `paused`, `created`, `healthy`, `unhealthy`, `starting`) e i nomi dei campi di ordinamento nel pannello `Sort Field` (`cpu`, `mem %`, `state`...), che sono anche i valori di `-s` e del file (da confermare, vedi domanda D20);
  - percorsi, nomi delle opzioni della riga di comando, nomi delle colonne e delle voci nel file di configurazione, nomi delle variabili d'ambiente;
  - il registro di debug (capitolo 10).
- **REQ-215** - I tasti sono gli stessi in tutte le lingue: nelle barre dei tasti la parte del tasto (`Enter`, `Esc`, `PgUp`, `^F`, `Click`, `q`...) resta uguale e si traduce solo l'etichetta. Nelle voci dei menu la lettera tra parentesi resta quella inglese e si traduce il resto (`[s] stop` diventa per esempio `[s] ferma`); dove l'inglese mette la lettera dentro la parola (`[c]ancel`, `[y]es`) la traduzione la mette tra parentesi prima della parola: `[c] annulla`, `[y] sì` (da confermare, vedi domanda D22).
- **REQ-216** - Le durate e i plurali sono nella lingua scelta, con singolare e plurale corretti: uptime nell'elenco e nella vista singola (`1 day` / `1 giorno`, `3 weeks` / `3 settimane`, `2 hours` / `2 ore`, `45 seconds` / `45 secondi`), periodi dei dettagli (`last minute` / `ultimo minuto`, `last 5 minutes` / `ultimi 5 minuti`), numero di container nell'intestazione (in italiano `1 container`, `3 container`; l'inglese resta `<n> containers` come in REQ-18).
- **REQ-217** - Formati uguali in tutte le lingue (da confermare, vedi domanda D18): ora `HH:MM:SS`, date `2026-11-17 08:49:09`, orari dei log con `t`, unità dei byte (`B`, `K`, `M`, `G`, `T`, `P` e `/s`), segno di percentuale, punto come separatore decimale (`12.5%`). La colonna CREATED tiene la forma `Thu Nov 26 07:44:03` e la larghezza di 19 caratteri, con le abbreviazioni di giorno e mese nella lingua scelta (`gio 26 nov 07:44:03`) (da confermare, vedi domanda D19).
- **REQ-218** - I messaggi che contengono dati (`<nome> has no published TCP port to open`, `committed <nome> as <immagine>:<tag>`, `wrote config to <percorso>`...) si traducono come frase intera: ogni lingua mette i dati nella posizione giusta per la sua grammatica, e ogni traduzione contiene gli stessi dati dell'inglese.
- **REQ-219** - Un testo tradotto più lungo dell'inglese segue le stesse regole di taglio dei testi inglesi (REQ-23, REQ-122, REQ-129) e non si sovrappone mai ad altri testi né ai bordi. Nelle barre dei tasti nessun tasto sparisce: se un'etichetta non entra viene tagliata con `…`, il tasto resta intero. Le colonne a larghezza fissa (REQ-22) non cambiano larghezza con la lingua.
- **REQ-220** - Fuori dall'interfaccia si traducono l'output di `-h`, i messaggi di errore delle opzioni (`invalid sort field: <campo>`, `invalid language: <valore> ...`, `error: invalid connector type ...`) e i messaggi di `<comando> update`; non si traducono l'output di `-v`, che gli installatori leggono, e i messaggi di `install.sh` e `install.ps1`, che girano prima che il programma sia installato (da confermare, vedi domanda D17).
- **REQ-221** - `S` (salva la configurazione) scrive nella voce `lang` la lingua passata con `-lang`; se non c'è l'opzione, il valore che `lang` aveva nel file (anche vuoto). Una lingua che viene da `CTOP_LANG` o dal sistema non viene scritta nel file (da confermare, vedi domanda D21).
- **REQ-222** - Glossario dei termini ricorrenti, proposta italiana (da confermare, vedi domanda D23): il catalogo dei testi usa questi termini in modo uniforme.

| Inglese | Italiano |
|---|---|
| Menu | Menu |
| Filter | Filtro |
| Sort | Ordina |
| Columns | Colonne |
| Logs | Log |
| Details | Dettagli |
| Shell | Shell |
| Quit | Esci |
| start | avvia |
| stop | ferma |
| restart | riavvia |
| pause | metti in pausa |
| unpause | riprendi |
| remove | rimuovi |
| container | container (maschile, invariato al plurale: il container, i container) |

Fuori da questa funzione: cambiare lingua mentre il programma è aperto (serve riavviarlo), le lingue scritte da destra a sinistra, la traduzione della documentazione e del README.

## 12. Vincoli del progetto

- **REQ-200** - Il programma è scritto in Rust.
- **REQ-201** - Il programma funziona su Linux amd64, Linux arm64, Linux ARMv6 e ARMv7 (un unico eseguibile `linux-arm` che parte sia su Raspberry Pi Zero e 1 sia su ARMv7), macOS Intel, macOS Apple Silicon e Windows amd64.
- **REQ-202** - Per ogni piattaforma il programma è un solo eseguibile che si avvia su un'installazione pulita del sistema senza installare altro; su Linux e macOS non servono i comandi `docker` o `podman`.
- **REQ-203** - Ogni requisito di questo documento ha almeno un test automatico che porta il suo numero (`REQ-n`) nel nome o nella descrizione, oppure compare in un elenco "verificabile solo a mano" tenuto nel repository, con il motivo per cui non si può automatizzare.
- **REQ-204** - Sono verificabili solo a mano, con il motivo scritto nell'elenco di REQ-203, i comportamenti che dipendono da un terminale reale: PuTTY, MobaXterm, tmux, xterm e simili, Terminale di macOS, console di Windows (sequenze di Home e Fine, mouse, selezione del testo, caratteri larghi nei font).
- **REQ-205** - Il programma si può avviare e provare senza un motore di container, con il connettore `mock` (REQ-16).
- **REQ-206** - I comportamenti verso Docker e verso Podman (rootless e rootful) sono verificati su risposte registrate dei due motori: ricerca del socket, ping, elenco, dettagli, eventi (compresi i nomi diversi di Podman), statistiche (compreso il ritmo di 5 secondi di Podman), log con e senza TTY, azioni, shell.
- **REQ-207** - Le schermate si verificano automaticamente su un terminale simulato di dimensione data (almeno 0x0, 20x5, 40x16, 80x24, 109 e 110 colonne, 135 colonne) confrontando il contenuto e i colori delle celle con quanto descritto nei requisiti.
- **REQ-223** - Un test automatico fallisce se un testo dell'interfaccia non ha la traduzione in ogni lingua supportata, o se una traduzione non contiene gli stessi dati (REQ-218) del testo inglese.
- **REQ-224** - Le verifiche delle schermate di REQ-207 si ripetono in ogni lingua supportata, e a 80x24 e 40x16 controllano che nessun testo si sovrapponga e che tutti i tasti delle barre siano visibili (REQ-219).

## Domande aperte

Comportamenti di ctop 0.8.19 che sembrano difetti: non sono descritti come requisiti finché non c'è una risposta.

- **D1** - Nome del progetto, dell'eseguibile e del repository delle release (`<comando>`, `<repo>`).
- **D2** - Colonne: in ctop il programma termina con un errore se restano visibili meno di 2 colonne, se sono visibili solo colonne a larghezza fissa (per esempio stato, NAME e CID) o se il file di configurazione nomina una colonna sconosciuta. Che cosa deve succedere? (REQ-62, REQ-166)
- **D3** - Filtro: cerca solo nel nome, distingue maiuscole e minuscole ed è un'espressione regolare, mentre l'etichetta interna dice "Container Name or ID Filter". Un filtro non valido passato con `-f` o dal file (per esempio `-f "["`) fa terminare ctop con un errore. (REQ-53)
- **D4** - `-a` e `-r` invertono il valore del file invece di impostarlo: con `allContainers = false` nel file, `-a` mostra tutti i container. (REQ-161)
- **D5** - Windows: ctop cerca il file di configurazione in `$HOME`, di solito non impostata su Windows, quindi `S` dà `$HOME not set` e il file non si legge mai. (REQ-163)
- **D6** - Podman: le velocità (NET, IO) e i periodi dei dettagli contano un campione al secondo, ma Podman ne manda uno ogni 5 secondi: le velocità risultano 5 volte più alte e `last minute` copre 5 minuti. (REQ-126, REQ-143)
- **D7** - CPU: nell'elenco la colonna CPU è in percentuale di un processore (250%), nella vista singola in percentuale del totale dell'host (31% su 8 processori) per lo stesso container. (REQ-28, REQ-124)
- **D8** - PORTS e IPs nell'elenco mostrano solo la prima voce e, per PORTS, l'ordine delle voci cambia a caso tra un aggiornamento e l'altro. (REQ-26)
- **D9** - Scorciatoie del menu attive anche quando la voce non è mostrata: `R` e `X` in ogni stato, `s` (start) e `p` (pause) per container in stati come restarting. (REQ-66)
- **D10** - Variabili d'ambiente: un valore che contiene `;` viene spezzato e la parte dopo il `;` si perde o diventa una variabile falsa. (REQ-129)
- **D11** - Le righe vuote del log non occupano righe nella vista log.
- **D12** - Debug: se la porta 9000 è occupata o il socket non si può creare, ctop termina con un errore invece di partire senza registro. (REQ-195, REQ-196)

Lingue dell'interfaccia (la risposta indicata con "nell'SRS" è quella scritta come `(da confermare)`):

- **D13** - Lingue della prima versione: inglese e italiano (nell'SRS), oppure anche altre (quali). (REQ-208)
- **D14** - Nome dell'opzione e della voce: `-lang` e `lang` (nell'SRS), oppure `-language` e `language`; variabile `CTOP_LANG` o con il prefisso del nome nuovo. (REQ-156, REQ-164, REQ-209)
- **D15** - Lingua non valida con `-lang`: errore e uscita con codice 1 (nell'SRS); oppure inglese con un avviso sull'errore standard; oppure inglese senza avviso. (REQ-212)
- **D16** - Lingua non disponibile dal file, da `CTOP_LANG` o dal sistema: inglese (nell'SRS); oppure si passa alla fonte successiva (per esempio `lang = fr` nel file e sistema in italiano: italiano). (REQ-211)
- **D17** - Testi fuori dall'interfaccia: tradotti `-h`, errori delle opzioni e `update`, non tradotti `-v` e installatori (nell'SRS); oppure solo l'interfaccia; oppure anche gli installatori. (REQ-220)
- **D18** - Formati: ora, date, unità e punto decimale uguali in tutte le lingue (nell'SRS); oppure in italiano la virgola decimale (`12,5%`). (REQ-217)
- **D19** - Colonna CREATED: abbreviazioni di giorno e mese nella lingua scelta (nell'SRS); oppure sempre inglesi; oppure un formato numerico uguale per tutti (`2026-11-26 07:44`). (REQ-217)
- **D20** - Stati e salute del motore (`running`, `healthy`...) e nomi dei campi di ordinamento: non tradotti (nell'SRS); oppure tradotti a schermo (`in esecuzione`, `sano`), restando inglesi in `-s` e nel file. (REQ-214)
- **D21** - `S` e la lingua: scrive la lingua di `-lang` o quella già nel file (nell'SRS); oppure scrive sempre la lingua in uso; oppure non la scrive mai. (REQ-221)
- **D22** - Conferme: `[c] annulla` e `[y] sì` con le lettere inglesi (nell'SRS); oppure lettere italiane (`[a]nnulla`, `[s]ì`), che però cambiano i tasti in base alla lingua. (REQ-215)
- **D23** - Glossario italiano di REQ-222: da approvare termine per termine (in particolare Logs → Log, Quit → Esci, pause → metti in pausa, unpause → riprendi).

## Registro delle modifiche

| Data | Requisiti | Cosa cambia | Perché |
|---|---|---|---|
| 2026-12-12 | REQ-1 - REQ-207 | Prima stesura: funzionalità di ctop 0.8.19 per Docker e Podman, viste da chi lo usa. | Riscrittura in Rust di ctop (progetto nuovo, non fork), con parità di funzionalità e requisiti verificabili. |
| 2026-12-12 | REQ-208 - REQ-224 nuovi; REQ-156, REQ-158, REQ-162, REQ-164, REQ-167 e introduzione cambiati | Aggiunto il capitolo 11 «Lingue dell'interfaccia» (inglese di base e italiano, scelta della lingua, testi tradotti e non, formati, disposizione, glossario), l'opzione `-lang`, la voce `lang`, i test sulle traduzioni; «Vincoli del progetto» diventa il capitolo 12. Domande D13-D23. | Richiesta: «Aggiungi anche il supporto per le lingue». |
