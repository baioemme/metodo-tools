//! Chiamate a git e gh, solo in lettura (salvo `git fetch`, che aggiorna i riferimenti remoti).

use std::path::Path;
use std::process::Command;

/// Esegue un programma e restituisce lo stdout, oppure lo stderr come errore.
fn exec(program: &str, root: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new(program)
        .args(args)
        .current_dir(root)
        .output()
        .map_err(|e| format!("{program}: {e}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        let err = String::from_utf8_lossy(&output.stderr);
        Err(format!("{program} {}: {}", args.join(" "), err.trim()))
    }
}

pub fn run(root: &Path, args: &[&str]) -> Result<String, String> {
    exec("git", root, args)
}

/// Nomi dei rami locali e remoti (`t/T-001-x`, `origin/t/T-001-x`).
pub fn branches(root: &Path) -> Result<Vec<String>, String> {
    let out = run(
        root,
        &[
            "for-each-ref",
            "--format=%(refname:short)",
            "refs/heads",
            "refs/remotes",
        ],
    )?;
    Ok(out.lines().map(str::to_owned).collect())
}

/// Rami con una PR aperta, se `gh` è disponibile e autenticato.
pub fn open_pr_branches(root: &Path) -> Option<Vec<String>> {
    let args = [
        "pr",
        "list",
        "--state",
        "open",
        "--limit",
        "200",
        "--json",
        "headRefName",
        "--jq",
        ".[].headRefName",
    ];
    let out = exec("gh", root, &args).ok()?;
    Some(out.lines().map(str::to_owned).collect())
}

/// Ramo corrente; in GitHub Actions, sulle PR, il ramo della PR.
pub fn current_branch(root: &Path) -> Result<String, String> {
    if let Some(head) = std::env::var("GITHUB_HEAD_REF")
        .ok()
        .filter(|h| !h.is_empty())
    {
        return Ok(head);
    }
    run(root, &["rev-parse", "--abbrev-ref", "HEAD"]).map(|b| b.trim().to_owned())
}

/// File cambiati dal punto in cui il ramo si stacca da `base`, compresi quelli non ancora
/// registrati in un commit (esclusi i nuovi non aggiunti).
pub fn changed_files(root: &Path, base: &str) -> Result<Vec<String>, String> {
    let fork = run(root, &["merge-base", base, "HEAD"])?;
    let out = run(root, &["diff", "--name-only", "--no-renames", fork.trim()])?;
    Ok(out.lines().map(str::to_owned).collect())
}

/// File tracciati o nuovi, esclusi quelli ignorati.
pub fn files(root: &Path) -> Result<Vec<String>, String> {
    let out = run(
        root,
        &[
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ],
    )?;
    Ok(out
        .split('\0')
        .filter(|f| !f.is_empty())
        .map(str::to_owned)
        .collect())
}
