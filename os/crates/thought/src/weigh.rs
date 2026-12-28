//! When the thinking is asked whether it wants to do something. It thinks all the time, and it was asked with every thought: some 1,430
//! times an hour, and one time in ten it said yes. Of 148 moves an hour that it made in its own time, 146 came with a thought that the
//! clock had begun, and 2 because something had happened (28 Dec, the first day among people, #13038). With the same before it, what it
//! chose last still stands. So in its own time it is asked once there is something new; with somebody there it is asked every time.
use pai_msgs::WorldEventKind;

/// Whether an event is something new to weigh. What somebody or something did is, never what the lamp did itself: a move that ended would
/// bring the next. Nor is a face that came or went, as its number changes with every turn of a head; who has come is `arrived`. Of what
/// people say to each other only that it gets busy or quiet: in an office a sentence comes every ten seconds.
pub fn is_new(kind: WorldEventKind) -> bool {
    use WorldEventKind as Kind;
    match kind {
        Kind::Arrived
        | Kind::Left
        | Kind::Known
        | Kind::Facing
        | Kind::FacingAway
        | Kind::Near
        | Kind::MovedBack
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
        | Kind::Talking
        | Kind::TalkingOver
        | Kind::Paused
        | Kind::Heard
        | Kind::Judged => false,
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
