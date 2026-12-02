//! [`Authenticator`] over the identity the edge in front of the orchestrator stamps on a request it
//! verified (ADR 0119): `x-edge-verified: 1`, `x-edge-sub`, `x-account-id`, `x-edge-device` and
//! `x-edge-kind`. `auth.mode: edge`, and `jwt_or_edge` for a deployment whose other callers still
//! send tokens.
//!
//! **A stamp is a header, and anyone who can reach the listener can write one.** This authenticator
//! trusts it only when the TCP peer is inside a range it was built with (`auth.edge.trustedPeers`),
//! which is never public address space ([`Cidr::parse`]). It has no mode in which the peer is not
//! asked, and it fails closed:
//!
//! - no stamp at all, a stamp from another peer, an unknown peer: [`AuthError::Invalid`];
//! - `x-edge-verified` other than `1`, a missing, blank or oversized `x-edge-sub`, one with a control
//!   character, an `x-account-id` that is not the same value: [`AuthError::Invalid`].
//!
//! The [`Principal`] is the person at the identity provider: `user` is the subject as
//! [`UserId::new`] reads it (what `auth.jwt.userClaim: sub` makes of the token's), `subject` is the
//! subject as it is, `client_id` is the stamp's kind, and `roles` are the ones of `x-edge-roles` when
//! the edge stamps it (it does not yet), else empty, so the deployment's `auth.defaultRole` applies. It never runs out; the lifetime of a stream bounds it.

mod cidr;

use std::sync::Arc;

use orch_core::UserId;
use orch_ports::{AuthError, Authenticator, Credentials, EdgeCredentials, Principal, Role};

pub use cidr::{Cidr, CidrError};

/// The longest subject taken: the identity provider's `sub` is at most 255 bytes (OIDC Core 2.).
const MAX_SUB_BYTES: usize = 255;
/// The longest client kind taken.
const MAX_KIND_BYTES: usize = 64;

/// The edge-stamp authenticator.
#[derive(Debug, Clone)]
pub struct EdgeAuth {
    trusted: Arc<[Cidr]>,
}

impl EdgeAuth {
    /// Trusts a stamp from a peer in `trusted`. An empty list trusts nobody, so nothing is let in.
    pub fn new(trusted: impl IntoIterator<Item = Cidr>) -> Self {
        EdgeAuth {
            trusted: trusted.into_iter().collect(),
        }
    }

    /// The ranges a stamp is trusted from.
    pub fn trusted_peers(&self) -> &[Cidr] {
        &self.trusted
    }
}

/// A value of the stamp that is text of a closed shape: not blank, no control character (Unicode Cc)
/// and at most `max` bytes. The subject is written to logs, headers and rows.
fn clean(value: &str, max: usize) -> Option<&str> {
    let trimmed = value.trim();
    (!trimmed.is_empty() && value.len() <= max && !value.chars().any(char::is_control))
        .then_some(trimmed)
}

/// The most roles a stamp may name, and the longest name.
const MAX_ROLES: usize = 16;
const MAX_ROLE_BYTES: usize = 64;

/// `x-edge-roles`: names separated by commas, each of letters, digits, `.`, `_`, `:`, `-` and `/`,
/// none empty, at most 16. `None` for a value that is not that, so that it is refused and never
/// read as fewer roles than the edge said.
fn roles(value: &str) -> Option<Vec<Role>> {
    let names: Vec<&str> = value.split(',').map(str::trim).collect();
    let fit = |n: &&str| {
        !n.is_empty()
            && n.len() <= MAX_ROLE_BYTES
            && n.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b':' | b'-' | b'/'))
    };
    (names.len() <= MAX_ROLES && names.iter().all(fit))
        .then(|| names.into_iter().map(Role::new).collect())
}

/// The kind of client: letters, digits, `.`, `_` and `-`, so that it is a fit key for
/// `auth.signingClients` and nothing else.
fn kind(value: Option<&str>) -> Option<&str> {
    value.filter(|k| {
        !k.is_empty()
            && k.len() <= MAX_KIND_BYTES
            && k.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    })
}

fn check(stamp: &EdgeCredentials<'_>, trusted: &[Cidr]) -> Result<Principal, AuthError> {
    if !stamp.is_stamped() {
        return Err(AuthError::invalid_edge(
            "the request carries no edge identity",
        ));
    }
    let peer = stamp
        .peer
        .ok_or_else(|| AuthError::invalid_edge("the peer of the request is not known"))?;
    if !trusted.iter().any(|net| net.contains(peer)) {
        return Err(AuthError::invalid_edge(
            "the request does not come from the edge",
        ));
    }
    if stamp.verified != Some("1") {
        return Err(AuthError::invalid_edge(
            "the edge did not verify the request",
        ));
    }
    let sub = stamp
        .sub
        .and_then(|sub| clean(sub, MAX_SUB_BYTES))
        .ok_or_else(|| AuthError::invalid_edge("the edge identity names no usable subject"))?;
    if let Some(account) = stamp.account_id
        && account.trim() != sub
    {
        return Err(AuthError::invalid_edge(
            "the edge identity names two different subjects",
        ));
    }
    // Roles the edge stamped, when it does; none otherwise, and the deployment's `auth.defaultRole`
    // applies. A stamp is never read as more than it says: a roles header that is malformed is a 401.
    let roles = match stamp.roles {
        None => Vec::new(),
        Some(value) => roles(value).ok_or_else(|| {
            AuthError::invalid_edge("the edge identity names roles that cannot be read")
        })?,
    };
    Ok(Principal {
        roles: roles.into_iter().collect(),
        subject: Some(sub.to_owned()),
        // A key whose kind the stamp does not say is a signing client's (ADR 0087, decision 1: fail
        // closed, as for a token with no client): `Some("")`, never `None`.
        client_id: Some(kind(stamp.kind).unwrap_or("").to_owned()),
        ..Principal::of(UserId::new(sub))
    })
}

impl Authenticator for EdgeAuth {
    async fn authenticate(&self, credentials: &Credentials<'_>) -> Result<Principal, AuthError> {
        check(&credentials.edge, &self.trusted)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::net::IpAddr;

    use super::*;

    const EDGE: &str = "10.42.3.4";

    fn auth() -> EdgeAuth {
        EdgeAuth::new([Cidr::parse("10.42.0.0/16").unwrap()])
    }

    fn stamp<'a>(peer: &str, sub: &'a str) -> EdgeCredentials<'a> {
        EdgeCredentials {
            peer: Some(peer.parse::<IpAddr>().unwrap()),
            verified: Some("1"),
            sub: Some(sub),
            account_id: Some(sub),
            device: Some("dev-1"),
            kind: Some("phone"),
            roles: None,
        }
    }

    async fn run(edge: EdgeCredentials<'_>) -> Result<Principal, AuthError> {
        auth()
            .authenticate(&Credentials {
                edge,
                ..Credentials::default()
            })
            .await
    }

    #[tokio::test]
    async fn a_stamp_from_the_edge_is_the_person() {
        let principal = run(stamp(EDGE, " 4F2A-Sub ")).await.unwrap();
        assert_eq!(principal.user.as_str(), "4f2a-sub");
        assert_eq!(principal.subject.as_deref(), Some("4F2A-Sub"));
        assert_eq!(principal.client_id.as_deref(), Some("phone"));
        assert!(
            principal.roles.is_empty(),
            "the deployment's default role applies"
        );
        assert!(principal.email.is_none() && principal.expires_at.is_none());
    }

    #[tokio::test]
    async fn nothing_is_let_in_on_a_stamp_that_is_missing_or_from_anyone_else() {
        let nothing = EdgeCredentials {
            peer: Some(EDGE.parse().unwrap()),
            ..EdgeCredentials::default()
        };
        assert!(matches!(run(nothing).await, Err(AuthError::Invalid { .. })));
        // the same stamp from a peer outside the ranges, and from an unknown peer
        for peer in ["10.43.0.1", "8.8.8.8", "127.0.0.1", "fd00::1"] {
            assert!(
                matches!(
                    run(stamp(peer, "sub")).await,
                    Err(AuthError::Invalid { .. })
                ),
                "{peer}"
            );
        }
        let unknown = EdgeCredentials {
            peer: None,
            ..stamp(EDGE, "sub")
        };
        assert!(matches!(run(unknown).await, Err(AuthError::Invalid { .. })));
        // and an authenticator that trusts no range trusts nobody
        let nobody = EdgeAuth::new([]);
        let credentials = Credentials {
            edge: stamp(EDGE, "sub"),
            ..Credentials::default()
        };
        assert!(nobody.authenticate(&credentials).await.is_err());
    }

    #[tokio::test]
    async fn a_stamp_that_is_not_whole_is_refused() {
        let bad: Vec<EdgeCredentials<'_>> = vec![
            EdgeCredentials {
                verified: None,
                ..stamp(EDGE, "s")
            },
            EdgeCredentials {
                verified: Some("0"),
                ..stamp(EDGE, "s")
            },
            EdgeCredentials {
                verified: Some("true"),
                ..stamp(EDGE, "s")
            },
            EdgeCredentials {
                verified: Some(""),
                ..stamp(EDGE, "s")
            },
            EdgeCredentials {
                sub: None,
                ..stamp(EDGE, "s")
            },
            EdgeCredentials {
                sub: Some("  "),
                ..stamp(EDGE, "s")
            },
            EdgeCredentials {
                sub: Some(""),
                ..stamp(EDGE, "s")
            },
            EdgeCredentials {
                sub: Some("a\nb"),
                account_id: Some("a\nb"),
                ..stamp(EDGE, "s")
            },
            EdgeCredentials {
                account_id: Some("other"),
                ..stamp(EDGE, "s")
            },
        ];
        for stamp in bad {
            assert!(
                matches!(run(stamp).await, Err(AuthError::Invalid { .. })),
                "{stamp:?}"
            );
        }
        let long = "a".repeat(256);
        let too_long = EdgeCredentials {
            sub: Some(&long),
            account_id: Some(&long),
            ..stamp(EDGE, "s")
        };
        assert!(run(too_long).await.is_err(), "a subject over 255 bytes");
        let ok = "a".repeat(255);
        let longest = EdgeCredentials {
            sub: Some(&ok),
            account_id: Some(&ok),
            ..stamp(EDGE, "s")
        };
        assert!(run(longest).await.is_ok());
    }

    #[tokio::test]
    async fn roles_are_the_ones_the_edge_stamped_and_none_when_it_stamps_none() {
        let with = |roles: Option<&'static str>| EdgeCredentials {
            roles,
            ..stamp(EDGE, "s")
        };
        let names = |p: Principal| {
            p.roles
                .iter()
                .map(|r| r.as_str().to_owned())
                .collect::<Vec<_>>()
        };
        assert!(names(run(with(None)).await.unwrap()).is_empty());
        assert_eq!(
            names(run(with(Some("user, orchestrator"))).await.unwrap()),
            ["orchestrator", "user"]
        );
        // a header that cannot be read in full is refused, never read as fewer roles
        let too_many = (0..17)
            .map(|i| format!("r{i}"))
            .collect::<Vec<_>>()
            .join(",");
        let too_many: &'static str = Box::leak(too_many.into_boxed_str());
        for bad in ["", "a,,b", "a b", "a\nb", ",", "ünï", too_many] {
            assert!(
                matches!(run(with(Some(bad))).await, Err(AuthError::Invalid { .. })),
                "{bad:?}"
            );
        }
    }

    #[tokio::test]
    async fn a_kind_the_stamp_does_not_say_is_the_no_client_sentinel() {
        for kind in [None, Some(""), Some("a b"), Some("ph\none")] {
            let principal = run(EdgeCredentials {
                kind,
                ..stamp(EDGE, "s")
            })
            .await
            .unwrap();
            assert_eq!(principal.client_id.as_deref(), Some(""), "{kind:?}");
        }
        // no account id is not a refusal: the edge stamps it, but the subject is what counts
        let principal = run(EdgeCredentials {
            account_id: None,
            ..stamp(EDGE, "s")
        })
        .await
        .unwrap();
        assert_eq!(principal.user.as_str(), "s");
    }

    #[test]
    fn it_reads_no_bearer_and_wants_none() {
        let auth = auth();
        assert!(!auth.accepts_bearer() && !auth.accepts_dpop());
    }
}
