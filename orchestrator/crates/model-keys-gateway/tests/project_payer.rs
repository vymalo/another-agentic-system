//! The payer against a gateway of this test: the `ProjectPayer` conformance cases over HTTP, every call signed with the
//! leaf, and what the gateway's other answers mean.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::collections::HashMap;
use std::sync::Arc;

use adam_cose_stream::{Expect, Incoming, Key, Verified};
use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use orch_cell::Cell;
use orch_core::{ProjectId, UsageMonth, UserId};
use orch_leaf::testkit::installed_signing;
use orch_model_keys_gateway::{GatewayConfig, HttpProjectPayer};
use orch_ports::testkit::project_payer::ProjectPayerFixture;
use orch_ports::{PersonSpend, ProjectPayer, ProjectPayerError, SpendQuery};
use serde_json::{Value, json};

#[derive(Default)]
struct Behind {
    people: HashMap<[String; 4], Value>,
    kept: Vec<(ProjectId, UserId, String)>,
    answer: Option<StatusCode>,
    calls: usize,
}

#[derive(Clone)]
struct Gateway {
    behind: Arc<Cell<Behind>>,
    key: Arc<Key>,
}

fn cbor(status: StatusCode, value: &Value) -> Response {
    let mut out = Vec::new();
    ciborium::into_writer(value, &mut out).unwrap();
    (status, out).into_response()
}

async fn handle(
    State(gateway): State<Gateway>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let told = gateway.behind.with(|b| {
        b.calls += 1;
        b.answer
    });
    if let Some(status) = told {
        return cbor(status, &json!({"class": "planted", "message": "PLANTED"}));
    }
    let parts: Vec<&str> = uri.path().split('/').collect();
    let ["", "internal", "projects", project, what] = parts[..] else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if method == Method::PUT && what == "pledge" {
        let expect = Expect {
            media_type: headers["content-type"].to_str().unwrap(),
            method: "PUT",
            path: uri.path(),
            now: jiff::Timestamp::now().as_second(),
            max_lifetime: 900,
            max_total: 1 << 20,
        };
        let incoming = Incoming::parse(&body).unwrap();
        let Verified::Message(message) = incoming.verify(&gateway.key, &expect).unwrap() else {
            panic!("a single message");
        };
        let body: Value = ciborium::from_reader(&message.body[..]).unwrap();
        assert_eq!(body.as_object().unwrap().len(), 2);
        gateway.behind.with(|b| {
            b.kept.push((
                ProjectId(project.parse().unwrap()),
                UserId::new(body["ownerSubject"].as_str().unwrap()),
                body["statement"].as_str().unwrap().to_owned(),
            ));
        });
        return StatusCode::NO_CONTENT.into_response();
    }
    assert_eq!((method, what), (Method::GET, "usage"));
    assert!(headers.contains_key("request-signature"));
    let query: HashMap<String, String> =
        url::form_urlencoded::parse(uri.query().unwrap().as_bytes())
            .into_owned()
            .collect();
    assert_eq!(query.len(), 3);
    let bill = [
        project.to_owned(),
        query["ownerSubject"].clone(),
        query["currency"].clone(),
        query["month"].clone(),
    ];
    let people = gateway.behind.with(|b| b.people.get(&bill).cloned());
    cbor(
        StatusCode::OK,
        &json!({"people": people.unwrap_or_else(|| json!([]))}),
    )
}

struct Http {
    payer: HttpProjectPayer,
    behind: Arc<Cell<Behind>>,
}

impl ProjectPayerFixture for Http {
    type Payer = HttpProjectPayer;

    fn payer(&self) -> &HttpProjectPayer {
        &self.payer
    }

    fn set_spends(&self, query: SpendQuery<'_>, spends: Vec<PersonSpend>) {
        let bill = [
            query.project.to_string(),
            query.owner.as_str().to_owned(),
            query.currency.to_owned(),
            query.month.to_string(),
        ];
        let people = spends
            .iter()
            .map(|s| json!({"subject": s.person.as_str(), "amountMicros": s.millionths}))
            .collect();
        self.behind.with(|b| b.people.insert(bill, people));
    }

    fn fail_with(&self, error: Option<ProjectPayerError>) {
        let status = error.map(|error| match error {
            ProjectPayerError::Refused => StatusCode::UNPROCESSABLE_ENTITY,
            ProjectPayerError::Stale => StatusCode::CONFLICT,
            _ => StatusCode::SERVICE_UNAVAILABLE,
        });
        self.behind.with(|b| b.answer = status);
    }

    fn kept(&self) -> Vec<(ProjectId, UserId, String)> {
        self.behind.with(|b| b.kept.clone())
    }
}

async fn make() -> Option<Http> {
    let (signing, key) = installed_signing();
    let behind = Arc::new(Cell::new(Behind::default()));
    let app = Router::new().fallback(handle).with_state(Gateway {
        behind: behind.clone(),
        key: Arc::new(key),
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let config = GatewayConfig {
        base_url: format!("http://{}", listener.local_addr().unwrap()),
        audience: "gateway".to_owned(),
        ca_pem: None,
    };
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    Some(Http {
        payer: HttpProjectPayer::new(&config, Some(signing)).unwrap(),
        behind,
    })
}

orch_ports::project_payer_conformance!(make);

fn query(owner: &UserId) -> SpendQuery<'_> {
    SpendQuery {
        project: ProjectId(uuid::Uuid::from_u128(1)),
        owner,
        currency: "EUR",
        month: UsageMonth::new(2027, 1).unwrap(),
    }
}

/// A wrong audience, a wrong caller, a wrong address and an answer that does not read are the deployment's faults. None
/// of them tells the owner that their statement is wrong, and only a 503 is asked again.
#[tokio::test]
async fn every_other_answer_is_unavailable() {
    let http = make().await.unwrap();
    let owner = UserId::new("ana-sub");
    for (status, calls) in [(200, 1), (400, 1), (401, 1), (403, 1), (404, 1), (503, 2)] {
        let status = StatusCode::from_u16(status).unwrap();
        http.behind.with(|b| {
            b.answer = Some(status);
            b.calls = 0;
        });
        let kept = http.payer.keep(query(&owner).project, &owner, "s").await;
        // a statement the gateway cannot read is the statement's fault
        let wanted = match status {
            StatusCode::BAD_REQUEST => ProjectPayerError::Refused,
            _ => ProjectPayerError::Unavailable,
        };
        assert_eq!(kept, Err(wanted), "{status}");
        assert_eq!(http.behind.with(|b| b.calls), calls, "{status}");
        let usage = http.payer.usage(query(&owner)).await;
        assert_eq!(usage, Err(ProjectPayerError::Unavailable), "{status}");
    }
}

/// Corrections larger than the use of a month are not an amount below nothing, and not a very large one.
#[tokio::test]
async fn an_amount_below_nothing_is_nothing() {
    let http = make().await.unwrap();
    let owner = UserId::new("ana-sub");
    http.set_spends(query(&owner), Vec::new());
    http.behind.with(|b| {
        for people in b.people.values_mut() {
            *people = json!([{"subject": "ben-sub", "amountMicros": -5}]);
        }
    });
    let usage = http.payer.usage(query(&owner)).await.unwrap();
    assert_eq!(usage[0].millionths, 0);
}

#[tokio::test]
async fn a_process_with_no_leaf_sends_nothing() {
    let config = GatewayConfig {
        base_url: "http://127.0.0.1:9".to_owned(),
        audience: "gateway".to_owned(),
        ca_pem: None,
    };
    let payer = HttpProjectPayer::new(&config, None).unwrap();
    let owner = UserId::new("ana-sub");
    let kept = payer.keep(query(&owner).project, &owner, "s").await;
    assert_eq!(kept, Err(ProjectPayerError::Unavailable));
}
