//! A line the lamp says of itself, through the coordinator, with the marks of its moves. Scenario time is
//! not device latency.
use super::*;
use pai_audio::CAPTURE_SAMPLES;

/// "Look at that. There it goes." said word for word (`voice/say`), and what is told of it. With `cut`, a
/// person talks over it from its first sound on: a recorded "stop".
fn said(cut: bool) -> (Vec<crate::say::Answer>, Vec<pai_msgs::VoicePhrase>, String) {
    let _one = super::super::pilot_faults::one_session();
    // The lamp starts it itself, so no talk an earlier test left may be on.
    let _thread = crate::provider_worker::tests::one_thread();
    *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
    let mut recording = super::super::duplex::stop_recording();
    recording.resize(
        recording.len().div_ceil(CAPTURE_SAMPLES) * CAPTURE_SAMPLES,
        0,
    );
    let text = "Look at that. There it goes.";
    let marks = [("first", 0), ("there", 14), ("end", text.len() as u32)]
        .map(|(id, at)| pai_msgs::WordMark {
            id: id.into(),
            at,
            voice: None,
            holds: false,
        })
        .to_vec();
    let (says, line, answered) =
        crate::say::Says::marked_line_for_test("mind.7.say-1", text, marks, vec![900; 2 * 24_000]);
    let root =
        std::env::temp_dir().join(format!("voice-phrases-said-{}-{cut}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bus = pai_bus::Bus::new(&root).unwrap();
    let mut told = bus.subscribe(pai_msgs::VoicePhrase::TOPIC, "test").unwrap();
    let out = crate::bus_out::BusOut::on(&bus).unwrap();
    TEST_PHRASES.with(|slot| *slot.borrow_mut() = Some((out, Arc::default())));
    TEST_SAYS.with(|given| *given.borrow_mut() = Some(says));
    let run = run(Script {
        only: true,
        silent: !cut,
        // The person's one line is the one over the lamp's.
        speech_from: 1_000_000,
        speech_frames: (recording.len() / CAPTURE_SAMPLES) as u64,
        recording: cut.then(|| recording.into()),
        speak_again: cut.then_some(When::Accepted(8)),
        turn_taking: TurnTaking::VadOnly,
        say_at_frame: Some((200, line)),
        mute_at_frame: Some(1_200),
        ..Script::question(Live::Answer(12))
    });
    TEST_SAYS.with(|given| given.borrow_mut().take());
    run.assert_clean();
    let mut phrases = Vec::new();
    while let Some(message) = told.recv(Duration::from_millis(20)).unwrap() {
        phrases.push(message.parse::<pai_msgs::VoicePhrase>().unwrap());
    }
    let _ = std::fs::remove_dir_all(&root);
    assert!(phrases.iter().all(|phrase| phrase.of == "mind.7.say-1"));
    (answered.try_iter().collect(), phrases, run.summary())
}

/// Its phrases are told under the ask that had it said.
#[test]
fn a_said_lines_marked_phrases_are_told_as_they_play() {
    let (ended, phrases, summary) = said(false);
    // Its first sound is told once, after its turn began and as its first phrase plays.
    let [
        crate::say::Answer::Begun(began_us),
        crate::say::Answer::Sounded(sounded_us),
        crate::say::Answer::Done(crate::say::Outcome::Spoken),
    ] = ended[..]
    else {
        panic!("{ended:?}: {summary}");
    };
    assert!(began_us <= sounded_us);
    let apart_us = phrases[0].at_us.abs_diff(sounded_us);
    assert!(apart_us < 250_000, "{apart_us} us apart");
    let told: Vec<_> = phrases
        .iter()
        .map(|phrase| {
            let what = phrase.mark.as_deref().unwrap_or("over");
            (what, phrase.at_us.saturating_sub(phrases[0].at_us) / 1_000)
        })
        .collect();
    let names: Vec<_> = told.iter().map(|(what, _)| *what).collect();
    assert_eq!(names, ["first", "there", "end", "over"], "{told:?}");
    // 16 of its 28 characters and pauses in, of two seconds.
    assert!((1_100..=1_260).contains(&told[1].1), "{told:?}");
    assert!((1_900..=2_300).contains(&told[3].1), "{told:?}");
}

/// Talked over, what the mind marked after the cut is never told, and its end says so: its moves are dropped.
#[test]
fn a_said_line_talked_over_tells_no_later_phrase() {
    let (ended, phrases, summary) = said(true);
    assert!(
        !matches!(
            ended.last(),
            Some(crate::say::Answer::Done(crate::say::Outcome::Spoken))
        ),
        "{ended:?}: {summary}"
    );
    let (last, before) = phrases.split_last().unwrap();
    assert_eq!(last.ended, Some(pai_msgs::PhrasesEnd::Cut), "{phrases:?}");
    assert_eq!(before.first().unwrap().mark.as_deref(), Some("first"));
    assert!(
        before
            .iter()
            .all(|phrase| phrase.mark.as_deref() != Some("end")),
        "{phrases:?}"
    );
}
