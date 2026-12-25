//! Lines a newer one began over before they were asked (contract 0.117).
//!
//! Such a line still gets its words and `pai-call`'s verdict. Settled as
//! called, it is asked in the newer line's turn, once, as a line of its own:
//! beside that line if that one is called too, alone if it isn't or had none.
//! So the newer turn waits for the older lines ([`Overtaken::take`]). A stop,
//! a pause or a mute lets them go. Memory only.
use std::sync::{Mutex, MutexGuard, PoisonError};
use tokio::sync::watch;

/// A line called and not asked: its number, its words (none, for a call whose
/// words didn't come), and what called it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Overtook {
    pub request: u64,
    pub words: String,
    pub why: pai_msgs::CalledWhy,
    /// It says a person might harm themselves (`PAI_CARE_LINE`): asked
    /// whatever its verdict, and its turn is a care turn.
    pub harm: bool,
}

/// The turn in hand's line, its words in and not asked yet.
pub(super) struct InHand {
    request: u64,
    pub(super) words: String,
    pub(super) harm: bool,
    /// Who its words are owed to, if not told yet.
    pub(super) owed: super::Owed,
}

#[derive(Default)]
struct Lines {
    /// Those with their words or verdict still to come, and whether that is
    /// awaited apart from their own turn, which is over ([`Overtaken::apart`]).
    out: Vec<(u64, bool)>,
    /// Those settled as called and not asked yet, oldest first.
    called: Vec<Overtook>,
    /// Those the newer line's turn asks with it.
    beside: Option<(u64, Vec<Overtook>)>,
    in_hand: Option<InHand>,
    /// The line last taken from its turn by a newer one ([`Overtaken::apart`]).
    apart: Option<u64>,
}

pub(super) struct Overtaken {
    lines: Mutex<Lines>,
    changed: watch::Sender<()>,
}

impl Default for Overtaken {
    fn default() -> Self {
        Self {
            lines: Mutex::default(),
            changed: watch::Sender::new(()),
        }
    }
}

impl Overtaken {
    fn lines(&self) -> MutexGuard<'_, Lines> {
        self.lines.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `request`'s `words` are in: kept until its turn asks it or lets it be.
    pub(super) fn keep(&self, request: u64, words: String, harm: bool, owed: super::Owed) {
        self.lines().in_hand = Some(InHand {
            request,
            words,
            harm,
            owed,
        });
    }

    /// `request`'s words, as a second reading heard them, and whether they
    /// say a person might harm themselves.
    pub(super) fn read_again(&self, request: u64, words: &str, harm: bool) {
        if let Some(line) = &mut self.lines().in_hand
            && line.request == request
        {
            words.clone_into(&mut line.words);
            line.harm = harm;
        }
    }

    /// `request` is asked now, by its own turn: false if a newer line took it
    /// first ([`Self::apart`]), whose turn asks it.
    pub(super) fn asked(&self, request: u64) -> bool {
        let mut lines = self.lines();
        lines.in_hand.take_if(|line| line.request == request);
        lines.apart != Some(request)
    }

    /// `request` is not asked.
    pub(super) fn not_asked(&self, request: u64) {
        self.asked(request);
    }

    /// `request` is overtaken, its turn heard out for its words.
    pub(super) fn heard_out(&self, request: u64) {
        self.lines().out.push((request, false));
    }

    /// `request` is overtaken with its words in, and not asked yet: taken from
    /// its turn, which is over. None if there is nothing to ask.
    pub(super) fn apart(&self, request: u64) -> Option<InHand> {
        let mut lines = self.lines();
        let line = lines.in_hand.take_if(|line| line.request == request)?;
        lines.out.push((request, true));
        lines.apart = Some(request);
        Some(line)
    }

    /// `request`, overtaken, is settled: itself if it was called.
    pub(super) fn settled(&self, request: u64, called: Option<Overtook>) {
        {
            let mut lines = self.lines();
            let before = lines.out.len();
            lines.out.retain(|(of, _)| *of != request);
            // Let go meanwhile: nobody asks it.
            if lines.out.len() < before
                && let Some(line) = called
            {
                lines.called.push(line);
                lines.called.sort_by_key(|line| line.request);
            }
        }
        self.changed.send_replace(());
    }

    /// `lines`, taken by a turn that was overtaken before it asked them.
    pub(super) fn put_back(&self, lines: Vec<Overtook>) {
        {
            let mut kept = self.lines();
            kept.called.extend(lines);
            kept.called.sort_by_key(|line| line.request);
        }
        self.changed.send_replace(());
    }

    /// `request`'s turn is over, however it ended.
    pub(super) fn turn_over(&self, request: u64) {
        {
            let mut lines = self.lines();
            lines.in_hand.take_if(|line| line.request == request);
            lines.out.retain(|(of, apart)| *of != request || *apart);
        }
        self.changed.send_replace(());
    }

    /// Every line before `request` is let go: a stop, a pause or a mute.
    pub(super) fn let_go(&self, request: u64) {
        {
            let mut lines = self.lines();
            lines.out.retain(|(of, _)| *of >= request);
            lines.called.retain(|line| line.request >= request);
            lines.in_hand.take_if(|line| line.request < request);
            // Requests count from 1 again after a mute.
            lines.apart = None;
        }
        self.changed.send_replace(());
    }

    /// Once `request` is no longer awaited.
    pub(super) async fn gone(&self, request: u64) {
        let mut changed = self.changed.subscribe();
        while self.lines().out.iter().any(|(of, _)| *of == request) {
            // Never an error: the sender is this one's own.
            let _ = changed.changed().await;
        }
    }

    /// `request`'s turn asks `lines` beside its own.
    pub(super) fn ask_beside(&self, request: u64, lines: Vec<Overtook>) {
        self.lines().beside = Some((request, lines));
    }

    /// The lines `request`'s turn asks beside its own, oldest first.
    pub(super) fn beside(&self, request: u64) -> Vec<Overtook> {
        self.lines()
            .beside
            .as_ref()
            .filter(|(of, _)| *of == request)
            .map_or_else(Vec::new, |(_, lines)| lines.clone())
    }

    /// The lines before `request` that were called and never asked, oldest
    /// first. Waits for those whose words or verdict are still out.
    pub(super) async fn take(&self, request: u64) -> Vec<Overtook> {
        let mut changed = self.changed.subscribe();
        loop {
            {
                let mut lines = self.lines();
                if lines.out.iter().all(|(of, _)| *of >= request) {
                    let (older, newer) = std::mem::take(&mut lines.called)
                        .into_iter()
                        .partition::<Vec<_>, _>(|line| line.request < request);
                    lines.called = newer;
                    return older;
                }
            }
            let _ = changed.changed().await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::Arc, time::Duration};

    fn called(request: u64, words: &str) -> Overtook {
        Overtook {
            request,
            words: words.to_owned(),
            why: pai_msgs::CalledWhy::Window,
            harm: false,
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_newer_line_waits_for_the_older_ones_words_and_takes_them_once() {
        let overtaken = Arc::new(Overtaken::default());
        assert_eq!(overtaken.take(3).await, []);
        overtaken.heard_out(1);
        overtaken.keep(2, "and tomorow".to_owned(), false, Arc::default());
        overtaken.read_again(2, "and tomorrow?", false);
        assert_eq!(overtaken.apart(2).unwrap().words, "and tomorrow?");
        assert!(!overtaken.asked(2));
        assert!(overtaken.asked(3));
        let taking = {
            let overtaken = overtaken.clone();
            tokio::spawn(async move { overtaken.take(3).await })
        };
        // Its own turn's end is not its verdict.
        overtaken.turn_over(2);
        overtaken.settled(2, Some(called(2, "and tomorrow?")));
        tokio::time::sleep(Duration::from_secs(30)).await;
        assert!(!taking.is_finished());
        overtaken.settled(1, Some(called(1, "What's the weather?")));
        assert_eq!(
            taking.await.unwrap(),
            [called(1, "What's the weather?"), called(2, "and tomorrow?")]
        );
        assert_eq!(overtaken.take(3).await, []);
        overtaken.put_back(vec![called(2, "and tomorrow?")]);
        assert_eq!(overtaken.take(4).await, [called(2, "and tomorrow?")]);
    }

    /// Not called, with no words, its turn dropped, or let go: nothing asked,
    /// and nobody waits.
    #[tokio::test(start_paused = true)]
    async fn a_line_not_to_be_asked_is_waited_for_no_more() {
        let overtaken = Overtaken::default();
        for request in 1..=4 {
            overtaken.heard_out(request);
        }
        overtaken.settled(1, None);
        overtaken.settled(2, Some(called(2, " ")));
        overtaken.turn_over(3);
        overtaken.let_go(5);
        overtaken.settled(4, Some(called(4, "What time is it?")));
        overtaken.gone(4).await;
        assert_eq!(overtaken.take(5).await, []);
    }
}
