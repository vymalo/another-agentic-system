//! An interface that an agent is still writing (`kind: "a2ui"` of `text-stream/v1`,
//! `docs/api/agui/words/live-drawing.md`): the third lane of the
//! [`LiveOverlay`](crate::LiveOverlay).
//!
//! A drawing's text is lines, each one A2UI message as JSON: a `createSurface`, then
//! `updateComponents`. This module puts the pieces together, checks each line as the log's
//! payloads are checked ([`orch_core::inspect`]), and keeps the surface as it stands: the
//! components by their id, so that a snapshot is as large as the surface and not as its history.

use orch_core::{LiveChunk, MAX_OPERATIONS_BYTES, SurfaceOp, UiVersion, inspect, serialized_len};
use serde_json::{Value, json};

/// The most text one drawing holds, in bytes: past it the drawing stays as it is, and the log's
/// surface brings the rest.
const MAX_TEXT_BYTES: usize = MAX_OPERATIONS_BYTES * 2;

/// What a piece did to a drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Drawn {
    /// Nothing new to show.
    Same,
    /// The surface changed.
    Changed,
    /// A line that is not a message of this drawing's surface: it cannot be trusted further.
    Refused,
}

/// One surface that is being written.
#[derive(Debug, Clone, Default)]
pub(crate) struct Drawing {
    /// What follows the last whole line.
    tail: Vec<u8>,
    /// How many bytes of the text were read, `tail` included.
    read: usize,
    surface_id: Option<String>,
    create: Value,
    components: Vec<Value>,
    bytes: usize,
}

impl Drawing {
    /// The surface it draws, once its first line said so.
    pub(crate) fn surface_id(&self) -> Option<&str> {
        self.surface_id.as_deref()
    }

    /// Reads one piece. An overlap is trimmed; a gap is ignored until the text is said again from
    /// its start.
    pub(crate) fn add(&mut self, chunk: &LiveChunk) -> Drawn {
        let Some(skip) = usize::try_from(chunk.offset)
            .ok()
            .and_then(|offset| self.read.checked_sub(offset))
        else {
            return Drawn::Same;
        };
        let Some(fresh) = chunk.text.as_bytes().get(skip..) else {
            return Drawn::Same;
        };
        if fresh.is_empty() || self.read + fresh.len() > MAX_TEXT_BYTES {
            return Drawn::Same;
        }
        self.read += fresh.len();
        self.tail.extend_from_slice(fresh);
        let Some(end) = self.tail.iter().rposition(|b| *b == b'\n') else {
            return Drawn::Same;
        };
        let rest = self.tail.split_off(end + 1);
        let lines = std::mem::replace(&mut self.tail, rest);
        let mut drawn = Drawn::Same;
        for line in lines.split(|b| *b == b'\n').filter(|l| !l.is_empty()) {
            let Some(changed) = serde_json::from_slice(line)
                .ok()
                .and_then(|op| self.apply(op))
            else {
                return Drawn::Refused;
            };
            if changed {
                drawn = Drawn::Changed;
            }
        }
        drawn
    }

    /// One message: whether it changed the surface, or `None` when it is not one of this drawing.
    fn apply(&mut self, mut op: Value) -> Option<bool> {
        let info = inspect(&op).ok()?;
        match (info.op, self.surface_id.as_deref()) {
            (SurfaceOp::Create, None) => {
                self.surface_id = Some(info.surface_id.to_owned());
                self.bytes = serialized_len(&op);
                self.create = op;
                // Nothing to look at before its first component.
                Some(false)
            }
            (SurfaceOp::UpdateComponents, Some(id)) if id == info.surface_id => {
                let new = op.pointer_mut("/updateComponents/components")?.take();
                let Value::Array(new) = new else {
                    return None;
                };
                let mut changed = false;
                for component in new {
                    changed |= self.place(component)?;
                }
                Some(changed)
            }
            _ => None,
        }
    }

    /// Puts a component in its place. One that would make the surface larger than a payload of the
    /// log may be is left out.
    fn place(&mut self, component: Value) -> Option<bool> {
        let id = component.get("id")?.as_str()?;
        let size = serialized_len(&component);
        let at = self
            .components
            .iter()
            .position(|c| c.get("id").and_then(Value::as_str) == Some(id));
        let old = at.map_or(0, |at| serialized_len(&self.components[at]));
        if self.bytes - old + size > MAX_OPERATIONS_BYTES {
            return Some(false);
        }
        self.bytes = self.bytes - old + size;
        match at {
            Some(at) if self.components[at] == component => return Some(false),
            Some(at) => self.components[at] = component,
            None => self.components.push(component),
        }
        Some(true)
    }

    /// The operations that draw the surface as it stands.
    pub(crate) fn operations(&self) -> Vec<Value> {
        vec![
            self.create.clone(),
            json!({
                "version": UiVersion::V1_0,
                "updateComponents": {
                    "surfaceId": self.surface_id,
                    "components": self.components,
                },
            }),
        ]
    }
}

/// The operations that take a surface away.
pub(crate) fn gone(surface_id: &str) -> Vec<Value> {
    vec![json!({"version": UiVersion::V1_0, "deleteSurface": {"surfaceId": surface_id}})]
}
