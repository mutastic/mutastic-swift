//! The Swift edition's commands, options, environment and exit codes, declared once, as the core
//! takes every edition's ([`Declaring`]): its parser accepts an option only as declared, and its
//! `--help` and the docs' reference are written from these. Only what the edition does is declared;
//! a command still being built says so when it's run.

use mutastic_core::commands::{CliOption, Command, Declaring, Entry, Kind};

use crate::run::edition::Swift;

const RUN: Command = Command {
    name: "run",
    page: "run",
    synopsis: "run [DIR] [OPTIONS]",
    summary: "Mutate the code and run its tests against each mutant",
    detail: "DIR is the SwiftPM package, here unless given. Every mutant goes into one build of \
             a copy of the package, behind a switch; the tests run once with none live, then once \
             with each. The run passes when the score reaches the threshold, and with --only when \
             each mutant it names is caught or skipped.",
    exits: "0 when the score reaches the threshold, 1 when it doesn't",
    takes_mutant_id: false,
    examples: &[
        "mutastic run",
        "mutastic run samples/pricing --threshold=70",
    ],
};

const VERIFY: Command = Command {
    name: "verify",
    page: "verify",
    synopsis: "verify ID[,ID…] [DIR]",
    summary: "Run some mutants by id, and say whether a test catches each now",
    detail: "The check that a test written for a mutant catches it: it runs only the mutants \
             named, and passes when every one is caught or skipped.",
    exits: "0 when every mutant named is caught or skipped, 1 when one isn't",
    takes_mutant_id: true,
    examples: &["mutastic verify m86f9a31d samples/pricing"],
};

const OPTIONS: &[CliOption] = &[
    CliOption {
        name: "threshold",
        value: "N",
        kind: Kind::Value,
        group: "Judging",
        choices: &[],
        help: "The score a run must reach, from 0 to 100; 80 unless set",
        commands: &["run"],
        environment: "",
        example: "--threshold=70",
    },
    CliOption {
        name: "only",
        value: "ID",
        kind: Kind::Value,
        group: "Choosing mutants",
        choices: &[],
        help: "Run one mutant, or several split by commas; the run passes when each is caught \
               or skipped",
        commands: &["run"],
        environment: "",
        example: "--only=m86f9a31d",
    },
    CliOption {
        name: "operators",
        value: "LIST",
        kind: Kind::Value,
        group: "Choosing mutants",
        choices: &[],
        help: "The operators to run, split by commas: a set (defaults, stronger, extended, all), \
               a namespace (stream) or an operator's id, each after `-` taken away; mutastic.yaml's, \
               or the defaults, unless set",
        commands: &["run"],
        environment: "",
        example: "--operators=stronger",
    },
    CliOption {
        name: "workers",
        value: "N",
        kind: Kind::Value,
        group: "Running",
        choices: &[],
        help: "How many mutants run side by side; half the cores, from 1 to 4, unless set",
        commands: &["run"],
        environment: "",
        example: "--workers=2",
    },
    CliOption {
        name: "format",
        value: "FORMAT",
        kind: Kind::Value,
        group: "Output",
        choices: &["full", "brief", "concise", "grouped", "agent", "jsonl"],
        help: "How the result is shown; full on a terminal, concise elsewhere, agent for coding \
               agents",
        commands: &["run"],
        environment: "MUTASTIC_FORMAT, MUTASTIC_AGENT",
        example: "--format=agent",
    },
    CliOption {
        name: "report",
        value: "KIND",
        kind: Kind::Value,
        group: "Output",
        choices: &["json", "html", "sarif", "none"],
        help: "The report files a full run writes to .build/mutastic, split by commas; json and \
               html unless set",
        commands: &["run"],
        environment: "",
        example: "--report=json,sarif",
    },
];

const ENVIRONMENT: &[Entry] = &[
    Entry {
        name: "MUTASTIC_FORMAT",
        meaning: "The format, as --format takes it, when --format isn't given",
        detail: "",
    },
    Entry {
        name: "MUTASTIC_AGENT",
        meaning: "Set by a coding agent: the agent format, unless a format is given",
        detail: "",
    },
    Entry {
        name: "MUTASTIC_SWIFT_SYNSITES",
        meaning: "The site finder to run, when it isn't beside mutastic",
        detail: "",
    },
];

const EXIT_CODES: &[Entry] = &[
    Entry {
        name: "0",
        meaning: "The run passed",
        detail: "",
    },
    Entry {
        name: "1",
        meaning: "The run failed: below the threshold, or a mutant named that isn't caught",
        detail: "",
    },
    Entry {
        name: "2",
        meaning: "mutastic couldn't run",
        detail: "",
    },
];

impl Declaring for Swift {
    const DOCS: &'static str = "https://docs.mutastic.io/swift/";
    const EXAMPLE_ID: &'static str = "m86f9a31d";
    const COMMANDS: &'static [Command] = &[RUN, VERIFY];
    const OPTIONS: &'static [CliOption] = OPTIONS;
    const ENVIRONMENT: &'static [Entry] = ENVIRONMENT;
    const EXIT_CODES: &'static [Entry] = EXIT_CODES;
    const RUNNERS: &'static [(&'static str, &'static str)] = &[];
    const WORDS: &'static [&'static str] = &[
        "run", "verify", "explain", "ignore", "next", "mutants", "gate", "baseline", "help",
    ];
    const EXAMPLES: &'static [&'static str] = &[
        "mutastic run",
        "mutastic run samples/pricing --threshold=70",
        "mutastic verify m86f9a31d samples/pricing",
    ];
    const PAGE_HEAD: &'static str = "The Swift edition's commands, written from their \
                                     declarations in `crates/mutastic-swift/src/commands.rs`.";
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The commands the edition runs, as the CLI dispatches them.
    const ALL: &[&str] = &["run", "verify"];

    #[test]
    fn every_option_is_on_a_declared_command() {
        for option in OPTIONS {
            for command in option.commands {
                assert!(ALL.contains(command), "--{} on {command}", option.name);
            }
        }
        let declared: Vec<&str> = Swift::COMMANDS.iter().map(|command| command.name).collect();
        assert_eq!(declared, ALL);
    }

    #[test]
    fn the_reference_is_written_from_the_declarations() {
        let page = mutastic_core::commands::markdown::<Swift>();
        assert!(page.contains("verify"), "{page}");
        assert!(page.contains("--threshold"), "{page}");
    }
}
