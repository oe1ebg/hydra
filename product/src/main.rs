//! The hydra program: the rigpack command line with the read-only commands of the Hytera pack.

use std::process::ExitCode;

fn main() -> ExitCode {
    rigpack_cli::main(&hydra_cli::PRODUCT)
}
