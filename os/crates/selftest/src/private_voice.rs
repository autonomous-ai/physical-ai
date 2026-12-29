//! One question in the updater's disposable guest. This is never part of
//! the factory report. The guest has a bus of its own and no sound devices.
use pai_bus::{Bus, monotonic_us};
use pai_msgs::{
    AnswerOver, Audio, GateSenses, HearingLine, MindCause, MindDecision, PlayedEnd, SaidLine,
    SpeakerPlay, SpeakerPlayed, VoiceMute,
};
use std::{
    fs,
    io::{self, Write},
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

// Keep each spoken digit beside the spelling used for the question and the listener.
macro_rules! digit {
    ($name:literal) => {
        ($name, include_bytes!(concat!("../clips/", $name, ".pcm")))
    };
}
const DIGITS: [(&str, &[u8]); 10] = [
    digit!("zero"),
    digit!("one"),
    digit!("two"),
    digit!("three"),
    digit!("four"),
    digit!("five"),
    digit!("six"),
    digit!("seven"),
    digit!("eight"),
    digit!("nine"),
];
const ROOT: &str = "/run/question";
const RATE: u32 = 16_000;
const BLOCK: usize = 160;

fn tokens(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .flat_map(|s| {
            if s.bytes().all(|b| b.is_ascii_digit()) {
                s.bytes()
                    .map(|b| DIGITS[(b - b'0') as usize].0.into())
                    .collect()
            } else {
                vec![s.to_lowercase()]
            }
        })
        .collect()
}

fn require(ok: bool) -> io::Result<()> {
    if ok {
        Ok(())
    } else {
        Err(io::Error::other("private voice check failed"))
    }
}

#[derive(Default)]
struct Proof {
    line: Option<String>,
    decision: Option<String>,
    reply: Option<(String, String)>,
    ask: Option<String>,
    sent: u64,
    last: bool,
    heard: u64,
    whole: bool,
    next: Option<u64>,
    samples: Vec<i16>,
    requested: Vec<i16>,
    boundaries: Vec<usize>,
}

impl Proof {
    fn play(&mut self, play: SpeakerPlay, bytes: &[u8]) -> io::Result<()> {
        let id = play.of.ok_or_else(|| io::Error::other("no ask"))?;
        require(
            !play.drop
                && play.before.is_none()
                && !self.last
                && self.sent == play.from
                && self.ask.get_or_insert(id.clone()) == &id,
        )?;
        self.requested.extend(
            bytes
                .chunks_exact(2)
                .map(|b| i16::from_le_bytes([b[0], b[1]])),
        );
        self.boundaries.push(self.requested.len());
        self.sent += bytes.len() as u64 / 2;
        self.last = play.last;
        Ok(())
    }
    fn played(&mut self, end: SpeakerPlayed) -> io::Result<()> {
        // A separate final receipt can have an empty range after
        // all the sound, as opposed to riding on the last stretch.
        let marker = end.from == 0 && end.to == 0 && end.ended == Some(PlayedEnd::Whole);
        require(
            end.check().is_ok()
                && end.of.is_some()
                && end.of == self.ask
                && (marker || end.from == self.heard)
                && end.to >= end.from
                && end.to <= self.sent
                && end.end_us >= end.start_us
                && end.ended != Some(PlayedEnd::Dropped)
                && end.ended != Some(PlayedEnd::Failed),
        )?;
        if !marker {
            self.heard = end.to;
        }
        if end.ended == Some(PlayedEnd::Whole) {
            require(self.last && self.heard > 0 && self.heard == self.sent)?;
            self.whole = true;
        }
        Ok(())
    }
    fn capture(&mut self, payload: &[u8]) -> io::Result<()> {
        let (audio, bytes) = Audio::split(payload).map_err(io::Error::other)?;
        require(
            audio.channels == 1
                && audio.sample_format == Audio::S16LE
                && audio.sample_rate == Audio::SPEAKER_SAMPLE_RATE
                && bytes.len().is_multiple_of(2)
                && self.next.is_none_or(|next| next == audio.sequence),
        )?;
        self.next = Some(
            audio
                .sequence
                .checked_add(1)
                .ok_or_else(|| io::Error::other("sequence"))?,
        );
        if self.ask.is_none() {
            return require(bytes.iter().all(|n| *n == 0));
        }
        self.samples.extend(
            bytes
                .chunks_exact(2)
                .map(|b| i16::from_le_bytes([b[0], b[1]])),
        );
        Ok(())
    }
    fn complete(&self) -> bool {
        let Some((line, id)) = &self.reply else {
            return false;
        };
        self.whole
            && self.last
            && self.sent > 0
            && self.sent == self.heard
            && self.line.as_ref() == Some(line)
            && self.decision.as_ref() == Some(line)
            && self.ask.as_ref() == Some(id)
            && self.samples.len() as u64 >= self.sent
            && self.matches_blocks()
    }

    // A late play block can leave silence on the virtual card. Only
    // skip zeros before a block, never a sample inside the block.
    fn matches_blocks(&self) -> bool {
        let mut captured = self.samples.as_slice();
        let mut from = 0;
        let mut sounded = false;
        for &to in &self.boundaries {
            let block = &self.requested[from..to];
            from = to;
            if let Some(first) = block.iter().position(|s| *s != 0) {
                sounded = true;
                let Some(offset) = captured
                    .iter()
                    .position(|s| *s != 0)
                    .and_then(|at| at.checked_sub(first))
                else {
                    return false;
                };
                captured = &captured[offset..];
            }
            let Some(rest) = captured.strip_prefix(block) else {
                return false;
            };
            captured = rest;
        }
        sounded && captured.iter().all(|s| *s == 0)
    }
}

// Downsample the captured card to 16 kHz. A windowed sinc suppresses
// content above the new Nyquist frequency before taking each sample.
fn convert(samples: &[i16], rate: u32) -> Vec<u8> {
    use std::f64::consts::PI;
    let mut bytes = Vec::new();
    let cutoff = 0.9 * f64::from(RATE) / f64::from(rate);
    for i in 0..samples.len() * RATE as usize / rate as usize {
        let at = i as f64 * f64::from(rate) / f64::from(RATE);
        let mut total = 0.;
        let mut weight = 0.;
        let begin = (at as usize).saturating_sub(15);
        let end = (at as usize + 17).min(samples.len());
        for (j, sample) in samples[begin..end].iter().enumerate() {
            let x = PI * (at - (begin + j) as f64);
            let sinc = if x == 0. {
                cutoff
            } else {
                (x * cutoff).sin() / x
            };
            let w = sinc * (1. + (x / 16.).cos());
            total += f64::from(*sample) * w;
            weight += w;
        }
        bytes.extend(((total / weight).round() as i16).to_le_bytes());
    }
    bytes
}

// The clip manifest gives the pauses used in the offline transcription test.
fn fixture(attempt: u64) -> (String, [String; 2], Vec<u8>) {
    let (first, a) = DIGITS[(attempt % 10) as usize];
    let (second, b) = DIGITS[(attempt / 10 % 10) as usize];
    let question = format!("Hey Lamp, can you repeat just these two digits, {first}, {second}?");
    let mut pcm = Vec::new();
    for (ms, clip) in [
        (200, include_bytes!("../clips/opening.pcm").as_slice()),
        (150, a),
        (150, b),
        (500, &[]),
    ] {
        pcm.resize(pcm.len() + ms * RATE as usize / 1000 * 2, 0);
        pcm.extend_from_slice(clip);
    }
    (question, [first.into(), second.into()], pcm)
}

fn local(samples: &[i16]) -> io::Result<Vec<String>> {
    // Let the reader report a lone digit instead of forcing it to guess
    // a second one. Only an exact pair can pass the comparison below.
    let grammar = Path::new(ROOT).join("digits.jsgf");
    fs::write(
        &grammar,
        format!(
            "#JSGF V1.0;\ngrammar digits;\npublic <pair> = <digit> [<digit>];\n<digit> = {};\n",
            DIGITS.map(|(name, _)| name).join(" | ")
        ),
    )?;
    let mut read = Command::new("/usr/bin/pocketsphinx_continuous")
        .arg("-jsgf")
        .arg(grammar)
        .args([
            "-infile",
            "/dev/stdin",
            "-samprate",
            "16000",
            "-logfn",
            "/dev/null",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let sent = read
        .stdin
        .take()
        .unwrap()
        .write_all(&convert(samples, Audio::SPEAKER_SAMPLE_RATE));
    let output = read.wait_with_output()?;
    sent?;
    listener_words(output.status.success(), &output.stdout)
}

fn listener_words(success: bool, words: &[u8]) -> io::Result<Vec<String>> {
    require(success)?;
    Ok(tokens(
        std::str::from_utf8(words).map_err(io::Error::other)?,
    ))
}

fn matches_pair(heard: &[String], expected: &[String; 2]) -> bool {
    heard == expected
}

// The manual negative control runs the same listener first. Give the
// comparator a different first digit, even for a repeated pair. Never
// turn an actual misread into a match or a reader error into a miss.
fn verify(read: io::Result<Vec<String>>, expected: &[String; 2], wrong: bool) -> io::Result<bool> {
    let mut heard = read?;
    if wrong && let [first, _] = heard.as_mut_slice() {
        let other = DIGITS
            .iter()
            .find(|(name, _)| *name != expected[0])
            .expect("distinct digits");
        *first = other.0.into();
    }
    Ok(matches_pair(&heard, expected))
}

fn answer(attempt: u64, wrong: bool, stage: &mut &'static str) -> io::Result<bool> {
    let (question, expected, fixture) = fixture(attempt);
    let bus = Bus::new(Path::new(ROOT))?;
    let mut mic = bus.publisher_declared(Audio::TOPICS[0], &Audio::declaration(), "ears")?;
    let mut gate = bus.publisher_declared(GateSenses::TOPIC, &GateSenses::declaration(), "gate")?;
    let mut mute =
        bus.publisher_declared(VoiceMute::GATE_TOPIC, &VoiceMute::declaration(), "gate")?;
    let mut sources = [
        (HearingLine::TOPIC, HearingLine::TYPE),
        (SpeakerPlay::TOPIC, SpeakerPlay::TYPE),
        (SpeakerPlayed::TOPIC, SpeakerPlayed::TYPE),
        (Audio::PLAY_TOPIC, Audio::TYPE),
        (SaidLine::TOPIC, SaidLine::TYPE),
        (MindDecision::TOPIC, MindDecision::TYPE),
    ]
    .into_iter()
    .map(|(topic, ty)| bus.subscribe_typed(topic, "selftest", ty))
    .collect::<io::Result<Vec<_>>>()?;
    let mut proof = Proof::default();
    let mut seq = 0;
    let mut input = fixture.chunks(BLOCK * 2);
    let mut started = None;
    let opened = monotonic_us();
    let mut due = Instant::now();
    let until = due + pai_selftest::BUDGET;
    let mut open = due;
    let mut connected = None;
    let mut ready = false;
    while Instant::now() < until {
        thread::sleep(due.saturating_duration_since(Instant::now()));
        let now = monotonic_us();
        if due >= open {
            gate.publish_json(
                now,
                &GateSenses {
                    open: true,
                    why: None,
                    name: false,
                },
            )?;
            mute.publish_json(
                now,
                &VoiceMute {
                    muted: false,
                    reason: None,
                    muted_by: None,
                    control: false,
                    hears_name: false,
                },
            )?;
            open = due + GateSenses::EVERY;
        }
        let silence = [0; BLOCK * 2];
        if !ready && connected.is_some_and(|since| due.duration_since(since) >= GateSenses::LASTS) {
            use pai_msgs::{HearingHeard, TalkState, VoiceState};
            let fresh = |topic: &str| {
                bus.latest(topic)
                    .ok()
                    .flatten()
                    .filter(|m| !m.expired && m.header.at_us >= opened)
            };
            ready = fresh(TalkState::TOPIC).is_some_and(|m| m.parse::<TalkState>().is_ok())
                && fresh(VoiceState::TOPIC).is_some_and(|m| m.parse::<VoiceState>().is_ok())
                && fresh(HearingHeard::TOPIC)
                    .and_then(|m| m.parse::<HearingHeard>().ok())
                    .is_some_and(|h| h.until_us > opened);
            if ready {
                *stage = "hearing";
            }
        }
        let data = if ready {
            started.get_or_insert(now);
            input.next().unwrap_or(&silence)
        } else {
            &silence
        };
        let block = Audio {
            sample_rate: RATE,
            channels: 1,
            sample_format: Audio::S16LE.into(),
            sequence: seq,
        };
        let bytes = block.block(data).map_err(io::Error::other)?;
        let sent = mic.publish_bytes(now, Audio::ENCODING, &bytes)?;
        if sent.delivered > 0 {
            connected.get_or_insert(due);
        }
        if started.is_some() {
            require(sent.delivered > 0 && sent.dropped == 0)?;
        }
        seq += 1;
        due += Duration::from_secs(BLOCK as u64) / RATE;
        for source in &mut sources {
            while let Some(m) = source.recv(Duration::ZERO)? {
                require(!m.expired)?;
                if m.header.topic != Audio::PLAY_TOPIC
                    && m.header.topic != SpeakerPlay::TOPIC
                    && m.header.topic != SpeakerPlayed::TOPIC
                {
                    require(started.is_some_and(|at| m.header.at_us >= at))?;
                }
                match m.header.topic.as_str() {
                    Audio::PLAY_TOPIC => proof.capture(&m.payload)?,
                    SpeakerPlay::TOPIC => {
                        let (play, bytes) = SpeakerPlay::split(&m.payload)?;
                        // The speaker clears any previous queue at startup.
                        if play.drop && play.of.is_none() && started.is_none() {
                            continue;
                        }
                        require(started.is_some_and(|at| m.header.at_us >= at))?;
                        *stage = "playback";
                        proof.play(play, bytes)?;
                    }
                    SpeakerPlayed::TOPIC => {
                        let played = m.parse::<SpeakerPlayed>()?;
                        if played.of.is_none() && started.is_none() {
                            continue;
                        }
                        proof.played(played)?;
                    }
                    HearingLine::TOPIC => {
                        let heard = m.parse::<HearingLine>()?;
                        if heard.r#final {
                            require(
                                heard.check().is_ok()
                                    && heard.start_us >= opened
                                    && heard.opened.is_none()
                                    && tokens(heard.said_aloud().unwrap_or_default())
                                        == tokens(&question)
                                    && proof.line.as_ref().is_none_or(|id| id == &heard.line),
                            )?;
                            proof.line = Some(heard.line);
                            *stage = "reply";
                        }
                    }
                    SaidLine::TOPIC => {
                        let said = m.parse::<SaidLine>()?;
                        require(
                            said.by == pai_msgs::LineBy::Lamp
                                && said.source == pai_msgs::LineSource::Reply
                                && !said.cut
                                && said.own.is_none()
                                && tokens(&said.text) == expected
                                && proof.reply.is_none(),
                        )?;
                        proof.reply = said.answers.zip(said.ask);
                        require(proof.reply.is_some())?;
                    }
                    MindDecision::TOPIC => {
                        let decision = m.parse::<MindDecision>()?;
                        require(
                            decision.check().is_ok()
                                && decision.cause == MindCause::Line
                                && decision.said
                                && decision.over != Some(AnswerOver::Cut),
                        )?;
                        if decision.over == Some(AnswerOver::Whole) {
                            require(
                                decision.says.is_empty()
                                    || decision.says.iter().eq(proof.ask.iter()),
                            )?;
                            proof.decision = Some(decision.cause_id);
                        }
                    }
                    _ => unreachable!(),
                }
            }
        }
        if proof.complete() {
            *stage = "verification";
            return verify(local(&proof.samples), &expected, wrong);
        }
    }
    Err(io::Error::new(io::ErrorKind::TimedOut, "question"))
}

pub fn run(sequence: u64, attempt: u64, wrong: bool) -> io::Result<()> {
    require(
        fs::read_to_string("/run/systemd/container")?.trim() == "systemd-nspawn"
            && !Path::new("/dev/snd").exists()
            && !Path::new("/run/pai-bus").exists()
            && Path::new(ROOT).is_dir(),
    )?;
    let mut stage = "startup";
    let result = answer(attempt, wrong, &mut stage);
    fs::write(
        "/result/verdict",
        receipt(sequence, attempt, stage, &result),
    )?;
    require(result?)
}

// Only a completed read can spend a trial. Preserve the existing success
// receipt. A mismatch still exits unsuccessfully, even with an older updater.
fn receipt(sequence: u64, attempt: u64, stage: &str, result: &io::Result<bool>) -> String {
    match result {
        Ok(true) => format!("{sequence} {attempt} answer whole\n"),
        Ok(false) => format!("{sequence} {attempt} answer mismatch\n"),
        Err(_) => format!("{sequence} {attempt} {stage} failed\n"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_pairs_use_the_recorded_digits_in_order() {
        let opening = include_bytes!("../clips/opening.pcm");
        let mut pairs = std::collections::HashSet::new();
        for n in 0..100 {
            let (question, expected, pcm) = fixture(n);
            assert_eq!(expected.to_vec(), tokens(&format!("{}{}", n % 10, n / 10)));
            assert!(tokens(&question).ends_with(&expected));
            let first = DIGITS[(n % 10) as usize].1;
            let second = DIGITS[(n / 10) as usize].1;
            let data = pcm
                .strip_prefix(&[0; 6400])
                .unwrap()
                .strip_prefix(opening.as_slice())
                .unwrap()
                .strip_prefix(&[0; 4800])
                .unwrap()
                .strip_prefix(first)
                .unwrap()
                .strip_prefix(&[0; 4800])
                .unwrap()
                .strip_prefix(second)
                .unwrap();
            assert_eq!(data, &[0; 16000]);
            let mut restored = Vec::new();
            for (seq, chunk) in pcm.chunks(BLOCK * 2).enumerate() {
                let audio = Audio {
                    sample_rate: RATE,
                    channels: 1,
                    sample_format: Audio::S16LE.into(),
                    sequence: seq as u64,
                };
                let packet = audio.block(chunk).unwrap();
                let (meta, data) = Audio::split(&packet).unwrap();
                assert_eq!(meta.sequence, seq as u64);
                restored.extend_from_slice(data);
            }
            assert_eq!(restored, pcm);
            assert!(pairs.insert(pcm));
        }
    }

    #[test]
    fn a_lone_digit_never_matches_even_when_the_pair_repeats() {
        for n in 0..100 {
            let (_, expected, _) = fixture(n);
            assert!(matches_pair(&expected, &expected));
            assert!(!matches_pair(&expected[..1], &expected));
            assert!(!matches_pair(&expected[1..], &expected));
        }
    }

    #[test]
    fn deliberate_miss_still_needs_a_completed_read() {
        for n in 0..100 {
            let (_, expected, _) = fixture(n);
            let heard = expected.to_vec();
            assert!(verify(Ok(heard.clone()), &expected, false).unwrap());
            let miss = verify(Ok(heard), &expected, true);
            assert_eq!(
                receipt(4, n, "verification", &miss),
                format!("4 {n} answer mismatch\n")
            );
            assert!(require(miss.unwrap()).is_err());
            assert!(!verify(Ok(vec![]), &expected, true).unwrap());
            assert!(!verify(Ok(vec!["zero".into(), "one".into()]), &expected, true).unwrap());
        }
        let (_, expected, _) = fixture(u64::MAX);
        let error = verify(Err(io::ErrorKind::TimedOut.into()), &expected, true);
        assert_eq!(
            receipt(4, 17, "verification", &error),
            "4 17 verification failed\n"
        );
    }

    #[test]
    fn unavailable_listener_is_not_a_completed_mismatch() {
        let (_, expected, _) = fixture(17);
        let report = |success, words: &[u8]| {
            let result =
                listener_words(success, words).map(|heard| matches_pair(&heard, &expected));
            receipt(4, 17, "verification", &result)
        };
        assert_eq!(report(true, b"seven one\n"), "4 17 answer whole\n");
        assert_eq!(report(true, b"one seven"), "4 17 answer mismatch\n");
        assert_eq!(report(true, b""), "4 17 answer mismatch\n");
        assert_eq!(report(false, b"seven one"), "4 17 verification failed\n");
        assert_eq!(report(true, &[0xff]), "4 17 verification failed\n");
        assert_eq!(
            receipt(4, 18, "hearing", &Err(io::ErrorKind::TimedOut.into())),
            "4 18 hearing failed\n"
        );
    }

    fn block(id: &str) -> SpeakerPlay {
        SpeakerPlay {
            of: Some(id.into()),
            last: true,
            ..Default::default()
        }
    }
    fn end(id: &str, to: u64, ended: Option<PlayedEnd>) -> SpeakerPlayed {
        SpeakerPlayed {
            of: Some(id.into()),
            from: 0,
            to,
            start_us: 10,
            end_us: 10 + to,
            level: 0.5,
            coming: Vec::new(),
            ended,
        }
    }
    fn words() -> Proof {
        Proof {
            line: Some("line-a".into()),
            decision: Some("line-a".into()),
            reply: Some(("line-a".into(), "d-s1".into())),
            ..Default::default()
        }
    }
    fn audio(sequence: u64, b: &[u8]) -> Vec<u8> {
        Audio {
            sample_rate: Audio::SPEAKER_SAMPLE_RATE,
            channels: 1,
            sample_format: Audio::S16LE.into(),
            sequence,
        }
        .block(b)
        .unwrap()
    }

    #[test]
    fn whole_needs_one_fresh_answer_and_every_sample() {
        let mut p = words();
        p.play(block("d-s1"), &[3, 0, 5, 0]).unwrap();
        p.played(end("d-s1", 2, None)).unwrap();
        p.capture(&audio(0, &[3, 0, 5, 0])).unwrap();
        assert!(!p.complete());
        p.played(end("d-s1", 0, Some(PlayedEnd::Whole))).unwrap();
        assert!(p.complete());
        p.samples[1] = 7;
        assert!(!p.complete());
        p.samples[1] = 5;
        p.decision = Some("older".into());
        assert!(!p.complete());
        p.decision = Some("line-a".into());
        p.reply = Some(("line-a".into(), "other".into()));
        assert!(!p.complete());
    }

    #[test]
    fn only_zero_padding_between_play_blocks_is_allowed() {
        let mut p = words();
        p.play(
            SpeakerPlay {
                last: false,
                ..block("d-s1")
            },
            &[1, 0, 0, 0, 2, 0],
        )
        .unwrap();
        p.play(
            SpeakerPlay {
                from: 3,
                ..block("d-s1")
            },
            &[0, 0, 3, 0],
        )
        .unwrap();
        p.played(end("d-s1", 5, Some(PlayedEnd::Whole))).unwrap();
        let mut data = vec![0, 1, 0, 2];
        data.extend([0; 480]); // 20 ms late at 24 kHz
        data.extend([0, 3, 0]);
        p.samples = data;
        assert!(p.complete());
        p.samples[55] = 4;
        assert!(!p.complete());
        p.samples = vec![1, 0, 0, 2, 0, 3];
        assert!(!p.complete());
        p.samples = vec![1, 0, 2, 3, 0];
        assert!(!p.complete());
    }

    #[test]
    fn resampling_keeps_dc_and_rejects_high_frequencies() {
        let dc = convert(&[1000; 240], 24000);
        assert_eq!(dc, 1000_i16.to_le_bytes().repeat(160));
        let wave = [10000, -10000].repeat(120);
        let low = convert(&wave, 24000);
        assert!(
            low[32..288]
                .chunks_exact(2)
                .all(|p| i16::from_le_bytes([p[0], p[1]]).unsigned_abs() < 50)
        );
    }

    #[test]
    fn empty_silent_and_dropped_audio_fail() {
        for how in [PlayedEnd::Dropped, PlayedEnd::Failed, PlayedEnd::Whole] {
            let mut p = words();
            p.play(block("d-s1"), &[1, 0]).unwrap();
            let result = p.played(end("d-s1", 1, Some(how)));
            assert_eq!(result.is_ok(), how == PlayedEnd::Whole);
            assert!(!p.complete());
            p.capture(&audio(0, &[0, 0])).unwrap();
            assert!(!p.complete());
        }
    }

    #[test]
    fn gaps_and_another_calls_receipts_fail() {
        let mut p = words();
        p.play(block("d-s1"), &[3, 0, 5, 0]).unwrap();
        assert!(p.played(end("d-s1", 1, Some(PlayedEnd::Whole))).is_err());
        assert!(p.played(end("other", 2, Some(PlayedEnd::Whole))).is_err());
        p.capture(&audio(1, &[3, 0])).unwrap();
        assert!(p.capture(&audio(3, &[5, 0])).is_err());
        assert!(p.play(block("d-s1"), &[5, 0]).is_err());
    }

    #[test]
    fn the_number_alone_must_match_both_digits() {
        let answer = tokens("Two, seven.");
        assert_eq!(answer, tokens("27!"));
        assert_ne!(answer, tokens("seven two"));
        assert_ne!(answer, tokens("Hello!"));
        assert_ne!(answer, tokens("I can't say 27"));
        assert_ne!(answer, tokens("2"));
    }

    #[test]
    fn outside_the_guest_nothing_is_opened() {
        assert!(run(1, 2, false).is_err());
        assert!(run(1, 2, true).is_err());
    }
}

// On Linux the senders need the guest's actual unit identities. A
// developer Mac can exercise the card and both bus ends in isolation.
#[cfg(all(test, target_os = "macos"))]
#[test]
#[ignore = "build pai-sound alongside this test first"]
fn virtual_card_returns_the_entire_waveform() -> io::Result<()> {
    struct Sound(std::process::Child);
    impl Drop for Sound {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let path =
        std::env::temp_dir().join(format!("voice-{}-{}", std::process::id(), monotonic_us()));
    fs::create_dir(&path)?;
    let bus = Bus::new(&path)?;
    let mut mic = bus.publisher_declared(Audio::TOPICS[0], &Audio::declaration(), "ears")?;
    let mut gate = bus.publisher_declared(GateSenses::TOPIC, &GateSenses::declaration(), "gate")?;
    let mut play =
        bus.publisher_declared(SpeakerPlay::TOPIC, &SpeakerPlay::declaration(), "speak")?;
    let mut ended = bus.subscribe_typed(SpeakerPlayed::TOPIC, "selftest", SpeakerPlayed::TYPE)?;
    let mut capture = bus.subscribe_typed(Audio::PLAY_TOPIC, "selftest", Audio::TYPE)?;
    let mut heard = bus.subscribe_typed(Audio::TOPICS[1], "selftest", Audio::TYPE)?;
    let program = std::env::current_exe()?
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("pai-sound");
    let sound = Sound(
        Command::new(program)
            .env_clear()
            .args([
                "--speaker",
                "bus:speaker1",
                "--microphone",
                "bus:mic1",
                "--bus-root",
            ])
            .arg(&path)
            .spawn()?,
    );
    let mut proof = Proof {
        line: Some("l".into()),
        reply: Some(("l".into(), "q".into())),
        decision: Some("l".into()),
        ..Default::default()
    };
    let wave: Vec<_> = (0..2400).map(|n| ((n % 97) * 120 - 5600) as i16).collect();
    let bytes: Vec<_> = wave.iter().flat_map(|s| s.to_le_bytes()).collect();
    let mut input = false;
    for n in 0..300 {
        let now = monotonic_us();
        if n % 20 == 0 {
            gate.publish_json(
                now,
                &GateSenses {
                    open: true,
                    why: None,
                    name: false,
                },
            )?;
        }
        let audio = Audio {
            sample_rate: RATE,
            channels: 1,
            sample_format: Audio::S16LE.into(),
            sequence: n,
        };
        mic.publish_bytes(
            now,
            Audio::ENCODING,
            &audio.block(&bytes[..BLOCK * 2]).unwrap(),
        )?;
        if n == 100 {
            let p = SpeakerPlay {
                of: Some("q".into()),
                last: true,
                ..Default::default()
            };
            let payload = p.block(&bytes)?;
            proof.play(p, &bytes)?;
            require(
                play.publish_bytes(now, Audio::ENCODING, &payload)?
                    .delivered
                    == 1,
            )?;
        }
        while let Some(m) = ended.recv(Duration::ZERO)? {
            proof.played(m.parse()?)?;
        }
        while let Some(m) = capture.recv(Duration::ZERO)? {
            proof.capture(&m.payload)?;
        }
        while let Some(m) = heard.recv(Duration::ZERO)? {
            let (_, raw) = Audio::split(&m.payload).unwrap();
            input |= raw.iter().any(|s| *s != 0);
        }
        if input && proof.complete() && proof.samples.windows(wave.len()).any(|a| a == wave) {
            break;
        }
        thread::sleep(Duration::from_secs(BLOCK as u64) / RATE);
    }
    drop(sound);
    assert!(input);
    assert!(
        proof.complete(),
        "sent {}, played {}, captured {}",
        proof.sent,
        proof.heard,
        proof.samples.len()
    );
    assert!(proof.samples.windows(wave.len()).any(|a| a == wave));
    Ok(())
}
