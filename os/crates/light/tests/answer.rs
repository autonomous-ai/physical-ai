//! From expression's first sign of a name through pai-light to the ring, without a device.
use pai_bus::Bus;
use pai_expression::notice::{May, Notice, Presence, Said};
use pai_light::Asks;
use pai_msgs::{
    ActProgress, ActRequest, ActStatus, Claim, Light, LightOutranked, LightPattern, LightReached,
    LightRequest, LightShow, PatternKind, Priority,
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
