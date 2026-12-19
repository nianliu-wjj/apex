//! Release probe for the disk text kernel (not an editor-window readiness test).

use std::error::Error;
use std::io::{self, Read, Write};
use std::path::Path;
use std::time::Instant;

use apex::editor::{LargeText, LargeTextEdit, ProgressiveLargeText};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args_os().skip(1);
    let first = args.next().ok_or("expected a fixture path")?;
    if first == "--progressive" || first == "--edit" {
        let path = args.next().ok_or("expected a fixture path")?;
        let path = Path::new(&path);
        return if first == "--edit" {
            edit(path)
        } else {
            progressive(path)
        };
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

fn edit(path: &Path) -> Result<(), Box<dyn Error>> {
    const FIRST: &[u8] = b"apex-winc-first ";
    const INSERT: &str = "界🦀 ";

    let started = Instant::now();
    let mut text = LargeTextEdit::open(path)?;
    let source_bytes = text.len_bytes();
    let opened = started.elapsed();
    let mut page = [0; 4096];
    let window_bytes = text.read_at(0, &mut page)?;
    let complete_rows = memchr::memchr_iter(b'\n', &page[..window_bytes]).count();
    if complete_rows < 32 || !page.starts_with(FIRST) {
        return Err("unexpected bounded first page".into());
    }
    let viewport = started.elapsed();

    let at = FIRST.len();
    let after = at + INSERT.len();
    text.replace(at as u64..at as u64, INSERT)?;
    let mut prefix = [0; 32];
    if text.read_at(0, &mut prefix)? != prefix.len()
        || &prefix[..at] != FIRST
        || &prefix[at..after] != INSERT.as_bytes()
        || prefix[after..] != page[at..prefix.len() - INSERT.len()]
    {
        return Err("unexpected first edited window".into());
    }
    let edited = started.elapsed();

    let edited_bytes = text.len_bytes();
    let mut tail = [0; 128];
    let tail_at = edited_bytes.saturating_sub(tail.len() as u64);
    if edited_bytes != source_bytes + INSERT.len() as u64
        || text.read_at(tail_at, &mut tail)? != tail.len()
        || memchr::memmem::find(&tail, b"apex-winc-tail ").is_none()
    {
        return Err("unexpected length or tail after insertion".into());
    }

    let mut out = io::stdout().lock();
    writeln!(
        out,
        "{{\"source_bytes\":{source_bytes},\"edited_bytes\":{edited_bytes},\"window_bytes\":{window_bytes},\"complete_rows\":{complete_rows},\"open_ms\":{},\"first_viewport_ms\":{},\"first_edit_ms\":{}}}",
        opened.as_secs_f64() * 1000.0,
        viewport.as_secs_f64() * 1000.0,
        edited.as_secs_f64() * 1000.0,
    )?;
    out.flush()?;
    io::stdin().read_exact(&mut [0])?;
    drop(text);
    Ok(())
}
