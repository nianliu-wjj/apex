//! Every field formatter, record metadata, and redaction privacy contract.

extern crate apex as apex_base;
use apex_base::log::{Field, FieldValue, Level, Record, redact};

#[test]
fn fields_records_and_redaction_keep_expected_values() {
    let display = "display";
    let debug = vec![1, 2];
    for (value, expected) in [
        (FieldValue::Signed(-2), "-2"),
        (FieldValue::Unsigned(2), "2"),
        (FieldValue::Float(1.5), "1.5"),
        (FieldValue::Bool(true), "true"),
        (FieldValue::Str("text"), "text"),
        (FieldValue::Display(&display), "display"),
        (FieldValue::Debug(&debug), "[1, 2]"),
    ] {
        let field = Field::new("key", value);
        assert_eq!(field.key(), "key");
        assert_eq!(field.value().to_string(), expected);
        assert!(!format!("{value:?}").is_empty());
    }
    let fields = [Field::new("answer", FieldValue::Unsigned(42))];
    let record = Record::new(
        123,
        Level::Info,
        "apex.test",
        format_args!("message"),
        &fields,
        "parent>child",
        9,
        "test.rs",
        12,
    );
    assert_eq!(
        (
            record.timestamp_ms(),
            record.level(),
            record.target(),
            record.trace_id(),
            record.file(),
            record.line()
        ),
        (123, Level::Info, "apex.test", 9, "test.rs", 12)
    );
    assert_eq!(record.message().to_string(), "message");
    assert_eq!(record.fields().len(), 1);
    assert_eq!(record.span_path(), "parent>child");
    let secret = redact("secret中");
    assert_eq!(secret.byte_len(), 9);
    assert_eq!(secret.fingerprint(), redact("secret中").fingerprint());
    assert_ne!(secret.fingerprint(), redact("other").fingerprint());
    assert!(!secret.to_string().contains("secret"));
}
