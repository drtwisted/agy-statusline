use std::process::ExitCode;

fn main() -> ExitCode {
    agy_statusline::cli::run_with_panic_guard()
}
