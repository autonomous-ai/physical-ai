//! What has to happen in a room where nothing changes any more. The clock used to begin a thought every few seconds, and five things came
//! only with the next one: a wake-up call that nobody has answered, a remark and a skill that found no room, what had happened as a
//! step failed on the way, and a line that is no event (#13196, 30 Dec). Nothing here says what begins the thought, only that these don't wait for somebody to stir.
use super::*;
use crate::stream::DEFAULT_OPENING;

/// Nothing happens from `from_s` on for ten minutes, looked at once a second: what the stream says, with the second it said it in.
async fn stays_still(stream: &mut Stream, from_s: u64, view: &View) -> Vec<(u64, Out)> {
    let mut out = Vec::new();
    for at_s in from_s..from_s + 600 {
        for later in 0..2 {
            let now_us = at_s * 1_000_000 + later * 500_000;
            out.extend(
                (stream.poll(now_us, view, Fresh::default()).into_iter()).map(|one| (at_s, one)),
            );
            // What a scripted model says is there within its own next turn.
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    }
    out
}

/// Something that begins a thought at once, whatever else does.
fn comes() -> Fresh {
    Fresh {
        events: vec!["arrived (track-1)".into()],
        cause_id: Some("track-1".into()),
        ..Fresh::default()
    }
}

fn asks(out: &[(u64, Out)]) -> Vec<(u64, pai_msgs::ActRequest)> {
    let each = out.iter().flat_map(|(at_s, one)| {
        let one = std::slice::from_ref(one);
        said(one)
            .into_iter()
            .map(|ask| (*at_s, ask.clone()))
            .collect::<Vec<_>>()
    });
    each.collect()
}

/// They sleep on: the silence is the news. It looks a first time and gives them a moment, and then calls again.
#[tokio::test]
async fn somebody_who_sleeps_on_is_called_again() {
    let waits = "thought: give them a moment\nmy notes: Did they stir?\nactions: none";
    let again = "thought: they still need waking\nactions:\n- talk: wake_again";
    let mut turns = vec![Turn::says(&[waits])];
    turns.extend((0..700).map(|_| Turn::says(&[again])));
    let mut stream =
        Stream::new(Scripted::new(turns), DEFAULT_OPENING.into()).only_when_something_is_new();
    let (view, mut fresh) = wake::sleeps_on();
    fresh.events.push("outcome (wake-1)".into());
    stream.poll(wake::RANG, &view, fresh);
    let out = stays_still(&mut stream, wake::RANG / 1_000_000 + 1, &view).await;
    let rings = out.iter().filter_map(|(at_s, one)| match one {
        Out::Step(step, _) => Some((*at_s, crate::stream::act_requests(step, at_s * 1_000_000))),
        _ => None,
    });
    let rings = rings
        .filter(|(_, asks)| asks.iter().any(pai_msgs::ActRequest::rings))
        .count();
    assert_eq!(rings, 1, "called again, and once");
}

/// It wished to say something while they were talking. They have stopped, and nobody says or does anything more.
#[tokio::test]
async fn a_remark_that_found_no_room_is_said_into_the_quiet() {
    let mut turns = vec![Turn::says(&[WONDERS])];
    turns.extend((0..700).map(|_| Turn::says(&[RECORD])));
    let mut stream =
        Stream::new(Scripted::new(turns), "opening".into()).only_when_something_is_new();
    stream.poll(1_000_000, &among(true), comes());
    until_said(&mut stream, 2_000_000, &among(true)).await;
    stream.poll(3_000_000, &among(true), no_room("1-0"));
    let out = stays_still(&mut stream, 4, &among(false)).await;
    let asks = asks(&out);
    let [(_, say)] = asks.as_slice() else {
        panic!("{asks:?}");
    };
    assert_eq!(say.id, "1-0-again-1");
}

/// The same of a skill.
#[tokio::test]
async fn a_skill_that_found_no_room_begins_in_the_quiet() {
    let (_, stream) = air_found_no_room().await;
    let mut stream = stream.only_when_something_is_new();
    let out = stays_still(&mut stream, 63, &stale(false, "stuffy")).await;
    let begun = out.iter().filter_map(|(_, one)| match one {
        Out::Fits(fit) => fit.act_request(),
        _ => None,
    });
    let begun: Vec<_> = begun.map(|act| act.id).collect();
    assert_eq!(
        begun
            .iter()
            .filter(|id| id.ends_with("-fits-0-again-1"))
            .count(),
        1,
        "{begun:?}"
    );
}

/// The model gave no answer to a call, or as somebody came, which is told in no line: it is thought about all the same, though nothing
/// comes after it.
#[tokio::test]
async fn what_a_failed_step_was_told_is_thought_about_though_nothing_comes_after() {
    for (fresh, words) in [
        (called("what time is it?"), "what time is it?"),
        (comes(), "arrived (track-1)"),
    ] {
        let mut turns = vec![Turn::says(&["x"]).ending(End::Failed)];
        turns.extend((0..700).map(|_| Turn::says(&[RECORD])));
        let model = Scripted::new(turns);
        let mut stream = Stream::new(model.clone(), "opening".into()).only_when_something_is_new();
        stream.poll(1_000_000, &awake(), fresh);
        let out = stays_still(&mut stream, 2, &awake()).await;
        assert!(matches!(out[0].1, Out::Failed(..)), "{:?}", out[0]);
        let asked = model.asked();
        let told = asked.iter().skip(1).any(|ask| ask.words.contains(words));
        assert!(told, "{words}: asked {} times", asked.len());
    }
}

/// And one that is down isn't asked without end: five seconds, ten, twenty, forty, then once a minute ([`failed_wait`]).
#[tokio::test]
async fn a_model_that_is_down_is_asked_seldom() {
    let model = Scripted::new(
        (0..700)
            .map(|_| Turn::says(&["x"]).ending(End::Failed))
            .collect(),
    );
    let mut stream = Stream::new(model.clone(), "opening".into()).only_when_something_is_new();
    stream.poll(1_000_000, &awake(), called("what time is it?"));
    stays_still(&mut stream, 2, &awake()).await;
    let many = model.asked().len();
    assert!(
        (5..=15).contains(&many),
        "asked {many} times in ten minutes"
    );
}

/// What people say near the lamp, without calling it, begins no thought of its own ([`heard`]) and is told with the next: it is, though
/// nothing comes after it.
#[tokio::test]
async fn a_line_that_is_no_event_is_thought_about_though_nothing_comes_after() {
    let model = Scripted::new((0..700).map(|_| Turn::says(&[RECORD])).collect());
    let mut stream = Stream::new(model.clone(), "opening".into()).only_when_something_is_new();
    stream.poll(1_000_000, &awake(), comes());
    until_said(&mut stream, 2_000_000, &awake()).await;
    stream.poll(3_000_000, &awake(), heard("the kettle is on"));
    stays_still(&mut stream, 4, &awake()).await;
    let asked = model.asked();
    let told = asked
        .iter()
        .any(|ask| ask.words.contains("the kettle is on"));
    assert!(told, "asked {} times", asked.len());
}

/// An answer that can't be used is none: what it was asked about is thought about once more, though nothing comes after it. And a model
/// that never answers otherwise is asked no more often than one that is down.
#[tokio::test]
async fn an_answer_that_cant_be_used_is_asked_for_again_and_not_without_end() {
    for (rubbish, least, most) in [(1, 2, 3), (700, 5, 15)] {
        let mut turns: Vec<_> = (0..rubbish).map(|_| Turn::says(&["", ""])).collect();
        turns.extend((0..700).map(|_| Turn::says(&[RECORD])));
        let model = Scripted::new(turns);
        let mut stream = Stream::new(model.clone(), "opening".into()).only_when_something_is_new();
        stream.poll(1_000_000, &awake(), comes());
        let out = stays_still(&mut stream, 2, &awake()).await;
        assert!(matches!(out[0].1, Out::Refused(..)), "{:?}", out[0]);
        let many = model.asked().len();
        let told = model.asked()[1].words.contains("arrived (track-1)");
        assert!(told, "it is told once more who came");
        assert!(
            (least..=most).contains(&many),
            "{rubbish} of rubbish: asked {many} times in ten minutes"
        );
    }
}
