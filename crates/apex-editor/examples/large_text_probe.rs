//! Release probe for the existing read-only large-file index (not an editor-readiness test).

use std::error::Error;
use std::io::{self, Read, Write};
use std::path::Path;
use std::time::Instant;

use apex_editor::LargeText;

fn main() -> Result<(), Box<dyn Error>> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or("expected one fixture path")?;
    let started = Instant::now();
    let mut text = LargeText::open(Path::new(&path))?;
    let indexed = started.elapsed();
    let lines = text.line_count();
    let first = text.read_line(0)?;
    let first_read = started.elapsed();
    let last = text.read_line(lines.saturating_sub(1))?;
    if !first.starts_with("apex-winc-first ") || !last.starts_with("apex-winc-tail ") {
        return Err("unexpected first or last fixture row".into());
    }
    let mut out = io::stdout().lock();
    writeln!(
        out,
        "{{\"lines\":{lines},\"index_ms\":{},\"first_read_ms\":{}}}",
        indexed.as_secs_f64() * 1000.0,
        first_read.as_secs_f64() * 1000.0,
    )?;
    out.flush()?;
    // Hold the index alive until the parent has read the native working-set counters.
    io::stdin().read_exact(&mut [0])?;
    drop(text);
    Ok(())
}
