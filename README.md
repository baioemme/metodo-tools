# metodo-tools

Controlli del metodo di lavoro, comuni a più progetti.
Tre programmi (`tasks`, `archcheck`, `tidy`), in sola lettura tranne `tasks done`: si lanciano da qualsiasi cartella di
un repository git e leggono `metodo.toml` nella sua radice.

## Installazione

A versione fissata, con il tag:

```
cargo install --locked --git https://github.com/baioemme/metodo-tools --tag v0.3.0
```

## Comandi

| Comando | Cosa fa |
|---|---|
| `tasks next` | Aggiorna i rami remoti (`git fetch`), poi mostra attività in corso, pronte e avviabili insieme |
| `tasks show T-012` | Attività, stato, dipendenze dirette e ADR collegati |
| `tasks check` | Intestazioni, sezioni, ADR, `touches`, cicli e stati incoerenti |
| `tasks scope [T-012] [--base RIF]` | File cambiati dal ramo rispetto a `touches`. Senza id lo ricava dal ramo `t/T-012-…` |
| `tasks done T-012` | Scrive `status = "done"` nell'intestazione dell'attività, solo se le dipendenze sono completate. Unico comando che modifica un file |
| `tasks render` | Diagramma Mermaid delle attività |
| `archcheck` | Dipendenze interne del workspace Cargo (`cargo metadata`) rispetto a quelle consentite |
| `tidy` | File fuori posto o troppo grandi, possibili segreti e percorsi personali, link rotti, README mancanti |

Esito 0 se tutto è in ordine; altrimenti l'elenco dei problemi su stderr ed esito 1.

`archcheck` non si chiama `arch` perché su Linux e in Git Bash `arch` è un comando di sistema
(stampa l'architettura della CPU ed esce con successo): un controllo che passerebbe sempre.

## Attività

File `T-NNN.md` con intestazione TOML tra `+++` e le sezioni `## Obiettivo` e `## Criteri di accettazione`.

| Campo | Valori |
|---|---|
| `id`, `title`, `phase` | Identità e fase |
| `status` | `todo`, `blocked`, `done` |
| `depends_on`, `adr` | Id di attività, numeri di ADR |
| `touches` | Moduli di `[modules]` oppure percorsi e glob |
| `level` | `critico`, `standard`, `meccanico` |
| `review` | `coordinatore`, `revisore`, `sicurezza` |

Stati ricavati da git: `doing` se esiste un ramo `t/T-NNN-…` (locale o remoto), `review` se quel
ramo ha una PR aperta (serve `gh` autenticato; senza, resta `doing`).

`tasks scope` ammette sempre il file dell'attività e i file di `tasks.common`.
Nei glob `*` resta nella cartella, `**` attraversa le sottocartelle.

## metodo.toml

```toml
[tasks]                 # tutti facoltativi; questi sono i valori predefiniti
dir = "project/tasks"
adr_dir = "docs/adr"
base = "origin/main"
common = []             # file comuni indivisibili
max_lines = 60
max_parallel = 3

[modules]               # nome usabile in touches -> glob
core = ["crates/core/**"]
root = ["*"]

[arch]                  # pacchetto -> pacchetti interni da cui può dipendere
x-core = []
x-engine = ["x-core"]

[tidy]
root_files = ["README.md", "Cargo.toml"]
root_dirs = ["crates", "docs"]
third_party = []        # prefissi esclusi dal controllo di segreti e link
max_bytes = 1000000
readme_dirs = ["crates/*"]
```

## Perché `archcheck` non usa Graphify

Graphify 0.9.127 non coglie tutti gli import Rust: in un workspace di prova mancavano 4 dipendenze
interne su 9, tra cui alcuni `use crate_x::{…}`. `cargo metadata` invece è completo.

## Sviluppo

```
cargo fmt --check
cargo clippy --all-targets -q -- -D warnings
cargo test -q
```

Una nuova versione: aggiornare `version` in `Cargo.toml`, poi tag `vX.Y.Z`.
