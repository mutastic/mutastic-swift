//! Why mutastic can't go on, written as the family's errors are: `mutastic: ` and one sentence
//! saying what's wrong in the user's words, then what to know, and last the command to run.

use std::fmt;

/// The exit status for an error that stops a run before it starts, as both editions use.
pub const EXIT_CANT_RUN: u8 = 2;

/// An error that stops mutastic, with the kind a script or an agent reads it by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    /// The kind of error, as a `run-failed` event's `code` names it: `no-directory`.
    pub code: &'static str,
    /// What's wrong, one sentence that stands on its own.
    pub headline: String,
    /// What to know next, a line each, before the commands.
    pub notes: Vec<String>,
    /// The commands that get past it, each a line to copy.
    pub commands: Vec<String>,
}

impl Failure {
    /// The status mutastic exits with.
    pub fn exit_status(&self) -> u8 {
        EXIT_CANT_RUN
    }
}

/// The text on stderr: the headline after `mutastic: `, the notes, then each command indented.
impl fmt::Display for Failure {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(out, "mutastic: {}", self.headline)?;
        for note in &self.notes {
            writeln!(out, "{note}")?;
        }
        for command in &self.commands {
            writeln!(out, "  {command}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_comes_last_and_indented() {
        let failure = Failure {
            code: "no-directory",
            headline: "there's no directory Sorces in /home/you/project.".to_string(),
            notes: vec!["There's a directory called Sources. To test it:".to_string()],
            commands: vec!["mutastic run Sources".to_string()],
        };
        assert_eq!(
            failure.to_string(),
            "mutastic: there's no directory Sorces in /home/you/project.\n\
             There's a directory called Sources. To test it:\n  \
             mutastic run Sources\n"
        );
        assert_eq!(failure.exit_status(), 2);
    }
}
