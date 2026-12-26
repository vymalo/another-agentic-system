# Sending: parts, files, approvals

**Parts (ADR 0128).** `OutboxPayload::Delegate` and `::Steer` take `parts: Vec<MessagePart>` (`serde(default)`, omitted when empty). `steer_as_delegate` keeps them. A payload literal needs `parts: Vec::new()`.

**`SendRequest`**

- `data: Vec<SendData>` (small JSON parts) and `files: Vec<SendFile>` (a person's files by `FileId`, no bytes, no link). Only a text message carries them. An adapter delivers every one or sends nothing and answers `Unsupported`.
- `identity: Option<IdentityGrant>` (ADR 0064) is who the person is, for an agent listing `identity/v1`. The dispatcher sets it for the person's thread; the verifier and a child session's start leave it `None`.
- In a chat of a shared project the grant names who asked, and `project`. `AgentClient::forget_project` has an agent forget a deleted one; the default answers `None`, for an agent that keeps nothing.
- Literals need `data: Vec::new(), files: Vec::new(), identity: None`.
- `orch-agent-a2a` carries them to a card that lists the type (and `file-refs/v1` for a file); `orch-agent-adam` refuses them.

**Approvals (ADR 0135).** `SendContent::Approval { call_id, decision }` and `OutboxPayload::Approval` carry the decision by the call's id, never as words. An adapter that cannot send it typed answers `Unsupported`; the A2A one does so unless `approvals.enabled` is set and the live card lists the extension.

Files a person attaches: [`PersonFiles`](person-files.md).
