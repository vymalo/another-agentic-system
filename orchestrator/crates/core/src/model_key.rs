//! A person's own model key: the pure rules (a decision of the platform, with its amendment on chats).
//!
//! A person may keep a key of a model provider (OpenAI, Anthropic, ...) with the deployment. The key is written
//! once and never read back: no call answers it. The model gateway is the one reader; it puts the key on the
//! call to the provider, for the person's own Kombis and own chats, and for no one else. A call on the person's
//! own key costs no money: the gateway meters tokens and the orchestrator prices the line at zero.
//!
//! Nothing here holds a key: [`check_key_shape`] looks at a key and keeps no part of it, and its error holds
//! none.

use std::collections::BTreeMap;

use crate::pricing::{LinePrice, Micros};
use crate::usage::TokenCounts;
use crate::usage_record::UsageMonthTotals;

/// The prefix of the name of a model that is unlocked by a person's own key: `own.{provider}.{slug}`. The model
/// gateway mints the name; it is a chat model id, so it holds no `/`.
pub const OWN_MODEL_PREFIX: &str = "own.";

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

/// The provider of an own model name (`own.{provider}.{slug}`); `None` for any other name. This reads the provider
/// only: the provider's own model id is never read out of a name, the gateway keeps it beside the name.
pub fn own_model_provider(name: &str) -> Option<&str> {
    let rest = name.strip_prefix(OWN_MODEL_PREFIX)?;
    let (provider, slug) = rest.split_once('.')?;
    (ProviderId::parse(provider).is_ok() && !slug.is_empty()).then_some(provider)
}

/// Whether `id` is an own model name.
pub fn is_own_model(id: &str) -> bool {
    id.starts_with(OWN_MODEL_PREFIX)
}

/// The most bytes of the provider's own id of a model.
pub const MAX_PROVIDER_MODEL_BYTES: usize = 256;
/// The most characters of the label of a model.
pub const MAX_MODEL_LABEL_CHARS: usize = 80;
/// The most models of one provider a check lists: the gateway drops the rest, and so does the orchestrator.
pub const MAX_OWN_MODELS_PER_PROVIDER: usize = 500;

/// A model an own key unlocks, as the gateway lists it: the chat name it minted, the provider's exact id of the
/// model, and a label for people. The name is kept as it came: nothing derives the provider's id from it or the
/// other way round.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct OwnModel {
    name: String,
    #[serde(alias = "id")]
    provider_model: String,
    label: String,
}

impl OwnModel {
    /// The model the gateway lists for `provider` under `name`, when it is usable: the name is a chat model id
    /// (`a-z0-9._-`, up to 64 bytes) that opens with `own.{provider}.`, and the provider's id holds no control
    /// character. A label is never a reason to lose a model: control characters leave it, it is cut to
    /// [`MAX_MODEL_LABEL_CHARS`] characters, and a blank one becomes the provider's id (cut the same way).
    /// Anything else is `None`: a person sees fewer models and never a broken name.
    pub fn new(
        provider: &ProviderId,
        name: &str,
        provider_model: &str,
        label: &str,
    ) -> Option<OwnModel> {
        let open = format!("{OWN_MODEL_PREFIX}{provider}.");
        let slug_ok = name
            .strip_prefix(&open)
            .is_some_and(|slug| !slug.is_empty());
        let clean = |text: &str| !text.chars().any(char::is_control);
        let tidy = |text: &str| -> String {
            let kept: String = text.chars().filter(|c| !c.is_control()).collect();
            kept.trim().chars().take(MAX_MODEL_LABEL_CHARS).collect()
        };
        let mut shown = tidy(label);
        if shown.is_empty() {
            shown = tidy(provider_model);
        }
        let sound = slug_ok
            && crate::ModelId::parse(name).is_ok()
            && !provider_model.is_empty()
            && provider_model.len() <= MAX_PROVIDER_MODEL_BYTES
            && clean(provider_model)
            && !shown.is_empty();
        sound.then(|| OwnModel {
            name: name.to_owned(),
            provider_model: provider_model.to_owned(),
            label: shown,
        })
    }

    /// The chat name, `own.{provider}.{slug}`.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The provider's exact id of the model.
    pub fn provider_model(&self) -> &str {
        &self.provider_model
    }

    /// The label for people.
    pub fn label(&self) -> &str {
        &self.label
    }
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

/// The price of a line the gateway served in full on the person's own key: nothing, and not "unpriced" (the person
/// pays the provider).
pub(crate) fn own_line_price() -> LinePrice {
    LinePrice::Priced(Micros::ZERO)
}

/// How many tokens of each line of `totals` the gateway served on the person's own key, in the order of
/// `totals.models`. `served` is the gateway's own meter: the tokens it served per own model id in that month. A
/// line is free only up to what the gateway served for its model, and the budget of a model is shared by the lines
/// that name it in order. The rest of a line is platform usage. A line that is no own model has none free.
pub fn free_tokens(totals: &UsageMonthTotals, served: &BTreeMap<String, u64>) -> Vec<u64> {
    let mut budget = served.clone();
    totals
        .models
        .iter()
        .map(|line| {
            if !is_own_model(&line.model) {
                return 0;
            }
            match budget.get_mut(&line.model) {
                Some(left) => {
                    let free = line.tokens.total_tokens.min(*left);
                    *left -= free;
                    free
                }
                None => 0,
            }
        })
        .collect()
}

/// The counts of the platform part of a line of `tokens` of which `free` tokens were served on the person's key:
/// each count scaled by the part that is left, rounded up, so the platform is never undercharged.
pub fn platform_part(tokens: &TokenCounts, free: u64) -> TokenCounts {
    let total = tokens.total_tokens;
    if free == 0 || total == 0 {
        return *tokens;
    }
    let rest = total.saturating_sub(free);
    let scale = |n: u64| -> u64 {
        let scaled = (u128::from(n) * u128::from(rest)).div_ceil(u128::from(total));
        u64::try_from(scaled).unwrap_or(u64::MAX)
    };
    let input = scale(tokens.input_tokens).min(rest);
    TokenCounts {
        input_tokens: input,
        output_tokens: rest - input,
        total_tokens: rest,
        reasoning_tokens: tokens.reasoning_tokens.map(|n| scale(n).min(rest - input)),
        cached_input_tokens: tokens.cached_input_tokens.map(|n| scale(n).min(input)),
        cache_write_input_tokens: tokens.cache_write_input_tokens.map(|n| scale(n).min(input)),
    }
}

/// The tokens of `totals` that count against the person's allowance on the platform: every token except those
/// the gateway **served on the person's own key** (`served`, its own meter in that month), which the person pays
/// the provider for. A line an agent labels `own.…`, or one that passes what the gateway served, counts as
/// platform usage.
pub fn platform_tokens(totals: &UsageMonthTotals, served: &BTreeMap<String, u64>) -> u64 {
    let free = free_tokens(totals, served);
    totals
        .models
        .iter()
        .zip(free)
        .fold(0_u64, |sum, (line, free)| {
            sum.saturating_add(line.tokens.total_tokens.saturating_sub(free))
        })
}
