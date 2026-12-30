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

/// Whether an event begins a thought that nothing else has begun (the product owner, 30 December: only when something has changed). Not that
/// somebody talks or has paused: the line says it, with its words, and in an empty hour the ear told 558 of these. Nor what is said of a
/// line afterwards, or what the lamp does itself.
/// Nor does a face that comes, goes, turns to the lamp or away, or a line said facing it: with people at the desk these were 722 of 908 an hour, and a look at the
/// lamp lasts 0.9 s in the middle, over before any thought is (the PM on #13196). Who arrives or leaves is an event of its own, the head turns to a look by itself,
/// and a line begins one by whom it was for. Nor does somebody who comes nearer or moves back: it is one height of the face, which whoever sits just there crosses by
/// leaning, and 79 of 281 thoughts hung on it alone (Reviewer 1). Who comes up to the lamp from across the room wasn't here until then, and that somebody is here
/// begins one (Stage). They are all told with the next thought.
pub fn begins(kind: WorldEventKind) -> bool {
    use WorldEventKind as Kind;
    !matches!(
        kind,
        Kind::Talking
            | Kind::TalkingOver
            | Kind::Paused
            | Kind::Said
            | Kind::Heard
            | Kind::Judged
            | Kind::Outcome
            | Kind::TaskBegan
            | Kind::FaceCame
            | Kind::FaceGone
            | Kind::Facing
            | Kind::FacingAway
            | Kind::FacedLine
            | Kind::Near
            | Kind::MovedBack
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
}

impl Deeds {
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
        self.music = heard["music_playing_s"].is_u64() || unsure;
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
