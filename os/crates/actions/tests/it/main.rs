//! `pai-actions`'s integration tests, one module a file, built as one binary so
//! the crate is linked once for them, not once a file (#1806).
mod gate;
mod schedule;
mod server;

mod outcome;

/// The ring's owner, played: it says the light it shows, and shows what it is asked for.
struct Ring(
    std::sync::Arc<std::sync::atomic::AtomicBool>,
    Option<std::thread::JoinHandle<()>>,
);
impl Ring {
    fn on(bus: &pai_bus::Bus) -> Self {
        use std::{sync::atomic::Ordering, time::Duration};
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (bus, stopped) = (bus.clone(), stop.clone());
        let mut state = bus
            .publisher_declared(
                pai_actions::light::STATE,
                &pai_msgs::Light::declaration(),
                "ring",
            )
            .unwrap();
        state.expires_after(Some(Duration::from_secs(5)));
        let mut shown = pai_msgs::Light::new(false, "warm", 3).unwrap();
        state.publish_json(1, &shown).unwrap();
        let thread = std::thread::spawn(move || {
            let mut tick = 1;
            while !stopped.load(Ordering::Acquire) {
                if let Ok(Some(wanted)) = bus.latest(pai_actions::light::WANTED)
                    && let Ok(wanted) = wanted.parse()
                {
                    shown = wanted;
                }
                tick += 1;
                state.publish_json(tick, &shown).unwrap();
                std::thread::sleep(Duration::from_millis(20));
            }
        });
        Self(stop, Some(thread))
    }
}
impl Drop for Ring {
    fn drop(&mut self) {
        self.0.store(true, std::sync::atomic::Ordering::Release);
        let _ = self.1.take().map(std::thread::JoinHandle::join);
    }
}
