//! Recorded PCM and scripted VAD, transcription, chat and synthesis. Both
//! sides of provider IPC are real. Scenario time is not device latency.
use super::*;
use crate::second_provider::{Engine, whole_turn_engine, worker};
use pai_audio::{CAPTURE_SAMPLES, RENDER_SAMPLES};

/// Replace only the provider peer. Drive its Tokio timers with the scenario
/// and release its cooperative child only when the worker itself has exited.
pub(super) fn start(
    peer: Peer,
    parent: &mut Worker,
    boot: BootId,
    engine: Engine,
    startup: &mut StartupEvents,
) -> impl FnMut(Instant, &Mutex<Seen>) -> io::Result<()> + use<> {
    let Peer {
        channels,
        mut input,
        child_pid,
        role,
        ..
    } = peer;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .start_paused(true)
        .build()
        .unwrap();
    let mut task = Some(runtime.spawn(worker::run(channels, boot, engine, None, None)));
    runtime.block_on(tokio::task::yield_now());
    let control = &mut parent.channels.control;
    assert!(matches!(
        control.receive().unwrap(),
        Some(WorkerEvent::Ready)
    ));
    let Some(WorkerEvent::ProviderLink { link }) = control.receive().unwrap() else {
        panic!("missing initial link");
    };
    startup.cloud.observe(link, monotonic_us()).unwrap();
    move |deadline, seen| {
        let Some(handle) = &task else { return Ok(()) };
        runtime.block_on(async {
            tokio::time::advance(crate::scenario_clock::STEP).await;
            tokio::task::yield_now().await;
        });
        if handle.is_finished() {
            runtime.block_on(task.take().unwrap()).unwrap()?;
            drop(input.take());
            crate::scenario_clock::wait_child_exited(
                child_pid,
                crate::scenario_clock::host_deadline().unwrap_or(deadline),
            )?;
            seen.lock().unwrap().stopped.push(role);
        }
        Ok(())
    }
}

// Keep synthesis running past the speaker's credit window at cut-in.
const ANSWER_SAMPLES: usize = 6 * 24_000;

/// The marks of the first answer, "It is noon.": its first word, its last,
/// and past its end.
const MARKS: [(&str, u32); 3] = [("first", 0), ("noon", 6), ("end", 11)];

/// How long after "first" plays "noon" may be told to: 4 characters at 15 a second (266,667 us), and what the
/// speaker's figures, which move a few packets at a time, make of it by when enough of the sound has come.
const NOON_US: std::ops::RangeInclusive<i64> = 240_000..=293_000;

/// Who answers: the voice's own route, whose marks the test puts there, or the mind, whose marks come with its words.
#[derive(Clone, Copy, PartialEq)]
enum Answers {
    Voice,
    Mind,
}

fn exercise(cut: bool, from: Answers) -> (Run, Vec<pai_msgs::VoicePhrase>) {
    let _one = super::super::pilot_faults::one_session();
    // The same recorded sound drives both admissions. The scripted
    // recognizer supplies the words independently of the waveform.
    let mut recording = super::super::duplex::stop_recording();
    recording.resize(
        recording.len().div_ceil(CAPTURE_SAMPLES) * CAPTURE_SAMPLES,
        0,
    );
    let pcm: Arc<[i16]> = recording.into();
    // The coordinator's alone, as on the lamp, where the route is another
    // process: the pieces and their sound come to it as the route sends them.
    let phrases = Arc::new(crate::phrases::Phrases::default());
    let marks = MARKS.map(|(id, at)| pai_msgs::WordMark {
        id: id.into(),
        at,
        voice: None,
    });
    if from == Answers::Voice {
        for mark in &marks {
            phrases.mark(1, "line-1", mark.clone());
        }
    }
    let root = std::env::temp_dir().join(format!(
        "voice-phrases-{}-{cut}-{}",
        std::process::id(),
        from == Answers::Mind
    ));
    let _ = std::fs::remove_dir_all(&root);
    let bus = pai_bus::Bus::new(&root).unwrap();
    let mut told = bus.subscribe(pai_msgs::VoicePhrase::TOPIC, "test").unwrap();
    let mut answers = bus.subscribe(pai_msgs::VoiceNow::TOPIC, "test").unwrap();
    let mut places = bus
        .subscribe(pai_msgs::VoiceSentence::TOPIC, "test")
        .unwrap();
    let out = crate::bus_out::BusOut::on(&bus).unwrap();
    TEST_PHRASES.with(|slot| *slot.borrow_mut() = Some((out, phrases)));
    let of_the_mind = (from == Answers::Mind).then(|| marks.to_vec());
    let (engine, check) = whole_turn_engine(cut, ANSWER_SAMPLES, of_the_mind);
    let run = run_with_engine(
        Script {
            recording: Some(pcm.clone()),
            speech_frames: (pcm.len() / CAPTURE_SAMPLES) as u64,
            only: true,
            turn_taking: TurnTaking::VadOnly,
            speak_again: cut.then_some(When::Accepted(8)),
            mute_at_frame: Some(1_100),
            ..Script::question(Live::Answer(0))
        },
        Some(engine),
    );
    run.assert_clean();
    check(&pcm);
    let writes = run.events("speaker_first_write");
    assert_eq!(writes.len(), if cut { 2 } else { 1 });
    for write in writes {
        let endpoint = run
            .events("local_endpoint")
            .into_iter()
            .find(|e| e["turn"] == write["turn"])
            .unwrap();
        let delay = write["at_us"].as_u64().unwrap() - endpoint["at_us"].as_u64().unwrap();
        eprintln!(
            "turn {} endpoint to first accepted write: {delay} scenario us",
            write["turn"]
        );
        assert!(delay <= 3_000_000);
    }
    let mut phrases = Vec::new();
    while let Some(message) = told.recv(Duration::from_millis(20)).unwrap() {
        phrases.push(message.parse::<pai_msgs::VoicePhrase>().unwrap());
    }
    // The line answered, each second's repeats left out: the mind's own, from
    // its asking to its end or its cut, and nobody after it.
    let mut answered: Vec<Option<String>> = Vec::new();
    while let Some(message) = answers.recv(Duration::from_millis(20)).unwrap() {
        answered.push(message.parse::<pai_msgs::VoiceNow>().unwrap().answers);
    }
    answered.dedup();
    let lines: Vec<_> = answered.iter().flatten().map(String::as_str).collect();
    let asked: &[&str] = match (from, cut) {
        (Answers::Voice, _) => &[],
        (Answers::Mind, false) => &["line-1"],
        (Answers::Mind, true) => &["line-1", "line-2"],
    };
    assert_eq!(lines, asked, "{answered:?}");
    assert_eq!(answered.last(), Some(&None), "{answered:?}");
    // Where its one sentence lies: from its first sound, and to its last once all of it has come.
    let mut placed = Vec::new();
    while let Some(message) = places.recv(Duration::from_millis(20)).unwrap() {
        placed.push(message.parse::<pai_msgs::VoiceSentence>().unwrap());
    }
    placed.retain(|sentence| sentence.request == 1);
    let ends = ANSWER_SAMPLES as u64 * 1_000 / u64::from(pai_audio::RENDER_RATE);
    let begun = pai_msgs::VoiceSentence {
        request: 1,
        at: 0,
        characters: 11,
        from_ms: 0,
        to_ms: None,
    };
    let whole = pai_msgs::VoiceSentence {
        to_ms: Some(ends),
        ..begun
    };
    assert_eq!(placed.first(), Some(&begun), "{placed:?}");
    if !cut {
        assert_eq!(placed, [begun, whole]);
    }
    let _ = std::fs::remove_dir_all(&root);
    assert!(phrases.iter().all(|phrase| phrase.of == "line-1"));
    (run, phrases)
}

/// Each phrase told, with how long after the answer's first sound it plays.
fn after_first(run: &Run, phrases: &[pai_msgs::VoicePhrase]) -> Vec<(String, i64)> {
    let first = run.events("speaker_first_write")[0]["at_us"]
        .as_i64()
        .unwrap();
    phrases
        .iter()
        .map(|phrase| {
            let what = phrase.mark.clone().unwrap_or_else(|| "over".into());
            (what, phrase.at_us as i64 - first)
        })
        .collect()
}

#[test]
fn answer_reaches_the_speaker() {
    let (run, phrases) = exercise(false, Answers::Voice);
    // Its phrases, told as they play. Its sound is still coming when "noon"
    // is due, so that is placed by its words alone, 4 characters in at
    // 15 a second; what stands after the words goes as they end.
    let told = after_first(&run, &phrases);
    eprintln!("phrases after the first write, us: {told:?}");
    let names: Vec<_> = told.iter().map(|(what, _)| what.as_str()).collect();
    assert_eq!(names, ["first", "noon", "end", "over"]);
    assert_eq!(phrases[3].ended, Some(pai_msgs::PhrasesEnd::Done));
    assert!(told[0].1.abs() <= 30_000, "{told:?}");
    let noon = told[1].1 - told[0].1;
    assert!(NOON_US.contains(&noon), "{told:?}");
    assert!((5_900_000..=6_500_000).contains(&told[3].1), "{told:?}");
    assert_eq!(run.finished(1)["outcome"], "audio_written_unscored");
    assert_eq!(run.events("turn_finished").len(), 1);
    let answer = run.played(1);
    assert!(answer.iter().all(|&v| v == 7));
    assert_eq!(answer.len() * RENDER_SAMPLES, ANSWER_SAMPLES);
}

#[test]
fn cut_in_retires_the_answer() {
    let (run, phrases) = exercise(true, Answers::Voice);
    // Talked over after the first word: "noon", told ahead, is dropped with
    // the rest by the end, which comes before its time.
    let told = after_first(&run, &phrases);
    let names: Vec<_> = told.iter().map(|(what, _)| what.as_str()).collect();
    assert_eq!(names, ["first", "noon", "over"], "{told:?}");
    assert_eq!(phrases[2].ended, Some(pai_msgs::PhrasesEnd::Cut));
    assert!(told[2].1 < told[1].1, "{told:?}");
    assert_eq!(run.finished(1)["outcome"], "user_interrupted");
    let answer = run.played(1);
    assert!(answer.iter().all(|&v| v == 7));
    assert!((8..ANSWER_SAMPLES / RENDER_SAMPLES).contains(&answer.len()));
    assert_eq!(run.events("turn_finished").len(), 2);
    let admitted = run.events("input_admitted")[1]["at_us"].as_u64().unwrap();
    let retired = run.finished(1)["at_us"].as_u64().unwrap();
    assert!(retired <= admitted + 100_000);
    let owners: Vec<_> = run
        .seen
        .chunks
        .iter()
        .filter(|c| c.accepted)
        .map(|c| c.turn)
        .collect();
    assert_eq!(dedup(&owners), [1, 2]);
    assert_eq!(run.finished(2)["outcome"], "audio_written_unscored");
    assert_eq!(
        run.played(2),
        vec!["Okay.".len() as i16; 1_500usize.div_ceil(RENDER_SAMPLES)]
    );
}

/// The mind's marks come with its words, to the second worker; `voice/phrase` is told by the coordinator, another
/// process. Each kept a copy of its own and none of 37 marked moves was ever made on the lamp (Quiet 2 on #12464,
/// 24 Dec), while tests that gave both the same copy passed. Here nothing but what the one sends reaches the other.
#[test]
fn the_phrases_the_mind_marks_are_told_by_the_other_process() {
    let (run, phrases) = exercise(false, Answers::Mind);
    let told = after_first(&run, &phrases);
    let names: Vec<_> = told.iter().map(|(what, _)| what.as_str()).collect();
    assert_eq!(names, ["first", "noon", "end", "over"], "{told:?}");
    assert_eq!(phrases[3].ended, Some(pai_msgs::PhrasesEnd::Done));
    assert!(told[0].1.abs() <= 30_000, "{told:?}");
    let noon = told[1].1 - told[0].1;
    assert!(NOON_US.contains(&noon), "{told:?}");
}

/// Talked over, what the mind marked after the cut is never told, and its end says so: its moves are dropped.
#[test]
fn a_cut_answer_of_the_minds_tells_no_later_phrase() {
    let (run, phrases) = exercise(true, Answers::Mind);
    let told = after_first(&run, &phrases);
    let names: Vec<_> = told.iter().map(|(what, _)| what.as_str()).collect();
    assert_eq!(names, ["first", "noon", "over"], "{told:?}");
    assert_eq!(phrases[2].ended, Some(pai_msgs::PhrasesEnd::Cut));
}

/// A line the lamp starts itself, said word for word (`voice/say`): its
/// phrases are told under the ask that had it said.
#[test]
fn a_said_lines_marked_phrases_are_told_as_they_play() {
    let _one = super::super::pilot_faults::one_session();
    // The lamp starts it itself, so no talk an earlier test left may be on.
    let _thread = crate::provider_worker::tests::one_thread();
    *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
    let text = "Look at that. There it goes.";
    let marks = [("first", 0), ("there", 14), ("end", text.len() as u32)]
        .map(|(id, at)| pai_msgs::WordMark {
            id: id.into(),
            at,
            voice: None,
        })
        .to_vec();
    let (says, line, answered) =
        crate::say::Says::marked_line_for_test("mind.7.say-1", text, marks, vec![900; 2 * 24_000]);
    let root = std::env::temp_dir().join(format!("voice-phrases-said-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bus = pai_bus::Bus::new(&root).unwrap();
    let mut told = bus.subscribe(pai_msgs::VoicePhrase::TOPIC, "test").unwrap();
    let out = crate::bus_out::BusOut::on(&bus).unwrap();
    TEST_PHRASES.with(|slot| *slot.borrow_mut() = Some((out, Arc::default())));
    TEST_SAYS.with(|given| *given.borrow_mut() = Some(says));
    let run = run(Script {
        only: true,
        silent: true,
        say_at_frame: Some((200, line)),
        mute_at_frame: Some(1_200),
        ..Script::question(Live::Answer(12))
    });
    TEST_SAYS.with(|given| given.borrow_mut().take());
    run.assert_clean();
    let ended: Vec<_> = answered.try_iter().collect();
    assert!(
        matches!(
            ended.last(),
            Some(crate::say::Answer::Done(crate::say::Outcome::Spoken))
        ),
        "{ended:?}: {}",
        run.summary()
    );
    // Its first sound is told once, after its turn began and as its first phrase plays.
    let [
        crate::say::Answer::Begun(began_us),
        crate::say::Answer::Sounded(sounded_us),
        crate::say::Answer::Done(_),
    ] = ended[..]
    else {
        panic!("{ended:?}");
    };
    let mut phrases = Vec::new();
    while let Some(message) = told.recv(Duration::from_millis(20)).unwrap() {
        phrases.push(message.parse::<pai_msgs::VoicePhrase>().unwrap());
    }
    let _ = std::fs::remove_dir_all(&root);
    assert!(phrases.iter().all(|phrase| phrase.of == "mind.7.say-1"));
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
