use super::*;
use pai_msgs::Called;

/// `line`'s settled verdict.
pub(crate) fn verdict(line: &str, why: Option<CalledWhy>, kind: Option<CallKind>) -> CallVerdict {
    CallVerdict {
        line: line.into(),
        called: Called {
            open: why.is_some(),
            why,
        },
        score: None,
        waited_ms: 0,
        at_us: 1,
        kind,
        unsure: false,
        settled: true,
        over: Vec::new(),
        stop_sound: false,
        ended_us: None,
        again: None,
    }
}

/// Everything the voice does by a verdict, one row for each thing said.
#[test]
fn a_line_is_answered_as_it_was_settled() {
    use CallKind::{Pause, Start, Stop};
    for (why, kind, expected) in [
        (
            Some(CalledWhy::Name),
            Some(Start),
            Verdict::Play(SIMPLE_CALLED),
        ),
        (Some(CalledWhy::Touch), None, Verdict::Play(SIMPLE_CALLED)),
        (
            Some(CalledWhy::Computer),
            None,
            Verdict::Play(SIMPLE_CALLED),
        ),
        (
            Some(CalledWhy::Window),
            None,
            Verdict::Play(SIMPLE_GOING_ON),
        ),
        (Some(CalledWhy::ForMe), None, Verdict::Hold(THE_STREAMS)),
        (None, None, Verdict::Hold(NOT_CALLED)),
        (Some(CalledWhy::Window), Some(Stop), Verdict::Hold(STOPPED)),
        (None, Some(Stop), Verdict::Hold(STOPPED)),
        (Some(CalledWhy::Window), Some(Pause), Verdict::Hold(PAUSED)),
    ] {
        assert_eq!(
            answered(&verdict("l", why, kind)),
            expected,
            "{why:?} {kind:?}"
        );
    }
}

/// A turn waits for its own line's settled verdict, however long, and no
/// early one, nor another line's, is taken for it.
#[tokio::test(start_paused = true)]
async fn a_turn_waits_for_its_lines_settled_verdict() {
    crate::hearing::line_is(9_301, Some("settled-1"));
    let settled = Arc::new(Settled::default());
    let turn = {
        let settled = settled.clone();
        tokio::spawn(async move { settled.of(9_301).await })
    };
    let early = CallVerdict {
        settled: false,
        ..verdict("settled-1", Some(CalledWhy::Name), None)
    };
    settled.take(early);
    settled.take(verdict("settled-2", Some(CalledWhy::Name), None));
    tokio::time::sleep(Duration::from_secs(60)).await;
    assert!(!turn.is_finished());
    let said = verdict("settled-1", None, None);
    settled.take(said.clone());
    assert_eq!(turn.await.unwrap(), Some(said));
}

/// A line only the stream can still call is not the voice's to answer: its turn
/// ends at that early verdict. An early stop, not called either, is no such one, nor one `pai-call`
/// is unsure of.
#[test]
fn a_line_left_to_the_stream_is_let_go_before_it_is_settled() {
    let early = |line: &str, kind| CallVerdict {
        settled: false,
        ..verdict(line, None, kind)
    };
    let settled = Settled::default();
    crate::hearing::line_is(9_304, Some("settled-4"));
    settled.take(early("settled-4", Some(CallKind::Stop)));
    assert_eq!(settled.now(9_304), None);
    settled.take(CallVerdict {
        unsure: true,
        ..early("settled-4", None)
    });
    assert_eq!(settled.now(9_304), None, "said before its words were read");
    settled.take(early("settled-4", None));
    let said = settled.now(9_304).expect("the voice's part is known");
    assert_eq!(answered(&said), Verdict::Hold(NOT_CALLED));
    // The stream's yes is then the mind's own to answer.
    settled.take(verdict("settled-4", Some(CalledWhy::ForMe), None));
    let said = settled.now(9_304).expect("settled");
    assert_eq!(answered(&said), Verdict::Hold(THE_STREAMS));
}

/// A request with no line, a sound with no words, is told so: it waits for no
/// verdict, as none will come.
#[tokio::test(start_paused = true)]
async fn a_turn_with_no_line_waits_for_nothing() {
    let settled = Arc::new(Settled::default());
    let turn = {
        let settled = settled.clone();
        tokio::spawn(async move { settled.of(9_303).await })
    };
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(!turn.is_finished());
    crate::hearing::line_is(9_303, None);
    assert_eq!(turn.await.unwrap(), None);
}

/// Over a real bus, as `pai-call` says them.
#[test]
fn the_settled_verdicts_come_from_the_bus() {
    let root = Path::new("/tmp").join(format!("vc-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    crate::hearing::line_is(9_302, Some("settled-3"));
    let settled = start(&root).unwrap();
    let bus = Bus::new(&root).unwrap();
    let said = verdict("settled-3", Some(CalledWhy::Window), None);
    bus.publisher_declared(CallVerdict::TOPIC, &CallVerdict::declaration(), "call")
        .unwrap()
        .publish_json(pai_bus::monotonic_us(), &said)
        .unwrap();
    let until = std::time::Instant::now() + Duration::from_secs(2);
    while settled.now(9_302).is_none() && std::time::Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(settled.now(9_302), Some(said));
    let _ = std::fs::remove_dir_all(&root);
}

/// A bus that can't be read yet leaves the lines waiting for `pai-call`, and
/// is read once it can be.
#[test]
fn a_bus_that_cannot_be_read_yet_is_tried_again() {
    let root = Path::new("/tmp").join(format!("vc-late-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    // A file where the bus's directory goes: nobody can subscribe there.
    std::fs::write(&root, "").unwrap();
    crate::hearing::line_is(9_305, Some("settled-5"));
    let settled = start(&root).unwrap();
    std::thread::sleep(LOOK_EVERY * 2);
    assert_eq!(settled.now(9_305), None);
    std::fs::remove_file(&root).unwrap();
    let said = verdict("settled-5", Some(CalledWhy::Name), None);
    let mut call = Bus::new(&root)
        .unwrap()
        .publisher_declared(CallVerdict::TOPIC, &CallVerdict::declaration(), "call")
        .unwrap();
    let until = std::time::Instant::now() + Duration::from_secs(5);
    while settled.now(9_305).is_none() && std::time::Instant::now() < until {
        call.publish_json(pai_bus::monotonic_us(), &said).unwrap();
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(settled.now(9_305), Some(said));
    let _ = std::fs::remove_dir_all(&root);
}
