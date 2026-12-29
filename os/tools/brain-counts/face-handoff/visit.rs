//! What a thought can greet and what a visitor question actually gets.
//! The model is not called. No photograph, recognition service or device.
use super::*;
use pai_mind::{
    Sayer,
    lately::{Told, note},
};
use pai_msgs::WorldVisit;
use serde_json::{Value, json};

const PERSON: &str = "p-0123456789abcdef";

fn known(d: &mut Desk, face: &str) {
    d.world.known_faces(vec![pai_world::known::KnownFace {
        face: face.into(),
        person: PERSON.into(),
    }]);
}

fn view(d: &mut Desk) -> Value {
    let bytes = pai_world::wire(d.world.view(d.at, false)).unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

fn ask(d: &mut Desk, r: &Read) -> String {
    let world = view(d);
    let one = &world["people"][0];
    assert_eq!(one["person"], PERSON);
    let speaker = Sayer {
        face: Some(r.camera.clone()),
        face_n: Some(r.face),
        person: Some(PERSON.into()),
    };
    note(
        &[],
        &Told {
            now: Some(&speaker),
            world: Some(&world),
            now_us: d.at,
            spoke: true,
            ..Default::default()
        },
    )
}

fn scene(phase: u64, scene: &str) {
    // Four looks a second, a print every eight looks. The missed
    // look is tick 7200. Phase zero next reads at tick 7201.
    assert_eq!(STEP, 250_000);
    assert_eq!(pai_eyes::who::RECOGNISE_EVERY.as_micros(), 8 * STEP as u128);
    let mut d = Desk::new();
    d.delivery = Some(phase % 4);
    let x = Some(150.);
    let mut a = None;
    for i in 0..7200 {
        let Some(r) = d.look(x, ((i + 7) % 8 == phase).then_some(0)) else {
            assert!(i < 8);
            continue;
        };
        if i == 8 {
            known(&mut d, &r.camera);
        }
        if i == 20 {
            let reply = json!({
                "text": "Good morning.", "by": "lamp", "source": "reply",
                "answers": null, "ask": "a-2", "cut": false
            });
            d.world.line(&serde_json::from_value(reply).unwrap(), d.at);
        }
        a = Some(r);
    }
    let a = a.unwrap();
    let before = view(&mut d);
    assert_eq!(before["people"][0]["person"], PERSON);
    assert_eq!(before["people"][0]["visit"]["spoken"], true);
    d.seat.sitting_mut().unwrap().saw(
        &[DoingSeen {
            what: Doing::Drinking,
            confidence: 1.,
        }],
        d.at,
    );
    d.look(None, None);
    let beside = [150., 400.].map(|x| Face {
        score: 0.99,
        x,
        y: 90.,
        width: 100.,
        height: 120.,
        marks: [(0., 0.); 5],
    });
    // Two poor readings at phase and phase+8, two clear ones at
    // phase+16 and phase+24. A changed ID appears one look later.
    let mut blank = 0;
    let mut changed = false;
    let mut now = None;
    for i in 0..(phase + 24 + 5) {
        let print = (i % 8 == phase).then_some(usize::from(scene == "poor" && i < phase + 16));
        let r = if scene == "pair" && (phase + 9..phase + 25).contains(&i) {
            let mut unit = [0.; pai_eyes::who::PRINT];
            unit[0] = 1.;
            d.observe(&beside, print.map(|_| unit.as_slice()))
        } else {
            d.look(x, print)
        }
        .unwrap();
        if r.track != a.track && !changed {
            changed = true;
            d.world.known_faces(vec![]);
        }
        if i == phase + 25 {
            known(&mut d, &r.camera);
        }
        if !WorldVisit::without_a_word(&view(&mut d)).is_empty() {
            blank += 1;
        }
        now = Some(r);
    }
    let r = now.unwrap();
    let early = ask(&mut d, &r);
    let spoken = WorldVisit::without_a_word(&view(&mut d)).is_empty();
    let mut last = None;
    for i in 0..260 {
        last = d.look(x, (i % 8 == 3).then_some(0));
    }
    let late = ask(&mut d, &last.unwrap());
    println!(
        "{}",
        json!({
            "phase": phase, "scene": scene, "split": changed,
            "same_visit": a.visit == r.visit, "hello_ms": blank * 250,
            "spoken": spoken, "drink": r.old_drink, "now": early, "later": late,
        })
    );
}

pub(super) fn run() {
    for name in ["poor", "clear", "pair"] {
        for phase in [0, 1, 3, 5, 7] {
            scene(phase, name);
        }
    }
}
