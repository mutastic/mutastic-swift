//! The arguments `swift build` gets on each call that builds the package: those after `--`, else
//! `MUTASTIC_BUILD_ARGS`, else mutastic.yaml's `build:` `args:`, as every edition takes its build
//! tool's. The first given is used whole, in place of the others. Only those typed after `--` are
//! repeated in the commands mutastic offers: one from the variable or the file applies by itself,
//! and may be a secret.

use std::collections::BTreeSet;
use std::hash::{BuildHasher as _, Hasher as _};
use std::path::Path;
use std::sync::OnceLock;

use mutastic_core::failure::{Code, Failure};
use sha2::{Digest, Sha256};

/// The variable, read when nothing was typed after `--`.
pub const VARIABLE: &str = "MUTASTIC_BUILD_ARGS";

/// Carries a gate's arguments to its count, a process of its own: never in a file.
pub const FOR_COUNT: &str = "MUTASTIC_GATE_COUNT_ARGS";

/// Between two arguments in [`FOR_COUNT`].
const SEPARATOR: char = '\u{1f}';

static TYPED: OnceLock<Vec<String>> = OnceLock::new();
static WORDS: OnceLock<Vec<String>> = OnceLock::new();

/// The line split at its first `--`: mutastic's own, and the build's, if there is one.
pub fn split_line(args: &[String]) -> (Vec<String>, Option<Vec<String>>) {
    match args.iter().position(|arg| arg == "--") {
        Some(at) => (args[..at].to_vec(), Some(args[at + 1..].to_vec())),
        None => (args.to_vec(), None),
    }
}

/// Keeps what was typed after `--`, for the whole process: one command runs in it.
pub fn typed(arguments: Vec<String>) {
    let _ = TYPED.set(arguments);
}

/// Settles what `swift build` gets, refusing what fights how mutastic drives it. `configured` is
/// the file's, each with where it's written.
pub fn settle(configured: Option<&[(String, String)]>) -> Result<(), Failure> {
    let words = chosen(TYPED.get().map(Vec::as_slice), variable(), configured)?;
    let _ = WORDS.set(words);
    Ok(())
}

/// The arguments, from the first of `typed`, `set` and `configured` given, each checked.
fn chosen(
    typed: Option<&[String]>,
    set: Option<String>,
    configured: Option<&[(String, String)]>,
) -> Result<Vec<String>, Failure> {
    if let Some(typed) = typed {
        check(typed).map_err(|(_, why)| Code::OptionValue.with(why))?;
        return Ok(typed.to_vec());
    }
    if let Some(set) = set {
        let words =
            split(&set).map_err(|why| Code::Environment.with(format!("{VARIABLE}: {why}")))?;
        check(&words).map_err(|(_, why)| Code::Environment.with(format!("{VARIABLE}: {why}")))?;
        return Ok(words);
    }
    let listed = configured.unwrap_or_default();
    let words: Vec<String> = listed.iter().map(|(word, _)| word.clone()).collect();
    check(&words).map_err(|(at, why)| {
        let from = listed.get(at).map_or("mutastic.yaml", |(_, from)| from);
        Code::Config.with(format!("{from}: {why}"))
    })?;
    Ok(words)
}

/// The variable, when it's set to something.
fn variable() -> Option<String> {
    std::env::var(VARIABLE)
        .ok()
        .filter(|set| !set.trim().is_empty())
}

/// What the gate's count was given by the `gate open` that started it.
pub fn from_gate() {
    let given = std::env::var(FOR_COUNT).unwrap_or_default();
    let words = if given.is_empty() {
        Vec::new()
    } else {
        given.split(SEPARATOR).map(str::to_owned).collect()
    };
    let _ = WORDS.set(words);
}

/// [`words`], as [`FOR_COUNT`] carries them.
pub fn for_count() -> String {
    words().join(&SEPARATOR.to_string())
}

/// What `swift build` gets.
pub fn words() -> &'static [String] {
    WORDS.get().map_or(&[], Vec::as_slice)
}

/// ` -- -Xswiftc -DPOSTGRES`, the end of each command mutastic offers: empty when nothing was
/// typed.
pub fn ending() -> String {
    TYPED
        .get()
        .map_or_else(String::new, |typed| ending_of(typed))
}

fn ending_of(words: &[String]) -> String {
    let quoted: String = words
        .iter()
        .map(|word| format!(" {}", shell(word)))
        .collect();
    format!(" --{quoted}")
}

/// `word` as a shell reads it back.
fn shell(word: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "_./:=,@%+-".contains(c);
    if !word.is_empty() && word.chars().all(plain) {
        word.to_owned()
    } else {
        format!("'{}'", word.replace('\'', "'\\''"))
    }
}

/// Each of mutastic's commands in `message`, on a line of its own, ending in what was typed.
pub fn with_ending(message: &str) -> String {
    let ending = ending();
    if ending.is_empty() {
        return message.to_owned();
    }
    ended(message, &ending)
}

/// Once: some are offered with it already.
fn ended(message: &str, ending: &str) -> String {
    let commands = [
        "run", "verify", "explain", "ignore", "next", "baseline", "gate", "mutants",
    ];
    message
        .split('\n')
        .map(|line| {
            let offered = line
                .strip_prefix("  mutastic ")
                .and_then(|rest| rest.split(' ').next())
                .is_some_and(|command| commands.contains(&command));
            if offered && !line.ends_with(ending) && !line.ends_with(" --help") {
                format!("{line}{ending}")
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// A variable's words: split at spaces, but not inside single or double quotes, which go. A
/// backslash is kept, and nothing is expanded.
pub fn split(text: &str) -> Result<Vec<String>, String> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut quote = None;
    for next in text.chars() {
        match quote {
            Some(open) if next == open => quote = None,
            Some(_) => word.get_or_insert_with(String::new).push(next),
            None if next == '\'' || next == '"' => {
                quote = Some(next);
                word.get_or_insert_with(String::new);
            }
            None if next.is_whitespace() => words.extend(word.take()),
            None => word.get_or_insert_with(String::new).push(next),
        }
    }
    if let Some(open) = quote {
        return Err(format!("a {open} isn't closed"));
    }
    words.extend(word);
    Ok(words)
}

const WHERE: &str = "mutastic chooses the package and where it's built, by what it's run on";
const TARGETS: &str = "mutastic builds every target and the tests";
const CONFIGURATION: &str = "mutastic runs the debug build's tests, from .build/debug";
const PLATFORM: &str = "mutastic runs the tests on this machine, built for it";
const OUTPUT: &str = "mutastic reads the build's output, which it changes";
const NO_BUILD: &str = "the build wouldn't make what mutastic runs";
const GIVEN: &str = "mutastic gives it already";
const COMMAND: &str = "mutastic chooses the swift command it runs";

/// SwiftPM's options that fight how mutastic drives `swift build`, by name without dashes.
const REFUSED: &[(&str, &str)] = &[
    ("package-path", WHERE),
    ("scratch-path", WHERE),
    ("build-path", WHERE),
    ("cache-path", WHERE),
    ("config-path", WHERE),
    ("security-path", WHERE),
    ("product", TARGETS),
    ("target", TARGETS),
    ("c", CONFIGURATION),
    ("configuration", CONFIGURATION),
    ("triple", PLATFORM),
    ("swift-sdk", PLATFORM),
    ("experimental-swift-sdk", PLATFORM),
    ("sdk", PLATFORM),
    ("arch", PLATFORM),
    ("toolchain", PLATFORM),
    ("q", OUTPUT),
    ("quiet", OUTPUT),
    ("color-diagnostics", OUTPUT),
    ("no-color-diagnostics", OUTPUT),
    ("show-bin-path", NO_BUILD),
    ("print-manifest-job-graph", NO_BUILD),
    ("print-pif-manifest-graph", NO_BUILD),
    ("h", NO_BUILD),
    ("help", NO_BUILD),
    ("version", NO_BUILD),
    ("build-tests", GIVEN),
];

/// Options whose value can be the word after them.
const WITH_VALUE: &[&str] = &[
    "Xswiftc",
    "Xcc",
    "Xcxx",
    "Xlinker",
    "Xbuild-tools-swiftc",
    "Xmanifest",
    "j",
    "jobs",
    "sanitize",
    "traits",
    "enable-trait",
    "disable-trait",
    "package-path",
    "scratch-path",
    "build-path",
    "cache-path",
    "config-path",
    "security-path",
    "product",
    "target",
    "c",
    "configuration",
    "triple",
    "swift-sdk",
    "experimental-swift-sdk",
    "sdk",
    "arch",
    "toolchain",
];

/// The first refused, where it is, and why, named without its value, which may be a secret.
fn check(words: &[String]) -> Result<(), (usize, String)> {
    let mut at = 0;
    while at < words.len() {
        let here = at;
        at += 1;
        let word = &words[here];
        let refuse = |name: &str, why: &str| {
            Err((
                here,
                format!("{name} can't be passed to swift build: {why}"),
            ))
        };
        let Some((name, given)) = option(word) else {
            // It may be the value of the option before it, so it's never said.
            return refuse("a word that isn't an option", COMMAND);
        };
        let dashes = if word.starts_with("--") { "--" } else { "-" };
        if let Some((_, why)) = REFUSED.iter().find(|(refused, _)| *refused == name) {
            return refuse(&format!("{dashes}{name}"), why);
        }
        if given.is_none() && WITH_VALUE.contains(&name.as_str()) {
            at += 1;
        }
    }
    Ok(())
}

/// An option's name and the value with it: `--jobs=4`, `-j4`. `None` for any other word. SwiftPM's
/// `-Xswiftc` and its kin are one dash and a whole name.
fn option(word: &str) -> Option<(String, Option<String>)> {
    if let Some(long) = word.strip_prefix("--").filter(|long| !long.is_empty()) {
        return Some(match long.split_once('=') {
            Some((name, value)) => (name.to_owned(), Some(value.to_owned())),
            None => (long.to_owned(), None),
        });
    }
    let short = word
        .strip_prefix('-')
        .filter(|short| !short.is_empty() && !short.starts_with('-'))?;
    if short.starts_with('X') {
        return Some((short.to_owned(), None));
    }
    let letter = short.chars().next()?.to_string();
    if ["j", "c"].contains(&letter.as_str()) && short.len() > 1 {
        return Some((letter, Some(short[1..].to_owned())));
    }
    Some((short.to_owned(), None))
}

/// What the build turns on that changes the code it compiles: each `-D` given to swiftc, and each
/// trait enabled, so a share is never put together with shares built with others. The sources'
/// hash is the same whatever is on. Empty when the arguments turn none on.
pub fn conditions() -> String {
    conditions_of(words())
}

fn conditions_of(words: &[String]) -> String {
    let mut on = BTreeSet::new();
    let mut after = words.iter().peekable();
    while let Some(word) = after.next() {
        let value = |prefix: &str| -> Option<String> {
            word.strip_prefix(prefix)
                .and_then(|rest| rest.strip_prefix('='))
                .map(str::to_owned)
        };
        match word.as_str() {
            "-Xswiftc" => {
                let define = after.next().and_then(|next| next.strip_prefix("-D"));
                on.extend(define.map(|define| format!("define:{define}")));
            }
            "--traits" | "--enable-trait" => {
                if let Some(next) = after.next() {
                    on.extend(next.split(',').map(|trait_| format!("trait:{trait_}")));
                }
            }
            _ => {
                if let Some(given) = value("--traits").or_else(|| value("--enable-trait")) {
                    on.extend(given.split(',').map(|trait_| format!("trait:{trait_}")));
                }
            }
        }
    }
    on.into_iter().collect::<Vec<_>>().join(",")
}

/// What stands for the arguments in a record, so a run with others is never the same code: empty
/// for none, so a record of a run without any is as it always was. An argument may be a short
/// secret, and a plain hash of one can be guessed: it's an HMAC, under a random key that stays in
/// `work`.
pub fn key(work: &Path) -> Result<String, Failure> {
    key_of(words(), work)
        .map_err(|error| mutastic_core::failure::disk(format!("{}: {error}", work.display())))
}

fn key_of(words: &[String], work: &Path) -> std::io::Result<String> {
    if words.is_empty() {
        return Ok(String::new());
    }
    let key = secret(work)?;
    let mut message = Vec::new();
    for word in words {
        message.extend_from_slice(word.as_bytes());
        message.push(0);
    }
    let padded = |pad: u8| -> Vec<u8> {
        let mut block = [pad; 64];
        for (byte, of_key) in block.iter_mut().zip(&key) {
            *byte ^= of_key;
        }
        block.to_vec()
    };
    let inner = Sha256::new()
        .chain_update(padded(0x36))
        .chain_update(&message)
        .finalize();
    let outer = Sha256::new()
        .chain_update(padded(0x5c))
        .chain_update(inner)
        .finalize();
    Ok(outer.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// The work directory's key, made the first time. Only its owner reads it.
fn secret(work: &Path) -> std::io::Result<Vec<u8>> {
    let file = work.join("build-args.key");
    if let Ok(kept) = std::fs::read(&file)
        && kept.len() == 32
    {
        return Ok(kept);
    }
    std::fs::create_dir_all(work)?;
    let key = random();
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    std::io::Write::write_all(&mut options.open(&file)?, &key)?;
    Ok(key)
}

/// 32 bytes from the system's randomness: `/dev/urandom`, and the keys std seeds its hash maps
/// with from it.
fn random() -> Vec<u8> {
    let mut hasher = Sha256::new();
    for turn in 0..4u64 {
        let mut seeded = std::collections::hash_map::RandomState::new().build_hasher();
        seeded.write_u64(turn);
        hasher.update(seeded.finish().to_le_bytes());
    }
    #[cfg(unix)]
    if let Ok(mut source) = std::fs::File::open("/dev/urandom") {
        let mut bytes = [0u8; 32];
        if std::io::Read::read_exact(&mut source, &mut bytes).is_ok() {
            hasher.update(bytes);
        }
    }
    hasher.finalize().to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        split(line).unwrap_or_default()
    }

    #[test]
    fn the_line_splits_at_its_first_double_dash() {
        let line = words("run . --threshold=70 -- -Xswiftc -DPOSTGRES -- x");
        let (own, build) = split_line(&line);
        assert_eq!(own, ["run", ".", "--threshold=70"]);
        assert_eq!(build, Some(words("-Xswiftc -DPOSTGRES -- x")));
        assert_eq!(split_line(&words("run .")).1, None);
    }

    #[test]
    fn what_is_typed_comes_before_the_variable_and_the_file() {
        let file = [("--jobs=2".to_owned(), "mutastic.yaml:3".to_owned())];
        let typed = words("-Xswiftc -DA");
        assert_eq!(
            chosen(Some(&typed), Some("--jobs=4".into()), Some(&file)).ok(),
            Some(typed.clone())
        );
        assert_eq!(
            chosen(
                None,
                Some("--jobs=4 '-Xswiftc' \"-DB C\"".into()),
                Some(&file)
            )
            .ok(),
            Some(words("--jobs=4 -Xswiftc '-DB C'"))
        );
        assert_eq!(
            chosen(None, None, Some(&file)).ok(),
            Some(words("--jobs=2"))
        );
        assert_eq!(chosen(None, None, None).ok(), Some(Vec::new()));
    }

    #[test]
    fn what_fights_how_mutastic_builds_is_refused_by_name_and_where() {
        for (line, named) in [
            ("-c release", "-c can't be passed to swift build"),
            ("--configuration=release", "--configuration can't"),
            ("--scratch-path /tmp/b", "--scratch-path can't"),
            ("--triple x86_64-unknown-linux-musl", "--triple can't"),
            ("--product Pricing", "--product can't"),
            ("-q", "-q can't"),
            ("--build-tests", "--build-tests can't"),
            ("release", "a word that isn't an option can't"),
        ] {
            let said = chosen(Some(&words(line)), None, None)
                .err()
                .map(|failure| failure.message)
                .unwrap_or_default();
            assert!(said.starts_with(named), "{line}: {said}");
        }
        let file = [
            ("--jobs=2".to_owned(), "mutastic.yaml:3".to_owned()),
            ("-c".to_owned(), "mutastic.yaml:4".to_owned()),
        ];
        let said = chosen(None, None, Some(&file))
            .err()
            .map(|failure| failure.message)
            .unwrap_or_default();
        assert!(said.starts_with("mutastic.yaml:4: -c can't"), "{said}");
        let said = chosen(None, Some("-c 'release".into()), None)
            .err()
            .map(|failure| failure.message)
            .unwrap_or_default();
        assert_eq!(said, "MUTASTIC_BUILD_ARGS: a ' isn't closed");
    }

    #[test]
    fn a_value_after_its_option_is_never_taken_for_a_command() {
        for line in [
            "-Xswiftc -DPOSTGRES",
            "-Xswiftc -warnings-as-errors -Xcc -DX",
            "-j 4 --jobs 2 -j4",
            "--traits Postgres,Redis --enable-trait=Metrics",
            "--sanitize address -v",
        ] {
            assert!(check(&words(line)).is_ok(), "{line}");
        }
    }

    #[test]
    fn a_share_names_the_defines_and_traits_its_build_turned_on() {
        assert_eq!(conditions_of(&words("-j 4 -v")), "");
        assert_eq!(
            conditions_of(&words(
                "-Xswiftc -DPOSTGRES --traits Redis,Metrics -Xswiftc -Onone --enable-trait=Tls"
            )),
            "define:POSTGRES,trait:Metrics,trait:Redis,trait:Tls"
        );
    }

    #[test]
    fn a_record_is_keyed_by_an_hmac_of_the_arguments_and_by_nothing_without_any() {
        let held = crate::scratch::Scratch::new("args").unwrap_or_else(|error| panic!("{error}"));
        let work = held.path().to_path_buf();
        let none = key_of(&[], &work).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(none, "");
        let one = key_of(&words("-Xswiftc -DA"), &work).unwrap_or_else(|error| panic!("{error}"));
        let again = key_of(&words("-Xswiftc -DA"), &work).unwrap_or_else(|error| panic!("{error}"));
        let other = key_of(&words("-Xswiftc -DB"), &work).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(one.len(), 64);
        assert_eq!(one, again);
        assert_ne!(one, other);
        assert!(!one.contains("-DA"));
    }

    #[test]
    fn a_command_offered_ends_in_what_was_typed_once() {
        let message = "the tests don't pass:\n  mutastic run . -- -Xswiftc -DA\n  mutastic \
                       verify m1 .\n  mutastic run --help";
        let ending = ending_of(&words("-Xswiftc -DA"));
        assert_eq!(ending, " -- -Xswiftc -DA");
        assert_eq!(
            ended(message, &ending),
            "the tests don't pass:\n  mutastic run . -- -Xswiftc -DA\n  mutastic verify m1 . -- \
             -Xswiftc -DA\n  mutastic run --help"
        );
        assert_eq!(
            ending_of(&words("-Xswiftc '-DA B'")),
            " -- -Xswiftc '-DA B'"
        );
    }
}
