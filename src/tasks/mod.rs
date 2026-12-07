//! Grafo delle attività: file `T-NNN.md` con intestazione TOML tra `+++`.

mod done;
mod report;
mod scope;
mod state;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use serde::Deserialize;

use crate::{Config, Outcome};

pub use done::done;
pub use report::{next, render, show};
pub use scope::scope;

const USAGE: &str = "Uso: tasks next | show T-012 | check | scope [T-012] [--base RIF] | done T-012 | render | --version";

/// Stato scritto nel file. `doing` e `review` si ricavano da git.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileStatus {
    Todo,
    Blocked,
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Todo,
    Blocked,
    Doing,
    Review,
    Done,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Self::Todo => "todo",
            Self::Blocked => "blocked",
            Self::Doing => "doing",
            Self::Review => "review",
            Self::Done => "done",
        }
    }

    /// Lavoro iniziato: richiede che le dipendenze siano concluse.
    fn started(self) -> bool {
        matches!(self, Self::Doing | Self::Review | Self::Done)
    }

    fn active(self) -> bool {
        matches!(self, Self::Doing | Self::Review)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Critico,
    Standard,
    Meccanico,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Review {
    Coordinatore,
    Revisore,
    Sicurezza,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Header {
    pub id: String,
    pub title: String,
    pub phase: u8,
    pub status: FileStatus,
    pub depends_on: Vec<String>,
    pub touches: BTreeSet<String>,
    pub adr: Vec<String>,
    pub level: Level,
    pub review: Review,
}

#[derive(Debug, Clone)]
pub struct Task {
    pub header: Header,
    /// Stato effettivo: quello del file, corretto con rami e PR.
    pub status: Status,
}

pub type Tasks = BTreeMap<String, Task>;

/// Sezioni obbligatorie del corpo.
const SECTIONS: &[&str] = &["## Obiettivo", "## Criteri di accettazione"];

fn parse(text: &str) -> Result<Header, String> {
    let rest = text
        .strip_prefix("+++")
        .ok_or("manca l'intestazione tra +++")?;
    let (header, body) = rest
        .split_once("\n+++")
        .ok_or("l'intestazione non è chiusa da +++")?;
    let header: Header = toml::from_str(header).map_err(|e| e.message().trim().to_owned())?;
    for section in SECTIONS {
        if !body.lines().any(|l| l.trim_end() == *section) {
            return Err(format!("manca la sezione «{section}»"));
        }
    }
    Ok(header)
}

pub fn adr_path(root: &Path, config: &Config, number: &str) -> Option<String> {
    let prefix = format!("{number}-");
    fs::read_dir(root.join(&config.tasks.adr_dir))
        .ok()?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .find(|name| name.starts_with(&prefix))
        .map(|name| format!("{}/{name}", config.tasks.adr_dir))
}

/// Una voce di `touches` è un modulo di `metodo.toml` oppure un percorso.
fn valid_part(config: &Config, part: &str) -> bool {
    config.modules.contains_key(part) || part.contains(['/', '.', '*'])
}

/// Legge le attività senza lo stato da git.
fn read_all(root: &Path, config: &Config) -> Result<Vec<Header>, Vec<String>> {
    let dir = root.join(&config.tasks.dir);
    let entries = fs::read_dir(&dir).map_err(|e| vec![format!("{}: {e}", dir.display())])?;
    let mut headers = Vec::new();
    let mut problems = Vec::new();
    for path in entries.flatten().map(|e| e.path()) {
        if path.extension().is_none_or(|e| e != "md") {
            continue;
        }
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        let text = match fs::read_to_string(&path) {
            Ok(text) => text.replace("\r\n", "\n"),
            Err(e) => {
                problems.push(format!("{name}: {e}"));
                continue;
            }
        };
        let max = config.tasks.max_lines;
        if text.lines().count() > max {
            problems.push(format!("{name}: supera {max} righe"));
        }
        match parse(&text) {
            Ok(h) if h.id != name => {
                problems.push(format!("{name}: il file contiene l'id {}", h.id))
            }
            Ok(h) => {
                for number in h.adr.iter().filter(|n| adr_path(root, config, n).is_none()) {
                    problems.push(format!("{name}: ADR {number} inesistente"));
                }
                for part in h.touches.iter().filter(|p| !valid_part(config, p)) {
                    problems.push(format!("{name}: «{part}» non è un modulo né un percorso"));
                }
                headers.push(h);
            }
            Err(e) => problems.push(format!("{name}: {e}")),
        }
    }
    if problems.is_empty() {
        Ok(headers)
    } else {
        Err(problems)
    }
}

/// Carica le attività, ricava gli stati da git e ne verifica la coerenza.
pub fn load_valid(root: &Path, config: &Config) -> Result<Tasks, Vec<String>> {
    let headers = read_all(root, config)?;
    let derived = state::Derived::read(root);
    let tasks: Tasks = headers
        .into_iter()
        .map(|h| {
            let status = derived.status(&h);
            (h.id.clone(), Task { header: h, status })
        })
        .collect();
    let problems = validate(&tasks);
    if problems.is_empty() {
        Ok(tasks)
    } else {
        Err(problems)
    }
}

fn validate(tasks: &Tasks) -> Vec<String> {
    let mut problems = Vec::new();
    for task in tasks.values() {
        let id = &task.header.id;
        for dep in &task.header.depends_on {
            let Some(other) = tasks.get(dep) else {
                problems.push(format!("{id}: dipendenza {dep} inesistente"));
                continue;
            };
            if other.header.phase > task.header.phase {
                problems.push(format!("{id}: dipende da {dep}, di una fase successiva"));
            }
            if task.status.started() && other.status != Status::Done {
                let label = task.status.label();
                problems.push(format!("{id}: è {label} ma {dep} non è concluso"));
            }
        }
    }
    let cyclic = in_cycles(tasks);
    if !cyclic.is_empty() {
        let list = cyclic.join(", ");
        problems.push(format!("ciclo o attività bloccate da un ciclo: {list}"));
    }
    problems
}

/// Toglie via via le attività senza dipendenze aperte: ciò che resta è in un ciclo o ne dipende.
fn in_cycles(tasks: &Tasks) -> Vec<String> {
    let mut left: BTreeSet<&str> = tasks.keys().map(String::as_str).collect();
    loop {
        let free: Vec<&str> = left
            .iter()
            .copied()
            .filter(|id| {
                let deps = &tasks[*id].header.depends_on;
                deps.iter().all(|d| !left.contains(d.as_str()))
            })
            .collect();
        if free.is_empty() {
            return left.into_iter().map(str::to_owned).collect();
        }
        for id in free {
            left.remove(id);
        }
    }
}

/// Comando `tasks`.
pub fn command(root: &Path, config: &Config, args: &[String]) -> Outcome {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["next"] => {
            let fetched = crate::git::run(root, &["fetch", "--prune", "--quiet"]);
            let tasks = load_valid(root, config)?;
            let mut out = next(&tasks, config);
            if let Err(e) = fetched {
                out = format!("Attenzione: git fetch non riuscito ({e})\n{out}");
            }
            Ok(out)
        }
        ["show", id] => show(&load_valid(root, config)?, id, root, config),
        ["check"] => {
            let tasks = load_valid(root, config)?;
            Ok(format!("Grafo corretto: {} attività.", tasks.len()))
        }
        ["render"] => Ok(render(&load_valid(root, config)?)),
        ["scope", rest @ ..] => scope(root, config, rest),
        ["done", id] => done(root, config, id),
        _ => Err(vec![USAGE.to_owned()]),
    }
}

#[cfg(test)]
mod tests;
