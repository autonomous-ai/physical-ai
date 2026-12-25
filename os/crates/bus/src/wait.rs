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
    Ok(ready_or(subscribers, None, most)?.one.contains(&true))
}

/// Who had something to read as a wait ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ready {
    /// For each subscriber, in the order given, whether a message waits.
    pub one: Vec<bool>,
    /// Whether what was given beside them has something to read.
    pub also: bool,
}

/// [`wait`], and which of them it was: a part with many topics then reads those alone, not every
/// one of its sockets for each message. The others are still to be read at least each
/// [`crate::Bus::looks_every`]. It is ended by `also` too: a thread of the part's own that has news
/// for its loop. What that says is the caller's to read.
pub fn ready_or<'a>(
    subscribers: impl IntoIterator<Item = &'a Subscriber>,
    also: Option<BorrowedFd<'_>>,
    most: Duration,
) -> io::Result<Ready> {
    let subscribers: Vec<&Subscriber> = subscribers.into_iter().collect();
    // One read ahead is in no socket: the others are only looked at then, not waited for.
    let held = subscribers.iter().any(|subscriber| subscriber.holds());
    let most = if held { Duration::ZERO } else { most };
    let mut sockets: Vec<PollFd<'_>> = subscribers
        .iter()
        .map(|subscriber| PollFd::new(*subscriber, PollFlags::IN))
        .chain(also.iter().map(|also| PollFd::new(also, PollFlags::IN)))
        .collect();
    let most = Timespec::try_from(most).map_err(|_| io::ErrorKind::InvalidInput)?;
    let woken = match poll(&mut sockets, Some(&most)) {
        Ok(_) => true,
        Err(rustix::io::Errno::INTR) => false,
        Err(error) => return Err(error.into()),
    };
    // Any word on a socket counts, a fault too: reading it is what says which.
    let said = |at: usize| woken && sockets.get(at).is_some_and(|it| !it.revents().is_empty());
    Ok(Ready {
        one: (subscribers.iter().enumerate())
            .map(|(at, subscriber)| subscriber.holds() || said(at))
            .collect(),
        also: said(subscribers.len()),
    })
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
        let ready = ready_or([&one, &two], None, Duration::ZERO).unwrap();
        assert_eq!((ready.one, ready.also), (vec![false, true], false));
        assert!(one.recv(Duration::ZERO).unwrap().is_none());
        assert!(two.recv(Duration::ZERO).unwrap().is_some());
        drop(sender.join().unwrap());
        let _ = std::fs::remove_dir_all(&root);
    }
}
