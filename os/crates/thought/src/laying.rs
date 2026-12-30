//! How well an older picture of a place lies on the newest one, in numbers alone, for the journal ([`crate::laid`]). Of a place the lamp has no picture of it
//! looks at the newest alone, though it often has one from a little beside it. Before the two are shown to its model, this says how well they lie on each other in a
//! real room; nothing is asked or shown otherwise by it.
//!
//! It takes about a tenth of a second on the lamp, more at times, and so runs beside the loop, one pair at a time. The older picture is one that is kept anyway
//! ([`crate::describe`]), and none is kept longer for it: as one is let go there, the work on it ends and says nothing. No picture is written anywhere.
use crate::another::Grey;
use crate::laid::laid_while;
use crate::stream::Frame;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::time::Instant;

/// The most the lamp's own move may have shifted the older one ([`pai_msgs::head_settle::Pose::moved`]): beyond it they show too little of the same.
pub const MOST_MOVED: f32 = 0.2;

/// What came of one pair.
#[derive(Clone, Debug, PartialEq)]
pub struct Numbers {
    pub moved: f32,
    /// How long before the newest the older one was taken: the longer, the sooner it's the room that differs and not the fit.
    pub apart_us: u64,
    /// How light the older one is and the newest, 0 to 255: whether it was by night that they weren't laid. None where one can't be read.
    pub light: [Option<u8>; 2],
    /// How many of 100 cells differ in the two as they are. None where one can't be read.
    pub before: Option<usize>,
    /// The part of the newest picture that both show, and how many of its cells differ once they are laid. None where they don't fit.
    pub laid: Option<([f32; 4], Option<usize>)>,
    /// Whether the eyes had anybody in the older one, and in the newest.
    pub somebody: [bool; 2],
    pub ms: u64,
}

impl std::fmt::Display for Numbers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let cells = |cells: Option<usize>| cells.map_or("-".to_owned(), |cells| cells.to_string());
        let [was, is] = self.light.map(|light| cells(light.map(usize::from)));
        let [older, newest] = self.somebody.map(|one| if one { "yes" } else { "no" });
        write!(
            f,
            "an older picture beside the newest: taken {} s before, moved {:.3}, light {was} and {is}, ",
            self.apart_us / 1_000_000,
            self.moved
        )?;
        match self.laid {
            Some(([left, top, right, bottom], after)) => write!(
                f,
                "both show {left:.2} {top:.2} {right:.2} {bottom:.2}, cells {} before and {} laid",
                cells(self.before),
                cells(after)
            )?,
            None => write!(f, "not laid, cells {} before", cells(self.before))?,
        }
        write!(
            f,
            ", somebody in the older {older}, in the newest {newest}, {} ms",
            self.ms
        )
    }
}

/// The pair under way.
struct Under {
    /// When the older one was taken.
    of_us: u64,
    /// And the newest.
    on_us: u64,
    let_go: Arc<AtomicBool>,
    came: Receiver<Numbers>,
}

impl Drop for Under {
    fn drop(&mut self) {
        self.let_go.store(true, Ordering::Relaxed);
    }
}

#[derive(Default)]
pub struct Laying(Option<Under>);

impl Laying {
    /// Lays `older` on `newest`, unless a pair is under way or the lamp stood too far off, or didn't say how.
    pub fn begin(&mut self, older: &Frame, newest: &Frame, somebody: [bool; 2]) {
        let (Some(was), Some(now)) = (older.pose, newest.pose) else {
            return;
        };
        let moved = was.moved(&now);
        if self.0.is_some() || moved > MOST_MOVED {
            return;
        }
        let (of_us, on_us) = (older.at_us, newest.at_us);
        let let_go = Arc::new(AtomicBool::new(false));
        let (tell, came) = mpsc::sync_channel(1);
        let (older, newest) = (older.jpeg.clone(), newest.jpeg.clone());
        let gone = Arc::clone(&let_go);
        let work = move || {
            let began = Instant::now();
            let differ =
                |older: Option<&Grey>, newest: Option<&Grey>| Some(newest?.differs(older?));
            let as_they_are = [Grey::of(&older), Grey::of(&newest)];
            let light = as_they_are
                .each_ref()
                .map(|one| one.as_ref().map(Grey::light));
            let before = differ(as_they_are[0].as_ref(), as_they_are[1].as_ref());
            let goes_on = || !gone.load(Ordering::Relaxed);
            let on = laid_while(&older, &was, &newest, &now, &goes_on);
            let laid = on.map(|on| {
                let cut = [Grey::of(&on.older), Grey::of(&on.newer)];
                (on.shown, differ(cut[0].as_ref(), cut[1].as_ref()))
            });
            let _ = tell.send(Numbers {
                moved,
                apart_us: on_us.saturating_sub(of_us),
                light,
                before,
                laid,
                somebody,
                ms: began.elapsed().as_millis() as u64,
            });
        };
        let begun = std::thread::Builder::new()
            .name("laying".into())
            .spawn(work);
        self.0 = begun.is_ok().then_some(Under {
            of_us,
            on_us,
            let_go,
            came,
        });
    }

    /// Only a pair of which both pictures are still `kept`, by when they were taken, goes on.
    pub fn only_of(&mut self, kept: impl Fn(u64) -> bool) {
        self.0
            .take_if(|under| !(kept(under.of_us) && kept(under.on_us)));
    }

    pub fn let_go(&mut self) {
        self.0 = None;
    }

    #[cfg(test)]
    pub(crate) fn is_under_way(&self) -> bool {
        self.0.is_some()
    }

    /// What came of the pair under way, once.
    pub fn taken(&mut self) -> Option<Numbers> {
        match self.0.as_ref()?.came.try_recv() {
            Ok(numbers) => {
                self.0 = None;
                Some(numbers)
            }
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.0 = None;
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Numbers and a yes or no, whatever came of it.
    #[test]
    fn the_line_has_numbers_alone() {
        let numbers = Numbers {
            moved: 0.1234,
            apart_us: 40_900_000,
            light: [Some(96), Some(11)],
            before: Some(31),
            laid: Some(([0.0, 0.1, 0.9, 1.0], Some(2))),
            somebody: [true, false],
            ms: 91,
        };
        assert_eq!(
            numbers.to_string(),
            "an older picture beside the newest: taken 40 s before, moved 0.123, light 96 and 11, both show 0.00 0.10 0.90 1.00, cells 31 before and 2 laid, \
             somebody in the older yes, in the newest no, 91 ms"
        );
        let numbers = Numbers {
            light: [None, Some(11)],
            before: None,
            laid: None,
            ..numbers
        };
        assert_eq!(
            numbers.to_string(),
            "an older picture beside the newest: taken 40 s before, moved 0.123, light - and 11, not laid, cells - before, somebody in the older yes, in the newest no, 91 ms"
        );
    }

    /// A picture by day and one by night aren't laid, and the line says which was which.
    #[test]
    fn it_says_how_light_they_are() {
        let [older, newest] = crate::laid::tests::two_looks(0.1).map(|(_, pose)| pose);
        let look = |at_us, light: u8, pose| {
            let mut jpeg = Vec::new();
            jpeg_encoder::Encoder::new(&mut jpeg, 90)
                .encode(
                    &vec![light; 320 * 240],
                    320,
                    240,
                    jpeg_encoder::ColorType::Luma,
                )
                .unwrap();
            Frame {
                at_us,
                jpeg,
                changed_pct: None,
                large: None,
                pose: Some(pose),
            }
        };
        let mut laying = Laying::default();
        laying.begin(&look(1, 120, older), &look(2, 9, newest), [false; 2]);
        let until = Instant::now() + std::time::Duration::from_secs(20);
        let numbers = loop {
            if let Some(numbers) = laying.taken() {
                break numbers;
            }
            assert!(Instant::now() < until);
            std::thread::sleep(std::time::Duration::from_millis(1));
        };
        let light = numbers.light.map(Option::unwrap);
        assert!(
            light[0].abs_diff(120) < 3 && light[1].abs_diff(9) < 3,
            "{numbers}"
        );
        assert_eq!(numbers.laid, None);
    }

    /// Whoever lets go of it ends the work on its thread, which holds the last of the picture.
    #[test]
    fn let_go_of_the_work_ends() {
        let [mut older, newest] = crate::laid::tests::two_looks(0.1).map(|(jpeg, pose)| Frame {
            at_us: 2,
            jpeg,
            changed_pct: None,
            large: None,
            pose: Some(pose),
        });
        older.at_us = 1;
        let mut laying = Laying::default();
        // Either of the two is enough.
        for one in [1, 2] {
            laying.begin(&older, &newest, [false; 2]);
            laying.only_of(|at_us| at_us != one);
            assert!(!laying.is_under_way(), "{one}");
        }
        laying.begin(&older, &newest, [false; 2]);
        let gone = Arc::clone(&laying.0.as_ref().unwrap().let_go);
        laying.only_of(|_| true);
        assert!(laying.is_under_way());
        laying.only_of(|_| false);
        assert!(!laying.is_under_way() && gone.load(Ordering::Relaxed));
        assert_eq!(laying.taken(), None);
        // The thread has its own hold on that, and lets go of it with the pictures.
        let until = Instant::now() + std::time::Duration::from_secs(20);
        while Arc::strong_count(&gone) > 1 {
            assert!(Instant::now() < until, "it goes on");
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
}
