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
            // The run is over, so its watcher is told so, ends by itself, and is reaped here. It
            // isn't killed: a killed shell leaves whatever it was running to the system's first
            // process, which in a container is often `tail` and reaps nothing.
            done(watcher);
            let _ = watcher.wait();
        }
    }
}

/// What watches a run's process group for mutastic: once mutastic is gone, killed by a signal its
/// handler re-raises or by SIGKILL, which no code of its own outlives, the group and its children
/// are killed too. It waits on its stdin, a pipe only mutastic writes to: `done` there when the run
/// is over ends it, and the pipe closing without one means mutastic is gone, as the system closes
/// a process's pipes however it ends.
///
/// It starts no process while it waits. It polled once with `sleep 1`, and the `sleep` running when
/// the watcher was killed outlived it: in a container whose first process reaps nothing, every run
/// left one behind, over 8,000 in half an hour of mutants, until no process could start.
/// The program `kill`, through `env`: a shell's own `kill` may not take `--` before a group.
const WATCHER: &str = r#"group=$1
if read -r said && [ "$said" = done ]; then exit 0; fi
pkill -KILL -P "$group" 2>/dev/null
env kill -s KILL -- "-$group" 2>/dev/null
exit 0"#;

/// What a run's [`Group`] says to its watcher once the run is over.
const DONE: &[u8] = b"done\n";

/// A watcher for the process group `group`, in a group of its own, so a kill of either leaves the
/// other. Mutastic holds its stdin; nothing else does, as `std` opens every pipe to close on exec.
fn watch(group: u32) -> Option<Child> {
    let mut watcher = Command::new("sh");
    watcher
        .args(["-c", WATCHER, "mutastic-watch"])
        .arg(group.to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut watcher, 0);
    watcher.spawn().ok()
}

/// Tells a watcher the run is over, and closes its stdin, so it ends without killing the group.
fn done(watcher: &mut Child) {
    if let Some(mut said) = watcher.stdin.take() {
        let _ = std::io::Write::write_all(&mut said, DONE);
    }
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

    /// A `sleep` in a process group of its own, standing in for a run's test process.
    fn run_of(seconds: &str) -> Child {
        let mut command = Command::new("sleep");
        command.arg(seconds);
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        command.spawn().unwrap_or_else(|error| panic!("{error}"))
    }

    /// How `child` ended, once it has, waiting at most `limit`.
    fn ended_within(child: &mut Child, limit: Duration) -> Option<ExitStatus> {
        let deadline = Instant::now() + limit;
        loop {
            if let Ok(Some(status)) = child.try_wait() {
                return Some(status);
            }
            if Instant::now() > deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// The processes whose parent is `parent`, from `ps`.
    fn children_of(parent: u32) -> Vec<u32> {
        let listed = Command::new("ps")
            .args(["-A", "-o", "pid=,ppid="])
            .output()
            .unwrap_or_else(|error| panic!("ps: {error}"));
        String::from_utf8_lossy(&listed.stdout)
            .lines()
            .filter_map(|line| {
                let mut words = line.split_whitespace();
                let pid: u32 = words.next()?.parse().ok()?;
                let ppid: u32 = words.next()?.parse().ok()?;
                (ppid == parent).then_some(pid)
            })
            .collect()
    }

    /// Once the process a run belongs to is gone, which closes the watcher's stdin with nothing
    /// said, its watcher kills the run's group: here a `sleep` stands in for the test process.
    #[cfg(unix)]
    #[test]
    fn a_runs_group_is_killed_once_mutastic_is_gone() {
        let mut run = run_of("600");
        let mut watcher = watch(run.id()).unwrap_or_else(|| panic!("no watcher"));
        drop(watcher.stdin.take());
        let ended = ended_within(&mut run, Duration::from_secs(10));
        let _ = watcher.wait();
        if ended.is_none() {
            let _ = run.kill();
            let _ = run.wait();
        }
        assert!(ended.is_some(), "the run's group outlived mutastic");
    }

    /// A watcher starts no process while it waits, so a kill of it, or of mutastic, leaves none
    /// to the system; told the run is over, it ends by itself and leaves the group alone.
    #[cfg(unix)]
    #[test]
    fn a_watcher_waits_with_no_process_of_its_own_and_ends_when_told() {
        let mut run = run_of("600");
        let mut watcher = watch(run.id()).unwrap_or_else(|| panic!("no watcher"));
        // Long enough for a watcher that polled to be in one of its polls.
        std::thread::sleep(Duration::from_millis(1500));
        let started = children_of(watcher.id());
        done(&mut watcher);
        let ended = ended_within(&mut watcher, Duration::from_secs(10));
        let run_alive = run.try_wait().ok().flatten().is_none();
        let _ = run.kill();
        let _ = run.wait();
        if ended.is_none() {
            let _ = watcher.kill();
            let _ = watcher.wait();
        }
        assert_eq!(started, Vec::<u32>::new(), "the watcher's own processes");
        assert!(
            ended.is_some_and(|status| status.success()),
            "the watcher didn't end when told: {ended:?}"
        );
        assert!(run_alive, "the watcher killed a run that was over");
    }
}
