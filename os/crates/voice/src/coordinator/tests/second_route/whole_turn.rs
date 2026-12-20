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

fn exercise(cut: bool) -> Run {
    let _one = super::super::pilot_faults::one_session();
    // The same recorded sound drives both admissions. The scripted
    // recognizer supplies the words independently of the waveform.
    let mut recording = super::super::duplex::stop_recording();
    recording.resize(
        recording.len().div_ceil(CAPTURE_SAMPLES) * CAPTURE_SAMPLES,
        0,
    );
    let pcm: Arc<[i16]> = recording.into();
    let (engine, check) = whole_turn_engine(cut, ANSWER_SAMPLES);
    let run = run_with_engine(
        Script {
            recording: Some(pcm.clone()),
            speech_frames: (pcm.len() / CAPTURE_SAMPLES) as u64,
            only: true,
            second: false,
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
    run
}

#[test]
fn answer_reaches_the_speaker() {
    let run = exercise(false);
    assert_eq!(run.finished(1)["outcome"], "audio_written_unscored");
    assert_eq!(run.events("turn_finished").len(), 1);
    let answer = run.played(1);
    assert!(answer.iter().all(|&v| v == 7));
    assert_eq!(answer.len() * RENDER_SAMPLES, ANSWER_SAMPLES);
}

#[test]
fn cut_in_retires_the_answer() {
    let run = exercise(true);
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
