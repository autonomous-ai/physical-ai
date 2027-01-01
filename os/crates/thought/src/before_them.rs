//! A thing put down right before somebody. What lies still where nobody is has a look at once ([`crate::describe`]); inside their own place it may be a cup or only their arm, and a whole look for each was
//! more than half of what a lamp may have of a card. So where the desk had shown the same for a minute and something else lies there now, that spot alone is asked of ([`crate::one_spot`]), a quarter of a look: a
//! thing has the look at once, and somebody or nothing waits with the rest, as before (the PM and Look-up on #13392, 1 January).
use crate::another::{CELL, Grey, HIGH, Lain, WIDE};
use crate::one_spot::{self, How};
use crate::stream::{Call, Frame};
use pai_ipc::day_record::About;
use pai_mind::model::{Ask, Model};
use std::sync::Arc;
use std::time::{Duration, Instant};

type Cell = (usize, usize);

/// What is known of the spots before somebody at one place, since the last look there.
#[derive(Default)]
pub(crate) struct Spots {
    pub lain: Lain,
    /// Those that were asked of and hold no thing, each with the picture of then: they are asked of again only once they show something else.
    asked: Vec<(Vec<Cell>, Grey)>,
    /// One has a thing in it: the next look has a reason.
    pub thing: bool,
}

impl Spots {
    /// A look there has an answer, so all it was shown is known. For how long the desk has lain goes on.
    pub fn looked(&mut self) {
        self.asked.clear();
        self.thing = false;
    }

    /// The largest spot of `others` in `newest` where something lies that wasn't there and nobody has been asked of.
    fn next(&self, others: &[Cell], newest: &Grey) -> Option<Vec<Cell>> {
        let mut open: Vec<Cell> = others.to_vec();
        open.retain(|cell| self.lain.was_desk(*cell));
        for (cells, then) in &self.asked {
            if open.iter().any(|cell| cells.contains(cell)) {
                let now = newest.others(then);
                open.retain(|cell| !cells.contains(cell) || now.contains(cell));
            }
        }
        let mut largest = Vec::new();
        while let Some(first) = open.pop() {
            let (mut spot, mut at) = (vec![first], 0);
            while let Some((row, column)) = spot.get(at).copied() {
                at += 1;
                open.retain(|cell| {
                    let beside = cell.0.abs_diff(row) <= 1 && cell.1.abs_diff(column) <= 1;
                    if beside {
                        spot.push(*cell);
                    }
                    !beside
                });
            }
            if spot.len() > largest.len() {
                largest = spot;
            }
        }
        (!largest.is_empty()).then_some(largest)
    }

    /// Asks of the next one, if there is one: of `others`, the cells where somebody is and `newest`, which is `frame`, shows something else than the last look there. Beside `older`, the picture last written down.
    pub fn asks(
        &mut self,
        others: &[Cell],
        (older, frame, newest): (&Frame, &Frame, &Grey),
        model: &Arc<dyn Model>,
        within: Duration,
    ) -> Option<(Asking, Ask)> {
        let cells = self.next(others, newest)?;
        let mut points = vec![false; HIGH.div_ceil(CELL) * WIDE.div_ceil(CELL)];
        for (row, column) in &cells {
            points[row * WIDE.div_ceil(CELL) + column] = true;
        }
        let ask = Grey::of(&older.jpeg).and_then(|was| {
            let pictures = [older.jpeg.as_slice(), frame.jpeg.as_slice()];
            let apart_us = frame.at_us.saturating_sub(older.at_us);
            let aside = newest.aside(&was);
            one_spot::asks(pictures, aside, &points, WIDE.div_ceil(CELL), apart_us)
        });
        let Some(ask) = ask else {
            // Not whole in both: it waits as the rest does.
            self.asked.push((cells, newest.clone()));
            return None;
        };
        let asking = Asking {
            call: Call::start(model, ask.clone(), within),
            about: None,
            began: Instant::now(),
            of_us: older.at_us,
            cells,
            grey: newest.clone(),
        };
        Some((asking, ask))
    }

    /// Takes what was found at a spot. Where it couldn't be said it waits with the rest.
    pub fn takes(&mut self, found: Found) {
        match found.thing {
            true => self.thing = true,
            false => self.asked.push((found.cells, found.grey)),
        }
    }
}

/// A spot that is asked of.
pub(crate) struct Asking {
    call: Call,
    /// Its rows in the day's record, if one is kept.
    pub about: Option<About>,
    began: Instant,
    /// When the picture was taken that it is held against: that names the place.
    pub of_us: u64,
    pub cells: Vec<Cell>,
    grey: Grey,
}

/// What came of it.
pub(crate) struct Found {
    pub of_us: u64,
    pub answered: bool,
    pub thing: bool,
    cells: Vec<Cell>,
    grey: Grey,
}

impl Asking {
    /// What is there, once the answer has come.
    pub fn taken(asking: &mut Option<Self>) -> Option<Found> {
        let answer = asking.as_mut()?.call.taken()?;
        let asking = asking.take()?;
        if let Some(about) = &asking.about {
            let (how, text, why) = match &answer {
                Ok(text) => ("whole", Some(text.as_str()), None),
                Err(why) => ("failed", None, Some(why.as_str())),
            };
            let took = (
                asking.began.elapsed().as_millis() as u64,
                asking.call.came(),
            );
            crate::day_rows::came_back(about, pai_mind::clock::now_us(), took, how, text, why);
        }
        let all = (answer.as_deref().ok()).and_then(one_spot::read);
        Some(Found {
            of_us: asking.of_us,
            answered: answer.is_ok(),
            thing: all.is_some_and(|all| all.iter().any(|one| one.how != How::Somebody)),
            cells: asking.cells,
            grey: asking.grey,
        })
    }
}
