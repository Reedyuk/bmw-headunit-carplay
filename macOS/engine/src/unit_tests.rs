//! The Mac engine against a scripted head unit: a loopback SSH server that answers the installer's fixed commands from a small
//! virtual unit, and records everything it was asked. No hardware: it proves the command flow and what is never sent.
use crate::evo_ops::{apply, check, read_release, uninstall, CONN_LIB, DIR, HMI_BIN_PLAIN, HMI_VERSION, SCRIPT, STAGE};
use crate::nbt::Nbt;
use crate::unit_probe::{classify, PROBE};
use russh::server::{self, Auth, Msg, Server as _, Session};
use russh::{Channel, ChannelId};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::Write;
use std::sync::{Arc, Mutex};

const PASSWORD: &str = "secret";

#[derive(Default)]
struct Script {
    probe: String,
    cpa_on: bool,
    no_carplay: bool,
    aa_on: bool,
    status: String,
    uninstall: (u32, String),
    install: (u32, String),
    restart: u32,
    radxa: String,
    // what a Radxa says about itself to the setup's first question
    info: String,
    // the next command containing this text loses its connection, once
    drop: Option<String>,
    files: HashMap<String, Vec<u8>>,
    log: Vec<String>,
}

type Shared = Arc<Mutex<Script>>;

#[derive(Clone)]
struct Fake(Shared);

struct Session1 {
    shared: Shared,
    pending: HashMap<ChannelId, (String, Vec<u8>)>,
}

impl server::Server for Fake {
    type Handler = Session1;
    fn new_client(&mut self, _: Option<std::net::SocketAddr>) -> Session1 {
        Session1 { shared: self.0.clone(), pending: HashMap::new() }
    }
}

fn answer(s: &mut Script, cmd: &str, stdin: &[u8]) -> (u32, Vec<u8>) {
    let cmd = cmd.split_once("export PATH; ").map_or(cmd, |(_, c)| c).to_string();
    s.log.push(cmd.clone());
    let text = |t: &str| (0, t.as_bytes().to_vec());
    if cmd.starts_with("uname -sm") {
        return text(&s.info.clone());
    }
    if cmd.starts_with("command -v avahi-browse") {
        return text("HAVE\n");
    }
    if cmd.contains("== board") {
        return text(&s.radxa.clone());
    }
    if cmd == PROBE {
        return text(&s.probe.clone());
    }
    if let Some(path) = cmd.split_once("cat > ").and_then(|(_, r)| r.strip_suffix('\'')) {
        s.files.insert(path.to_string(), stdin.to_vec());
        return (0, Vec::new());
    }
    if let Some(path) = cmd.split_once("/bin/cat ").map(|(_, r)| r.split_whitespace().next().unwrap_or("")) {
        return s.files.get(path).map_or((1, Vec::new()), |d| (0, d.clone()));
    }
    if cmd.contains("CARPLAY_SW") {
        return text(if s.no_carplay { "" } else { "CARPLAY_SW\n" });
    }
    if cmd.contains("EVO_ZIPPED") {
        return text("");
    }
    if cmd.contains("walk()") {
        return text("/bin/start_screen.sh\n");
    }
    if cmd.contains("CPA_ON") {
        return text(if s.cpa_on { "CPA_ON\n" } else { "" });
    }
    if cmd.contains("AA_ON") {
        return text(if s.aa_on { "AA_ON\n" } else { "" });
    }
    if cmd.contains(SCRIPT) && cmd.contains("run.log") {
        let verb = cmd.split_once(&format!("{SCRIPT} ")).map_or("", |(_, r)| r.split(" >").next().unwrap_or(""));
        return match verb.split_whitespace().next().unwrap_or("") {
            "status" => text(&s.status.clone()),
            "uninstall" => (s.uninstall.0, s.uninstall.1.clone().into_bytes()),
            "install" => (s.install.0, s.install.1.clone().into_bytes()),
            "restart" => (s.restart, Vec::new()),
            _ => (127, Vec::new()),
        };
    }
    (0, Vec::new())
}

impl server::Handler for Session1 {
    type Error = russh::Error;

    async fn auth_password(&mut self, _: &str, password: &str) -> Result<Auth, Self::Error> {
        Ok(if password == PASSWORD { Auth::Accept } else { Auth::reject() })
    }

    async fn channel_open_session(&mut self, channel: Channel<Msg>, reply: server::ChannelOpenHandle, _: &mut Session) -> Result<(), Self::Error> {
        self.pending.insert(channel.id(), (String::new(), Vec::new()));
        reply.accept().await;
        Ok(())
    }

    async fn exec_request(&mut self, channel: ChannelId, data: &[u8], session: &mut Session) -> Result<(), Self::Error> {
        if let Some(p) = self.pending.get_mut(&channel) {
            p.0 = String::from_utf8_lossy(data).into_owned();
        }
        session.channel_success(channel)
    }

    async fn data(&mut self, channel: ChannelId, data: &[u8], _: &mut Session) -> Result<(), Self::Error> {
        if let Some(p) = self.pending.get_mut(&channel) {
            p.1.extend_from_slice(data);
        }
        Ok(())
    }

    async fn channel_eof(&mut self, channel: ChannelId, session: &mut Session) -> Result<(), Self::Error> {
        if let Some((cmd, stdin)) = self.pending.remove(&channel) {
            {
                let mut s = self.shared.lock().unwrap();
                if s.drop.as_ref().is_some_and(|d| cmd.contains(d.as_str())) {
                    s.log.push(cmd.clone());
                    s.drop = None;
                    session.close(channel)?;
                    return Ok(());
                }
            }
            let (code, out) = answer(&mut self.shared.lock().unwrap(), &cmd, &stdin);
            session.data(channel, out)?;
            session.exit_status_request(channel, code)?;
            session.eof(channel)?;
            session.close(channel)?;
        }
        Ok(())
    }
}

/// a scripted unit listening on loopback; returns its port
fn serve(script: Script) -> (u16, Shared, tokio::runtime::Runtime) {
    let shared: Shared = Arc::new(Mutex::new(script));
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let config = Arc::new(server::Config {
        keys: vec![russh::keys::PrivateKey::random(&mut rand::rng(), russh::keys::Algorithm::Ed25519).unwrap()],
        auth_rejection_time: std::time::Duration::from_millis(1),
        auth_rejection_time_initial: Some(std::time::Duration::ZERO),
        ..Default::default()
    });
    let listener = rt.block_on(tokio::net::TcpListener::bind(("127.0.0.1", 0))).unwrap();
    let port = listener.local_addr().unwrap().port();
    let mut fake = Fake(shared.clone());
    rt.spawn(async move {
        let _ = fake.run_on_socket(config, &listener).await;
    });
    (port, shared, rt)
}

fn release_zip() -> Vec<u8> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    for (name, data) in [
        (SCRIPT, "#!/bin/sh\necho installer".to_string()),
        ("plugin/CarPlayMenu.manifest", "m".into()),
        ("plugin/libcpreboot.so", "lib".into()),
        ("plugin/boot.sh", "b".into()),
    ] {
        z.start_file(format!("{DIR}/{name}"), opts).unwrap();
        z.write_all(data.as_bytes()).unwrap();
    }
    z.finish().unwrap().into_inner()
}

fn connect(port: u16) -> Nbt {
    Nbt::connect("127.0.0.1", port, "root", PASSWORD, "").unwrap()
}

fn unit() -> Script {
    let mut script = Script { probe: "S=QNX\nN=hu-omap\nEVO_ID5\nEVO_OMAP\n".into(), ..Default::default() };
    for (path, data) in [(HMI_VERSION, "001.002\n"), (HMI_BIN_PLAIN, "hmi"), (CONN_LIB, "conn"), ("/bin/start_screen.sh", "boot")] {
        script.files.insert(path.into(), data.as_bytes().to_vec());
    }
    script
}

fn wrote_anything(s: &Script) -> bool {
    s.log.iter().any(|c| c.contains("cat >") || c.contains("mkdir") || c.contains(SCRIPT) || c.contains("rm -rf"))
}

#[test]
fn a_wrong_password_is_refused() {
    let (port, _, _rt) = serve(unit());
    let err = Nbt::connect("127.0.0.1", port, "root", "nope", "").err().unwrap();
    assert!(err.starts_with("Login failed"), "{err}");
}

#[test]
fn identify_reads_only() {
    let (port, shared, _rt) = serve(unit());
    let nbt = connect(port);
    assert_eq!(classify(&nbt.read(PROBE).unwrap()).unwrap(), Some(String::new()));
    let s = shared.lock().unwrap();
    assert_eq!(s.log, vec![PROBE.to_string()]);
}

#[test]
fn check_stages_the_installer_reads_it_back_and_cleans_up() {
    let mut script = unit();
    script.status = "Plugin: installed\n".into();
    let (port, shared, _rt) = serve(script);
    let rel = read_release(&release_zip()).unwrap();
    check(&connect(port), "", &rel).unwrap();
    let s = shared.lock().unwrap();
    assert!(s.log.iter().any(|c| c.contains(&format!("{SCRIPT} status"))));
    assert_eq!(s.files.get(&format!("{STAGE}/{SCRIPT}")).map(Vec::as_slice), Some(rel.script.as_slice()), "the staged installer is the release's");
    assert!(s.log.last().unwrap().contains(&format!("rm -rf {STAGE}")), "the upload folder is removed at the end");
}

#[test]
fn check_without_a_status_is_an_error() {
    let (port, _, _rt) = serve(unit());
    let rel = read_release(&release_zip()).unwrap();
    assert!(check(&connect(port), "", &rel).is_err());
}

#[test]
fn uninstall_reports_removed_and_already_removed() {
    let mut script = unit();
    script.uninstall = (0, "SUCCESS: uninstall completed\n".into());
    let (port, _, _rt) = serve(script);
    let rel = read_release(&release_zip()).unwrap();
    assert!(uninstall(&connect(port), "", &rel).unwrap());

    let mut script = unit();
    script.uninstall = (0, "Already uninstalled\n".into());
    let (port, _, _rt) = serve(script);
    assert!(!uninstall(&connect(port), "", &rel).unwrap());

    let mut script = unit();
    script.uninstall = (1, "boom\n".into());
    let (port, _, _rt) = serve(script);
    assert!(uninstall(&connect(port), "", &rel).is_err());
}

#[test]
fn restart_and_failed_restart() {
    let (port, shared, _rt) = serve(unit());
    let rel = read_release(&release_zip()).unwrap();
    apply(&connect(port), "", "restart", &rel, std::path::Path::new("."), false).unwrap();
    assert!(shared.lock().unwrap().log.iter().any(|c| c.contains(&format!("{SCRIPT} restart"))));

    let mut script = unit();
    script.restart = 3;
    let (port, _, _rt) = serve(script);
    assert!(apply(&connect(port), "", "restart", &rel, std::path::Path::new("."), false).is_err());
}

#[test]
fn install_is_refused_while_android_auto_is_on_and_nothing_is_written() {
    let mut script = unit();
    script.aa_on = true;
    let (port, shared, _rt) = serve(script);
    let rel = read_release(&release_zip()).unwrap();
    let err = apply(&connect(port), "", "install", &rel, std::path::Path::new("."), false).unwrap_err();
    assert!(err.contains("Android Auto"), "{err}");
    assert!(!wrote_anything(&shared.lock().unwrap()));
}

#[test]
fn the_unit_action_refuses_a_foreign_package_before_writing_and_never_sends_the_password_in_a_command() {
    let (port, shared, _rt) = serve(unit());
    let dir = std::env::temp_dir().join(format!("studio-unit-test-{port}"));
    std::fs::create_dir_all(&dir).unwrap();
    let package = dir.join("package.zip");
    std::fs::write(&package, release_zip()).unwrap();
    let request = serde_json::json!({
        "host": "127.0.0.1", "port": port, "user": "root", "password": PASSWORD, "operation": "install",
        "package": package, "backupDir": dir,
    });
    let (code, error) = crate::unit::run(&request).unwrap_err();
    assert_eq!(code, 5);
    assert!(error.contains("not the official release"), "{error}");
    let s = shared.lock().unwrap();
    assert!(!wrote_anything(&s));
    assert!(s.log.iter().all(|c| !c.contains(PASSWORD)));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_bad_request_is_rejected_as_input() {
    let (code, _) = crate::unit::run(&serde_json::json!({"host": "", "operation": "install"})).unwrap_err();
    assert_eq!(code, 3);
    let (code, _) = crate::unit::run(&serde_json::json!({"host": "x", "operation": "format"})).unwrap_err();
    assert_eq!(code, 3);
}

fn temp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("studio-install-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn install_backs_up_first_then_stages_then_runs_the_installer_and_cleans_up() {
    let mut script = unit();
    script.install = (0, "SUCCESS: install completed\n".into());
    let (port, shared, _rt) = serve(script);
    let rel = read_release(&release_zip()).unwrap();
    let dir = temp("ok");
    apply(&connect(port), "", "install", &rel, &dir, false).unwrap();
    let backups: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().collect();
    assert_eq!(backups.len(), 1, "one backup zip in the chosen folder");
    let s = shared.lock().unwrap();
    let at = |needle: &str| s.log.iter().position(|c| c.contains(needle)).unwrap_or_else(|| panic!("no command with {needle}"));
    assert!(at("walk()") < at("mkdir -p"), "the backup is taken before anything is sent");
    assert!(at("mkdir -p") < at(&format!("{SCRIPT} install --payload")));
    assert!(s.log[at(&format!("{SCRIPT} install --payload"))].contains("--kind id5 --mode hud"), "an unlisted iDrive 5 gets the cluster and HUD mode only");
    assert!(s.log.last().unwrap().contains(&format!("rm -rf {STAGE}")));
    assert!(s.files.contains_key(&format!("{STAGE}/CarPlayMenu/boot.sh")));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_failed_installer_is_an_error_and_the_upload_is_removed() {
    let mut script = unit();
    script.install = (1, "ERROR: no space\n".into());
    let (port, shared, _rt) = serve(script);
    let rel = read_release(&release_zip()).unwrap();
    let dir = temp("fail");
    let err = apply(&connect(port), "", "install", &rel, &dir, false).unwrap_err();
    assert!(err.contains("no space") && err.contains("Nothing is half-done"), "{err}");
    assert!(shared.lock().unwrap().log.last().unwrap().contains(&format!("rm -rf {STAGE}")));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_unit_without_carplay_software_is_refused_before_anything_is_written() {
    let mut script = unit();
    script.no_carplay = true;
    let (port, shared, _rt) = serve(script);
    let rel = read_release(&release_zip()).unwrap();
    let dir = temp("nocp");
    assert!(apply(&connect(port), "", "install", &rel, &dir, false).is_err());
    // only its own upload folder is cleared on the way out
    let s = shared.lock().unwrap();
    assert!(s.files.keys().all(|p| !p.starts_with(STAGE)) && s.log.iter().all(|c| !c.contains("cat >") && !c.contains("mkdir") && !c.contains(SCRIPT)));
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    std::fs::remove_dir_all(dir).ok();
}

const HEALTHY: &str = "== board\nRadxa ZERO 3W\nup 2 hours\n== services\nnbt-gadget     active\nnbt-bridge     active\nbluetooth      active\navahi-daemon   active\nNetworkManager active\n== car Wi-Fi\nSSID=NBT-CarPlay\nPSK=(set, not shown)\nCHANNEL=36\n== USB to the NBT\nconfigured\n== Bluetooth\n\tName: BMW NBT\n== temperature\n48 C\n== setup log\nEXIT 0\n";

fn board(port: u16) -> Value {
    crate::radxa::board(&json!({"host": "127.0.0.1", "port": port, "password": PASSWORD})).unwrap()
}

#[test]
fn a_reachable_healthy_board_reports_all_good() {
    let (port, _, _rt) = serve(Script { radxa: HEALTHY.into(), ..Default::default() });
    let r = board(port);
    assert_eq!((r["healthy"].clone(), r["model"].clone(), r["ssid"].clone(), r["bluetoothName"].clone()), (json!(true), json!("Radxa ZERO 3W"), json!("NBT-CarPlay"), json!("BMW NBT")));
    assert!(r["services"].as_array().unwrap().iter().all(|s| s["active"] == true));
}

#[test]
fn an_unhealthy_bridge_lists_what_to_do() {
    let out = HEALTHY.replace("nbt-bridge     active", "nbt-bridge     failed").replace("48 C", "86 C");
    let (port, _, _rt) = serve(Script { radxa: out, ..Default::default() });
    let r = board(port);
    assert_eq!(r["healthy"], false);
    let todo = r["todo"].to_string();
    assert!(todo.contains("nbt-bridge is not running") && todo.contains("runs hot"), "{todo}");
}

#[test]
fn a_board_that_was_never_set_up_says_so() {
    let out = "== board\nRadxa ZERO 3W\n== services\n== car Wi-Fi\nnot set up\n== USB to the NBT\nnone\n";
    let (port, _, _rt) = serve(Script { radxa: out.into(), ..Default::default() });
    let r = board(port);
    assert_eq!((r["setUp"].clone(), r["healthy"].clone()), (json!(false), json!(false)));
}

#[test]
fn diagnostics_send_one_reading_script_and_change_nothing() {
    let (port, shared, _rt) = serve(Script { radxa: HEALTHY.into(), ..Default::default() });
    board(port);
    let s = shared.lock().unwrap();
    assert_eq!(s.log.len(), 1, "{:?}", s.log);
    for verb in ["cat >", "mkdir", "rm ", "reboot", "systemctl start", "systemctl restart", "systemctl stop", "apt", "tee ", "mv ", "chmod"] {
        assert!(!crate::radxa_diag::SCRIPT.contains(verb), "{verb}");
    }
    assert_eq!(s.log[0], crate::radxa_diag::sudo(PASSWORD, crate::radxa_diag::SCRIPT));
}

#[test]
fn the_login_password_never_reaches_the_result() {
    let out = format!("{HEALTHY}bridge log: login with {PASSWORD}\n");
    let (port, _, _rt) = serve(Script { radxa: out, ..Default::default() });
    let r = board(port).to_string();
    assert!(!r.contains(PASSWORD) && r.contains("(hidden)"));
}

#[test]
fn an_absent_board_and_a_wrong_password_are_reported_without_a_result() {
    let closed = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap().local_addr().unwrap().port();
    let err = crate::radxa::board(&json!({"host": "127.0.0.1", "port": closed, "password": "x"})).err().unwrap();
    assert!(err.1.contains("No connection"), "{}", err.1);
    let (port, _, _rt) = serve(Script { radxa: HEALTHY.into(), ..Default::default() });
    let err = crate::radxa::board(&json!({"host": "127.0.0.1", "port": port, "password": "wrong"})).err().unwrap();
    assert!(err.1.starts_with("Login failed"), "{}", err.1);
    assert_eq!(crate::radxa::board(&json!({})).err().unwrap().0, 3);
}

#[test]
fn a_prepared_card_is_read_without_its_secrets() {
    let ready = "no_fail\n# nbt-aa begin\nupdate_hostname BMW-CarPlay\nenable_service ssh\nconnect_wi-fi Home hunter2hunter2\n# nbt-aa end\nremove_packages x\n";
    let r = crate::radxa::card(&json!({"text": ready})).unwrap();
    assert_eq!((r["state"].clone(), r["ssid"].clone(), r["passwordSet"].clone()), (json!("ready"), json!("Home"), json!(true)));
    assert!(!r.to_string().contains("hunter2"));
    assert_eq!(crate::radxa::card(&json!({"text": "no_fail\nremove_packages x\n"})).unwrap()["state"], "blank");
    assert_eq!(crate::radxa::card(&json!({"text": "hello\n"})).unwrap()["state"], "incompatible");
    assert_eq!(crate::radxa::card(&json!({"text": null})).unwrap()["state"], "missing");
    assert_eq!(crate::radxa::card(&json!({})).err(), Some(3));
}

const ZERO3W: &str = "Linux aarch64\nRadxa ZERO 3W\nDebian GNU/Linux 12 (bookworm)\n";

fn setup_on(port: u16) -> Result<Value, (i32, String)> {
    crate::radxa::setup(&json!({"host": "127.0.0.1", "port": port, "password": PASSWORD}))
}

fn setup_log(s: &Script) -> Vec<&String> {
    s.log.iter().filter(|c| c.contains("nbt-finish") || c.contains("cat >")).collect()
}

#[test]
fn setup_copies_every_file_then_only_starts_the_finish_job() {
    let (port, shared, _rt) = serve(Script { info: ZERO3W.into(), ..Default::default() });
    let r = setup_on(port).unwrap();
    assert_eq!(r["started"], "confirmed");
    let s = shared.lock().unwrap();
    assert_eq!(s.log.iter().filter(|c| c.contains("cat >")).count(), 8);
    // the finish job is the last thing sent: what follows (setup, restart) is the board's own
    assert!(s.log.last().unwrap().contains("systemd-run --unit=nbt-finish"));
    assert!(r["log"].as_array().unwrap().iter().all(|l| !l.as_str().unwrap().contains(PASSWORD)));
}

#[test]
fn a_board_that_is_not_a_radxa_or_has_the_old_image_changes_nothing() {
    for (info, why) in [("Linux x86_64\n", "not a Radxa"), ("Linux aarch64\nRadxa ZERO 3W\nNO-NCM\n", "Wrong Radxa OS image")] {
        let (port, shared, _rt) = serve(Script { info: info.into(), ..Default::default() });
        let err = setup_on(port).err().unwrap();
        assert!(err.1.contains(why), "{err:?}");
        assert!(setup_log(&shared.lock().unwrap()).is_empty(), "{info}");
    }
}

#[test]
fn a_connection_lost_while_copying_is_an_error_and_a_retry_completes() {
    let (port, shared, _rt) = serve(Script { info: ZERO3W.into(), drop: Some("nbt-bridge.py".into()), ..Default::default() });
    let err = setup_on(port).err().unwrap();
    assert_eq!(err.0, 5);
    assert!(!shared.lock().unwrap().log.iter().any(|c| c.contains("nbt-finish")), "never started");
    assert_eq!(setup_on(port).unwrap()["started"], "confirmed");
}

#[test]
fn a_connection_lost_as_the_finish_job_starts_is_unconfirmed_not_an_error() {
    let (port, _, _rt) = serve(Script { info: ZERO3W.into(), drop: Some("nbt-finish".into()), ..Default::default() });
    let r = setup_on(port).unwrap();
    assert_eq!(r["started"], "unconfirmed");
    assert!(r["log"].as_array().unwrap().iter().any(|l| l.as_str().unwrap().contains("connection ended")));
}

#[test]
fn started_is_not_ready_the_next_reading_says_which() {
    for (log, setup, healthy) in [("nbt-setup: step 2\n", "unfinished", true), ("EXIT 0\n", "completed", true), ("nbt-setup: missing x\nEXIT 1\n", "failed 1", false), ("", "notStarted", true)] {
        let out = HEALTHY.replace("EXIT 0\n", log);
        let (port, _, _rt) = serve(Script { radxa: out, ..Default::default() });
        let r = board(port);
        assert_eq!((r["setup"].as_str().unwrap(), r["healthy"].as_bool().unwrap()), (setup, healthy), "{log}");
    }
    // a board that is still away (restarting) is an error, not a state
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    assert!(crate::radxa::board(&json!({"host": "127.0.0.1", "port": closed, "password": "x"})).is_err());
}
