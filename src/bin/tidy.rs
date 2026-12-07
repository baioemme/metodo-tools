//! Comando `tidy`: vedi il README.

use std::process::ExitCode;

fn main() -> ExitCode {
    metodo_tools::main_with(metodo_tools::tidy::command)
}
