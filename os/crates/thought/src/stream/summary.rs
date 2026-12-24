//! Compact only the prefix that the writer saw. The live conversation keeps growing
//! during both calls, so never replace it with the snapshot used for warming.
use super::{Call, Conversation, KEEP_EXCHANGES, LONG_CHARS, Model};
use std::sync::Arc;

use super::SUMMARY_WITHIN;
const WARM: &str = "Cache warm-up only. Reply with just OK. No actions.";

#[derive(Default)]
pub(super) enum Summary {
    #[default]
    Idle,
    Writing {
        older: usize,
        call: Call,
    },
    Warming {
        older: usize,
        text: String,
        call: Call,
    },
    Ready {
        older: usize,
        text: String,
    },
    FailedAt(usize),
}

impl Summary {
    pub(super) fn cancel_pending(&mut self) {
        if !matches!(self, Self::FailedAt(_)) {
            *self = Self::Idle;
        }
    }

    pub(super) fn poll(
        &mut self,
        model: &Arc<dyn Model>,
        live: &mut Conversation,
        quiet: bool,
    ) -> Option<usize> {
        let retry = Self::FailedAt(live.exchanges());
        match self {
            Self::FailedAt(at) if live.exchanges() <= *at => return None,
            Self::Idle | Self::FailedAt(_) => {
                let older = live.exchanges().checked_sub(KEEP_EXCHANGES)?;
                if older > 0 && live.chars() > LONG_CHARS {
                    *self = Self::Writing {
                        older,
                        call: Call::start(model, live.summary_ask(older), SUMMARY_WITHIN),
                    };
                }
            }
            Self::Writing { older, call } => {
                let Ok(text) = call.taken()? else {
                    *self = retry;
                    return None;
                };
                let text = text.trim();
                if text.is_empty() || text.chars().count() > 4096 {
                    *self = retry;
                    return None;
                }
                // A connection warm-up alone cannot populate a model's prefix cache.
                *self = Self::Warming {
                    older: *older,
                    text: text.to_owned(),
                    call: Call::start(
                        model,
                        live.ask_from(WARM, true, Some(text), *older),
                        SUMMARY_WITHIN,
                    ),
                };
            }
            Self::Warming { older, text, call } => {
                // The warm reply is discarded. It can never become a step or an action.
                *self = match call.taken()? {
                    Ok(reply) if !reply.trim().is_empty() => Self::Ready {
                        older: *older,
                        text: std::mem::take(text),
                    },
                    _ => retry,
                };
            }
            Self::Ready { .. } => {}
        }
        if quiet && let Self::Ready { older, text } = self {
            let count = *older;
            live.swap(std::mem::take(text), count);
            *self = Self::Idle;
            return Some(count);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stream::{Fresh, Out, Stream, View};
    use pai_mind::model::{ChatModel, Route};
    use pai_model_standin::{Script, Standin};
    use serde_json::{Value, json};
    use std::time::{Duration, Instant};

    fn setup(turns: Value) -> (Standin, Stream) {
        let script = Script::parse(&json!({"turns": turns}).to_string()).unwrap();
        let server = Standin::start(script).unwrap();
        let route = Route {
            url: format!("{}/chat/completions", server.base_url()),
            model: "lamp-mind".into(),
            extra: Default::default(),
            deepseek: false,
        };
        let client = ChatModel::new(route, server.token()).unwrap();
        let mut stream = Stream::new(Arc::new(client), "opening".into());
        stream.due_us = Some(u64::MAX);
        stream
            .conversation
            .keep("first".into(), "x".repeat(LONG_CHARS));
        for i in 0..KEEP_EXCHANGES {
            stream
                .conversation
                .keep(format!("recent {i}"), "answer".into());
        }
        (server, stream)
    }

    fn awake() -> View {
        View {
            awake: true,
            ..View::default()
        }
    }

    async fn until(stream: &mut Stream, done: impl Fn(&Summary) -> bool) {
        tokio::time::timeout(Duration::from_secs(5), async {
            while !done(&stream.summary) {
                assert!(stream.poll(1, &awake(), Fresh::default()).is_empty());
                tokio::time::sleep(Duration::from_millis(2)).await;
            }
        })
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn warm_the_real_prefix_and_keep_a_change_during_the_warm() {
        let (server, mut stream) = setup(json!([
            {"when":"first", "first_ms":1, "every_ms":1, "say":"A quiet morning."},
            {"when":WARM, "first_ms":60, "say":"OK"},
            {"when":"visitor", "first_ms":200, "say":"thought: wait", "every_ms":1}
        ]));
        stream
            .conversation
            .see("data:image/jpeg;base64,AA==".into(), 1);
        until(&mut stream, |s| matches!(s, Summary::Warming { .. })).await;
        assert_eq!(stream.conversation.summary(), None);
        let fresh = Fresh {
            events: vec!["visitor".into()],
            ..Fresh::default()
        };
        let start = Instant::now();
        assert!(stream.poll(2, &awake(), fresh).is_empty());
        eprintln!("foreground change poll during warm {:?}", start.elapsed());
        assert!(stream.stepping());
        let start = Instant::now();
        for _ in 0..100 {
            assert!(stream.poll(2, &awake(), Fresh::default()).is_empty());
        }
        eprintln!("mean pending poll {:?}", start.elapsed() / 100);
        until(&mut stream, |s| matches!(s, Summary::Ready { .. })).await;
        assert!(stream.stepping());
        assert_eq!(stream.conversation.summary(), None);
        let out = tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let out = stream.poll(3, &awake(), Fresh::default());
                if !out.is_empty() {
                    break out;
                }
                tokio::time::sleep(Duration::from_millis(2)).await;
            }
        })
        .await
        .unwrap();
        assert!(
            matches!(out.as_slice(), [Out::Step(..), Out::Summarised(1)]),
            "{out:?}"
        );
        assert_eq!(stream.conversation.exchanges(), KEEP_EXCHANGES + 1);
        let asked = server.asked();
        assert_eq!(asked.len(), 3);
        let warm = asked.iter().find(|a| a.turn == Some(1)).unwrap();
        let prefix = warm.body["messages"].as_array().unwrap();
        let next = stream.conversation.ask("next");
        assert!(prefix[prefix.len() - 3]["content"].is_array());
        assert_eq!(prefix.len(), KEEP_EXCHANGES * 2 + 2);
        assert_eq!(
            prefix[..prefix.len() - 1],
            next.messages[..prefix.len() - 1]
        );
        assert!(
            next.messages[prefix.len() - 1]["content"]
                .as_str()
                .unwrap()
                .contains("visitor")
        );
        assert_eq!(stream.conversation.summary(), Some("A quiet morning."));
    }

    #[tokio::test]
    async fn a_failed_writer_or_warm_preserves_the_live_history_and_backs_off() {
        for turns in [
            json!([{"status":503}]),
            json!([{"first_ms":1,"say":"Today."},{"status":503}]),
        ] {
            let (server, mut stream) = setup(turns.clone());
            let old = stream.conversation.ask("next").messages;
            until(&mut stream, |s| matches!(s, Summary::FailedAt(_))).await;
            assert!(stream.poll(2, &awake(), Fresh::default()).is_empty());
            assert!(matches!(stream.summary, Summary::FailedAt(_)));
            assert_eq!(stream.conversation.ask("next").messages, old);
            assert_eq!(server.asked().len(), turns.as_array().unwrap().len());
            stream.conversation.keep("new".into(), "step".into());
            stream.poll(3, &awake(), Fresh::default());
            assert!(matches!(stream.summary, Summary::Writing { .. }));
            stream.poll(4, &View::default(), Fresh::default());
            assert!(matches!(stream.summary, Summary::Idle));
        }
    }

    #[tokio::test]
    async fn forget_or_a_new_opening_cancels_an_obsolete_warm() {
        for forget in [false, true] {
            let (_server, mut stream) = setup(json!([
                {"first_ms":1,"say":"Yesterday."},
                {"silent":true}
            ]));
            until(&mut stream, |s| matches!(s, Summary::Warming { .. })).await;
            let count = stream.conversation.exchanges();
            if forget {
                stream.afresh("new opening".into());
                assert_eq!(stream.conversation.exchanges(), 0);
            } else {
                stream.set_opening("new opening".into());
                assert_eq!(stream.conversation.exchanges(), count);
            }
            assert!(matches!(stream.summary, Summary::Idle));
            assert_eq!(stream.conversation.summary(), None);
            assert_eq!(
                stream.conversation.ask("next").messages[0]["content"],
                "new opening"
            );
        }
    }

    #[tokio::test]
    async fn waiting_change_defers_a_ready_swap() {
        let mut stream = Stream::new(pai_mind::model::Scripted::new(vec![]), "opening".into());
        stream.conversation.keep("old".into(), "answer".into());
        stream.summary = Summary::Ready {
            older: 1,
            text: "Today.".into(),
        };
        stream.pending = true;
        assert!(stream.poll(1, &awake(), Fresh::default()).is_empty());
        assert!(matches!(stream.summary, Summary::Ready { .. }));
        assert_eq!(stream.conversation.exchanges(), 1);
    }
}
