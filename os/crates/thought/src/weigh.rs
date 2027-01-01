//! When the thinking is asked whether it wants to do something. It thinks all the time, and it was asked with every thought: some 1,430
//! times an hour, and one time in ten it said yes. Of 148 moves an hour that it made in its own time, 146 came with a thought that the
//! clock had begun, and 2 because something had happened (28 Dec, the first day among people, #13038). With the same before it, what it
//! chose last still stands. So in its own time it is asked once there is something new; with somebody there it is asked every time.
use pai_mind::now::Now;
use pai_msgs::WorldEventKind;
use serde_json::Value;

/// Whether an event is something new to weigh. What somebody or something did is, never what the lamp did itself: a move that ended would
/// bring the next. Nor is a face that came or went, as its number changes with every turn of a head; who has come is `arrived`. Of what
/// people say to each other only that it gets busy or quiet: in an office a sentence comes every ten seconds. Nor is a line one that was said
/// turned to the lamp: of 61 in two hours at a desk 56 were for somebody else, and all twelve moves came of those (29 Dec). What it was says
/// its verdict: for the lamp, and that is new, or nobody could tell, and then it is as well ([`crate::stream::Fresh::faced_lines`]). How somebody who is there is
/// turned and how near they sit is a fact that stays, and no news: with people at the desk before it these had asked 276 times in 39 minutes, 264
/// times just after the same one had, and it moved 115 times an hour (29 Dec, #13122). Nor the first time: the world has nothing by which that
/// could be told, it began 108 visits of three or four people in 19 minutes.
pub fn is_new(kind: WorldEventKind) -> bool {
    use WorldEventKind as Kind;
    match kind {
        Kind::Arrived
        | Kind::Left
        | Kind::Known
        | Kind::Touch
        | Kind::HandOn
        | Kind::HandOff
        | Kind::Called
        | Kind::Conversation
        | Kind::ConversationOver
        | Kind::Laughed
        | Kind::HandRaised
        | Kind::RoomQuiet
        | Kind::RoomBusy
        | Kind::SuddenSound
        | Kind::Air
        | Kind::Muted
        | Kind::Unmuted
        | Kind::SlideShut
        | Kind::SlideOpen
        | Kind::QuietHours
        | Kind::QuietHoursOver
        | Kind::Health
        | Kind::TaskEnded => true,
        Kind::Outcome
        | Kind::Said
        | Kind::Sign
        | Kind::PutRight
        | Kind::Turned
        | Kind::Anew
        // Still told by the look itself (`Fresh::saw`).
        | Kind::Found
        | Kind::TaskBegan
        | Kind::FaceCame
        | Kind::FaceGone
        | Kind::Facing
        | Kind::FacingAway
        | Kind::Near
        | Kind::MovedBack
        | Kind::FacedLine
        | Kind::Talking
        | Kind::TalkingOver
        | Kind::Paused
        | Kind::Heard
        | Kind::Judged => false,
    }
}

/// Whether an event is always something a thought is waited for by (the page on #13196, 30 December, B 7): somebody comes, leaves or is known, a hand raised to it, a
/// bang, a talk that is over, work that has ended, and that it may see and hear again. A hand that its pads feel, once it is off, and a turn to it once in a visit,
/// are told apart by the stream ([`Fresh::touched`](crate::stream::Fresh::touched)). Everything else that happens is told with the next thought, and begins one
/// only while a thought waits for it ([`crate::waits`]): a face that comes or goes, the air, how loud it is. That it was shut on purpose is no news.
/// That its slide is open begins one with the first picture and not before ([`crate::stream::Fresh::slide_opens`]).
/// That a talk with it is over is for the stream to weigh, by whether anything was said in it ([`crate::stream::Fresh::talk_over`]).
pub fn always(kind: WorldEventKind) -> bool {
    use WorldEventKind as Kind;
    matches!(
        kind,
        Kind::Arrived
            | Kind::Left
            | Kind::Known
            | Kind::HandRaised
            | Kind::Laughed
            | Kind::SuddenSound
            | Kind::TaskEnded
            | Kind::Unmuted
            | Kind::QuietHoursOver
    )
}

/// What somebody did that comes as a fact and with no event: that they were seen to yawn, stretch, cheer, drink or eat, that a hand let go
/// of its head, and that music plays. Without these it lay there as if nothing had happened while somebody cheered (`made-moments`, 28 Dec).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Deeds {
    /// When they were last seen to yawn, stretch and cheer, and when a hand last let go. As late as was ever told: a fact that is gone for a
    /// moment and there again is of the same time.
    at_us: [Option<u64>; 4],
    /// How often they were seen to drink and to eat. It begins anew when they stand up.
    times: [u32; 2],
    music: bool,
    /// Music has played in this stay, by now.
    had_music: bool,
    /// Whether what its eyes see is dark, as they last said. While they say nothing it stays.
    dark: Option<bool>,
    /// When they were last seen to do each of [`DONE`], as the world says now, and up to when each was given away by [`Self::passes`].
    stands_us: [Option<u64>; DONE.len()],
    given_us: [Option<u64>; DONE.len()],
    /// The music that plays: when it began, and since when the world has told of it.
    plays_us: Option<(u64, u64)>,
}

/// What of it begins a thought by itself: that somebody yawned, stretched or cheered, that music begins, and that it gets dark or light before its eyes. Somebody in the room would find it odd if the answer to these came minutes later (the
/// PM on #13392, 1 January). A sip or a bite is told with the next.
pub const ANSWERED: [&str; 3] = [A_FEELING, MUSIC, THE_LIGHT];
const A_FEELING: &str = "a feeling";
const MUSIC: &str = "music";
pub const THE_LIGHT: &str = "the light";

/// What a thought is told of it in place of "nothing happened": the fact itself stands above.
pub fn told(did: &str) -> &'static str {
    match did {
        A_FEELING => "what somebody at the desk was just seen to do",
        MUSIC => "the music",
        THE_LIGHT => "how light it is before your eyes",
        _ => "that somebody took a sip or a bite",
    }
}

/// What the world tells of somebody at the desk by its newest time alone.
const DONE: [&str; 5] = ["yawned", "stretched", "celebrated", "drank", "ate"];

impl Deeds {
    /// What the world has just ceased to tell, each with when it was: the yawn before this one, and the last of each as they get up. While each began a thought of
    /// its own none of it was missed; gathered, of two yawns a thought was told of one.
    pub fn passes(&mut self, now: &Now) -> Vec<(u64, &'static str)> {
        let seen = now.desk.and_then(|desk| desk.last_seen).unwrap_or_default();
        let more = now.desk.and_then(|desk| desk.seen_more).unwrap_or_default();
        let is = [
            more.yawned_us,
            more.stretched_us,
            more.celebrated_us,
            seen.drank_us,
            seen.ate_us,
        ];
        let mut passed = Vec::new();
        for (n, is) in is.into_iter().enumerate() {
            let was = std::mem::replace(&mut self.stands_us[n], is);
            // A fact that is gone for a moment and there again is of the same time: it is given away once.
            if was != is
                && was > self.given_us[n]
                && let Some(at_us) = was
            {
                self.given_us[n] = was;
                passed.push((at_us, DONE[n]));
            }
        }
        passed.sort_unstable();
        passed
    }

    /// The music that has just stopped: since when the world had told of it, when it began and when it was last heard. While it plays it is told as a fact, and a while behind its end nobody says
    /// any more that there was any: one of 50 s between two thoughts was told to none (Radio on #13392, 1 January). Where the room's sound isn't known, that is no end.
    pub fn music_ends(&mut self, world: &Value, now_us: u64) -> Option<(u64, u64, u64)> {
        let heard = &world["heard"];
        if let Some(plays_s) = heard["music_playing_s"].as_u64() {
            let (_, known_us) = self.plays_us.unwrap_or((0, now_us));
            self.plays_us = Some((now_us.saturating_sub(plays_s * 1_000_000), known_us));
            return None;
        }
        let stopped_ms = heard["music_stopped_ms_ago"].as_u64()?;
        let (began_us, known_us) = self.plays_us.take()?;
        let until_us = now_us.saturating_sub(stopped_ms * 1_000);
        Some((known_us, began_us, until_us.max(began_us)))
    }

    /// What anybody was seen to do since `before`, in one word, or none. Of a meal and of music the first of a stay alone (the PM there): the next sip is told with the next thought.
    /// It is told as a fact, with no event, so nothing else begins a thought by it (Reviewer 5 and Radio on #13196,
    /// 30 December; the product owner: "less, but don't lose anything"). A hand that let go has a word of its own (`touch`).
    pub fn done_since(&self, before: &Self) -> Option<&'static str> {
        let first = |(now, was): (&u32, &u32)| *now > 0 && *was == 0;
        if self.at_us[..3] != before.at_us[..3] {
            Some(A_FEELING)
        } else if self.music && !before.music && !before.had_music {
            Some(MUSIC)
        } else if before.dark.is_some() && self.dark != before.dark {
            Some(THE_LIGHT)
        } else {
            (self.times.iter().zip(&before.times).any(first)).then_some("a meal")
        }
    }

    /// Takes in what is so now: whether anybody did something since, or music began or ended.
    pub fn came(&mut self, now: &Now, world: &Value) -> bool {
        let before = *self;
        if let Some(seen) = now.desk.and_then(|desk| desk.seen_more) {
            let at = [seen.yawned_us, seen.stretched_us, seen.celebrated_us];
            for (was, at) in self.at_us.iter_mut().zip(at) {
                *was = (*was).max(at);
            }
            self.times = [seen.drank_times, seen.ate_times];
        }
        let let_go = world["signals"]["head"]["left_us"].as_u64();
        self.at_us[3] = self.at_us[3].max(let_go);
        // Neither where nobody can tell just now: that isn't its end.
        let heard = &world["heard"];
        let unsure = self.music && !heard["music_stopped_ms_ago"].is_u64();
        self.had_music = world["here"]["someone"] != false && (self.had_music || self.music);
        self.music = heard["music_playing_s"].is_u64() || unsure;
        self.dark = world["seen"]["light"]["dark"].as_bool().or(self.dark);
        let more = |(now, was): (&u32, &u32)| now > was;
        self.at_us != before.at_us
            || self.times.iter().zip(&before.times).any(more)
            || self.music != before.music
    }
}

/// How much was new so far, and how much of it a thought has been asked about and has answered. One that failed has weighed nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Weigh {
    came: u64,
    weighed: u64,
}

impl Weigh {
    pub fn comes(&mut self) {
        self.came += 1;
    }

    /// Something is new that no thought has weighed. So it is before the first.
    pub fn is_due(&self) -> bool {
        self.came > self.weighed
    }

    /// What a thought that begins now is asked about.
    pub fn now(&self) -> u64 {
        self.came
    }

    pub fn answered(&mut self, asked: u64) {
        self.weighed = self.weighed.max(asked);
    }
}

/// Told where it is asked in its own time. Without it the lines of a cat that lies still held also where somebody came in: a move or a word
/// in 3 of 80 moments in which something was new, where that day's lines had 17 (28 Dec).
pub const NEW: &str = "Something is new since you last chose what to do.\n";

/// Told in place of the question.
pub const WEIGHED: &str = "You have weighed all that came, and what you chose stands: there is nothing to choose now. You stay as you are, and watch, listen and wonder.\n";
