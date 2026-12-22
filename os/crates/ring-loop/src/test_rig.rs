//! What the ring's tests stand on.
use pai_msgs::{TouchEvent, TouchState};
use pai_turn_owner::BootId;
use std::{fs, io, io::Read, os::unix::fs::PermissionsExt, path::PathBuf};

pub fn new_boot() -> io::Result<BootId> {
    let mut bytes = [0u8; 16];
    fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    BootId::new(bytes).map_err(io::Error::other)
}

/// A private folder with a short path, gone with its value when empty.
pub struct SessionDirectory {
    pub path: PathBuf,
}

impl SessionDirectory {
    pub fn create() -> io::Result<Self> {
        let name: String = new_boot()?
            .bytes()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let path = PathBuf::from("/tmp").join(format!("pai-{name}"));
        fs::create_dir(&path)?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700))?;
        Ok(Self { path })
    }
}

impl Drop for SessionDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir(&self.path);
    }
}

/// Real head output from Controls' own recognizer (#711): the head settled,
/// then a hand on it from `touched_us` for 30 ms; the state and events the
/// touch runtime would publish at the end.
pub fn test_head_touch(clock_id: &str, touched_us: u64) -> (TouchState, Vec<TouchEvent>) {
    let config = pai_controls::touch::TouchConfig {
        enabled: true,
        head_pads: vec!["head-1".into()],
        ..pai_controls::touch::TouchConfig::default()
    };
    let mut engine = pai_controls::touch::TouchEngine::new(config, clock_id, "controls").unwrap();
    let mut events = Vec::new();
    let mut state = None;
    let mut at = touched_us - 600_000;
    for sequence in 1.. {
        if at > touched_us + 30_000 {
            break;
        }
        let sample = pai_controls::touch::GpioSample {
            stamp: pai_msgs::ClockStamp {
                clock_id: clock_id.into(),
                at_us: at,
                sequence,
            },
            session_id: "gpio".into(),
            primary: None,
            reset: None,
            head_pads: vec![pai_controls::input::Level {
                name: "head-1".into(),
                active: at > touched_us - 10_000,
            }],
        };
        engine.ingest_gpio(at, sample).unwrap();
        let output = engine.tick(at);
        events.extend(output.events);
        state = Some(output.state);
        at += 10_000;
    }
    (state.unwrap(), events)
}
