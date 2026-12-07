//! `tidy`: ordine della cartella, file grandi, possibili segreti, link rotti, README mancanti.

use std::fs;
use std::path::Path;

use regex_lite::Regex;

use crate::config::{TidyConfig, glob_match};
use crate::{Config, Outcome, git};

const SECRETS: &[(&str, &str)] = &[
    (
        "token GitHub",
        r"(gh[pousr]_[A-Za-z0-9]{30,}|github_pat_[A-Za-z0-9_]{30,})",
    ),
    ("chiave AWS", r"AKIA[0-9A-Z]{16}"),
    ("chiave privata", r"-----BEGIN [A-Z ]*PRIVATE KEY-----"),
    (
        "password",
        r#"(?i)(password|passwd|secret)\s*[=:]\s*["'][^"']{4,}["']"#,
    ),
    (
        "indirizzo di rete locale",
        r"\b(192\.168|10\.\d{1,3}|172\.(1[6-9]|2\d|3[01]))\.\d{1,3}\.\d{1,3}\b",
    ),
    (
        "percorso di profilo utente",
        r"(?i)\b[a-z]:[\\/]+users[\\/]+[a-z0-9._-]+|/home/[a-z0-9._-]+/",
    ),
];

/// Espressioni con la loro etichetta.
type Patterns = Vec<(&'static str, Regex)>;

fn misplaced(file: &str, config: &TidyConfig) -> bool {
    match file.split_once('/') {
        Some((dir, _)) => !config.root_dirs.iter().any(|d| d == dir),
        None => !config.root_files.iter().any(|f| f == file),
    }
}

fn secrets(text: &str, patterns: &Patterns) -> Vec<String> {
    let mut found = Vec::new();
    for (number, line) in text.lines().enumerate() {
        for (label, _) in patterns.iter().filter(|(_, re)| re.is_match(line)) {
            found.push(format!("riga {}: possibile {label}", number + 1));
        }
    }
    found
}

/// Link relativi di un documento Markdown che non portano a un file esistente.
fn broken_links(text: &str, dir: &Path, link: &Regex) -> Vec<String> {
    link.captures_iter(text)
        .filter_map(|c| c.get(1).map(|m| m.as_str()))
        .filter(|target| !target.contains("://") && !target.starts_with(['#', '<']))
        .filter(|target| !target.starts_with("mailto:"))
        .map(|target| target.split('#').next().unwrap_or(target))
        .filter(|target| !target.is_empty() && !dir.join(target).exists())
        .map(|target| format!("link rotto: {target}"))
        .collect()
}

fn compile() -> Result<(Patterns, Regex), regex_lite::Error> {
    let patterns = SECRETS
        .iter()
        .map(|(label, re)| Regex::new(re).map(|re| (*label, re)))
        .collect::<Result<_, _>>()?;
    Ok((patterns, Regex::new(r"\]\(([^)\s]+)\)")?))
}

fn needs_readme(file: &str, config: &TidyConfig) -> bool {
    let Some(dir) = file.strip_suffix("/Cargo.toml") else {
        return false;
    };
    config.readme_dirs.iter().any(|g| glob_match(g, dir))
}

/// Comando `tidy`.
pub fn command(root: &Path, config: &Config, args: &[String]) -> Outcome {
    if !args.is_empty() {
        return Err(vec!["Uso: tidy | --version".to_owned()]);
    }
    let tidy = &config.tidy;
    let (patterns, link) = compile().map_err(|e| vec![e.to_string()])?;
    let files = git::files(root).map_err(|e| vec![e])?;
    let mut problems = Vec::new();
    for file in &files {
        let path = root.join(file);
        // Un file eliminato ma non ancora registrato resta nell'elenco di git.
        let Ok(meta) = fs::metadata(&path) else {
            continue;
        };
        if misplaced(file, tidy) {
            problems.push(format!("{file}: fuori posto"));
        }
        if meta.len() > tidy.max_bytes {
            problems.push(format!("{file}: supera {} byte", tidy.max_bytes));
            continue;
        }
        if needs_readme(file, tidy) && !path.with_file_name("README.md").exists() {
            problems.push(format!("{file}: manca il README del modulo"));
        }
        if tidy
            .third_party
            .iter()
            .any(|prefix| file.starts_with(prefix.as_str()))
        {
            continue;
        }
        let bytes = fs::read(&path).map_err(|e| vec![format!("{file}: {e}")])?;
        let text = String::from_utf8_lossy(&bytes);
        let found = secrets(&text, &patterns);
        problems.extend(found.iter().map(|p| format!("{file}: {p}")));
        if file.ends_with(".md") {
            let dir = path.parent().unwrap_or(root);
            let broken = broken_links(&text, dir, &link);
            problems.extend(broken.iter().map(|p| format!("{file}: {p}")));
        }
    }
    if problems.is_empty() {
        Ok(format!("Cartella in ordine: {} file.", files.len()))
    } else {
        Err(problems)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> TidyConfig {
        TidyConfig {
            root_files: vec!["README.md".into()],
            root_dirs: vec!["docs".into()],
            third_party: vec![],
            max_bytes: 10,
            readme_dirs: vec!["crates/*".into()],
        }
    }

    #[test]
    fn root_accepts_only_known_entries() {
        let config = config();
        assert!(!misplaced("README.md", &config));
        assert!(!misplaced("docs/glossario.md", &config));
        assert!(misplaced("prova.txt", &config));
        assert!(misplaced("tmp/nota.md", &config));
    }

    #[test]
    fn finds_secrets_but_not_normal_text() {
        let (patterns, _) = compile().unwrap();
        // Composti a pezzi, così tidy non segnala questo stesso file.
        let token = format!("ghp_{}", "a".repeat(36));
        let address = ["192", "168", "1", "20"].join(".");
        let password = format!("password = {0}abcd1234{0}", '"');
        let profile = ["C:", "Users", "mario", "Desktop"].join("\\");
        for text in [token, address, password, profile] {
            assert_eq!(secrets(&text, &patterns).len(), 1, "{text}");
        }
        let normal = "versione 1.29.3, nessun segreto, %LOCALAPPDATA%\\app";
        assert!(secrets(normal, &patterns).is_empty());
    }

    #[test]
    fn finds_only_broken_relative_links() {
        let (_, link) = compile().unwrap();
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let text = "[a](README.md) [b](README.md#x) [c](https://example.com) [d](#y) [e](manca.md)";
        assert_eq!(broken_links(text, dir, &link), ["link rotto: manca.md"]);
    }

    #[test]
    fn readme_required_only_in_configured_folders() {
        let config = config();
        assert!(needs_readme("crates/core/Cargo.toml", &config));
        assert!(!needs_readme("Cargo.toml", &config));
        assert!(!needs_readme("apps/cli/Cargo.toml", &config));
    }
}
