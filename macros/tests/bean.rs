//! Integration tests for Bean, Constructors, Data, Getter, Setter, ToString, and Builder macros.

use apex_macros::{
    AllArgsConstructor, Bean, Builder, Constructors, Data, Getter, NoArgsConstructor, Setter,
    ToString as ApexToString,
};

#[derive(Data, Builder, Debug, PartialEq, Eq)]
struct User {
    id: u64,
    #[apex(rename = "display name")]
    name: String,
    #[apex(default)]
    active: bool,
    #[apex(skip)]
    #[apex(default)]
    secret: String,
}

#[derive(Getter, Setter, ApexToString, NoArgsConstructor, AllArgsConstructor, Debug, PartialEq)]
struct ServiceFlag {
    is_ready: bool,
    retries: u32,
}

#[derive(Bean, Constructors, Debug, PartialEq)]
struct Pair {
    left: i32,
    right: i32,
}

#[test]
fn data_and_builder_respect_skip_rename_and_default() {
    let mut default_user = User::new();
    assert_eq!(*default_user.id(), 0);
    assert_eq!(default_user.name(), "");
    assert!(!default_user.is_active());
    default_user.set_id(7);
    default_user.set_name(String::from("Grace"));
    default_user.set_active(true);
    assert_eq!(
        format!("{default_user}"),
        "User { id: 7, display name: Grace, active: true }"
    );

    let full = User::with_all(1, String::from("Ada"), true, String::from("top-secret"));
    assert_eq!(
        format!("{full}"),
        "User { id: 1, display name: Ada, active: true }"
    );
    assert!(!format!("{full}").contains("top-secret"));

    let built = User::builder().id(42).name(String::from("Linus")).build();
    assert_eq!(
        built,
        Ok(User {
            id: 42,
            name: String::from("Linus"),
            active: false,
            secret: String::new(),
        })
    );

    let missing_err = User::builder().build();
    let Err(err) = missing_err else {
        assert!(missing_err.is_err());
        return;
    };
    assert_eq!(err.missing(), &["id", "display name"]);
    assert!(err.to_string().contains("display name"));
}

#[test]
fn bool_getter_avoids_double_is_prefix_and_bean_combines_properly() {
    let mut flag = ServiceFlag::new();
    assert!(!flag.is_ready());
    flag.set_is_ready(true);
    flag.set_retries(3);
    assert!(flag.is_ready());
    assert_eq!(*flag.retries(), 3);
    assert_eq!(
        flag.to_string(),
        "ServiceFlag { is_ready: true, retries: 3 }"
    );

    let pair = Pair::with_all(10, 20);
    assert_eq!(*pair.left(), 10);
    assert_eq!(*pair.right(), 20);
    assert_eq!(pair.to_string(), "Pair { left: 10, right: 20 }");
}
