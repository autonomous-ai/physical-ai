//! When the thinking is asked whether it wants to do something. It thinks all the time, and it was asked with every thought: some 1,430
//! times an hour, and one time in ten it said yes. Of 148 moves an hour that it made in its own time, 146 came with a thought that the
//! clock had begun, and 2 because something had happened (28 Dec, the first day among people, #13038). With the same before it, what it
//! chose last still stands. So in its own time it is asked once there is something new; with somebody there it is asked every time.
use pai_mind::now::Now;
use pai_msgs::WorldEventKind;
use serde_json::Value;

/// Whether an event is something new to weigh. What somebody or something did is, never what the lamp did itself: a move that ended would
/// bring the next. Nor is a face that came or went, as its number changes with every turn of a head; who has come is `arrived`. Of what
/// people say to each other only that it gets busy or quiet: in an office a sentence comes every ten seconds. How somebody who is there is
/// turned and how near they sit is told as a fact, and is new once in their visit ([`Company`]).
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
        | Kind::FacedLine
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
        | Kind::TaskBegan
        | Kind::FaceCame
        | Kind::FaceGone
        | Kind::Facing
        | Kind::FacingAway
        | Kind::Near
        | Kind::MovedBack
        | Kind::Talking
        | Kind::TalkingOver
        | Kind::Paused
        | Kind::Heard
        | Kind::Judged => false,
    }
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

/// How whoever is there has been seen so far in their visit: turned to the lamp, near it, and further off again. Each is new the first time,
/// and then it stays, or comes again as somebody works at their desk: of 276 questions that these brought in 39 minutes with people before the
/// lamp, 264 had been asked by the same within two minutes, and it moved 115 times an hour (29 Dec, #13122).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Company {
    /// By visit (`people[].visit.id`), the one seen last at the end.
    seen: std::collections::VecDeque<(String, [bool; 3])>,
}

impl Company {
    /// Takes in who is there now: whether somebody is as they weren't yet in this visit.
    pub fn came(&mut self, world: &Value) -> bool {
        let people = world["people"].as_array().into_iter().flatten();
        let mut new = false;
        for one in people {
            let visit = crate::stream::visit_of(one);
            if visit.is_empty() {
                continue;
            }
            let at = self.seen.iter().position(|(id, _)| id == visit);
            let known = at.and_then(|at| self.seen.remove(at));
            let (id, mut was) = known.unwrap_or_else(|| (visit.to_owned(), [false; 3]));
            let is = [
                one["facing"] == true,
                one["near"] == true,
                was[1] && one["near"] == false,
            ];
            for (was, is) in was.iter_mut().zip(is) {
                new |= is && !*was;
                *was |= is;
            }
            self.seen.push_back((id, was));
        }
        while self.seen.len() > crate::stream::MOST_KEPT {
            self.seen.pop_front();
        }
        new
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
