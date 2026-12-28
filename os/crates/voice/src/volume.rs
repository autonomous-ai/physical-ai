//! The speaker's volume, beside the voice: [`pai_volume::service`] on a thread of its own, at the
//! ordinary scheduling, so a slow mixer or disk never takes a turn from the sound. A run that ends
//! in an error is said and begun again; the voice goes on meanwhile.
use pai_volume::service::{Place, run};
use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
    time::Duration,
};

/// What a run that failed waits before the next, as its unit's restart did.
const AGAIN: Duration = Duration::from_secs(2);

/// The thread; dropped, it is stopped and waited for.
pub struct Volume {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Volume {
    /// Started from the voice's environment; none on a robot whose unit names no control.
    pub fn from_environment() -> Option<Self> {
        let bus = pai_bus::Bus::from_environment().ok()?;
        match Place::from_environment(bus.root().to_path_buf()) {
            Ok(place) => Self::on(&bus, place?),
            Err(error) => Err(error),
        }
        .inspect_err(|error| eprintln!("pai-voice: no volume: {error}"))
        .ok()
    }

    fn on(bus: &pai_bus::Bus, place: Place) -> io::Result<Self> {
        pai_ipc::robot_outcome::start(bus, pai_msgs::Actor::Voice, crate::bus_out::SOURCE)?;
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let thread = std::thread::Builder::new()
            .name("voice-volume".into())
            .spawn(move || {
                let ordinary = pai_voice_processes::Scheduling::Ordinary;
                if let Err(error) = crate::worker_scheduling::take(ordinary) {
                    eprintln!("pai-voice: the volume keeps the voice's scheduling: {error}");
                }
                while !stopped.load(Ordering::Acquire) {
                    if let Err(error) = run(&place, place.speaker(), &stopped) {
                        eprintln!("pai-voice: the volume begins again: {error}");
                        std::thread::park_timeout(AGAIN);
                    }
                }
            })?;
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
