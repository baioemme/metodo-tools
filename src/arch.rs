//! `arch`: dipendenze reali tra i pacchetti del workspace Cargo rispetto a quelle consentite.
//!
//! Fonte: `cargo metadata`. Il grafo di Graphify 0.9.127 non coglie tutti gli import Rust
//! (ad esempio alcuni `use crate_x::{…}`), quindi non è usato.

use std::path::Path;
use std::process::Command;

use serde::Deserialize;

use crate::{Config, Outcome};

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    dependencies: Vec<Dependency>,
}

#[derive(Deserialize)]
struct Dependency {
    name: String,
    /// Presente solo per le dipendenze interne al workspace.
    path: Option<String>,
}

fn violations(packages: &[Package], config: &Config) -> Vec<String> {
    let mut problems = Vec::new();
    for package in packages {
        let Some(allowed) = config.arch.get(&package.name) else {
            problems.push(format!(
                "{}: modulo non previsto dall'architettura",
                package.name
            ));
            continue;
        };
        for dep in package.dependencies.iter().filter(|d| d.path.is_some()) {
            if !allowed.contains(&dep.name) {
                problems.push(format!(
                    "{} non può dipendere da {}",
                    package.name, dep.name
                ));
            }
        }
    }
    problems
}

/// Comando `archcheck`.
pub fn command(root: &Path, config: &Config, args: &[String]) -> Outcome {
    if !args.is_empty() {
        return Err(vec!["Uso: archcheck | --version".to_owned()]);
    }
    if !root.join("Cargo.toml").exists() {
        return Ok("Nessun workspace Cargo: niente da controllare.".to_owned());
    }
    if config.arch.is_empty() {
        return Err(vec!["manca la sezione [arch] in metodo.toml".to_owned()]);
    }
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = Command::new(cargo)
        .args(["metadata", "--no-deps", "--format-version", "1"])
        .current_dir(root)
        .output()
        .map_err(|e| vec![format!("cargo metadata: {e}")])?;
    if !output.status.success() {
        return Err(vec![String::from_utf8_lossy(&output.stderr).into_owned()]);
    }
    let metadata: Metadata =
        serde_json::from_slice(&output.stdout).map_err(|e| vec![format!("cargo metadata: {e}")])?;
    let problems = violations(&metadata.packages, config);
    if problems.is_empty() {
        Ok(format!(
            "Architettura rispettata: {} moduli.",
            metadata.packages.len()
        ))
    } else {
        Err(problems)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(name: &str, deps: &[(&str, bool)]) -> Package {
        let dependencies = deps
            .iter()
            .map(|(n, internal)| Dependency {
                name: (*n).into(),
                path: internal.then(String::new),
            })
            .collect();
        Package {
            name: name.into(),
            dependencies,
        }
    }

    fn config() -> Config {
        let text = "[arch]\nx-core = []\nx-engine = [\"x-core\"]\n\
                    [tidy]\nroot_files = []\nroot_dirs = []\n";
        Config::parse(text).unwrap()
    }

    #[test]
    fn accepts_downward_and_external_dependencies() {
        let ok = package("x-engine", &[("x-core", true), ("serde", false)]);
        assert!(violations(&[ok], &config()).is_empty());
    }

    #[test]
    fn rejects_upward_and_unknown_modules() {
        let upward = package("x-core", &[("x-engine", true)]);
        let unknown = package("x-altro", &[]);
        assert_eq!(violations(&[upward, unknown], &config()).len(), 2);
    }
}
