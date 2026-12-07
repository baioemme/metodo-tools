//! `tasks scope`: il diff del ramo deve restare dentro `touches`.

use std::path::Path;

use super::state::task_of_branch;
use super::{Tasks, load_valid};
use crate::config::glob_match;
use crate::{Config, Outcome, git};

/// File del diff che l'attività non può toccare.
pub fn outside(
    tasks: &Tasks,
    id: &str,
    files: &[String],
    config: &Config,
) -> Result<Vec<String>, String> {
    let task = tasks.get(id).ok_or(format!("{id}: attività inesistente"))?;
    let own = format!("{}/{id}.md", config.tasks.dir);
    let common = config.tasks.common.iter().map(String::as_str);
    let touches = task.header.touches.iter().flat_map(|p| config.expand(p));
    let allowed: Vec<&str> = common.chain(touches).collect();
    Ok(files
        .iter()
        .filter(|f| **f != own && !allowed.iter().any(|g| glob_match(g, f)))
        .cloned()
        .collect())
}

fn parse_args<'a>(
    args: &[&'a str],
    config: &'a Config,
) -> Result<(Option<&'a str>, &'a str), String> {
    let mut id = None;
    let mut base = config.tasks.base.as_str();
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match *arg {
            "--base" => base = it.next().ok_or("--base senza riferimento")?,
            a if a.starts_with('-') => return Err(format!("opzione sconosciuta: {a}")),
            a => id = Some(a),
        }
    }
    Ok((id, base))
}

pub fn scope(root: &Path, config: &Config, args: &[&str]) -> Outcome {
    let (id, base) = parse_args(args, config).map_err(|e| vec![e])?;
    let branch;
    let id = match id {
        Some(id) => id,
        None => {
            branch = git::current_branch(root).map_err(|e| vec![e])?;
            match task_of_branch(&branch) {
                Some(id) => id,
                None => {
                    return Ok(format!(
                        "Ramo «{branch}» senza attività: controllo saltato."
                    ));
                }
            }
        }
    };
    let tasks = load_valid(root, config)?;
    let files = git::changed_files(root, base).map_err(|e| vec![e])?;
    let out = outside(&tasks, id, &files, config).map_err(|e| vec![e])?;
    if out.is_empty() {
        Ok(format!(
            "{id}: {} file cambiati, tutti dentro touches.",
            files.len()
        ))
    } else {
        Err(out
            .into_iter()
            .map(|f| format!("{f}: fuori da touches di {id}"))
            .collect())
    }
}
