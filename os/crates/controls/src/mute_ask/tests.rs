use super::*;
use pai_bus::service::{Request, Server};
use serde_json::json;
use std::time::Instant;

fn felt(source: &str, gesture: &str, quiet: &str, contact: u64) -> TouchEvent {
    serde_json::from_value(json!({
        "stamp": {"clock_id": "boot", "at_us": 5, "sequence": 1}, "session_id": "controls",
        "reader_session_id": "reader", "enabled": true, "source": source, "name": source,
        "contact_id": contact, "gesture": gesture, "when_speaking": quiet, "when_quiet": quiet,
        "when_asleep": null, "began_us": 1, "observed_us": 5, "released_us": 5, "active_mask": 0,
        "active_names": [], "position": null, "toward_pad": null, "distance": 0.0, "speed": 0.0,
    }))
    .unwrap()
}

fn stood(muted: bool, muted_by: Option<MutedBy>, control: bool) -> VoiceMute {
    VoiceMute {
        muted,
        reason: (muted_by == Some(MutedBy::Sleep)).then_some(MuteReason::Sleep),
        muted_by,
        control,
        hears_name: false,
    }
}

/// Each hand, on a lamp nobody muted, asleep, muted by a person, and muted by a computer alone.
#[test]
fn a_hand_asks_by_the_mute_it_found() {
    let found = [
        stood(false, None, false),
        stood(true, Some(MutedBy::Sleep), false),
        stood(true, Some(MutedBy::Button), false),
        stood(true, None, true),
    ];
    // `s` asleep, `l` a lift, `-` nothing.
    for (source, gesture, quiet, wanted) in [
        ("head", "tap", "attend", "--ll"),
        ("head", "stroke", "stroke", "-l-l"),
        ("head", "hold", "sleep", "s--s"),
        ("head", "touch", "notice", "----"),
        ("primary", "tap", "stop", "-lll"),
        ("primary", "hold", "software_mute", "s--s"),
        ("primary", "hold", "shutdown", "----"),
        ("reset", "hold", "factory_reset", "----"),
        ("strip", "hold", "sleep", "----"),
    ] {
        let event = felt(source, gesture, quiet, 1);
        let got: String = (found.iter())
            .map(|stood| match asked(&event, Some(stood)) {
                None => '-',
                Some(ask) => {
                    assert_eq!(ask.check(), Ok(()));
                    assert_eq!(ask.muted, ask.reason == Some(MuteReason::Sleep));
                    if ask.muted { 's' } else { 'l' }
                }
            })
            .collect();
        assert_eq!(got, wanted, "{source} {gesture} {quiet}");
        let shadow = TouchEvent {
            enabled: false,
            ..event
        };
        assert!(
            found
                .iter()
                .all(|stood| asked(&shadow, Some(stood)).is_none())
        );
    }
}

/// What the gate refuses is asked again when it next says its mute: a mute until it is taken, a lift
/// only while the mute is the one the hand found. A hand that wakes the lamp and stays doesn't put it
/// back to sleep. Before the gate's first word, only a mute is asked.
#[test]
fn a_mute_is_asked_until_it_is_taken_and_a_lift_only_of_the_mute_it_found() {
    let root = std::path::PathBuf::from(format!("/tmp/mute-ask-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bus = Bus::new(&root).unwrap();
    let mut gate = Server::bind_private(
        &bus,
        GateMuteRequest::SERVICE,
        GateMuteRequest::STEM,
        "gate",
        &[pai_bus::service::Writer::same_user()],
    )
    .unwrap();
    let mut said = bus
        .publisher_declared(VoiceMute::GATE_TOPIC, &VoiceMute::declaration(), "gate")
        .unwrap();
    let mut asker = Asker::start(&bus).unwrap();
    let asleep = stood(true, Some(MutedBy::Sleep), false);
    // The next ask, the gate saying `stood` meanwhile.
    fn next(
        gate: &mut Server,
        said: &mut pai_bus::Publisher,
        stood: &VoiceMute,
    ) -> (Request, bool) {
        let until = Instant::now() + Duration::from_secs(20);
        loop {
            if let Some(request) = gate.recv(Duration::from_millis(50)).unwrap() {
                let ask: GateMuteRequest = serde_json::from_value(request.body.clone()).unwrap();
                return (request, ask.muted);
            }
            said.publish_json(1, stood).unwrap();
            assert!(Instant::now() < until, "nothing asked");
        }
    }
    let kept = |muted| Ok(json!({"muted": muted, "kept": true}));

    let refused = || Err("the disk is full".to_owned());
    let quiet = |gate: &mut Server, said: &mut pai_bus::Publisher, stood: &VoiceMute| {
        let until = Instant::now() + Duration::from_secs(1);
        while Instant::now() < until {
            said.publish_json(1, stood).unwrap();
            let asked = gate.recv(Duration::from_millis(50)).unwrap();
            assert!(asked.is_none(), "{:?}", asked.map(|asked| asked.body));
        }
    };

    // Before the gate's first word: no lift, and a mute.
    asker.felt(&felt("head", "stroke", "stroke", 1));
    asker.felt(&felt("head", "hold", "sleep", 2));
    let (request, muted) = next(&mut gate, &mut said, &asleep);
    assert!(muted);
    gate.reply(request, kept(true)).unwrap();

    said.publish_json(1, &asleep).unwrap();
    asker.felt(&felt("head", "stroke", "stroke", 3));
    let (request, muted) = next(&mut gate, &mut said, &asleep);
    assert!(!muted);
    gate.reply(request, refused()).unwrap();
    let (request, muted) = next(&mut gate, &mut said, &asleep);
    assert!(!muted, "asked again");
    gate.reply(request, kept(false)).unwrap();
    // The same hand, still there.
    let open = stood(false, None, false);
    said.publish_json(1, &open).unwrap();
    asker.felt(&felt("head", "hold", "sleep", 3));
    quiet(&mut gate, &mut said, &open);

    // A mute refused is asked again, whatever else has come meanwhile.
    asker.felt(&felt("head", "hold", "sleep", 4));
    for answer in [refused(), kept(true)] {
        let (request, muted) = next(&mut gate, &mut said, &stood(true, None, true));
        assert!(muted);
        gate.reply(request, answer).unwrap();
    }
    // A lift refused, and the person muted anew meanwhile: let go.
    said.publish_json(1, &asleep).unwrap();
    asker.felt(&felt("head", "stroke", "stroke", 5));
    let (request, muted) = next(&mut gate, &mut said, &asleep);
    assert!(!muted);
    gate.reply(request, refused()).unwrap();
    quiet(
        &mut gate,
        &mut said,
        &stood(true, Some(MutedBy::Button), false),
    );

    // This program begun again, the gate still there: its first mute is a new one, not the old answer.
    let mut asker = Asker::start(&bus).unwrap();
    said.publish_json(1, &open).unwrap();
    asker.felt(&felt("primary", "hold", "software_mute", 1));
    let (request, muted) = next(&mut gate, &mut said, &open);
    assert!(muted);
    gate.reply(request, kept(true)).unwrap();
    let _ = std::fs::remove_dir_all(&root);
}
