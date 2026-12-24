//! The program itself: its health part `mind-model` follows the person's key folder, given,
//! made unusable and removed while it runs, with no restart and no line said.
use pai_msgs::{Diagnostic, Level};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn put(path: &Path, text: &str, mode: u32) {
    std::fs::write(path, text).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

#[test]
fn the_health_part_follows_the_persons_key() {
    let root = tempfile::tempdir().unwrap();
    let at = |name: &str| root.path().join(name);
    std::fs::create_dir(at("own")).unwrap();
    put(&at("key"), "k", 0o600);
    // Nothing listens there, and no line is said: no model is asked.
    let settings = serde_json::json!({
        "llm_base_url": "http://127.0.0.1:9/v1",
        "llm_model": "m",
        "llm_credential_file": at("key"),
    });
    put(&at("second.json"), &settings.to_string(), 0o600);
    let bus = pai_bus::Bus::new(at("bus")).unwrap();
    let mut reports = bus
        .subscribe_typed(Diagnostic::TOPIC, "test", Diagnostic::TYPE)
        .unwrap();
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let _mind = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-mind"))
            .env_clear()
            .arg("--bus-root")
            .arg(at("bus"))
            .args(["--listen", &port.to_string()])
            .arg("--second-config")
            .arg(at("second.json"))
            .args(["--no-thinking", "--own-keys"])
            .arg(at("own"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let mut until = |what: &str, wanted: &dyn Fn(&Diagnostic) -> bool| {
        let end = Instant::now() + Duration::from_secs(30);
        while Instant::now() < end {
            if let Some(message) = reports.recv(Duration::from_millis(50)).unwrap() {
                let report: Diagnostic = message.parse().unwrap();
                if report.name == pai_mind::own::HEALTH && wanted(&report) {
                    return;
                }
            }
        }
        panic!("never said: {what}");
    };
    until("no key at start", &Diagnostic::is_stopping);
    put(&at("own/openrouter.model"), "m", 0o600);
    put(&at("own/openrouter.key"), "k", 0o600);
    until("well", &|report| {
        report.level == Level::Ok && !report.is_stopping()
    });
    put(&at("own/openrouter.key"), "k2", 0o644);
    until("unread", &|report| {
        report.level == Level::Warn && report.message == pai_mind::own::UNREAD_WORDS
    });
    std::fs::remove_file(at("own/openrouter.key")).unwrap();
    until("removed", &Diagnostic::is_stopping);
}
