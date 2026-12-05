//! Who is calling a procedure.
//!
//! The identity layer (`auth::require_identity` of `orch-api`) has already authenticated the
//! request and put the [`Principal`] in its extensions. [`ChatAuth`] reads it from there and hands
//! it on in the [`CratestackContext`]: as the one `id` claim the schema's `auth Caller` names (the
//! owner key, which `@allow(auth() != null)` tests), and whole, as JSON text, in the extension
//! [`PRINCIPAL_KEY`], from which a procedure rebuilds it for the handlers. [`PublicAuth`] is nobody.

use cratestack::{AuthProvider, CratestackContext, CratestackError, RequestContext, Value};
use orch_ports::Principal;

use crate::error::internal;

/// The extension of the context that holds the caller's [`Principal`] as JSON text.
pub const PRINCIPAL_KEY: &str = "orch.principal";

/// The context of an authenticated caller.
///
/// # Errors
///
/// An internal error when the principal cannot be written as JSON, which it always can.
pub fn context_of(principal: &Principal) -> Result<CratestackContext, CratestackError> {
    let text = serde_json::to_string(principal).map_err(|e| internal(e.to_string()))?;
    let mut ctx = CratestackContext::authenticated([(
        "id".to_owned(),
        Value::String(principal.user.as_str().to_owned()),
    )]);
    ctx.extensions
        .insert(PRINCIPAL_KEY.to_owned(), Value::String(text));
    Ok(ctx)
}

/// The caller of a context [`context_of`] made.
///
/// # Errors
///
/// Unauthorized when the context carries no principal: nothing authenticated the call.
pub fn principal_of(ctx: &CratestackContext) -> Result<Principal, CratestackError> {
    let Some(Value::String(text)) = ctx.extensions.get(PRINCIPAL_KEY) else {
        return Err(CratestackError::Unauthorized("sign in".to_owned()));
    };
    serde_json::from_str(text).map_err(|e| internal(format!("the caller is unreadable: {e}")))
}

/// Reads the caller from the request's extensions, where the identity layer put it. A request with
/// none is `Unauthorized`: the router was mounted without the layer, and it fails closed.
#[derive(Debug, Clone, Copy, Default)]
pub struct ChatAuth;

impl AuthProvider for ChatAuth {
    type Error = CratestackError;

    async fn authenticate(
        &self,
        request: &RequestContext<'_>,
    ) -> Result<CratestackContext, Self::Error> {
        let principal = request
            .extensions
            .get::<Principal>()
            .ok_or_else(|| CratestackError::Unauthorized("sign in".to_owned()))?;
        context_of(principal)
    }
}

/// Nobody: the operations of the public schema take no identity, and never read a credential.
#[derive(Debug, Clone, Copy, Default)]
pub struct PublicAuth;

impl AuthProvider for PublicAuth {
    type Error = CratestackError;

    async fn authenticate(
        &self,
        _request: &RequestContext<'_>,
    ) -> Result<CratestackContext, Self::Error> {
        Ok(CratestackContext::anonymous())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use orch_core::UserId;

    #[test]
    fn a_principal_goes_through_the_context_and_back() {
        let mut principal = Principal::of(UserId::new("ada@example.org"));
        principal.name = Some("Ada".to_owned());
        let ctx = context_of(&principal).unwrap();
        assert!(ctx.is_authenticated());
        assert_eq!(principal_of(&ctx).unwrap(), principal);
    }

    #[test]
    fn a_context_with_no_principal_is_unauthorized() {
        let error = principal_of(&CratestackContext::anonymous()).unwrap_err();
        assert_eq!(error.code(), "UNAUTHORIZED");
    }
}
