use super::*;

#[test]
fn every_command_parser_accepts_defaults_and_required_flags() -> Result<(), CliError> {
    let parse =
        |args: &[&str]| parse_args(&args.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>());
    for args in [&[][..], &["help"][..], &["-h"][..], &["--help"][..]] {
        assert_eq!(parse(args)?, Command::Help);
    }
    assert_eq!(
        parse(&["init", "demo"])?,
        Command::Init {
            name: "demo".into(),
            parent_dir: ".".into(),
            apex_path: None,
        }
    );
    assert!(matches!(
        parse(&["check", "--manifest-path", "Cargo.toml"])?,
        Command::Check {
            manifest_path: Some(_)
        }
    ));
    assert!(matches!(
        parse(&["build", "--release"])?,
        Command::Build {
            release: true,
            manifest_path: None
        }
    ));
    assert!(matches!(
        parse(&["dev", "--once"])?,
        Command::Dev { once: true, .. }
    ));
    assert!(
        matches!(parse(&["package", "--target", "darwin", "--name", "demo", "--bin", "demo.exe", "--out", "dist", "--lsui-element"] )?, Command::Package { target: TargetPlatform::MacOs, lsui_element: true, version, .. } if version == "0.1.0")
    );
    assert!(
        matches!(parse(&["sign", "--version", "1.0.0", "--file", "a", "--seed", "s", "--out", "m"] )?, Command::Sign { key_id, .. } if key_id == "release-key")
    );
    assert!(matches!(
        parse(&["verify", "--manifest", "m", "--file", "a", "--seed", "s"])?,
        Command::Verify { .. }
    ));
    assert!(matches!(
        parse(&[
            "update",
            "--current",
            "1.0.0",
            "--base",
            "b",
            "--target",
            "a",
            "--manifest",
            "m",
            "--seed",
            "s",
            "--out",
            "o"
        ])?,
        Command::Update { .. }
    ));
    assert_eq!(
        parse(&["docs"])?,
        Command::Docs {
            out_dir: "docs".into()
        }
    );
    assert_eq!(
        parse(&["bench", "--json"])?,
        Command::Bench {
            json: true,
            hello_bin: None,
            stress_nodes: None,
        }
    );
    for args in [
        &["unknown"][..],
        &["init"][..],
        &["package"][..],
        &["sign"][..],
        &["verify"][..],
        &["update"][..],
    ] {
        assert!(parse(args).is_err());
    }
    assert_eq!(find_flag(&["--out".into()], "--out"), None);
    Ok(())
}

#[test]
fn run_and_test_parse_own_flags_and_forward_arguments_after_separator() -> Result<(), CliError> {
    let parse =
        |args: &[&str]| parse_args(&args.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>());

    let run = parse(&[
        "run",
        "--release",
        "--bin",
        "apex-workbench",
        "--",
        "--gpu",
        "--target-fps",
        "165",
    ])?;
    match run {
        Command::Run {
            release,
            manifest_path,
            bin,
            program_args,
        } => {
            assert!(release);
            assert_eq!(manifest_path, None);
            assert_eq!(bin.as_deref(), Some("apex-workbench"));
            assert_eq!(program_args, ["--gpu", "--target-fps", "165"]);
        }
        other => {
            return Err(CliError::InvalidArgs(format!(
                "expected Run, got {other:?}"
            )));
        }
    }

    // 没有 `--` 时转发参数为空。
    match parse(&["run"])? {
        Command::Run {
            release,
            bin,
            program_args,
            ..
        } => {
            assert!(!release);
            assert_eq!(bin, None);
            assert!(program_args.is_empty());
        }
        other => {
            return Err(CliError::InvalidArgs(format!(
                "expected Run, got {other:?}"
            )));
        }
    }

    // 转发参数里的第二个 `--` 原样保留，不再切分。
    match parse(&["test", "--", "--nocapture", "--", "--ignored"])? {
        Command::Test { program_args, .. } => {
            assert_eq!(program_args, ["--nocapture", "--", "--ignored"]);
        }
        other => {
            return Err(CliError::InvalidArgs(format!(
                "expected Test, got {other:?}"
            )));
        }
    }
    Ok(())
}
