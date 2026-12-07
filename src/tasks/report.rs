//! Viste del grafo: attività pronte, dettaglio, diagramma Mermaid.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use super::{Status, Task, Tasks, adr_path};
use crate::config::overlaps;
use crate::{Config, Outcome};

fn ready(tasks: &Tasks) -> Vec<&Task> {
    let done = |id: &String| tasks.get(id).is_some_and(|t| t.status == Status::Done);
    tasks
        .values()
        .filter(|t| t.status == Status::Todo && t.header.depends_on.iter().all(done))
        .collect()
}

#[cfg(test)]
pub(super) fn ready_for_tests(tasks: &Tasks) -> Vec<&Task> {
    ready(tasks)
}

/// Percorsi (glob) che un'attività può toccare.
fn parts<'a>(task: &'a Task, config: &'a Config) -> Vec<&'a str> {
    let touches = task.header.touches.iter();
    touches.flat_map(|p| config.expand(p)).collect()
}

/// Sceglie attività pronte che non toccano le stesse parti, nemmeno di quelle in corso.
pub(super) fn parallel<'a>(
    tasks: &'a Tasks,
    ready: &[&'a Task],
    config: &'a Config,
) -> Vec<&'a Task> {
    let active: Vec<&Task> = tasks.values().filter(|t| t.status.active()).collect();
    let mut busy: Vec<&str> = active.iter().flat_map(|t| parts(t, config)).collect();
    let slots = config.tasks.max_parallel.saturating_sub(active.len());
    let mut chosen = Vec::new();
    for task in ready {
        let mine = parts(task, config);
        let free = mine.iter().all(|m| busy.iter().all(|b| !overlaps(m, b)));
        if chosen.len() < slots && free {
            busy.extend(mine);
            chosen.push(*task);
        }
    }
    chosen
}

fn line(task: &Task) -> String {
    let h = &task.header;
    let level = format!("{:?}", h.level).to_lowercase();
    let review = format!("{:?}", h.review).to_lowercase();
    let status = task.status.label();
    format!(
        "{} [fase {}, {level}, revisione {review}, {status}] {}",
        h.id, h.phase, h.title
    )
}

pub fn next(tasks: &Tasks, config: &Config) -> String {
    let ready = ready(tasks);
    let mut out = String::from("In corso:");
    for task in tasks.values().filter(|t| t.status.active()) {
        let _ = write!(out, "\n  {}", line(task));
    }
    out.push_str("\nPronte:");
    for task in &ready {
        let _ = write!(out, "\n  {}", line(task));
    }
    let chosen = parallel(tasks, &ready, config);
    let ids: Vec<&str> = chosen.iter().map(|t| t.header.id.as_str()).collect();
    let ids = if ids.is_empty() {
        "nessuna".to_owned()
    } else {
        ids.join(", ")
    };
    let _ = write!(out, "\nAvviabili insieme: {ids}");
    out
}

pub fn show(tasks: &Tasks, id: &str, root: &Path, config: &Config) -> Outcome {
    let task = tasks
        .get(id)
        .ok_or_else(|| vec![format!("{id}: attività inesistente")])?;
    let path = root.join(&config.tasks.dir).join(format!("{id}.md"));
    let mut out = fs::read_to_string(&path).map_err(|e| vec![format!("{id}: {e}")])?;
    let _ = write!(out, "\nStato: {}", task.status.label());
    out.push_str("\nDipendenze:");
    for dep in task.header.depends_on.iter().filter_map(|d| tasks.get(d)) {
        let _ = write!(out, "\n  {}", line(dep));
    }
    out.push_str("\nADR:");
    for path in task
        .header
        .adr
        .iter()
        .filter_map(|n| adr_path(root, config, n))
    {
        let _ = write!(out, "\n  {path}");
    }
    Ok(out)
}

pub fn render(tasks: &Tasks) -> String {
    let mut out = String::from("flowchart LR");
    for task in tasks.values() {
        let h = &task.header;
        let title = h.title.replace('"', "'");
        let status = task.status.label();
        let _ = write!(out, "\n  {}[\"{}: {title}\"]:::{status}", h.id, h.id);
        for dep in &h.depends_on {
            let _ = write!(out, "\n  {dep} --> {}", h.id);
        }
    }
    out.push_str(
        "\n  classDef done fill:#cfc,color:#000\
         \n  classDef doing fill:#ffc,color:#000\
         \n  classDef review fill:#cdf,color:#000\
         \n  classDef blocked fill:#fcc,color:#000\
         \n  classDef todo fill:#fff,color:#000",
    );
    out
}
