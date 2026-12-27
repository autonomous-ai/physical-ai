//! The world is missing, or the lamp is offline: it can't think for a while. Not knowing who is there is no reason to forget
//! what they said (#13006, 27 Dec: one look without a world, and "it's Ana's birthday on Friday" was gone).
use super::*;

/// No world; or a world, and no connection.
fn cannot_think(blind: bool) -> View {
    match blind {
        true => crate::stream::view(None, Some(true)),
        false => View {
            awake: false,
            ..with(&[4])
        },
    }
}

/// The faces with these numbers are in view.
fn with(faces: &[u64]) -> View {
    let people: Vec<serde_json::Value> = faces.iter().map(|n| json!({"face": {"n": n}})).collect();
    View {
        world: json!({"people_in_view": faces.len(), "people": people}),
        ..awake()
    }
}

/// What people said, what waits for the next step and what it says it couldn't do, all of it, however long it was.
#[tokio::test]
async fn nothing_is_forgotten_while_it_cannot_think() {
    let gone = [
        (true, "you couldn't tell who or what was around you"),
        (false, "you couldn't think, as your connection was gone"),
    ];
    for (blind, why) in gone {
        for (for_us, long) in [(100_000, None), (40_000_000, Some("40 s"))] {
            let rests = Turn::says(&["actions: none\n"]);
            let model = Scripted::new(vec![rests.clone(), rests.clone(), rests.clone(), rests]);
            let mut stream = Stream::new(model.clone(), "opening".into());
            stream.poll(
                1_000_000,
                &with(&[4]),
                worded(1_000_000, "it's Ana's birthday"),
            );
            until_said(&mut stream, 1_100_000, &with(&[4])).await;
            // The step that began as that one ended ends without a world, and none begins after it.
            stream.poll(
                2_000_000,
                &cannot_think(blind),
                worded(2_000_000, "she turns six"),
            );
            until_said(&mut stream, 2_000_001, &cannot_think(blind)).await;
            let asked = model.asked().len();
            let until = 2_000_000 + for_us;
            for at_us in [2_000_002, until - 1] {
                assert!(
                    stream
                        .poll(at_us, &cannot_think(blind), Fresh::default())
                        .is_empty()
                );
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
            assert_eq!(model.asked().len(), asked, "none begins");
            stream.poll(until, &with(&[4]), Fresh::default());
            until_said(&mut stream, until + 1, &with(&[4])).await;
            let words = json!(model.asked()[asked].messages).to_string();
            assert!(words.contains("it's Ana's birthday"), "{words}");
            assert!(words.contains("she turns six"), "{words}");
            // As a gap, once; and one too short to have a length isn't told.
            let told = long.map(|long| format!("for {long} {why}"));
            assert_eq!(words.contains(why), told.is_some(), "{words}");
            assert!(told.is_none_or(|told| words.contains(&told)), "{words}");
            assert!(!words.contains("asleep"), "{words}");
            stream.poll(until + 4_000_000, &with(&[4]), Fresh::default());
            tokio::time::sleep(Duration::from_millis(20)).await;
            let next = model.asked()[asked + 1].words.clone();
            assert!(!next.contains("Events since the last moment"), "{next}");
        }
    }
}

/// Without a world first and then without a connection: only what was so all the time is told of all the time.
#[tokio::test]
async fn a_gap_of_two_kinds_tells_what_held_to_its_end() {
    for first in [true, false] {
        let rests = Turn::says(&["actions: none\n"]);
        let model = Scripted::new(vec![rests.clone(), rests.clone(), rests.clone(), rests]);
        let mut stream = Stream::new(model.clone(), "opening".into());
        stream.poll(1_000_000, &with(&[4]), Fresh::default());
        until_said(&mut stream, 1_100_000, &with(&[4])).await;
        // The step that began as that one ended ends in the gap.
        stream.poll(2_000_000, &cannot_think(first), Fresh::default());
        until_said(&mut stream, 2_000_001, &cannot_think(first)).await;
        let asked = model.asked().len();
        stream.poll(3_000_000, &cannot_think(!first), Fresh::default());
        stream.poll(62_000_000, &with(&[4]), Fresh::default());
        until_said(&mut stream, 62_000_001, &with(&[4])).await;
        let words = json!(model.asked()[asked].messages).to_string();
        assert!(words.contains("you couldn't think"), "{words}");
        assert!(!words.contains("who or what was around you"), "{words}");
    }
}

/// A step under way as the world goes ends as any other, and a warning in it goes out.
#[tokio::test]
async fn a_warning_under_way_goes_out_without_the_world() {
    let slow = Turn::says(&["actions:\n", "- talk: warn them that the pan is on fire\n"]);
    let model = Scripted::new(vec![slow.every(Duration::from_millis(30))]);
    let mut stream = Stream::new(model, "opening".into());
    stream.poll(1_000_000, &with(&[4]), Fresh::default());
    let mut out = stream.poll(1_010_000, &cannot_think(true), Fresh::default());
    out.extend(until_said(&mut stream, 1_020_000, &cannot_think(true)).await);
    let (step, _) = step_of(&out);
    assert_eq!(step.actions[0].what, "warn them that the pan is on fire");
}

/// What it keeps to say until they turn to it is theirs: a gap doesn't end it. Somebody else it knows doesn't get what is for
/// somebody it knows, and who isn't known yet is waited for. Of a stranger nobody can tell: another number is no other person.
#[tokio::test]
async fn a_promise_outlasts_a_gap_and_stays_theirs() {
    let with = |people: &[(u64, Option<&str>)]| {
        let people = people
            .iter()
            .map(|(n, person)| json!({"face": {"n": n}, "person": person}));
        View {
            faced: true,
            world: json!({"people": people.collect::<Vec<_>>()}),
            ..awake()
        }
    };
    let turned = || Fresh {
        turned: true,
        ..Fresh::default()
    };
    const ANA: Option<&str> = Some("p-00000000000000aa");
    const BEN: Option<&str> = Some("p-00000000000000bb");
    // Whom it was chosen for, who turns, and who that is a moment later. Said at once, a moment later, or let go.
    for (what, chosen, turns, then, said_at) in [
        ("the same one", (4, None), vec![(4, None)], None, Some(0)),
        (
            "known as they turn",
            (4, None),
            vec![(4, ANA)],
            None,
            Some(0),
        ),
        (
            "one more is there",
            (4, ANA),
            vec![(4, ANA), (5, None)],
            None,
            Some(0),
        ),
        ("no face to see", (4, ANA), vec![], None, Some(0)),
        (
            "a stranger, seen anew",
            (4, None),
            vec![(5, None)],
            None,
            Some(0),
        ),
        (
            "seen anew and known",
            (4, ANA),
            vec![(5, ANA)],
            None,
            Some(0),
        ),
        (
            "known a moment later",
            (4, ANA),
            vec![(5, None)],
            Some((5, ANA)),
            Some(1),
        ),
        (
            "another a moment later",
            (4, ANA),
            vec![(5, None)],
            Some((5, BEN)),
            None,
        ),
        ("somebody else", (4, ANA), vec![(5, BEN)], None, None),
    ] {
        let mut turns_of = vec![Turn::says(&[
            "actions:\n- when they turn to me: say hello\n",
        ])];
        turns_of.extend((0..6).map(|_| Turn::says(&["actions: none\n"])));
        let model = Scripted::new(turns_of);
        let mut stream = Stream::new(model.clone(), "opening".into());
        let away = View {
            faced: false,
            ..with(&[chosen])
        };
        stream.poll(1_000_000, &away, Fresh::default());
        until_said(&mut stream, 1_000_001, &away).await;
        assert!(stream.keeps_to_say(), "{what}");
        let is_said = |out: &[Out]| out.iter().any(|out| matches!(out, Out::Say(_)));
        // Turned to it while it can't think: kept still.
        let out = stream.poll(2_000_000, &cannot_think(false), turned());
        assert!(!is_said(&out) && stream.keeps_to_say(), "{what}");
        // It thinks again, and they are turned to it still: no second turn is waited for.
        let mut said = None;
        if is_said(&stream.poll(9_000_000, &with(&turns), Fresh::default())) {
            said = Some(0);
        }
        let last = then.map_or(turns.clone(), |then| vec![then]);
        if then.is_some() {
            assert!(
                said.is_none() && stream.keeps_to_say(),
                "{what}: waited for"
            );
            // No other turn: they are turned to it still.
            if is_said(&stream.poll(9_500_000, &with(&last), Fresh::default())) {
                said = Some(1);
            }
        }
        assert_eq!((said, stream.keeps_to_say()), (said_at, false), "{what}");
        until_said(&mut stream, 9_600_000, &with(&last)).await;
        stream.poll(13_000_000, &with(&last), Fresh::default());
        tokio::time::sleep(Duration::from_millis(20)).await;
        let words = json!(model.asked().last().unwrap().messages).to_string();
        let let_go = words.contains("let go, somebody else is there");
        assert_eq!(let_go, said_at.is_none(), "{what}: {words}");
    }
}
