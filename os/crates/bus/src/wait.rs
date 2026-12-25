//! A wait on many topics at once, for a part with one loop: it wakes on the first message.
use crate::Subscriber;
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use std::io;
use std::os::fd::BorrowedFd;
use std::time::Duration;

/// Waits until one of `subscribers` has a message, or `most` is over: whether one has. A signal
/// ends the wait too. Each is still to be read with [`Subscriber::recv`], also after a wait with
/// nothing, at least each [`crate::Bus::looks_every`]: that is when it looks at its publishers.
pub fn wait<'a>(
    subscribers: impl IntoIterator<Item = &'a Subscriber>,
    most: Duration,
) -> io::Result<bool> {
    wait_or(subscribers, None, most)
}

/// [`wait`], ended by `also` having something to read too: a thread of the part's own that has news
/// for its loop. What it says is the caller's to read.
pub fn wait_or<'a>(
    subscribers: impl IntoIterator<Item = &'a Subscriber>,
    also: Option<BorrowedFd<'_>>,
    most: Duration,
) -> io::Result<bool> {
    let subscribers: Vec<&Subscriber> = subscribers.into_iter().collect();
    if subscribers.iter().any(|subscriber| subscriber.holds()) {
        return Ok(true);
    }
    let mut sockets: Vec<PollFd<'_>> = subscribers
        .iter()
        .map(|subscriber| PollFd::new(*subscriber, PollFlags::IN))
        .chain(also.iter().map(|also| PollFd::new(also, PollFlags::IN)))
        .collect();
    let most = Timespec::try_from(most).map_err(|_| io::ErrorKind::InvalidInput)?;
    match poll(&mut sockets, Some(&most)) {
        Ok(ready) => Ok(ready > 0),
        Err(rustix::io::Errno::INTR) => Ok(false),
        Err(error) => Err(error.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Bus, Kind};
    use std::time::Instant;

    #[test]
    fn it_wakes_on_the_first_message_of_any_topic_and_else_at_its_end() {
        let root = std::env::temp_dir().join(format!("pai-wait-{}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let mut one = bus.subscribe("a/one", "test").unwrap();
        let mut two = bus.subscribe("a/two", "test").unwrap();
        let mut out = bus.publisher("a/two", Kind::Event, "test").unwrap();
        assert!(!wait([&one, &two], Duration::from_millis(20)).unwrap());
        let sender = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            out.publish_json(1, &1).unwrap();
            out
        });
        let began = Instant::now();
        assert!(wait([&one, &two], Duration::from_secs(20)).unwrap());
        assert!(began.elapsed() < Duration::from_secs(10));
        assert!(one.recv(Duration::ZERO).unwrap().is_none());
        assert!(two.recv(Duration::ZERO).unwrap().is_some());
        drop(sender.join().unwrap());
        let _ = std::fs::remove_dir_all(&root);
    }
}
