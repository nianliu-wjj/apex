use super::*;

#[test]
fn capabilities_reflect_compiled_features_and_all_accessors() {
    let caps = PlatformCapabilities::detect();
    assert_eq!(
        caps.file_dialogs(),
        if cfg!(feature = "native-dialogs") {
            CapabilitySupport::Supported
        } else {
            CapabilitySupport::Degraded
        }
    );
    let shell = if cfg!(all(
        feature = "native-shell",
        any(target_os = "macos", target_os = "windows")
    )) {
        CapabilitySupport::Supported
    } else {
        CapabilitySupport::Degraded
    };
    assert_eq!(caps.native_menu(), shell);
    assert_eq!(caps.tray_icon(), shell);
    assert_eq!(caps.global_hotkeys(), shell);
    assert_eq!(caps.notifications(), CapabilitySupport::Supported);
    assert_eq!(caps.clipboard(), CapabilitySupport::Supported);
    assert_eq!(caps.accessibility(), CapabilitySupport::Supported);
}

#[cfg(all(
    feature = "native-shell",
    any(target_os = "macos", target_os = "windows")
))]
#[test]
fn native_hotkey_parser_recognizes_all_supported_keys_and_rejects_unknown_keys() {
    use global_hotkey::hotkey::Code;
    for (key, code) in [
        ("a", Code::KeyA),
        ("b", Code::KeyB),
        ("c", Code::KeyC),
        ("d", Code::KeyD),
        ("e", Code::KeyE),
        ("f", Code::KeyF),
        ("g", Code::KeyG),
        ("h", Code::KeyH),
        ("k", Code::KeyK),
        ("n", Code::KeyN),
        ("o", Code::KeyO),
        ("p", Code::KeyP),
        ("q", Code::KeyQ),
        ("r", Code::KeyR),
        ("s", Code::KeyS),
        ("t", Code::KeyT),
        ("w", Code::KeyW),
        ("space", Code::Space),
    ] {
        assert_eq!(
            parse_hotkey_code(&format!(" {} ", key.to_ascii_uppercase())),
            Some(code)
        );
    }
    assert_eq!(parse_hotkey_code("unknown"), None);
    assert_eq!(parse_hotkey_code(""), None);
}

#[test]
fn empty_native_shell_registry_and_invalid_hotkey_registration_are_observable() {
    let mut shell = NativeShell::new();
    assert!(shell.menus().is_empty());
    assert!(shell.trays().is_empty());
    assert!(shell.shortcuts().is_empty());
    assert!(shell.poll_actions().is_empty());
    let result = shell.register_shortcut(ShortcutSpec::new("invalid", "not-a-key"));
    if cfg!(all(
        feature = "native-shell",
        any(target_os = "macos", target_os = "windows")
    )) {
        assert!(result.is_err());
        assert!(shell.shortcuts().is_empty());
    } else {
        assert!(result.is_ok());
        assert_eq!(shell.shortcuts().len(), 1);
    }
}

#[cfg(not(feature = "native-dialogs"))]
#[test]
fn disabled_native_dialogs_return_explicit_unsupported_errors() {
    let mut native = NativeServices;
    let spec = FileDialogSpec::new("Dialog");
    assert!(matches!(
        native.pick_file(&spec),
        Err(ServiceError::Unsupported(_))
    ));
    assert!(matches!(
        native.save_file(&spec),
        Err(ServiceError::Unsupported(_))
    ));
    assert!(matches!(
        native.pick_folder(&spec),
        Err(ServiceError::Unsupported(_))
    ));
}
