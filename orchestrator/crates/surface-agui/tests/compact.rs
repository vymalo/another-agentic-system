//! The compact answer stream (ADR 0118) over real HTTP: a run and a connect asked for as
//! `application/cbor-seq` say the same events, with the same ids, as the SSE answer, resume from
//! `Last-Event-ID`, send keep-alive items, and 406 what neither format covers.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::time::Duration;

use futures::StreamExt;
use orch_agui_proto::compact::{Decoder, Item};
use serde_json::Value;
use support::*;

const CBOR_SEQ: &str = "application/cbor-seq";

/// What a decoded stream said: frames as `(id, event)`, head markers and keep-alives.
#[derive(Default)]
struct Said {
    frames: Vec<(Option<i64>, Value)>,
    heads: Vec<i64>,
    keep_alives: usize,
}

impl Said {
    fn take(&mut self, items: Vec<Item>) {
        for item in items {
            match item {
                Item::Frame { id, event } => {
                    assert_json_conforms(&event);
                    self.frames.push((id, event));
                }
                Item::Head(seq) => self.heads.push(seq),
                Item::KeepAlive => self.keep_alives += 1,
                Item::Unknown(kind) => panic!("a kind this server never writes: {kind}"),
            }
        }
    }

    fn kinds(&self) -> Vec<&str> {
        self.frames
            .iter()
            .map(|(_, e)| e["type"].as_str().unwrap())
            .collect()
    }
}

use orch_agui_proto::testkit::assert_json_conforms;

/// A response read to its end, byte by byte as it arrives.
async fn read_all(resp: reqwest::Response) -> Said {
    assert_eq!(resp.status().as_u16(), 200);
    let mut decoder = Decoder::new();
    let mut said = Said::default();
    let mut body = resp.bytes_stream();
    while let Some(chunk) = body.next().await {
        said.take(decoder.push(&chunk.unwrap()).unwrap());
    }
    decoder.finish().unwrap();
    said
}

impl Harness {
    async fn post_cbor_seq(&self, agent: &str, user: &str, body: &Value) -> reqwest::Response {
        self.client
            .post(self.url(&format!("/agui/agents/{agent}")))
            .header("Accept", CBOR_SEQ)
            .header("X-Auth-Request-Email", user)
            .json(body)
            .send()
            .await
            .unwrap()
    }

    async fn connect_cbor_seq(
        &self,
        thread: &str,
        last_event_id: Option<i64>,
        query: &str,
    ) -> reqwest::Response {
        let mut req = self
            .client
            .get(self.url(&format!("/agui/threads/{thread}/connect{query}")))
            .header("Accept", CBOR_SEQ)
            .header("X-Auth-Request-Email", ALICE);
        if let Some(id) = last_event_id {
            req = req.header("Last-Event-ID", id.to_string());
        }
        req.send().await.unwrap()
    }
}

#[tokio::test]
async fn a_run_and_a_connect_asked_for_as_cbor_seq_say_what_sse_says() {
    let h = Harness::start().await;
    let thread = new_thread_id();
    let sent = input(&thread, "r1", &[("m1", "echo hi")]);
    let resp = h.post_cbor_seq("plain", ALICE, &sent).await;
    let head = resp.headers().clone();
    assert_eq!(head["content-type"], CBOR_SEQ, "no parameter (RFC 8742)");
    assert_eq!(head["another-stream"], "agui/1");
    assert_eq!(head["vary"], "Accept");
    assert_eq!(head["cache-control"], "no-cache, no-transform");
    let run = read_all(resp).await;
    let kinds = run.kinds();
    assert_eq!(kinds.first(), Some(&"RUN_STARTED"));
    assert_eq!(kinds.last(), Some(&"RUN_FINISHED"));

    // The same request again attaches to the run (ADR 0082): SSE says what the compact stream said.
    let again = h.run("plain", ALICE, &sent).await.all().await;
    assert_eq!(
        run.frames,
        again
            .iter()
            .map(|f| (f.id, f.event.clone()))
            .collect::<Vec<_>>()
    );

    // The log says the same through SSE: the connect of the same thread, to the end of the run.
    let sse = h.connect_run(&thread, ALICE, None).await.all().await;
    let cbor = read_all(h.connect_cbor_seq(&thread, None, "?mode=run").await).await;
    assert_eq!(
        cbor.frames,
        sse.iter()
            .map(|f| (f.id, f.event.clone()))
            .collect::<Vec<_>>(),
        "the same events, with the same resume ids"
    );
    assert!(!cbor.frames.is_empty());
}

#[tokio::test]
async fn a_connect_resumes_from_last_event_id_in_either_format() {
    let h = Harness::start().await;
    let thread = new_thread_id();
    let _ = h
        .run("plain", ALICE, &input(&thread, "r1", &[("m1", "echo one")]))
        .await
        .all()
        .await;
    let _ = h
        .run("plain", ALICE, &input(&thread, "r2", &[("m2", "echo two")]))
        .await
        .all()
        .await;
    let all = read_all(h.connect_cbor_seq(&thread, None, "?mode=run").await).await;
    let ids: Vec<i64> = all.frames.iter().filter_map(|(id, _)| *id).collect();
    assert!(ids.len() > 2, "{ids:?}");
    let cursor = ids[1];
    let sse = h
        .connect_run(&thread, ALICE, Some(cursor))
        .await
        .all()
        .await;
    let cbor = read_all(h.connect_cbor_seq(&thread, Some(cursor), "?mode=run").await).await;
    assert_eq!(
        cbor.frames,
        sse.iter()
            .map(|f| (f.id, f.event.clone()))
            .collect::<Vec<_>>()
    );
    // what came before the cursor is not said again
    assert!(
        cbor.frames
            .iter()
            .all(|(id, _)| id.is_none_or(|n| n > cursor))
    );
}

#[tokio::test]
async fn an_idle_compact_stream_sends_keep_alive_items() {
    let h = Harness::start().await;
    let thread = new_thread_id();
    let _ = h
        .run("plain", ALICE, &input(&thread, "r1", &[("m1", "echo hi")]))
        .await
        .all()
        .await;
    // Between runs a connect stays open and idle: keep-alive items (150 ms in the harness), no frame.
    let resp = h.connect_cbor_seq(&thread, None, "").await;
    let mut body = resp.bytes_stream();
    let mut decoder = Decoder::new();
    let mut said = Said::default();
    let until = tokio::time::Instant::now() + Duration::from_millis(900);
    while said.keep_alives < 2 {
        let chunk = tokio::time::timeout_at(until, body.next())
            .await
            .expect("two keep-alives within the time")
            .expect("the stream stays open")
            .unwrap();
        said.take(decoder.push(&chunk).unwrap());
    }
}

#[tokio::test]
async fn the_accept_header_picks_the_format_and_refuses_the_rest() {
    let h = Harness::start().await;
    let thread = new_thread_id();
    let body = input(&thread, "r1", &[("m1", "echo hi")]);
    let post = |accept: &'static str| {
        let body = body.clone();
        let h = &h;
        async move {
            h.client
                .post(h.url("/agui/agents/plain"))
                .header("Accept", accept)
                .header("X-Auth-Request-Email", ALICE)
                .json(&body)
                .send()
                .await
                .unwrap()
        }
    };
    // a tie, and the wildcard, are SSE: nobody who sends today's headers changes
    let sse = post("text/event-stream, application/cbor-seq").await;
    assert_eq!(sse.headers()["content-type"], "text/event-stream");
    let _ = sse.bytes().await.unwrap();
    // 406 for a media type that neither is, and for a bare application/cbor (the stream is a sequence)
    for accept in [
        "application/json",
        "application/cbor",
        "application/cbor-seq;q=0",
    ] {
        let refused = post(accept).await;
        assert_eq!(refused.status().as_u16(), 406, "{accept}");
        assert_eq!(
            refused.headers()["content-type"],
            "application/problem+json",
            "{accept}"
        );
    }
}
