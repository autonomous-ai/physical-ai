//! The two orders of the world's facts against the text as it was written by hand before them: the same letters, over a
//! full world, one with each of its fields gone, and many drawn by lot.
use super::*;
use pai_world_text::facts::IN_NEED;
use serde_json::json;

const S: u64 = 1_000_000;
const NOW_US: u64 = 9_000 * S;

fn moment(stream: &Stream, cause: Cause, view: &View, now_us: u64) -> String {
    let mut text = format!("A new moment ({}).\n", cause_name(cause));
    if !view.time.is_empty() {
        text.push_str(&format!("It is {}.\n", view.time));
    }
    for routine in &view.due {
        text.push_str(&format!("A routine due now, from their page: {routine}\n"));
    }
    text.push_str(&format!("The picture: {}\n", view.picture));
    for one in &view.who {
        text.push_str(one);
        text.push('\n');
    }
    let now = view.now.clone().without_the_touch(&view.world);
    text.push_str(&now.words_with_gate(now_us, !view.closed));
    text.push_str(&stream.whose_time(view, now_us));
    if !stream.is_asked(view, now_us) {
        text.push_str(crate::weigh::WEIGHED);
    } else if !view.waits_for_it() && stream.weigh.is_due() {
        text.push_str(crate::weigh::NEW);
    }
    text.push_str(&pai_world_text::now::hand_told(&view.world, now_us));
    text.push_str(&stream.under_way(view, now_us));
    text.push_str(&in_need(view, now_us));
    if let Some(talk) = &view.talk {
        text.push_str(&talk.told());
    }
    attention(stream, &mut text, view, now_us, true);
    text
}

fn attention(stream: &Stream, text: &mut String, view: &View, now_us: u64, step: bool) {
    let owes: Vec<Owed> = (view.owes.iter().cloned())
        .chain(Owed::of_the_agent(view.works.as_ref(), &view.world))
        .collect();
    for owed in &owes {
        text.push_str(&owed.told(now_us));
    }
    text.push_str(&view.timers);
    if step && !owes.is_empty() {
        text.push_str(THE_REST);
    }
    if let Some(wait) = &view.waits_for {
        let long = for_how_long(now_us.saturating_sub(wait.since_us));
        text.push_str(&format!(
            "You are waiting for {}, for {long} now.\n",
            wait.what
        ));
    }
    if view.now.eyes_shut.is_none()
        && let Some(eyes) = stream.eyes(now_us)
    {
        text.push_str(&eyes);
        text.push('\n');
    }
}

fn facts(stream: &Stream, view: &View, now_us: u64, asked: &[String]) -> String {
    let mut text = String::new();
    for routine in &view.due {
        text.push_str(&format!("A routine due now, from their page: {routine}\n"));
    }
    for one in view.who.iter().chain(asked) {
        text.push_str(one);
        text.push('\n');
    }
    if view.now.eyes_shut.is_none() {
        if !view.picture.is_empty() {
            text.push_str(&format!("The picture: {}\n", view.picture));
        }
        if let Some(seeing) = &stream.last_seeing {
            text.push_str(&format!(
                "What you saw before, {}: \"{}\"\n",
                ago(now_us.saturating_sub(seeing.at_us)),
                quoted(&seeing.what)
            ));
        }
    }
    text.push_str(&what_a_skill_needs(view));
    text.push_str(&view.now.words_with_gate(now_us, !view.closed));
    text.push_str(&of_the_desk(&view.world, now_us, true));
    text.push_str(&as_they_sit(&view.world, &view.now, now_us));
    text.push_str(&stream.under_way(view, now_us));
    text.push_str(&in_need(view, now_us));
    if let Some(talk) = &view.talk {
        text.push_str(&talk.told());
    }
    attention(stream, &mut text, view, now_us, false);
    text
}

fn in_need(view: &View, now_us: u64) -> String {
    view.in_need_us.map_or_else(String::new, |said_us| {
        let ago = ago(now_us.saturating_sub(said_us));
        format!("Somebody is in need: {ago} {IN_NEED}\n")
    })
}

fn what_a_skill_needs(view: &View) -> String {
    let alone = view.world["people"]
        .as_array()
        .is_some_and(|people| people.len() == 1);
    let alone = if alone {
        "Nobody else is in view.\n"
    } else {
        ""
    };
    format!("{alone}{}", crate::linked::told(view.linked.as_deref()))
}

/// A world in which every fact there is has something to say.
fn full() -> Value {
    json!({
        "at_ms": NOW_US / 1_000, "people_in_view": 1, "known_in_view": 1, "facing_lamp": 1,
        "someone_talking": true, "conversation_open": true, "talking_to": "somebody else", "focus": "notebook",
        "people": [{"track": "t1", "name": "Ada", "facing": true, "turned": true, "visit": 4}],
        "here": {"someone": true, "since_us": 8_000 * S, "last_heard_us": 8_990 * S, "unwatched": true},
        "turn": {"state": "speaking", "since_us": 8_998 * S},
        "touch": {"what": "tap", "ms_ago": 4_000, "source": "hand"},
        "air": {"feel": "stuffy", "co2_ppm": 1_600, "since_us": 8_100 * S, "stuffy_since_us": 8_100 * S},
        "heard": {"music_playing_s": 240, "spoke_ms_ago": 900, "laughed_ms_ago": 20_000},
        "seen": {"face_ms_ago": 100, "raised_hand_ms_ago": 9_000, "light": {"dark": true, "since_us": 8_400 * S, "before_us": 60 * S}},
        "news": "somebody came", "watching_s": 8_000, "quiet_hours": true,
        "signals": {
            "desk": {"state": "head_down", "since_us": 8_300 * S, "sitting_since_us": 5_000 * S, "sat_until_us": 4_000 * S,
                "first_today": true, "last_seen": {"since_us": 5_000 * S, "drank_us": 6_000 * S},
                "seen_more": {"yawned_us": 8_000 * S, "drank_times": 2},
                "posture": {"window_s": 60, "bad_share": 0.4, "region": "neck"},
                "head_down": {"since_us": 8_300 * S}},
            "sits_since_us": 5_000 * S, "stood_up": {"sitting_s": 3_000},
            "head": {"hand": true, "since_us": 8_995 * S}, "camera": true,
            "told_to_wait": {"since_us": 8_900 * S}, "listening": {"since_us": 8_997 * S},
            "talk": {"line": "l-2", "since_us": 8_990 * S, "said": "One moment,"},
            "looking": [{"line": "l-1", "since_us": 8_980 * S, "what": ["the train to Bath"]}]
        },
        "self": {
            "ready": true, "ready_us": 10 * S, "hand": {"pushed": false, "since_us": 8_000 * S},
            "posture": {"stand": "awake", "share": 100, "since_us": 700 * S},
            "doing": [{"who": "skill", "what": "dance", "since_us": 8_996 * S}],
            "unwell": [{"part": "camera", "level": "error", "says": "does not open", "since_us": 8_000 * S}],
            "light": {"on": true, "colour": "warm", "level": 4, "whose": "person", "since_us": 8_000 * S, "drawn": true},
            "sign": {"what": "thinks", "since_us": 8_999 * S, "looks": {"moves": "breathes"}}
        },
        "happened": {"n": 9, "entries": [
            {"n": 7, "kind": "heard", "at_us": 8_980 * S, "ref": "l-1", "to_the_lamp": true, "heard": {"words": "which train do I take?"}},
            {"n": 8, "kind": "heard", "at_us": 8_990 * S, "ref": "l-2", "to_the_lamp": true, "heard": {"words": "and what's the time?"}}
        ]}
    })
}

fn view(world: Value) -> View {
    let works = json!({"store_id": "0a1b2c3d".repeat(4), "since_us": 200, "tasks": [
        {"id": 1, "status": "started", "line_us": 8_000 * S, "cause": "l-1", "goal": "a table for two"},
        {"id": 2, "status": "started", "line_us": 8_100 * S, "skill": "shopping"}
    ]});
    View {
        awake: true,
        people: 1,
        picture: picture(&world),
        now: Now::of(&world),
        works: Some(serde_json::from_value(works).unwrap()),
        talk: Talk::of(&world),
        in_need_us: Some(8_950 * S),
        owes: Owed::of(&world),
        waits_for: Some(pai_msgs::TalkWait {
            what: "their answer".into(),
            since_us: 8_970 * S,
        }),
        timers: "A timer is due in 12 s.\n".into(),
        time: "09:32 on Tuesday".into(),
        due: vec!["- 09:30 mon-fri: coffee".into()],
        asked: vec!["They asked you to stay quiet.".into()],
        who: vec![
            "Ada is in view.".into(),
            "Ada came back a minute ago.".into(),
        ],
        linked: Some(vec!["calendar".into()]),
        world,
        ..View::default()
    }
}

/// A thinking with its eyes on something and a last look behind it.
fn thinking() -> Stream {
    let mut stream = Stream::new(pai_mind::model::Scripted::new(vec![]), "opening".to_owned());
    stream.last_seeing = Some(pai_msgs::MindNotice {
        at_us: 8_960 * S,
        what: "a \"red\" mug\nby the lamp".into(),
        forgot_us: None,
    });
    let attends = json!({"step": "s-1", "to": "thing", "since_us": 8_990 * S});
    stream.attends = Some((
        serde_json::from_value(attends).unwrap(),
        Some("the mug".into()),
    ));
    stream
}

/// The record says of each letter where it came from.
fn is_whole(text: Text, which: &str) {
    let (words, pieces) = text.into_parts();
    let letters: usize = pieces.iter().map(|piece| piece.letters).sum();
    assert_eq!(letters, words.chars().count(), "{which}");
}

fn the_same(stream: &Stream, view: &View, which: &str) {
    let now = stream.world_told(Cause::Change, view, NOW_US);
    assert_eq!(
        &*now,
        moment(stream, Cause::Change, view, NOW_US),
        "{which}"
    );
    is_whole(now, which);
    is_whole(stream.moment(Cause::Change, view, NOW_US, 0), which);
    for asked in [&[][..], &view.asked[..]] {
        let now = stream.facts(view, NOW_US, asked);
        assert_eq!(&*now, facts(stream, view, NOW_US, asked), "{which}");
        is_whole(now, which);
    }
}

/// Each place in `world` that holds something, deepest last.
fn places(world: &Value, at: &str, all: &mut Vec<String>) {
    let each: Vec<(String, &Value)> = match world {
        Value::Object(fields) => (fields.iter()).map(|(k, v)| (k.clone(), v)).collect(),
        Value::Array(list) => (list.iter().enumerate())
            .map(|(n, v)| (n.to_string(), v))
            .collect(),
        _ => return,
    };
    for (name, value) in each {
        let place = format!("{at}/{name}");
        all.push(place.clone());
        places(value, &place, all);
    }
}

#[test]
fn every_fact_has_something_to_say_in_the_full_world() {
    let view = view(full());
    let owes = view.all_it_owes();
    let world = view.as_world(NOW_US, &owes);
    for fact in Fact::ALL {
        // Else the test beside this one would show nothing about it.
        let alone = view.world["people"].as_array().map(Vec::len) == Some(1);
        assert!(alone && !fact.told(&world).is_empty(), "{fact:?}");
    }
}

#[test]
fn both_orders_say_the_same_letters_as_the_text_written_by_hand() {
    let stream = thinking();
    let bare = Stream::new(pai_mind::model::Scripted::new(vec![]), "opening".to_owned());
    let mut all = Vec::new();
    places(&full(), "", &mut all);
    for stream in [&stream, &bare] {
        the_same(stream, &view(full()), "full");
        the_same(stream, &View::default(), "nothing known");
        for place in &all {
            let mut world = full();
            // A field that nobody knows is null here as it is absent there: every reader takes both the same.
            *world.pointer_mut(place).unwrap() = Value::Null;
            the_same(stream, &view(world), place);
        }
    }
    // By lot, always the same one: some fields gone, and what comes beside the world too.
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
    let mut lot = |of: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % of
    };
    for n in 0..2_000 {
        let mut world = full();
        for place in &all {
            if lot(12) == 0
                && let Some(value) = world.pointer_mut(place)
            {
                *value = Value::Null;
            }
        }
        if lot(6) == 0 {
            world["signals"]["eyes_shut"] = json!({"why": "slide", "since_us": 8_000 * S});
        }
        let mut view = view(world);
        view.closed = lot(5) == 0;
        view.faced = lot(3) == 0;
        view.conversation_open = lot(3) == 0;
        if lot(4) == 0 {
            view.works = None;
        }
        if lot(4) == 0 {
            view.owes.clear();
        }
        if lot(4) == 0 {
            view.talk = None;
        }
        if lot(4) == 0 {
            view.in_need_us = None;
        }
        if lot(4) == 0 {
            view.waits_for = None;
        }
        if lot(4) == 0 {
            view.timers.clear();
        }
        if lot(4) == 0 {
            view.time.clear();
        }
        if lot(4) == 0 {
            view.due.clear();
        }
        if lot(4) == 0 {
            view.who.clear();
        }
        if lot(4) == 0 {
            view.picture.clear();
        }
        match lot(3) {
            0 => view.linked = None,
            1 => view.linked = Some(vec![]),
            _ => {}
        }
        the_same(
            if lot(2) == 0 { &stream } else { &bare },
            &view,
            &format!("lot {n}"),
        );
    }
}

/// Acts that stand right behind each other and went as they should are one line of an entry, each named and in their order. One that didn't, or that
/// anything else stands behind, keeps its own line and its place.
#[test]
fn acts_in_a_row_are_one_line_and_what_went_wrong_keeps_its_own() {
    let mut stream = thinking();
    let act = |n: u64, what: &str, went: &str, times: usize| {
        let did = Did {
            ask: String::new(),
            at_us: n * S,
            what: what.into(),
            went: went.into(),
        };
        What::Act(Act {
            did,
            asked: None,
            times,
        })
    };
    for (n, what) in [
        (1, act(1, "move.called", "did", 1)),
        (2, act(2, "act.bow", "did", 1)),
        (3, act(3, "move.look_at_face", "did", 2)),
        (4, act(4, "move.lean", "cut", 1)),
        (5, act(5, "move.nod", "did", 1)),
        (6, What::World("arrived".into())),
        (7, act(7, "light.warm", "did", 1)),
        (8, act(8, "move.look_up", "did, your_ask", 1)),
    ] {
        stream.happens(n * S, n * S, what);
    }
    let entry = Entry::new(9 * S, "09:32", "seeing: a desk\nactions: none".into());
    stream.conversation.keep(entry, true);
    let told: Vec<String> = stream.history().into_iter().map(|(text, _)| text).collect();
    assert_eq!(
        told,
        [
            "At 09:32:\n  - your acts, in this order: move.called; bow; move.look_at_face, 2 times in a row (each did)\n  \
             - your act: move.lean (cut)\n  - your act: move.nod (did)\n  - arrived\n  - your act: light.warm (did)\n  \
             - your act: move.look_up (did, your ask)"
        ]
    );
}
