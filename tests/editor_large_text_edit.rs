//! Public disk-edit tests; compare edited bytes with a flat reference document.

use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::PathBuf;

use apex::editor::LargeTextEdit;

struct Fixture(PathBuf);

impl Fixture {
    fn new(case: &str, bytes: &[u8]) -> io::Result<Self> {
        let path =
            std::env::temp_dir().join(format!("apex-large-edit-{}-{case}", std::process::id()));
        let mut file = fs::File::create_new(&path)?;
        let source = Self(path);
        file.write_all(bytes)?;
        Ok(source)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[test]
fn preserves_unedited_bytes_and_rejects_split_codepoints() -> io::Result<()> {
    let original = b"\xef\xbb\xbf\xe7\x95\x8c\r\nbad\xff\n";
    let source = Fixture::new("formats", original)?;
    let mut edit = LargeTextEdit::open(&source.0)?;
    assert_eq!(edit.len_bytes(), original.len() as u64);
    assert!(!edit.is_empty());
    let mut bytes = [0xa5; 4];
    assert_eq!(edit.read_at(11, &mut bytes)?, 2);
    assert_eq!(bytes, [0xff, b'\n', 0xa5, 0xa5]);
    assert_eq!(edit.read_at(13, &mut bytes)?, 0);
    assert_eq!(edit.read_at(6, &mut [])?, 0);
    assert_eq!(
        edit.read_at(14, &mut []).err().map(|e| e.kind()),
        Some(ErrorKind::InvalidInput)
    );

    assert_eq!(
        edit.replace(4..6, "fail").err().map(|e| e.kind()),
        Some(ErrorKind::InvalidInput)
    );
    assert_eq!(
        edit.replace(3..5, "fail").err().map(|e| e.kind()),
        Some(ErrorKind::InvalidInput)
    );
    edit.replace(3..6, "🙂")?;
    assert_eq!(
        edit.replace(4..4, "fail").err().map(|e| e.kind()),
        Some(ErrorKind::InvalidInput)
    );
    let mut copy = Vec::new();
    edit.write_to(&mut copy)?;
    assert_eq!(copy, b"\xef\xbb\xbf\xf0\x9f\x99\x82\r\nbad\xff\n");
    assert_eq!(fs::read(&source.0)?, original);
    Ok(())
}

#[test]
fn subranges_track_current_coordinates_across_many_edits() -> io::Result<()> {
    let mut flat = "文\r\n👩‍💻-123abc\n".repeat(40);
    let source = Fixture::new("trace", flat.as_bytes())?;
    let mut edit = LargeTextEdit::open(&source.0)?;
    let mut random = 1234u64;
    for step in 0..257 {
        random = random.wrapping_mul(6364136223846793005).wrapping_add(1);
        let a = flat.floor_char_boundary((random >> 32) as usize % (flat.len() + 1));
        let b = flat.ceil_char_boundary((a + (random >> 15) as usize % 8).min(flat.len()));
        let insert = ["界a", "\r\n", "🦀", "", "y"][step % 5];
        edit.replace(a as u64..b as u64, insert)?;
        flat.replace_range(a..b, insert);
        assert_eq!(edit.len_bytes(), flat.len() as u64, "step {step}");
        let start = a.saturating_sub(5);
        let mut actual = [0; 25];
        let read = edit.read_at(start as u64, &mut actual)?;
        assert_eq!(
            &actual[..read],
            &flat.as_bytes()[start..(start + 25).min(flat.len())],
            "step {step}"
        );
        let mut copy = Vec::new();
        edit.write_to(&mut copy)?;
        assert_eq!(copy, flat.as_bytes(), "step {step}");
    }
    let end = edit.len_bytes();
    edit.replace(end..end, "tail")?;
    edit.replace(0..edit.len_bytes(), "")?;
    assert!(edit.is_empty());
    assert_eq!(edit.read_at(0, &mut [0; 1])?, 0);
    edit.replace(0..0, "new")?;
    let mut copy = Vec::new();
    edit.write_to(&mut copy)?;
    assert_eq!(copy, b"new");
    Ok(())
}

#[test]
fn short_source_or_writer_is_not_a_successful_export() -> io::Result<()> {
    let source = Fixture::new("short", b"abcdefg")?;
    let mut edit = LargeTextEdit::open(&source.0)?;
    edit.replace(1..2, "🙂")?;
    let mut small = [0; 2];
    assert_eq!(
        edit.write_to(&mut small.as_mut_slice())
            .err()
            .map(|e| e.kind()),
        Some(ErrorKind::WriteZero)
    );
    fs::OpenOptions::new()
        .write(true)
        .open(&source.0)?
        .set_len(4)?;
    assert_eq!(
        edit.read_at(5, &mut [0; 6]).err().map(|e| e.kind()),
        Some(ErrorKind::UnexpectedEof)
    );
    assert_eq!(
        edit.write_to(&mut io::sink()).err().map(|e| e.kind()),
        Some(ErrorKind::UnexpectedEof)
    );
    let before = edit.len_bytes();
    assert_eq!(
        edit.replace(7..7, "x").err().map(|e| e.kind()),
        Some(ErrorKind::UnexpectedEof)
    );
    assert_eq!(edit.len_bytes(), before);
    Ok(())
}

#[test]
fn bounded_utf8_windows_cross_pieces_without_replacement_or_normalization() -> io::Result<()> {
    let source = Fixture::new("utf8", "A界\r\nB".as_bytes())?;
    let mut edit = LargeTextEdit::open(&source.0)?;
    assert_eq!(edit.read_utf8_at(0, &mut [0; 3])?, "A");
    assert_eq!(edit.read_utf8_at(1, &mut [0; 2])?, "");
    assert_eq!(edit.read_utf8_at(1, &mut [0; 5])?, "界\r\n");
    edit.replace(6..7, "🦀")?;
    assert_eq!(edit.read_utf8_at(4, &mut [0; 5])?, "\r\n");
    assert_eq!(edit.read_utf8_at(4, &mut [0; 8])?, "\r\n🦀");
    assert_eq!(edit.read_utf8_at(edit.len_bytes(), &mut [0; 4])?, "");
    assert_eq!(edit.read_utf8_at(1, &mut [])?, "");
    assert_eq!(
        edit.read_utf8_at(2, &mut [0; 4])
            .err()
            .map(|error| error.kind()),
        Some(ErrorKind::InvalidData)
    );
    assert_eq!(
        edit.read_utf8_at(11, &mut [])
            .err()
            .map(|error| error.kind()),
        Some(ErrorKind::InvalidInput)
    );
    Ok(())
}

#[test]
fn utf8_windows_reject_malformed_bytes_and_an_incomplete_final_scalar() -> io::Result<()> {
    let broken = Fixture::new("utf8-error", b"a\xffb")?;
    let mut edit = LargeTextEdit::open(&broken.0)?;
    assert_eq!(edit.read_utf8_at(0, &mut [0; 1])?, "a");
    assert_eq!(
        edit.read_utf8_at(0, &mut [0; 2])
            .err()
            .map(|error| error.kind()),
        Some(ErrorKind::InvalidData)
    );
    let short = Fixture::new("utf8-eof", b"a\xf0\x9f")?;
    let mut edit = LargeTextEdit::open(&short.0)?;
    assert_eq!(edit.read_utf8_at(0, &mut [0; 2])?, "a");
    assert_eq!(
        edit.read_utf8_at(0, &mut [0; 8])
            .err()
            .map(|error| error.kind()),
        Some(ErrorKind::InvalidData)
    );
    Ok(())
}
