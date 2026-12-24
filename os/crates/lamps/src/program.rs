//! The bus side: `lamps/ask` from `pai-act`, what was heard and agreed onto the bus, and each
//! ask's end on `robot/outcome`.
use pai_bus::{Bus, Publisher, Subscriber, monotonic_us, service::Server};
use pai_lamps::{
    invitations::{Action, Invitations, Kind as ActKind, Named, Now, Out, Plan, State},
    link::{Incoming, Link, Outgoing},
    net::{Settings, Socket},
};
use pai_msgs::{
    Actor, GateStop, HearingLine, LampsAct, LampsActKind, LampsAsk, LampsAskReply, LampsHeard,
    LampsInvited, LampsNo, LampsPlan, LampsPlanState, LampsSent, RobotOutcome, Went, is_lamp_name,
    lan::OnLink,
};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use std::{
    collections::BTreeMap,
    io::{self, Read},
    os::fd::AsFd,
    path::PathBuf,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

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

fn now() -> Now {
    Now {
        mono_us: monotonic_us(),
        wall_s: wall_s(),
        synced: std::path::Path::new("/run/systemd/timesync/synchronized").exists(),
    }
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

fn acts(actions: &[Action]) -> Vec<LampsAct> {
    actions
        .iter()
        .map(|a| LampsAct {
            kind: match a.kind {
                ActKind::Body => LampsActKind::Body,
                ActKind::Light => LampsActKind::Light,
            },
            what: a.what.clone(),
            args: a
                .args
                .as_object()
                .map(|o| o.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                .unwrap_or_default(),
        })
        .collect()
}

fn actions(acts: &[LampsAct]) -> Vec<Action> {
    acts.iter()
        .map(|a| Action {
            kind: match a.kind {
                LampsActKind::Body => ActKind::Body,
                LampsActKind::Light => ActKind::Light,
            },
            what: a.what.clone(),
            args: serde_json::Value::Object(a.args.clone().into_iter().collect()),
        })
        .collect()
}

impl Program {
    fn id(&mut self, kind: &str) -> String {
        self.made += 1;
        format!("{kind}.{}.{}", self.stem, self.made)
    }

    fn outcome(&mut self, ask: &str, what: &str, why: Option<String>, by: Option<String>) {
        let Some(a) = self.asks.get(ask) else {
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
            took_ms: at_us.saturating_sub(a.began_us) / 1000,
            undone: Vec::new(),
        };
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
                Out::Invited {
                    code,
                    from,
                    mine,
                    actions,
                    start_us,
                    can,
                    why_not,
                } => {
                    let at_us = monotonic_us();
                    let invited = LampsInvited {
                        code,
                        from,
                        mine,
                        actions: acts(&actions),
                        start_us,
                        can,
                        why_not: why_not.map(|why| {
                            match why {
                                "unknown_action" => "unknown_act",
                                "clocks_apart" => "clocks_differ",
                                "already_planned" => "busy",
                                other => other,
                            }
                            .to_owned()
                        }),
                        at_us,
                    };
                    // One that names what a lamp never does is not passed to a mind.
                    match invited.check() {
                        Ok(()) => said(self.out.invited.publish_json(at_us, &invited)),
                        Err(error) => eprintln!("pai-lamps: an invitation not passed on: {error}"),
                    }
                }
                Out::Plan(plan) => self.plan(plan),
                Out::Late { code, from } => {
                    eprintln!("pai-lamps: a late yes from {from} to {code}");
                    let ask = self
                        .asks
                        .iter()
                        .find(|(_, a)| a.op == "invite")
                        .map(|(k, _)| k.clone());
                    if let Some(ask) = ask {
                        if let Some(a) = self.asks.get_mut(&ask)
                            && is_lamp_name(&from)
                            && a.sent.late.len() < 50
                        {
                            a.sent.late.push(from);
                        }
                        self.say_sent(&ask);
                    }
                }
                Out::Ended {
                    ask,
                    what,
                    did,
                    why,
                    by,
                } => {
                    let why = (!did).then(|| why.unwrap_or_else(|| "failed".into()));
                    if why.as_deref() == Some("said_no")
                        && let Some(name) = by.clone().filter(|n| is_lamp_name(n))
                        && let Some(a) = self.asks.get_mut(&ask)
                    {
                        a.sent.declined = vec![LampsNo {
                            name,
                            why: "said_no".into(),
                        }];
                    }
                    self.say_sent(&ask);
                    self.outcome(&ask, &what, why, by);
                }
            }
        }
    }

    fn plan(&mut self, plan: Plan) {
        let Some(ask) = plan.ask.clone() else {
            return;
        };
        let actions = acts(&plan.actions);
        match plan.state {
            State::Agreed => {
                if self.playing.as_ref().is_none_or(|p| p.code != plan.code) {
                    let left = actions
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
            State::Off | State::Over => self.playing = None,
        }
        if let Some(a) = self.asks.get_mut(&ask) {
            a.sent.joined = plan
                .with
                .iter()
                .filter(|n| is_lamp_name(n))
                .cloned()
                .collect();
        }
        let at_us = monotonic_us();
        let said_plan = LampsPlan {
            code: plan.code,
            ask,
            by: plan.by,
            with: plan.with.into_iter().filter(|n| is_lamp_name(n)).collect(),
            index: u32::try_from(plan.index).unwrap_or(0),
            of: u32::try_from(plan.of).unwrap_or(1),
            actions,
            start_us: plan.start_us,
            state: match plan.state {
                State::Agreed => LampsPlanState::Agreed,
                State::Off => LampsPlanState::Off,
                State::Over => LampsPlanState::Over,
            },
            why: (plan.state == State::Off).then(|| plan.why.unwrap_or_else(|| "failed".into())),
            at_us,
        };
        said(self.out.plan.publish_json(at_us, &said_plan));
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
                    text,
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
                    actions(&asked),
                    to.as_deref().unwrap_or_default(),
                    in_ms,
                    now(),
                    &Named,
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
                let why = why.unwrap_or_default();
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
            let out = self
                .invitations
                .hear(&message.from, message.mine, late, data, now(), &Named);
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
        let Some(at) = playing.left.iter().position(|id| *id == outcome.ask) else {
            return;
        };
        let code = playing.code.clone();
        if outcome.outcome == Went::Did {
            playing.left.remove(at);
            if !playing.left.is_empty() {
                return;
            }
        }
        let did = outcome.outcome == Went::Did;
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
                self.say_sent(&delivered.id);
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
    let mut lines = bus.subscribe_typed(HearingLine::TOPIC, "lamps", HearingLine::TYPE)?;
    let mut stops = bus.subscribe_typed(GateStop::TOPIC, "lamps", GateStop::TYPE)?;
    let mut outcomes = bus.subscribe_typed(RobotOutcome::TOPIC, "lamps", RobotOutcome::TYPE)?;
    let name = name();
    let socket = Socket::open(settings)?;
    let mut on_link = OnLink::read();
    let mut read = Instant::now();
    let stem = random()?;
    let mut program = Program {
        link: Link::new(&name, &stem, socket.settings.targets(&on_link)),
        socket,
        invitations: Invitations::new(name.clone()),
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
    let mut last_stop = None;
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
                PollFd::from_borrowed_fd(lines.as_fd(), PollFlags::IN),
                PollFd::from_borrowed_fd(stops.as_fd(), PollFlags::IN),
                PollFd::from_borrowed_fd(outcomes.as_fd(), PollFlags::IN),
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
        while let Some(line) = next::<HearingLine>(&mut lines)? {
            if line.is_some_and(|line| line.r#final) {
                program.link.person_spoke();
            }
        }
        // A person's stop calls the plan off here, and the others are told.
        while let Some(stop) = next::<GateStop>(&mut stops)? {
            let Some(stop) = stop else {
                continue;
            };
            if monotonic_us().saturating_sub(stop.at_us) <= 1_000_000
                && last_stop.as_deref() != Some(stop.id.as_str())
            {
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
        program.radio(&on_link)?;
        program.serve(&mut server)?;
        let out = program.invitations.tick(now());
        program.carry(out);
        program.say();
    }
}
