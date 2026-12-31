//! The lamp's own side of a calibration: systemd, the body's tool, the app's line and the lamp's voice.
use super::{Body, Host, LOOSE, Way};
use pai_bus::Bus;
use pai_ipc::speak::{self, Ended, Line, Says};
use pai_msgs::Hand;
use serde_json::Value;
use std::{
    io::{self, BufRead, BufReader, Lines, Write},
    path::Path,
    process::{Child, ChildStdout, Command, Stdio},
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

const SYSTEMCTL: &str = "/usr/bin/systemctl";
const BODY: &str = "pai-body.service";
/// How this part names itself on the bus.
const SOURCE: &str = "setup";
/// The updater's lock may be held a moment longer: by its look for an update, or by the calibration before, which still
/// says its last words.
const LOCK_WAIT: Duration = Duration::from_secs(12);
/// How long a line may wait for its turn, and how long one takes at most: later than that it is about something else.
const WAITS: Duration = Duration::from_secs(12);
const TAKES: Duration = Duration::from_secs(25);

pub struct Lamp {
    began: Instant,
    /// The lamp's name, which its body goes by too.
    name: String,
    bus: Option<Bus>,
    lock: Option<pai_update::records::Lock>,
    tool: Option<(Child, Lines<BufReader<ChildStdout>>)>,
    mouth: Option<Mouth>,
}

impl Lamp {
    /// The lamp `name`. Without a bus it says nothing aloud, and a body that asks for a hand counts as up.
    pub fn named(name: String, bus: Option<Bus>) -> Self {
        Self {
            began: Instant::now(),
            name,
            bus,
            lock: None,
            tool: None,
            mouth: None,
        }
    }

    fn systemctl(&self, words: &[&str]) -> io::Result<()> {
        let ended = Command::new(SYSTEMCTL).args(words).status()?;
        match ended.success() {
            true => Ok(()),
            false => Err(io::Error::other(format!("systemctl {words:?}: {ended}"))),
        }
    }

    /// Whether the body says that it waits for a hand (`body/hand`).
    fn asks(&self) -> bool {
        let hand = self
            .bus
            .as_ref()
            .and_then(|bus| bus.latest(Hand::TOPIC).ok()?);
        hand.filter(|hand| !hand.expired)
            .and_then(|hand| hand.parse::<Hand>().ok())
            .is_some_and(|hand| hand.wanted)
    }
}

impl Host for Lamp {
    fn now(&self) -> Duration {
        self.began.elapsed()
    }

    fn sleep(&mut self, pause: Duration) {
        std::thread::sleep(pause);
    }

    fn hold_updates(&mut self) -> Result<(), String> {
        let records = pai_update::records::Records::new(pai_update::install::RECORDS.into());
        self.lock = Some(crate::shutdown::update_lock_within(&records, LOCK_WAIT)?);
        Ok(())
    }

    /// One that had given up is no failure any more: the servo port coming back starts such a one (`pai-body-port.service`).
    fn stop_body(&mut self) -> io::Result<()> {
        self.systemctl(&["stop", BODY])?;
        let _ = self.systemctl(&["reset-failed", BODY]);
        Ok(())
    }

    fn start_body(&mut self) -> io::Result<()> {
        self.systemctl(&["start", "--no-block", BODY])
    }

    fn body(&mut self) -> Body {
        let state = Command::new(SYSTEMCTL)
            .args(["show", "--property=ActiveState", "--value", BODY])
            .output()
            .map(|said| String::from_utf8_lossy(&said.stdout).trim().to_owned());
        match state.as_deref() {
            Ok("active") if self.asks() => Body::Asks,
            Ok("active") => Body::Up,
            Ok("failed") => Body::Failed,
            _ => Body::Starting,
        }
    }

    fn lay(&self) -> Option<[u16; 2]> {
        read_lay(Path::new(LOOSE))
    }

    fn keep_lay(&mut self, lay: Option<[u16; 2]>) -> io::Result<()> {
        write_lay(Path::new(LOOSE), lay)
    }

    /// As the body's user, on its device and under its lock: the port's owner refuses root. Its standard input is the
    /// app's own line.
    fn begin(&mut self, way: Way, lay: Option<[u16; 2]>) -> io::Result<()> {
        let mut tool = Command::new("/usr/bin/setpriv");
        tool.args(["--reuid=pai", "--regid=pai", "--groups=dialout", "--"])
            .args(["/opt/pai/body/current/pai-body-measure", "calibrate"])
            .args(["--device", "/dev/ttyACM0", "--unit-id", &self.name])
            .args(["--lock-directory", "/run/pai-locks/motor"])
            .args(["--lamp-env", "/etc/pai/body/lamp.env"]);
        if way == Way::ByHand {
            tool.arg("--by-hand");
        }
        if let Some([shoulder, elbow]) = lay {
            tool.args(["--lay", &format!("{shoulder},{elbow}")]);
        }
        let mut tool = tool.stdout(Stdio::piped()).spawn()?;
        let said = tool.stdout.take().ok_or(io::ErrorKind::BrokenPipe)?;
        self.tool = Some((tool, BufReader::new(said).lines()));
        Ok(())
    }

    fn line(&mut self) -> Option<String> {
        self.tool.as_mut()?.1.next()?.ok()
    }

    fn ended(&mut self) -> Option<i32> {
        self.tool.take()?.0.wait().ok()?.code()
    }

    fn tell(&mut self, line: &Value) {
        let mut out = io::stdout().lock();
        let _ = writeln!(out, "{line}").and_then(|()| out.flush());
    }

    fn say(&mut self, words: String) {
        if self.mouth.is_none() {
            self.mouth = self.bus.clone().map(Mouth::on);
        }
        if let Some(mouth) = &self.mouth {
            mouth.say(words);
        }
    }

    fn said(&mut self, within: Duration) {
        if let Some(mouth) = &self.mouth {
            mouth.said(within);
        }
    }

    fn language(&self) -> String {
        std::fs::read_to_string(crate::keys::LANGUAGE_FILE).unwrap_or_default()
    }
}

/// What `file` keeps: `SHOULDER,ELBOW`. One that can't be read as that is there all the same: nobody's arm lies at 0,0.
fn read_lay(file: &Path) -> Option<[u16; 2]> {
    let kept = match std::fs::read_to_string(file) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return None,
        kept => kept.unwrap_or_default(),
    };
    let lay = (kept.trim().split_once(','))
        .and_then(|(shoulder, elbow)| Some([shoulder.parse().ok()?, elbow.parse().ok()?]));
    Some(lay.unwrap_or_default())
}

fn write_lay(file: &Path, lay: Option<[u16; 2]>) -> io::Result<()> {
    match lay {
        Some([shoulder, elbow]) => std::fs::write(file, format!("{shoulder},{elbow}\n")),
        None => match std::fs::remove_file(file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        },
    }
}

/// The lamp's voice, one line after the other, the newest next: a step of a while ago needs no words any more. It says them
/// on a thread of its own, so nothing waits for it that doesn't ask to.
struct Mouth(Arc<(Mutex<Talk>, Condvar)>);

#[derive(Default)]
struct Talk {
    next: Option<String>,
    speaks: bool,
}

impl Mouth {
    fn on(bus: Bus) -> Self {
        let talk = Arc::new((Mutex::new(Talk::default()), Condvar::new()));
        let mouth = Self(talk.clone());
        std::thread::spawn(move || {
            loop {
                let mut held = talk
                    .1
                    .wait_while(locked(&talk.0), |talk| talk.next.is_none());
                let words = held.as_mut().ok().and_then(|talk| {
                    talk.speaks = true;
                    talk.next.take()
                });
                drop(held);
                let Some(words) = words else { return };
                let line = Line {
                    part: "arm",
                    says: Says::Words(&words),
                    waits: WAITS,
                    first: false,
                    voice: None,
                    only_if_here: false,
                };
                match speak::ask(&bus, SOURCE, &line, Instant::now() + WAITS + TAKES) {
                    Ok(ended) if ended.outcome == Ended::SPOKEN => {}
                    Ok(ended) => eprintln!("pai-setup: arm: a line wasn't said: {ended}"),
                    Err(error) => eprintln!("pai-setup: arm: the voice is not there: {error}"),
                }
                locked(&talk.0).speaks = false;
                talk.1.notify_all();
            }
        });
        mouth
    }

    fn say(&self, words: String) {
        let (talk, changed) = &*self.0;
        locked(talk).next = Some(words);
        changed.notify_all();
    }

    fn said(&self, within: Duration) {
        let (talk, changed) = &*self.0;
        let waits = |talk: &mut Talk| talk.speaks || talk.next.is_some();
        drop(changed.wait_timeout_while(locked(talk), within, waits));
    }
}

fn locked(talk: &Mutex<Talk>) -> MutexGuard<'_, Talk> {
    talk.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where the arm lay is kept until it is let go of. A file that says nothing still holds the body back, as it does by its
    /// being there.
    #[test]
    fn where_the_arm_lay_is_kept() {
        let folder = std::path::PathBuf::from(format!("/tmp/lsa-lay-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("loose");
        assert_eq!(read_lay(&file), None);
        write_lay(&file, None).unwrap();
        write_lay(&file, Some([1_057, 2_049])).unwrap();
        assert_eq!(read_lay(&file), Some([1_057, 2_049]));
        std::fs::write(&file, "").unwrap();
        assert_eq!(read_lay(&file), Some([0, 0]));
        write_lay(&file, None).unwrap();
        assert_eq!(read_lay(&file), None);
        assert!(write_lay(&folder.join("no/loose"), Some([1, 2])).is_err());
        let _ = std::fs::remove_dir_all(folder);
    }

    /// While it speaks, only the newest line waits. Asked to, it is waited for.
    #[test]
    fn the_newest_line_is_said_next() {
        let root = std::path::PathBuf::from(format!("/tmp/lsa-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let asked = speak::fake_act(&bus, "pai-setup-change@.service", |_| {
            std::thread::sleep(Duration::from_millis(300));
            Ended::SPOKEN
        });
        let mouth = Mouth::on(bus);
        mouth.say("one".into());
        std::thread::sleep(Duration::from_millis(150));
        mouth.say("two".into());
        mouth.say("three".into());
        mouth.said(Duration::from_secs(9));
        // The pretend `pai-act` hands an ask over just behind its end.
        let next = || asked.recv_timeout(Duration::from_millis(500)).ok();
        let said: Vec<_> = std::iter::from_fn(next)
            .map(|ask| ask.piece.unwrap().text)
            .collect();
        assert_eq!(said, ["one", "three"]);
        let _ = std::fs::remove_dir_all(root);
    }
}
