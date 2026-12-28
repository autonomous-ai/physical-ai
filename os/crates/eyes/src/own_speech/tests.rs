use super::*;
use crate::speaking::Mouths;
use pai_msgs::SpeakingState;

/// A model for tests: a window more than half of whose samples are loud is
/// sure speech, any other sure silence.
struct Loud {
    resets: u32,
}

impl Probability for Loud {
    fn probability(&mut self, window: &[f32]) -> Result<f32> {
        let loud = window.iter().filter(|sample| sample.abs() > 0.5).count();
        Ok(if 2 * loud > window.len() { 1.0 } else { 0.0 })
    }

    fn skip(&mut self, _window: &[f32]) {}

    fn reset(&mut self) {
        self.resets += 1;
    }
}

fn feed() -> Feed<Loud> {
    Feed::new(Loud { resets: 0 })
}

/// A 20 ms block, loud (speech to [`Loud`]) or silent.
fn block(loud: bool) -> Vec<i16> {
    vec![if loud { 30_000 } else { 0 }; 320]
}

/// Blocks 20 ms apart from sequence `first`, published exactly at their
/// ends from `t0_us`, loud where `loud` says.
fn give(feed: &mut Feed<Loud>, spans: &mut Spans, t0_us: u64, first: u64, loud: &[bool]) {
    for (k, &loud) in loud.iter().enumerate() {
        let sequence = first + k as u64;
        let at_us = t0_us + (sequence + 1) * 20_000;
        feed.block(&block(loud), sequence, at_us, false, spans);
    }
}

/// Probabilities, one a window from 0: the spans as (from, end) in ms.
fn spans_of(probabilities: &[f32]) -> (Vec<(u64, u64)>, Spans) {
    let mut smoother = Smoother::default();
    let mut spans = Spans::default();
    for (k, &probability) in probabilities.iter().enumerate() {
        smoother.push(probability, k as u64 * WINDOW_US, &mut spans);
    }
    let mut out: Vec<(u64, u64)> = spans
        .closed
        .iter()
        .map(|(from, end)| (from / 1_000, end / 1_000))
        .collect();
    if let Some(from) = spans.open_from_us {
        out.push((from / 1_000, u64::MAX));
    }
    (out, spans)
}

#[test]
fn the_switch_is_on_only_as_on() {
    assert!(on(Some("on")));
    for value in [
        None,
        Some(""),
        Some("ON"),
        Some("1"),
        Some("true"),
        Some("on "),
    ] {
        assert!(!on(value), "{value:?}");
    }
}

#[test]
fn the_model_path_is_the_product_one_unless_set() {
    assert_eq!(model_path_from(None), PathBuf::from(MODEL_FILE));
    assert_eq!(model_path_from(Some("".into())), PathBuf::from(MODEL_FILE));
    assert_eq!(
        model_path_from(Some("/tmp/model.onnx".into())),
        PathBuf::from("/tmp/model.onnx")
    );
}

/// The eyes' own span at the look's frame is the line, from where it began,
/// and the look tells the detector it was made.
#[test]
fn on_the_line_is_the_eyes_own_spans_at_the_frame() {
    let shared = Shared::default();
    assert!(!shared.looking(1_000_000));
    shared.with(|spans| {
        spans.open(1_000_000, 1_100_000);
        spans.close(1_000_000, 2_000_000, 2_000_000);
        spans.open(5_000_000, 8_000_000);
        spans.paused();
    });
    let line = |look_us: u64, now_us: u64| shared.heard_at_look(look_us, now_us).line();
    assert_eq!(line(900_000, 3_100_000), None);
    assert_eq!(line(1_500_000, 3_100_000), Some(1_000_000));
    assert_eq!(line(3_100_000, 3_100_000), None);
    assert_eq!(line(4_999_999, 9_000_000), None);
    // The open span covers its start as far as it has come; in its pause,
    // nothing past that.
    assert_eq!(line(5_000_000, 5_100_000), Some(5_000_000));
    assert_eq!(line(7_000_000, 7_100_000), Some(5_000_000));
    assert_eq!(line(8_000_000, 8_100_000), None);
    // The talk going on, later looks are in it too.
    shared.with(|spans| spans.voiced(8_050_000));
    assert_eq!(line(8_200_000, 8_300_000), Some(5_000_000));
    assert!(shared.looking(8_300_000));
    assert!(!shared.looking(8_300_000 + LOOKS_GONE_US));
}

/// A look in a pause asked before the talk comes back reads no speech; the
/// same look asked after it does, as the span then covers the pause.
#[test]
fn a_look_in_a_pause_reads_speech_once_the_talk_comes_back() {
    let mut smoother = Smoother::default();
    let mut spans = Spans::default();
    let mut k = 0u64;
    let mut push = |probability: f32, spans: &mut Spans| {
        smoother.push(probability, k * WINDOW_US, spans);
        k += 1;
    };
    for _ in 0..10 {
        push(0.99, &mut spans);
    }
    // A 0.32 s pause: the look at 0.5 s into it is past the tail.
    let pause_look_us = 10 * WINDOW_US + 200_000;
    for _ in 0..10 {
        push(0.0, &mut spans);
    }
    assert!(spans.is_open());
    assert!(spans.span_at(pause_look_us).is_none());
    for _ in 0..5 {
        push(0.99, &mut spans);
    }
    assert!(spans.span_at(pause_look_us).is_some());
}

/// #10076's HOLD P3: while its newest window is speech an open span covers
/// a later look only up to GAP_US past that window's end, the gap after
/// which the detector's thread ends it itself; so a thread that died
/// outside the lock leaves no line open for every later look.
#[test]
fn an_open_span_goes_on_past_its_newest_window_only_for_the_gap() {
    let mut spans = Spans::default();
    spans.open(1_000_000, 1_500_000);
    for at_us in [1_200_000, 1_500_000, 1_500_000 + GAP_US] {
        assert!(spans.span_at(at_us).is_some(), "{at_us}");
        assert_eq!(spans.span_at(at_us), Some(1_000_000), "{at_us}");
    }
    assert!(spans.span_at(1_500_001 + GAP_US).is_none());
    assert_eq!(spans.span_at(1_500_001 + GAP_US), None);
    assert!(spans.is_open(), "the thread ends it, not the ask");
    // The next speech window moves the bound on.
    spans.voiced(1_532_000);
    assert!(spans.span_at(1_532_000 + GAP_US).is_some());
    assert!(spans.span_at(1_532_001 + GAP_US).is_none());
    // In a pause, only to its end so far.
    spans.paused();
    assert!(spans.span_at(1_531_999).is_some());
    assert!(spans.span_at(1_532_000).is_none());
}

#[test]
fn spans_older_than_kept_are_let_go() {
    let mut spans = Spans::default();
    spans.close(0, 1_000_000, 2_000_000);
    spans.close(3_000_000, 4_000_000, 4_000_000);
    assert!(spans.span_at(500_000).is_some());
    // At 12.5 s the first (ended at 1 s) is past KEPT_US; the second isn't.
    spans.close(11_000_000, 12_000_000, 1_000_000 + KEPT_US + 1_500_000);
    assert!(spans.span_at(500_000).is_none(), "{:?}", spans.closed);
    assert!(spans.span_at(3_500_000).is_some());
}

/// Blocks in, spans out: a second of talk after half a second of silence
/// opens 96 ms in, put back to its first window, and ends
/// TAIL_BACK_US before the last loud window's end, once HANGOVER_US has passed.
#[test]
fn the_feed_times_windows_by_the_blocks_and_makes_spans() {
    let mut feed = feed();
    let mut spans = Spans::default();
    let t0 = 1_000_000_000;
    let mut loud = vec![false; 25];
    loud.extend([true; 50]);
    loud.extend([false; 50]);
    give(&mut feed, &mut spans, t0, 0, &loud);
    assert_eq!(spans.opened, 1);
    assert!(!spans.is_open());
    // The talk is from 500 ms to 1500 ms after t0. The windows are 32 ms
    // from t0: the first one wholly loud starts at 512 ms.
    let (from, end) = spans.closed[0];
    assert_eq!(from, t0 + 512_000);
    // The last window with any of the talk: [1472, 1504) ms, half loud.
    assert_eq!(end, t0 + 1_504_000 - TAIL_BACK_US);
    assert!(spans.span_at(t0 + 1_000_000).is_some());
    assert!(spans.span_at(t0 + 512_000 - 1).is_none());
    assert!(spans.span_at(t0 + 1_504_000 - TAIL_BACK_US).is_none());
    // 78 whole windows came; read in bursts of 4, the last 2 still wait.
    assert_eq!(feed.windows, 76);
    assert!(feed.flush(&mut spans));
    assert_eq!(feed.windows, 125 * 20 / 32);
    assert_eq!(spans.closed.len(), 1);
}

/// "Hello" begins softly: it takes some windows until the model is sure, and the span starts where they began to be speech, not at the
/// first it is sure of. What was speech before a window that wasn't is no part of it, and neither is the span before.
#[test]
fn a_span_starts_where_its_first_soft_windows_do() {
    let ms = |window: u64| window * WINDOW_US / 1_000;
    let (spans, _) = spans_of(&[0.0, 0.5, 0.3, 0.35, 0.4, 0.99, 0.7, 0.98, 0.98]);
    assert_eq!(spans, [(ms(3), u64::MAX)]);
    // Music may lie under that bar for long: it is no beginning.
    let mut music = vec![0.3; 400];
    music.extend([0.99, 0.99]);
    assert_eq!(spans_of(&music).0, [(ms(400), u64::MAX)]);
    let mut twice = vec![0.4, 0.99, 0.99];
    twice.extend([0.0; 20]);
    twice.extend([0.5, 0.5, 0.99, 0.99]);
    let (spans, _) = spans_of(&twice);
    assert_eq!(spans, [(0, ms(3)), (ms(23), u64::MAX)]);
}

#[test]
fn the_feed_takes_out_the_publishing_jitter() {
    let mut feed = feed();
    let mut spans = Spans::default();
    let t0 = 1_000_000_000;
    // Each block published 3 to 17 ms late, never early: the windows are
    // timed from the smallest delay.
    for k in 0..100u64 {
        let late = [3_000, 17_000, 9_000, 3_000, 12_000][(k % 5) as usize];
        feed.block(
            &block(k >= 50),
            k,
            t0 + (k + 1) * 20_000 + late,
            false,
            &mut spans,
        );
    }
    assert!(spans.is_open());
    let from = spans.open_from_us.unwrap();
    // The talk starts at 1000 ms; the window [992, 1024) is mostly talk.
    assert_eq!(from, t0 + 3_000 + 992_000);
}

#[test]
fn a_lost_block_ends_the_open_span_and_starts_the_model_afresh() {
    let mut feed = feed();
    let mut spans = Spans::default();
    let t0 = 1_000_000_000;
    give(&mut feed, &mut spans, t0, 0, &[true; 30]);
    assert!(spans.is_open());
    // Block 30 never came.
    feed.block(&block(false), 31, t0 + 32 * 20_000, false, &mut spans);
    assert!(!spans.is_open());
    assert_eq!(feed.model.resets, 1);
    // It ended where the sound was last heard, its hangover cut.
    let (_, end) = spans.closed[0];
    assert!(end <= t0 + 30 * 20_000, "{end}");
    // The bus's own count of a gap does the same.
    give(&mut feed, &mut spans, t0, 32, &[true; 30]);
    assert!(spans.is_open());
    feed.block(&block(true), 62, t0 + 63 * 20_000, true, &mut spans);
    assert!(!spans.is_open());
}

#[test]
fn no_sound_for_the_gap_ends_the_span() {
    let mut feed = feed();
    let mut spans = Spans::default();
    let t0 = 1_000_000_000;
    give(&mut feed, &mut spans, t0, 0, &[true; 30]);
    assert!(spans.is_open());
    let last = t0 + 30 * 20_000;
    feed.quiet_since(last, last + GAP_US - 1, &mut spans);
    assert!(spans.is_open());
    feed.quiet_since(last, last + GAP_US, &mut spans);
    assert!(!spans.is_open());
    // Muted, nothing opens.
    feed.quiet_since(last, last + 10 * GAP_US, &mut spans);
    assert_eq!(spans.opened, 1);
}

/// After a mute the voice's count may go on from where it stopped, though a
/// minute has passed: the blocks are timed from when they come again.
#[test]
fn after_a_mute_the_blocks_are_timed_afresh() {
    let mut feed = feed();
    let mut spans = Spans::default();
    let t0 = 1_000_000_000;
    give(&mut feed, &mut spans, t0, 0, &[true; 30]);
    let last = t0 + 30 * 20_000;
    feed.quiet_since(last, last + GAP_US, &mut spans);
    assert!(!spans.is_open());
    // Blocks 30 on, published a minute later.
    let t1 = t0 + 60_000_000;
    for k in 0..10u64 {
        feed.block(
            &block(true),
            30 + k,
            t1 + (k + 1) * 20_000,
            false,
            &mut spans,
        );
    }
    assert!(spans.is_open());
    assert_eq!(spans.open_from_us().unwrap(), t1); // Never before reading began again.
}

/// One block, a mute, and the voice's count running on a minute later:
/// the timing starts afresh, though no window was read before the mute.
#[test]
fn a_mute_after_a_single_block_starts_the_timing_over() {
    let mut feed = feed();
    let mut spans = Spans::default();
    let t0 = 1_000_000_000;
    feed.block(&block(true), 0, t0 + 20_000, false, &mut spans);
    feed.quiet_since(t0 + 20_000, t0 + 20_000 + GAP_US, &mut spans);
    let t1 = t0 + 60_000_000;
    for k in 0..10u64 {
        feed.block(
            &block(true),
            1 + k,
            t1 + (k + 1) * 20_000,
            false,
            &mut spans,
        );
    }
    assert!(spans.is_open());
    assert_eq!(spans.open_from_us().unwrap(), t1); // Never before reading began again.
}

/// The voice drops 160 ms of sound without counting it: once every block of
/// the last 0.5 s is that late, the timing starts afresh from the new delay.
#[test]
fn a_hole_the_count_does_not_show_starts_the_timing_over() {
    let mut feed = feed();
    let mut spans = Spans::default();
    let t0 = 1_000_000_000;
    give(&mut feed, &mut spans, t0, 0, &[false; 50]);
    // Blocks 50 on are published 160 ms later than their count says.
    let hole = 160_000;
    for k in 50..120u64 {
        feed.block(
            &block(k >= 100),
            k,
            t0 + (k + 1) * 20_000 + hole,
            false,
            &mut spans,
        );
    }
    assert_eq!(feed.holes, 1);
    assert!(spans.is_open());
    // The talk starts at block 100, 2 s after t0 by the count, 160 ms later
    // in fact: within the window the timing's new start puts it in.
    let from = spans.open_from_us().unwrap();
    let truth = t0 + 2_000_000 + hole;
    assert!(from.abs_diff(truth) < WINDOW_US, "{from} against {truth}");
}

#[test]
fn the_lamps_own_voice_holds_the_sound_unread_and_a_while_after() {
    let mut voice = OwnVoice {
        bus: None,
        read_at_us: 0,
        speaking_until_us: 0,
    };
    assert!(!voice.held(1_000_000));
    voice.heard(true, 1_000_000);
    assert!(voice.held(1_000_000));
    assert!(voice.held(1_000_000 + OWN_VOICE_TAIL_US - 1));
    assert!(!voice.held(1_000_000 + OWN_VOICE_TAIL_US));
}

/// No look for 5 s (the camera closed) or the lamp speaking and 0.3 s after:
/// the sound is held unread; otherwise read.
#[test]
fn no_look_or_the_lamps_own_voice_holds_the_sound() {
    let shared = Shared::default();
    let mut voice = OwnVoice {
        bus: None,
        read_at_us: 0,
        speaking_until_us: 0,
    };
    let t = 10_000_000;
    // No look made yet.
    assert!(held_now(&shared, &mut voice, t));
    shared.looked(t);
    assert!(!held_now(&shared, &mut voice, t + 1));
    // The lamp speaks.
    voice.heard(true, t + 1_000);
    assert!(held_now(&shared, &mut voice, t + 2_000));
    assert!(held_now(
        &shared,
        &mut voice,
        t + 1_000 + OWN_VOICE_TAIL_US - 1
    ));
    assert!(!held_now(
        &shared,
        &mut voice,
        t + 1_000 + OWN_VOICE_TAIL_US
    ));
    // The looks stop.
    assert!(!held_now(&shared, &mut voice, t + LOOKS_GONE_US - 1));
    assert!(held_now(&shared, &mut voice, t + LOOKS_GONE_US));
}

/// A held block ends the open span at once and reads nothing; read again
/// after, the talk opens a new span, timed afresh.
#[test]
fn a_held_block_ends_the_span_and_reads_nothing() {
    let mut feed = feed();
    let mut spans = Spans::default();
    let t0 = 1_000_000_000;
    for k in 0..30u64 {
        assert!(feed.take(
            &block(true),
            k,
            t0 + (k + 1) * 20_000,
            false,
            false,
            false,
            &mut spans
        ));
    }
    assert!(spans.is_open());
    // The whole windows still waiting for their burst are read as the hold
    // begins, as a break reads them, and nothing after.
    let windows = feed.windows + feed.ready.len() as u64;
    assert_eq!(windows, 9_600 / WINDOW as u64);
    // The lamp speaks for 2 s: its echo is never read.
    for k in 30..130u64 {
        assert!(!feed.take(
            &block(true),
            k,
            t0 + (k + 1) * 20_000,
            false,
            false,
            true,
            &mut spans
        ));
        assert!(!spans.is_open());
    }
    assert_eq!(feed.windows, windows);
    assert_eq!(spans.opened, 1);
    // Someone talks after it: a new span, from its own time.
    let t1 = t0 + 131 * 20_000;
    for k in 0..10u64 {
        feed.take(
            &block(true),
            130 + k,
            t1 + (k + 1) * 20_000,
            false,
            false,
            false,
            &mut spans,
        );
    }
    assert!(spans.is_open());
    assert_eq!(spans.opened, 2);
    assert_eq!(spans.open_from_us().unwrap(), t1); // Never before reading began again.
}

/// Review P2: the lamp's own voice held the sound unread until T and the
/// person replies at once: the span starts at T, not 96 ms into the lamp's
/// own tail, so a look framed just before T reads no line.
#[test]
fn after_a_hold_no_span_starts_before_reading_began_again() {
    let mut feed = feed();
    let mut spans = Spans::default();
    let t0 = 1_000_000_000;
    for k in 0..50u64 {
        feed.take(
            &block(true),
            k,
            t0 + (k + 1) * 20_000,
            false,
            false,
            true,
            &mut spans,
        );
    }
    let t = t0 + 50 * 20_000;
    for k in 50..60u64 {
        feed.take(
            &block(true),
            k,
            t0 + (k + 1) * 20_000,
            false,
            false,
            false,
            &mut spans,
        );
    }
    assert!(spans.is_open());
    assert_eq!(spans.open_from_us().unwrap(), t);
    assert!(spans.span_at(t - 50_000).is_none());
    assert!(spans.span_at(t + 10_000).is_some());
}

/// The tuned settings by what they do, in numbers, so moving any of them
/// fails here: 2 windows at 0.98 open (0.97 never), and start
/// it no later than the first at 0.35; a pause
/// under 0.05 for 608 ms is inside, 640 ms ends it; 0.05 itself keeps it; the
/// end is the last such window's own end.
#[test]
fn the_tuned_settings_do_what_was_tuned() {
    let (spans, _) = spans_of(&[0.0, 0.97, 0.97, 0.97, 0.97, 0.0]);
    assert!(spans.is_empty());
    // One sure window alone opens nothing: two in a row are needed.
    let (spans, _) = spans_of(&[0.0, 0.99, 0.0, 0.0, 0.99, 0.0, 0.99, 0.0]);
    assert!(spans.is_empty(), "{spans:?}");
    let (spans, _) = spans_of(&[0.0, 0.0, 0.0, 0.0, 0.98, 0.98]);
    assert_eq!(spans, vec![(128, u64::MAX)]);
    let mut bridged = vec![0.99, 0.99];
    bridged.extend([0.04; 19]);
    bridged.extend([0.99, 0.99]);
    bridged.extend([0.0; 30]);
    let (spans, _) = spans_of(&bridged);
    assert_eq!(spans.len(), 1, "{spans:?}");
    let mut ended = vec![0.99, 0.99];
    ended.extend([0.04; 20]);
    ended.extend([0.99, 0.99]);
    let (spans, _) = spans_of(&ended);
    assert_eq!(spans.len(), 2, "{spans:?}");
    assert_eq!(spans[0], (0, 64));
    let mut kept = vec![0.99, 0.99];
    kept.extend([0.05; 40]);
    let (_, state) = spans_of(&kept);
    assert!(state.is_open());
    let mut three = vec![0.99; 3];
    three.extend([0.0; 25]);
    let (spans, _) = spans_of(&three);
    assert_eq!(spans, vec![(0, 96)]);
}

/// Looks may begin before the first block: the first span still starts no
/// earlier than the stream's first window.
#[test]
fn the_first_span_starts_no_earlier_than_the_stream() {
    let mut feed = feed();
    let mut spans = Spans::default();
    let t0 = 1_000_000_000;
    give(&mut feed, &mut spans, t0, 0, &[true; 10]);
    assert_eq!(spans.open_from_us().unwrap(), t0);
}

#[test]
fn a_restarted_voice_starts_the_timing_over() {
    let mut feed = feed();
    let mut spans = Spans::default();
    let t0 = 1_000_000_000;
    give(&mut feed, &mut spans, t0, 0, &[true; 30]);
    feed.restarted(&mut spans);
    assert!(!spans.is_open());
    // Its count begins at 0 again, 10 s on.
    let t1 = t0 + 10_000_000;
    let mut loud = vec![false, false];
    loud.extend([true; 8]);
    give(&mut feed, &mut spans, t1, 0, &loud);
    assert!(spans.is_open());
    // The talk starts at 40 ms; the window [32, 64) is mostly talk, and the
    // span starts there.
    assert_eq!(spans.open_from_us.unwrap(), t1 + 32_000);
}

/// The speaking read with HEARD given the eyes' own spans:
/// a talking face is speaking inside a span and not outside it.
#[test]
fn the_spans_reach_the_speaking_read() {
    let shared = Shared::default();
    shared.with(|spans| {
        spans.open(0, 100_000);
        spans.close(0, 2_500_000, 2_500_000);
    });
    let mut mouths = Mouths::heard_for_tests(false);
    let marks = [
        (0.0, 0.0),
        (20.0, 0.0),
        (10.0, 10.0),
        (0.0, 20.0),
        (20.0, 20.0),
    ];
    let said: Vec<SpeakingState> = (0..24u64)
        .map(|look| {
            let at_us = look * 250_000;
            mouths.set_head_moved(Some(false), 0);
            mouths.set_heard(shared.heard_at_look(at_us, at_us));
            let open = [0.003, 0.03, 0.004, 0.022, 0.002, 0.035][look as usize % 6];
            mouths
                .judge_with_diagnostics(1, &marks, Some(5.0), Some(open), at_us)
                .0
                .state
        })
        .collect();
    assert!(
        said[4..10].iter().all(|state| *state == SpeakingState::Yes),
        "{said:?}"
    );
    assert!(
        said[10..].iter().all(|state| *state != SpeakingState::Yes),
        "{said:?}"
    );
}

/// A moving mouth's `speaking` at looks 200 ms apart over `seconds` of sound,
/// each on a picture taken 100 ms before: somebody talks where `talks` says
/// (by the 20 ms block), and the block is held, or never comes, where `gone`
/// says.
fn a_mouth_that_moves(
    seconds: u64,
    talks: impl Fn(u64) -> bool,
    held: impl Fn(u64) -> bool,
    gone: impl Fn(u64) -> bool,
) -> Vec<(u64, SpeakingState)> {
    let shared = Shared::default();
    let mut feed = feed();
    let mut mouths = Mouths::heard_for_tests(false);
    let marks = [
        (0.0, 0.0),
        (20.0, 0.0),
        (10.0, 10.0),
        (0.0, 20.0),
        (20.0, 20.0),
    ];
    let (t0, mut last_us, mut said) = (1_000_000_000, 0, Vec::new());
    for k in 0..seconds * 50 {
        let now_us = t0 + (k + 1) * 20_000;
        if gone(k) {
            feed.quiet_since(last_us, now_us, &mut &shared);
        } else {
            last_us = now_us;
            let pcm = block(talks(k));
            feed.take(&pcm, k, now_us, false, false, held(k), &mut &shared);
        }
        if k % 10 == 9 {
            let look = k / 10;
            mouths.set_head_moved(Some(false), 0);
            mouths.set_heard(shared.heard_at_look(now_us - 100_000, now_us));
            let open = [0.003, 0.03, 0.004, 0.022, 0.002, 0.035][look as usize % 6];
            let (speaking, _) =
                mouths.judge_with_diagnostics(1, &marks, Some(5.0), Some(open), now_us);
            said.push(((k + 1) * 20, speaking.state));
        }
    }
    said
}

/// The one answer between `from` and `until`, in ms.
fn between(said: &[(u64, SpeakingState)], from: u64, until: u64) -> SpeakingState {
    let mut states = (said.iter())
        .filter(|(at, _)| (from..until).contains(at))
        .map(|(_, state)| *state);
    let first = states.next().unwrap();
    assert!(
        states.all(|state| state == first),
        "{from}..{until}: {said:?}"
    );
    first
}

/// #12964: while the lamp speaks the sound isn't read, so nobody can say
/// whether a mouth that moves is speaking. It was `no`.
#[test]
fn a_mouth_that_moves_while_the_lamp_speaks_is_not_known() {
    let lamp = |k: u64| (150..250).contains(&k);
    for talks in [false, true] {
        let said = a_mouth_that_moves(7, |_| talks, lamp, |_| false);
        let listening = if talks {
            SpeakingState::Yes
        } else {
            SpeakingState::No
        };
        assert_eq!(between(&said, 2_000, 3_000), listening, "{talks}");
        assert_eq!(between(&said, 3_200, 5_000), SpeakingState::Unknown);
        assert_eq!(between(&said, 5_400, 7_000), listening, "{talks}");
    }
}

/// #12964: a mute, or `pai-sound` begun again, in the middle of what
/// somebody says.
#[test]
fn a_mouth_that_moves_after_the_sound_was_gone_is_not_known() {
    let said = a_mouth_that_moves(7, |_| true, |_| false, |k| (150..250).contains(&k));
    assert_eq!(between(&said, 2_000, 3_000), SpeakingState::Yes);
    assert_eq!(between(&said, 3_400, 5_000), SpeakingState::Unknown);
    assert_eq!(between(&said, 5_400, 7_000), SpeakingState::Yes);
}

/// The looks come before the sound of their moment is read, 4 windows at a
/// time: in a quiet room that is still nobody, never not listening.
#[test]
fn between_two_bursts_the_eyes_still_listen() {
    let shared = Shared::default();
    let mut feed = feed();
    let t0 = 1_000_000_000;
    for k in 0..200u64 {
        let now_us = t0 + (k + 1) * 20_000;
        feed.take(&block(false), k, now_us, false, false, false, &mut &shared);
        let heard = shared.heard_at_look(now_us, now_us);
        // Until the first burst is read, nothing was.
        let wanted = if k < 6 {
            Heard::NotListening
        } else {
            Heard::Nobody
        };
        assert_eq!(heard, wanted, "{k}");
    }
}

#[test]
fn a_model_of_another_size_or_digest_is_refused() {
    let dir = std::env::temp_dir().join(format!("own-speech-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let small = dir.join("small.onnx");
    std::fs::write(&small, b"not a model").unwrap();
    let error = Vad::load(&small).err().unwrap().to_string();
    assert!(error.contains("unexpected size"), "{error}");
    let same_size = dir.join("same.onnx");
    std::fs::write(&same_size, vec![0u8; MODEL_BYTES as usize]).unwrap();
    let error = Vad::load(&same_size).err().unwrap().to_string();
    assert!(error.contains("pinned SHA256"), "{error}");
    assert!(Vad::load(&dir.join("none.onnx")).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// `make_reference.py`'s signal, number for number.
pub(super) fn made_up() -> Vec<i16> {
    const R: [(f64, f64); 3] = [
        (1.876397, -0.950231),
        (1.706480, -0.924465),
        (0.994942, -0.906491),
    ];
    let (mut st, mut ys, mut next_pulse) = (12345u64, [[0.0f64; 2]; 3], 0usize);
    (0..48_000usize)
        .map(|n| {
            st = (st * 1_103_515_245 + 12_345) % (1 << 31);
            let noise = ((st >> 16) % 401) as i64 - 200;
            let tenth = n / 1600;
            let voiced = (5..15).contains(&tenth) || (20..26).contains(&tenth);
            let mut x = 0.0;
            if n == next_pulse {
                next_pulse = n + 100 + (n / 800) % 7 * 5;
                if voiced {
                    x = 300.0 * (1 + (n / 1200) % 3) as f64;
                }
            }
            for (i, (a1, a2)) in R.iter().enumerate() {
                let y = a1 * ys[i][0] + a2 * ys[i][1] + x;
                ys[i][1] = ys[i][0];
                ys[i][0] = y;
                x = y * 0.5;
            }
            ((x + 0.5).floor() as i64 + noise).clamp(-32_768, 32_767) as i16
        })
        .collect()
}

fn reference() -> serde_json::Value {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/own_speech/reference.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn the_made_up_signal_is_the_references() {
    let reference = reference();
    let first: Vec<i64> = reference["first_samples"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_i64().unwrap())
        .collect();
    let made: Vec<i64> = made_up()[7990..8010]
        .iter()
        .map(|sample| i64::from(*sample))
        .collect();
    assert_eq!(made, first);
}

/// With the pinned model in `os/.cache/speech/` (models/speech/SOURCE.md):
/// the network computed here (`silero`) gives ONNX Runtime's probabilities
/// on the made-up signal, window by window with the state carried, to 1e-5.
#[test]
#[ignore = "needs silero_vad_16k_op15.onnx in os/.cache/speech"]
fn the_detector_reads_the_made_up_signal_as_onnx_runtime_does() {
    let mut vad = Vad::load(&cached_model()).unwrap();
    let samples: Vec<f32> = made_up()
        .iter()
        .map(|sample| f32::from(*sample) / 32_768.0)
        .collect();
    let expected: Vec<f64> = reference()["probabilities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_f64().unwrap())
        .collect();
    assert_eq!(expected.len(), samples.len() / WINDOW);
    for (k, want) in expected.iter().enumerate() {
        let got = vad
            .probability(&samples[k * WINDOW..(k + 1) * WINDOW])
            .unwrap();
        assert!(
            (f64::from(got) - want).abs() < 1e-5,
            "window {k}: here {got}, onnx runtime {want}"
        );
    }
    // Started afresh, the first window reads as the first did.
    vad.reset();
    let again = vad.probability(&samples[..WINDOW]).unwrap();
    assert!((f64::from(again) - expected[0]).abs() < 1e-5);
}

/// With the pinned model: the network computed here against tract running
/// the same file (the eyes' runtime until the CPU goal's change), window by
/// window with the state carried, on the made-up signal and on it with
/// made-up noise at four levels, held and skipped windows included: every
/// probability within 1e-5, and the state's every value within 1e-5 of its
/// size (the cell's values grow past 100, where a float's step is 1.5e-5).
#[test]
#[ignore = "needs silero_vad_16k_op15.onnx in os/.cache/speech"]
fn the_detector_gives_tracts_numbers_for_the_same_file() {
    use tract_onnx::prelude::*;
    let path = cached_model();
    let bytes = std::fs::read(&path).unwrap();
    let plan = tract_onnx::onnx()
        .model_for_read(&mut bytes.as_slice())
        .unwrap()
        .with_input_fact(0, f32::fact([1, CONTEXT + WINDOW]).into())
        .unwrap()
        .with_input_fact(1, f32::fact([2, 1, 128]).into())
        .unwrap()
        .with_input_fact(2, i64::scalar_fact().into())
        .unwrap()
        .into_optimized()
        .unwrap()
        .into_runnable()
        .unwrap();
    let clean: Vec<f32> = made_up()
        .iter()
        .map(|sample| f32::from(*sample) / 32_768.0)
        .collect();
    let mut noise = 12_345u64;
    let (mut worst, mut worst_state) = (0.0f32, 0.0f32);
    let mut windows = 0;
    for level in [0.0f32, 0.001, 0.03, 0.3] {
        let samples: Vec<f32> = clean
            .iter()
            .map(|sample| {
                noise = noise
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                let unit = (noise >> 40) as f32 / (1u64 << 24) as f32 * 2.0 - 1.0;
                (sample + level * unit).clamp(-1.0, 1.0)
            })
            .collect();
        let mut vad = Vad::load(&path).unwrap();
        let mut state = Tensor::zero::<f32>(&[2, 1, 128]).unwrap();
        let mut context = [0.0f32; CONTEXT];
        for (k, window) in samples.chunks_exact(WINDOW).enumerate() {
            // Every seventh window left unread, as the gate leaves one.
            if k % 7 == 6 {
                vad.skip(window);
                context.copy_from_slice(&window[WINDOW - CONTEXT..]);
                continue;
            }
            let got = vad.probability(window).unwrap();
            let mut input = context.to_vec();
            input.extend_from_slice(window);
            let outputs = plan
                .run(tvec!(
                    Tensor::from_shape(&[1, CONTEXT + WINDOW], &input)
                        .unwrap()
                        .into(),
                    state.clone().into(),
                    tensor0(i64::from(RATE)).into()
                ))
                .unwrap();
            let want = *outputs[0]
                .to_plain_array_view::<f32>()
                .unwrap()
                .iter()
                .next()
                .unwrap();
            state = outputs[1].clone().into_tensor();
            context.copy_from_slice(&window[WINDOW - CONTEXT..]);
            worst = worst.max((got - want).abs());
            let tract_state: Vec<f32> = state
                .to_plain_array_view::<f32>()
                .unwrap()
                .iter()
                .copied()
                .collect();
            for (here, there) in vad.state.values.iter().zip(&tract_state) {
                worst_state = worst_state.max((here - there).abs() / there.abs().max(1.0));
            }
            windows += 1;
        }
    }
    assert!(windows > 300, "{windows}");
    assert!(worst < 1e-5, "largest probability difference {worst}");
    assert!(
        worst_state < 1e-5,
        "largest state difference {worst_state} of its size"
    );
}

fn cached_model() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.cache/speech/silero_vad_16k_op15.onnx")
}

/// Light-ASD's read's ring is given to the detector's thread once, through
/// any clone of the spans; none until it is given.
#[test]
fn the_reads_ring_is_given_to_the_detectors_thread_once() {
    let shared = Shared::default();
    let thread = shared.clone();
    assert!(thread.2.get().is_none(), "no MFCCs until the read is given");
    let target = || crate::asd::mfcc::Target {
        sound: Default::default(),
        counts: Default::default(),
        open: Default::default(),
    };
    let given = target();
    assert!(shared.send_mfcc_to(given.clone()));
    assert!(!shared.send_mfcc_to(target()), "a second is refused");
    let seen = thread.2.get().expect("the thread's clone sees it");
    assert!(std::sync::Arc::ptr_eq(&seen.sound, &given.sound));
}

// Light-ASD's sound on the detector's thread (`crate::asd::mfcc`).

/// A 20 ms block of a made-up sound, `k` its count.
fn sounding(k: u64) -> Vec<i16> {
    (0..320u64)
        .map(|i| ((((k * 320 + i) * 7_919) % 4_001) as i64 - 2_000) as i16)
        .collect()
}

/// Blocks `counts` of the detector's sound through [`take`], block k
/// published at `t0_us` + its end, taken at `now_us`, never held.
fn take_blocks(
    feed: &mut Feed<Loud>,
    mfcc: &mut Option<crate::asd::mfcc::Filler>,
    shared: &Shared,
    t0_us: u64,
    counts: std::ops::Range<u64>,
    now_us: u64,
) {
    for k in counts {
        let pcm = sounding(k);
        let block = Block {
            restarted: false,
            gap: false,
            stamp_us: t0_us + (k + 1) * 20_000,
            sound: Some((k, &pcm)),
        };
        take(feed, mfcc, shared, &block, now_us, || false);
    }
}

#[test]
fn the_sound_is_made_before_the_hold_by_the_unclamped_stamp_and_restarted_before_the_split() {
    let target = crate::asd::mfcc::Target {
        sound: Default::default(),
        counts: Default::default(),
        open: std::sync::Arc::new(true.into()),
    };
    let shared = Shared::default();
    assert!(shared.send_mfcc_to(target.clone()));
    let now_us = 50_000_000;
    shared.looked(now_us);
    let mut feed = feed();
    let mut mfcc = None;
    // Published 1 s "ahead" of the thread's clock: the detector clamps its
    // time to now, the sound keeps the stamp, as the stand-in did.
    let t0_us = now_us + 1_000_000;
    for k in 0..10u64 {
        let pcm = sounding(k);
        let block = Block {
            restarted: false,
            gap: false,
            stamp_us: t0_us + (k + 1) * 20_000,
            sound: Some((k, &pcm)),
        };
        let made = std::cell::Cell::new(None);
        // Held: the detector reads nothing, the sound is made all the same,
        // and was made before the hold was asked.
        let took = take(&mut feed, &mut mfcc, &shared, &block, now_us, || {
            made.set(Some(target.counts.lock().unwrap().mfcc_records));
            true
        });
        assert_eq!(took, Took::Held);
        let frames = if k == 0 { 0 } else { 2 * k };
        assert_eq!(made.get(), Some(frames), "block {k}: made before the hold");
    }
    assert_eq!(feed.windows, 0, "the detector read nothing");
    assert_eq!(
        target.sound.lock().unwrap().oldest_us(),
        Some(t0_us),
        "timed by the stamp, not clamped to now"
    );
    // A restarted voice's first message, refused: its timing starts over
    // all the same, and no hold is asked of it.
    let restarted = Block {
        restarted: true,
        gap: false,
        stamp_us: t0_us + 5_000_000,
        sound: None,
    };
    let took = take(&mut feed, &mut mfcc, &shared, &restarted, now_us, || {
        panic!("a refused block is never held")
    });
    assert_eq!(took, Took::Refused);
    // Its count from 0, 5 s on: timed by it, not bunched behind the last.
    let t1_us = t0_us + 5_000_000;
    take_blocks(&mut feed, &mut mfcc, &shared, t1_us, 0..3, now_us);
    assert_eq!(
        target.sound.lock().unwrap().newest_us(),
        Some(t1_us + 30_000)
    );
}

/// Never asked: no frame is offered here.
struct Unasked;

impl crate::asd::Encoders for Unasked {
    fn visual(&mut self, _crops: &[f32]) -> std::result::Result<Vec<f32>, crate::npu::Failure> {
        Err(crate::npu::Failure::Failed("not asked".into()))
    }

    fn audio(&mut self, _mfcc: &[f32]) -> std::result::Result<Vec<f32>, crate::npu::Failure> {
        Err(crate::npu::Failure::Failed("not asked".into()))
    }
}

#[test]
fn the_camera_closing_empties_the_reads_ring_and_keeps_it_empty_until_it_opens() {
    let n = crate::npu::asd::EMBEDDING;
    let head =
        crate::asd::Head::from_numbers(n, &vec![0.0; 2 * (2 * 3 * n * n + 2 * 3 * n) + 2 * n + 2])
            .unwrap();
    let asd = crate::asd::Asd::start_with(head, Unasked).unwrap();
    let shared = Shared::default();
    assert!(shared.send_mfcc_to(asd.mfcc_target()));
    let (mut feed, mut mfcc) = (feed(), None);
    let ring = || {
        let sound = asd.sound.lock().unwrap();
        (sound.len(), sound.oldest_us())
    };
    // Stamped ahead of the clock, so the crop thread's 2 s by age keeps them.
    let t0_us = pai_ipc::monotonic_us() + 1_000_000;
    let now_us = pai_ipc::monotonic_us();
    shared.looked(now_us);
    // Looks made, but the camera not yet open: nothing.
    take_blocks(&mut feed, &mut mfcc, &shared, t0_us, 0..25, now_us);
    assert_eq!(ring(), (0, None));
    assert!(mfcc.is_none(), "nothing made");
    // Open: filled.
    asd.seeing();
    take_blocks(&mut feed, &mut mfcc, &shared, t0_us, 25..75, now_us);
    assert!(ring().0 > 90, "{:?}", ring());
    // Closed (a close, a failure or seeing not permitted all clear the read):
    // emptied at once, and kept empty though a look was made within 5 s.
    asd.clear();
    assert_eq!(ring(), (0, None));
    take_blocks(&mut feed, &mut mfcc, &shared, t0_us, 75..125, now_us);
    assert_eq!(ring(), (0, None));
    let filler = mfcc.as_ref().expect("made while open");
    assert_eq!(filler.blocks, 50, "none made while closed");
    // The crop thread takes the clear in turn (within its idle step).
    std::thread::sleep(Duration::from_micros(crate::asd::IDLE_CHECK_US + 100_000));
    assert_eq!(ring(), (0, None));
    // Open again: filled again, from the blocks after it opened.
    asd.seeing();
    take_blocks(&mut feed, &mut mfcc, &shared, t0_us, 125..175, now_us);
    let (frames, oldest) = ring();
    assert!(frames > 90, "{frames}");
    assert!(oldest >= Some(t0_us + 125 * 20_000), "{oldest:?}");
    // No look for 5 s, the camera open: none made, and the sound let go.
    let later_us = now_us + LOOKS_GONE_US;
    take_blocks(&mut feed, &mut mfcc, &shared, t0_us, 175..200, later_us);
    assert_eq!(mfcc.as_ref().unwrap().blocks, 100, "none made with no look");
    // Closed by permission's end the same way: emptied, kept empty.
    asd.clear();
    shared.looked(later_us);
    take_blocks(&mut feed, &mut mfcc, &shared, t0_us, 200..250, later_us);
    assert_eq!(ring(), (0, None));
}
