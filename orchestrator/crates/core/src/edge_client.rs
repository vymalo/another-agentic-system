//! The client a request came from, as the edge in front of the orchestrator stamped it on a request
//! it verified (ADR 0119): the kind of client (`x-edge-kind`) and the device whose key signed the
//! request (`x-edge-device`). It is read only by the edge-stamp authenticator, so a request that did
//! not come through the edge has none, whatever headers it carries.
//!
//! **The kind is a closed set** ([`ClientKind`], ADR 0004): a kind the edge stamps that is not one of
//! them is recorded as absent, never as the text that came. It is what usage is split by, so it goes
//! to the log, the usage ledger and the metrics: four values, no person.
//!
//! **The device is a pseudonymous id, and personal data.** The application chooses it once per install
//! (or it is a run's id, for the kind `agent`), and it is bound to the person's account in the
//! certificate the edge checks (*verified 2026-12-03* from the edge's and the identity provider's
//! source; the `agent` case *unverified*, its certificate being a proposal). It names no one by itself, but with the account it singles out one
//! device of one person, so it is kept only on the thread's stored job ledger, which only the
//! orchestrator reads: never in an event (the log is exported and read by the readers of a shared
//! thread), never in a metric, a span or an API answer.

use std::fmt;

use serde::{Deserialize, Serialize};

/// The kind of client the edge stamped (`x-edge-kind`). Closed (ADR 0004): a value the edge adds
/// later is absent here until this enum names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClientKind {
    /// The phone application.
    Phone,
    /// The desktop application.
    Desktop,
    /// The web application.
    Web,
    /// An agent's run, signing with a certificate of its own.
    Agent,
}

impl ClientKind {
    /// Every kind, in the order the metrics list them.
    pub const ALL: [ClientKind; 4] = [
        ClientKind::Phone,
        ClientKind::Desktop,
        ClientKind::Web,
        ClientKind::Agent,
    ];

    /// The label of a request whose kind is not known: no stamp, or a kind not in the set.
    pub const UNKNOWN_LABEL: &'static str = "unknown";

    /// The kind `value` names exactly (`phone`, `desktop`, `web`, `agent`); `None` for anything
    /// else, a different case or surrounding blanks included.
    pub fn parse(value: &str) -> Option<ClientKind> {
        ClientKind::ALL.into_iter().find(|k| k.as_str() == value)
    }

    /// The wire spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            ClientKind::Phone => "phone",
            ClientKind::Desktop => "desktop",
            ClientKind::Web => "web",
            ClientKind::Agent => "agent",
        }
    }

    /// The label of a metric for `kind`: its spelling, or `unknown` for none.
    pub fn label(kind: Option<ClientKind>) -> &'static str {
        kind.map_or(ClientKind::UNKNOWN_LABEL, ClientKind::as_str)
    }
}

impl fmt::Display for ClientKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Reads an optional kind as the log and the ledger hold it, **leniently**: a word this build does
/// not know (written by a later build, read by this one after a rollback) is absent, never an error
/// that would make the whole event or ledger unreadable.
pub(crate) fn lenient_kind<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<ClientKind>, D::Error> {
    let word = Option::<String>::deserialize(deserializer)?;
    Ok(word.as_deref().and_then(ClientKind::parse))
}

/// Reads an optional device id as the ledger holds it, leniently, as [`lenient_kind`] does.
fn lenient_device<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<DeviceId>, D::Error> {
    let id = Option::<String>::deserialize(deserializer)?;
    Ok(id.as_deref().and_then(DeviceId::parse))
}

/// The longest device id kept, in bytes: an install's id is at most 64, a run's at most 128.
pub const MAX_DEVICE_ID_BYTES: usize = 128;

/// The device whose key signed a request (`x-edge-device`): 1 to [`MAX_DEVICE_ID_BYTES`] of
/// `[A-Za-z0-9._-]`. Pseudonymous and personal (see the module): its `Debug` hides it.
#[derive(Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct DeviceId(String);

/// Text that is not a device id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("not a device id: 1 to 128 of letters, digits, `.`, `_` and `-`")]
pub struct NotADeviceId;

impl DeviceId {
    /// `value` when it has the shape of a device id; `None` otherwise (it is then recorded as
    /// absent, never cut or cleaned).
    pub fn parse(value: &str) -> Option<DeviceId> {
        let fits = !value.is_empty()
            && value.len() <= MAX_DEVICE_ID_BYTES
            && value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
        fits.then(|| DeviceId(value.to_owned()))
    }

    /// The id.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for DeviceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DeviceId(<redacted>)")
    }
}

impl TryFrom<String> for DeviceId {
    type Error = NotADeviceId;

    fn try_from(value: String) -> Result<Self, NotADeviceId> {
        DeviceId::parse(&value).ok_or(NotADeviceId)
    }
}

impl From<DeviceId> for String {
    fn from(id: DeviceId) -> String {
        id.0
    }
}

/// The client the edge stamped on a verified request: its kind and its device, each absent when
/// the stamp did not say it in a shape this module reads. `None` of it, where it is held as an
/// `Option<EdgeClient>`, is a request that did not come through the edge.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EdgeClient {
    /// The kind of client; absent for a kind not in [`ClientKind`].
    #[serde(
        skip_serializing_if = "Option::is_none",
        deserialize_with = "lenient_kind"
    )]
    pub kind: Option<ClientKind>,
    /// The device; absent for one that is not a [`DeviceId`].
    #[serde(
        skip_serializing_if = "Option::is_none",
        deserialize_with = "lenient_device"
    )]
    pub device: Option<DeviceId>,
}

impl EdgeClient {
    /// The client of a stamp's `x-edge-kind` and `x-edge-device`, each read as its type reads it.
    pub fn from_stamp(kind: Option<&str>, device: Option<&str>) -> EdgeClient {
        EdgeClient {
            kind: kind.and_then(ClientKind::parse),
            device: device.and_then(DeviceId::parse),
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn a_kind_is_one_of_four_spelt_exactly() {
        for kind in ClientKind::ALL {
            assert_eq!(ClientKind::parse(kind.as_str()), Some(kind));
            assert_eq!(
                serde_json::to_value(kind).unwrap(),
                serde_json::json!(kind.as_str())
            );
        }
        for other in ["", "Phone", " phone", "tablet", "agent ", "web\n", "cli"] {
            assert_eq!(ClientKind::parse(other), None, "{other:?}");
        }
        assert_eq!(ClientKind::label(None), "unknown");
        assert_eq!(ClientKind::label(Some(ClientKind::Agent)), "agent");
    }

    #[test]
    fn a_device_id_has_a_closed_shape_and_hides_in_debug() {
        assert!(DeviceId::parse("dev-1").is_some());
        assert!(DeviceId::parse("A.b_c-9").is_some());
        assert!(DeviceId::parse(&"x".repeat(MAX_DEVICE_ID_BYTES)).is_some());
        for bad in ["", "a b", "a/b", "é", "a\n", "x@y"] {
            assert!(DeviceId::parse(bad).is_none(), "{bad:?}");
        }
        assert!(DeviceId::parse(&"x".repeat(MAX_DEVICE_ID_BYTES + 1)).is_none());
        let id = DeviceId::parse("dev-secret").unwrap();
        assert!(!format!("{id:?}").contains("dev-secret"));
        assert!(serde_json::from_value::<DeviceId>(serde_json::json!("a b")).is_err());
    }

    #[test]
    fn a_stamp_reads_each_part_on_its_own() {
        let both = EdgeClient::from_stamp(Some("phone"), Some("dev-1"));
        assert_eq!(both.kind, Some(ClientKind::Phone));
        assert_eq!(both.device.as_ref().map(DeviceId::as_str), Some("dev-1"));
        let neither = EdgeClient::from_stamp(Some("toaster"), Some("not a device"));
        assert_eq!(neither, EdgeClient::default());
        assert_eq!(
            serde_json::to_value(&neither).unwrap(),
            serde_json::json!({})
        );
        // a word a later build wrote reads as absent, not as an error
        let later: EdgeClient =
            serde_json::from_value(serde_json::json!({"kind": "tablet", "device": "a b"})).unwrap();
        assert_eq!(later, EdgeClient::default());
        let json = serde_json::to_value(&both).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"kind": "phone", "device": "dev-1"})
        );
        assert_eq!(serde_json::from_value::<EdgeClient>(json).unwrap(), both);
    }
}
