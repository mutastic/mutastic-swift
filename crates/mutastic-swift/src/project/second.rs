//! The second a build of the copy ended in, which nothing is written in. swift-driver takes a source
//! written in the same second its last build ended in for one it has already compiled, and keeps
//! the old object: a mutated file written straight after a build, as the next settle round or the
//! next run writes it, was built without its arms, and its tests reached no mutant
//! (mutastic-swift#146). So a write waits that second out, if it isn't over yet; a run that writes
//! nothing after its build waits for nothing.

use std::fs;
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The second since the epoch that this process's last build ended in, or one before it that
/// [`wait_for_the_last_run`] read; 0 for none.
static ENDED: AtomicU64 = AtomicU64::new(0);

/// Where a copy keeps the second its last build ended in, for the next run, which may start in it.
const KEPT: &str = ".build/mutastic-built";

/// Past the second's end: a file's time is taken from a coarse clock, which can lag the wall clock
/// by a tick.
const MARGIN: Duration = Duration::from_millis(20);

/// What `build` made of `copy`, once it's noted when that ended.
pub fn noting<T>(copy: &Path, build: impl FnOnce() -> io::Result<T>) -> io::Result<T> {
    build().and_then(|built| ended(copy).map(|()| built))
}

/// Notes that a build of `copy` has just ended.
fn ended(copy: &Path) -> io::Result<()> {
    let ended = now().as_secs();
    ENDED.fetch_max(ended, Ordering::Relaxed);
    fs::create_dir_all(copy.join(".build"))
        .and_then(|()| fs::write(copy.join(KEPT), ended.to_string()))
}

/// Waits out the second the last build of `copy` ended in, another run's or this one's.
pub fn wait_for_the_last_run(copy: &Path) {
    let kept = fs::read_to_string(copy.join(KEPT)).ok();
    if let Some(ended) = kept.and_then(|text| text.parse().ok()) {
        ENDED.fetch_max(ended, Ordering::Relaxed);
    }
    wait();
}

/// Writes `text` to `path`, in the copy, unless it holds it already, and never in the second this
/// run's last build ended in.
pub fn write(path: &Path, text: &str) -> io::Result<()> {
    if fs::read(path).is_ok_and(|existing| existing == text.as_bytes()) {
        return Ok(());
    }
    wait();
    fs::write(path, text)
}

/// Waits out the second this run's last build ended in.
fn wait() {
    std::thread::sleep(left_of(ENDED.load(Ordering::Relaxed), now()));
}

/// How long from `now` until [`MARGIN`] past the second `ended`, both since the epoch: never more
/// than a whole second and that, whatever a clock set back since makes of it.
fn left_of(ended: u64, now: Duration) -> Duration {
    let second = Duration::from_secs(1) + MARGIN;
    (Duration::from_secs(ended) + second)
        .saturating_sub(now)
        .min(second)
}

fn now() -> Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scratch::Scratch;

    #[test]
    fn a_write_waits_until_20_ms_past_the_second_a_build_ended_in() {
        let left = |millis| left_of(5, Duration::from_millis(millis));
        assert_eq!(left(5_250), Duration::from_millis(770));
        assert_eq!(left(5_000), Duration::from_millis(1_020));
        assert_eq!(left(6_010), Duration::from_millis(10));
        assert_eq!(left(6_020), Duration::ZERO);
        assert_eq!(left(90_000), Duration::ZERO);
        // The clock was set back.
        assert_eq!(left(1_000), Duration::from_millis(1_020));
    }

    fn done<T>(result: io::Result<T>) -> T {
        result.unwrap_or_else(|error| panic!("{error}"))
    }

    fn written(path: &Path) -> u64 {
        done(done(fs::metadata(path)).modified())
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    }

    /// What's written after a build has a later second than its end, in the same run or the next,
    /// which has only what the copy keeps to go by.
    #[test]
    fn what_follows_a_build_has_a_later_second() {
        let held = done(Scratch::new("second"));
        assert_eq!(done(noting(held.path(), || Ok(7))), 7);
        let kept = done(fs::read_to_string(held.path().join(KEPT)));
        let ended: u64 = kept.parse().unwrap_or_else(|error| panic!("{error}"));
        assert!(now().as_secs() - ended <= 1, "{ended}");
        let source = held.path().join("A.swift");
        done(write(&source, "a"));
        assert!(written(&source) > ended);

        let next = now().as_secs();
        done(fs::write(held.path().join(KEPT), next.to_string()));
        wait_for_the_last_run(held.path());
        assert!(now().as_secs() > next);
    }

    /// Written again, a file would be compiled again.
    #[test]
    fn a_file_that_holds_the_text_is_left_alone() {
        let held = done(Scratch::new("second-same"));
        let source = held.path().join("A.swift");
        done(fs::write(&source, "a"));
        let long_ago = UNIX_EPOCH + Duration::from_secs(1_000);
        done(done(fs::File::options().write(true).open(&source)).set_modified(long_ago));
        done(write(&source, "a"));
        assert_eq!(written(&source), 1_000);
        done(write(&source, "b"));
        assert_eq!(done(fs::read_to_string(&source)), "b");
        assert!(written(&source) > 1_000);
    }

    /// The next run would take the copy for one with nothing built in this second.
    #[test]
    fn a_build_that_cant_be_run_or_noted_fails() {
        let held = done(Scratch::new("second-fails"));
        let failed = noting(held.path(), || Err::<(), _>(io::Error::other("no swift")));
        assert_eq!(
            failed.map_err(|error| error.to_string()),
            Err("no swift".to_owned())
        );
        assert!(!held.path().join(KEPT).exists());
        done(fs::write(held.path().join(".build"), ""));
        assert!(noting(held.path(), || Ok(())).is_err());
    }
}
