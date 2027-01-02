//! The speaker's volume (`volume/call`, `docs/volume.md`): [`pai_volume::service`] on a thread of its own and at the
//! ordinary scheduling, so that a slow mixer or disk never takes a turn from the sound.
use crate::log;
use pai_bus::Bus;
use pai_volume::service::{Place, run};
use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

/// What a run that failed waits before the next.
const AGAIN: Duration = Duration::from_secs(2);

/// Dropped, it is stopped and waited for.
pub struct Volume {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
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
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let serves = move || {
            if let Err(error) = ordinary() {
                log(&format!("the volume keeps the sound's scheduling: {error}"));
            }
            while !stopped.load(Ordering::Acquire) {
                if let Err(error) = run(&place, &stopped) {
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
        })
    }
}

impl Drop for Volume {
    fn drop(&mut self) {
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
}
