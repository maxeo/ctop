# ctop in Rust (beta)

Questo branch contiene **ctop riscritto da zero in Rust**. Ha le stesse funzioni di ctop 0.8.x in Go: elenco dei container con CPU, memoria, rete e disco, filtro, ordinamento e colonne, menu del container (avvio, stop, riavvio, pausa, rimozione), log con ricerca, vista singola, shell nel container. Funziona con Docker e con Podman, rootless e rootful.

È una **beta**: esce come pre-release di [maxeo/ctop](https://github.com/maxeo/ctop/releases), con tag `v0.9.0-beta<n>`. La versione stabile resta quella in Go, e `ctop update` senza opzioni non installa mai una beta.

## Installare la beta

Da un ctop già installato (Go 0.8.22 o successivo):

```bash
ctop update --beta
```

Senza ctop, su Linux e macOS:

```bash
curl -fsSL https://raw.githubusercontent.com/maxeo/ctop/master/install.sh | sh -s -- --version 0.9.0-beta3
```

Su Windows, in PowerShell:

```powershell
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/maxeo/ctop/master/install.ps1))) -Version 0.9.0-beta3
```

Gli script controllano il file con `sha256sums.txt` e sostituiscono il `ctop` già installato.

## Tornare alla versione in Go

In ogni momento, con la versione stabile che preferisci:

```bash
ctop update --install 0.8.22
```

`--install` installa proprio quella release, anche più vecchia di quella in uso.

## Aggiornamenti

| Comando | Cosa fa |
|---|---|
| `ctop update` | aggiorna all'ultima release stabile, se è più nuova |
| `ctop update --beta` | aggiorna all'ultima release, beta comprese |
| `ctop update --check` | dice solo se c'è una release più nuova (anche con `--beta`) |
| `ctop update --install <versione>` | installa quella release, anche più vecchia |

Una beta viene prima della sua versione stabile (`0.9.0-beta3` < `0.9.0`) e i numeri delle beta si confrontano come numeri (`beta2` < `beta10`).

## Cosa cambia rispetto alla versione in Go

- **Più leggero**: in una prova con 20 container accesi, circa 4 MB di memoria invece di 21 MB e circa l'1% di CPU invece dell'1,5-2%. L'eseguibile per Linux pesa 5,4 MB invece di 15,4 MB, quello per Windows 5,7 MB invece di 9,5 MB.
- **Avvio più rapido**: `ctop -v` risponde in circa 16 ms su Windows invece di 79 ms.
- **Interfaccia in inglese e in italiano**: `-lang en` o `-lang it`, la voce `lang` del file di configurazione, oppure la lingua del sistema.
- **Suggerimenti per le parole scritte male**, come in git: `ctop update --instll` risponde `forse intendevi --install?`. Il programma suggerisce soltanto, non esegue mai la parola suggerita.

Il file di configurazione è lo stesso della versione in Go e si legge senza modifiche.

## Piattaforme

Linux amd64, arm64 e arm (Raspberry Pi, anche Zero e 1), macOS Intel e Apple Silicon, Windows amd64. Gli eseguibili non hanno bisogno di installare altro.

## Per chi sviluppa

```bash
cargo build
cargo test
```

Il workspace ha tre crate: `ctop-core` (logica e schermate, provabili senza terminale e senza motore), `ctop-engine` (Docker e Podman) e `ctop-rs` (l'eseguibile `ctop`). I requisiti sono in [`docs/spec/srs.md`](docs/spec/srs.md), il mockup delle schermate in [`docs/spec/mockup/ctop-rs.html`](docs/spec/mockup/ctop-rs.html) e lo stato del lavoro in [`docs/spec/avanzamento-codice.md`](docs/spec/avanzamento-codice.md).
