//! The hydra program: the rigpack command line with the read-only commands of the Hytera pack.

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    match hydra_cli::bare_call_help(
        &hydra_cli::PRODUCT,
        &args,
        &mut std::io::stdout(),
        &mut std::io::stderr().lock(),
    ) {
        Some(code) => ExitCode::from(code),
        None => rigpack_cli::main(&hydra_cli::PRODUCT),
    }
}
