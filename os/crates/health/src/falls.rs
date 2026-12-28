//! The programs that keep falling. systemd starts them again for as long as it takes
//! (`docs/keeper.md`, "Restart limits"), so between two falls such a program says that it is well.
//!
//! A part's reports coming from another process than before show a new start, and systemd tells one
//! after a fall from one that was asked for, as at an update ([`after_a_fall`]). A part that fell,
//! and fell again, keeps falling until its present run has outlived the longest of those between its
//! falls. How long it had run well before the first says nothing of that. No time is set for it.
use crate::parts::{one_line, relevel};
use pai_msgs::{Health, Level};
use std::{
    collections::BTreeMap,
    fs,
    path::Path,
    process::Command,
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant},
};

/// One part's run, as its reports show it.
#[derive(Debug)]
struct Run {
    /// The publisher of its newest report, and its process.
    boot: String,
    pid: u32,
    began: Instant,
    /// How long the run before took up to this one's start, while it isn't known yet whether it
    /// ended in a fall.
    before: Option<(Duration, Receiver<bool>)>,
    /// How often it has fallen, and the longest run between two falls, up to the next start; after the
    /// first fall alone, the run before it, which the present one outlives to be well again.
    fell: u64,
    longest: Duration,
}

impl Run {
    fn settle(&mut self) {
        let Some((took, fell)) = &self.before else {
            return;
        };
        match fell.try_recv() {
            // The run that ended in the first fall was a good one: it doesn't count from the second on.
            Ok(true) if self.fell < 2 => (self.fell, self.longest) = (self.fell + 1, *took),
            Ok(true) => (self.fell, self.longest) = (self.fell + 1, self.longest.max(*took)),
            Ok(false) | Err(mpsc::TryRecvError::Disconnected) => {
                (self.fell, self.longest) = (0, Duration::ZERO);
            }
            Err(mpsc::TryRecvError::Empty) => return,
        }
        self.before = None;
    }
}

/// Every part's run. Each is of a part `Parts` keeps, which bounds them.
#[derive(Debug, Default)]
pub struct Falls(BTreeMap<String, Run>);

impl Falls {
    /// A report of `name` came at `at` from the publisher `boot`. `process` is asked for that
    /// publisher's process only when it is another than before: a program may make a new one
    /// without falling, as the voice does. `fell` tells of a new process whether it was started
    /// after a fall.
    pub fn heard(
        &mut self,
        name: &str,
        boot: &str,
        at: Instant,
        process: impl FnOnce() -> Option<u32>,
        fell: impl FnOnce(u32) -> Receiver<bool>,
    ) {
        if let Some(run) = self.0.get_mut(name)
            && run.boot == boot
        {
            run.settle();
            if run.before.is_none() && at.saturating_duration_since(run.began) > run.longest {
                (run.fell, run.longest) = (0, Duration::ZERO);
            }
            return;
        }
        let Some(pid) = process() else {
            return;
        };
        let run = self.0.entry(name.to_owned()).or_insert_with(|| Run {
            boot: boot.to_owned(),
            pid,
            began: at,
            before: None,
            fell: 0,
            longest: Duration::ZERO,
        });
        if run.pid != pid {
            run.settle();
            run.before = Some((at.saturating_duration_since(run.began), fell(pid)));
            (run.pid, run.began) = (pid, at);
        }
        boot.clone_into(&mut run.boot);
    }

    /// `name` said that it is stopping: what comes next is no fall.
    pub fn stopped(&mut self, name: &str) {
        self.0.remove(name);
    }

    /// Say of each part that keeps falling that it does: `warn` at least, before what it said itself.
    pub fn mark(&mut self, health: &mut Health) {
        for item in &mut health.items {
            let Some(run) = self.0.get_mut(&item.name) else {
                continue;
            };
            run.settle();
            if run.fell < 2 {
                continue;
            }
            if item.level.rank() < Level::Warn.rank() {
                item.level = Level::Warn;
            }
            let said = std::mem::take(&mut item.message);
            let falls = format!("keeps falling, started again {} times", run.fell);
            item.message = if said.is_empty() {
                falls
            } else {
                one_line(&format!("{falls}; {said}"))
            };
        }
        relevel(health);
    }
}

/// Whether systemd started this process after a fall: its unit has been started again by itself
/// (`NRestarts`, which a start or a restart somebody asks for sets back to 0). Asked beside the
/// loop, so that a slow answer holds up no health. Off a lamp, where no unit runs it, no.
pub fn after_a_fall(proc: &Path, pid: u32) -> Receiver<bool> {
    let (tell, told) = mpsc::channel();
    let cgroup = proc.join(pid.to_string()).join("cgroup");
    thread::spawn(move || {
        let fell = || -> Option<bool> {
            let output = Command::new("systemctl")
                .args(["show", "--value", "-p", "NRestarts", "--"])
                .arg(unit(&fs::read_to_string(cgroup).ok()?)?)
                .output()
                .ok()?;
            let restarts: u64 = String::from_utf8(output.stdout).ok()?.trim().parse().ok()?;
            Some(restarts > 0)
        };
        let _ = tell.send(fell().unwrap_or(false));
    });
    told
}

/// The service a process runs in, from its `/proc/PID/cgroup`.
fn unit(cgroup: &str) -> Option<&str> {
    (cgroup.trim_end().rsplit('/')).find(|part| part.ends_with(".service"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::HealthItem;

    fn eyes(level: Level, message: &str) -> Health {
        Health {
            level,
            message: String::new(),
            items: vec![HealthItem {
                name: "eyes".into(),
                level,
                message: message.into(),
                age_ms: 0,
                work: None,
            }],
            missing: Vec::new(),
            quiet_ms: 0,
        }
    }

    fn after(fell: bool) -> Receiver<bool> {
        let (tell, told) = mpsc::channel();
        tell.send(fell).unwrap();
        told
    }

    fn told(falls: &mut Falls, level: Level, message: &str) -> (Level, String) {
        let mut health = eyes(level, message);
        falls.mark(&mut health);
        health.check().unwrap();
        (health.items[0].level, health.items[0].message.clone())
    }

    #[test]
    fn a_part_that_falls_again_is_named_until_it_outlives_its_falls() {
        let start = Instant::now();
        let at = |s: u64| start + Duration::from_secs(s);
        let mut falls = Falls::default();
        // Three seconds each time, then eight until the next start.
        falls.heard("eyes", "a", at(0), || Some(10), |_| after(true));
        falls.heard(
            "eyes",
            "a",
            at(3),
            || panic!("the same publisher"),
            |_| after(true),
        );
        falls.heard("eyes", "b", at(8), || Some(11), |_| after(true));
        assert_eq!(told(&mut falls, Level::Ok, ""), (Level::Ok, String::new()));
        falls.heard("eyes", "c", at(16), || Some(12), |_| after(true));
        let named = "keeps falling, started again 2 times";
        assert_eq!(told(&mut falls, Level::Ok, ""), (Level::Warn, named.into()));
        assert_eq!(
            told(&mut falls, Level::Error, "no camera"),
            (Level::Error, format!("{named}; no camera"))
        );
        falls.heard("eyes", "c", at(24), || None, |_| after(true));
        assert_eq!(told(&mut falls, Level::Ok, "").0, Level::Warn);
        falls.heard("eyes", "c", at(25), || None, |_| after(true));
        assert_eq!(told(&mut falls, Level::Ok, ""), (Level::Ok, String::new()));
    }

    #[test]
    fn the_service_is_read_from_the_process_s_cgroup() {
        let eyes = "0::/pai.slice/pai-parts.slice/pai-eyes.service\n";
        assert_eq!(unit(eyes), Some("pai-eyes.service"));
        assert_eq!(
            unit("0::/system.slice/pai-ears.service/inner\n"),
            Some("pai-ears.service")
        );
        assert_eq!(unit("0::/user.slice/session-1.scope\n"), None);
    }

    /// Reviewer 5's case: ten good hours, two falls three seconds apart, and well from then on.
    #[test]
    fn a_long_good_run_before_the_first_fall_does_not_count() {
        let start = Instant::now();
        let at = |s: u64| start + Duration::from_secs(s);
        let mut falls = Falls::default();
        falls.heard("eyes", "a", at(0), || Some(10), |_| after(true));
        falls.heard("eyes", "b", at(36_000), || Some(11), |_| after(true));
        falls.heard("eyes", "b", at(36_003), || None, |_| after(true));
        falls.heard("eyes", "c", at(36_008), || Some(12), |_| after(true));
        assert_eq!(told(&mut falls, Level::Ok, "").0, Level::Warn);
        falls.heard("eyes", "c", at(36_017), || None, |_| after(true));
        assert_eq!(told(&mut falls, Level::Ok, "").0, Level::Ok);
        // One fall in a while, and well for longer than before it: the next is a first one again.
        falls.heard("eyes", "d", at(80_000), || Some(13), |_| after(true));
        falls.heard("eyes", "d", at(130_000), || None, |_| after(true));
        falls.heard("eyes", "e", at(130_005), || Some(14), |_| after(true));
        assert_eq!(told(&mut falls, Level::Ok, "").0, Level::Ok);
    }

    #[test]
    fn a_stop_on_purpose_and_a_new_publisher_of_one_process_are_no_falls() {
        let now = Instant::now();
        let mut falls = Falls::default();
        for boot in ["a", "b", "a", "c"] {
            falls.heard("eyes", boot, now, || Some(10), |_| panic!("one process"));
        }
        assert_eq!(told(&mut falls, Level::Ok, "").0, Level::Ok);
        for pid in 11..14 {
            falls.stopped("eyes");
            falls.heard("eyes", &pid.to_string(), now, || Some(pid), |_| after(true));
        }
        assert_eq!(told(&mut falls, Level::Ok, "").0, Level::Ok);
        // An update starts it anew, and it says nothing as it stops.
        for pid in 14..18 {
            falls.heard(
                "eyes",
                &pid.to_string(),
                now,
                || Some(pid),
                |_| after(false),
            );
        }
        assert_eq!(told(&mut falls, Level::Ok, "").0, Level::Ok);
    }
}
