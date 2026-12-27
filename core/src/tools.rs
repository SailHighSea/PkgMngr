//! Routes each request to the package manager that handles it.

use crate::{cargo, choco, npm, pip, scoop, winget, Action, Package, Query};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Winget,
    Scoop,
    Choco,
    Pip,
    Npm,
    Cargo,
}

impl Tool {
    pub const ALL: [Tool; 6] = [Tool::Winget, Tool::Scoop, Tool::Choco, Tool::Pip, Tool::Npm, Tool::Cargo];

    /// The package's source column; winget also reports "msstore" and "".
    pub fn of(source: &str) -> Tool {
        match source {
            "scoop" => Tool::Scoop,
            "choco" => Tool::Choco,
            "pip" => Tool::Pip,
            "npm" => Tool::Npm,
            "cargo" => Tool::Cargo,
            _ => Tool::Winget,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Tool::Winget => "winget",
            Tool::Scoop => "scoop",
            Tool::Choco => "choco",
            Tool::Pip => "pip",
            Tool::Npm => "npm",
            Tool::Cargo => "cargo",
        }
    }

    /// Whether a source the user switched off is left out of a query. Installed lists stay
    /// whole: a backup or Cleanup would take a missing app for a removed one.
    pub fn skipped(self, query: &Query, off: &[String]) -> bool {
        matches!(query, Query::Search(_) | Query::Updates) && off.iter().any(|name| name == self.name())
    }

    /// The version number in what `--version` prints; scoop adds history around it.
    pub fn version_in(output: &str) -> Option<String> {
        output.split_whitespace().find_map(|word| {
            let number = word.trim_start_matches('v');
            let dotted = number.split('.').count() >= 2 && number.split('.').all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()));
            dotted.then(|| number.to_string())
        })
    }

    /// `None` when this tool has nothing to add to the query.
    pub fn query_args(self, query: &Query) -> Option<Vec<String>> {
        match self {
            Tool::Winget => winget::args(query).ok(),
            Tool::Scoop => scoop::args(query),
            Tool::Choco => choco::args(query),
            Tool::Pip => pip::args(query),
            Tool::Npm => npm::args(query),
            Tool::Cargo => cargo::args(query),
        }
    }

    pub fn parse(self, query: &Query, output: &str) -> Vec<Package> {
        match self {
            Tool::Winget => winget::parse(query, output),
            Tool::Scoop => scoop::parse(query, output),
            Tool::Choco => choco::parse(query, output),
            Tool::Pip => pip::parse(query, output),
            Tool::Npm => npm::parse(query, output),
            Tool::Cargo => cargo::parse(query, output),
        }
    }

    pub fn action_args(self, action: Action, id: &str, source: &str) -> Result<Vec<String>, String> {
        match self {
            Tool::Winget => winget::action_args(action, id, source),
            Tool::Scoop => scoop::action_args(action, id),
            Tool::Choco => choco::action_args(action, id),
            Tool::Pip => pip::action_args(action, id),
            Tool::Npm => npm::action_args(action, id),
            Tool::Cargo => cargo::action_args(action, id),
        }
    }

    pub fn succeeded(self, code: i32, output: &str) -> bool {
        match self {
            // Chrome's uninstaller answers 19 when it worked, and winget reads that as failure.
            Tool::Winget => code == 0 || (output.contains("[Google.Chrome") && output.contains("Uninstall failed with exit code: 19")),
            Tool::Scoop => scoop::succeeded(code, output),
            Tool::Choco => choco::SUCCESS.contains(&code),
            Tool::Pip | Tool::Npm | Tool::Cargo => code == 0,
        }
    }
}
