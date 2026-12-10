//! Properties of the assertion: what is minted reads back, and nothing else does.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::time::Duration;

use jiff::Timestamp;
use orch_core::{AgentId, IdentityGrant, LinkClaim, ThreadId, UserId};
use orch_identity::{
    AssertionError, Expect, IdentityIssuer, IdentityKeys, PublicKeys, SigningKey, SubjectKey,
    verify,
};
use proptest::prelude::*;
use secrecy::SecretString;

const ISS: &str = "https://orchestrator.example.test";
const AUD: &str = "https://coder.example.test/card";

fn issuer(seed: u8) -> IdentityIssuer {
    let keys = IdentityKeys::new(
        SigningKey::from_seed("k1", &[seed; 32]).unwrap(),
        Vec::new(),
    )
    .unwrap();
    let subject =
        SubjectKey::new(SecretString::from("test-only-subject-key-0123456789abcdef")).unwrap();
    IdentityIssuer::new(keys, subject, ISS, Duration::from_secs(300)).unwrap()
}

fn expect() -> Expect<'static> {
    Expect {
        issuer: ISS,
        audience: AUD,
    }
}

proptest! {
    #[test]
    fn what_is_minted_reads_back(
        job in 1u32..1000,
        ask in 1u32..50,
        id in any::<u64>(),
        login in "[A-Za-z0-9-]{1,39}",
        jti in "[ -~]{1,100}",
        asked in any::<bool>(),
    ) {
        let owner = UserId::new("ada@example.test");
        let thread = ThreadId(uuid::Uuid::from_u128(u128::from(job)));
        let grant = if asked {
            IdentityGrant::ask(thread, job, AgentId::new("coder"), owner, ask, 1)
        } else {
            IdentityGrant::main(thread, job, AgentId::new("coder"), owner)
        }
        .with_github(Some(LinkClaim::Linked { id, login }));
        let issuer = issuer(1);
        let now = Timestamp::from_second(1_800_000_000).unwrap();
        let minted = issuer.assertion(&grant, AUD, &jti, true, now).unwrap();
        let keys = PublicKeys::from_jwks(&issuer.jwks_json()).unwrap();
        let claims = verify(&keys, minted.expose(), expect(), now).unwrap();
        prop_assert_eq!(claims.jti, jti);
        prop_assert_eq!(claims.job, job);
        prop_assert_eq!(claims.thr, thread.to_string());
        prop_assert!(claims.links.is_some());
    }

    #[test]
    fn no_one_character_change_is_accepted(position in 0usize..4096, replacement in "[A-Za-z0-9_-]") {
        let grant = IdentityGrant::main(
            ThreadId(uuid::Uuid::nil()),
            1,
            AgentId::new("coder"),
            UserId::new("ada@example.test"),
        );
        let issuer = issuer(1);
        let now = Timestamp::from_second(1_800_000_000).unwrap();
        let minted = issuer.assertion(&grant, AUD, "m", false, now).unwrap();
        let keys = PublicKeys::from_jwks(&issuer.jwks_json()).unwrap();
        let token = minted.expose();
        let position = position % token.len();
        let replacement = replacement.chars().next().unwrap();
        prop_assume!(token.chars().nth(position) != Some(replacement));
        let changed: String = token
            .chars()
            .enumerate()
            .map(|(i, c)| if i == position { replacement } else { c })
            .collect();
        prop_assert!(verify(&keys, &changed, expect(), now).is_err());
    }

    #[test]
    fn another_key_never_reads_an_assertion(other in 2u8..255) {
        let grant = IdentityGrant::main(
            ThreadId(uuid::Uuid::nil()),
            1,
            AgentId::new("coder"),
            UserId::new("ada@example.test"),
        );
        let now = Timestamp::from_second(1_800_000_000).unwrap();
        let minted = issuer(1).assertion(&grant, AUD, "m", false, now).unwrap();
        // the same `kid`, another key
        let keys = PublicKeys::from_jwks(&issuer(other).jwks_json()).unwrap();
        prop_assert_eq!(
            verify(&keys, minted.expose(), expect(), now),
            Err(AssertionError::Signature)
        );
    }

    #[test]
    fn garbage_is_refused_without_a_panic(garbage in "\\PC{0,300}") {
        let keys = PublicKeys::from_jwks(&issuer(1).jwks_json()).unwrap();
        let now = Timestamp::from_second(1_800_000_000).unwrap();
        prop_assert!(verify(&keys, &garbage, expect(), now).is_err());
    }
}
