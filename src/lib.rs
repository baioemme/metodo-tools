//! Controlli del metodo di lavoro, condivisi tra i progetti.
//!
//! Tre programmi: `tasks` (grafo delle attività), `arch` (dipendenze tra moduli),
//! `tidy` (ordine della cartella, segreti, link). Leggono `metodo.toml` nella radice
//! del repository git in cui si lanciano e non modificano nulla.

pub mod arch;
pub mod config;
pub mod git;
pub mod tasks;
pub mod tidy;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub use config::Config;

/// Esito di un comando: testo da stampare oppure elenco di problemi.
pub type Outcome = Result<String, Vec<String>>;

/// Radice del repository git che contiene la cartella corrente.
pub fn repo_root() -> Result<PathBuf, Vec<String>> {
    let here = std::env::current_dir().map_err(|e| vec![format!("cartella corrente: {e}")])?;
    let top = git::run(&here, &["rev-parse", "--show-toplevel"]).map_err(|e| vec![e])?;
    Ok(PathBuf::from(top.trim()))
}

/// Punto d'ingresso comune: trova la radice, legge la configurazione, stampa l'esito.
pub fn main_with(command: fn(&Path, &Config, &[String]) -> Outcome) -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("{}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    let outcome = repo_root().and_then(|root| {
        let config = Config::load(&root)?;
        command(&root, &config, &args)
    });
    match outcome {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(problems) => {
            for problem in &problems {
                eprintln!("- {problem}");
            }
            ExitCode::FAILURE
        }
    }
}
