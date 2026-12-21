//! A test executive: answers every call done and tells the test each line
//! it was sent, with a bus folder of the test's own. Used by
//! [`super::held_consent`] and [`super::spoken_to`]. It was the Policy's
//! test desk until the Policy's hold on the lamp's actions went.
use super::*;
use std::io::{BufRead, Write};

pub(super) struct Desk {
    home: crate::process::SessionDirectory,
    bus: std::path::PathBuf,
    pub(super) asked: std::sync::mpsc::Receiver<serde_json::Value>,
}

impl Desk {
    pub(super) fn new(tag: &str) -> Self {
        let home = crate::process::SessionDirectory::create().unwrap();
        let listener =
            std::os::unix::net::UnixListener::bind(home.path.join(crate::tools::CALL_SOCKET))
                .unwrap();
        let (told, asked) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let mut line = String::new();
                if std::io::BufReader::new(stream.try_clone().unwrap())
                    .read_line(&mut line)
                    .is_err()
                {
                    continue;
                }
                // Told before it answers, so a test that has the answer
                // finds what was asked already there.
                if told
                    .send(serde_json::from_str::<serde_json::Value>(&line).unwrap())
                    .is_err()
                {
                    return;
                }
                let _ = stream.write_all(b"{\"ok\":true,\"result\":{\"volume\":60}}\n");
            }
        });
        // Short: a socket's whole path must fit in 103 bytes.
        let bus = std::path::PathBuf::from(format!("/tmp/lph-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&bus);
        std::fs::create_dir_all(&bus).unwrap();
        Self { home, bus, asked }
    }

    pub(super) fn options(&self) -> Options {
        Options {
            reporting: Reporting::Typed,
            holding_answer: false,
            tools: crate::tools::Settings {
                decline: false,
                exec: Some(self.home.path.clone()),
                memory: None,
                clock: false,
                schedule_tools: true,
                ..Default::default()
            },
            attention: None,
            sounds_checked: false,
            name_in_passing_ignored: false,
            cut_in_told: false,
            scoped_session: false,
            wait_for_room: false,
            staff_note: false,
            desk_noticing: None,
            spoken_to: false,
            voices: None,
            catalog: None,
        }
    }

    /// The test's own bus.
    pub(super) fn bus(&self) -> std::path::PathBuf {
        self.bus.clone()
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.bus);
    }
}
