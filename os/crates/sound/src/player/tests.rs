use super::*;

const BLOCK: usize = 240;

fn say(of: &str, from: u64) -> SpeakerPlay {
    SpeakerPlay {
        before: None,
        of: Some(of.into()),
        from,
        last: false,
        drop: false,
        warns: false,
    }
}

fn last(of: &str, from: u64) -> SpeakerPlay {
    SpeakerPlay {
        last: true,
        ..say(of, from)
    }
}

fn drop_of(of: &str) -> SpeakerPlay {
    SpeakerPlay {
        drop: true,
        ..say(of, 0)
    }
}

/// Samples that say which they are, none of them 0.
fn sound(from: u64, frames: usize) -> Vec<i16> {
    (from..from + frames as u64)
        .map(|at| (at % 30_000) as i16 + 1)
        .collect()
}

/// A card that takes a block as it is asked and holds two of them.
#[derive(Default)]
struct Card {
    player: Player,
    /// All it was given, in order.
    out: Vec<i16>,
    told: Vec<SpeakerPlayed>,
}

impl Card {
    fn now(&self) -> u64 {
        us(self.out.len())
    }

    /// `blocks` more blocks played.
    fn play(&mut self, blocks: usize) {
        for _ in 0..blocks {
            let mut block = [9; BLOCK];
            self.player.fill(&mut block);
            self.player.given(BLOCK, self.now());
            self.out.extend(block);
            let queued = self.out.len().min(BLOCK * 2);
            self.told.extend(self.player.sounded(queued, self.now()));
        }
        for told in &self.told {
            told.check().unwrap();
        }
    }

    fn ends(&self) -> Vec<(Option<&str>, PlayedEnd)> {
        self.told
            .iter()
            .filter_map(|told| Some((told.of.as_deref(), told.ended?)))
            .collect()
    }

    /// Which samples of an ask were told as heard, each stretch joined to the one before where it goes on.
    fn heard(&self, of: &str) -> Vec<(u64, u64)> {
        let mut heard: Vec<(u64, u64)> = Vec::new();
        for told in self
            .told
            .iter()
            .filter(|told| told.of.as_deref() == Some(of))
        {
            match heard.last_mut() {
                Some(before) if before.1 == told.from => before.1 = told.to,
                _ if told.from == told.to => {}
                _ => heard.push((told.from, told.to)),
            }
        }
        heard
    }
}

#[test]
fn an_ask_sounds_to_its_last_sample_and_each_is_told_once_at_its_time() {
    let mut card = Card::default();
    card.play(3);
    // 20 ms a message, the last one shorter.
    for from in (0..2_400).step_by(480) {
        card.player.take(say("a", from), sound(from, 480));
    }
    card.player.take(last("a", 2_400), sound(2_400, 100));
    card.play(20);
    let at = 3 * BLOCK;
    assert_eq!(card.out[at..at + 2_500], sound(0, 2_500));
    assert!(
        card.out[..at]
            .iter()
            .chain(&card.out[at + 2_500..])
            .all(|&s| s == 0)
    );
    assert_eq!(card.heard("a"), [(0, 2_500)]);
    assert_eq!(card.ends(), [(Some("a"), PlayedEnd::Whole)]);
    for told in &card.told {
        let begins = us(at) + us(told.from as usize);
        assert!(told.start_us.abs_diff(begins) <= 1, "{told:?}");
        assert!(told.end_us - told.start_us <= 20_000);
    }
    // Loud is loud, and the same scale as the ring's.
    assert!(card.told[0].level > 0.0);
}

#[test]
fn nothing_is_told_before_it_has_sounded() {
    let mut card = Card::default();
    card.player.take(last("a", 0), sound(0, 480));
    card.play(3);
    // Three blocks given, two of them still in the card.
    assert!(card.told.is_empty());
    card.play(1);
    assert_eq!(card.heard("a"), [(0, 480)]);
}

#[test]
fn a_lost_block_is_silence_of_its_length_and_was_not_heard() {
    let mut card = Card::default();
    card.player.take(say("a", 0), sound(0, 480));
    card.player.take(say("a", 960), sound(960, 480));
    card.player.take(last("a", 1_440), Vec::new());
    card.play(10);
    assert_eq!(card.out[..480], sound(0, 480));
    assert!(card.out[480..960].iter().all(|&sample| sample == 0));
    assert_eq!(card.out[960..1_440], sound(960, 480));
    assert_eq!(card.heard("a"), [(0, 480), (960, 1_440)]);
    assert_eq!(card.ends(), [(Some("a"), PlayedEnd::Failed)]);
    // Who asks again how it ended is told the same.
    card.player.take(last("a", 1_440), Vec::new());
    card.play(4);
    assert_eq!(card.ends(), [(Some("a"), PlayedEnd::Failed); 2]);
    assert_eq!(card.player.lost, 480);
}

/// The same at the end, where only `last` tells of it: with no sound of its own, and for a block that didn't fit in
/// hand. What was missing isn't told as heard, and is counted.
#[test]
fn a_block_lost_at_the_end_is_silence_of_its_length_too() {
    let mut card = Card::default();
    card.player.take(say("a", 0), sound(0, 480));
    card.player.take(last("a", 960), Vec::new());
    card.player.take(last("b", 0), sound(0, 240));
    card.play(10);
    assert_eq!(card.out[..480], sound(0, 480));
    assert!(card.out[480..960].iter().all(|&sample| sample == 0));
    assert_eq!(card.out[960..1_200], sound(0, 240));
    assert_eq!(card.heard("a"), [(0, 480)]);
    let (gap, whole) = (PlayedEnd::Failed, PlayedEnd::Whole);
    assert_eq!(card.ends(), [(Some("a"), gap), (Some("b"), whole)]);
    assert_eq!(card.player.lost, 480);

    let mut player = Player::default();
    let most = MOST_IN_HAND as u64;
    for from in (0..most).step_by(2_400) {
        player.take(say("a", from), sound(from, 2_400));
    }
    player.take(last("a", most), sound(most, 100));
    let mut block = [0; BLOCK];
    for _ in 0..MOST_IN_HAND / BLOCK + 1 {
        player.fill(&mut block);
        player.given(BLOCK, 0);
    }
    assert_eq!(player.lost, 100);
}

#[test]
fn sound_that_comes_too_slowly_makes_a_pause_and_loses_nothing() {
    let mut card = Card::default();
    card.player.take(say("a", 0), sound(0, 300));
    card.play(4);
    card.player.take(last("a", 300), sound(300, 300));
    // Told twice changes nothing.
    card.player.take(last("a", 300), sound(300, 300));
    card.play(6);
    let played: Vec<i16> = card
        .out
        .iter()
        .copied()
        .filter(|&sample| sample != 0)
        .collect();
    assert_eq!(played, sound(0, 600));
    assert_eq!(card.heard("a"), [(0, 600)]);
    assert_eq!(card.player.lost, 0);
}

#[test]
fn a_drop_plays_no_more_than_the_card_has_and_is_answered_each_time() {
    let mut card = Card::default();
    for from in (0..4_800).step_by(480) {
        card.player.take(say("a", from), sound(from, 480));
    }
    card.play(4);
    card.player.take(drop_of("a"), Vec::new());
    // What was on its way comes after the drop.
    card.player.take(say("a", 4_800), sound(4_800, 480));
    card.play(10);
    assert_eq!(card.out[..960], sound(0, 960));
    assert!(card.out[960..].iter().all(|&sample| sample == 0));
    assert_eq!(card.heard("a"), [(0, 960)]);
    assert_eq!(card.ends(), [(Some("a"), PlayedEnd::Dropped)]);
    // The answer was lost: it asks again.
    card.player.take(drop_of("a"), Vec::new());
    card.play(4);
    assert_eq!(card.ends(), [(Some("a"), PlayedEnd::Dropped); 2]);
}

#[test]
fn a_drop_after_the_last_sample_was_given_leaves_it_whole() {
    let mut card = Card::default();
    card.player.take(last("a", 0), sound(0, 480));
    card.play(3);
    card.player.take(drop_of("a"), Vec::new());
    card.play(5);
    assert_eq!(card.heard("a"), [(0, 480)]);
    assert_eq!(card.ends(), [(Some("a"), PlayedEnd::Whole); 2]);
}

#[test]
fn an_ask_whose_beginning_it_never_had_has_failed_and_is_not_heard() {
    let mut card = Card::default();
    for from in [480, 960] {
        card.player.take(say("a", from), sound(from, 480));
    }
    card.play(4);
    assert_eq!(card.ends(), [(Some("a"), PlayedEnd::Failed)]);
    card.player.take(last("a", 1_440), Vec::new());
    card.player.take(drop_of("b"), Vec::new());
    card.play(4);
    let failed = PlayedEnd::Failed;
    assert_eq!(
        card.ends(),
        [
            (Some("a"), failed),
            (Some("a"), failed),
            (Some("b"), failed)
        ]
    );
    assert!(card.out.iter().all(|&sample| sample == 0));
}

#[test]
fn a_drop_of_everything_ends_each_ask_and_is_answered_when_there_is_none() {
    let everything = || SpeakerPlay {
        before: None,
        of: None,
        ..drop_of("a")
    };
    let mut card = Card::default();
    card.player.take(everything(), Vec::new());
    card.play(4);
    assert_eq!(card.ends(), [(None, PlayedEnd::Dropped)]);
    card.player.take(say("a", 0), sound(0, 960));
    card.player.take(say("b", 0), sound(0, 960));
    card.player.take(everything(), Vec::new());
    card.play(4);
    let dropped = PlayedEnd::Dropped;
    assert_eq!(
        card.ends()[1..],
        [(Some("a"), dropped), (Some("b"), dropped), (None, dropped)]
    );
    assert!(card.out.iter().all(|&sample| sample == 0));
}

#[test]
fn one_ask_after_the_other_with_no_gap_between() {
    let mut card = Card::default();
    card.player.take(last("a", 0), sound(0, 500));
    card.player.take(last("b", 0), sound(0, 700));
    card.play(10);
    assert_eq!(card.out[..500], sound(0, 500));
    assert_eq!(card.out[500..1_200], sound(0, 700));
    assert_eq!(
        (card.heard("a"), card.heard("b")),
        (vec![(0, 500)], vec![(0, 700)])
    );
    let whole = PlayedEnd::Whole;
    assert_eq!(card.ends(), [(Some("a"), whole), (Some("b"), whole)]);
}

#[test]
fn a_speaker_that_goes_fails_what_nobody_heard() {
    let mut card = Card::default();
    card.player.take(last("a", 0), sound(0, 480));
    card.player.take(say("b", 0), sound(0, 960));
    card.play(4);
    // All of "a" was given and sounded; of "b" two blocks are in the card.
    let told = card.player.fail(card.now());
    card.told.extend(told);
    assert_eq!(card.heard("a"), [(0, 480)]);
    assert_eq!(card.heard("b"), []);
    assert_eq!(
        card.ends(),
        [
            (Some("a"), PlayedEnd::Whole),
            (Some("b"), PlayedEnd::Failed)
        ]
    );
    // One whose last samples were in the card has failed too, and is told so when asked again.
    let mut card = Card::default();
    card.player.take(last("a", 0), sound(0, 480));
    card.play(3);
    let told = card.player.fail(card.now());
    card.told.extend(told);
    card.player.take(last("a", 0), sound(0, 480));
    card.play(4);
    assert_eq!(card.ends(), [(Some("a"), PlayedEnd::Failed); 2]);
    assert!(card.out[720..].iter().all(|&sample| sample == 0));
}

#[test]
fn a_card_that_takes_part_of_a_block_is_given_the_rest() {
    let mut player = Player::default();
    player.take(last("a", 0), sound(0, 480));
    let mut block = [0; BLOCK];
    let mut told = Vec::new();
    for at in 0..3 {
        player.fill(&mut block);
        for (taken, frames) in [(0, 100), (100, 140)] {
            let start = us(at * BLOCK + taken);
            player.given(frames, start);
            told.extend(player.sounded(0, start));
        }
    }
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(
        (told[0].from, told[0].to, told[0].ended),
        (0, 480, Some(PlayedEnd::Whole))
    );
    assert_eq!((told[0].start_us, told[0].end_us), (0, 20_000));
}

#[test]
fn a_writer_that_never_stops_cannot_fill_the_memory() {
    let mut player = Player::default();
    for at in 0..2_000 {
        player.take(say("a", at * 480), sound(at * 480, 480));
    }
    assert_eq!(player.asks[0].in_hand, MOST_IN_HAND);
}

/// What it said was coming is what was then heard, at that time; and none of it is another ask's, or past a gap.
#[test]
fn how_loud_the_next_moments_are_is_told_before_they_sound() {
    let mut card = Card::default();
    // Each 20 ms louder than the one before.
    let loud = |from: u64| {
        (from..from + 480)
            .map(|at| (at / 480 * 700) as i16)
            .collect()
    };
    for block in 0..12 {
        card.player.take(say("a", block * 480), loud(block * 480));
    }
    card.player.take(last("a", 12 * 480), Vec::new());
    card.player.take(say("b", 0), vec![20_000; 960]);
    card.play(30);
    let told: Vec<_> = card
        .told
        .iter()
        .filter(|told| told.of.as_deref() == Some("a"))
        .collect();
    let heard = |at_us: u64| {
        told.iter()
            .find(|told| told.start_us == at_us)
            .map(|told| told.level)
    };
    let mut foretold = 0;
    for told in &told {
        for (ahead, level) in (0..).zip(&told.coming) {
            assert_eq!(
                heard(told.end_us + ahead * 20_000),
                Some(*level),
                "{told:?}"
            );
            foretold += 1;
        }
    }
    assert_eq!(
        told[0].coming.len(),
        10,
        "as much as it may tell, of eleven"
    );
    assert!(
        told.last().unwrap().coming.is_empty(),
        "the next ask is another"
    );
    assert!(foretold > 50, "{foretold}");

    let mut gap = Card::default();
    gap.player.take(say("c", 0), sound(0, 960));
    gap.player.take(say("c", 1_920), sound(1_920, 960));
    gap.play(6);
    assert!(
        gap.told[0].coming.len() <= 1,
        "it doesn't know what is missing"
    );
}

/// A call sounds in the middle of an answer. What was told of the answer before that is lost, and its block comes again: it is told
/// where *it* stands, though the call was heard since.
#[test]
fn an_ask_that_another_broke_into_keeps_its_own_last_word() {
    let mut card = Card::default();
    let one = STRETCH as u64;
    card.player.take(say("a", 0), sound(0, STRETCH));
    card.play(4);
    let its_last = card.told.last().unwrap().clone();
    let call = SpeakerPlay {
        before: Some("a".into()),
        ..say("b", 0)
    };
    card.player.take(call, sound(0, STRETCH));
    card.play(4);
    assert_eq!(card.told.last().unwrap().of.as_deref(), Some("b"));
    let told = card.told.len();
    card.player.take(say("a", 0), sound(0, STRETCH));
    card.play(3);
    assert_eq!(card.told[told..], [its_last]);
    // Neither is told of the other's.
    card.player.take(say("b", 0), sound(0, STRETCH));
    card.play(3);
    assert_eq!(card.told.last().unwrap().of.as_deref(), Some("b"));
    assert_eq!(card.heard("a"), [(0, one), (0, one)]);
}

/// A block said again that has been played: whoever says it lost what was told of it. The last that was heard is told
/// once more as it was, and only when nothing newer is.
#[test]
fn whoever_says_a_played_block_again_is_told_where_the_ask_stands() {
    let mut card = Card::default();
    for at in 0..4 {
        let from = at * STRETCH as u64;
        card.player.take(say("a", from), sound(from, STRETCH));
    }
    card.play(4);
    let newest = 3 * STRETCH as u64;
    card.player.take(say("a", newest), sound(newest, STRETCH));
    let told = card.told.len();
    // It isn't played yet: nothing is said twice.
    card.play(8);
    let tos: Vec<u64> = card.told[told..].iter().map(|one| one.to).collect();
    assert!(tos.windows(2).all(|two| two[0] < two[1]), "{tos:?}");
    assert_eq!(tos.last(), Some(&(newest + STRETCH as u64)));

    let newest_told = card.told.last().unwrap().clone();
    let told = card.told.len();
    card.player.take(say("a", newest), sound(newest, STRETCH));
    card.play(3);
    assert_eq!(card.told[told..], [newest_told]);
    // The next goes on where it stood, and each sample was heard once.
    let next = newest + STRETCH as u64;
    card.player.take(last("a", next), sound(next, STRETCH));
    card.play(6);
    let heard: Vec<i16> = card.out.iter().copied().filter(|s| *s != 0).collect();
    assert_eq!(heard, sound(0, 5 * STRETCH));
    assert_eq!(card.told.last().unwrap().ended, Some(PlayedEnd::Whole));
}

/// The speaker is raised for a warning, and that raises all that sounds: music that runs is silent before it goes up, and goes
/// on where it was only once it is down again. The warning waits for the raise, whole.
#[test]
fn nothing_but_the_warning_sounds_while_the_speaker_is_raised() {
    for ended_by_a_stop in [false, true] {
        let mut player = Player::default();
        let music = sound(0, BLOCK * 200);
        player.take(last("music", 0), music.clone());
        let (mut raised, mut asked) = (Some(false), 0);
        let (mut now, mut out, mut ended) = (0, Vec::new(), Vec::new());
        for look in 0..600 {
            if look == 50 {
                let warning = SpeakerPlay {
                    before: Some("music".into()),
                    warns: true,
                    ..last("smoke", 0)
                };
                player.take(warning, vec![-7; BLOCK * 40]);
            }
            if ended_by_a_stop && look == 90 {
                player.take(drop_of("smoke"), Vec::new());
            }
            // The mixer needs a while for each.
            asked = if Some(player.warns()) == raised {
                0
            } else {
                asked + 1
            };
            if asked == 5 {
                raised = Some(player.warns());
            }
            player.speaker_is(raised);
            let mut block = [9; BLOCK];
            player.fill(&mut block);
            player.given(BLOCK, now);
            now += us(BLOCK);
            out.extend(block.map(|sample| (sample, raised)));
            // The card holds two blocks: the raise is heard on them too.
            let heard = out.len().saturating_sub(BLOCK * 2);
            for (sample, at) in &mut out[heard..] {
                if *sample > 0 {
                    *at = (*at).max(raised);
                }
            }
            ended.extend(
                (player.sounded(BLOCK * 2, now).into_iter())
                    .filter_map(|told| Some((told.of?, told.ended?))),
            );
        }
        let of = |is: fn(i16) -> bool| {
            let samples = out.iter().filter(move |(sample, _)| is(*sample));
            samples.copied().collect::<Vec<_>>()
        };
        let (music_heard, smoke) = (of(|sample| sample > 0), of(|sample| sample < 0));
        assert!(music_heard.iter().all(|(_, up)| *up == Some(false)));
        assert!(smoke.iter().all(|(_, up)| *up == Some(true)));
        let whole: Vec<i16> = music_heard.iter().map(|(sample, _)| *sample).collect();
        assert!(whole == music, "{} of {}", whole.len(), music.len());
        assert_eq!(smoke.len() == BLOCK * 40, !ended_by_a_stop);
        let how = if ended_by_a_stop {
            PlayedEnd::Dropped
        } else {
            PlayedEnd::Whole
        };
        let ends = [("smoke".into(), how), ("music".into(), PlayedEnd::Whole)];
        assert_eq!(ended, ends);
        assert!(!player.warns());
    }
}

/// Two to five lines as they come, some of them warnings, some put before the one that sounds, whose rest is said only after
/// them, some dropped in the middle, and a control that takes its time: each has its end, nothing but a warning sounds while
/// the speaker is raised, and it is down when all is over. (A timer that rang into a warning left both silent for good.)
#[test]
fn nothing_waits_for_ever_however_the_lines_come() {
    const STEP: usize = 24;
    let mut seed = 20_261_228_u64;
    let mut any = |below: u64| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) % below
    };
    struct Line {
        warns: bool,
        at: usize,
        breaks_in: bool,
        steps: usize,
        dropped: Option<usize>,
        before: Option<usize>,
        said: usize,
    }
    let (mut silent, mut broken_into) = (0, 0);
    for run in 0..4_000 {
        let mut player = Player::default();
        let mut lines: Vec<Line> = (0..2 + any(4))
            .map(|_| Line {
                warns: any(2) == 0,
                at: any(60) as usize,
                breaks_in: any(2) == 0,
                steps: 2 + any(30) as usize,
                dropped: (any(5) == 0).then(|| any(120) as usize),
                before: None,
                said: 0,
            })
            .collect();
        let slow = any(11);
        let (mut raised, mut asked, mut now) = (Some(false), 0, 0);
        let mut ended = vec![false; lines.len()];
        for look in 0..1_500 {
            // The one that sounds is the newest begun that isn't over.
            let sounds = (0..lines.len())
                .filter(|n| lines[*n].said > 0 && !ended[*n])
                .find(|n| {
                    !(0..lines.len()).any(|other| lines[other].before == Some(*n) && !ended[other])
                });
            for n in 0..lines.len() {
                let of = n.to_string();
                if lines[n].at == look {
                    lines[n].before = sounds.filter(|_| lines[n].breaks_in);
                    broken_into +=
                        usize::from(lines[n].before.is_some_and(|other| lines[other].warns));
                }
                if lines[n].dropped == Some(look) && lines[n].said > 0 && !ended[n] {
                    player.take(drop_of(&of), Vec::new());
                    lines[n].said = lines[n].steps;
                }
                let kept =
                    (0..lines.len()).any(|other| lines[other].before == Some(n) && !ended[other]);
                // Said in three parts.
                let part = lines[n].steps.div_ceil(3);
                if look >= lines[n].at
                    && lines[n].said < lines[n].steps
                    && (lines[n].said == 0 || !kept && look % 8 == 0)
                {
                    let steps = part.min(lines[n].steps - lines[n].said);
                    let play = SpeakerPlay {
                        warns: lines[n].warns,
                        before: lines[n].before.map(|other| other.to_string()),
                        last: lines[n].said + steps == lines[n].steps,
                        ..say(&of, (lines[n].said * STEP) as u64)
                    };
                    player.take(
                        play,
                        vec![if lines[n].warns { -7 } else { 7 }; steps * STEP],
                    );
                    lines[n].said += steps;
                }
            }
            asked = if Some(player.warns()) == raised {
                0
            } else {
                asked + 1
            };
            if asked > slow {
                raised = Some(player.warns());
            }
            player.speaker_is(raised);
            let mut block = [0; STEP];
            player.fill(&mut block);
            assert!(
                raised == Some(false) || !block.contains(&7),
                "{run}: another's sound, raised"
            );
            player.given(STEP, now);
            now += us(STEP);
            for told in player.sounded(0, now) {
                if let (Some(of), Some(_)) = (told.of, told.ended) {
                    ended[of.parse::<usize>().unwrap()] = true;
                }
            }
            if !ended.contains(&false) && raised == Some(false) {
                break;
            }
        }
        silent += usize::from(ended.contains(&false) || raised != Some(false));
    }
    assert!(broken_into > 400, "{broken_into} broke into a warning");
    assert_eq!(silent, 0, "of 4,000 runs with something that never ended");
}
