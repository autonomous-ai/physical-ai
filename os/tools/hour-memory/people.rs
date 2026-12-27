//! Synthetic faces for the virtual lamp. Never takes a picture or a real name.
use pai_bus::{
    Bus, Writer,
    service::{Request, Server},
};
use pai_eyes::{
    known_now::{KnownNow, Of, Waiters},
    who::{Ask, People, ask_of},
};
use pai_msgs::known::*;
use serde_json::{Value, json};
use std::{
    env,
    path::PathBuf,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

fn vector(name: &str) -> Vec<f32> {
    let mut v = vec![0.; 128];
    v[match name {
        "Ben" => 0,
        "Sam" => 1,
        _ => panic!("unknown fixture"),
    }] = 1.;
    v
}
fn main() {
    let root = PathBuf::from(env::args().nth(1).unwrap());
    let mut people = People::open(root.join("faces/people.json")).unwrap();
    let now_s = || {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
    };
    match env::args().nth(2).unwrap().as_str() {
        "ben" => {
            people
                .remember("Ben", vec![vector("Ben")], now_s())
                .unwrap();
            return;
        }
        "check" => {
            for name in ["Ben", "Sam"] {
                if let Some((matched, _)) = people.who(&vector(name)) {
                    assert_eq!(matched, name);
                    println!("{name}");
                }
            }
            return;
        }
        "scene" => (),
        _ => panic!("bad mode"),
    }
    let bus = Bus::new(root.join("bus")).unwrap();
    let mut asks =
        Server::bind_private(&bus, WHO_SERVICE, WHO_TYPE, "eyes", &[Writer::same_user()]).unwrap();
    let mut waits = Server::bind_private(
        &bus,
        KNOWN_SERVICE,
        KNOWN_TYPE,
        "eyes",
        &[Writer::same_user()],
    )
    .unwrap();
    let mut pending = Waiters::<Request>::default();
    let mut known = KnownNow::default();
    fn clock(root: &std::path::Path, i: usize) -> u64 {
        std::fs::read_to_string(root.join("scene-clock"))
            .unwrap()
            .split_whitespace()
            .nth(i)
            .unwrap()
            .parse()
            .unwrap()
    }
    let (a, b) = (root.clone(), root.clone());
    let bus = Bus::new(root.join("bus"))
        .unwrap()
        .clocks(move || clock(&a, 1), move || clock(&b, 0))
        .boot_id(Some("pai-sim-scene"));
    let mut faces = bus.subscribe("humans/faces/tracked", "hour_faces").unwrap();
    for topic in [
        "voice/line",
        "memory/forgot",
        "act/progress",
        "hearing/line",
        "world/state",
        "schedule/next",
        "schedule/due",
    ] {
        let mut sub = bus.subscribe(topic, "hour_test").unwrap();
        thread::spawn(move || {
            loop {
                if let Some(m) = sub.recv(Duration::from_secs(1)).unwrap() {
                    println!(
                        "{topic}\t{}\t{}\t{}",
                        m.header.at_us,
                        m.gap,
                        String::from_utf8_lossy(&m.payload)
                    );
                }
            }
        });
    }
    std::fs::write(root.join("observer-ready"), b"ready").unwrap();
    let mut face = None;
    loop {
        if let Some(m) = faces.recv(Duration::from_millis(10)).unwrap() {
            let look: Value = serde_json::from_slice(&m.payload).unwrap();
            face = look["faces"][0]["id"].as_str().map(str::to_owned);
            let name = face
                .as_ref()
                .and_then(|_| people.who(&vector("Sam")))
                .map(|(name, _)| name);
            let id = name.as_ref().map(|name| person_id(name));
            known.keep(
                name.as_deref(),
                id.as_deref(),
                face.as_deref().filter(|_| name.is_some()),
            );
        }
        while let Some(q) = asks.recv(Duration::ZERO).unwrap() {
            let ask = ask_of(&serde_json::to_vec(&q.body).unwrap())
                .and_then(|a| a.of_theirs(&people).ok());
            let answer = match ask {
                Some(Ask::RememberOne { name, .. } | Ask::Remember(name))
                    if name == "Sam"
                        && face.is_some()
                        && q.body["of"]["face"].as_str() == face.as_deref() =>
                {
                    people
                        .remember("Sam", vec![vector("Sam")], now_s())
                        .unwrap();
                    json!({"remembered":"Sam"})
                }
                Some(Ask::Forget(name)) if name == "Sam" && face.is_some() => {
                    let forgot = people.forget(&name).unwrap().forgot;
                    known.keep(None, None, None);
                    json!({"forgot":forgot})
                }
                Some(Ask::List) => people.listed(true),
                Some(Ask::Known) => serde_json::to_value(known.answer(Instant::now())).unwrap(),
                _ => json!({"error":"not_in_the_simulator"}),
            };
            println!("eyes\t0\t0\t{}", json!({"request":q.body,"result":answer}));
            asks.reply(q, Ok(answer)).unwrap();
        }
        let mut reply = |q, answer: KnownAnswer| {
            let _ = waits.reply(q, Ok(serde_json::to_value(answer).unwrap()));
        };
        pending.turn(&known, Instant::now(), &mut reply);
        while let Some(q) = waits.recv(Duration::ZERO).unwrap() {
            let after = q.body[KNOWN_WAIT].as_u64();
            let _ = pending.add(q, Of::Voice, after, &known, Instant::now(), &mut |q, a| {
                let _ = waits.reply(q, Ok(serde_json::to_value(a).unwrap()));
            });
        }
        waits.forget_kept();
    }
}
