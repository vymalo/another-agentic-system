#![doc = include_str!("../README.md")]

mod assertion;
mod issuer;
mod keys;
mod renewal;

pub use assertion::{
    Assertion, AssertionError, Claims, Expect, GithubLink, Links, MAX_ASSERTION_BYTES,
    MAX_CLAIM_BYTES, MintError, SKEW_SECS, TYP, mint, verify, verify_as_issuer,
};
pub use issuer::{
    DEFAULT_TTL_SECS, IdentityIssuer, IssuerError, JWKS_PATH, MAX_TTL_SECS, MIN_TTL_SECS,
};
pub use keys::{
    IdentityKeys, JwksError, KeyError, MAX_KID_CHARS, MIN_SUBJECT_KEY_BYTES, PublicKeys,
    SUBJECT_DOMAIN, SigningKey, SubjectKey,
};
pub use renewal::{RENEWAL_TYP, RenewalClaims, mint_renewal, verify_renewal};
