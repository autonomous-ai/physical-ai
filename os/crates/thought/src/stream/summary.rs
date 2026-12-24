//! Compact only the prefix that the writer saw. The live conversation keeps growing
//! during both calls, so never replace it with the snapshot used for warming.
use super::{Call, Conversation, KEEP_EXCHANGES, LONG_CHARS, Model};
use std::sync::Arc;

const RETRY_US: u64 = 30_000_000;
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
    RetryAt(u64),
}

impl Summary {
    pub(super) fn poll(
        &mut self,
        now_us: u64,
        model: &Arc<dyn Model>,
        live: &mut Conversation,
        quiet: bool,
    ) -> Option<usize> {
        let retry = Self::RetryAt(now_us.saturating_add(RETRY_US));
        match self {
            Self::RetryAt(at) if now_us < *at => return None,
            Self::Idle | Self::RetryAt(_) => {
                let older = live.exchanges().checked_sub(KEEP_EXCHANGES)?;
                if older > 0 && live.chars() > LONG_CHARS {
                    *self = Self::Writing {
                        older,
                        call: Call::start(model, live.summary_ask(older)),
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
                    call: Call::start(model, live.ask_from(Some(text), *older, WARM)),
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
        assert!(stream.poll(4, &awake(), Fresh::default()).is_empty());
    }

    #[tokio::test]
    async fn a_failed_writer_or_warm_preserves_the_live_history_and_backs_off() {
        for turns in [
            json!([{"status":503}]),
            json!([{"first_ms":1,"say":"Today."},{"status":503}]),
        ] {
            let (server, mut stream) = setup(turns.clone());
            let old = stream.conversation.ask("next").messages;
            until(&mut stream, |s| matches!(s, Summary::RetryAt(_))).await;
            assert!(stream.poll(RETRY_US, &awake(), Fresh::default()).is_empty());
            assert!(matches!(stream.summary, Summary::RetryAt(_)));
            assert_eq!(stream.conversation.ask("next").messages, old);
            assert_eq!(server.asked().len(), turns.as_array().unwrap().len());
            stream.poll(RETRY_US + 1, &awake(), Fresh::default());
            assert!(matches!(stream.summary, Summary::Writing { .. }));
            stream.poll(RETRY_US + 2, &View::default(), Fresh::default());
            assert!(matches!(stream.summary, Summary::Idle));
        }
    }
}
