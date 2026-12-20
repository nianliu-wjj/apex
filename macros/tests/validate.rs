//! Integration tests for JSR 303-style `#[derive(Validate)]` including calendar rules.

use apex_macros::Validate;

#[derive(Validate, Debug)]
struct CreateUser {
    #[validate(not_null, not_empty)]
    name: Option<String>,
    #[validate(is_enum = ["user", "admin"])]
    role: String,
    #[validate(is_enum = [1, 2, 3])]
    level: u32,
    #[validate(is_number)]
    age: String,
    #[validate(date_format = "%Y-%m-%d")]
    birthday: String,
    #[validate(date_format = "%Y-%m-%dT%H:%M:%S")]
    created_at: String,
    #[validate(date_format = "%Y/%m/%d")]
    slash_date: String,
    #[validate(date_format = "%Y%m%d")]
    compact_date: String,
    #[validate(date_format = "%Y-%m-%d %H:%M:%S")]
    space_dt: String,
}

#[test]
fn valid_input_passes_all_rules_including_leap_day() {
    let ok = CreateUser {
        name: Some(String::from("Ada")),
        role: String::from("admin"),
        level: 2,
        age: String::from("36.5"),
        birthday: String::from("2024-02-29"),
        created_at: String::from("2026-12-03T23:59:59"),
        slash_date: String::from("2026/01/31"),
        compact_date: String::from("20261204"),
        space_dt: String::from("2026-12-03 00:00:00"),
    };
    assert!(ok.validate().is_ok());
}

#[test]
fn invalid_input_collects_every_violation_without_short_circuiting() {
    let bad = CreateUser {
        name: None,
        role: String::from("guest"),
        level: 9,
        age: String::from("NaN"),
        birthday: String::from("2025-02-29"),
        created_at: String::from("2026-12-03T24:00:00"),
        slash_date: String::from("2026/04/31"),
        compact_date: String::from("20261301"),
        space_dt: String::from("2026-12-03 12:60:00"),
    };

    let res = bad.validate();
    let Err(err) = res else {
        assert!(res.is_err());
        return;
    };

    assert!(!err.is_empty());
    assert_eq!(err.violations().len(), 9);
    assert_eq!(err.violations()[0].field(), "name");
    assert_eq!(err.violations()[0].rule(), "not_null");
    assert_eq!(err.violations()[1].field(), "role");
    assert_eq!(err.violations()[1].rule(), "is_enum");
    assert_eq!(err.violations()[2].field(), "level");
    assert_eq!(err.violations()[2].rule(), "is_enum");
    assert_eq!(err.violations()[3].field(), "age");
    assert_eq!(err.violations()[3].rule(), "is_number");
    assert_eq!(err.violations()[4].field(), "birthday");
    assert_eq!(err.violations()[4].rule(), "date_format");
    assert!(err.to_string().contains("birthday"));
}

#[test]
fn option_not_empty_triggers_only_when_some_and_empty() {
    #[derive(Validate)]
    struct Note {
        #[validate(not_empty)]
        title: Option<String>,
        #[validate(not_empty)]
        tags: Vec<String>,
    }

    let none_title = Note {
        title: None,
        tags: vec![String::from("rust")],
    };
    assert!(none_title.validate().is_ok());

    let empty_some = Note {
        title: Some(String::new()),
        tags: Vec::new(),
    };
    let res = empty_some.validate();
    let Err(err) = res else {
        assert!(res.is_err());
        return;
    };
    assert_eq!(err.violations().len(), 2);
}
