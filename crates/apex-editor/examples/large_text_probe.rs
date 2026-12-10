//! Release probe for the existing read-only large-file index (not an editor-readiness test).

use std::error::Error;
use std::io::{self, Read, Write};
use std::path::Path;
use std::time::Instant;

use apex_editor::{LargeText, ProgressiveLargeText};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args_os().skip(1);
    let first = args.next().ok_or("expected a fixture path")?;
    if first == "--progressive" {
        let path = args.next().ok_or("expected a fixture path")?;
        return progressive(Path::new(&path));
    }
    let path = Path::new(&first);
    let started = Instant::now();
    let mut text = LargeText::open(path)?;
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

fn progressive(path: &Path) -> Result<(), Box<dyn Error>> {
    let started = Instant::now();
    let mut text = ProgressiveLargeText::open(path)?;
    let opened = started.elapsed();
    let page = text.read_lines(0, 32)?;
    let first_viewport = started.elapsed();
    if page.len() != 32
        || !page[0].starts_with("apex-winc-first ")
        || !page[31].starts_with("apex-winc-line ")
        || text.line_count().is_some()
    {
        return Err("unexpected first page or premature complete index".into());
    }
    let mut out = io::stdout().lock();
    writeln!(
        out,
        "{{\"rows\":{},\"open_ms\":{},\"first_viewport_ms\":{},\"indexed_bytes_before\":{}}}",
        page.len(),
        opened.as_secs_f64() * 1000.0,
        first_viewport.as_secs_f64() * 1000.0,
        text.indexed_bytes(),
    )?;
    out.flush()?;
    io::stdin().read_exact(&mut [0])?;
    drop(page);

    let started = Instant::now();
    text.advance_index(usize::MAX)?;
    let indexed = started.elapsed();
    let lines = text.line_count().ok_or("incomplete index")?;
    let last = text.read_lines(usize::try_from(lines - 1)?, 1)?;
    if !last[0].starts_with("apex-winc-tail ") {
        return Err("unexpected tail fixture row".into());
    }
    writeln!(
        out,
        "{{\"lines\":{lines},\"index_ms\":{},\"indexed_bytes_after\":{}}}",
        indexed.as_secs_f64() * 1000.0,
        text.indexed_bytes(),
    )?;
    out.flush()?;
    io::stdin().read_exact(&mut [0])?;
    drop(text);
    Ok(())
}
