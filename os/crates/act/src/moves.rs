//! The moves the body took, until their end is told (contract 0.194). A body that stops tells each as
//! `failed`; one that dies tells nobody. So `pai-act` tells it: `failed`, `not_known`, once the body
//! that took the move is seen gone, or another one is there.
use crate::Ended;
use pai_msgs::BodyNow;

/// A move sent to the body.
struct Sent {
    ended: Ended,
    /// When the body's yes came; none while it hasn't answered.
    taken_us: Option<u64>,
}

/// The body as `body/now` last said it.
struct Body {
    /// Which one: its publisher's boot.
    boot: String,
    heard_us: u64,
}

#[derive(Default)]
pub(crate) struct Moves {
    sent: Vec<Sent>,
    body: Option<Body>,
    gone: Vec<Ended>,
}

impl Moves {
    pub fn sent(&mut self, ended: Ended) {
        self.sent.push(Sent {
            ended,
            taken_us: None,
        });
    }

    /// The body answered the ask `id`, or didn't. One it refused ends by that, one it never had by
    /// `pai-act`.
    pub fn answered(&mut self, id: &str, accepted: bool, now_us: u64) {
        if !accepted {
            self.over(id);
        } else if let Some(sent) = self.sent.iter_mut().find(|sent| sent.ended.ask == id) {
            sent.taken_us = Some(now_us);
        }
    }

    /// Its end was told.
    pub fn over(&mut self, id: &str) {
        self.sent.retain(|sent| sent.ended.ask != id);
        self.gone.retain(|ended| ended.ask != id);
    }

    /// `body/now`, said at `said_us` under `boot`. A body says it before it takes its first move, so
    /// what was taken before another one's first word was the last one's.
    pub fn body(&mut self, boot: &str, said: &BodyNow, said_us: u64, now_us: u64) {
        let another = self.body.as_ref().is_some_and(|body| body.boot != boot);
        self.body = Some(Body {
            boot: boot.to_owned(),
            heard_us: now_us,
        });
        if another {
            self.end(|sent, taken_us| {
                taken_us < said_us && said.ask.as_ref() != Some(&sent.ended.ask)
            });
        }
    }

    /// The moves whose end nobody tells any more. Read after `robot/outcome`, for an end told before
    /// the body went.
    pub fn untold(&mut self, now_us: u64) -> Vec<Ended> {
        let lasts = BodyNow::LASTS.as_micros() as u64;
        if let Some(heard_us) = self.body.as_ref().map(|body| body.heard_us) {
            self.end(|_, taken_us| now_us.saturating_sub(heard_us.max(taken_us)) > lasts);
        }
        std::mem::take(&mut self.gone)
    }

    fn end(&mut self, gone: impl Fn(&Sent, u64) -> bool) {
        let is_gone = |sent: &Sent| sent.taken_us.is_some_and(|taken_us| gone(sent, taken_us));
        let (gone, sent) = std::mem::take(&mut self.sent)
            .into_iter()
            .partition(is_gone);
        self.sent = sent;
        self.gone.extend(gone.into_iter().map(|sent| sent.ended));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_move(id: &str) -> Ended {
        Ended {
            ask: id.to_owned(),
            cause: None,
            who: pai_msgs::Actor::Body,
            what: "move.nod".to_owned(),
        }
    }

    fn plays(ask: Option<&str>) -> BodyNow {
        BodyNow {
            ask: ask.map(str::to_owned),
            reflex: None,
            other: false,
            since_us: 1,
            sits_since_us: None,
        }
    }

    fn told(moves: &mut Moves, now_us: u64) -> Vec<String> {
        let untold = moves.untold(now_us).into_iter();
        untold.map(|ended| ended.ask).collect()
    }

    const LASTS: u64 = BodyNow::LASTS.as_micros() as u64;

    #[test]
    fn a_move_ends_once_its_body_is_another_one() {
        let mut moves = Moves::default();
        moves.body("one", &plays(None), 5, 5);
        for (id, at) in [("a", 10), ("told", 10), ("refused", 10), ("new", 40)] {
            moves.sent(a_move(id));
            moves.answered(id, id != "refused", at);
        }
        moves.sent(a_move("unanswered"));
        moves.body("one", &plays(Some("a")), 20, 20);
        assert!(told(&mut moves, 21).is_empty());
        // The other one's first word, read late: what it took since is its own.
        moves.body("two", &plays(None), 30, 50);
        moves.over("told");
        assert_eq!(told(&mut moves, 51), ["a"]);
        assert!(told(&mut moves, 52).is_empty(), "told once");
        moves.over("new");
        assert_eq!(moves.sent.len(), 1, "the one not answered yet");
    }

    #[test]
    fn a_move_ends_once_its_body_is_gone() {
        let mut moves = Moves::default();
        moves.sent(a_move("a"));
        moves.answered("a", true, 10);
        assert!(told(&mut moves, 10 * LASTS).is_empty(), "no body heard yet");
        moves.body("one", &plays(Some("a")), LASTS, LASTS);
        assert!(told(&mut moves, 2 * LASTS).is_empty());
        assert_eq!(told(&mut moves, 2 * LASTS + 1), ["a"]);
    }
}
