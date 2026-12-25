//! The bus side: `lamps/ask` from `pai-act`, what was heard and agreed onto the bus, and each
//! ask's end on `robot/outcome`.
use pai_bus::{Bus, Publisher, Subscriber, Writer, monotonic_us, service::Server};
use pai_lamps::{
    invitations::{Invitations, Named, Now, Out},
    link::{Incoming, Link, Outgoing},
    net::{Settings, Socket},
};
use pai_msgs::{
    ActLibrary, ActRequest, Actor, GateHold, GateScope, GateSenses, GateStop, HearingTurn,
    LAMPS_NAME_MOST, LAMPS_TEXT_MOST, LAMPS_WHY_MOST, LampsActKind, LampsAsk, LampsAskReply,
    LampsHeard, LampsInvited, LampsPlan, LampsPlanState, LampsSent, RobotOutcome, TurnState, Went,
    is_lamp_name, lamps_line, lan::OnLink,
};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use std::{
    collections::BTreeMap,
    io::{self, Read},
    os::fd::AsFd,
    path::PathBuf,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// The one unit a turn is taken from: it says that a person spoke, never their words, which this
/// program, talking to the network, is not given.
const VOICE: &[Writer] = &[Writer::new("pai-voice.service", "pai")];
/// Who says how an act of a plan ended: the parts that play it, and `pai-act` when it refuses one.
/// From anyone else, a program could end a plan.
const PLAYERS: &[Writer] = &[
    Writer::new("pai-body.service", "pai"),
    Writer::new("pai-light.service", "pai"),
    Writer::new("pai-act.service", "pai"),
];
/// `gate/hold` as it stands: the newest one said, while it lasts. With none the gate is unheard,
/// and `pai-act` then holds everything the lamp starts by itself.
fn holding(said: Option<&(Instant, GateHold)>) -> GateHold {
    match said {
        Some((at, hold)) if at.elapsed() < GateSenses::LASTS => hold.clone(),
        _ => GateHold {
            scopes: vec![GateScope::All.as_str().to_owned()],
            why: None,
        },
    }
}

/// Asks and plans kept at once: the oldest goes.
const MOST_KEPT: usize = 32;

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

/// The kernel is asked, not one time client's files: a lamp may keep time by chrony or by
/// timesyncd. A kernel that can't be asked counts as a clock not set.
fn now_with(synced: Option<bool>) -> Now {
    Now {
        mono_us: monotonic_us(),
        wall_s: wall_s(),
        synced: synced.unwrap_or(false),
    }
}

fn now() -> Now {
    now_with(pai_ipc::ntp_synced())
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

/// An ask under way.
struct Ask {
    op: &'static str,
    began_us: u64,
    sent: LampsSent,
}

/// The acts of the agreed plan that have not yet ended here.
struct Playing {
    code: String,
    left: Vec<String>,
}

impl Playing {
    /// An act ended here (`ask`, done or not): the plan goes on (none), or is over, done or not. A
    /// move of the library's is one act with one end, whatever its script asked for on the way.
    fn ended(&mut self, ask: &str, did: bool) -> Option<bool> {
        let at = self.left.iter().position(|id| id == ask)?;
        if did {
            self.left.remove(at);
        }
        (!did || self.left.is_empty()).then_some(did)
    }
}

struct Publishers {
    heard: Publisher,
    invited: Publisher,
    plan: Publisher,
    sent: Publisher,
    outcome: Publisher,
}

struct Program {
    link: Link,
    socket: Socket,
    invitations: Invitations,
    /// `act/library` as it was last told: what this lamp has, and what of it is open to others.
    acts: ActLibrary,
    out: Publishers,
    asks: BTreeMap<String, Ask>,
    playing: Option<Playing>,
    /// A stem for this process's ids, and their count.
    stem: String,
    made: u64,
}

fn said<T>(result: io::Result<T>) {
    if let Err(error) = result {
        eprintln!("pai-lamps: not said on the bus: {error}");
    }
}

impl Program {
    fn id(&mut self, kind: &str) -> String {
        self.made += 1;
        format!("{kind}.{}.{}", self.stem, self.made)
    }

    fn outcome(&mut self, ask: &str, what: &str, why: Option<String>, by: Option<String>) {
        let Some(began_us) = self.asks.get(ask).map(|a| a.began_us) else {
            return;
        };
        let at_us = monotonic_us();
        let outcome = RobotOutcome {
            ask: ask.to_owned(),
            cause: None,
            who: Actor::Lamps,
            what: what.to_owned(),
            outcome: if why.is_some() {
                Went::Failed
            } else {
                Went::Did
            },
            why,
            by,
            by_ask: None,
            from: None,
            at_us,
            took_ms: at_us.saturating_sub(began_us) / 1000,
            undone: Vec::new(),
            heard: None,
        };
        // Who has it goes with its end.
        self.say_sent(ask);
        said(self.out.outcome.publish_json(at_us, &outcome));
    }

    fn say_sent(&mut self, ask: &str) {
        let others = self.link.others();
        let Some(a) = self.asks.get_mut(ask) else {
            return;
        };
        let at_us = monotonic_us();
        a.sent.others = others.into_iter().take(50).collect();
        a.sent.at_us = at_us;
        said(self.out.sent.publish_json(at_us, &a.sent));
    }

    fn keep(&mut self, id: &str, op: &'static str) {
        while self.asks.len() >= MOST_KEPT {
            let oldest = self
                .asks
                .iter()
                .min_by_key(|(_, a)| a.began_us)
                .map(|(k, _)| k.clone());
            oldest.and_then(|k| self.asks.remove(&k));
        }
        self.asks.insert(
            id.to_owned(),
            Ask {
                op,
                began_us: monotonic_us(),
                sent: LampsSent {
                    id: id.to_owned(),
                    ..LampsSent::default()
                },
            },
        );
    }

    /// Carries out what the invitations gave back.
    fn carry(&mut self, out: Vec<Out>) {
        for one in out {
            match one {
                Out::Send { to, text, data } => {
                    // An invitation's message goes under its ask, so that who has it is known.
                    let asked = (data["act"] == "invite")
                        .then(|| {
                            self.asks
                                .iter()
                                .filter(|(_, a)| a.op == "invite")
                                .max_by_key(|(_, a)| a.began_us)
                                .map(|(k, _)| k.clone())
                        })
                        .flatten();
                    let id = asked.unwrap_or_else(|| self.id("li"));
                    let message = Outgoing {
                        id,
                        to,
                        text,
                        data: Some(data),
                    };
                    if let Err(why) = self.link.send(message, Instant::now()) {
                        eprintln!("pai-lamps: not sent: {}", why.code());
                    }
                }
                // One that fails its own check is not passed to a mind.
                Out::Invited(invited) => match invited.check() {
                    Ok(()) => said(self.out.invited.publish_json(invited.at_us, &invited)),
                    Err(error) => eprintln!("pai-lamps: an invitation not passed on: {error}"),
                },
                Out::Plan(plan) => self.plan(plan),
                // Only the journal's: the ask has ended, and `lamps/sent` went with its end.
                Out::Late { code, from } => eprintln!(
                    "pai-lamps: a late yes from {} to {code}",
                    lamps_line(&from, LAMPS_NAME_MOST)
                ),
                Out::Ended {
                    ask,
                    what,
                    did,
                    why,
                    by,
                    joined,
                    declined,
                } => {
                    let why = (!did).then(|| why.unwrap_or_else(|| "failed".into()));
                    if let Some(a) = self.asks.get_mut(&ask) {
                        a.sent.joined = joined;
                        a.sent.declined = declined;
                    }
                    self.outcome(&ask, &what, why, by);
                }
            }
        }
    }

    fn plan(&mut self, plan: LampsPlan) {
        match plan.state {
            LampsPlanState::Agreed => {
                if self.playing.as_ref().is_none_or(|p| p.code != plan.code) {
                    let left = plan
                        .actions
                        .iter()
                        .map(|a| match a.kind {
                            LampsActKind::Body => format!("{}-move", plan.code),
                            LampsActKind::Light => format!("{}-light", plan.code),
                        })
                        .collect();
                    self.playing = Some(Playing {
                        code: plan.code.clone(),
                        left,
                    });
                }
            }
            LampsPlanState::Off | LampsPlanState::Over => self.playing = None,
        }
        said(self.out.plan.publish_json(plan.at_us, &plan));
    }

    fn ask(&mut self, ask: LampsAsk) -> Result<(Option<String>, Vec<Out>), &'static str> {
        let id = ask.id().to_owned();
        if self.asks.contains_key(&id) {
            return Err("asked_already");
        }
        match ask {
            LampsAsk::Tell { text, to, .. } => {
                let message = Outgoing {
                    id: id.clone(),
                    to: to.unwrap_or_default(),
                    text: lamps_line(&text, LAMPS_TEXT_MOST),
                    data: None,
                };
                self.link
                    .send(message, Instant::now())
                    .map_err(|why| why.code())?;
                self.keep(&id, "tell");
                Ok((None, Vec::new()))
            }
            LampsAsk::Invite {
                actions: asked,
                to,
                in_ms,
                ..
            } => {
                let code = random().map_err(|_| "failed")?;
                let out = self.invitations.invite(
                    &id,
                    &code,
                    asked,
                    to.as_deref().unwrap_or_default(),
                    in_ms,
                    now(),
                    &Named { acts: &self.acts },
                )?;
                self.keep(&id, "invite");
                Ok((Some(code), out))
            }
            LampsAsk::Join { code, .. } => {
                let out = self.invitations.join(&id, &code, now())?;
                self.keep(&id, "join");
                Ok((None, out))
            }
            LampsAsk::Decline { code, why, .. } => {
                let why = lamps_line(&why.unwrap_or_default(), LAMPS_WHY_MOST);
                let out = self.invitations.decline(&id, &code, &why)?;
                self.keep(&id, "decline");
                Ok((None, out))
            }
            LampsAsk::Stop { code, .. } => {
                let out = self.invitations.stop(&id, &code)?;
                self.keep(&id, "stop");
                Ok((None, out))
            }
        }
    }

    fn serve(&mut self, server: &mut Server) -> io::Result<()> {
        while let Some(request) = server.recv(Duration::ZERO)? {
            let ask = serde_json::from_value::<LampsAsk>(request.body.clone())
                .ok()
                .filter(|a| a.check().is_ok());
            let (reply, out) = match ask.ok_or("bad_ask").and_then(|a| self.ask(a)) {
                Ok((code, out)) => (
                    LampsAskReply {
                        accepted: true,
                        why: None,
                        code,
                    },
                    out,
                ),
                Err(why) => (
                    LampsAskReply {
                        accepted: false,
                        why: Some(why.to_owned()),
                        code: None,
                    },
                    Vec::new(),
                ),
            };
            let _ = server.reply(request, Ok(serde_json::to_value(&reply)?));
            // After the reply: an ask's end never comes before its yes.
            self.carry(out);
        }
        Ok(())
    }

    fn incoming(&mut self, message: Incoming) {
        if let Some(data) = &message.data {
            let late = message.sent_at.map(|sent| wall_s() - sent);
            let have = Named { acts: &self.acts };
            let out = self
                .invitations
                .hear(&message.from, message.mine, late, data, now(), &have);
            self.carry(out);
            return;
        }
        let at_us = monotonic_us();
        let heard = LampsHeard {
            id: self.id("lh"),
            from: message.from,
            to: (!message.to.is_empty()).then_some(message.to),
            mine: message.mine,
            text: message.text,
            in_a_row: u32::try_from(message.in_a_row.max(1)).unwrap_or(u32::MAX),
            at_us,
        };
        // A stranger's `to` that is no lamp's name makes a message nobody here is told of.
        if heard.check().is_ok() {
            said(self.out.heard.publish_json(at_us, &heard));
        }
    }

    /// An act of the plan ended here.
    fn played(&mut self, outcome: &RobotOutcome) {
        let Some(playing) = self.playing.as_mut() else {
            return;
        };
        let Some(did) = playing.ended(&outcome.ask, outcome.outcome == Went::Did) else {
            return;
        };
        let code = playing.code.clone();
        self.playing = None;
        let why = outcome.why.clone().unwrap_or_else(|| "cut".into());
        let out = self
            .invitations
            .played(&code, did, if did { "" } else { &why });
        self.carry(out);
    }

    fn radio(&mut self, on_link: &OnLink) -> io::Result<()> {
        // A bounded number at a turn, so that a flood never keeps the bus waiting.
        for _ in 0..64 {
            let Some((bytes, from)) = self.socket.receive(on_link)? else {
                break;
            };
            let (message, receipt) = self.link.receive(&bytes, from, Instant::now(), wall_s());
            if let Some(receipt) = receipt {
                self.socket.send(&receipt);
            }
            if let Some(message) = message {
                self.incoming(message);
            }
        }
        Ok(())
    }

    fn say(&mut self) {
        let (datagrams, ended) = self.link.tick(Instant::now(), wall_s());
        datagrams.iter().for_each(|d| self.socket.send(d));
        for delivered in ended {
            let Some(a) = self.asks.get_mut(&delivered.id) else {
                continue;
            };
            a.sent.got = delivered
                .to
                .iter()
                .filter(|n| is_lamp_name(n))
                .cloned()
                .collect();
            if a.op == "tell" {
                let why = a.sent.got.is_empty().then(|| "nobody_answered".to_owned());
                self.outcome(&delivered.id, "tell", why, None);
            }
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
    let variable = |name: &str| std::env::var(name).ok();
    let settings = Settings::read(
        variable("LAMPS_PORT").as_deref(),
        variable("LAMPS_TO").as_deref(),
    )?;
    let bus = Bus::new(root)?;
    let out = Publishers {
        heard: bus.publisher_declared(LampsHeard::TOPIC, &LampsHeard::declaration(), "lamps")?,
        invited: bus.publisher_declared(
            LampsInvited::TOPIC,
            &LampsInvited::declaration(),
            "lamps",
        )?,
        plan: bus.publisher_declared(LampsPlan::TOPIC, &LampsPlan::declaration(), "lamps")?,
        sent: bus.publisher_declared(LampsSent::TOPIC, &LampsSent::declaration(), "lamps")?,
        outcome: bus.publisher_declared(
            RobotOutcome::TOPIC,
            &RobotOutcome::declaration(),
            "lamps",
        )?,
    };
    let mut server = Server::bind_private(
        &bus,
        LampsAsk::SERVICE,
        LampsAsk::STEM,
        "lamps",
        LampsAsk::CALLERS,
    )?;
    let mut turns = bus.subscribe_from(HearingTurn::TOPIC, "lamps", HearingTurn::TYPE, VOICE)?;
    let mut stops = bus.subscribe_from(
        ActRequest::TOPIC,
        "lamps_stop",
        ActRequest::TYPE,
        GateStop::WRITERS,
    )?;
    let mut outcomes =
        bus.subscribe_from(RobotOutcome::TOPIC, "lamps", RobotOutcome::TYPE, PLAYERS)?;
    let mut holds = bus.subscribe_from(
        GateHold::TOPIC,
        "lamps",
        GateHold::TYPE,
        GateSenses::WRITERS,
    )?;
    let mut library = bus.subscribe_from(
        ActLibrary::TOPIC,
        "lamps",
        ActLibrary::TYPE,
        ActLibrary::WRITERS,
    )?;
    let mut hold = None;
    let name = name();
    let socket = Socket::open(settings)?;
    let mut on_link = OnLink::read();
    let mut read = Instant::now();
    let stem = random()?;
    let mut program = Program {
        link: Link::new(&name, &stem, socket.settings.targets(&on_link)),
        socket,
        invitations: Invitations::new(name.clone()),
        acts: ActLibrary::default(),
        out,
        asks: BTreeMap::new(),
        playing: None,
        stem,
        made: 0,
    };
    eprintln!(
        "pai-lamps: {name} on port {}, serving lamps/ask",
        program.socket.settings.port
    );
    // A plan is kept on the bus, for `pai-act` and `pai-mind`: one left by the run before is said
    // off before anything else.
    if let Ok(Some(message)) = bus.latest(LampsPlan::TOPIC)
        && let Ok(plan) = message.parse::<LampsPlan>()
    {
        let out = program.invitations.left_behind(&plan, now());
        program.carry(out);
    }
    let mut last_stop = None;
    let mut last_turn = None;
    loop {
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
                PollFd::from_borrowed_fd(outcomes.as_fd(), PollFlags::IN),
                PollFd::from_borrowed_fd(holds.as_fd(), PollFlags::IN),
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
        if read.elapsed() >= Duration::from_secs(2) {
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
        // A person's stop calls the plan off here, and the others are told.
        while let Some(message) = stops.recv(Duration::ZERO)? {
            let Some(stop) = GateStop::read(&message) else {
                continue;
            };
            if last_stop.as_deref() != Some(stop.id.as_str()) {
                last_stop = Some(stop.id.clone());
                program.playing = None;
                let out = program.invitations.stop_all("person");
                program.carry(out);
            }
        }
        while let Some(outcome) = next::<RobotOutcome>(&mut outcomes)? {
            if let Some(outcome) = outcome {
                program.played(&outcome);
            }
        }
        // Read before what is heard and asked, which it weighs.
        while let Some(said) = next::<GateHold>(&mut holds)? {
            hold = said.map(|said| (Instant::now(), said));
        }
        program.invitations.gate(holding(hold.as_ref()));
        while let Some(said) = next::<ActLibrary>(&mut library)? {
            if let Some(acts) = said.filter(|acts| acts.check().is_ok()) {
                program.acts = acts;
            }
        }
        program.radio(&on_link)?;
        program.serve(&mut server)?;
        let out = program.invitations.tick(now());
        program.carry(out);
        program.say();
    }
}

#[cfg(test)]
mod tests {
    /// Of an act and a light together, the act's one end counts, not its moves'; the plan is over with
    /// the last that is done, and at once when one breaks off.
    #[test]
    fn an_acts_one_end_is_the_plans() {
        let playing = || super::Playing {
            code: "5f2a".into(),
            left: vec!["5f2a-move".into(), "5f2a-light".into()],
        };
        let mut whole = playing();
        assert_eq!(whole.ended("act-77-0", true), None);
        assert_eq!(whole.ended("act-77-1", false), None);
        assert_eq!(whole.ended("5f2a-light", true), None);
        assert_eq!(whole.ended("5f2a-move", true), Some(true));
        assert_eq!(playing().ended("5f2a-move", false), Some(false));
    }

    #[test]
    fn the_clock_is_set_only_when_the_kernel_says_so() {
        assert!(super::now_with(Some(true)).synced);
        assert!(!super::now_with(Some(false)).synced);
        assert!(!super::now_with(None).synced);
    }
}
