//! The Swift edition's command. The front door, `mutastic`, hands Swift projects to it.

use std::process::ExitCode;

fn main() -> ExitCode {
    mutastic_swift::cli::main()
}
