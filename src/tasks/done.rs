//! `tasks done T-012`: segna un'attività come completata nel suo file.
//!
//! È l'unico comando che scrive: cambia solo la riga `status` dell'intestazione.

use std::fs;
use std::path::Path;

use super::{Status, load_valid, parse};
use crate::{Config, Outcome};

/// Sostituisce lo stato nell'intestazione con `done`, mantenendo i fine riga.
pub(super) fn set_done(text: &str) -> Result<String, String> {
    let mut out = String::with_capacity(text.len());
    let mut fences = 0;
    let mut replaced = false;
    for line in text.split_inclusive('\n') {
        let content = line.trim_end_matches(['\n', '\r']);
        if content.trim_end() == "+++" {
            fences += 1;
        }
        let is_status = content
            .split_once('=')
            .is_some_and(|(key, _)| key.trim() == "status");
        if fences == 1 && !replaced && is_status {
            out.push_str("status = \"done\"");
            out.push_str(&line[content.len()..]);
            replaced = true;
        } else {
            out.push_str(line);
        }
    }
    if !replaced {
        return Err("nessuna riga «status» nell'intestazione".into());
    }
    parse(&out.replace("\r\n", "\n"))?;
    Ok(out)
}

pub fn done(root: &Path, config: &Config, id: &str) -> Outcome {
    let tasks = load_valid(root, config)?;
    let task = tasks
        .get(id)
        .ok_or_else(|| vec![format!("attività inesistente: {id}")])?;
    if task.status == Status::Done {
        return Err(vec![format!("{id}: già completata")]);
    }
    let open: Vec<String> = task
        .header
        .depends_on
        .iter()
        .filter(|d| tasks.get(*d).is_none_or(|t| t.status != Status::Done))
        .map(|d| format!("{id}: dipende da {d}, non completata"))
        .collect();
    if !open.is_empty() {
        return Err(open);
    }
    let path = root.join(&config.tasks.dir).join(format!("{id}.md"));
    let text = fs::read_to_string(&path).map_err(|e| vec![format!("{}: {e}", path.display())])?;
    let new = set_done(&text).map_err(|e| vec![format!("{id}: {e}")])?;
    fs::write(&path, new).map_err(|e| vec![format!("{}: {e}", path.display())])?;
    Ok(format!(
        "{id}: status = \"done\". Commit, ultimo del ramo: chore(tasks): {id} completata"
    ))
}
