//! A program's own word that it runs, on `diagnostics`, for `pai-health`: one that ended or hangs
//! says nothing more, and shows there as gone.
use pai_bus::{Bus, Publisher};
use pai_msgs::Diagnostic;
use std::io;

/// How often it is said, as every program does.
const EVERY_US: u64 = 1_000_000;

/// Says one program's `ok` from its loop, never from a thread of its own, which would go on while
/// the loop hangs.
pub struct Well {
    name: &'static str,
    says: Publisher,
    said_us: Option<u64>,
}

impl Well {
    /// `name` on `bus`, the lamp's on the host's clock.
    pub fn on(bus: &Bus, name: &'static str) -> io::Result<Self> {
        Ok(Self {
            name,
            says: bus.publisher_declared(Diagnostic::TOPIC, &Diagnostic::declaration(), name)?,
            said_us: None,
        })
    }

    /// Once a turn of the loop: said when it is due.
    pub fn turn(&mut self) {
        let now = crate::monotonic_us();
        if self
            .said_us
            .is_none_or(|at| now.saturating_sub(at) >= EVERY_US)
        {
            let _ = self.says.publish_json(now, &Diagnostic::ok(self.name));
            self.said_us = Some(now);
        }
    }

    /// Stopped on purpose, which is no fault.
    pub fn stops(&mut self) {
        let _ = self
            .says
            .publish_json(crate::monotonic_us(), &Diagnostic::stopping(self.name));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn it_is_said_once_a_second_from_the_loop_and_its_stop_once() {
        let root = std::path::PathBuf::from(format!("/tmp/well-{}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let mut heard = bus
            .subscribe_typed(Diagnostic::TOPIC, "test", Diagnostic::TYPE)
            .unwrap();
        let mut well = Well::on(&bus, "act").unwrap();
        for _ in 0..100 {
            well.turn();
        }
        well.stops();
        let mut said = Vec::new();
        while let Some(message) = heard.recv(Duration::from_millis(100)).unwrap() {
            said.push(message.parse::<Diagnostic>().unwrap());
        }
        assert_eq!(said.len(), 2, "{said:?}");
        assert!(said.iter().all(|word| word.name == "act"));
        assert!(!said[0].is_stopping() && said[1].is_stopping());
        let _ = std::fs::remove_dir_all(&root);
    }
}
