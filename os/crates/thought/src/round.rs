//! What it saw as it looked round. A look round or a peek ends with the head where it began, and the pictures of the last seconds show what is ahead of it: of what it had turned to
//! a thought behind it saw nothing, in an empty room not even those (#13270, 30 December). So the picture from as far as the head went to each side is kept for the next thought.
use crate::describe::same_place;
use crate::stream::{Frame, View, Who};

/// One such look, from its ask until a thought was shown what it saw.
pub(crate) struct Round {
    ask: String,
    over: bool,
    /// The picture from the furthest to the one side, and to the other.
    sides: [Option<Frame>; 2],
    /// All who were seen while it looked, and whether anybody was.
    who: Who,
    somebody: bool,
}

impl Round {
    pub fn asked(ask: &str) -> Self {
        Self {
            ask: ask.to_owned(),
            over: false,
            sides: [None, None],
            who: Who::default(),
            somebody: false,
        }
    }

    pub fn is_of(&self, ask: &str) -> bool {
        self.ask == ask
    }

    pub fn is_over(&self) -> bool {
        self.over
    }

    /// Its end was told: what comes now is what is ahead of it again.
    pub fn ends(&mut self) {
        self.over = true;
    }

    /// A picture while it looks. One that doesn't say how the lamp stood is of no side.
    pub fn sees(&mut self, frame: &Frame, view: &View) {
        if self.over {
            return;
        }
        self.who.join(Who::of(&view.world));
        self.somebody |= view.sees_somebody();
        let Some(pose) = frame.pose else {
            return;
        };
        for (side, way) in self.sides.iter_mut().zip([1.0, -1.0]) {
            let was = side.as_ref().and_then(|side| side.pose);
            if was.is_none_or(|was| way * pose.base_yaw > way * was.base_yaw) {
                *side = Some(frame.clone());
            }
        }
    }

    /// Whether whoever was seen has gone. While the head is turned away from them they are out of view, and that is no going.
    pub fn is_of_who_has_gone(&self, view: &View) -> bool {
        match self.over {
            true => self.who.has_gone(self.somebody, view),
            false => self.somebody && view.nobody_here && !view.sees_somebody(),
        }
    }

    /// What it saw to the sides once it is over, oldest first: none that shows the place of `newest`, which is shown behind them.
    pub fn beside(&self, newest: &Frame) -> Vec<&Frame> {
        let mut sides: Vec<_> = (self.sides.iter().flatten())
            .filter(|side| self.over && !same_place(side.pose, newest.pose))
            .collect();
        sides.sort_by_key(|side| side.at_us);
        sides.dedup_by_key(|side| side.at_us);
        sides
    }
}
