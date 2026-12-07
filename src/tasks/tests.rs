use super::*;

fn config() -> Config {
    Config::parse(
        "[tasks]\ncommon = [\"Cargo.lock\"]\n\
         [modules]\nroot = [\"*\"]\ncore = [\"crates/core/**\"]\ndocs = [\"docs/**\"]\n\
         [tidy]\nroot_files = []\nroot_dirs = []\n",
    )
    .unwrap()
}

fn task(id: &str, status: Status, deps: &[&str], touches: &[&str]) -> (String, Task) {
    let header = Header {
        id: id.into(),
        title: id.into(),
        phase: 0,
        status: FileStatus::Todo,
        depends_on: deps.iter().map(|s| (*s).into()).collect(),
        touches: touches.iter().map(|s| (*s).into()).collect(),
        adr: vec![],
        level: Level::Standard,
        review: Review::Coordinatore,
    };
    (id.into(), Task { header, status })
}

const OK: &str = "+++\nid=\"A\"\ntitle=\"t\"\nphase=0\nstatus=\"todo\"\ndepends_on=[]\n\
touches=[]\nadr=[]\nlevel=\"standard\"\nreview=\"revisore\"\n+++\n\n\
## Obiettivo\nx\n\n## Criteri di accettazione\n- y\n";

#[test]
fn header_needs_known_fields_values_and_sections() {
    assert!(parse(OK).is_ok());
    assert!(parse(&OK.replace("phase=0", "phase=0\nextra=1")).is_err());
    assert!(parse(&OK.replace("\"todo\"", "\"doing\"")).is_err());
    assert!(parse(&OK.replace("\"standard\"", "\"alto\"")).is_err());
    assert!(parse(&OK.replace("\"revisore\"", "\"nessuno\"")).is_err());
    assert!(parse(&OK.replace("## Obiettivo", "## Scopo")).is_err());
    assert!(parse("id = 1").is_err());
}

#[test]
fn valid_graph_has_no_problems() {
    let tasks = Tasks::from([
        task("A", Status::Done, &[], &[]),
        task("B", Status::Doing, &["A"], &[]),
    ]);
    assert!(validate(&tasks).is_empty());
}

#[test]
fn detects_cycle_missing_dependency_and_early_start() {
    let cycle = Tasks::from([
        task("A", Status::Todo, &["B"], &[]),
        task("B", Status::Todo, &["A"], &[]),
    ]);
    assert!(validate(&cycle).iter().any(|p| p.contains("ciclo")));
    let missing = Tasks::from([task("A", Status::Todo, &["Z"], &[])]);
    assert!(validate(&missing).iter().any(|p| p.contains("inesistente")));
    let early = Tasks::from([
        task("A", Status::Todo, &[], &[]),
        task("B", Status::Review, &["A"], &[]),
    ]);
    assert!(
        validate(&early)
            .iter()
            .any(|p| p.contains("non è concluso"))
    );
}

#[test]
fn parallel_tasks_never_share_parts() {
    let config = config();
    let tasks = Tasks::from([
        task("A", Status::Doing, &[], &["core"]),
        task("B", Status::Todo, &[], &["crates/core/tests/data/**"]),
        task("C", Status::Todo, &[], &["docs"]),
        task("D", Status::Todo, &[], &["docs/adr/0001-x.md"]),
        task("E", Status::Todo, &[], &["root"]),
        task("F", Status::Todo, &["B"], &["locales/x.toml"]),
    ]);
    let ready = report::ready_for_tests(&tasks);
    assert_eq!(ready.len(), 4);
    let chosen = report::parallel(&tasks, &ready, &config);
    let ids: Vec<&str> = chosen.iter().map(|t| t.header.id.as_str()).collect();
    assert_eq!(ids, ["C", "E"]);
}

#[test]
fn scope_allows_touches_common_files_and_own_task() {
    let config = config();
    let tasks = Tasks::from([task(
        "T-1",
        Status::Doing,
        &[],
        &["core", "locales/core.toml"],
    )]);
    let files: Vec<String> = [
        "crates/core/src/lib.rs",
        "locales/core.toml",
        "Cargo.lock",
        "project/tasks/T-1.md",
        "project/tasks/T-2.md",
        "crates/engine/src/lib.rs",
        "README.md",
    ]
    .map(String::from)
    .into();
    let out = scope::outside(&tasks, "T-1", &files, &config).unwrap();
    assert_eq!(
        out,
        [
            "project/tasks/T-2.md",
            "crates/engine/src/lib.rs",
            "README.md"
        ]
    );
    assert!(scope::outside(&tasks, "T-9", &files, &config).is_err());
}

#[test]
fn touches_must_be_module_or_path() {
    let config = config();
    assert!(valid_part(&config, "core"));
    assert!(valid_part(&config, "locales/core.it.toml"));
    assert!(!valid_part(&config, "engine"));
}

#[test]
fn set_done_changes_only_the_header_status() {
    let text = format!("{OK}status = \"todo\"\n");
    let new = done::set_done(&text).unwrap();
    assert!(new.contains("phase=0\nstatus = \"done\"\ndepends_on"));
    assert!(new.ends_with("status = \"todo\"\n"), "il corpo non cambia");
    assert_eq!(parse(&new).unwrap().status, FileStatus::Done);
}

#[test]
fn set_done_keeps_crlf_and_rejects_missing_status() {
    let crlf = OK.replace('\n', "\r\n");
    let new = done::set_done(&crlf).unwrap();
    assert!(new.contains("status = \"done\"\r\n"));
    assert_eq!(new.matches("\r\n").count(), crlf.matches("\r\n").count());
    assert!(done::set_done(&OK.replace("status=\"todo\"\n", "")).is_err());
}
