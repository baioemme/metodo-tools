//! Stati ricavati da git: `doing` se esiste il ramo `t/T-NNN-…`, `review` se ha una PR aperta.

use std::collections::BTreeSet;
use std::path::Path;

use super::{FileStatus, Header, Status};
use crate::git;

#[derive(Debug, Default)]
pub struct Derived {
    branches: BTreeSet<String>,
    in_review: BTreeSet<String>,
}

/// Id dell'attività nel nome di un ramo: `t/T-012-nome`, anche preceduto dal remoto.
pub fn task_of_branch(branch: &str) -> Option<&str> {
    let start = branch.find("t/T-")?;
    if start > 0 && !branch[..start].ends_with('/') {
        return None;
    }
    let rest = &branch[start + 2..];
    let digits = rest[2..].chars().take_while(char::is_ascii_digit).count();
    let end = 2 + digits;
    let id = &rest[..end];
    let tail = &rest[end..];
    (digits > 0 && (tail.is_empty() || tail.starts_with('-'))).then_some(id)
}

impl Derived {
    /// Rami e PR. Senza git o senza `gh` restano gli stati del file.
    pub fn read(root: &Path) -> Self {
        let ids = |names: Vec<String>| -> BTreeSet<String> {
            names
                .iter()
                .filter_map(|b| task_of_branch(b))
                .map(str::to_owned)
                .collect()
        };
        Self {
            branches: git::branches(root).map(ids).unwrap_or_default(),
            in_review: git::open_pr_branches(root).map(ids).unwrap_or_default(),
        }
    }

    pub fn status(&self, header: &Header) -> Status {
        match header.status {
            FileStatus::Done => Status::Done,
            FileStatus::Blocked => Status::Blocked,
            FileStatus::Todo if self.in_review.contains(&header.id) => Status::Review,
            FileStatus::Todo if self.branches.contains(&header.id) => Status::Doing,
            FileStatus::Todo => Status::Todo,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_task_id_from_branch_names() {
        assert_eq!(task_of_branch("t/T-012-nome"), Some("T-012"));
        assert_eq!(task_of_branch("origin/t/T-001-controlli"), Some("T-001"));
        assert_eq!(task_of_branch("t/T-7"), Some("T-7"));
        assert_eq!(task_of_branch("main"), None);
        assert_eq!(task_of_branch("feat/T-012"), None);
        assert_eq!(task_of_branch("xt/T-012-a"), None);
        assert_eq!(task_of_branch("t/T-012x"), None);
    }
}
