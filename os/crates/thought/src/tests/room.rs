//! What it wished to say and found no room for goes out with the room, and no thought begins for it: 45 of the 119 thoughts of an hour that the
//! end of something of its own had begun came of a remark let go as others were talking (30 December, #13196).
use super::*;

/// A stream that asks its model only when something is new, and that wished for a remark at 1 s. `speaks`: somebody does as it is refused.
async fn refused(speaks: bool) -> (std::sync::Arc<Scripted>, Stream) {
    let mut turns = vec![Turn::says(&[WONDERS])];
    turns.extend((0..60).map(|_| Turn::says(&[RECORD])));
    let model = Scripted::new(turns);
    let mut stream = Stream::new(model.clone(), "opening".into()).only_when_something_is_new();
    stream.poll(1_000_000, &among(true), Fresh::default());
    until_said(&mut stream, 2_000_000, &among(true)).await;
    for at_s in 3..6 {
        assert!(goes_on(&mut stream, at_s, &among(speaks)).await.is_empty());
    }
    stream.poll(6_000_000, &among(speaks), no_room("1-0"));
    (model, stream)
}

/// The seconds at which its voice was asked for the remark once more, one look a second.
async fn asks(stream: &mut Stream, seconds: std::ops::Range<u64>, speaks: bool) -> Vec<u64> {
    let mut out = Vec::new();
    for at_s in seconds {
        if !goes_on(stream, at_s, &among(speaks)).await.is_empty() {
            out.push(at_s);
        }
    }
    out
}

/// Two talk for a minute, and stop. It is said once, as they have stopped, and neither the refusal nor the wait asks for a thought.
#[tokio::test]
async fn it_goes_out_once_they_have_stopped_and_no_thought_begins_for_it() {
    let (model, mut stream) = refused(true).await;
    let thoughts = model.asked().len();
    assert!(asks(&mut stream, 7..67, true).await.is_empty());
    let at = asks(&mut stream, 67..200, false).await;
    assert!(matches!(at[..], [76..=77]), "{at:?}");
    assert_eq!(model.asked().len(), thoughts, "no thought for it");
}

/// Two take turns, with three seconds between their sentences: none of these gaps is room, and it isn't asked in any.
#[tokio::test]
async fn a_gap_between_two_sentences_is_no_room() {
    let (model, mut stream) = refused(true).await;
    let thoughts = model.asked().len();
    for turn in 0..20 {
        let at_s = 7 + 6 * turn;
        assert!(asks(&mut stream, at_s..at_s + 3, true).await.is_empty());
        assert!(
            asks(&mut stream, at_s + 3..at_s + 6, false)
                .await
                .is_empty()
        );
    }
    assert_eq!(asks(&mut stream, 127..200, false).await.len(), 1);
    assert_eq!(model.asked().len(), thoughts, "no thought for it");
}

/// Refused in a silence, as somebody listens on the phone: that the same silence goes on is no other moment. It is asked once more as they have
/// rested, and refused then not again before somebody has spoken and been quiet for longer than that.
#[tokio::test]
async fn a_silence_that_goes_on_is_no_new_room() {
    let (model, mut stream) = refused(false).await;
    let thoughts = model.asked().len();
    let at = asks(&mut stream, 7..60, false).await;
    assert!(matches!(at[..], [10..=16]), "{at:?}");
    stream.poll(60_000_000, &among(false), no_room("1-0-again-1"));
    assert!(asks(&mut stream, 61..180, false).await.is_empty());
    // They speak, and are quiet for less than it had been then, and then for longer.
    assert!(asks(&mut stream, 180..185, true).await.is_empty());
    let at = asks(&mut stream, 185..400, false).await;
    assert_eq!(at.len(), 1, "{at:?}");
    assert!(at[0] >= 184 + 10, "{at:?}");
    assert_eq!(model.asked().len(), thoughts, "no thought for it");
}

/// Before it is said it is still weighed by what is so then: with nobody there any more it is let go.
#[tokio::test]
async fn with_nobody_there_it_is_let_go() {
    let (_, mut stream) = refused(true).await;
    let empty = View {
        nobody_here: true,
        ..among(false)
    };
    for at_s in 7..60 {
        assert!(goes_on(&mut stream, at_s, &empty).await.is_empty());
    }
    assert!(asks(&mut stream, 60..90, false).await.is_empty());
}
