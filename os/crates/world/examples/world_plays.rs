//! 45 plays on an isolated virtual lamp. See COUNT.md for the launch command.
//! Time starts before the CLI command or bus publication, ends at a matching received state.
use pai_bus::{Bus, Publisher, Subscriber, monotonic_us};
use pai_msgs::{
    AirFeel, HearingLine, HearingTurn, MemoryForgot, MemoryForgotOne, SaidLine, TurnState,
    WorldState, WorldView,
};
use serde_json::json;
use std::{collections::HashSet, path::Path, process::Command, time::Duration};

const LIMIT: u64 = 2_000_000;

fn see(states: &mut Subscriber, start: u64, test: impl Fn(&WorldView) -> bool) -> Option<u64> {
    loop {
        let left = (start + LIMIT).checked_sub(monotonic_us())?;
        let message = states.recv(Duration::from_micros(left)).unwrap()?;
        let elapsed = monotonic_us() - start;
        if elapsed > LIMIT {
            return None;
        }
        if message.header.at_us < start {
            continue;
        }
        assert_eq!(message.header.source, WorldState::SOURCE);
        let view: WorldView = message.parse().unwrap();
        view.check().unwrap();
        if test(&view) {
            return Some(elapsed);
        }
    }
}

fn sim(dir: &Path, what: &str, value: &str) -> u64 {
    let exe = std::env::current_exe().unwrap();
    let command = exe.parent().unwrap().parent().unwrap().join("pai-sim");
    let start = monotonic_us();
    assert!(
        Command::new(command)
            .args([what, value])
            .arg(dir)
            .status()
            .unwrap()
            .success()
    );
    start
}

fn crowd(v: &WorldView, n: usize) -> bool {
    let Some(faces) = v.signals.as_ref().and_then(|s| s.faces.as_ref()) else {
        return false;
    };
    v.state.people_in_view as usize == n
        && v.state.facing_lamp as usize == n
        && v.state.known_in_view == 0
        && faces.it.faces.faces.len() == n
        && (0..n).all(|i| {
            faces
                .it
                .faces
                .faces
                .iter()
                .any(|f| f.id == format!("sim{i}"))
        })
        && v.people.len() == n.min(4)
        && v.people
            .iter()
            .map(|p| &p.track)
            .collect::<HashSet<_>>()
            .len()
            == n.min(4)
        && v.people.iter().all(|p| {
            p.near
                && p.facing
                && !p.known
                && p.person.is_none()
                && faces.it.faces.faces.iter().any(|f| p.ids.contains(&f.id))
        })
}

fn line(voice: &mut Publisher, tag: &str, done: bool) -> u64 {
    let at = monotonic_us();
    let line: HearingLine = serde_json::from_value(json!({
        "line": tag, "final": done, "called": {"open": false}, "start_us": at, "words": tag
    }))
    .unwrap();
    line.check().unwrap();
    voice.publish_json(at, &line).unwrap();
    at
}

fn heard(v: &WorldView, tag: &str) -> bool {
    v.happened.as_ref().is_some_and(|h| {
        h.entries
            .iter()
            .any(|e| e.heard.as_ref().and_then(|l| l.words.as_deref()) == Some(tag))
    })
}

fn said(v: &WorldView, tag: &str) -> bool {
    v.happened.as_ref().is_some_and(|h| {
        h.entries
            .iter()
            .any(|e| e.said.as_ref().is_some_and(|l| l.text == tag))
    })
}

fn open(v: &WorldView) -> Option<&str> {
    v.signals.as_ref()?.line.as_ref()?.words.as_deref()
}

struct Events {
    turn: Publisher,
    hearing: Publisher,
    reply: Publisher,
    forget: Publisher,
    one: Publisher,
}

impl Events {
    fn play(&mut self, states: &mut Subscriber, i: usize) -> Option<u64> {
        let old = format!("heard{i}");
        let answer = format!("reply{i}");
        let pending = format!("pending{i}");
        let after = format!("after{i}");
        let at = line(&mut self.hearing, &old, true);
        let reply: SaidLine =
            serde_json::from_value(json!({"text":answer,"by":"lamp","source":"reply"})).unwrap();
        self.reply.publish_json(monotonic_us(), &reply).unwrap();
        see(states, at, |v| heard(v, &old) && said(v, &answer))?;
        // Only an open turn with the same line id makes partial words visible.
        let at = monotonic_us();
        let turn = HearingTurn {
            line: pending.clone(),
            state: TurnState::Speaking,
            since_us: at,
            request: None,
            words: None,
        };
        self.turn.publish_json(at, &turn).unwrap();
        let at = line(&mut self.hearing, &pending, false);
        see(states, at, |v| {
            heard(v, &old) && said(v, &answer) && open(v) == Some(&pending)
        })?;
        let start = monotonic_us();
        if i % 3 == 2 {
            self.one.publish_json(start, &MemoryForgotOne {}).unwrap();
        } else {
            let person = (i % 3 == 1).then(|| format!("p-{i:016x}"));
            self.forget
                .publish_json(start, &MemoryForgot { person })
                .unwrap();
        }
        let clean = |v: &WorldView| {
            v.happened
                .as_ref()
                .is_some_and(|h| h.forgot_us == Some(start))
                && !heard(v, &old)
                && !said(v, &answer)
                && open(v).is_none()
        };
        // Catch clearing by the forget itself, while the speaking turn is fresh.
        let elapsed = see(states, start, |v| {
            clean(v)
                && v.signals
                    .as_ref()
                    .and_then(|s| s.turn.as_ref())
                    .is_some_and(|t| t.line == pending)
        })?;
        let new = line(&mut self.hearing, &after, true);
        see(states, new, |v| clean(v) && heard(v, &after))?;
        Some(elapsed)
    }
}

fn main() {
    let dir = std::env::args_os().nth(1).unwrap();
    let dir = Path::new(&dir);
    let bus = Bus::new(dir.join("bus")).unwrap();
    let mut states = bus
        .subscribe_typed(WorldState::TOPIC, "world_plays", WorldState::TYPE)
        .unwrap();
    see(&mut states, monotonic_us(), |_| true).expect("no initial state");
    macro_rules! publisher {
        ($t:ident) => {
            bus.publisher_declared($t::TOPIC, &$t::declaration(), "world_plays")
                .unwrap()
        };
    }
    let mut events = Events {
        turn: publisher!(HearingTurn),
        hearing: publisher!(HearingLine),
        reply: publisher!(SaidLine),
        forget: publisher!(MemoryForgot),
        one: publisher!(MemoryForgotOne),
    };
    let mut right = 0;
    let mut record = |kind: &str, index: usize, case: String, us: Option<u64>| {
        right += usize::from(us.is_some());
        println!(
            "{kind},{},{case},{}",
            index + 1,
            us.map_or("MISS".into(), |x| x.to_string())
        );
    };
    println!("kind,play,case,elapsed_us");
    use AirFeel::{Fine, Fresh, Stuffy, Unknown, VeryStuffy};
    for (i, (ppm, feel)) in [
        (420, Fresh),
        (799, Fresh),
        (800, Fine),
        (1199, Fine),
        (1200, Stuffy),
        (1999, Stuffy),
        (2000, VeryStuffy),
        (3100, VeryStuffy),
        (760, Fresh),
        (0, Unknown),
        (1350, Stuffy),
        (900, Fine),
        (2400, VeryStuffy),
        (1010, Fine),
        (510, Fresh),
    ]
    .into_iter()
    .enumerate()
    {
        let ppm = (ppm != 0).then_some(ppm);
        let reading = ppm.map_or("temperature=22".into(), |p| format!("co2_ppm={p}"));
        let start = sim(dir, "air", &reading);
        record(
            "air",
            i,
            format!("{reading}-{feel:?}"),
            see(&mut states, start, |v| {
                v.air
                    .as_ref()
                    .is_some_and(|a| a.co2_ppm == ppm && a.feel == feel)
            }),
        );
    }
    for i in 0..15 {
        record(
            "forget",
            i,
            ["all", "person", "one"][i % 3].into(),
            events.play(&mut states, i),
        );
    }
    for i in 0..15 {
        let from = i / 5 + 1;
        let n = 4 + i % 5;
        let start = sim(dir, "people", &from.to_string());
        let elapsed = see(&mut states, start, |v| crowd(v, from)).and_then(|_| {
            let start = sim(dir, "people", &n.to_string());
            see(&mut states, start, |v| crowd(v, n))
        });
        record("room", i, format!("{from}-to-{n}"), elapsed);
    }
    assert_eq!(right, 45);
}
