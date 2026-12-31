//! From expression's first sign of a name through pai-light to the ring, without a device.
use pai_bus::Bus;
use pai_expression::notice::{May, Notice, Presence, Said};
use pai_light::Asks;
use pai_msgs::{
    ActProgress, ActRequest, ActStatus, Claim, Light, LightOutranked, LightPattern, LightReached,
    LightRequest, LightShow, PatternKind, Priority, SignWhat, VoiceLevel, WorldView,
};
use pai_ring_loop::ring_light::RingLight;
use std::time::Duration;

const S: u64 = 1_000_000;

// The wire between them: pai-act gives a call conversation standing and its own source.
fn sign(ask: ActRequest) -> LightRequest {
    ask.check().unwrap();
    assert!(ask.answers_a_call());
    let args = &ask.action.args;
    LightRequest {
        claim: Claim {
            source: match ask.cause.as_deref().unwrap() {
                // That it thinks takes the place of its answer to the call.
                ActRequest::THINKS => LightRequest::CALLED.into(),
                cause => format!("expression-{cause}"),
            },
            priority: Priority::Conversation,
            clock_id: "boot".into(),
            until_us: ask.at_us + args["lasts_ms"].as_u64().unwrap() * 1000,
        },
        id: Some(ask.id),
        cause: None,
        light: Light::new(
            true,
            &ask.action.what,
            args["level"].as_u64().unwrap() as u8,
        )
        .unwrap(),
        pattern: args
            .get("pattern")
            .map(|p| serde_json::from_value(p.clone()).unwrap()),
        pixels: None,
        drawn: None,
        fade_ms: None,
        gone: None,
    }
}

#[test]
fn the_answer_follows_the_light_without_setting_it() {
    for (on, level, lift) in [(true, 1, 2), (true, 3, 4), (true, 5, 3), (false, 4, 1)] {
        let root = tempfile::Builder::new()
            .prefix("call")
            .tempdir_in("/tmp")
            .unwrap();
        let bus = Bus::new(root.path()).unwrap();
        let mut asks = Asks::on(&bus, "boot").unwrap();
        let show = bus
            .subscribe_typed(LightShow::TOPIC, "ring", LightShow::TYPE)
            .unwrap();
        let (mut ring, _) = RingLight::reading(root.path(), None, Some(show)).unwrap();
        ring.take_requests(root.path(), "boot").unwrap();
        let mut command = bus
            .publisher_declared(Light::TOPICS[0], &Light::declaration(), "cloud")
            .unwrap();
        let mut request = bus
            .publisher_declared(LightRequest::TOPIC, &LightRequest::declaration(), "act")
            .unwrap();
        let mut lost = bus.subscribe(LightOutranked::TOPIC, "test").unwrap();
        let mut reached = bus.subscribe(LightReached::TOPIC, "test").unwrap();
        let own = Light::new(on, "green", level).unwrap();
        command.publish_json(S, &own).unwrap();
        let mut frame = |at| {
            asks.look(at);
            ring.tick(at);
            ring.drew(at, true);
            assert_eq!(ring.now(), &own);
            (ring.face().clone(), ring.pattern().map(|(p, _)| p.kind))
        };
        assert_eq!(frame(S), (own.clone(), None));
        let mut notice = Notice::default();
        let may = May {
            answer: true,
            lift: false,
        };
        let said = Said {
            light: Some(own.clone()),
            ..Said::default()
        };
        let step = |notice: &mut Notice, at, said: &Said| {
            notice.step(
                at,
                "boot",
                Some(said),
                Presence::default(),
                None,
                0.5,
                may,
                Some(&own),
            )
        };
        step(&mut notice, S, &said);
        let call = Said {
            name: Some(2 * S),
            ..said
        };
        let (_, ask) = step(&mut notice, 2 * S, &call).unwrap();
        let up = sign(ask);
        request.publish_json(2 * S, &up).unwrap();
        let colour = if on { "green" } else { "warm" };
        let seen = Light::new(true, colour, lift).unwrap();
        for i in 0..=9 {
            assert_eq!(frame(2 * S + i * 50_000), (seen.clone(), None));
        }
        let got = reached
            .recv(Duration::ZERO)
            .unwrap()
            .unwrap()
            .parse::<LightReached>()
            .unwrap();
        assert_eq!((got.source, got.light), (up.claim.source, seen));
        let (_, ask) = notice
            .thinks(3 * S, "boot", true, Some(&call), may)
            .unwrap();
        let point = sign(ask);
        request.publish_json(3 * S, &point).unwrap();
        assert_eq!(
            frame(3 * S),
            (
                Light::new(true, colour, if on { level.max(2) } else { 2 }).unwrap(),
                Some(PatternKind::Circle)
            )
        );
        assert_eq!(frame(point.claim.until_us), (own, None));
        assert!(lost.recv(Duration::ZERO).unwrap().is_none());
    }
}

fn colour(source: &str, priority: Priority, name: &str, level: u8, until_us: u64) -> LightRequest {
    LightRequest {
        claim: Claim {
            source: source.into(),
            priority,
            clock_id: "boot".into(),
            until_us,
        },
        id: Some(format!("ask-{source}")),
        cause: None,
        light: Light::new(true, name, level).unwrap(),
        pattern: None,
        fade_ms: None,
        pixels: None,
        drawn: None,
        gone: None,
    }
}

#[test]
fn a_colour_held_through_three_calls_is_never_displaced_by_an_answer_mark() {
    let root = tempfile::Builder::new()
        .prefix("cl")
        .tempdir_in("/tmp")
        .unwrap();
    let bus = Bus::new(root.path()).unwrap();
    let mut asks = Asks::on(&bus, "boot").unwrap();
    let mut request = bus
        .publisher_declared(LightRequest::TOPIC, &LightRequest::declaration(), "act")
        .unwrap();
    let mut lost = bus.subscribe(LightOutranked::TOPIC, "test").unwrap();
    let mut read = |at| {
        asks.look(at);
        bus.latest(LightShow::TOPIC)
            .unwrap()
            .unwrap()
            .parse::<LightShow>()
            .unwrap()
            .request
            .unwrap()
    };
    let base = colour("light", Priority::Person, "green", 2, 25 * S);
    request.publish_json(S, &base).unwrap();
    assert_eq!(read(S), base);
    let may = May {
        answer: true,
        lift: false,
    };
    let mut notice = Notice::default();
    let step = |notice: &mut Notice, at, name| {
        notice.step(
            at,
            "boot",
            Some(&Said {
                name,
                ..Said::default()
            }),
            Presence::default(),
            None,
            0.5,
            may,
            None,
        )
    };
    step(&mut notice, S, None);
    for at in [2 * S, 8 * S, 14 * S] {
        let up = sign(step(&mut notice, at, Some(at)).unwrap().1);
        request.publish_json(at, &up).unwrap();
        let shown = read(at);
        assert_eq!(shown.id, up.id);
        assert_eq!(shown.light, Light::new(true, "green", 3).unwrap());
        let mark = colour("pai-act", Priority::Conversation, "pink", 4, at + 3 * S);
        request.publish_json(at + 1, &mark).unwrap();
        assert_eq!(read(at + 1), shown);
        let point = sign(notice.thinks(at + S, "boot", true, None, may).unwrap().1);
        request.publish_json(at + S, &point).unwrap();
        let moving = read(at + S);
        assert_eq!(moving.pattern.unwrap().kind, PatternKind::Circle);
        assert_eq!(moving.light, base.light);
        assert_eq!(read(at + 2 * S), base);
        notice.thinks(at + 2 * S, "boot", false, None, may);
    }
    while let Some(message) = lost.recv(Duration::ZERO).unwrap() {
        let event = message.parse::<LightOutranked>().unwrap();
        assert_eq!(event.source, "pai-act");
        assert_eq!(event.by, base.claim.source);
    }
}

// The product uses 30 (pai-light.service). Keep 24 as a dimmer case.
// Compare the pixels half a turn apart at 40 fps. Visibility from a chair
// in daylight still needs a look at the lamp.
#[test]
fn the_point_is_visible_in_the_pixels_on_low_and_off() {
    use pai_ring_loop::ring_face::{Face, Lit, Mood};
    for (ceiling, on, level) in [24, 30].into_iter().flat_map(|ceiling| {
        [(false, 1), (true, 1), (true, 2)].map(|(on, level)| (ceiling, on, level))
    }) {
        let standing = Light::new(on, "green", level).unwrap();
        let said = Said {
            light: Some(standing),
            ..Said::default()
        };
        let may = May {
            answer: true,
            lift: false,
        };
        let (_, ask) = Notice::default()
            .thinks(S, "boot", true, Some(&said), may)
            .unwrap();
        let point = sign(ask);
        let light = &point.light;
        let mut face = Face::new();
        face.light(Lit::of(light.on, &light.colour, light.level).unwrap());
        face.pattern(Some((point.pattern.unwrap(), 0)));
        let mut peaks = Vec::new();
        for tick in 0..=103 {
            let pixels = face.render(Mood::Resting, 0, tick * 25_000, ceiling);
            if tick == 80 || tick == 103 {
                let (at, pixel) = pixels
                    .iter()
                    .enumerate()
                    .max_by_key(|(_, p)| p.red + p.green + p.blue)
                    .unwrap();
                assert!(
                    if on {
                        pixel.green > pixel.red
                    } else {
                        pixel.red > pixel.green
                    },
                    "{pixel:?}"
                );
                let far = pixels[(at + pixels.len() / 2) % pixels.len()];
                let contrast = if on {
                    pixel.green.saturating_sub(far.green)
                } else {
                    pixel.red.saturating_sub(far.red)
                };
                assert!(contrast >= 2, "{pixel:?} against {far:?}");
                peaks.push(at);
            }
        }
        assert!(
            (12..=20).contains(&peaks[0].abs_diff(peaks[1])),
            "{peaks:?}"
        );
    }
}

/// Asked for in a talk, a light comes on while the lamp still thinks: the point that goes round has its colour, so it is
/// told as begun then, and not only once the lamp has spoken.
#[test]
fn a_light_asked_for_while_it_thinks_has_begun_under_the_point() {
    // One that is off, or fainter than the point can be, isn't what the ring shows.
    for (on, level, begins) in [(true, 3, true), (true, 1, false), (false, 3, false)] {
        let root = tempfile::Builder::new()
            .prefix("under")
            .tempdir_in("/tmp")
            .unwrap();
        let bus = Bus::new(root.path()).unwrap();
        let mut asks = Asks::on(&bus, "boot").unwrap();
        let show = bus
            .subscribe_typed(LightShow::TOPIC, "ring", LightShow::TYPE)
            .unwrap();
        let (mut ring, _) = RingLight::reading(root.path(), None, Some(show)).unwrap();
        ring.take_requests(root.path(), "boot").unwrap();
        let mut request = bus
            .publisher_declared(LightRequest::TOPIC, &LightRequest::declaration(), "act")
            .unwrap();
        let mut told = bus
            .subscribe_typed(ActProgress::TOPIC, "test", ActProgress::TYPE)
            .unwrap();
        let mut frame = |at| {
            asks.look(at);
            ring.tick(at);
            ring.drew(at, true);
        };
        let mut point = colour(
            LightRequest::CALLED,
            Priority::Conversation,
            "warm",
            2,
            20 * S,
        );
        point.pattern = Some(LightPattern {
            kind: PatternKind::Circle,
            period_ms: 1_200,
            low: 1,
            beat_ms: None,
            high_us: None,
        });
        request.publish_json(S, &point).unwrap();
        for i in 0..20 {
            frame(S + i * 50_000);
        }
        let mut green = colour("skill:asked", Priority::Skill, "green", level, 20 * S);
        green.light.on = on;
        green.id = Some("a-1".into());
        request.publish_json(2 * S, &green).unwrap();
        for i in 0..20 {
            frame(2 * S + i * 50_000);
        }
        let told: Vec<ActProgress> = std::iter::from_fn(|| told.recv(Duration::ZERO).unwrap())
            .map(|message| message.parse().unwrap())
            .filter(|act: &ActProgress| act.id == "a-1")
            .collect();
        let started = told.iter().map(|act| (act.status, act.took_ms < 500));
        let expected = begins.then_some((ActStatus::Started, true));
        assert!(started.eq(expected), "{on} {level}: {told:?}");
    }
}

// The wire, as pai-act has it: a sign that it listens or thinks at conversation, and that it hears somebody as no act.
fn passed_on(ask: ActRequest) -> LightRequest {
    if ask.answers_a_call() {
        let cause = ask.cause.clone();
        return LightRequest { cause, ..sign(ask) };
    }
    assert_eq!(ask.cause.as_deref(), Some(ActRequest::HEARS));
    let args = &ask.action.args;
    let until_us = ask.at_us + args["lasts_ms"].as_u64().unwrap() * 1000;
    let level = args["level"].as_u64().unwrap() as u8;
    LightRequest {
        id: None,
        ..colour(
            LightRequest::HEARS,
            Priority::Idle,
            &ask.action.what,
            level,
            until_us,
        )
    }
}

/// What the ring showed in a frame: when, the sign, each pixel's light.
type Drawn = (u64, Option<SignWhat>, Vec<u32>);

/// When their line is over, and when it is judged.
const OVER: u64 = 6 * S;
const JUDGED: u64 = OVER + 5 * S / 2;

/// Somebody speaks from 2 s to [`OVER`] and nobody hears the lamp's name. From 4 s on their words sound as if they were for the
/// lamp if it `seems` so, and at [`JUDGED`] that is settled; else it is settled at 4 s that they aren't. If they were for it, it
/// thinks for two seconds, and talks. From the turn and the verdict in the world's own picture to the pixels, with the
/// programs' own code. Not in it: the bus between programs.
fn a_line_with_its_name_missed(seems: bool, for_it: bool) -> Vec<Drawn> {
    use pai_ring_loop::ring_face::{Face, Mood};
    const MS: u64 = 1_000;
    // A line begins with 60 ms of sure speech, in blocks of 20 ms.
    const BEGINS: u64 = 2 * S + 80 * MS;
    let root = tempfile::Builder::new()
        .prefix("st")
        .tempdir_in("/tmp")
        .unwrap();
    let bus = Bus::new(root.path()).unwrap();
    let mut asks = Asks::on(&bus, "boot").unwrap();
    let on = |topic, of| bus.subscribe_typed(topic, "ring", of).unwrap();
    let show = on(LightShow::TOPIC, LightShow::TYPE);
    let voice = on(VoiceLevel::TOPIC, VoiceLevel::TYPE);
    let (ring, begins) = RingLight::reading(root.path(), None, Some(show)).unwrap();
    let mut ring = ring.with_voice(voice);
    ring.take_requests(root.path(), "boot").unwrap();
    let to = |topic, of: &_, by| bus.publisher_declared(topic, of, by).unwrap();
    let mut command = to(Light::TOPICS[0], &Light::declaration(), "cloud");
    let mut request = to(LightRequest::TOPIC, &LightRequest::declaration(), "act");
    let mut levels = to(VoiceLevel::TOPIC, &VoiceLevel::declaration(), "hear");
    let own = Light::new(true, "warm", 3).unwrap();
    command.publish_json(1, &own).unwrap();
    let mut face = Face::new();
    face.light(begins);
    let mut notice = Notice::default();
    let may = May {
        answer: true,
        lift: true,
    };
    let mut drawn = Vec::new();
    for at in (S..JUDGED + 4 * S).step_by(5_000) {
        let speaks = (BEGINS..OVER).contains(&at);
        if at.is_multiple_of(20_000) {
            let mut signals = serde_json::json!({});
            if at >= BEGINS {
                let state = if speaks { "speaking" } else { "ended" };
                signals["turn"] =
                    serde_json::json!({"line": "l-1", "state": state, "since_us": at});
            }
            let settled = !seems || at >= JUDGED;
            if at >= 4 * S {
                let mut called = serde_json::json!({"open": for_it && settled});
                if for_it && settled {
                    called["why"] = "for_me".into();
                }
                signals["verdict"] = serde_json::json!({"line": "l-1", "called": called,
                    "settled": settled, "seems_for_it": !settled, "waited_ms": 0, "at_us": at});
            }
            let view: WorldView = serde_json::from_value(serde_json::json!({
                "people_in_view": 0, "known_in_view": 0, "facing_lamp": 0,
                "someone_talking": speaks, "talking_to": "unknown", "voices_recent": 0,
                "lamp_last_spoke_ms_ago": null, "lamp_last_spoke_kind": null,
                "conversation_open": false, "window_left_ms": 0, "tasks_running": 0,
                "privacy": "open", "muted": false, "quiet_hours": false, "room": "quiet",
                "at_ms": 1, "seq": 1, "signals": signals,
            }))
            .unwrap();
            let mut said = Said::of(&view);
            said.light = Some(own.clone());
            let thinks = for_it && (JUDGED..JUDGED + 2 * S).contains(&at);
            let point = notice.thinks(at, "boot", thinks, Some(&said), may);
            let hears = notice.hears(at, "boot", Some(&said), may.lift);
            let room = Presence::default();
            let lift = notice.step(at, "boot", Some(&said), room, None, 0.5, may, Some(&own));
            let asks = (point.map(|(_, ask)| ask).into_iter())
                .chain(hears)
                .chain(lift.map(|(_, ask)| ask));
            for ask in asks {
                request.publish_json(at, &passed_on(ask)).unwrap();
            }
            if speaks {
                let level = VoiceLevel {
                    level: 60 + ((at / 20_000 % 12) * 9) as u8,
                    clock_id: "boot".into(),
                    at_us: at,
                };
                levels.publish_json(at, &level).unwrap();
            }
        }
        asks.look(at);
        if let Some(light) = ring.tick(at) {
            face.light(light);
        }
        if !at.is_multiple_of(25_000) {
            continue;
        }
        face.pattern(ring.pattern());
        face.voice(ring.voice(at));
        face.overhears(ring.hears(at));
        let talks = for_it && at >= JUDGED + 2 * S;
        let (mood, what) = if talks {
            (Mood::Speaking, Some(SignWhat::Speaks))
        } else {
            (Mood::Resting, ring.sign().map(|sign| sign.what))
        };
        let pixels = face.render(mood, 90, 4_000 * S + at, 30);
        ring.drew(at, !talks);
        let light = pixels.map(|p| u32::from(p.red) + u32::from(p.green) + u32::from(p.blue));
        drawn.push((at, what, light.to_vec()));
    }
    drawn
}

fn the_signs(drawn: &[Drawn]) -> Vec<Option<SignWhat>> {
    let mut signs: Vec<_> = drawn.iter().map(|(_, what, _)| *what).collect();
    signs.dedup();
    signs
}

/// The states of a talk follow each other with none between them. From a moment into listening until it talks some of the ring
/// is dim: it never lights up whole as they fall silent.
#[test]
fn a_line_with_its_name_missed_is_heard_listened_to_until_judged_thought_of_and_answered() {
    use SignWhat::{Called, Hears, Speaks, Thinks};
    let drawn = a_line_with_its_name_missed(true, true);
    let order = [None, Some(Hears), Some(Called), Some(Thinks), Some(Speaks)];
    assert_eq!(the_signs(&drawn), order);
    let stands = &drawn.iter().rfind(|(at, ..)| *at < 2 * S).unwrap().2;
    let foot = stands.len() / 2;
    let seen = drawn
        .iter()
        .find(|(at, _, light)| *at >= 2 * S && light[foot] * 2 <= stands[foot])
        .unwrap();
    println!(
        "the foot is at half {} ms after the first voice",
        (seen.0 - 2 * S) / 1_000
    );
    assert!(seen.0 <= 2 * S + 300_000, "{}", seen.0);
    let first = |of| {
        drawn
            .iter()
            .find(|(_, what, _)| *what == Some(of))
            .unwrap()
            .0
    };
    let listens_at = first(Called);
    println!(
        "listens {} ms after the word of it, and thinks {} ms after the verdict",
        (listens_at - 4 * S) / 1_000,
        (first(Thinks) - JUDGED) / 1_000
    );
    assert!(listens_at <= 4 * S + 50_000, "{listens_at}");
    assert!(first(Thinks) <= JUDGED + 50_000, "{}", first(Thinks));
    for (at, what, light) in &drawn {
        let (most, least) = (light.iter().max().unwrap(), light.iter().min().unwrap());
        assert!(*most > 0, "dark at {at}, {what:?}");
        if *at >= listens_at + 200_000 && *what != Some(Speaks) {
            assert!(least * 2 <= *most, "whole at {at}, {what:?}: {light:?}");
        }
    }
}

/// It wasn't for the lamp after all: the sign ends within a second of the verdict, and it never thinks.
#[test]
fn a_line_that_was_for_somebody_else_is_listened_to_no_longer_than_its_verdict() {
    let drawn = a_line_with_its_name_missed(true, false);
    assert_eq!(
        the_signs(&drawn),
        [None, Some(SignWhat::Hears), Some(SignWhat::Called), None]
    );
    let last = drawn.iter().rfind(|(_, what, _)| what.is_some()).unwrap().0;
    assert!((JUDGED - 25_000..=JUDGED + S).contains(&last), "{last}");
}

#[test]
fn a_line_for_somebody_else_is_heard_and_never_listened_to() {
    let drawn = a_line_with_its_name_missed(false, false);
    assert_eq!(the_signs(&drawn), [None, Some(SignWhat::Hears), None]);
    // It is the light again, and nothing marks where the sign ends.
    let sum = |light: &[u32]| light.iter().sum::<u32>();
    let drawn = &drawn[(S / 2 / 25_000) as usize..];
    let most = drawn.iter().map(|(.., light)| sum(light)).max().unwrap();
    for two in drawn.windows(2) {
        let (was, is) = (sum(&two[0].2), sum(&two[1].2));
        assert!(
            was.abs_diff(is) * 20 <= most,
            "{} to {} at {}",
            was,
            is,
            two[1].0
        );
    }
}
