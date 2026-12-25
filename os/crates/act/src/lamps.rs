//! Lamps acting together (`docs/lamps.md`): the asks this layer carries to
//! `pai-lamps`, and the plan two lamps agreed. `pai-lamps` keeps the
//! invitations and says the plan on `lamps/plan`; at its `start_us` the
//! plan's acts go as one turn under the ask that agreed to it, weighed like
//! any other act. A plan called off has its acts taken back. Nothing here
//! waits on the network.

use std::{collections::VecDeque, io, time::Duration};

use pai_bus::{Bus, service::Client};
use pai_msgs::{ActRequest, LampsActKind, LampsAsk, LampsPlan, LampsPlanState};
use serde_json::{Value, json};

use crate::{ACT_WAIT, Act, BUS_NAME, Ended, Replied, Went, held, taken, turns};

/// How many asks and plans are remembered.
const KEPT: usize = 32;

/// An agreed plan's acts, waiting for its start.
struct Pending {
    code: String,
    start_us: u64,
    acts: Vec<ActRequest>,
}

/// What a word of a plan asks of this layer.
pub(crate) enum Heard {
    /// Nothing more to do now: an agreed plan waits, or nothing changed.
    Nothing,
    /// The plan is off: each of these acts, if it went, is taken back.
    Off(Vec<ActRequest>),
}

/// The asks sent to `pai-lamps` and the plan agreed under one of them.
#[derive(Default)]
pub(crate) struct Together {
    asked: VecDeque<ActRequest>,
    pending: Vec<Pending>,
    /// The acts that went, by plan code, so a plan called off takes them back.
    went: VecDeque<(String, Vec<ActRequest>)>,
}

impl Together {
    /// `request`, as its turn left it, is on its way to `pai-lamps`.
    pub fn sent(&mut self, request: ActRequest) {
        self.asked.push_back(request);
        if self.asked.len() > KEPT {
            self.asked.pop_front();
        }
    }

    /// The ask under `id`, if it is one of the lamps'.
    pub fn ask(&self, id: &str) -> Option<&ActRequest> {
        self.asked.iter().find(|request| request.id == id)
    }

    /// A word of `lamps/plan`. An agreed one under an ask of this lamp's
    /// waits for its start; one under no ask known here (this program started
    /// again since) is left alone.
    pub fn plan(&mut self, plan: &LampsPlan) -> Heard {
        if plan.state != LampsPlanState::Agreed {
            self.pending.retain(|pending| pending.code != plan.code);
            let Some(at) = self.went.iter().position(|(code, _)| *code == plan.code) else {
                return Heard::Nothing;
            };
            let went = self.went.remove(at).map(|(_, acts)| acts);
            return match went {
                Some(acts) if plan.state == LampsPlanState::Off => Heard::Off(acts),
                _ => Heard::Nothing,
            };
        }
        if self.went.iter().any(|(code, _)| *code == plan.code) {
            return Heard::Nothing;
        }
        let Some(ask) = self.ask(&plan.ask) else {
            return Heard::Nothing;
        };
        let acts = acts_of(plan, ask);
        self.pending.retain(|pending| pending.code != plan.code);
        self.pending.push(Pending {
            code: plan.code.clone(),
            start_us: plan.start_us,
            acts,
        });
        if self.pending.len() > KEPT {
            self.pending.remove(0);
        }
        Heard::Nothing
    }

    /// The acts whose start has come at `now_us`.
    pub fn due(&mut self, now_us: u64) -> Vec<ActRequest> {
        let (due, waits): (Vec<_>, Vec<_>) = std::mem::take(&mut self.pending)
            .into_iter()
            .partition(|pending| pending.start_us <= now_us);
        self.pending = waits;
        let mut acts = Vec::new();
        for pending in due {
            acts.extend(pending.acts.iter().cloned());
            self.went.push_back((pending.code, pending.acts));
            if self.went.len() > KEPT {
                self.went.pop_front();
            }
        }
        acts
    }

    /// A person's stop: what of a waiting plan it `ended` never starts.
    pub fn stop(&mut self, ended: impl Fn(&ActRequest) -> bool) {
        for pending in &mut self.pending {
            pending.acts.retain(|act| !ended(act));
        }
        self.pending.retain(|pending| !pending.acts.is_empty());
    }
}

/// This layer's part in it: `lib.rs` calls these.
impl Act {
    /// Each word of `lamps/plan` since the last look. A plan called off has
    /// its acts taken back: the body ends a move under way.
    pub(crate) fn plans_said(&mut self) {
        while let Ok(Some(message)) = self.plans.recv(Duration::ZERO) {
            let plan = match message.parse::<LampsPlan>() {
                Ok(plan) => plan,
                Err(error) => {
                    (self.note)(format!("lamps/plan not read: {error}"));
                    continue;
                }
            };
            if let Heard::Off(acts) = self.together.plan(&plan) {
                for act in acts {
                    self.take_back(&act);
                }
            }
        }
    }

    fn take_back(&mut self, act: &ActRequest) {
        // A person who calls it off sees its light go out, not ten seconds later.
        if act.action.kind == pai_msgs::ActionKind::Light {
            self.give_back(&act.id);
        }
        match self.turns.withdraw(&act.id, act.from) {
            turns::Withdrawn::Holds(turns::Device::Head) => {
                self.parts.send(turns::Ask::End {
                    id: format!("{}-off", act.id),
                    of: act.id.clone(),
                });
            }
            // A light holds no device, and no act
            // of a plan waits ([`Self::start_plans`]).
            turns::Withdrawn::Waited(_) | turns::Withdrawn::Holds(_) | turns::Withdrawn::Over => {}
        }
    }

    /// The plans whose start has come: their acts are weighed as any act is,
    /// their line, if any, judged when the ask went. One that would wait for
    /// its device doesn't: begun late it isn't together, so it ends here as
    /// `busy`, and `pai-lamps` hears so on `robot/outcome`.
    pub(crate) fn start_plans(&mut self, gate: &turns::Gate, now_us: u64) {
        for act in self.together.due(now_us) {
            if act.action.kind == pai_msgs::ActionKind::Body {
                self.turns.agreed(&act.id);
            }
            let mut taken = self.turns.request(&act, gate, &|_| Some(true), now_us);
            if matches!(taken, turns::Taken::Waits | turns::Taken::Follows) {
                self.turns.withdraw(&act.id, act.from);
                taken = turns::Taken::Passed("busy");
            }
            self.taken(&act, taken, now_us);
        }
    }

    /// `pai-lamps` refused the ask under `id`, or didn't answer, so it tells
    /// no end of it: this layer does.
    pub(crate) fn unasked(&mut self, id: &str, why: &str, now_us: u64) {
        if let Some(ended) = self.together.ask(id).and_then(Ended::of) {
            self.end(ended, Went::Dropped, why, now_us);
        }
    }
}

/// One ask of `pai-lamps`, on its own thread: a slow network holds up no
/// other part's ask, and no stop.
pub(crate) fn ask(bus: &Bus, slot: &mut Option<Client>, request: &ActRequest) -> Replied {
    let Ok(asked) = LampsAsk::of(&request.id, &request.action) else {
        return Replied::refused("bad_request");
    };
    let reply: io::Result<Value> = held(slot, || {
        Client::new_private(bus, LampsAsk::SERVICE, LampsAsk::STEM, BUS_NAME)
    })
    .and_then(|client| client.call(&request.id, &json!(asked), ACT_WAIT));
    // An invitation taken has a code, which its asker joins or stops it by.
    let code = reply
        .as_ref()
        .ok()
        .filter(|reply| reply["accepted"] == true)
        .and_then(|reply| reply["code"].as_str())
        .map(|code| json!({"code": code}));
    let replied = taken(reply, slot);
    match code {
        Some(result) => Replied {
            result: Some(result),
            ..replied
        },
        None => replied,
    }
}

/// A plan's acts as requests of the ask that agreed to it: its asker, its
/// line and its time, so a person's ask stays a person's and a stop said since
/// it holds them. A plan's type carries a move and a light and nothing else.
fn acts_of(plan: &LampsPlan, ask: &ActRequest) -> Vec<ActRequest> {
    plan.actions
        .iter()
        .filter_map(|together| {
            let name = match together.kind {
                LampsActKind::Body => "move",
                LampsActKind::Light => "light",
            };
            let mut act = ask.clone();
            act.id = format!("{}-{name}", plan.code);
            act.action = together.action();
            act.asked_by = ask.asked_by.clone().or_else(|| ask.action.answers.clone());
            act.when = None;
            act.drawn = None;
            act.piece = None;
            act.work = None;
            act.check().is_ok().then_some(act)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::{caller::Caller, service::Server};
    use pai_msgs::{GateStop, RobotOutcome, StopBy};
    use std::{path::PathBuf, time::Instant};

    fn request(value: Value) -> ActRequest {
        let request: ActRequest = serde_json::from_value(value).unwrap();
        assert_eq!(request.check(), Ok(()));
        request
    }

    /// A person's ask, through the talker, to invite the other lamps.
    fn invite(id: &str, at_us: u64) -> ActRequest {
        request(
            json!({"id": id, "at_us": at_us, "cause": "l1", "asked_by": "l1", "from": "talk",
            "action": {"kind": "lamps", "what": "nod",
                "args": {"do": "invite", "light": {"what": "warm"}}}}),
        )
    }

    fn plan(state: &str, start_us: u64) -> LampsPlan {
        let mut said = json!({"code": "5f2a", "ask": "a1", "by": "lamp-a", "with": ["lamp-b"],
            "index": 0, "of": 2, "actions": [{"kind": "body", "what": "nod"},
            {"kind": "light", "what": "warm"}], "start_us": start_us, "state": state, "at_us": 1});
        if state == "off" {
            said["why"] = json!("stopped");
        }
        let plan: LampsPlan = serde_json::from_value(said).unwrap();
        assert_eq!(plan.check(), Ok(()));
        plan
    }

    fn ids(acts: &[ActRequest]) -> Vec<&str> {
        acts.iter().map(|act| act.id.as_str()).collect()
    }

    #[test]
    fn an_agreed_plan_waits_for_its_start_under_the_ask_that_agreed_it() {
        let mut together = Together::default();
        // Under no ask of this lamp's, a plan is left alone.
        assert!(matches!(
            together.plan(&plan("agreed", 100)),
            Heard::Nothing
        ));
        assert!(together.due(200).is_empty());
        together.sent(invite("a1", 5));
        // Said again as more join: it starts once.
        together.plan(&plan("agreed", 100));
        together.plan(&plan("agreed", 100));
        assert!(together.due(99).is_empty());
        let acts = together.due(100);
        assert_eq!(ids(&acts), ["5f2a-move", "5f2a-light"]);
        for act in &acts {
            assert_eq!(act.check(), Ok(()));
            assert_eq!(
                (act.cause.as_deref(), act.asked_by.as_deref(), act.at_us),
                (Some("l1"), Some("l1"), 5)
            );
        }
        assert!(together.due(300).is_empty());
        // Once gone, the same plan said again starts nothing.
        together.plan(&plan("agreed", 100));
        assert!(together.due(300).is_empty());
        let Heard::Off(back) = together.plan(&plan("off", 100)) else {
            panic!("a plan called off takes its acts back");
        };
        assert_eq!(ids(&back), ["5f2a-move", "5f2a-light"]);
    }

    #[test]
    fn a_plan_called_off_or_stopped_before_its_start_never_starts() {
        let mut together = Together::default();
        together.sent(invite("a1", 5));
        together.plan(&plan("agreed", 100));
        assert!(matches!(together.plan(&plan("off", 100)), Heard::Nothing));
        assert!(together.due(200).is_empty());
        together.plan(&plan("agreed", 300));
        together.stop(|_| true);
        assert!(together.due(400).is_empty());
    }

    /// The layer on a bus of its own, with `pai-lamps` there and never
    /// answering.
    fn unanswered(name: &str) -> (PathBuf, Bus, Act, Server) {
        let root = PathBuf::from(format!("/tmp/pact-lamps-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let lamps = Server::bind_private_for_test(
            &bus,
            LampsAsk::SERVICE,
            LampsAsk::STEM,
            "lamps",
            LampsAsk::CALLERS,
            Caller {
                pid: 1,
                uid: 0,
                unit: Some("pai-act.service".into()),
            },
        )
        .unwrap();
        let mut act = Act::open(&bus, Box::new(|_| {})).unwrap();
        // The gate open and holding nothing.
        let now = pai_ipc::monotonic_us();
        act.senses_at = Some((now, true));
        act.hold_at = Some((now, Vec::new()));
        (root, bus, act, lamps)
    }

    /// A stop takes one look, as with no lamps: it ends the plan's move
    /// waiting to start and the move under way while `pai-lamps` holds its
    /// ask unanswered.
    #[test]
    fn a_stop_never_waits_for_the_lamps() {
        let (root, bus, mut act, _lamps) = unanswered("lamps-stop");
        let mut asks = bus
            .publisher_declared(ActRequest::TOPIC, &ActRequest::declaration(), "test")
            .unwrap();
        let now = pai_ipc::monotonic_us();
        asks.publish_json(now, &invite("a1", now)).unwrap();
        act.poll(pai_ipc::monotonic_us());
        assert!(act.together.ask("a1").is_some(), "the ask is on its way");
        act.together
            .plan(&plan("agreed", pai_ipc::monotonic_us() + 60_000_000));
        let dance = request(
            json!({"id": "d1", "at_us": now, "cause": "l2", "asked_by": "l2",
            "from": "talk", "action": {"kind": "body", "what": "nod"}}),
        );
        asks.publish_json(pai_ipc::monotonic_us(), &dance).unwrap();
        act.poll(pai_ipc::monotonic_us());
        assert!(act.turns.has("d1"));
        let at_us = pai_ipc::monotonic_us();
        let stop = GateStop {
            id: "touch-1".into(),
            by: StopBy::Touch,
            at_us,
            said_us: Some(at_us),
        };
        asks.publish_json(pai_ipc::monotonic_us(), &stop.asks())
            .unwrap();
        let before = Instant::now();
        act.poll(pai_ipc::monotonic_us());
        let took = before.elapsed();
        assert!(!act.turns.has("d1"), "the stop ended the move");
        assert!(act.together.due(u64::MAX).is_empty(), "and the plan");
        // Far under the lamps' answer, which is given [`ACT_WAIT`].
        assert!(took < ACT_WAIT / 10, "the stop took {took:?}");
        eprintln!("a stop with pai-lamps unanswering took {took:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// An agreed plan's move is weighed at its start, not before. With the
    /// head busy then, it doesn't wait to start late: it ends as busy, and
    /// never goes once the head is free.
    #[test]
    fn a_plans_move_never_starts_late() {
        let (root, bus, mut act, _lamps) = unanswered("lamps-plan");
        let mut plans = bus
            .publisher_declared(LampsPlan::TOPIC, &LampsPlan::declaration(), "test")
            .unwrap();
        let mut ends = bus
            .subscribe_typed(RobotOutcome::TOPIC, "test", RobotOutcome::TYPE)
            .unwrap();
        let now = pai_ipc::monotonic_us();
        act.together.sent(invite("a1", now));
        let start = now + 200_000;
        plans.publish_json(now, &plan("agreed", start)).unwrap();
        act.poll(now + 1);
        assert!(!act.turns.has("5f2a-move"));
        // A person's move takes the head just before the start.
        let dance = request(
            json!({"id": "d1", "at_us": now, "cause": "l2", "asked_by": "l2",
            "from": "talk", "action": {"kind": "body", "what": "laugh"}}),
        );
        let gate = act.gate(now + 2);
        let taken = act.turns.request(&dance, &gate, &|_| None, now + 2);
        assert!(matches!(taken, turns::Taken::Given(_)));
        act.poll(start);
        assert!(!act.turns.has("5f2a-move"), "nothing waits");
        let mut told = Vec::new();
        while let Ok(Some(message)) = ends.recv(Duration::ZERO) {
            let end: RobotOutcome = message.parse().unwrap();
            told.push((end.ask, end.outcome, end.why));
        }
        assert!(
            told.contains(&(
                "5f2a-move".to_owned(),
                Went::Dropped,
                Some("busy".to_owned())
            )),
            "{told:?}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A plan said agreed just before a stop and read after it, as when
    /// `pai-lamps`' "off" hasn't come: its move never takes the head, and ends
    /// as held.
    #[test]
    fn a_plan_read_after_a_stop_it_was_asked_before_never_starts() {
        let (root, bus, mut act, _lamps) = unanswered("lamps-late");
        let mut asks = bus
            .publisher_declared(ActRequest::TOPIC, &ActRequest::declaration(), "test")
            .unwrap();
        let mut plans = bus
            .publisher_declared(LampsPlan::TOPIC, &LampsPlan::declaration(), "test")
            .unwrap();
        let mut ends = bus
            .subscribe_typed(RobotOutcome::TOPIC, "test", RobotOutcome::TYPE)
            .unwrap();
        let now = pai_ipc::monotonic_us();
        act.together.sent(invite("a1", now));
        let stop = GateStop {
            id: "touch-1".into(),
            by: StopBy::Touch,
            at_us: now + 1,
            said_us: Some(now + 1),
        };
        asks.publish_json(now, &stop.asks()).unwrap();
        act.poll(now + 2);
        plans.publish_json(now, &plan("agreed", now + 3)).unwrap();
        act.poll(now + 4);
        assert!(!act.turns.has("5f2a-move"));
        let mut told = Vec::new();
        while let Ok(Some(message)) = ends.recv(Duration::ZERO) {
            let end: RobotOutcome = message.parse().unwrap();
            told.push((end.ask, end.outcome, end.why));
        }
        let held = (
            "5f2a-move".to_owned(),
            Went::Dropped,
            Some("held".to_owned()),
        );
        assert!(told.contains(&held), "{told:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A person's stop at each moment, on the lamp that invited and on the one
    /// that joined (whose ask is the mind's own, naming no line): a plan not
    /// begun never begins, and one whose move is under way loses its turn, all
    /// in the one look that reads the stop, with no word from `pai-lamps`.
    #[test]
    fn a_stop_ends_a_plan_here_before_its_start_and_during_its_move() {
        let joined = |at_us| {
            request(
                json!({"id": "a1", "at_us": at_us, "cause": "s1", "from": "thought",
                "action": {"kind": "lamps", "what": "5f2a", "args": {"do": "join"}}}),
            )
        };
        let inviting = |at_us| invite("a1", at_us);
        let asks_of: [(&str, &dyn Fn(u64) -> ActRequest); 2] =
            [("invited", &joined), ("inviter", &inviting)];
        for (who, ask) in asks_of {
            for begun in [false, true] {
                let (root, bus, mut act, _lamps) = unanswered(&format!("lamps-{who}-{begun}"));
                let mut asks = bus
                    .publisher_declared(ActRequest::TOPIC, &ActRequest::declaration(), "test")
                    .unwrap();
                let now = pai_ipc::monotonic_us();
                act.together.sent(ask(now));
                act.together.plan(&plan("agreed", now + 100));
                if begun {
                    act.poll(now + 100);
                    assert!(act.turns.has("5f2a-move"), "{who}: it moves");
                }
                let stop = GateStop {
                    id: "touch-1".into(),
                    by: StopBy::Touch,
                    at_us: now + 101,
                    said_us: Some(now + 101),
                };
                asks.publish_json(now, &stop.asks()).unwrap();
                act.poll(now + 102);
                assert!(!act.turns.has("5f2a-move"), "{who}, begun {begun}");
                assert!(
                    act.together.due(u64::MAX).is_empty(),
                    "{who}, begun {begun}"
                );
                // Said agreed again before `pai-lamps` has said it off.
                act.together.plan(&plan("agreed", now + 200));
                act.poll(now + 200);
                assert!(
                    !act.turns.has("5f2a-move"),
                    "{who}, begun {begun}, said again"
                );
                let _ = std::fs::remove_dir_all(&root);
            }
        }
    }

    /// A light given back goes to the ring with no id, so only this layer can
    /// tell its end: without one, what asked for it waits for ever.
    #[test]
    fn a_light_given_back_ends_as_it_is_sent() {
        let (root, bus, mut act, _lamps) = unanswered("lamps-settle");
        let mut ends = bus
            .subscribe_typed(RobotOutcome::TOPIC, "test", RobotOutcome::TYPE)
            .unwrap();
        let settle = request(
            json!({"id": "5f2a-light", "at_us": 1, "cause": "s1", "from": "thought",
            "action": {"kind": "light", "what": "settle"}}),
        );
        let now = pai_ipc::monotonic_us();
        let gate = act.gate(now);
        let taken = act.turns.request(&settle, &gate, &|_| None, now);
        act.taken(&settle, taken, now);
        let mut told = Vec::new();
        while let Ok(Some(message)) = ends.recv(Duration::ZERO) {
            let end: RobotOutcome = message.parse().unwrap();
            told.push((end.ask, end.outcome, end.why));
        }
        assert_eq!(told, [("5f2a-light".to_owned(), Went::Did, None)]);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Called off after its start, a plan's light goes out at once: its claim
    /// is given back. A newer light asked here since stays.
    #[test]
    fn a_plan_called_off_gives_its_light_back_unless_a_newer_one_shows() {
        for newer in [false, true] {
            let (root, bus, mut act, _lamps) = unanswered(&format!("lamps-light-{newer}"));
            let mut lights = bus
                .subscribe_typed(
                    pai_msgs::LightRequest::TOPIC,
                    "test",
                    pai_msgs::LightRequest::TYPE,
                )
                .unwrap();
            let now = pai_ipc::monotonic_us();
            act.together.sent(invite("a1", now));
            let mut agreed = plan("agreed", now + 100);
            agreed.actions =
                serde_json::from_value(json!([{"kind": "light", "what": "warm"}])).unwrap();
            act.together.plan(&agreed);
            act.poll(now + 100);
            if newer {
                let blue = request(
                    json!({"id": "s2-0", "at_us": now, "cause": "s2", "from": "thought",
                    "action": {"kind": "light", "what": "blue"}}),
                );
                let gate = act.gate(now + 101);
                let taken = act.turns.request(&blue, &gate, &|_| None, now + 101);
                act.taken(&blue, taken, now + 101);
            }
            while let Ok(Some(_)) = lights.recv(Duration::ZERO) {}
            let mut off = plan("off", now + 100);
            off.actions.clone_from(&agreed.actions);
            let Heard::Off(acts) = act.together.plan(&off) else {
                panic!("a plan begun is taken back");
            };
            for gone in &acts {
                act.take_back(gone);
            }
            let mut said = Vec::new();
            while let Ok(Some(message)) = lights.recv(Duration::ZERO) {
                said.push(message.parse::<pai_msgs::LightRequest>().unwrap());
            }
            if newer {
                assert!(said.is_empty(), "{said:?}");
            } else {
                assert_eq!(said.len(), 1, "{said:?}");
                assert_eq!(said[0].id, None);
                assert!(said[0].claim.until_us <= pai_ipc::monotonic_us());
            }
            let _ = std::fs::remove_dir_all(&root);
        }
    }
}
