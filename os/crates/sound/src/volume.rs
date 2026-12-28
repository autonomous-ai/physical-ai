//! The speaker's volume (`volume/call`, `docs/volume.md`): [`pai_volume::service`] on a thread of its own and at the
//! ordinary scheduling, so that a slow mixer or disk never takes a turn from the sound.
use crate::log;
use pai_bus::Bus;
use pai_volume::{
    loud::Loud,
    service::{Place, run},
    sound::Mixer,
};
use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle, Thread},
    time::Duration,
};

/// What a run that failed waits before the next.
const AGAIN: Duration = Duration::from_secs(2);

/// Dropped, it is stopped and waited for.
pub struct Volume {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    /// Raises the speaker for a warning, on a thread of its own: the volume's may wait for a disk.
    raises: Option<(Loudness, JoinHandle<()>)>,
}

/// The speaker's own thread asks for the raise by this, and never waits for the mixer.
#[derive(Clone)]
pub struct Loudness {
    asked: Arc<Asked>,
    raises: Thread,
}

struct Asked {
    warns: AtomicBool,
    up: AtomicBool,
    stop: AtomicBool,
}

impl Loudness {
    /// Whether a warning is to sound now: whether the speaker is raised for it. Where the control can't be raised it is
    /// as good as raised, since the warning is said all the same.
    pub fn raised(&self, warns: bool) -> bool {
        if self.asked.warns.swap(warns, Ordering::AcqRel) != warns {
            self.raises.unpark();
        }
        self.asked.up.load(Ordering::Acquire)
    }
}

/// Raises `speaker` while a warning is to sound. What an earlier start left raised is put back before anything else sounds.
/// Where that can't be done it is tried again and again, and all else sounds meanwhile: too loud is better than silent.
fn raises<M: Mixer>(speaker: &Loud<M>, asked: &Asked) {
    if let Err(error) = ordinary() {
        log(&format!(
            "a warning's loudness keeps the sound's scheduling: {error}"
        ));
    }
    let mut still_up = false;
    while !asked.stop.load(Ordering::Acquire) {
        let warns = asked.warns.load(Ordering::Acquire);
        if warns == asked.up.load(Ordering::Acquire) && (warns || !still_up) {
            thread::park();
            continue;
        }
        let done = if warns {
            speaker.warns()
        } else {
            speaker.over()
        };
        match done {
            Err(error) if !warns => {
                if !std::mem::replace(&mut still_up, true) {
                    log(&format!("the volume isn't back after a warning: {error}"));
                }
                asked.up.store(false, Ordering::Release);
                thread::park_timeout(AGAIN);
                continue;
            }
            Err(error) => log(&format!("a warning is no louder than the volume: {error}")),
            Ok(()) => still_up = false,
        }
        asked.up.store(warns, Ordering::Release);
    }
    if let Err(error) = speaker.over() {
        log(&format!("the volume isn't back after a warning: {error}"));
    }
}

impl Volume {
    /// None on a robot whose unit names no control. Without a volume the lamp still speaks and hears.
    pub fn from_environment(bus: &Bus) -> Option<Self> {
        let place = Place::from_environment(bus.root().to_path_buf());
        place
            .and_then(|place| place.map(|place| Self::start(bus, place)).transpose())
            .unwrap_or_else(|error| {
                log(&format!("no volume: {error}"));
                None
            })
    }

    pub fn start(bus: &Bus, place: Place) -> io::Result<Self> {
        pai_ipc::robot_outcome::start(bus, pai_msgs::Actor::Voice, crate::serve::NAME)?;
        let speaker = place.speaker();
        let warning = |speaker: Loud<_>| {
            let asked = Arc::new(Asked {
                warns: AtomicBool::new(false),
                up: AtomicBool::new(true),
                stop: AtomicBool::new(false),
            });
            let told = asked.clone();
            let thread = thread::Builder::new()
                .name("sound-warning".into())
                .spawn(move || raises(&speaker, &told))?;
            let raises = thread.thread().clone();
            Ok::<_, io::Error>((Loudness { asked, raises }, thread))
        };
        let raises = speaker.clone().map(warning).transpose()?;
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let serves = move || {
            if let Err(error) = ordinary() {
                log(&format!("the volume keeps the sound's scheduling: {error}"));
            }
            while !stopped.load(Ordering::Acquire) {
                if let Err(error) = run(&place, speaker.clone(), &stopped) {
                    log(&format!("the volume begins again: {error}"));
                    thread::park_timeout(AGAIN);
                }
            }
        };
        let thread = thread::Builder::new()
            .name("sound-volume".into())
            .spawn(serves)?;
        Ok(Self {
            stop,
            thread: Some(thread),
            raises,
        })
    }

    /// None on a robot without a control: a warning is as loud there as all else.
    pub fn loudness(&self) -> Option<Loudness> {
        self.raises.as_ref().map(|(loudness, _)| loudness.clone())
    }
}

impl Drop for Volume {
    fn drop(&mut self) {
        if let Some((loudness, raised)) = self.raises.take() {
            loudness.asked.stop.store(true, Ordering::Release);
            loudness.raises.unpark();
            let _ = raised.join();
        }
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            thread.thread().unpark();
            let _ = thread.join();
        }
    }
}

/// Takes this thread from the unit's real-time scheduling to the ordinary one.
#[cfg(target_os = "linux")]
fn ordinary() -> io::Result<()> {
    use thread_priority::{
        NormalThreadSchedulePolicy, ThreadPriority, ThreadPriorityOsValue, ThreadSchedulePolicy,
        set_thread_priority_and_policy, thread_native_id,
    };
    let ordinary = ThreadSchedulePolicy::Normal(NormalThreadSchedulePolicy::Other);
    let nice = ThreadPriority::Os(ThreadPriorityOsValue::default());
    set_thread_priority_and_policy(thread_native_id(), nice, ordinary).map_err(io::Error::other)
}

/// Off Linux nothing is real-time.
#[cfg(not(target_os = "linux"))]
fn ordinary() -> io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_ipc::volume_call::{TYPE, VOLUME_CALL};

    /// It answers on `volume/call` from its own folder, and is gone once dropped.
    #[test]
    fn it_serves_the_volume_and_ends_with_the_program() {
        let root = std::env::temp_dir().join(format!("snd-{}-vol", std::process::id()));
        let kept = root.join("kept");
        std::fs::create_dir_all(&kept).unwrap();
        let bus = Bus::new(&root).unwrap();
        let place = Place {
            bus: root.clone(),
            mixer: None,
            kept: Some(kept),
        };
        let volume = Volume::start(&bus, place).unwrap();
        let began = std::time::Instant::now();
        let answers = || pai_volume::service::bind(&bus).is_err();
        while !answers() {
            assert!(
                began.elapsed() < Duration::from_secs(20),
                "{VOLUME_CALL} {TYPE}"
            );
            thread::sleep(Duration::from_millis(5));
        }
        drop(volume);
        assert!(!answers(), "nobody serves it any more");
        std::fs::remove_dir_all(root).unwrap();
    }

    /// A control that takes its time, and refuses while it is told to.
    #[derive(Clone)]
    struct Control(Arc<(std::sync::atomic::AtomicU8, AtomicBool)>);
    impl Mixer for Control {
        fn get(&mut self) -> io::Result<u8> {
            Ok(self.0.0.load(Ordering::SeqCst))
        }
        fn set(&mut self, level: u8) -> io::Result<()> {
            if self.0.1.load(Ordering::SeqCst) {
                return Err(io::Error::other("refused"));
            }
            self.0.0.store(level, Ordering::SeqCst);
            Ok(())
        }
    }

    /// The speaker isn't said to be as it was before it is. A control that refuses keeps nothing back, neither a warning nor
    /// what comes after it, and is asked again until it is down.
    #[test]
    fn the_speaker_is_down_before_all_else_sounds_and_a_control_that_refuses_silences_nothing() {
        let kept = std::env::temp_dir().join(format!("pai-sound-warning-{}", std::process::id()));
        std::fs::create_dir_all(&kept).unwrap();
        let control = Control(Arc::default());
        control.0.0.store(30, Ordering::SeqCst);
        let speaker = Loud::new(control.clone(), 100, Some(&kept));
        let asked = Arc::new(Asked {
            warns: AtomicBool::new(false),
            up: AtomicBool::new(true),
            stop: AtomicBool::new(false),
        });
        let told = asked.clone();
        let thread = thread::spawn(move || raises(&speaker, &told));
        let raises = thread.thread().clone();
        let loudness = Loudness { asked, raises };
        let until = |warns: bool| {
            let began = std::time::Instant::now();
            while loudness.raised(warns) != warns {
                assert!(began.elapsed() < Duration::from_secs(20), "{warns}");
                thread::sleep(Duration::from_millis(1));
            }
            control.0.0.load(Ordering::SeqCst)
        };
        assert_eq!(until(false), 30);
        assert_eq!(until(true), 100);
        control.0.1.store(true, Ordering::SeqCst);
        assert_eq!(until(false), 100, "what comes next is said all the same");
        assert_eq!(until(true), 100, "a warning meanwhile");
        assert_eq!(until(false), 100);
        control.0.1.store(false, Ordering::SeqCst);
        let began = std::time::Instant::now();
        while control.0.0.load(Ordering::SeqCst) != 30 {
            assert!(!loudness.raised(false));
            assert!(began.elapsed() < Duration::from_secs(20), "never put back");
            thread::sleep(Duration::from_millis(5));
        }
        control.0.1.store(true, Ordering::SeqCst);
        assert_eq!(until(true), 30, "said all the same");
        control.0.1.store(false, Ordering::SeqCst);
        assert_eq!(until(false), 30);
        loudness.asked.stop.store(true, Ordering::SeqCst);
        loudness.raises.unpark();
        thread.join().unwrap();
        std::fs::remove_dir_all(&kept).unwrap();
    }
}
