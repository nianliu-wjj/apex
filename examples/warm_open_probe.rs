//! 首屏优先打开的实测探针。
use std::io::Write;
use std::path::Path;
use std::time::Instant;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os().nth(1).ok_or("need path")?;
    let started = Instant::now();
    let mut text = apex::editor::LargeText::open_warm(Path::new(&path), 2)?;
    let opened = started.elapsed();
    let first = text.read_line(0)?;
    let ready = started.elapsed();
    let mut out = std::io::stdout().lock();
    writeln!(
        out,
        "{{\"open_ms\":{},\"first_line_ms\":{},\"indexed_bytes\":{},\"fully\":{}}}",
        opened.as_secs_f64() * 1000.0,
        ready.as_secs_f64() * 1000.0,
        text.indexed_bytes(),
        text.is_fully_indexed(),
    )?;
    out.flush()?;
    if !first.starts_with("apex-winc-first") {
        return Err("unexpected first row".into());
    }
    Ok(())
}
