//! The bus side: `lamps/ask` from the minds, what other lamps said on `lamps/heard`, who has what
//! this one said on `lamps/sent`, who is here on `lamps/near` and who speaks on `lamps/speaking`.
use pai_bus::{Bus, Publisher, Subscriber, Writer, monotonic_us, service::Server};
use pai_lamps::{
    link::{Incoming, Link, Outgoing},
    net::{Settings, Socket},
    speaking::{Others, Say, Speaking},
};
use pai_msgs::{
    ActRequest, GateStop, HearingTurn, LAMPS_MOST, LampsAsk, LampsAskReply, LampsHeard, LampsNear,
    LampsSent, LampsSpeaking, SpeakerPlayed, TurnState, VoiceSaying, is_lamp_name, lan::OnLink,
};
use pai_name::own::{Own, its_name};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use std::{
    io::{self, Read},
    os::fd::AsFd,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// How often the interfaces are read again, for a network that came or went.
const LINK_READ_AGAIN: Duration = Duration::from_secs(2);
/// Whose words these are; of them only the ask's id is read.
const SPEAKER: &[Writer] = &[Writer::new("pai-speak.service", "pai")];
/// The one unit a turn is taken from: it says that a person spoke, never their words, which this
/// program, talking to the network, is not given.
const HEARING: &[Writer] = &[Writer::new("pai-hear.service", "pai")];

fn random() -> io::Result<String> {
    let mut bytes = [0u8; 4];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn wall_s() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

fn name() -> String {
    std::env::var("LAMPS_NAME")
        .ok()
        .filter(|n| !n.trim().is_empty())
        .or_else(|| std::fs::read_to_string("/proc/sys/kernel/hostname").ok())
        .and_then(|n| n.trim().split('.').next().map(str::to_owned))
        .filter(|n| is_lamp_name(n))
        .unwrap_or_else(|| "lamp".into())
}

/// The one reader a text is for, by the name it subscribes as (`pai-thought`, from the next step). A record or a tap of
/// ours reads nothing for anybody.
const HEARD_BY: &str = "thought";

/// Whether that reader is there now: subscribed and alive. A dead one's socket stays until the next publish.
fn reads_here(bus: &Bus) -> bool {
    bus.subscribers(LampsHeard::TOPIC).is_ok_and(|readers| {
        (readers.iter()).any(|one| one.listening && one.socket.split('.').next() == Some(HEARD_BY))
    })
}

fn said<T>(result: io::Result<T>) {
    if let Err(error) = result {
        eprintln!("pai-lamps: not said on the bus: {error}");
    }
}

struct Program {
    bus: Bus,
    link: Link,
    socket: Socket,
    heard: Publisher,
    sent: Publisher,
    near: Publisher,
    speaking: Publisher,
    own: Speaking,
    /// When its own name sounds in what it says, by the reckoning `pai-name` tells its own voice by.
    named: Own,
    others: Others,
    /// The names last said on `lamps/near`; none before the first.
    there: Option<Vec<String>>,
    /// A stem for this process's ids, and their count.
    stem: String,
    made: u64,
}

impl Program {
    fn incoming(&mut self, message: Incoming) {
        // A message with `data` is for the lamps' own code.
        if let Some(data) = &message.data {
            #[cfg(feature = "compare-words")]
            self.hand_on(&message.from, data);
            // A lamp is told apart by its address and its boot, the first part of the message's id: never by its name alone.
            let boot = message.id.rsplit_once('.').map_or("", |(boot, _)| boot);
            let lamp = format!("{} {boot}", message.addr);
            if let Some(say) = (self.others).hear(&message.from, &lamp, data, Instant::now()) {
                let (on, name, ms) = match say {
                    Say::On { name } => (true, name, None),
                    Say::Off { ms } => (false, false, Some(ms)),
                };
                self.speaks(message.from, on, name, ms);
            }
            return;
        }
        self.made += 1;
        let at_us = monotonic_us();
        let heard = LampsHeard {
            id: format!("lh.{}.{}", self.stem, self.made),
            from: message.from,
            to: (!message.to.is_empty()).then_some(message.to),
            mine: message.mine,
            text: message.text,
            in_a_row: u32::try_from(message.in_a_row.max(1)).unwrap_or(u32::MAX),
            at_us,
        };
        // A stranger's `to` that is no lamp's name makes a message nobody here is told of.
        if heard.check().is_ok() {
            said(self.heard.publish_json(at_us, &heard));
        }
    }

    fn speaks(&mut self, from: String, on: bool, name: bool, ms: Option<u64>) {
        let at_us = monotonic_us();
        let speaking = LampsSpeaking {
            from,
            on,
            ms,
            words: None,
            name,
            at_us,
        };
        said(self.speaking.publish_json(at_us, &speaking));
    }

    /// The comparison's: another lamp's words, straight on to what judges a line, held nowhere here.
    #[cfg(feature = "compare-words")]
    fn hand_on(&mut self, from: &str, data: &serde_json::Value) {
        let Some(words) = pai_lamps::speaking::words(data) else {
            return;
        };
        let at_us = monotonic_us();
        let speaking = LampsSpeaking {
            from: from.to_owned(),
            on: true,
            ms: None,
            words: Some(words),
            name: false,
            at_us,
        };
        said(self.speaking.publish_json(at_us, &speaking));
    }

    /// Tells the other lamps of this one's speaking.
    fn tell(&mut self, say: Option<Say>) {
        if let Some(say) = say {
            let data = self.own.framed(say);
            self.frame(data);
        }
    }

    fn frame(&mut self, data: serde_json::Value) {
        self.made += 1;
        let message = Outgoing {
            id: format!("sp.{}.{}", self.stem, self.made),
            to: String::new(),
            text: String::new(),
            data: Some(data),
        };
        if let Err(why) = self.link.send(message, Instant::now()) {
            eprintln!("pai-lamps: speaking not said: {}", why.code());
        }
    }

    /// A piece of what is being said (`voice/saying`): of its words only the comparison's build
    /// tells anything, and never a private read's.
    fn says(&mut self, saying: &VoiceSaying, at_us: u64) {
        let say = self.own.says(&saying.of, at_us, Instant::now());
        self.tell(say);
        // A private read's words are reckoned with nowhere, so no time of them leaves.
        if !saying.private_read {
            self.named.says(saying);
        }
        #[cfg(feature = "compare-words")]
        {
            // Said once as it begins to come, and once more with its end.
            if saying.to.is_none() && !saying.private_read && self.own.under_way(&saying.of) {
                let words = pai_msgs::lamps_line(&saying.words, pai_lamps::speaking::WORDS_MOST);
                let mut data = self.own.framed(Say::On { name: false });
                data["words"] = words.into();
                self.frame(data);
            }
        }
    }

    /// Something was lost before `message`, or its writer started again.
    fn gone_by(&mut self, message: &pai_bus::Message) {
        if message.gap != 0 || message.publisher_restarted {
            let say = self.own.lost(Instant::now());
            self.tell(say);
        }
    }

    /// A person's stop: what this lamp is saying to the others ends.
    fn stop(&mut self, said_us: u64) {
        let now = Instant::now();
        let ago = Duration::from_micros(monotonic_us().saturating_sub(said_us));
        self.link.cut(now.checked_sub(ago).unwrap_or(now), now);
        let say = self.own.stop(said_us, now);
        self.tell(say);
    }

    fn radio(&mut self, on_link: &OnLink) -> io::Result<()> {
        // A bounded number at a turn, so that a flood never keeps the bus waiting.
        let mut looked = false;
        for _ in 0..64 {
            let Some((bytes, from)) = self.socket.receive(on_link)? else {
                break;
            };
            // A fact of this moment: whether the program that is to be handed a text reads. Looked up once a turn, not for each
            // datagram: it is a folder read and a socket tried for each reader.
            if !std::mem::replace(&mut looked, true) {
                self.link.set_read(reads_here(&self.bus));
            }
            let (message, answer) = self.link.receive(&bytes, from, Instant::now(), wall_s());
            if let Some(answer) = answer {
                self.socket.send(&answer);
            }
            if let Some(message) = message {
                self.incoming(message);
            }
        }
        Ok(())
    }

    fn serve(&mut self, server: &mut Server) -> io::Result<()> {
        while let Some(request) = server.recv(Duration::ZERO)? {
            let ask = serde_json::from_value::<LampsAsk>(request.body.clone())
                .ok()
                .filter(|a| a.check().is_ok());
            let why = match ask {
                None => Some("bad_ask"),
                Some(LampsAsk::Tell { id, text, to }) => {
                    let message = Outgoing {
                        id,
                        to: to.unwrap_or_default(),
                        text,
                        data: None,
                    };
                    self.link
                        .send(message, Instant::now())
                        .err()
                        .map(|no| no.code())
                }
            };
            let reply = LampsAskReply {
                accepted: why.is_none(),
                why: why.map(str::to_owned),
            };
            let _ = server.reply(request, Ok(serde_json::to_value(&reply)?));
        }
        Ok(())
    }

    fn say(&mut self) {
        let now = Instant::now();
        let say = self.own.tick(now);
        self.tell(say);
        let named = self.named.is_saying(monotonic_us());
        let say = self.own.name(named, now);
        self.tell(say);
        self.link
            .hello(now)
            .iter()
            .for_each(|d| self.socket.send(d));
        let (datagrams, ended) = self.link.tick(now, wall_s());
        datagrams.iter().for_each(|d| self.socket.send(d));
        for delivered in ended {
            // Nobody asked for the word that it speaks, so nobody is told who has it.
            if delivered.id.starts_with("sp.") {
                continue;
            }
            let at_us = monotonic_us();
            let sent = LampsSent {
                id: delivered.id,
                got: delivered.to.into_iter().take(LAMPS_MOST).collect(),
                at_us,
            };
            said(self.sent.publish_json(at_us, &sent));
        }
    }

    /// Who is here, said when it changes.
    fn who(&mut self) {
        self.link.forget(Instant::now());
        let mut lamps = self.link.others();
        lamps.truncate(LAMPS_MOST);
        if self.there.as_ref() != Some(&lamps) {
            let at_us = monotonic_us();
            let near = LampsNear {
                lamps: lamps.clone(),
                at_us,
            };
            said(self.near.publish_json(at_us, &near));
            self.there = Some(lamps.clone());
        }
        for from in self.others.over(&lamps, Instant::now()) {
            self.speaks(from, false, false, None);
        }
    }
}

/// The next message on `topic` that its writer sent, parsed.
fn next<T: serde::de::DeserializeOwned>(sub: &mut Subscriber) -> io::Result<Option<Option<T>>> {
    Ok(sub
        .recv(Duration::ZERO)?
        .map(|message| message.parse::<T>().ok()))
}

pub fn run(root: PathBuf) -> io::Result<()> {
    let stop = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGTERM, Arc::clone(&stop))?;
    signal_hook::flag::register(signal_hook::consts::SIGINT, Arc::clone(&stop))?;
    let variable = |name: &str| std::env::var(name).ok();
    let settings = Settings::read(
        variable("LAMPS_PORT").as_deref(),
        variable("LAMPS_TO").as_deref(),
    )?;
    let bus = Bus::new(root)?;
    let heard = bus.publisher_declared(LampsHeard::TOPIC, &LampsHeard::declaration(), "lamps")?;
    let sent = bus.publisher_declared(LampsSent::TOPIC, &LampsSent::declaration(), "lamps")?;
    let near = bus.publisher_declared(LampsNear::TOPIC, &LampsNear::declaration(), "lamps")?;
    let speaking =
        bus.publisher_declared(LampsSpeaking::TOPIC, &LampsSpeaking::declaration(), "lamps")?;
    let mut server = Server::bind_private(
        &bus,
        LampsAsk::SERVICE,
        LampsAsk::STEM,
        "lamps",
        LampsAsk::CALLERS,
    )?;
    let mut turns = bus.subscribe_from(HearingTurn::TOPIC, "lamps", HearingTurn::TYPE, HEARING)?;
    let mut stops = bus.subscribe_from(
        ActRequest::TOPIC,
        "lamps_stop",
        ActRequest::TYPE,
        GateStop::WRITERS,
    )?;
    let mut sayings =
        bus.subscribe_from(VoiceSaying::TOPIC, "lamps", VoiceSaying::TYPE, SPEAKER)?;
    let mut played = bus.subscribe_from(
        SpeakerPlayed::TOPIC,
        "lamps",
        SpeakerPlayed::TYPE,
        SpeakerPlayed::WRITERS,
    )?;
    let name = name();
    let socket = Socket::open(settings)?;
    let mut on_link = OnLink::read();
    let mut read = Instant::now();
    let stem = random()?;
    let mut program = Program {
        bus: bus.clone(),
        link: Link::new(&name, &stem, socket.settings.targets(&on_link)),
        socket,
        heard,
        sent,
        near,
        speaking,
        own: Speaking::default(),
        named: Own::new(its_name),
        others: Others::default(),
        there: None,
        stem,
        made: 0,
    };
    eprintln!(
        "pai-lamps: {name} on port {}, serving lamps/ask",
        program.socket.settings.port
    );
    let mut last_turn = None;
    let mut last_stop = None;
    while !stop.load(Ordering::Relaxed) {
        let wait = program.link.next_tick().map_or(100, |next| {
            next.saturating_duration_since(Instant::now())
                .as_millis()
                .min(100) as i64
        });
        {
            let mut fds = [
                PollFd::from_borrowed_fd(program.socket.as_fd(), PollFlags::IN),
                PollFd::from_borrowed_fd(server.as_fd(), PollFlags::IN),
                PollFd::from_borrowed_fd(turns.as_fd(), PollFlags::IN),
                PollFd::from_borrowed_fd(stops.as_fd(), PollFlags::IN),
                PollFd::from_borrowed_fd(sayings.as_fd(), PollFlags::IN),
                PollFd::from_borrowed_fd(played.as_fd(), PollFlags::IN),
            ];
            let wait = Timespec {
                tv_sec: 0,
                tv_nsec: wait * 1_000_000,
            };
            match poll(&mut fds, Some(&wait)) {
                Ok(_) | Err(rustix::io::Errno::INTR) => {}
                Err(error) => return Err(error.into()),
            }
        }
        if read.elapsed() >= LINK_READ_AGAIN {
            on_link = OnLink::read();
            read = Instant::now();
            program
                .link
                .set_to(program.socket.settings.targets(&on_link));
        }
        // A person speaking ends a run of messages between lamps.
        while let Some(turn) = next::<HearingTurn>(&mut turns)? {
            if let Some(turn) = turn
                && turn.state == TurnState::Ended
                && turn.words == Some(true)
                && last_turn.as_ref() != Some(&turn.line)
            {
                program.link.person_spoke();
                last_turn = Some(turn.line);
            }
        }
        // The words before their sound.
        while let Some(message) = sayings.recv(Duration::ZERO)? {
            program.gone_by(&message);
            if let Ok(saying) = message.parse::<VoiceSaying>()
                && saying.check().is_ok()
            {
                program.says(&saying, message.header.at_us);
            }
        }
        while let Some(message) = played.recv(Duration::ZERO)? {
            program.gone_by(&message);
            if let Ok(sound) = message.parse::<SpeakerPlayed>()
                && let Some(of) = &sound.of
            {
                if sound.to > sound.from {
                    program.named.heard(of, sound.to, sound.end_us);
                    let say = program.own.played(of, Instant::now());
                    program.tell(say);
                }
                if sound.ended.is_some() {
                    let say = program.own.ended(of, Instant::now());
                    program.tell(say);
                }
            }
        }
        program.radio(&on_link)?;
        program.serve(&mut server)?;
        // After what was asked: a stop ends that too.
        while let Some(message) = stops.recv(Duration::ZERO)? {
            let Some(stop) = GateStop::read(&message) else {
                continue;
            };
            if last_stop.as_deref() != Some(stop.id.as_str()) {
                last_stop = Some(stop.id.clone());
                program.stop(stop.said());
            }
        }
        program.say();
        program.who();
    }
    program
        .link
        .bye()
        .iter()
        .for_each(|d| program.socket.send(d));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_read_by_its_reader_alone_and_only_a_living_one() {
        let root = std::env::temp_dir().join(format!("lamps-reads-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(root.clone()).unwrap();
        assert!(!reads_here(&bus));
        let tap = bus.subscribe(LampsHeard::TOPIC, "tap").unwrap();
        assert!(!reads_here(&bus), "a tap reads nothing for anybody");
        let thought = bus.subscribe(LampsHeard::TOPIC, HEARD_BY).unwrap();
        assert!(reads_here(&bus));
        drop(thought);
        // What a reader that died leaves: its socket, with nothing behind it.
        let left = root.join(LampsHeard::TOPIC).join("subs/thought.1.1.sock");
        drop(std::os::unix::net::UnixDatagram::bind(left).unwrap());
        assert!(!reads_here(&bus));
        drop(tap);
        std::fs::remove_dir_all(root).unwrap();
    }
}
