use std::io::Write;
use std::process::{Command, Stdio};

fn run(action: &str, data: &[u8]) -> serde_json::Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_studio-check"))
        .arg(action)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(data).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
#[cfg(target_os = "macos")]
fn reads_real_loopback_without_disclosing_addresses() {
    let result = run("link", b"lo0");
    assert_eq!(result["state"], "up");
    assert_eq!(result["ipv4"], true);
    assert!(!result.to_string().contains("127.0.0.1"));
}

#[test]
fn reads_actual_storage_report_and_rejects_unrelated_text() {
    let df = Command::new("/bin/df")
        .args(["-k", "/"])
        .output()
        .unwrap()
        .stdout;
    let available = std::str::from_utf8(&df)
        .unwrap()
        .lines()
        .nth(1)
        .unwrap()
        .split_whitespace()
        .nth(3)
        .unwrap();
    let result = run("inspect", &df);
    assert!(result["findings"][0].as_str().unwrap().contains(available));
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    zip.start_file("overview.txt", zip::write::SimpleFileOptions::default())
        .unwrap();
    zip.write_all(&df).unwrap();
    assert_eq!(run("inspect", &zip.finish().unwrap().into_inner()), result);
    assert_eq!(
        run("inspect", &std::fs::read("/etc/hosts").unwrap())["findings"],
        serde_json::json!([])
    );
}

#[test]
fn archive_preserves_controller_source_and_usb_error_precedence() {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, content) in [
        ("knob.log", "[MOST] opening 4.4\nlink=up"),
        ("status.txt", "link=down"),
        ("capture-2.log", "AA_STEP version exchange"),
        ("capture-1.log", "AA_STEP ready"),
        (
            "slog.txt",
            "Error on Control Transfer\nError on Control Transfer\nError on Control Transfer",
        ),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(content.as_bytes()).unwrap();
    }
    let result = run("inspect", &zip.finish().unwrap().into_inner());
    assert_eq!(
        result["findings"],
        serde_json::json!([
            "USB control transfer errors • 3",
            "Android Auto • USB transfer errors. Try a short data cable directly in the armrest USB port.",
            "iDrive • Controller link reported up"
        ])
    );
}

#[test]
fn imported_errors_use_windows_codes_without_echoing_details() {
    for (code, expected) in [
        ("E19", "ENET"),
        ("E28", "Do not restart"),
        ("E99", "support"),
        ("E777", "support"),
    ] {
        let log =
            format!("ERROR: sensitive-detail\nWHAT TO DO: sensitive-detail\nERROR CODE: {code}\n");
        let result = run("inspect", log.as_bytes());
        assert!(result["findings"][0].as_str().unwrap().contains(expected));
        assert!(!result.to_string().contains("sensitive-detail"));
    }
    let unknown = run("inspect", b"ERROR: sensitive-detail");
    assert!(unknown["findings"][0].as_str().unwrap().contains("support"));
}

#[test]
fn phone_symptoms_include_next_steps() {
    for (log, expected) in [
        ("AA_STEP TLS handshake", "date and time"),
        ("no CarPlay configuration", "Screen Time"),
        ("replug_required", "restart the phone"),
    ] {
        assert!(run("inspect", log.as_bytes())["findings"][0]
            .as_str()
            .unwrap()
            .contains(expected));
    }
}

#[test]
fn ambiguous_restart_code_and_certificate_guidance_stay_read_only() {
    for cause in ["No gateway answered", "The restart did not go through"] {
        let log = format!("ERROR: {cause}\nERROR CODE: E19");
        let result = run("inspect", log.as_bytes());
        assert!(result["findings"][0]
            .as_str()
            .unwrap()
            .contains("Gateway or restart"));
    }
    let result = run("inspect", b"acp: certificate 0 bytes").to_string();
    assert!(result.contains("Certificate read failed"));
    assert!(!result.contains("Install") && !result.contains("Reboot"));
}

#[test]
fn automation_exit_codes_are_stable_and_arguments_stay_private() {
    let code = |args: &[&str], input: &[u8]| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_studio-check"))
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let _ = child.stdin.take().unwrap().write_all(input);
        child.wait().unwrap().code()
    };
    assert_eq!(code(&[], b""), Some(2));
    assert_eq!(code(&["install"], b""), Some(2));
    assert_eq!(code(&["inspect"], b"plain text log"), Some(0));
    assert_eq!(code(&["inspect"], &[0xff, 0xfe]), Some(3));
    assert_eq!(code(&["inspect"], b"PKnot a zip"), Some(3));
    assert_eq!(code(&["link"], b"lo0"), Some(0));
    assert_eq!(code(&["link"], &[0xff]), Some(3));
}
