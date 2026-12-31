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
            "Android Auto • USB errors on the cable",
            "iDrive • Controller link reported up"
        ])
    );
}
