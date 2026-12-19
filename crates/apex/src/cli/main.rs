//! Thin binary entry point for the `apex` CLI (strictly <= 50 lines per Rust编码规范 §2.3.2).

use std::io::Write as _;

fn main() -> anyhow::Result<()> {
    let _ = apex::log::init_from_env();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let output = apex::cli::run_from_args(&args)?;
    if !output.is_empty() {
        let mut stdout = std::io::stdout().lock();
        let _ = writeln!(stdout, "{output}");
    }
    Ok(())
}
