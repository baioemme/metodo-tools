//! Configurazione del progetto: `metodo.toml` nella radice del repository.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use glob::{MatchOptions, Pattern};
use serde::Deserialize;

pub const FILE: &str = "metodo.toml";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub tasks: TasksConfig,
    /// Nomi usabili in `touches`, con i percorsi (glob) che coprono.
    #[serde(default)]
    pub modules: BTreeMap<String, Vec<String>>,
    /// Dipendenze interne consentite: pacchetto -> pacchetti da cui può dipendere.
    #[serde(default)]
    pub arch: BTreeMap<String, Vec<String>>,
    pub tidy: TidyConfig,
}

#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TasksConfig {
    pub dir: String,
    pub adr_dir: String,
    /// Riferimento da cui si staccano i rami delle attività.
    pub base: String,
    /// File comuni indivisibili: ammessi nel diff di ogni attività.
    pub common: Vec<String>,
    pub max_lines: usize,
    pub max_parallel: usize,
}

impl Default for TasksConfig {
    fn default() -> Self {
        Self {
            dir: "project/tasks".into(),
            adr_dir: "docs/adr".into(),
            base: "origin/main".into(),
            common: Vec::new(),
            max_lines: 60,
            max_parallel: 3,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TidyConfig {
    pub root_files: Vec<String>,
    pub root_dirs: Vec<String>,
    /// Prefissi di testi di terzi: niente controllo di segreti e link.
    #[serde(default)]
    pub third_party: Vec<String>,
    #[serde(default = "max_bytes")]
    pub max_bytes: u64,
    /// Cartelle (glob) in cui un `Cargo.toml` richiede un `README.md` accanto.
    #[serde(default)]
    pub readme_dirs: Vec<String>,
}

fn max_bytes() -> u64 {
    1_000_000
}

impl Config {
    pub fn load(root: &Path) -> Result<Self, Vec<String>> {
        let path = root.join(FILE);
        let text = fs::read_to_string(&path).map_err(|e| vec![format!("{FILE}: {e}")])?;
        Self::parse(&text)
    }

    pub fn parse(text: &str) -> Result<Self, Vec<String>> {
        let config: Self =
            toml::from_str(text).map_err(|e| vec![format!("{FILE}: {}", e.message())])?;
        let globs = config
            .modules
            .values()
            .flatten()
            .chain(&config.tasks.common)
            .chain(&config.tidy.readme_dirs);
        let problems: Vec<String> = globs
            .filter(|g| Pattern::new(g).is_err())
            .map(|g| format!("{FILE}: glob non valido: {g}"))
            .collect();
        if problems.is_empty() {
            Ok(config)
        } else {
            Err(problems)
        }
    }

    /// Percorsi coperti da una voce di `touches`: un modulo o un glob.
    pub fn expand<'a>(&'a self, part: &'a str) -> Vec<&'a str> {
        match self.modules.get(part) {
            Some(globs) => globs.iter().map(String::as_str).collect(),
            None => vec![part],
        }
    }
}

const OPTIONS: MatchOptions = MatchOptions {
    case_sensitive: true,
    require_literal_separator: true,
    require_literal_leading_dot: false,
};

/// `*` non attraversa le cartelle, `**` sì.
pub fn glob_match(pattern: &str, path: &str) -> bool {
    Pattern::new(pattern).is_ok_and(|p| p.matches_with(path, OPTIONS))
}

fn is_literal(glob: &str) -> bool {
    !glob.contains(['*', '?', '['])
}

/// Parte fissa di un glob fino all'ultima `/` prima del primo carattere jolly.
fn base(glob: &str) -> &str {
    let fixed = glob.find(['*', '?', '[']).map_or(glob, |i| &glob[..i]);
    fixed.rfind('/').map_or("", |i| &fixed[..=i])
}

/// Vero se due glob possono coprire lo stesso file. Approssima per eccesso.
pub fn overlaps(a: &str, b: &str) -> bool {
    match (is_literal(a), is_literal(b)) {
        (true, true) => a == b,
        (false, true) => glob_match(a, b),
        (true, false) => glob_match(b, a),
        (false, false) => {
            let (ba, bb) = (base(a), base(b));
            if ba == bb {
                true
            } else if bb.starts_with(ba) {
                a.contains("**")
            } else if ba.starts_with(bb) {
                b.contains("**")
            } else {
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn star_stays_in_its_folder() {
        assert!(glob_match("*", "README.md"));
        assert!(!glob_match("*", "docs/a.md"));
        assert!(glob_match("docs/**", "docs/adr/0001.md"));
        assert!(glob_match(".github/**", ".github/workflows/ci.yml"));
    }

    #[test]
    fn overlap_of_parts() {
        assert!(overlaps("crates/a/**", "crates/a/tests/data/**"));
        assert!(!overlaps("crates/a/**", "crates/b/**"));
        assert!(!overlaps("*", "locales/a.toml"));
        assert!(!overlaps("*", "docs/**"));
        assert!(overlaps("*", "Cargo.toml"));
        assert!(overlaps("locales/a.toml", "locales/a.toml"));
        assert!(!overlaps("locales/a.toml", "locales/b.toml"));
    }

    #[test]
    fn rejects_unknown_keys_and_bad_globs() {
        let ok = "[tidy]\nroot_files = []\nroot_dirs = []\n";
        assert!(Config::parse(ok).is_ok());
        assert!(Config::parse(&format!("{ok}extra = 1\n")).is_err());
        let bad = format!("{ok}[modules]\nx = [\"a/***\"]\n");
        assert!(Config::parse(&bad).is_err());
    }
}
