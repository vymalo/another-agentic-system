//! A project of alice's with two more people, over the harness: what the tests of its chats and of its agents start from.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs, dead_code)]

use orch_core::{
    KeptPledge, Project, ProjectFate, ProjectId, ProjectPerson, ProjectPersonId, ProjectRole,
    Timestamp, UserId,
};
use orch_ports::{Principal, ProjectStore};
use serde_json::{Value, json};

use super::*;

pub const CLEO: &str = "cleo@example.com";
pub const EVE: &str = "eve@example.com";
pub const BOB_ID: &str = "00000000-0000-0000-0000-000000000b0b";
pub const CLEO_ID: &str = "00000000-0000-0000-0000-00000000c1e0";

/// A project of alice's with bob, a member, and cleo, a manager. Eve is nobody in it.
pub struct Class {
    pub h: Harness,
    pub id: ProjectId,
    pub alice: String,
}

pub fn pledge(monthly_limit: u64, revision: u64) -> KeptPledge {
    KeptPledge {
        statement: "abc".to_owned(),
        revision,
        monthly_limit,
        person_limit: None,
        currency: "EUR".to_owned(),
        signed_at: Timestamp::now(),
    }
}

/// The promise of `person` to answer for `project`, as its bytes are on the wire.
pub fn statement(project: &str, person: &str, monthly_limit: u64, revision: u64) -> String {
    use base64::Engine as _;
    use ciborium::Value as Cbor;
    let bytes = |value: &Cbor| {
        let mut out = Vec::new();
        ciborium::into_writer(value, &mut out).unwrap();
        out
    };
    let int = |n: u64| Cbor::Integer(n.into());
    let payload = bytes(&Cbor::Array(vec![
        Cbor::Text("project-pledge/v1".to_owned()),
        Cbor::Text(project.to_owned()),
        Cbor::Text(person.to_owned()),
        int(revision),
        int(monthly_limit),
        int(1),
        Cbor::Text("EUR".to_owned()),
    ]));
    let now = u64::try_from(Timestamp::now().as_second()).unwrap();
    let times = Cbor::Map(vec![(int(6), int(now)), (int(7), Cbor::Bytes(vec![9; 8]))]);
    let protected = bytes(&Cbor::Map(vec![
        (int(4), Cbor::Bytes(vec![7; 8])),
        (int(15), times),
    ]));
    let signed = bytes(&Cbor::Array(vec![
        Cbor::Bytes(protected),
        Cbor::Map(Vec::new()),
        Cbor::Bytes(payload),
        Cbor::Bytes(vec![2; 64]),
    ]));
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(signed)
}

impl Class {
    pub async fn start() -> Self {
        Self::on(Harness::start().await).await
    }

    pub async fn on(h: Harness) -> Self {
        let alice = Principal::of(UserId::new(ALICE));
        let made = h.app.create_project(&alice, "Class 4b", "", "Alice").await;
        let made = made.unwrap();
        let class = Class {
            h,
            id: made.project.id,
            alice: made.me.id.to_string(),
        };
        class
            .change(|p| {
                let now = Timestamp::now();
                for (id, user, role) in [
                    (BOB_ID, BOB, ProjectRole::Member),
                    (CLEO_ID, CLEO, ProjectRole::Manager),
                ] {
                    p.people.push(ProjectPerson {
                        id: ProjectPersonId(id.parse().unwrap()),
                        user: Some(UserId::new(user)),
                        name: user[..3].to_owned(),
                        role,
                        joined_at: now,
                        left_at: None,
                        pledge: None,
                    });
                }
            })
            .await;
        class.pledged(5, 1).await;
        class
    }

    pub async fn change(&self, change: impl FnOnce(&mut Project) + Send + 'static) {
        let change = Box::new(move |p: &mut Project| {
            change(p);
            Ok(ProjectFate::Keep)
        });
        ProjectStore::change(&self.h.projects, self.id, change)
            .await
            .unwrap()
            .unwrap();
    }

    /// Alice signs a limit; zero pauses the project.
    pub async fn pledged(&self, monthly_limit: u64, revision: u64) {
        self.change(move |p| {
            p.put_pledge(&UserId::new(ALICE), pledge(monthly_limit, revision))
                .unwrap();
        })
        .await;
    }

    pub fn statement(&self, person: &str, monthly_limit: u64, revision: u64) -> String {
        statement(&self.id.to_string(), person, monthly_limit, revision)
    }

    /// `who` signs a limit over HTTP, as the owner's app does. Nobody checks the signature here.
    pub async fn signs_limit(
        &self,
        who: &str,
        person: &str,
        monthly_limit: u64,
        revision: u64,
    ) -> Resp {
        let body = json!({"statement": self.statement(person, monthly_limit, revision)});
        self.call(who, "PUT", "/pledge", Some(body)).await
    }

    pub fn path(&self, rest: &str) -> String {
        format!("/api/projects/{}{rest}", self.id)
    }

    pub async fn call(&self, who: &str, method: &str, rest: &str, body: Option<Value>) -> Resp {
        let mut request = self
            .h
            .client
            .request(method.parse().unwrap(), self.h.url(&self.path(rest)))
            .header("X-Auth-Request-Email", who);
        if let Some(body) = body {
            request = request.json(&body);
        }
        resp_of(request.send().await.unwrap()).await
    }

    /// A chat `who` starts: its id.
    pub async fn chat(&self, who: &str, readers: &str) -> String {
        let body = json!({"readers": readers, "title": "Trip"});
        let made = self.call(who, "POST", "/threads", Some(body)).await;
        assert_eq!(made.status, 200, "{}", String::from_utf8_lossy(&made.body));
        let made = made.json();
        assert_eq!(
            (&made["readers"], &made["title"]),
            (&json!(readers), &json!("Trip"))
        );
        assert_eq!(
            (&made["running"], &made["waiting"]),
            (&json!(false), &json!(0))
        );
        made["id"].as_str().unwrap().to_owned()
    }

    pub async fn listed(&self, who: &str) -> Vec<Value> {
        let page = self.call(who, "GET", "/threads", None).await;
        assert_eq!(page.status, 200);
        page.json()["items"].as_array().unwrap().clone()
    }

    /// `who` says `text` as message `m<n>` in run `r<n>`.
    pub async fn says(&self, who: &str, thread: &str, n: u32, text: &str) -> Stream {
        let body = input(thread, &format!("r{n}"), &[(&format!("m{n}"), text)]);
        self.h.run(&self.agent(who, thread).await, who, &body).await
    }

    pub async fn agent(&self, who: &str, thread: &str) -> String {
        let thread = self.h.thread(who, thread).await;
        thread["target"]["agentId"].as_str().unwrap().to_owned()
    }

    /// `who` sends a message with `files` (hashes, all text). The agent takes none: only the log matters here.
    pub async fn names_files(&self, who: &str, thread: orch_core::ThreadId, files: &[String]) {
        let person = Principal::of(UserId::new(who));
        let mut parts = Vec::new();
        for sha256 in files {
            let (meta, _) = self
                .h
                .app
                .read_person_file(&person, thread, sha256)
                .await
                .unwrap();
            parts.push(orch_core::MessagePart::File {
                sha256: sha256.clone(),
                size: meta.size,
                media_type: meta.media_type,
                filename: None,
            });
        }
        let message = orch_core::Input::UserMessage {
            user: person.user.clone(),
            text: "echo look".to_owned(),
            message_id: None,
            run_id: None,
            origin: orch_core::Origin::Agui,
            catalog: None,
            mentions: Vec::new(),
            parts,
            tier: None,
            tier_cap: None,
            network: orch_core::NetworkPin::default(),
            locale: None,
            pick: None,
            signed_prompt: None,
            client: None,
            subject: None,
            edge: None,
        };
        self.h
            .app
            .submit(&person, thread, message, None)
            .await
            .unwrap();
        let deadline = tokio::time::Instant::now() + T;
        let id = thread.to_string();
        while !["done", "failed"].contains(&self.h.state(who, &id).await.as_str()) {
            assert!(tokio::time::Instant::now() < deadline, "it does not end");
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    }

    /// What became of the messages that waited: `(messageId, outcome)`.
    pub async fn outcomes(&self, who: &str, thread: &str) -> Vec<(String, String)> {
        let events = self.h.events(who, thread).await;
        let waited = events.iter().filter(|e| e["kind"] == "message_waited");
        waited
            .map(|e| {
                let word = |key: &str| e["data"][key].as_str().unwrap().to_owned();
                (word("messageId"), word("outcome"))
            })
            .collect()
    }

    /// The agent's words, in order.
    pub async fn replies(&self, who: &str, thread: &str) -> Vec<String> {
        let events = self.h.events(who, thread).await;
        let said = events.iter().filter(|e| e["kind"] == "artifact");
        said.map(|e| e["data"].to_string()).collect()
    }

    pub async fn until_outcomes(&self, who: &str, thread: &str, count: usize) {
        let deadline = tokio::time::Instant::now() + T;
        while self.outcomes(who, thread).await.len() < count {
            assert!(tokio::time::Instant::now() < deadline, "nothing started");
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    }
}
