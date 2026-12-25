//! The app's preview against `pai-light` and the voice's own ring (the
//! reviewer on #1464): a light the person asks for at the lamp ends a
//! preview at once, and a drag that goes on after it stays given way, so
//! "make your light blue" is never answered with a light the ring does not
//! show. `pai-act` between them is a stand-in that sends a light on as it does.
use pai_bus::Bus;
use pai_cloud::answer::Lamp;
use pai_cloud::lamp::{Places, Real, Ring, Texts, Wifi};
use pai_light::Asks;
use pai_msgs::{
    ActAskReply, ActRequest, Claim, Light, LightOutranked, LightRequest, LightShow, Priority,
};
use pai_voice::ring_light::RingLight;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Run `pai-light` and the ring's loop on the host's clock, as they run on a
/// lamp, until `done`: not a fixed 300 ms (#1806).
fn settle((asks, ring): &mut (Asks, RingLight), mut done: impl FnMut(&RingLight) -> bool) {
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        asks.look(pai_ipc::monotonic_us());
        ring.tick(pai_ipc::monotonic_us());
        if done(ring) {
            return;
        }
        assert!(Instant::now() < until, "not so in 5 s");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// `pai-act` for `calls` previews: each on to `pai-light` under its asker's name, its id and rank
/// kept (contract 0.194).
fn act(bus_root: &std::path::Path, calls: usize) -> std::thread::JoinHandle<()> {
    use pai_bus::service::{Caller, Server, Writer};
    let bus = Bus::new(bus_root).unwrap();
    let mut act = Server::bind_private_for_test(
        &bus,
        ActAskReply::SERVICE,
        ActAskReply::STEM,
        "act",
        &[Writer::new("pai-cloud.service", "root")],
        Caller {
            pid: 1,
            uid: 0,
            unit: Some("pai-cloud.service".into()),
        },
    )
    .unwrap();
    let mut lights = bus
        .publisher_declared(LightRequest::TOPIC, &LightRequest::declaration(), "act")
        .unwrap();
    std::thread::spawn(move || {
        for _ in 0..calls {
            let call = act.recv(Duration::from_secs(20)).unwrap().expect("a call");
            let asked: ActRequest = serde_json::from_value(call.body.clone()).unwrap();
            let level = asked.action.args["level"].as_u64().unwrap() as u8;
            let now_us = pai_ipc::monotonic_us();
            let request = LightRequest {
                claim: Claim {
                    source: "cloud".into(),
                    priority: Priority::Conversation,
                    clock_id: "boot-test".into(),
                    until_us: now_us + 10_000_000,
                },
                light: Light::new(true, &asked.action.what, level).unwrap(),
                pattern: None,
                fade_ms: None,
                pixels: None,
                drawn: None,
                id: Some(asked.id),
                cause: None,
            };
            lights.publish_json(now_us, &request).unwrap();
            act.reply(call, Ok(serde_json::json!({"turn": "given"})))
                .unwrap();
        }
    })
}

#[test]
fn a_light_asked_at_the_lamp_ends_the_apps_preview_and_a_drag_after_it_stays_given_way() {
    let root = PathBuf::from(format!("/tmp/lcr-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bus_root = root.join("bus");
    std::fs::create_dir_all(&bus_root).unwrap();
    let bus = Bus::new(&bus_root).unwrap();
    let show = bus
        .subscribe_typed(LightShow::TOPIC, "ring", LightShow::TYPE)
        .unwrap();
    let (mut ring, _) = RingLight::reading(&bus_root, None, Some(show)).unwrap();
    // What the ring says of the app's light it shows nothing of: listened
    // to before its publisher is made, so none is missed.
    let mut outranked = Bus::new(&bus_root)
        .unwrap()
        .subscribe_typed(LightOutranked::TOPIC, "test", LightOutranked::TYPE)
        .unwrap();
    let mut given_way = 0;
    let mut told_given_way = move || {
        while let Some(message) = outranked.recv(Duration::ZERO).unwrap() {
            let told: LightOutranked = message.parse().unwrap();
            if (told.source.as_str(), told.by.as_str()) == ("cloud", LightOutranked::PERSON) {
                given_way += 1;
            }
        }
        given_way
    };
    ring.take_requests(&bus_root, "boot-test").unwrap();
    let mut ring = (Asks::on(&bus, "boot-test").unwrap(), ring);
    let act = act(&bus_root, 2);
    let mut lamp = Real {
        places: Places {
            actions: pai_cloud::lamp::actions_client,
            act: crate::app_contract::named_act,
            proc: root.join("proc"),
            sys: root.join("sys"),
            etc: root.join("etc"),
            run: root.join("run"),
        },
        bus: Some(Bus::new(&bus_root).unwrap()),
        device_id: "d-42".into(),
        build: Default::default(),
        wifi: Wifi::default(),
        ring: Ring::default(),
        texts: Texts::default(),
        reports: None,
        skills: None,
        changes: None,
        photos: None,
        faces: None,
        schedule: None,
        update_page: false,
        update_checks: Default::default(),
        restart: None,
        make_skill: None,
        share: None,
        services: None,
        control: None,
        consent: None,
        desk_noticing: None,
        privacy_light: None,
        monitor: None,
        devices: None,
        apps: None,
        upload: None,
        attachments: None,
        shutdown: None,
        harness_sign_in: None,
    };
    let mut voice = Bus::new(&bus_root)
        .unwrap()
        .publisher_declared(Light::TOPICS[0], &Light::declaration(), "actions")
        .unwrap();
    let pink = Light::new(true, "pink", 1).unwrap();
    let blue = Light::new(true, "blue", 3).unwrap();
    let purple = Light::new(true, "purple", 2).unwrap();

    // The app's drag shows its colour over the person's light.
    settle(&mut ring, |_| true);
    lamp.preview_light(&pink).unwrap();
    settle(&mut ring, |ring| ring.face() == &pink);
    assert_eq!(ring.1.face(), &pink);
    // "Lamp, make your light blue": shown at once, the preview given way.
    voice.publish_json(pai_ipc::monotonic_us(), &blue).unwrap();
    settle(&mut ring, |ring| {
        (ring.now(), ring.face()) == (&blue, &blue)
    });
    assert_eq!((ring.1.now(), ring.1.face()), (&blue, &blue));
    // The drag goes on: still given way, the person's light shown. The
    // ring tells a request it shows nothing of once, and again for each
    // new one from its source while it stays given way, so the second
    // telling is the purple taken.
    lamp.preview_light(&purple).unwrap();
    settle(&mut ring, |_| told_given_way() >= 2);
    assert_eq!(ring.1.face(), &blue);
    act.join().unwrap();
    let _ = std::fs::remove_dir_all(root);
}
