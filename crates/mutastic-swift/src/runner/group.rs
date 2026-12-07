//! A test process in a process group of its own, so a kill reaches everything it started. A test
//! run is rarely one process: Swift Testing starts the test binary again for each exit test,
//! `xcodebuild` runs the tests in an `xctest` of its own, and a test may start processes too. A kill
//! of the one process mutastic started leaves the rest running, orphaned (the survey's A4, at 240%
//! CPU; and a SwiftPM soak's timed-out runs, still alive four days on). So each run starts as its
//! own group, and the group is killed: when the run's time is up, when mutastic is told to stop,
//! when it panics, and, through a watcher, when mutastic itself is killed.
//!
//! A group of its own no longer hears the terminal's Ctrl-C, so whoever waits on a [`Group`] kills
//! it once [`Group::stopping`] says so, as [`tastic_terminal::stopping`] does after a Ctrl-C.
//!
//! A run that ends by itself, its tests passed or failed, may leave processes behind too: a test's
//! own server or helper, or an exit test's process still starting. So once the process mutastic
//! started has ended, what's left of its group is killed as well. Its process ID can't name another
//! group meanwhile: an ID isn't given out again while a group of that number has a process in it.
//!
//! The group is killed with the `kill` program rather than a call of mutastic's own: the engine
//! has no unsafe code, and `std` has no call that kills a group.

use std::io;
use std::process::{Child, ChildStderr, ChildStdout, Command, ExitStatus, Stdio};

/// A test process started in a process group of its own, killed with its group when it's dropped
/// unless it finished, and watched while it runs in case mutastic is killed first.
pub struct Group {
    child: Child,
    watcher: Option<Child>,
    finished: bool,
    stop: Box<dyn Fn() -> bool>,
}

impl Group {
    /// Starts `command` as a process group of its own, with a watcher, to be stopped when
    /// [`tastic_terminal::stopping`] says so.
    pub fn spawn(command: &mut Command) -> io::Result<Group> {
        Group::spawn_stopping(command, Box::new(tastic_terminal::stopping))
    }

    /// The same, to be stopped when `stop` says so.
    pub fn spawn_stopping(command: &mut Command, stop: Box<dyn Fn() -> bool>) -> io::Result<Group> {
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(command, 0);
        let child = command.spawn()?;
        let watcher = watch(child.id());
        Ok(Group {
            child,
            watcher,
            finished: false,
            stop,
        })
    }

    /// Whether mutastic is told to stop, so the run is to be killed: after a Ctrl-C.
    pub fn stopping(&self) -> bool {
        (self.stop)()
    }

    /// The process's stdout, when it was piped, to be read once.
    pub fn stdout(&mut self) -> Option<ChildStdout> {
        self.child.stdout.take()
    }

    /// The process's stderr, when it was piped, to be read once.
    pub fn stderr(&mut self) -> Option<ChildStderr> {
        self.child.stderr.take()
    }

    /// How the process ended, once it has, without waiting. Once it has, whatever is left of its
    /// group is killed: it outlived the run it belonged to.
    pub fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        let status = self.child.try_wait()?;
        if status.is_some() && !self.finished {
            self.finished = true;
            kill_left_behind(self.child.id());
        }
        Ok(status)
    }

    /// Kills the process and its group, then waits for it.
    pub fn kill(&mut self) {
        kill_group(&mut self.child);
        self.finished = true;
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        if !self.finished {
            kill_group(&mut self.child);
        }
        if let Some(watcher) = &mut self.watcher {
            // The run is over, so its watcher is no longer needed: it's reaped here, not left a
            // zombie for each run.
            let _ = watcher.kill();
            let _ = watcher.wait();
        }
    }
}

/// What watches a run's process group for mutastic: once mutastic is gone, killed by a signal its
/// handler re-raises or by SIGKILL, which no code of its own outlives, the group and its children
/// are killed too. It ends by itself when the group does.
/// The program `kill`, through `env`: a shell's own `kill` may not take `--` before a group.
const WATCHER: &str = r#"mutastic=$1; group=$2
while env kill -0 "$mutastic" 2>/dev/null && env kill -0 -- "-$group" 2>/dev/null; do sleep 1; done
if ! env kill -0 "$mutastic" 2>/dev/null; then
  pkill -KILL -P "$group" 2>/dev/null
  env kill -s KILL -- "-$group" 2>/dev/null
fi"#;

/// A watcher for the process group `group`, in a group of its own, so a kill of either leaves the
/// other.
fn watch(group: u32) -> Option<Child> {
    watch_for(std::process::id(), group)
}

/// A watcher for the group `group` on behalf of the process `mutastic`.
fn watch_for(mutastic: u32, group: u32) -> Option<Child> {
    let mut watcher = Command::new("sh");
    watcher
        .args(["-c", WATCHER, "mutastic-watch"])
        .arg(mutastic.to_string())
        .arg(group.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut watcher, 0);
    watcher.spawn().ok()
}

/// SIGKILL for every process left in the group `group`, whose first process has ended: none, for
/// most runs, when `kill` finds no such group and says nothing.
fn kill_left_behind(group: u32) {
    let _ = Command::new("kill")
        .args(["-s", "KILL", "--", &format!("-{group}")])
        .stderr(Stdio::null())
        .status();
}

/// SIGKILL for `child`, its children, and every process in its group, then waits for it.
fn kill_group(child: &mut Child) {
    let pid = child.id().to_string();
    let group = format!("-{pid}");
    let _ = Command::new("pkill")
        .args(["-KILL", "-P", &pid])
        .stderr(Stdio::null())
        .status();
    let killed = Command::new("kill")
        .args(["-s", "KILL", "--", &group])
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    if !killed {
        let _ = child.kill();
    }
    let _ = child.wait();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// Once the process a run belongs to is gone, its watcher kills the run's group: here a
    /// `sleep` stands in for the test process, and a process that ends in a second for mutastic.
    #[cfg(unix)]
    #[test]
    fn a_runs_group_is_killed_once_mutastic_is_gone() {
        let start = |seconds: &str| {
            let mut command = Command::new("sleep");
            command.arg(seconds);
            std::os::unix::process::CommandExt::process_group(&mut command, 0);
            command.spawn().unwrap_or_else(|error| panic!("{error}"))
        };
        let mut run = start("600");
        let mut mutastic = start("1");
        let mut watcher =
            watch_for(mutastic.id(), run.id()).unwrap_or_else(|| panic!("no watcher"));
        let _ = mutastic.wait();
        let deadline = Instant::now() + Duration::from_secs(10);
        let ended = loop {
            if let Ok(Some(status)) = run.try_wait() {
                break Some(status);
            }
            if Instant::now() > deadline {
                break None;
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        let _ = watcher.wait();
        if ended.is_none() {
            let _ = run.kill();
            let _ = run.wait();
        }
        assert!(ended.is_some(), "the run's group outlived mutastic");
    }
}
