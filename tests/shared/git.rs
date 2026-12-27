//! The `git` that tests make their repositories with.

use std::process::Command;

/// `git`, with none of the `GIT_` variables: `cargo test` run by a hook has
/// the user's repository in them, and the tests commit.
pub fn command() -> Command {
    let mut command = Command::new("git");
    for (var, _) in std::env::vars_os() {
        if var.to_string_lossy().starts_with("GIT_") {
            command.env_remove(var);
        }
    }
    command
}
