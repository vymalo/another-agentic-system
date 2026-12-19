//! A person's own model key: the pure rules (a decision of the platform, with its amendment on chats).
//!
//! A person may keep a key of a model provider (OpenAI, Anthropic, ...) with the deployment. The key is written
//! once and never read back: no call answers it. The model gateway is the one reader; it puts the key on the
//! call to the provider, for the person's own Kombis and own chats, and for no one else. A call on the person's
//! own key costs no money: the gateway meters tokens and the orchestrator prices the line at zero.
//!
//! Nothing here holds a key: [`check_key_shape`] looks at a key and keeps no part of it, and its error holds
//! none.

use std::collections::BTreeSet;

use crate::pricing::{LinePrice, Micros};
use crate::usage_record::UsageMonthTotals;

/// The prefix of the id of a model that is unlocked by a person's own key: `own/{provider}/{model}`.
pub const OWN_MODEL_PREFIX: &str = "own/";

/// The fewest bytes of a key.
pub const MIN_KEY_BYTES: usize = 8;
/// The most bytes of a key.
pub const MAX_KEY_BYTES: usize = 512;
/// The most tokens a daily cap may name: the largest count a JSON number holds exactly.
pub const MAX_DAILY_CAP_TOKENS: u64 = (1 << 53) - 1;
/// The most bytes of a provider's name.
pub const MAX_PROVIDER_BYTES: usize = 32;

/// A key is not 8 to 512 printable ASCII characters with no space. It says nothing of the key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a model key is 8 to 512 printable characters with no space")]
pub struct KeyShapeError;

/// Checks the shape of a key: 8 to 512 printable ASCII characters, no space. Keeps nothing of `key`.
///
/// # Errors
/// [`KeyShapeError`], which holds no part of the key.
pub fn check_key_shape(key: &str) -> Result<(), KeyShapeError> {
    let sound = (MIN_KEY_BYTES..=MAX_KEY_BYTES).contains(&key.len())
        && key.bytes().all(|b| b.is_ascii_graphic());
    if sound { Ok(()) } else { Err(KeyShapeError) }
}

/// A provider's name is not 1 to 32 characters of `a-z`, `0-9` and `-`, opening and closing with a letter or a
/// digit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a provider is 1 to 32 characters of a-z, 0-9 and '-'")]
pub struct ProviderError;

/// The name of a model provider of the deployment's closed list (`openai`, `anthropic`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProviderId(String);

impl ProviderId {
    /// The provider `name`, when it is well formed.
    ///
    /// # Errors
    /// [`ProviderError`].
    pub fn parse(name: &str) -> Result<ProviderId, ProviderError> {
        let edge = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit();
        let bytes = name.as_bytes();
        let sound = !bytes.is_empty()
            && bytes.len() <= MAX_PROVIDER_BYTES
            && bytes.iter().all(|&b| edge(b) || b == b'-')
            && edge(bytes[0])
            && edge(bytes[bytes.len() - 1]);
        if sound {
            Ok(ProviderId(name.to_owned()))
        } else {
            Err(ProviderError)
        }
    }

    /// The name.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for ProviderId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// The id of `model` of `provider`, unlocked by the person's own key: `own/{provider}/{model}`.
pub fn own_model_id(provider: &str, model: &str) -> String {
    format!("{OWN_MODEL_PREFIX}{provider}/{model}")
}

/// The provider and the model of an own model id; `None` for any other id. The model may hold slashes.
pub fn parse_own_model(id: &str) -> Option<(&str, &str)> {
    let rest = id.strip_prefix(OWN_MODEL_PREFIX)?;
    let (provider, model) = rest.split_once('/')?;
    (ProviderId::parse(provider).is_ok() && !model.is_empty()).then_some((provider, model))
}

/// Whether `id` is an own model id.
pub fn is_own_model(id: &str) -> bool {
    id.starts_with(OWN_MODEL_PREFIX)
}

/// A daily cap is not between 1 and [`MAX_DAILY_CAP_TOKENS`] tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a daily cap is a count of tokens above zero")]
pub struct CapError;

/// Checks a daily token cap: `None` is no cap (the default), else between 1 and [`MAX_DAILY_CAP_TOKENS`].
///
/// # Errors
/// [`CapError`].
pub fn check_daily_cap(cap: Option<u64>) -> Result<Option<u64>, CapError> {
    match cap {
        Some(0) => Err(CapError),
        Some(n) if n > MAX_DAILY_CAP_TOKENS => Err(CapError),
        other => Ok(other),
    }
}

/// Where a person's key is. A key that is being checked is not listed: the check ends before the call answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModelKeyState {
    /// The gateway checked it and serves it.
    Ready,
    /// The provider answered 401 to a call on it: the person sees "Your key stopped working".
    Refused,
}

impl ModelKeyState {
    /// The wire spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            ModelKeyState::Ready => "ready",
            ModelKeyState::Refused => "refused",
        }
    }

    /// The state spelled `text`.
    pub fn parse(text: &str) -> Option<ModelKeyState> {
        match text {
            "ready" => Some(ModelKeyState::Ready),
            "refused" => Some(ModelKeyState::Refused),
            _ => None,
        }
    }
}

/// The price of a line the gateway served on the person's own key: nothing, and not "unpriced" (the person pays the
/// provider).
pub(crate) fn own_line_price() -> LinePrice {
    LinePrice::Priced(Micros::ZERO)
}

/// Whether the line of `model` is one the gateway served on the person's key: an own model id **and** a fact the
/// gateway gave (`served`). The model string alone comes from the agent's own usage events and proves nothing.
pub(crate) fn is_served_on_own_key(model: &str, served: &BTreeSet<String>) -> bool {
    is_own_model(model) && served.contains(model)
}

/// The tokens of `totals` that count against the person's allowance on the platform: every line except the lines
/// the gateway **served on the person's own key** (`served`, the own model ids its own meter reports), which the
/// person pays the provider for. A line an agent labels `own/...` with no such fact counts as platform usage.
pub fn platform_tokens(totals: &UsageMonthTotals, served: &BTreeSet<String>) -> u64 {
    totals
        .models
        .iter()
        .filter(|line| !is_served_on_own_key(&line.model, served))
        .fold(0_u64, |sum, line| {
            sum.saturating_add(line.tokens.total_tokens)
        })
}
