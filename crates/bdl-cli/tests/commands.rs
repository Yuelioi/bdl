use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_bdl"))
        .env_remove("BDL_COOKIE")
        .env_remove("BDL_LANG")
        .env_remove("BDL_DIAGNOSTICS_DIR")
        .args(args)
        .output()
        .expect("CLI should start")
}

fn json_error(output: &Output, code: i32) -> serde_json::Value {
    assert_eq!(output.status.code(), Some(code));
    assert!(output.stdout.is_empty());
    let value: serde_json::Value = serde_json::from_slice(&output.stderr).expect("JSON stderr");
    assert_eq!(value["ok"], false);
    value
}

#[test]
fn invalid_arguments_have_json_errors_and_usage_exit_code() {
    let output = run(&["download", "BV1xx411c7mD", "--json"]);
    let error = json_error(&output, 2);
    assert!(error["error"].as_str().unwrap().contains("--output"));
    assert_eq!(error["problem"]["code"], "bdl.cli.missing_argument");
    assert_eq!(error["solution"]["matchedCode"], "bdl.cli.missing_argument");
}

#[test]
fn existing_shared_cooldown_reaches_json_without_a_new_http_attempt() {
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    let root = std::env::temp_dir().join(format!("bdl-guard-{}", uuid::Uuid::new_v4()));
    let dir = root.join("bdl");
    fs::create_dir(&root).unwrap();
    fs::create_dir(&dir).unwrap();
    let path = dir.join("cli-http.json");
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    let saved = serde_json::to_vec(&serde_json::json!({
        "window_started_ms": now, "requests": 3, "next_ms": 0, "blocked_until_ms": now + 90_000,
    }))
    .unwrap();
    fs::write(&path, &saved).unwrap();
    for input in ["BV1xx411c7mD", "https://b23.tv/localGuardFixture"] {
        let output = Command::new(env!("CARGO_BIN_EXE_bdl"))
            .env_remove("BDL_COOKIE")
            .env_remove("BDL_DIAGNOSTICS_DIR")
            .env("LOCALAPPDATA", &root)
            .env("XDG_STATE_HOME", &root)
            .args(["--json", "parse", input])
            .output()
            .unwrap();
        let error = json_error(&output, 1);
        assert_eq!(error["problem"]["code"], "bdl.parse.cooldown");
        let wait = error["problem"]["params"]["retryAfterSeconds"]
            .as_u64()
            .unwrap();
        assert!((1..=90).contains(&wait));
        assert_eq!(fs::read(&path).unwrap(), saved);
    }
    fs::remove_file(path.with_extension("lock")).unwrap();
    fs::remove_file(path).unwrap();
    fs::remove_dir(dir).unwrap();
    fs::remove_dir(root).unwrap();
}

#[test]
fn checkpoint_arguments_are_checked_across_the_subcommand_boundary() {
    let file = std::env::temp_dir().join(format!("bdl-{}.json", uuid::Uuid::new_v4()));
    std::fs::write(&file, b"{}").unwrap();
    let path = file.to_str().unwrap();
    // Both arrangements must reach the same (intentionally invalid)
    // checkpoint without attempting to resolve the input.
    for args in [
        ["--state", path, "parse", "fixture", "--resume", "--json"],
        ["--resume", "parse", "fixture", "--state", path, "--json"],
    ] {
        let error = json_error(&run(&args), 1);
        assert_eq!(error["problem"]["code"], "bdl.state.invalid_data");
    }
    for args in [
        [
            "--state",
            path,
            "parse",
            "fixture",
            "--with-streams",
            "--json",
        ],
        [
            "parse",
            "fixture",
            "--with-streams",
            "--state",
            path,
            "--json",
        ],
    ] {
        let error = json_error(&run(&args), 2);
        assert_eq!(error["problem"]["code"], "bdl.cli.arguments");
    }
    let missing = json_error(&run(&["parse", "fixture", "--resume", "--json"]), 2);
    assert_eq!(missing["problem"]["code"], "bdl.cli.missing_argument");
    assert!(
        missing["problem"]["params"]["arguments"][0]
            .as_str()
            .unwrap()
            .contains("--state")
    );
    assert_eq!(std::fs::read(&file).unwrap(), b"{}");
    std::fs::remove_file(file.with_extension("lock")).unwrap();
    std::fs::remove_file(file).unwrap();
}

#[test]
fn invalid_quality_fails_before_network_or_ffmpeg_lookup() {
    let output = run(&[
        "--json",
        "download",
        "BV1xx411c7mD",
        "--parts",
        "1",
        "-o",
        ".",
        "--quality",
        "invalid",
        "--ffmpeg",
        "missing-ffmpeg",
    ]);
    let error = json_error(&output, 1);
    assert!(!error["error"].as_str().unwrap().contains("ffmpeg"));
    assert_eq!(error["problem"]["code"], "bdl.input.quality");
}

#[test]
fn unbounded_download_and_all_without_checkpoint_fail_before_network() {
    for args in [
        vec!["download", "BV1xx411c7mD", "-o", ".", "--json"],
        vec!["download", "BV1xx411c7mD", "-o", ".", "--all", "--json"],
        vec!["parse", "BV1xx411c7mD", "--all", "--json"],
    ] {
        let error = json_error(&run(&args), 1);
        assert!(error["error"].as_str().unwrap().contains("--state"));
    }
    json_error(
        &run(&["parse", "BV1xx411c7mD", "--max-operations", "0", "--json"]),
        2,
    );
    json_error(
        &run(&["parse", "BV1xx411c7mD", "--interval-seconds", "0", "--json"]),
        2,
    );
}

#[test]
fn cookie_check_does_not_print_secrets() {
    for cookie in [
        "SESSDATA=fixture-secret",
        "SESSDATA=",
        "other=fixture-secret",
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_bdl"))
            .env("BDL_COOKIE", cookie)
            .args(["verify-cookie", "--json"])
            .output()
            .unwrap();
        assert!(!String::from_utf8_lossy(&output.stderr).contains("fixture-secret"));
        if cookie == "SESSDATA=fixture-secret" {
            assert!(output.status.success());
            let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
            assert_eq!(value, serde_json::json!({"valid": true}));
        } else {
            let report = json_error(&output, 1);
            assert_eq!(report["problem"]["code"], "bdl.account.cookie_invalid");
        }
    }
}

#[test]
fn missing_ffmpeg_is_a_structured_diagnostic() {
    let output = run(&["ffmpeg-check", "--ffmpeg", "missing-ffmpeg", "--json"]);
    assert!(output.status.success());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["available"], false);
}

#[test]
fn help_is_available_without_cookie_or_network() {
    let output = run(&["--help"]);
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("download"));
}

#[test]
fn fractional_interval_accepts_half_second_and_rejects_invalid_values() {
    let output = run(&["verify-cookie", "--interval-seconds", "0.5", "--json"]);
    assert_ne!(output.status.code(), Some(2));
    for value in ["0.49", "NaN", "inf", "121"] {
        json_error(
            &run(&["verify-cookie", "--interval-seconds", value, "--json"]),
            2,
        );
    }
}
