//! Known-answer vectors, and the refusals of the verifier.
//!
//! The expected bytes below were computed with an implementation that shares no code with this
//! crate (Python `cryptography`, `hmac`, `hashlib` and `json`, 2026-12-10), from the made-up,
//! test-only seeds and subject key written here (the one with a project: 2026-12-26). Ed25519 is deterministic, so a token is a
//! function of its key and its claims.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::time::Duration;

use aws_lc_rs::signature::Ed25519KeyPair;
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jiff::Timestamp;
use orch_core::{
    AgentId, IdentityGrant, LinkClaim, PersonMemory, ProjectClaim, ProjectId, ProjectMemory,
    ProjectRole, ThreadId, UserId,
};
use orch_identity::{
    AssertionError, Expect, IdentityIssuer, IdentityKeys, JwksError, KeyError, PublicKeys,
    SigningKey, SubjectKey, verify,
};
use secrecy::SecretString;

const SEED1: [u8; 32] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25,
    26, 27, 28, 29, 30, 31,
];
const SEED2: [u8; 32] = [
    32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55,
    56, 57, 58, 59, 60, 61, 62, 63,
];
const SUBJECT_KEY: &str = "test-only-subject-key-0123456789abcdef";
const ISS: &str = "https://orchestrator.example.test";
const AUD: &str = "https://coder.example.test/.well-known/agent-card.json";
const THREAD: &str = "4fbcd5b6-5c1e-4d57-9b1e-0a6f4a9d2c11";
const NOW: i64 = 1_800_000_000;

const SUB_CODER_ADA: &str = "eS0NJsWmblsDIjjX9E61HizRvt6CSp6neMmNVf7ZraQ";
const SUB_REVIEWER_ADA: &str = "BD94A0jyTpdPLIZ0jnjd986d6Qel00hZZfuSIk58b5s";
const SUB_CODER_BOB: &str = "P_Nj6oPSJIAR58G7BIj-tSEOpuH-UYwXJAOIFdgGA18";
const TOKEN_MAIN: &str = "eyJhbGciOiJFZERTQSIsInR5cCI6InBlcnNvbitqd3QiLCJraWQiOiJrMSJ9.eyJpc3MiOiJodHRwczovL29yY2hlc3RyYXRvci5leGFtcGxlLnRlc3QiLCJhdWQiOiJodHRwczovL2NvZGVyLmV4YW1wbGUudGVzdC8ud2VsbC1rbm93bi9hZ2VudC1jYXJkLmpzb24iLCJzdWIiOiJlUzBOSnNXbWJsc0RJampYOUU2MUhpelJ2dDZDU3A2bmVNbU5WZjdacmFRIiwidGhyIjoiNGZiY2Q1YjYtNWMxZS00ZDU3LTliMWUtMGE2ZjRhOWQyYzExIiwiam9iIjozLCJjYWxsZXIiOiJtYWluIiwiZGVwdGgiOjAsImp0aSI6Im1zZy0wMDAxIiwiaWF0IjoxODAwMDAwMDAwLCJleHAiOjE4MDAwMDAzMDB9.gJrS7wfgsJk1KCYOgywN-zmLeYDEzNTx0kYk1UXWzIXfYoCZ0ELNoL7aqBXxfRUQLwOnWySGhfADPFSe46Z0Dg";
const TOKEN_ASK_LINKED: &str = "eyJhbGciOiJFZERTQSIsInR5cCI6InBlcnNvbitqd3QiLCJraWQiOiJrMSJ9.eyJpc3MiOiJodHRwczovL29yY2hlc3RyYXRvci5leGFtcGxlLnRlc3QiLCJhdWQiOiJodHRwczovL2NvZGVyLmV4YW1wbGUudGVzdC8ud2VsbC1rbm93bi9hZ2VudC1jYXJkLmpzb24iLCJzdWIiOiJlUzBOSnNXbWJsc0RJampYOUU2MUhpelJ2dDZDU3A2bmVNbU5WZjdacmFRIiwidGhyIjoiNGZiY2Q1YjYtNWMxZS00ZDU3LTliMWUtMGE2ZjRhOWQyYzExIiwiam9iIjozLCJjYWxsZXIiOiJhc2s6MiIsImRlcHRoIjoxLCJqdGkiOiJtc2ctMDAwMiIsImlhdCI6MTgwMDAwMDAwMCwiZXhwIjoxODAwMDAwMzAwLCJsaW5rcyI6eyJnaXRodWIiOnsic3RhdGUiOiJsaW5rZWQiLCJpZCI6NTgzMjMxLCJsb2dpbiI6Im9jdG9jYXQifX19.hqq0C0ATPLChQQaBd3u2GCbkF7QKiC1b_ByEmzmbihpzm9ZkPRSOo4jI2AYRqiKWGVP9sRwrwd_slEVzHI5BCw";
const TOKEN_RELINK_K0: &str = "eyJhbGciOiJFZERTQSIsInR5cCI6InBlcnNvbitqd3QiLCJraWQiOiJrMCJ9.eyJpc3MiOiJodHRwczovL29yY2hlc3RyYXRvci5leGFtcGxlLnRlc3QiLCJhdWQiOiJodHRwczovL2NvZGVyLmV4YW1wbGUudGVzdC8ud2VsbC1rbm93bi9hZ2VudC1jYXJkLmpzb24iLCJzdWIiOiJlUzBOSnNXbWJsc0RJampYOUU2MUhpelJ2dDZDU3A2bmVNbU5WZjdacmFRIiwidGhyIjoiNGZiY2Q1YjYtNWMxZS00ZDU3LTliMWUtMGE2ZjRhOWQyYzExIiwiam9iIjozLCJjYWxsZXIiOiJtYWluIiwiZGVwdGgiOjAsImp0aSI6Im1zZy0wMDAzIiwiaWF0IjoxODAwMDAwMDAwLCJleHAiOjE4MDAwMDAzMDAsImxpbmtzIjp7ImdpdGh1YiI6eyJzdGF0ZSI6Im5lZWRzX3JlbGluayJ9fX0.xYKqNzcGHkmia4VlT2p3P7HLo6lEOJe6ZpPrZX1l8Ko6Hm753WjHNEkBII8f5LuSelFIw7V6nrD8w-dauaEiDQ";
const TOKEN_PROJECT: &str = "eyJhbGciOiJFZERTQSIsInR5cCI6InBlcnNvbitqd3QiLCJraWQiOiJrMSJ9.eyJpc3MiOiJodHRwczovL29yY2hlc3RyYXRvci5leGFtcGxlLnRlc3QiLCJhdWQiOiJodHRwczovL2NvZGVyLmV4YW1wbGUudGVzdC8ud2VsbC1rbm93bi9hZ2VudC1jYXJkLmpzb24iLCJzdWIiOiJlUzBOSnNXbWJsc0RJampYOUU2MUhpelJ2dDZDU3A2bmVNbU5WZjdacmFRIiwidGhyIjoiNGZiY2Q1YjYtNWMxZS00ZDU3LTliMWUtMGE2ZjRhOWQyYzExIiwiam9iIjozLCJjYWxsZXIiOiJtYWluIiwiZGVwdGgiOjAsImp0aSI6Im1zZy0wMDA0IiwiaWF0IjoxODAwMDAwMDAwLCJleHAiOjE4MDAwMDAzMDAsInByb2plY3QiOnsiaWQiOiIwYjhmMWM1Mi02ZDBlLTRiN2EtOWY0My0yYzVkN2U4YTliMTAiLCJyb2xlIjoibWVtYmVyIiwibWVtb3J5Ijoid3JpdGUifX0.Nq5t3oAm0-jR9ZJqgwvkqcHXmN8MSl_QDlzqEDPpqEYL6wX3LMM0V4QxtM4SZGszW-5CHljPoFJUTF1NbSlDCw";
const PROJECT: &str = "0b8f1c52-6d0e-4b7a-9f43-2c5d7e8a9b10";
const JWKS: &str = r#"{"keys":[{"kty":"OKP","crv":"Ed25519","x":"A6EHv_POEL4dcN0Y50vAmWfk1jCbpQ1fHdyGZBJVMbg","kid":"k1","alg":"EdDSA","use":"sig"},{"kty":"OKP","crv":"Ed25519","x":"Kay64UG8yvCyLhqU000LxzYeUm0L_hLIl5S8kyKWbdc","kid":"k0","alg":"EdDSA","use":"sig"}]}"#;
const CLAIMS_MAIN: &str = r#"{"iss":"https://orchestrator.example.test","aud":"https://coder.example.test/.well-known/agent-card.json","sub":"eS0NJsWmblsDIjjX9E61HizRvt6CSp6neMmNVf7ZraQ","thr":"4fbcd5b6-5c1e-4d57-9b1e-0a6f4a9d2c11","job":3,"caller":"main","depth":0,"jti":"msg-0001","iat":1800000000,"exp":1800000300}"#;

fn now() -> Timestamp {
    Timestamp::from_second(NOW).unwrap()
}

fn subject_key() -> SubjectKey {
    SubjectKey::new(SecretString::from(SUBJECT_KEY)).unwrap()
}

fn issuer() -> IdentityIssuer {
    let keys = IdentityKeys::new(
        SigningKey::from_seed("k1", &SEED1).unwrap(),
        vec![SigningKey::from_seed("k0", &SEED2).unwrap()],
    )
    .unwrap();
    IdentityIssuer::new(keys, subject_key(), ISS, Duration::from_secs(300)).unwrap()
}

fn thread() -> ThreadId {
    ThreadId(THREAD.parse().unwrap())
}

fn grant_main() -> IdentityGrant {
    IdentityGrant::main(
        thread(),
        3,
        AgentId::new("coder"),
        UserId::new("Ada@Example.test"),
    )
}

fn octocat() -> LinkClaim {
    LinkClaim::Linked {
        id: 583_231,
        login: "octocat".to_owned(),
    }
}

fn keys() -> PublicKeys {
    PublicKeys::from_jwks(JWKS).unwrap()
}

fn expect() -> Expect<'static> {
    Expect {
        issuer: ISS,
        audience: AUD,
    }
}

fn b64(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

/// A token a forger who held the key could write: any header, any claims, signed by `seed`.
fn forged(header: &str, claims: &str, seed: &[u8; 32]) -> String {
    let pair = Ed25519KeyPair::from_seed_unchecked(seed).unwrap();
    let signing_input = format!("{}.{}", b64(header.as_bytes()), b64(claims.as_bytes()));
    let signature = pair.sign(signing_input.as_bytes());
    format!("{signing_input}.{}", b64(signature.as_ref()))
}

/// `claims` with a `project` member.
fn project(claims: &str, project: &str) -> String {
    let open = claims.strip_suffix('}').unwrap();
    format!("{open},\"project\":{project}}}")
}

const GOOD_HEADER: &str = r#"{"alg":"EdDSA","typ":"person+jwt","kid":"k1"}"#;

#[test]
fn the_pseudonym_is_the_known_answer_and_depends_on_the_agent_and_the_owner() {
    let key = subject_key();
    let ada = UserId::new("ada@example.test");
    assert_eq!(key.subject(&AgentId::new("coder"), &ada), SUB_CODER_ADA);
    assert_eq!(
        key.subject(&AgentId::new("reviewer"), &ada),
        SUB_REVIEWER_ADA
    );
    assert_eq!(
        key.subject(&AgentId::new("coder"), &UserId::new("bob@example.test")),
        SUB_CODER_BOB
    );
    assert_eq!(SUB_CODER_ADA.len(), 43);
    // the owner key is normalised before it is read, so a differently written e-mail is the same person
    assert_eq!(
        key.subject(&AgentId::new("coder"), &UserId::new(" ADA@example.test ")),
        SUB_CODER_ADA
    );
}

#[test]
fn the_assertion_of_the_addressed_agent_is_the_known_answer() {
    let minted = issuer()
        .assertion(&grant_main(), AUD, "msg-0001", false, now())
        .unwrap();
    assert_eq!(minted.expose(), TOKEN_MAIN);
    assert_eq!(minted.expires_at.as_second(), NOW + 300);
    // the claims segment is the exact claim object of the contract
    let claims = TOKEN_MAIN.split('.').nth(1).unwrap();
    assert_eq!(
        String::from_utf8(URL_SAFE_NO_PAD.decode(claims).unwrap()).unwrap(),
        CLAIMS_MAIN
    );
}

#[test]
fn the_assertion_of_an_asked_agent_with_a_linked_account_is_the_known_answer() {
    let grant = IdentityGrant::ask(
        thread(),
        3,
        AgentId::new("coder"),
        UserId::new("ada@example.test"),
        2,
        1,
    )
    .with_github(Some(octocat()));
    let minted = issuer()
        .assertion(&grant, AUD, "msg-0002", true, now())
        .unwrap();
    assert_eq!(minted.expose(), TOKEN_ASK_LINKED);
}

#[test]
fn a_link_that_needs_the_person_to_authorize_again_is_said_so_and_a_previous_key_still_reads() {
    let keys = IdentityKeys::new(
        SigningKey::from_seed("k0", &SEED2).unwrap(),
        vec![SigningKey::from_seed("k1", &SEED1).unwrap()],
    )
    .unwrap();
    let issuer = IdentityIssuer::new(keys, subject_key(), ISS, Duration::from_secs(300)).unwrap();
    let grant = grant_main().with_github(Some(LinkClaim::NeedsRelink));
    let minted = issuer
        .assertion(&grant, AUD, "msg-0003", true, now())
        .unwrap();
    assert_eq!(minted.expose(), TOKEN_RELINK_K0);
}

#[test]
fn the_links_are_left_out_unless_the_agent_may_be_told() {
    let grant = grant_main().with_github(Some(octocat()));
    // the card does not ask, or the deployment does not name the agent: the caller says so
    let minted = issuer()
        .assertion(&grant, AUD, "msg-0001", false, now())
        .unwrap();
    assert_eq!(minted.expose(), TOKEN_MAIN);
    // asked for, but the person never linked: no `links` either
    let unlinked = issuer()
        .assertion(&grant_main(), AUD, "msg-0001", true, now())
        .unwrap();
    assert_eq!(unlinked.expose(), TOKEN_MAIN);
}

#[test]
fn a_message_of_a_project_says_the_project_the_role_and_what_the_memory_is_for() {
    let project = ProjectClaim {
        id: ProjectId(PROJECT.parse().unwrap()),
        role: ProjectRole::Member,
        memory: Some(ProjectMemory::Write),
    };
    let grant = grant_main().with_project(Some(project));
    let minted = issuer()
        .assertion(&grant, AUD, "msg-0004", false, now())
        .unwrap();
    assert_eq!(minted.expose(), TOKEN_PROJECT);
    let claims = verify(&keys(), TOKEN_PROJECT, expect(), now()).unwrap();
    assert_eq!(claims.project, Some(project));
    // no memory for the run: the member is left out, and reads back as none
    let grant = grant_main().with_project(Some(ProjectClaim {
        memory: None,
        ..project
    }));
    let minted = issuer()
        .assertion(&grant, AUD, "msg-0004", false, now())
        .unwrap();
    let body = minted.expose().split('.').nth(1).unwrap().to_owned();
    let body = String::from_utf8(URL_SAFE_NO_PAD.decode(body).unwrap()).unwrap();
    assert!(
        body.ends_with(&format!(
            r#""project":{{"id":"{PROJECT}","role":"member"}}}}"#
        )),
        "{body}"
    );
}

#[test]
fn what_a_run_may_do_with_the_memory_of_the_person_is_said_and_never_beside_a_project() {
    for (memory, word) in [
        (PersonMemory::Write, "write"),
        (PersonMemory::Read, "read"),
        (PersonMemory::None, "none"),
    ] {
        let grant = grant_main().with_memory(Some(memory));
        let minted = issuer()
            .assertion(&grant, AUD, "msg-0005", false, now())
            .unwrap();
        let body = minted.expose().split('.').nth(1).unwrap().to_owned();
        let body = String::from_utf8(URL_SAFE_NO_PAD.decode(body).unwrap()).unwrap();
        assert!(
            body.ends_with(&format!(r#","memory":"{word}"}}"#)),
            "{body}"
        );
        let claims = verify(&keys(), minted.expose(), expect(), now()).unwrap();
        assert_eq!(claims.memory, Some(memory));
        let both = grant.with_project(Some(ProjectClaim {
            id: ProjectId(PROJECT.parse().unwrap()),
            role: ProjectRole::Member,
            memory: None,
        }));
        assert!(
            issuer()
                .assertion(&both, AUD, "msg-0005", false, now())
                .is_err()
        );
    }
}

#[test]
fn the_jwks_is_the_known_answer_and_lists_the_current_key_first() {
    assert_eq!(issuer().jwks_json(), JWKS);
    let set = keys();
    assert_eq!(set.kids().collect::<Vec<_>>(), ["k1", "k0"]);
}

#[test]
fn the_vectors_verify_and_read_back_what_was_minted() {
    let claims = verify(&keys(), TOKEN_MAIN, expect(), now()).unwrap();
    assert_eq!(claims.sub, SUB_CODER_ADA);
    assert_eq!(claims.thr, THREAD);
    assert_eq!(claims.job, 3);
    assert_eq!(claims.jti, "msg-0001");
    assert!(claims.links.is_none());
    let claims = verify(&keys(), TOKEN_ASK_LINKED, expect(), now()).unwrap();
    assert_eq!(claims.caller.to_string(), "ask:2");
    assert_eq!(claims.depth, 1);
    assert!(claims.links.is_some());
    // signed by the previous key, which stays in the published set
    verify(&keys(), TOKEN_RELINK_K0, expect(), now()).unwrap();
}

#[test]
fn the_lifetime_reads_from_30_seconds_before_iat_to_29_after_exp() {
    let at = |s: i64| Timestamp::from_second(s).unwrap();
    verify(&keys(), TOKEN_MAIN, expect(), at(NOW - 30)).unwrap();
    assert_eq!(
        verify(&keys(), TOKEN_MAIN, expect(), at(NOW - 31)),
        Err(AssertionError::NotYetValid)
    );
    verify(&keys(), TOKEN_MAIN, expect(), at(NOW + 300 + 29)).unwrap();
    assert_eq!(
        verify(&keys(), TOKEN_MAIN, expect(), at(NOW + 300 + 30)),
        Err(AssertionError::Expired)
    );
}

#[test]
fn the_issuer_and_the_audience_are_the_ones_the_agent_is_configured_with() {
    let wrong_issuer = Expect {
        issuer: "https://elsewhere.example.test",
        audience: AUD,
    };
    assert_eq!(
        verify(&keys(), TOKEN_MAIN, wrong_issuer, now()),
        Err(AssertionError::Issuer)
    );
    // another agent's card URL: an assertion is for one audience
    let wrong_audience = Expect {
        issuer: ISS,
        audience: "https://reviewer.example.test/.well-known/agent-card.json",
    };
    assert_eq!(
        verify(&keys(), TOKEN_MAIN, wrong_audience, now()),
        Err(AssertionError::Audience)
    );
}

#[test]
fn a_header_a_forger_could_write_is_refused_by_the_header_alone() {
    // `claims` are good and the key is the real one: only the header differs
    for header in [
        r#"{"alg":"none","typ":"person+jwt","kid":"k1"}"#,
        r#"{"alg":"HS256","typ":"person+jwt","kid":"k1"}"#,
        r#"{"alg":"ES256","typ":"person+jwt","kid":"k1"}"#,
        r#"{"alg":"EdDSA","typ":"JWT","kid":"k1"}"#,
        r#"{"alg":"EdDSA","typ":"thread-tools+jwt","kid":"k1"}"#,
        r#"{"alg":"EdDSA","typ":"person+jwt"}"#,
        r#"{"alg":"EdDSA","typ":"person+jwt","kid":"k1","jku":"https://evil.example.test/keys"}"#,
        r#"{"alg":"EdDSA","typ":"person+jwt","kid":"k1","crit":["x"]}"#,
        r#"["EdDSA"]"#,
        "not json",
    ] {
        let token = forged(header, CLAIMS_MAIN, &SEED1);
        assert_eq!(
            verify(&keys(), &token, expect(), now()),
            Err(AssertionError::Header),
            "{header}"
        );
    }
}

#[test]
fn a_key_that_is_not_in_the_set_and_a_signature_by_another_key_are_refused() {
    let unknown = r#"{"alg":"EdDSA","typ":"person+jwt","kid":"k9"}"#;
    assert_eq!(
        verify(
            &keys(),
            &forged(unknown, CLAIMS_MAIN, &SEED1),
            expect(),
            now()
        ),
        Err(AssertionError::UnknownKey)
    );
    // the header names k1 and k2's seed signs: a forger without the key
    assert_eq!(
        verify(
            &keys(),
            &forged(GOOD_HEADER, CLAIMS_MAIN, &[7; 32]),
            expect(),
            now()
        ),
        Err(AssertionError::Signature)
    );
    // one byte of the claims changed after signing
    let mut parts: Vec<String> = TOKEN_MAIN.split('.').map(str::to_owned).collect();
    parts[1] = b64(CLAIMS_MAIN.replace("msg-0001", "msg-0002").as_bytes());
    assert_eq!(
        verify(&keys(), &parts.join("."), expect(), now()),
        Err(AssertionError::Signature)
    );
}

#[test]
fn claims_that_disagree_or_carry_another_member_are_refused_even_when_signed() {
    let with = |patch: &dyn Fn(String) -> String| {
        forged(GOOD_HEADER, &patch(CLAIMS_MAIN.to_owned()), &SEED1)
    };
    for claims in [
        // another member
        with(&|c| c.replace("\"depth\":0", "\"depth\":0,\"email\":\"ada@example.test\"")),
        // a member missing
        with(&|c| c.replace("\"depth\":0,", "")),
        // `main` at a depth
        with(&|c| c.replace("\"depth\":0", "\"depth\":1")),
        // job 0
        with(&|c| c.replace("\"job\":3", "\"job\":0")),
        // an empty jti
        with(&|c| c.replace("msg-0001", "")),
        // a role, a use of the memory or a member of the project that the contract does not know
        with(&|c| {
            project(
                &c,
                r#"{"id":"0b8f1c52-6d0e-4b7a-9f43-2c5d7e8a9b10","role":"guest"}"#,
            )
        }),
        with(&|c| {
            project(
                &c,
                r#"{"id":"0b8f1c52-6d0e-4b7a-9f43-2c5d7e8a9b10","role":"owner","memory":"all"}"#,
            )
        }),
        with(&|c| {
            project(
                &c,
                r#"{"id":"0b8f1c52-6d0e-4b7a-9f43-2c5d7e8a9b10","role":"owner","name":"x"}"#,
            )
        }),
        with(&|c| project(&c, r#"{"id":"","role":"owner"}"#)),
        // exp before iat
        with(&|c| c.replace("1800000300", "1799999999")),
        // a link of an unknown state
        with(&|c| {
            c.replace(
                "\"exp\":1800000300",
                "\"exp\":1800000300,\"links\":{\"github\":{\"state\":\"x\"}}",
            )
        }),
        // a link of another provider
        with(&|c| {
            c.replace(
                "\"exp\":1800000300",
                "\"exp\":1800000300,\"links\":{\"gitlab\":{\"state\":\"needs_relink\"}}",
            )
        }),
    ] {
        assert_eq!(
            verify(&keys(), &claims, expect(), now()),
            Err(AssertionError::Claims),
            "{claims}"
        );
    }
}

#[test]
fn what_is_not_three_segments_of_strict_base64url_is_malformed() {
    let good = TOKEN_MAIN;
    let padded = format!("{good}=");
    let long = format!("{good}{}", "A".repeat(5000));
    for token in [
        "",
        "a",
        "a.b",
        "a.b.c.d",
        &format!("{good}.x"),
        &padded,
        &long,
        // standard-alphabet characters are not base64url
        &good.replace('-', "+"),
        &good.replacen('.', " .", 1),
    ] {
        let verdict = verify(&keys(), token, expect(), now());
        assert!(
            matches!(
                verdict,
                Err(AssertionError::Malformed | AssertionError::Header | AssertionError::Signature)
            ),
            "{token}: {verdict:?}"
        );
    }
    assert_eq!(
        verify(&keys(), "a.b.c.d", expect(), now()),
        Err(AssertionError::Malformed)
    );
    assert_eq!(
        verify(&keys(), &long, expect(), now()),
        Err(AssertionError::Malformed)
    );
}

#[test]
fn a_jwks_keeps_only_ed25519_keys_and_fails_closed_without_one() {
    let mixed = format!(
        r#"{{"keys":[{{"kty":"RSA","kid":"r","n":"AQAB","e":"AQAB"}},{{"kty":"oct","kid":"h","k":"AAAA"}},{{"kty":"OKP","crv":"X25519","kid":"x","x":"{x}"}},{{"kty":"OKP","crv":"Ed25519","kid":"k1","alg":"HS256","x":"{x}"}},{{"kty":"OKP","crv":"Ed25519","kid":"k1","x":"{x}"}}]}}"#,
        x = "A6EHv_POEL4dcN0Y50vAmWfk1jCbpQ1fHdyGZBJVMbg"
    );
    let set = PublicKeys::from_jwks(&mixed).unwrap();
    assert_eq!(set.kids().collect::<Vec<_>>(), ["k1"]);
    verify(&set, TOKEN_MAIN, expect(), now()).unwrap();
    for bad in [
        r#"{"keys":[]}"#,
        r#"{"keys":[{"kty":"RSA","kid":"r"}]}"#,
        r#"{"keys":[{"kty":"OKP","crv":"Ed25519","kid":"k1","x":"short"}]}"#,
    ] {
        assert_eq!(PublicKeys::from_jwks(bad), Err(JwksError::NoKey), "{bad}");
    }
    for bad in ["", "[]", r#"{"keys":3}"#, "{"] {
        assert_eq!(
            PublicKeys::from_jwks(bad),
            Err(JwksError::Malformed),
            "{bad}"
        );
    }
}

#[test]
fn a_key_a_subject_key_and_an_issuer_are_checked_when_they_are_built() {
    assert_eq!(
        SigningKey::from_seed("", &SEED1).unwrap_err(),
        KeyError::BadKid
    );
    assert_eq!(
        SigningKey::from_seed("has space", &SEED1).unwrap_err(),
        KeyError::BadKid
    );
    assert_eq!(
        SigningKey::from_pkcs8_pem("k", "not a pem").unwrap_err(),
        KeyError::NotPem
    );
    assert_eq!(
        SigningKey::from_pkcs8_pem(
            "k",
            "-----BEGIN PRIVATE KEY-----\n!!!\n-----END PRIVATE KEY-----"
        )
        .unwrap_err(),
        KeyError::NotBase64
    );
    assert_eq!(
        SigningKey::from_pkcs8_pem(
            "k",
            "-----BEGIN PRIVATE KEY-----\nAAAA\n-----END PRIVATE KEY-----"
        )
        .unwrap_err(),
        KeyError::NotEd25519
    );
    assert!(matches!(
        IdentityKeys::new(
            SigningKey::from_seed("k1", &SEED1).unwrap(),
            vec![SigningKey::from_seed("k1", &SEED2).unwrap()]
        ),
        Err(KeyError::DuplicateKid)
    ));
    assert!(matches!(
        SubjectKey::new(SecretString::from("short")),
        Err(KeyError::SubjectKeyTooShort)
    ));
    let keys =
        || IdentityKeys::new(SigningKey::from_seed("k1", &SEED1).unwrap(), Vec::new()).unwrap();
    for bad in [
        "orchestrator",
        "ftp://o.example.test",
        "https://o.example.test/",
        "https://u:p@o.example.test",
        "https://o.example.test?x=1",
        "https://o.example.test#f",
    ] {
        assert!(
            IdentityIssuer::new(keys(), subject_key(), bad, Duration::from_secs(300)).is_err(),
            "{bad}"
        );
    }
    for secs in [59, 3601] {
        assert!(
            IdentityIssuer::new(keys(), subject_key(), ISS, Duration::from_secs(secs)).is_err()
        );
    }
    assert!(
        IdentityIssuer::new(keys(), subject_key(), ISS, Duration::from_millis(60_500)).is_err()
    );
    IdentityIssuer::new(
        keys(),
        subject_key(),
        "http://orch:8080/base",
        Duration::from_secs(60),
    )
    .unwrap();
}

#[test]
fn a_grant_whose_fields_disagree_is_never_minted() {
    let mut grant = grant_main();
    grant.depth = 2;
    assert!(
        issuer()
            .assertion(&grant, AUD, "msg-0001", false, now())
            .is_err()
    );
    // a jti or an audience past the bound
    assert!(
        issuer()
            .assertion(&grant_main(), AUD, &"x".repeat(600), false, now())
            .is_err()
    );
}

#[test]
fn nothing_secret_shows_in_a_debug() {
    let issuer = issuer();
    let minted = issuer
        .assertion(&grant_main(), AUD, "msg-0001", false, now())
        .unwrap();
    for shown in [
        format!("{issuer:?}"),
        format!("{minted:?}"),
        format!("{:?}", subject_key()),
        format!("{:?}", SigningKey::from_seed("k1", &SEED1).unwrap()),
    ] {
        assert!(!shown.contains(SUBJECT_KEY), "{shown}");
        assert!(!shown.contains(TOKEN_MAIN), "{shown}");
    }
    assert!(format!("{minted:?}").contains("[redacted]"));
}

mod renewal {
    use jiff::Timestamp;
    use orch_core::Caller;
    use orch_identity::{IdentityIssuer, IdentityKeys, RenewalClaims, SigningKey, SubjectKey, TYP};
    use secrecy::{ExposeSecret, SecretString};
    use std::time::Duration;

    const ISS: &str = "http://orchestrator.test:8080";

    fn issuer(seed: u8) -> IdentityIssuer {
        let keys =
            IdentityKeys::new(SigningKey::from_seed("k1", &[seed; 32]).unwrap(), vec![]).unwrap();
        let subject = SubjectKey::new(SecretString::from(
            "test-only-subject-key-0123456789abcdef0123".to_owned(),
        ))
        .unwrap();
        IdentityIssuer::new(keys, subject, ISS, Duration::from_secs(300)).unwrap()
    }

    fn claims() -> RenewalClaims {
        RenewalClaims {
            iss: ISS.to_owned(),
            sub: "pseudonym".to_owned(),
            thr: "thread".to_owned(),
            job: 1,
            caller: Caller::Main,
            depth: 0,
            ori: 1000,
            iat: 1000,
            exp: 1600,
        }
    }

    fn at(s: i64) -> Timestamp {
        Timestamp::from_second(s).unwrap()
    }

    #[test]
    fn a_handle_reads_back_until_the_second_its_lease_ends() {
        let issuer = issuer(1);
        let token = issuer.renewal(&claims()).unwrap();
        assert_eq!(
            issuer
                .verify_renewal(token.expose_secret(), at(1599))
                .unwrap(),
            claims()
        );
        assert!(
            issuer
                .verify_renewal(token.expose_secret(), at(1600))
                .is_err()
        );
        // not before it was made, beyond the skew
        assert!(
            issuer
                .verify_renewal(token.expose_secret(), at(900))
                .is_err()
        );
    }

    #[test]
    fn another_key_a_changed_byte_or_a_claim_that_disagrees_is_refused() {
        let token = issuer(1).renewal(&claims()).unwrap();
        assert!(
            issuer(2)
                .verify_renewal(token.expose_secret(), at(1100))
                .is_err()
        );
        let mut bytes = token.expose_secret().to_owned().into_bytes();
        let last = bytes.len() - 3;
        bytes[last] = if bytes[last] == b'A' { b'B' } else { b'A' };
        let changed = String::from_utf8(bytes).unwrap();
        assert!(issuer(1).verify_renewal(&changed, at(1100)).is_err());
        let mut bad = claims();
        bad.exp = bad.iat - 1;
        assert!(issuer(1).renewal(&bad).is_err());
        let mut other_issuer = claims();
        other_issuer.iss = "http://elsewhere.test".to_owned();
        let token = issuer(1).renewal(&other_issuer).unwrap();
        assert!(
            issuer(1)
                .verify_renewal(token.expose_secret(), at(1100))
                .is_err()
        );
    }

    #[test]
    fn a_handle_is_not_an_assertion_and_an_assertion_is_not_a_handle() {
        let issuer = issuer(1);
        let token = issuer.renewal(&claims()).unwrap();
        assert!(issuer.verify_own(token.expose_secret(), at(1100)).is_err());
        let header = token.expose_secret().split('.').next().unwrap();
        let header = String::from_utf8(
            base64::Engine::decode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, header)
                .unwrap(),
        )
        .unwrap();
        assert!(header.contains("lease-renewal+jwt") && !header.contains(TYP));
    }
}
