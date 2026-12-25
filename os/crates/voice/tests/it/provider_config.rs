use pai_voice::config::ProviderConfig;
use serde_json::{Value, json};

use std::{
    fs::{self, DirBuilder, OpenOptions},
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt, symlink},
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

const MARKER: &str = "TEST-ONLY-PROVIDER-CONFIG-CREDENTIAL";
static NEXT: AtomicU64 = AtomicU64::new(0);
struct Private {
    root: PathBuf,
    config: PathBuf,
    credential: PathBuf,
}
impl Private {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "lamp-provider-config-{}-{}-{}",
            std::process::id(),
            pai_ipc::monotonic_ns(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        DirBuilder::new().mode(0o700).create(&root).unwrap();
        let fixture = Self {
            config: root.join("provider.json"),
            credential: root.join("credential"),
            root,
        };
        fixture.create(&fixture.credential, format!("{MARKER}\n").as_bytes());
        fixture.create(&fixture.config, b"{}");
        fixture
    }
    fn create(&self, path: &std::path::Path, bytes: &[u8]) {
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)
            .unwrap()
            .write_all(bytes)
            .unwrap();
    }
    fn value(&self) -> Value {
        json!({
            "endpoint": "wss://proxy.example/live",
            "model": "gemini-3.8-live",
            "voice": "Kore",
            "credential_file": self.credential,
        })
    }
    fn write(&self, value: &Value) {
        fs::write(&self.config, serde_json::to_vec(value).unwrap()).unwrap();
    }
}
impl Drop for Private {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// A field a newer build writes is read past and named once at start
/// (#1505, #1680); a known field with a bad value is still refused, and
/// says which file.
#[test]
fn a_field_from_a_newer_build_is_read_past_and_named() {
    let fixture = Private::new();
    let mut configuration = fixture.value();
    configuration["languageCode"] = json!("en-US");
    configuration["newer_field"] = json!({"nested": [1, 2]});
    fixture.write(&configuration);
    let config = ProviderConfig::load(&fixture.config).unwrap();
    assert_eq!(
        config.unread_line().unwrap(),
        format!(
            "{}: fields this build does not read, ignored: languageCode, newer_field",
            fixture.config.display()
        )
    );
    fixture.write(&fixture.value());
    assert_eq!(
        ProviderConfig::load(&fixture.config).unwrap().unread_line(),
        None
    );

    configuration["thinking_level"] = json!("low");
    fixture.write(&configuration);
    let error = ProviderConfig::load(&fixture.config).err().unwrap();
    assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    assert!(
        error.to_string().contains(fixture.config.to_str().unwrap()),
        "{error}"
    );
}

/// The file never holds a key: one written in it is refused by name, the
/// key itself never shown.
#[test]
fn a_key_written_in_the_provider_file_is_refused() {
    let fixture = Private::new();
    for field in ["api_key", "token", "relay_secret"] {
        let mut configuration = fixture.value();
        configuration[field] = json!(MARKER);
        fixture.write(&configuration);
        let error = ProviderConfig::load(&fixture.config).err().unwrap();
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput, "{field}");
        assert!(error.to_string().contains(field), "{error}");
        assert!(!error.to_string().contains(MARKER));
    }
}

/// A key pasted into an enum field is refused, and neither the error nor a
/// journal line quotes it (#2061): serde's kind and place only.
#[test]
fn a_key_pasted_into_an_enum_field_is_never_quoted() {
    let fixture = Private::new();
    for field in ["authentication", "resumption"] {
        let mut configuration = fixture.value();
        configuration[field] = json!("sk-test-PLANTED-0000");
        fixture.write(&configuration);
        let error = ProviderConfig::load(&fixture.config).err().unwrap();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData, "{field}");
        let shown = format!("{error} {error:?}");
        assert!(!shown.contains("PLANTED"), "{shown}");
        assert!(shown.contains(fixture.config.to_str().unwrap()), "{shown}");
        assert!(shown.contains(": Data at line "), "{shown}");
    }
}

#[test]
fn typed_load_rejects_malformed_levels_and_language_types() {
    let fixture = Private::new();
    for (field, value) in [
        ("thinking_level", json!("low")),
        ("thinking_level", json!("LOW ")),
        ("thinking_level", json!("THINKING_LEVEL_UNSPECIFIED")),
        ("thinking_level", json!(0)),
        ("thinking_level", json!({})),
        ("language_code", json!(["en-US"])),
        ("language_code", json!(true)),
        ("authentication", json!("unknown")),
    ] {
        let mut configuration = fixture.value();
        configuration[field] = value;
        fixture.write(&configuration);
        let error = ProviderConfig::load(&fixture.config).err().unwrap();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData, "{field}");
        assert!(!error.to_string().contains(MARKER));
    }
}

#[test]
fn configuration_must_be_private_bounded_regular_and_not_a_symlink() {
    let fixture = Private::new();
    fixture.write(&fixture.value());
    fs::set_permissions(&fixture.config, fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(
        ProviderConfig::load(&fixture.config).err().unwrap().kind(),
        io::ErrorKind::PermissionDenied
    );
    fs::set_permissions(&fixture.config, fs::Permissions::from_mode(0o600)).unwrap();
    fs::write(&fixture.config, vec![b' '; 16_385]).unwrap();
    assert_eq!(
        ProviderConfig::load(&fixture.config).err().unwrap().kind(),
        io::ErrorKind::PermissionDenied
    );
    assert!(ProviderConfig::load(&fixture.root).is_err());
    fixture.write(&fixture.value());
    let link = fixture.root.join("config-link");
    symlink(&fixture.config, &link).unwrap();
    assert!(ProviderConfig::load(&link).is_err());
    let mut relative = fixture.value();
    relative["credential_file"] = json!("credential");
    fixture.write(&relative);
    assert_eq!(
        ProviderConfig::load(&fixture.config).err().unwrap().kind(),
        io::ErrorKind::InvalidInput
    );
}
