//! The virtual lamp's bus in another order (wire 8 of the PM's list, 26 Dec 2026).
//!
//! Topics have no order between them: each message goes straight from its publisher to each reader's socket, and a program that
//! is held up for a moment, or reads its sockets in another turn, sees one topic's news before another's older news. On one
//! computer that hardly ever shows, so a reader that counts on an order nobody promised stays green. With `PAI_BUS_SIM_ORDER`
//! set, a build with `sim-paths` (the virtual lamp's alone, never a lamp's) gives each topic a wait of its own towards each
//! reader, so topics overtake each other. What the bus does promise stays: one topic comes in its order, and nothing is lost.
//!
//! - `another:SEED`: a wait of 0, 25, 50, 75 or 100 ms, by the topic, the reader's name and the seed.
//! - `late:MS`: the same wait for all: late, in the old order. What fails with it too fails by lateness, not by the order.
//!
//! Not held: a private call and its answer (they have an order, their asker waits for them), the microphone's guarded sound, and
//! what only looks on (a recorder, a tap, pai-sim's stand-ins), so a recording says when each message was sent.
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashSet},
    os::unix::net::UnixDatagram,
    sync::{Condvar, Mutex, MutexGuard, OnceLock, PoisonError},
    thread,
    time::{Duration, Instant},
};

/// What tells the programs of one run which order they get.
const VARIABLE: &str = "PAI_BUS_SIM_ORDER";

/// The longest wait: a program on a busy lamp is held up this long, and the scenes' checks still hold.
const STEPS: u64 = 5;
const STEP_MS: u64 = 25;

/// Readers that only look on.
const LOOKS_ON: [&str; 9] = [
    "record",
    "tap",
    "logs",
    "keep_logs",
    "test",
    "check",
    "scene",
    "early_ears",
    "tasks_starts",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Order {
    Another(u64),
    Late(u64),
}

fn parse(said: &str) -> Option<Order> {
    let (kind, number) = said.split_once(':')?;
    let number = number.parse().ok()?;
    match kind {
        "another" => Some(Order::Another(number)),
        "late" => Some(Order::Late(number)),
        _ => None,
    }
}

fn order() -> Option<Order> {
    static ORDER: OnceLock<Option<Order>> = OnceLock::new();
    *ORDER.get_or_init(|| {
        let said = pai_env::var(VARIABLE)
            .ok()
            .filter(|said| !said.is_empty())?;
        let order = parse(&said);
        match order {
            Some(order) => {
                eprintln!("pai-bus: the virtual lamp's topics come in another order: {order:?}")
            }
            None => eprintln!(
                "pai-bus: {VARIABLE} is another:SEED or late:MS, not {said:?}: left as it is"
            ),
        }
        order
    })
}

/// A reader's own name, of its socket's `<name>.<pid>.<count>.sock`.
fn reader(socket: &str) -> &str {
    socket.split('.').next().unwrap_or(socket)
}

fn wait_of(order: Order, topic: &str, socket: &str) -> Duration {
    let name = reader(socket);
    if socket == "service.sock"
        || topic.ends_with("/reply")
        || name.starts_with("sim_")
        || LOOKS_ON.contains(&name)
    {
        return Duration::ZERO;
    }
    Duration::from_millis(match order {
        Order::Late(ms) => ms,
        Order::Another(seed) => {
            // FNV-1a: the same in every program and every run.
            let mut hash = 0xcbf2_9ce4_8422_2325_u64 ^ seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
            for byte in topic.bytes().chain([0]).chain(name.bytes()) {
                hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
            }
            ((hash >> 32) % STEPS) * STEP_MS
        }
    })
}

/// How long a value may stand in a topic's `latest` while its message is still on the way: a reader leaves it that long, as the
/// file is never ahead of the queue on a lamp.
pub(crate) fn on_the_way_ms() -> u64 {
    match order() {
        None => 0,
        Some(Order::Late(ms)) => ms + STEP_MS,
        Some(Order::Another(_)) => STEPS * STEP_MS,
    }
}

type Held = Reverse<(Instant, u64, Letter)>;

/// Compared by nothing: the time and the count before it are never the same twice.
struct Letter {
    to: String,
    socket: UnixDatagram,
    datagram: Vec<u8>,
}
impl PartialEq for Letter {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
impl Eq for Letter {}
impl PartialOrd for Letter {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Letter {
    fn cmp(&self, _: &Self) -> std::cmp::Ordering {
        std::cmp::Ordering::Equal
    }
}

#[derive(Default)]
struct Post {
    held: Mutex<(BinaryHeap<Held>, u64)>,
    news: Condvar,
}

impl Post {
    fn lock(&self) -> MutexGuard<'_, (BinaryHeap<Held>, u64)> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn carry(&self) {
        let mut held = self.lock();
        loop {
            let now = Instant::now();
            let due = held.0.peek().map(|Reverse((due, _, _))| *due);
            held = match due {
                None => self.news.wait(held).unwrap_or_else(PoisonError::into_inner),
                Some(due) if due > now => {
                    self.news
                        .wait_timeout(held, due - now)
                        .unwrap_or_else(PoisonError::into_inner)
                        .0
                }
                Some(_) => {
                    // Sent under the lock: whoever waits for an empty post finds it sent.
                    if let Some(Reverse((_, _, letter))) = held.0.pop()
                        && let Err(error) = letter.socket.send(&letter.datagram)
                    {
                        if crate::publish::gone(&error) {
                            gone().insert(letter.to);
                        } else {
                            eprintln!(
                                "pai-bus: held for another order, and lost to {}: {error}",
                                letter.to
                            );
                        }
                    }
                    self.news.notify_all();
                    held
                }
            };
        }
    }
}

fn post() -> &'static Post {
    static POST: OnceLock<Post> = OnceLock::new();
    static CARRIER: std::sync::Once = std::sync::Once::new();
    let post = POST.get_or_init(Post::default);
    CARRIER.call_once(|| {
        thread::Builder::new()
            .name("bus-order".into())
            .spawn(|| POST.get_or_init(Post::default).carry())
            .expect("a thread");
    });
    post
}

/// Readers' sockets that a held message found with nobody bound to them: the publisher's next send goes there itself, and clears
/// the dead one away as ever.
fn gone() -> MutexGuard<'static, HashSet<String>> {
    static GONE: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    GONE.get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// Takes the message to send later; false when it is to go now.
pub(crate) fn hold(topic: &str, socket_name: &str, socket: &UnixDatagram, datagram: &[u8]) -> bool {
    let Some(order) = order() else { return false };
    let wait = wait_of(order, topic, socket_name);
    if wait.is_zero() {
        return false;
    }
    let to = format!("{topic}/{socket_name}");
    if gone().remove(&to) {
        return false;
    }
    let Ok(socket) = socket.try_clone() else {
        return false;
    };
    let post = post();
    let mut held = post.lock();
    held.1 += 1;
    let count = held.1;
    let letter = Letter {
        to,
        socket,
        datagram: datagram.to_vec(),
    };
    held.0.push(Reverse((Instant::now() + wait, count, letter)));
    post.news.notify_all();
    true
}

/// A publisher that ends leaves nothing behind: what it sent is on its way first.
pub(crate) fn settle() {
    if order().is_none() {
        return;
    }
    let post = post();
    let until = Instant::now() + Duration::from_millis(on_the_way_ms());
    let mut held = post.lock();
    while !held.0.is_empty() && Instant::now() < until {
        let left = until.saturating_duration_since(Instant::now());
        held = post
            .news
            .wait_timeout(held, left)
            .unwrap_or_else(PoisonError::into_inner)
            .0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_topic_keeps_its_wait_and_two_topics_differ() {
        let another = parse("another:1").unwrap();
        let wait = |topic: &str, socket: &str| wait_of(another, topic, socket);
        assert_eq!(
            wait("voice/line", "world.7.0.sock"),
            wait("voice/line", "world.912.3.sock")
        );
        let topics = [
            "voice/line",
            "voice/state",
            "hearing/line",
            "act/progress",
            "mind/decision",
            "world/state",
        ];
        let waits: std::collections::BTreeSet<_> = topics
            .iter()
            .map(|topic| wait(topic, "mind.7.0.sock"))
            .collect();
        assert!(waits.len() > 2, "{waits:?}");
        assert!(waits.iter().all(|wait| *wait <= Duration::from_millis(100)));
        for looks_on in ["record.7.0.sock", "sim_say.7.0.sock", "service.sock"] {
            assert_eq!(wait("voice/line", looks_on), Duration::ZERO);
        }
        assert_eq!(
            wait_of(parse("late:50").unwrap(), "a/b", "mind.7.0.sock"),
            Duration::from_millis(50)
        );
        assert_eq!(parse("soon"), None);
    }
}
