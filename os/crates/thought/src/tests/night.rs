//! Somebody has sent the lamp to sleep: it doesn't think on by the clock, and whatever happens is still thought about.
use super::*;

/// How many steps begin in ten minutes, one look every ten seconds; in the look `at`, `fresh` comes.
async fn steps(view: &View, at: u64, mut fresh: Option<Fresh>, fails: bool) -> usize {
    let quiet = "thought: nothing\nactions: nothing";
    let first = fails.then(|| Turn {
        end: End::Failed,
        ..Turn::says(&[])
    });
    let turns = first
        .into_iter()
        .chain((0..70).map(|_| Turn::says(&[quiet])));
    let model = Scripted::new(turns.collect());
    let mut stream = Stream::new(model.clone(), "opening".into());
    for look in 0..60 {
        let came = match look == at {
            true => fresh.take().unwrap_or_default(),
            false => Fresh::default(),
        };
        stream.poll(1_000_000 + look * 10_000_000, view, came);
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    model.asked().len()
}

fn event(what: &str) -> Option<Fresh> {
    Some(Fresh {
        events: vec![what.into()],
        ..Fresh::default()
    })
}

#[tokio::test]
async fn it_thinks_on_awake_and_rests_while_sent_to_sleep() {
    let asleep = View {
        sent_to_sleep: true,
        closed: true,
        ..awake()
    };
    assert!(steps(&awake(), 0, None, false).await > 25);
    // Shut by the slide or muted, it isn't asleep.
    let closed = View {
        closed: true,
        ..awake()
    };
    assert!(steps(&closed, 0, None, false).await > 25);
    assert_eq!(steps(&asleep, 0, None, false).await, 0);
    assert_eq!(steps(&asleep, 30, event("touched"), false).await, 1);
    // A step that failed took nothing: what happened is thought about all the same.
    assert_eq!(steps(&asleep, 30, event("touched"), true).await, 2);
}
