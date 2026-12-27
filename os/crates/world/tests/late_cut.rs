//! #12992, 8113773081. Timings from zq-timers12. Substitute text and
//! ids. Times in the recording were rounded to milliseconds. One asks
//! for the state at the end and at a point during the long wait.
use pai_bus::{Header, Kind, Message};
use pai_msgs::{LineBy, LineSource, PlayedEnd, SaidLine, SpeakerPlayed, Voice, VoiceState};
use pai_world::{
    World,
    read::{Clock, Counts, Input, feed},
};

const LAST: u64 = 70_031_139_108;

fn played(world: &mut World, at: u64, drop: bool) {
    let s = SpeakerPlayed {
        of: Some("remark".into()),
        from: if drop { 480 } else { 0 },
        to: 480,
        start_us: if drop { at } else { at - 20_000 },
        end_us: at,
        level: if drop { 0.0 } else { 0.4 },
        coming: vec![],
        ended: drop.then_some(PlayedEnd::Dropped),
    };
    s.check().unwrap();
    let msg = Message {
        header: Header {
            topic: SpeakerPlayed::TOPIC.into(),
            type_name: Some(SpeakerPlayed::TYPE.into()),
            kind: Kind::Event,
            enc: pai_bus::JSON.into(),
            source: "sound".into(),
            boot: "0123456789abcdef".into(),
            seq: if drop { 2 } else { 1 },
            at_us: at,
            at_unix_ms: 0,
            expires_ms: None,
            clock: None,
        },
        payload: serde_json::to_vec(&s).unwrap(),
        gap: 0,
        publisher_restarted: false,
        expired: false,
    };
    feed(
        world,
        Input::Played,
        &msg,
        Clock {
            now_us: at,
            now_unix_ms: 0,
        },
        &mut Counts::default(),
    );
}

#[test]
fn the_cut_is_told_minutes_after_the_last_samples() {
    let mut world = World::new();
    let speaking = VoiceState {
        state: Voice::Speaking,
        remark: true,
    };
    world.voice_state(&speaking, LAST - 1_975_000);
    played(&mut world, LAST, false);
    // Model the reported speaking state remaining fresh until the call.
    for sec in 0..192 {
        world.voice_state(&speaking, LAST + sec * 1_000_000);
    }
    world.voice_state(&VoiceState::of(Voice::Listening), LAST + 192_102_000);
    let before = world.snapshot(LAST + 192_170_000, false);
    world.voice_state(&speaking, LAST + 196_168_000);
    played(&mut world, LAST + 196_195_000, true);
    world.line(
        &SaidLine {
            text: "A remark.".into(),
            by: LineBy::Lamp,
            source: LineSource::Reply,
            app: None,
            request: None,
            cut: true,
            scope: None,
            ask: Some("remark".into()),
            own: None,
            answers: None,
        },
        LAST + 196_196_000,
    );
    world.voice_state(&VoiceState::of(Voice::Thinking), LAST + 196_206_000);
    let after = world.snapshot(LAST + 196_208_000, false);
    eprintln!(
        "age before words {:?}, after {:?}, window {}",
        before.lamp_last_spoke_ms_ago, after.lamp_last_spoke_ms_ago, after.window_left_ms
    );
    assert_eq!(after.lamp_last_spoke_ms_ago, Some(196_208));
    assert_eq!(after.window_left_ms, 0);
}
