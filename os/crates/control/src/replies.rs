//! A model reply may go to a paired computer with speech only if the owner
//! asked and was alone throughout the answer. Never infer ownership from a
//! name, a familiar face, a publisher's scope or who happens to be here now.
use crate::{
    server::Shared,
    watch::{Out, SaidTo},
};
use pai_bus::{Bus, Writer};
use pai_msgs::{
    ActProgress, ActSort, ActStatus, LineBy, LineSource, MindCause, MindDecision, SaidLine,
    SlideState, WorldEventKind, WorldState, WorldView,
};
use serde_json::json;
use std::{collections::VecDeque, io, sync::Arc};

const LASTS: u64 = WorldState::LASTS.as_micros() as u64;
// Speech is serial. Allow a short burst between snapshots without keeping
// unbounded starts for exact lines, which never need a reply.
const QUEUE: usize = 8;
const WORLD: &[Writer] = &[Writer::new("pai-world.service", "pai")];
const SPEAK: &[Writer] = &[Writer::new("pai-speak.service", "pai")];

#[derive(Default)]
struct Audience {
    // The same face and the same memory id on every snapshot since 'since'.
    alone: Option<(u64, String)>,
    since: u64,
    last: u64,
    starts: VecDeque<(String, u64, String)>,
    // Decision id and the question it may answer. None is a permanent veto.
    decisions: VecDeque<(String, Option<String>)>,
    lines: VecDeque<(SaidLine, u64)>,
}

fn alone(view: &WorldView) -> Option<(u64, &str)> {
    let s = &view.state;
    let [one] = view.people.as_slice() else {
        return None;
    };
    if s.people_in_view != 1
        || s.known_in_view != 1
        || s.voices_recent > 1
        || s.muted
        || s.privacy != SlideState::Open
        || !one.known
        || one.photo.is_some()
    {
        return None;
    }
    let id = one
        .person
        .as_deref()
        .filter(|p| pai_msgs::known::is_person_id(p))?;
    Some((one.face.as_ref()?.n, id))
}

impl Audience {
    fn observe(&mut self, view: &WorldView, at: u64) {
        let Some((face, person)) = alone(view) else {
            *self = Self::default();
            return;
        };
        if self
            .alone
            .as_ref()
            .is_none_or(|(n, id)| *n != face || id != person)
            || at <= self.last
            || at - self.last >= LASTS
        {
            *self = Self {
                alone: Some((face, person.to_owned())),
                since: at,
                ..Self::default()
            };
        }
        self.last = at;
    }

    fn progress(&mut self, act: ActProgress) {
        if act.status == ActStatus::Started
            && act.kind == ActSort::Speech
            && act.began
            && pai_msgs::is_id(&act.id)
            && act.at_us >= self.since
            && !self.starts.iter().any(|(id, ..)| *id == act.id)
            && let Some(cause) = act.cause.filter(|id| pai_msgs::is_id(id))
        {
            if self.starts.len() == QUEUE {
                self.starts.pop_front();
            }
            self.starts.push_back((act.id, act.at_us, cause));
        }
    }

    // A sign-in may be marked only after an ordinary opening sentence.
    // Wait for the final decision. A withheld decision cannot be undone.
    fn decided(&mut self, d: MindDecision) {
        let veto = d.withheld.is_some()
            || d.check().is_err()
            || d.cause != MindCause::Line
            || !d.said
            || !d.also.is_empty();
        if !veto && d.over.is_none() {
            return;
        }
        if let Some((_, question)) = self.decisions.iter_mut().find(|(id, _)| *id == d.id) {
            if veto || question.as_ref() != Some(&d.cause_id) {
                *question = None;
            }
            return;
        }
        if self.decisions.len() == QUEUE {
            self.decisions.pop_front();
        }
        self.decisions
            .push_back((d.id, (!veto).then_some(d.cause_id)));
    }

    fn decision(&self, id: &str) -> Option<&Option<String>> {
        self.decisions
            .iter()
            .find(|(decision, _)| decision == id)
            .map(|(_, question)| question)
    }

    fn line(&mut self, line: SaidLine, at: u64) {
        if line.by == LineBy::Lamp
            && line.source == LineSource::Reply
            && line.own.is_none()
            && !line.text.trim().is_empty()
            && !pai_care::said_harm(&line.text)
        {
            if self.lines.len() == QUEUE {
                self.lines.pop_front();
            }
            self.lines.push_back((line, at));
        }
    }

    fn allowed(
        &mut self,
        view: &WorldView,
        line: SaidLine,
        end: u64,
        owner: impl FnOnce(&str) -> bool,
    ) -> Option<Out> {
        let (face, person) = self.alone.as_ref()?;
        let ask = line.ask.as_deref()?;
        let index = self.starts.iter().position(|(id, ..)| id == ask)?;
        let (_, start, cause) = self.starts.remove(index)?;
        if !(self.since..=end).contains(&start) || end > self.last || self.last - end >= LASTS {
            return None;
        }
        let question = line.answers.as_deref().filter(|id| pai_msgs::is_id(id))?;
        if self.decision(&cause)?.as_deref()? != question {
            return None;
        }
        let history = view.happened.as_ref()?;
        let mut matches = history.entries.iter().filter(|entry| {
            entry.kind == WorldEventKind::Heard && entry.r#ref.as_deref() == Some(question)
        });
        let entry = matches.next()?;
        let heard = entry.heard.as_ref()?;
        if matches.next().is_some()
            || entry.at_us > start
            || entry.face.as_ref()?.n != *face
            || heard.care
            || heard.words_unknown
            || !matches!(heard.said_by(), pai_msgs::SaidBy::Somebody { .. })
            || history
                .forgot_us
                .is_some_and(|forgot| entry.at_us <= forgot)
            || heard.person.as_ref() != Some(person)
            || !owner(person)
        {
            return None;
        }
        let mut fields = json!({"text":line.text,"by":"lamp","source":"reply"});
        if line.cut {
            fields["cut"] = json!(true);
        }
        Some(Out::Said {
            fields,
            to: SaidTo::Everyone,
        })
    }
    fn take(
        &mut self,
        snapshot: pai_bus::Message,
        progress: &mut pai_bus::Subscriber,
        lines: &mut pai_bus::Subscriber,
        decisions: &mut pai_bus::Subscriber,
        owner: impl Fn(&str) -> bool,
    ) -> io::Result<Vec<Out>> {
        let at = snapshot.header.at_us;
        let view = snapshot.parse::<WorldView>()?;
        if view.check().is_err()
            || pai_bus::monotonic_us()
                .checked_sub(at)
                .is_none_or(|age| age >= LASTS)
        {
            *self = Self::default();
            return Ok(vec![]);
        }
        if snapshot.gap != 0 || snapshot.publisher_restarted {
            *self = Self::default();
        }
        self.observe(&view, at);
        let mut budget = 128;
        while let Some(event) = progress.recv_queued(&mut budget)? {
            if event.gap != 0 || event.publisher_restarted {
                *self = Self::default();
            }
            self.progress(event.parse()?);
        }
        while let Some(line) = lines.recv_queued(&mut budget)? {
            if line.gap != 0 || line.publisher_restarted {
                *self = Self::default();
            }
            self.line(line.parse()?, line.header.at_us);
        }
        while let Some(decision) = decisions.recv_queued(&mut budget)? {
            if decision.gap != 0 || decision.publisher_restarted {
                *self = Self::default();
            }
            self.decided(decision.parse()?);
        }
        if budget == 0 || self.alone.is_none() {
            *self = Self::default();
            return Ok(vec![]);
        }
        let mut outs = vec![];
        while self.lines.front().is_some_and(|(_, end)| *end <= at) {
            let (line, end) = self.lines.front().expect("line just checked");
            if at - *end < LASTS
                && self.starts.iter().any(|(id, _, cause)| {
                    Some(id) == line.ask.as_ref() && self.decision(cause).is_none()
                })
            {
                break;
            }
            let (line, end) = self.lines.pop_front().expect("line just checked");
            if let Some(out) = self.allowed(&view, line, end, &owner)
                && pai_bus::monotonic_us().saturating_sub(end) < LASTS
            {
                outs.push(out);
            }
        }
        Ok(outs)
    }
}

// Read every snapshot, independently of the mood reader's repeat suppression.
// Drain starts before answers. Wait for a snapshot at or after the line's end
// so a delayed snapshot showing a visitor cannot be overtaken by that line.
pub(crate) fn start(bus: &Bus, shared: Arc<Shared>) -> io::Result<()> {
    let mut world = bus.subscribe_from(WorldState::TOPIC, "replies", WorldState::TYPE, WORLD)?;
    let mut progress =
        bus.subscribe_from(ActProgress::TOPIC, "replies", ActProgress::TYPE, SPEAK)?;
    let mut lines = bus.subscribe_from(SaidLine::TOPIC, "replies", SaidLine::TYPE, SPEAK)?;
    let mut decisions = bus.subscribe_from(
        MindDecision::TOPIC,
        "replies",
        MindDecision::TYPE,
        MindDecision::WRITERS,
    )?;
    let bus = bus.clone();
    std::thread::spawn(move || {
        let mut audience = Audience::default();
        loop {
            let snapshot = match world.recv(WorldState::LASTS) {
                Ok(Some(snapshot)) => snapshot,
                missed => {
                    audience = Audience::default();
                    if missed.is_err() {
                        std::thread::sleep(WorldState::EVERY);
                    }
                    continue;
                }
            };
            match audience.take(snapshot, &mut progress, &mut lines, &mut decisions, |id| {
                shared.wants_replies() && is_owner(&bus, id)
            }) {
                Ok(outs) if !outs.is_empty() => shared.deliver(outs),
                Ok(_) => (),
                Err(_) => audience = Audience::default(),
            }
        }
    });
    Ok(())
}

// A fresh yes from memory for this answer alone. No name or history,
// and no cached decision that could outlive a forget.
fn is_owner(bus: &Bus, person: &str) -> bool {
    let Ok(mut client) = pai_bus::service::Client::new_private_from(
        bus,
        "memory/recall",
        "pai_msgs/Recall",
        "control",
        pai_msgs::memory_told::MEMORY_WRITERS,
    ) else {
        return false;
    };
    client
        .call(
            &pai_bus::service::call_id("control"),
            &json!({"is_owner":person}),
            WorldState::EVERY,
        )
        .is_ok_and(|answer| answer == json!({"owner":true}))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PERSON: &str = "p-0000000000000011";
    const OTHER: &str = "p-0000000000000022";

    fn room() -> WorldView {
        let view: WorldView = serde_json::from_value(json!({
            "people_in_view":1,"known_in_view":1,"facing_lamp":1,
            "someone_talking":false,"talking_to":"lamp","voices_recent":1,
            "conversation_open":true,"window_left_ms":0,"tasks_running":0,
            "privacy":"open","muted":false,"quiet_hours":false,"room":"quiet","seq":1,"at_ms":1,
            "people":[{"track":"f1","face":{"n":5,"ids":["f1"]},"known":true,"person":PERSON,
                      "near":true,"facing":true,"speaking":false,"here_s":8}],
            "happened":{"n":1,"entries":[{"n":1,"kind":"heard","at_us":10,"since_us":1,
                "ref":"q","face":{"n":5},"heard":{"words":"What time is it?",
                "face":"f1","person":PERSON,"faced":true}}]}
        }))
        .unwrap();
        view.check().unwrap();
        view
    }

    fn reply() -> SaidLine {
        serde_json::from_value(json!({"text":"It is four","by":"lamp","source":"reply",
            "ask":"a","answers":"q","cut":true}))
        .unwrap()
    }

    fn decision() -> MindDecision {
        serde_json::from_value(
            json!({"id":"d","cause":"line","cause_id":"q","said":true,"over":"cut"}),
        )
        .unwrap()
    }

    fn speaking() -> Audience {
        let mut audience = Audience::default();
        audience.observe(&room(), 12);
        audience.decided(decision());
        audience.progress(ActProgress::started(
            ("a", Some("d")),
            ActSort::Speech,
            "say".into(),
            15,
            0,
        ));
        audience
    }

    #[test]
    fn a_plain_question_after_a_private_talk_is_private_until_the_context_clears() {
        use pai_msgs::memory_record::Withheld;
        for reason in [Withheld::Care, Withheld::Forgot, Withheld::BetweenUs] {
            let mut audience = speaking();
            audience.decisions.clear();
            let mut d = decision();
            d.withheld = Some(reason);
            audience.decided(d);
            audience.observe(&room(), 24);
            // No care flag on this question. Only the mind knows its context.
            assert!(
                audience
                    .allowed(&room(), reply(), 22, |_| panic!("no lookup"))
                    .is_none()
            );
            let mut fresh = decision();
            fresh.id = "fresh".into();
            fresh.cause_id = "next".into();
            audience.decided(fresh);
            audience.progress(ActProgress::started(
                ("b", Some("fresh")),
                ActSort::Speech,
                "say".into(),
                35,
                0,
            ));
            let mut later = room();
            let entry = &mut later.happened.as_mut().unwrap().entries[0];
            entry.r#ref = Some("next".into());
            entry.at_us = 30;
            audience.observe(&later, 44);
            let mut line = reply();
            line.ask = Some("b".into());
            line.answers = Some("next".into());
            assert!(audience.allowed(&later, line, 42, |_| true).is_some());
        }
    }

    #[test]
    fn a_withheld_sign_in_cannot_be_released_even_by_a_later_unmarked_decision() {
        let mut audience = speaking();
        audience.decisions.clear();
        let mut notice = decision();
        notice.over = None;
        audience.decided(notice.clone());
        notice.withheld = Some(pai_msgs::memory_record::Withheld::SignIn);
        audience.decided(notice);
        audience.decided(decision());
        audience.observe(&room(), 24);
        let mut code = reply();
        code.text = "Your example code is 000000".to_owned();
        assert!(
            audience
                .allowed(&room(), code, 22, |_| panic!("no lookup"))
                .is_none()
        );
    }

    #[test]
    fn no_decision_an_open_answer_or_another_questions_decision_stays_private() {
        for change in 0..5 {
            let mut audience = speaking();
            audience.decisions.clear();
            let mut d = decision();
            match change {
                0 => (),
                1 => d.over = None,
                2 => d.id = "other".into(),
                3 => d.cause_id = "other".into(),
                _ => d.also.push("other".into()),
            }
            if change != 0 {
                audience.decided(d);
            }
            audience.observe(&room(), 24);
            assert!(
                audience
                    .allowed(&room(), reply(), 22, |_| panic!("no lookup"))
                    .is_none()
            );
        }
    }

    #[test]
    fn one_long_cut_reply_no_identity_and_no_repeat() {
        let mut audience = speaking();
        let view = room();
        for second in 1..=76 {
            audience.observe(&view, second * 1_000_000);
        }
        let end = 75_999_999;
        assert_eq!(
            audience.allowed(&view, reply(), end, |id| id == PERSON),
            Some(Out::Said {
                fields: json!({"text":"It is four","by":"lamp","source":"reply","cut":true}),
                to: SaidTo::Everyone
            })
        );
        assert!(audience.allowed(&view, reply(), end, |_| true).is_none());
    }

    #[test]
    fn a_visitor_or_lost_snapshot_in_the_middle_cannot_be_repaired_by_a_good_end() {
        for change in 0..8 {
            let mut audience = speaking();
            let mut middle = room();
            match change {
                0 => middle.state.people_in_view = 2,
                1 => middle.state.privacy = SlideState::Closed,
                2 => middle.state.muted = true,
                3 => middle.people[0].known = false,
                4 => middle.people[0].person = Some(OTHER.to_owned()),
                5 => middle.people[0].face.as_mut().unwrap().n += 1,
                6 => middle.people.clear(),
                _ => middle.state.voices_recent = 2,
            }
            audience.observe(&middle, 18);
            audience.observe(&room(), 24);
            assert!(
                audience.allowed(&room(), reply(), 22, |_| true).is_none(),
                "{change}"
            );
        }
        let mut audience = speaking();
        audience.observe(&room(), 12 + LASTS);
        assert!(
            audience
                .allowed(&room(), reply(), 11 + LASTS, |_| true)
                .is_none()
        );
    }

    #[test]
    fn only_the_owners_own_question_and_its_spoken_answer() {
        for change in 0..11 {
            let mut audience = speaking();
            let mut view = room();
            let mut line = reply();
            let question = &mut view.happened.as_mut().unwrap().entries[0];
            let heard = question.heard.as_mut().unwrap();
            match change {
                0 => line.answers = None,
                1 => line.answers = Some("different".into()),
                2 => line.ask = Some("different".into()),
                3 => heard.person = Some(OTHER.to_owned()),
                4 => heard.person = None,
                5 => question.face = None,
                6 => heard.care = true,
                7 => heard.face = None,
                8 => question.at_us = 16,
                9 => view.happened = None,
                _ => question.face.as_mut().unwrap().n += 1,
            }
            audience.observe(&view, 24);
            assert!(
                audience
                    .allowed(&view, line, 22, |_| panic!("must not ask memory"))
                    .is_none(),
                "{change}"
            );
        }
        let mut audience = speaking();
        audience.observe(&room(), 24);
        assert!(audience.allowed(&room(), reply(), 22, |_| false).is_none());
    }

    #[test]
    fn a_remark_or_non_model_line_is_not_a_reply() {
        let mut audience = speaking();
        for change in 0..4 {
            let mut line = reply();
            match change {
                0 => line.own = Some(pai_msgs::OwnLine::Reminder),
                1 => line.source = LineSource::Exact,
                2 => line.by = LineBy::Skill,
                _ => line.text.clear(),
            }
            audience.line(line, 22);
        }
        assert!(audience.lines.is_empty());
        audience.line(reply(), 22);
        assert_eq!(audience.lines.len(), 1);
    }

    // Actual datagrams, with only the kernel's service names supplied by the test.
    #[test]
    fn bus_waits_for_the_next_snapshot_and_refuses_another_writer() {
        use std::sync::Mutex;
        let root = std::env::temp_dir().join(format!(
            "pc-replies-{}-{}",
            std::process::id(),
            pai_bus::monotonic_us()
        ));
        let bus = Bus::new(&root).unwrap();
        let unit = Arc::new(Mutex::new(SPEAK[0].unit));
        let read = |topic: &str, kind: &'static str, writer: &'static [Writer]| {
            let unit = unit.clone();
            const W: &[Writer] = &[Writer::new(WORLD[0].unit, "root")];
            const M: &[Writer] = &[Writer::new(MindDecision::WRITERS[0].unit, "root")];
            const S: &[Writer] = &[Writer::new(SPEAK[0].unit, "root")];
            bus.subscribe_from_naming(
                topic,
                "replies",
                kind,
                if writer == WORLD {
                    W
                } else if writer == SPEAK {
                    S
                } else {
                    M
                },
                Box::new(move |_| {
                    Some(pai_bus::caller::Caller {
                        unit: Some(
                            if writer != SPEAK {
                                writer[0].unit
                            } else {
                                *unit.lock().unwrap()
                            }
                            .into(),
                        ),
                        uid: 0,
                        pid: std::process::id(),
                    })
                }),
            )
            .unwrap()
        };
        let mut world = read(WorldState::TOPIC, WorldState::TYPE, WORLD);
        let mut progress = read(ActProgress::TOPIC, ActProgress::TYPE, SPEAK);
        let mut lines = read(SaidLine::TOPIC, SaidLine::TYPE, SPEAK);
        let mut decisions = read(
            MindDecision::TOPIC,
            MindDecision::TYPE,
            MindDecision::WRITERS,
        );
        let mut mind = bus
            .publisher_declared(MindDecision::TOPIC, &MindDecision::declaration(), "mind")
            .unwrap();
        let mut rooms = bus
            .publisher_declared(WorldState::TOPIC, &WorldState::declaration(), "lamp_world")
            .unwrap();
        let mut acts = bus
            .publisher_declared(ActProgress::TOPIC, &ActProgress::declaration(), "speak")
            .unwrap();
        let mut said = bus
            .publisher_declared(SaidLine::TOPIC, &SaidLine::declaration(), "speak")
            .unwrap();
        let mut audience = Audience::default();
        let mut tick = |time, gap| {
            rooms.publish_json(time, &room()).unwrap();
            let mut snapshot = world.recv(WorldState::EVERY).unwrap().unwrap();
            snapshot.gap = gap;
            audience
                .take(snapshot, &mut progress, &mut lines, &mut decisions, |id| {
                    id == PERSON
                })
                .unwrap()
        };
        let t = pai_bus::monotonic_us() - 5000;
        assert!(tick(t, 0).is_empty());
        for i in 1..=3 {
            let start = t + 1000 * i;
            *unit.lock().unwrap() = if i == 1 {
                "pai-skills.service"
            } else {
                SPEAK[0].unit
            };
            let began =
                ActProgress::started(("a", Some("d")), ActSort::Speech, "say".into(), start, 0);
            acts.publish_json(start, &began).unwrap();
            said.publish_json(start + 200, &reply()).unwrap();
            // The reply arrived before the last room update for this speech.
            assert!(tick(start + 100, 0).is_empty());
            let sent = tick(start + 300, u64::from(i == 2));
            assert!(sent.is_empty());
            if i == 3 {
                mind.publish_json(start + 400, &decision()).unwrap();
                assert_eq!(tick(start + 500, 0).len(), 1);
            }
        }
    }
}
