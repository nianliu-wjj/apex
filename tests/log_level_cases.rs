//! Severity labels and ANSI output remain correct for every level and output format.

extern crate apex as apex_base;
use apex_base::log::{Config, Format, Level, Record, format_record};

#[test]
fn every_level_formats_with_its_terminal_color_and_plain_label() {
    for (level, label, color) in [
        (Level::Off, "OFF", ""),
        (Level::Error, "ERROR", "\x1b[31m"),
        (Level::Warn, "WARN", "\x1b[33m"),
        (Level::Info, "INFO", "\x1b[32m"),
        (Level::Debug, "DEBUG", "\x1b[36m"),
        (Level::Trace, "TRACE", "\x1b[90m"),
    ] {
        let record = Record::new(
            0,
            level,
            "level-test",
            format_args!("message"),
            &[],
            "",
            0,
            "test.rs",
            1,
        );
        let config = Config::new().with_template("{l}|{m}");
        assert_eq!(
            format_record(&config.clone().with_color(true), &record),
            format!("{color}{label}\x1b[0m|message")
        );
        assert_eq!(
            format_record(&config.clone().with_color(false), &record),
            format!("{label}|message")
        );
        let json = format_record(&config.with_color(true).with_format(Format::Json), &record);
        assert!(json.contains(&format!("\"level\":\"{label}\"")));
        assert!(!json.contains('\x1b'));
    }
}
