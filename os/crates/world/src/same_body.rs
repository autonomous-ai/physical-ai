//! The one body in view, for as long as it is seen without a break: whose face comes and goes on it is one person. A head that
//! turns aside is lost to the eyes, comes back under another passing id, and by its print from the side can be nobody they know
//! (contract 0.541).
use pai_msgs::{Aim, Bodies, Body, BodyPosture, Face};

/// Where the points of `body` are that say it is still the same one: both shoulders, and the middle of its head.
#[derive(Clone, Copy, Debug)]
struct Stands {
    shoulders: (f32, f32),
    head: (f32, f32),
}

impl Stands {
    fn of(body: &Body) -> Option<Self> {
        let [head @ .., left, right] = body.keypoints.get(..7)? else {
            return None;
        };
        // Nose, eyes and ears, each for as much as it is seen: of a head turned aside half of them aren't.
        let sure: f32 = head.iter().map(|point| point.score).sum();
        let middle = |of: fn(&pai_msgs::Keypoint) -> f32| {
            head.iter()
                .map(|point| of(point) * point.score)
                .sum::<f32>()
                / sure
        };
        (sure > 0.0).then(|| Self {
            shoulders: (left.x.min(right.x), left.x.max(right.x)),
            head: (middle(|point| point.x), middle(|point| point.y)),
        })
    }

    /// Whether the middle of each is between the shoulders of the other: nobody moves on by their own width from one look to the
    /// next, and somebody beside them stands further off.
    fn is_where(&self, other: &Self) -> bool {
        let between = |a: &Self, b: &Self| {
            let middle = f32::midpoint(a.shoulders.0, a.shoulders.1);
            (b.shoulders.0..=b.shoulders.1).contains(&middle)
        };
        between(self, other) && between(other, self)
    }
}

#[derive(Debug, Default)]
pub struct SameBody {
    now: Option<One>,
}

#[derive(Debug)]
struct One {
    /// When it was first seen: its name, as no other has it.
    since_us: u64,
    seen_us: u64,
    stands: Stands,
    /// Where the lamp's own head pointed then, if that was known.
    aim: Option<Aim>,
}

/// How the lamp's own head is as it looks: when it moved last, and where it points since, once that is known.
#[derive(Clone, Copy, Debug)]
pub struct Head {
    pub moved_us: u64,
    pub aim: Option<Aim>,
}

impl SameBody {
    /// A look at `at_us`: a body that wasn't found for as long as a run means anything has gone. While the lamp's own head moves,
    /// last at `moved_us`, not finding it says nothing.
    pub fn looked(&mut self, at_us: u64, moved_us: u64) {
        self.now.take_if(|one| {
            let from = one.seen_us.max(moved_us.min(at_us));
            u128::from(at_us.saturating_sub(from)) > Bodies::LASTS.as_micros()
        });
    }

    /// A sure body is in view. Once the lamp's own head has moved its place in the picture is no place in the room: it is the same
    /// one only where it was, with the head pointing where it did.
    pub fn seen(&mut self, body: &Body, at_us: u64, head: Head) {
        self.looked(at_us, head.moved_us);
        let Some(stands) = Stands::of(body) else {
            return;
        };
        if let Some(one) = &mut self.now {
            let still = head.moved_us <= one.seen_us || {
                // Where it points is told a moment after it stands still.
                let Some(is) = head.aim else { return };
                (one.aim).is_some_and(|was| BodyPosture::same_aim(was, is))
            };
            if still && stands.is_where(&one.stands) {
                (one.seen_us, one.stands) = (at_us, stands);
                one.aim = head.aim.or(one.aim);
                return;
            }
        }
        self.now = Some(One {
            since_us: at_us,
            seen_us: at_us,
            stands,
            aim: head.aim,
        });
    }

    /// The body in view, by the time it was first seen.
    pub fn now(&self) -> Option<u64> {
        self.now.as_ref().map(|one| one.since_us)
    }

    /// The same, if `face` is its.
    pub fn of(&self, face: &Face) -> Option<u64> {
        let one = self.now.as_ref()?;
        let (x, y) = one.stands.head;
        let its = (face.xmin..=face.xmax).contains(&x) && (face.ymin..=face.ymax).contains(&y);
        its.then_some(one.since_us)
    }
}
