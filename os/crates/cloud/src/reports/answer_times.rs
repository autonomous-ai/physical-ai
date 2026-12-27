//! Local report only. Nothing from this reader goes to the broker or a file.
//! The line, decision and speaker ask have different ids. An answer can have
//! several asks, and a sound can arrive before the decision that names it.
use pai_bus::{Bus, Subscriber};
use pai_msgs::{
    ActProgress, ActSort, HearingLine, MindCause, MindDecision, OpenedBy, SpeakerPlayed,
};
use serde::Deserialize;
use std::collections::VecDeque;
use std::io::{self, Write};
use std::time::Duration;

const READER: &str = "cloud_answer_times";
// Bound the scratch space for unrelated sounds, lines and repeated decisions.
// This is not a timeout. The mind says when the whole answer is over.
const HISTORY: usize = 256;

// Skip the transcript, speaker, face and other fields even at deserialization.
#[derive(Deserialize)]
struct Line {
    line: String,
    r#final: bool,
    start_us: u64,
    sound: Option<Sound>,
    opened: Option<OpenedBy>,
}

#[derive(Deserialize)]
struct Sound {
    for_ms: u32,
}

struct Answer {
    id: String,
    line: String,
    over: bool,
    counted: bool,
}

#[derive(Default)]
struct Times {
    lines: VecDeque<(String, Option<u64>)>,
    asks: VecDeque<(String, String)>,
    first: VecDeque<(String, u64)>,
    answers: VecDeque<Answer>,
}

fn remember<T>(history: &mut VecDeque<T>, value: T) {
    if history.len() == HISTORY {
        history.pop_front();
    }
    history.push_back(value);
}

impl Times {
    fn line(&mut self, line: Line) {
        if !line.r#final {
            return;
        }
        // A second transcription is still the same sound.
        let end = match (line.opened, line.sound) {
            (Some(OpenedBy::Typed), _) => None,
            (_, Some(sound)) => line.start_us.checked_add(u64::from(sound.for_ms) * 1_000),
            _ => return,
        };
        self.lines.retain(|(id, _)| id != &line.line);
        remember(&mut self.lines, (line.line, end));
    }

    fn decision(&mut self, d: MindDecision, out: &mut impl Write) -> io::Result<()> {
        if d.cause != MindCause::Line {
            return Ok(());
        }
        let over = d.over.is_some() || !d.said;
        if let Some(one) = self.answers.iter_mut().find(|a| a.id == d.id) {
            one.over |= over;
        } else if d.said || d.quiet.as_deref() == Some("unsaid") {
            // A deliberate silence is not a lost answer. An answer the voice
            // couldn't begin is told again as unsaid (mind/src/lib.rs).
            if self.answers.len() == HISTORY
                && let Some(mut oldest) = self.answers.pop_front()
            {
                oldest.finish(&self.lines, None, out)?;
            }
            self.answers.push_back(Answer {
                id: d.id,
                line: d.cause_id,
                over,
                counted: false,
            });
        }
        Ok(())
    }

    fn progress(&mut self, act: ActProgress) {
        if act.kind == ActSort::Speech
            && let Some(cause) = act.cause
        {
            self.asks.retain(|(ask, _)| ask != &act.id);
            remember(&mut self.asks, (act.id, cause));
        }
    }

    fn played(&mut self, sound: SpeakerPlayed) {
        // An end with no samples, and a later block after a missing first
        // block, cannot tell us when the answer first sounded.
        if sound.from == 0
            && sound.to > 0
            && let Some(ask) = sound.of
            && !self.first.iter().any(|(id, _)| *id == ask)
        {
            remember(&mut self.first, (ask, sound.start_us));
        }
    }

    fn report(&mut self, gone: bool, out: &mut impl Write) -> io::Result<()> {
        for answer in self.answers.iter_mut().filter(|a| !a.counted) {
            let start = self
                .asks
                .iter()
                .filter(|(_, cause)| cause == &answer.id)
                .filter_map(|(ask, _)| self.first.iter().find(|(id, _)| id == ask))
                .map(|(_, at)| *at)
                .min();
            if gone
                || answer.over
                || start.is_some() && self.lines.iter().any(|(l, _)| l == &answer.line)
            {
                answer.finish(&self.lines, start, out)?;
            }
        }
        Ok(())
    }
}

impl Answer {
    fn finish(
        &mut self,
        lines: &VecDeque<(String, Option<u64>)>,
        start: Option<u64>,
        out: &mut impl Write,
    ) -> io::Result<()> {
        if self.counted {
            return Ok(());
        }
        self.counted = true;
        let end = match lines.iter().find(|(id, _)| id == &self.line) {
            Some((_, Some(end))) => Some(*end),
            Some((_, None)) => return Ok(()), // typed, no speech to time
            None => None,
        };
        match start.zip(end).and_then(|(at, end)| at.checked_sub(end)) {
            Some(us) => writeln!(out, "{}", us / 1_000),
            None => writeln!(out, "-1"),
        }
    }
}

struct Reader {
    decisions: Subscriber,
    lines: Subscriber,
    progress: Subscriber,
    played: Subscriber,
    times: Times,
}

impl Reader {
    fn new(bus: &Bus) -> io::Result<Self> {
        let subscribe = |topic, kind| bus.subscribe_typed(topic, READER, kind);
        Ok(Self {
            lines: subscribe(HearingLine::TOPIC, HearingLine::TYPE)?,
            progress: subscribe(ActProgress::TOPIC, ActProgress::TYPE)?,
            played: subscribe(SpeakerPlayed::TOPIC, SpeakerPlayed::TYPE)?,
            decisions: subscribe(MindDecision::TOPIC, MindDecision::TYPE)?,
            times: Times::default(),
        })
    }

    fn read(&mut self, out: &mut impl Write) -> io::Result<()> {
        // Take the decisions first. Before declaring a loss, drain all the
        // evidence that preceded the end, even if queued on other sockets.
        while let Some(msg) = self.decisions.recv(Duration::ZERO)? {
            if msg.publisher_restarted {
                // The previous mind cannot finish these. Still drain its queued audio.
                for previous in &mut self.times.answers {
                    previous.over = true;
                }
            }
            if let Ok(d) = msg.parse::<MindDecision>()
                && d.check().is_ok()
            {
                self.times.decision(d, out)?;
            }
        }
        while let Some(msg) = self.lines.recv(Duration::ZERO)? {
            if let Ok(line) = msg.parse::<Line>() {
                self.times.line(line);
            }
        }
        while let Some(msg) = self.progress.recv(Duration::ZERO)? {
            if let Ok(act) = msg.parse::<ActProgress>()
                && act.check().is_ok()
            {
                self.times.progress(act);
            }
        }
        while let Some(msg) = self.played.recv(Duration::ZERO)? {
            if let Ok(sound) = msg.parse::<SpeakerPlayed>()
                && sound.check().is_ok()
            {
                self.times.played(sound);
            }
        }
        self.times.report(self.decisions.source_gone(), out)
    }
}

/// One line per spoken answer on the local bus, milliseconds or -1 if lost.
pub fn run(root: &str, mut out: impl Write) -> io::Result<()> {
    let bus = Bus::new(root)?;
    let mut reader = Reader::new(&bus)?;
    loop {
        pai_bus::wait(
            [
                &reader.decisions,
                &reader.lines,
                &reader.progress,
                &reader.played,
            ],
            bus.looks_every(),
        )?;
        reader.read(&mut out)?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn line(id: &str) -> Value {
        json!({"line":id,"final":true,"start_us":1_000_000,"sound":{"for_ms":500},
               "words":"PRIVATE WORDS","called":{"open":false}})
    }

    fn answer(id: &str, line: &str) -> Value {
        json!({"id":id,"cause":"line","cause_id":line,"said":true})
    }

    fn played(ask: &str, at: u64) -> Value {
        json!({"of":ask,"start_us":at,"end_us":at+20_000,"from":0,"to":480,"level":0.5})
    }

    #[test]
    fn one_number_for_the_first_sound_and_one_for_an_answer_lost_before_it_began() {
        let root = tempfile::tempdir().unwrap();
        let bus = Bus::new(root.path()).unwrap();
        let mut reader = Reader::new(&bus).unwrap();
        let [mut lines, mut decisions, mut acts, mut sounds] = [
            (HearingLine::TOPIC, HearingLine::declaration()),
            (MindDecision::TOPIC, MindDecision::declaration()),
            (ActProgress::TOPIC, ActProgress::declaration()),
            (SpeakerPlayed::TOPIC, SpeakerPlayed::declaration()),
        ]
        .map(|(topic, decl)| bus.publisher_declared(topic, &decl, "test").unwrap());
        let send = |topic: &mut pai_bus::Publisher, data: Value| {
            topic.publish_json(pai_bus::monotonic_us(), &data).unwrap();
        };
        let mut output = vec![];
        let mut d = answer("answer", "one");
        send(&mut lines, line("one"));
        send(&mut decisions, d.clone());
        send(&mut sounds, played("music", 1_510_000));
        send(&mut sounds, played("ask", 1_702_999));
        reader.read(&mut output).unwrap();
        assert!(output.is_empty());
        // The bridge can be last. Its own time isn't when the card played.
        let speech = |ask| {
            serde_json::to_value(ActProgress::started(
                (ask, Some("answer")),
                ActSort::Speech,
                "say".to_owned(),
                2_000_000,
                0,
            ))
            .unwrap()
        };
        send(&mut acts, speech("ask"));
        reader.read(&mut output).unwrap();
        assert_eq!(output, b"202\n");
        send(&mut lines, line("one"));
        send(&mut acts, speech("next"));
        send(&mut sounds, played("next", 2_502_000));
        d["over"] = json!("whole");
        send(&mut decisions, d);
        send(&mut lines, line("two"));
        let mut lost = answer("lost", "two");
        send(&mut decisions, lost.clone());
        let waiting = ActProgress::waits(
            ("silent", Some("lost")),
            ActSort::Speech,
            "say".into(),
            1_999_000,
        );
        send(&mut acts, serde_json::to_value(waiting).unwrap());
        send(
            &mut sounds,
            json!({"of":"silent","from":0,"to":0,"start_us":2_000_000,
            "end_us":2_000_000,"level":0.0,"ended":"failed"}),
        );
        lost["said"] = json!(false);
        lost["quiet"] = json!("unsaid");
        send(&mut decisions, lost.clone());
        send(&mut decisions, lost);
        reader.read(&mut output).unwrap();
        assert_eq!(output, b"202\n-1\n");
    }

    #[test]
    fn a_cut_after_sound_keeps_its_wait_and_a_missing_first_block_is_lost() {
        let mut times = Times::default();
        let mut out = vec![];
        for (id, ask, start, from) in [
            ("short", "q1", 1_500_099, 0),
            ("gap", "q2", 1_600_000, 480),
            ("early", "q3", 1_499_999, 0),
        ] {
            let mut block = played(ask, start);
            block["from"] = json!(from);
            block["to"] = json!(from + 480);
            times.played(serde_json::from_value(block).unwrap());
            times.progress(ActProgress::started(
                (ask, Some(id)),
                ActSort::Speech,
                "say".into(),
                start,
                0,
            ));
            times.line(serde_json::from_value(line(id)).unwrap());
            let mut d = answer(id, id);
            d["over"] = json!("cut");
            times
                .decision(serde_json::from_value(d).unwrap(), &mut out)
                .unwrap();
        }
        times.report(false, &mut out).unwrap();
        assert_eq!(out, b"0\n-1\n-1\n");
    }

    #[test]
    fn neither_a_remark_nor_deliberate_quiet_nor_typing_is_a_spoken_answer() {
        let mut times = Times::default();
        let mut out = vec![];
        let mut typed = line("typed");
        typed["opened"] = json!("typed");
        typed["sound"] = Value::Null;
        times.line(serde_json::from_value(typed).unwrap());
        for d in [
            json!({"id":"remark","cause":"moment","cause_id":"m","said":true}),
            json!({"id":"quiet","cause":"line","cause_id":"l","said":false,"quiet":"acted"}),
            answer("keyboard", "typed"),
            answer("unfinished", "spoken"),
        ] {
            times
                .decision(serde_json::from_value(d).unwrap(), &mut out)
                .unwrap();
        }
        times.line(serde_json::from_value(line("spoken")).unwrap());
        times.report(false, &mut out).unwrap();
        assert!(out.is_empty());
        // No last decision ever came. Losing the writer still closes the count.
        times.report(true, &mut out).unwrap();
        times.report(true, &mut out).unwrap();
        assert_eq!(out, b"-1\n");
    }
}
