# AG-UI binding: vymalo.* schemas (continued)

This page is part of [AG-UI binding](../agui.md).

## `vymalo.*` schemas (continued)

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$defs": {
    "vymalo.status": {
      "type": "object",
      "required": ["status", "at"],
      "additionalProperties": false,
      "properties": {
        "status": { "enum": ["submitted", "working", "input_required", "auth_required", "completed", "failed", "canceled"] },
        "detail": { "type": "string", "description": "Never for completed, input_required and auth_required: their words are an assistant message st-<seq>" },
        "at": { "$ref": "#/$defs/at" }
      }
    },
    "vymalo.artifact": {
      "type": "object",
      "required": ["kind", "name", "at"],
      "additionalProperties": false,
      "properties": {
        "kind": { "enum": ["branch", "checks", "pull_request", "file"] },
        "name": { "type": "string" },
        "mimeType": { "type": "string" },
        "uri": { "type": "string", "description": "Rendered as a link only when absolute http(s)" },
        "text": { "type": "string" },
        "repository": { "type": "string", "description": "branch, pull_request: host/owner/name, lower case" },
        "branch": { "type": "string", "description": "branch, pull_request" },
        "sha": { "type": "string", "description": "branch, checks: the full commit hash" },
        "shortSha": { "type": "string", "description": "branch, checks: the first 7 characters of sha" },
        "passed": { "type": "boolean", "description": "checks" },
        "url": { "type": "string", "description": "pull_request: https only, at most 2 KiB" },
        "number": { "type": "integer", "minimum": 0, "description": "pull_request" },
        "at": { "$ref": "#/$defs/at" }
      }
    },
    "vymalo.error": {
      "type": "object",
      "required": ["message", "retryable", "at"],
      "additionalProperties": false,
      "properties": {
        "message": { "type": "string" },
        "retryable": { "type": "boolean" },
        "at": { "$ref": "#/$defs/at" }
      }
    },
    "vymalo.action": {
      "type": "object",
      "required": ["surfaceId", "name", "sourceComponentId", "context", "at"],
      "additionalProperties": false,
      "properties": {
        "surfaceId": { "type": "string" },
        "name": { "type": "string" },
        "sourceComponentId": { "type": "string" },
        "context": { "type": "object" },
        "at": { "$ref": "#/$defs/at" }
      }
    },
    "vymalo.check": {
      "type": "object",
      "description": "One source of the verification gate answered for one attempt (ADR 0018). Findings are untrusted text.",
      "required": ["source", "attempt", "status", "at"],
      "additionalProperties": false,
      "properties": {
        "source": { "enum": ["ci", "agent_checks", "verifier"] },
        "attempt": { "type": "integer", "minimum": 1 },
        "status": { "enum": ["pending", "passed", "failed"] },
        "name": { "type": "string", "description": "The CI check this is, when the source is CI" },
        "commit": { "type": "string", "description": "The commit the answer is about" },
        "summary": { "type": "string" },
        "stale": { "const": true, "description": "The answer belongs to a verification that is no longer the current one; it decided nothing" },
        "findings": { "type": "array", "maxItems": 20, "items": { "type": "string" }, "description": "What is wrong; at most 20 items and 16 KiB in all" },
        "at": { "$ref": "#/$defs/at" }
      }
    },
    "vymalo.ci": {
      "type": "object",
      "description": "A CI system reported a check on a commit (ADR 0017). name, branch and summary are untrusted text; url is http(s) only.",
      "required": ["name", "conclusion", "passed", "sha", "shortSha", "provider", "repository", "at"],
      "additionalProperties": false,
      "properties": {
        "name": { "type": "string", "description": "The check's name (ci/build)" },
        "conclusion": { "enum": ["success", "neutral", "skipped", "failure", "cancelled", "timed_out", "action_required", "stale", "startup_failure"] },
        "passed": { "type": "boolean", "description": "true for success, neutral and skipped" },
        "sha": { "type": "string", "description": "The commit the check ran on, 40 hex digits" },
        "shortSha": { "type": "string", "description": "The first 7 characters of sha" },
        "provider": { "enum": ["generic", "github"] },
        "repository": { "type": "string", "description": "host/owner/name, lower case" },
        "branch": { "type": "string" },
        "url": { "type": "string", "description": "A link to the run; absolute http(s) only" },
        "summary": { "type": "string", "description": "A short text from the provider, at most 16 KiB" },
        "at": { "$ref": "#/$defs/at" }
      }
    },
    "vymalo.rework": {
      "type": "object",
      "description": "The gate failed and the agent is sent back to work (ADR 0018).",
      "required": ["attempt", "maxAttempts", "findings", "at"],
      "additionalProperties": false,
      "properties": {
        "attempt": { "type": "integer", "minimum": 2, "description": "The attempt that starts now" },
        "maxAttempts": { "type": "integer", "minimum": 1 },
        "findings": {
          "type": "array",
          "items": {
            "type": "object",
            "required": ["source", "findings"],
            "additionalProperties": false,
            "properties": {
              "source": { "enum": ["ci", "agent_checks", "verifier"] },
              "findings": { "type": "array", "items": { "type": "string" } }
            }
          }
        },
        "at": { "$ref": "#/$defs/at" }
      }
    },
    "vymalo.step": {
      "type": "object",
      "description": "A step of the agent's work (ADR 0025, steps/v1), as it stands: every event of the step says it again under the same message id. label and detail are untrusted text.",
      "required": ["id", "path", "kind", "label", "state", "startedAt", "at"],
      "additionalProperties": false,
      "properties": {
        "id": { "type": "string", "maxLength": 200, "description": "Unique within the thread" },
        "path": { "type": "array", "maxItems": 8, "items": { "type": "string" }, "description": "The ids of the steps it runs under, outermost first; empty at the top" },
        "kind": { "enum": ["subagent", "tool", "command", "message"] },
        "label": { "type": "string", "description": "One line, at most 200 characters" },
        "state": { "enum": ["running", "waiting", "completed", "failed", "canceled"] },
        "icon": { "type": "string", "description": "agent, read, edit, delete, move, search, execute, think, fetch, web, git, test, file or tool; for a step the orchestrator reports itself also mcp-server:<id>" },
        "detail": { "type": "string", "description": "At most 1000 characters" },
        "input": { "type": "object", "description": "What the tool was called with (ADR 0030): a JSON object of at most 4096 bytes serialized, credentials redacted; or {\"_cut\": true, \"bytes\": n} when it was bigger. Logged with the start; every later snapshot of the step says it again" },
        "output": {
          "type": "object",
          "description": "What the tool returned, or the error it returned (ADR 0030): on the snapshot of the step's end. Untrusted text",
          "required": ["text"],
          "additionalProperties": false,
          "properties": {
            "text": { "type": "string", "description": "At most 8192 bytes: the head and the tail of a longer text, with a line between that says how much is not kept. Credentials redacted" },
            "truncated": { "const": true, "description": "text is not all of what the tool returned" },
            "bytes": { "type": "integer", "minimum": 0, "description": "The size of all of it, when truncated" },
            "error": { "const": true, "description": "text is the error the tool returned" }
          }
        },
        "ioDropped": { "const": true, "description": "The step had an input or an output that the job's budget (2 MiB) had no room for" },
        "startedAt": { "type": "string", "format": "date-time", "description": "When the step started (the time of its first event)" },
        "at": { "$ref": "#/$defs/at" }
      }
    },
    "vymalo.job": {
      "type": "object",
      "description": "The thread's next job started (ADR 0020).",
      "required": ["job", "at"],
      "additionalProperties": false,
      "properties": {
        "job": { "type": "integer", "minimum": 1, "description": "From 2; 1 for the first round of a child thread (ADR 0072)" },
        "round": {
          "type": "object",
          "required": ["number"],
          "additionalProperties": false,
          "description": "On a child thread: the round of its session the job follows (ADR 0072)",
          "properties": {
            "number": { "type": "integer", "minimum": 1 },
            "by": { "enum": ["agent", "person"], "description": "Who started the round, when the agent said" }
          }
        },
        "at": { "$ref": "#/$defs/at" }
      }
    },
    "vymalo.suggestions": {
      "type": "object",
      "description": "The next things the person could say, offered under a job's final answer (ADR 0035, amended 2026-11-28). They fill the message box and never send (ADR 0013, rule 7).",
      "required": ["job", "suggestions", "at"],
      "additionalProperties": false,
      "properties": {
        "job": { "type": "integer", "minimum": 1, "description": "The job whose final answer they follow" },
        "suggestions": { "type": "array", "minItems": 1, "maxItems": 3, "items": { "type": "string", "minLength": 1, "maxLength": 80 } },
        "at": { "$ref": "#/$defs/at" }
      }
    },
    "vymalo.fork": {
      "type": "object",
      "description": "The thread began as a copy of another (ADR 0029): where the copy ends.",
      "required": ["from", "kind", "title", "target", "at"],
      "additionalProperties": false,
      "properties": {
        "from": {
          "type": "object",
          "required": ["threadId", "seq"],
          "additionalProperties": false,
          "properties": {
            "threadId": { "type": "string", "format": "uuid", "description": "The thread that was forked" },
            "seq": { "type": "integer", "minimum": 0, "description": "The last event copied; the marker's event is seq + 1" }
          }
        },
        "kind": { "enum": ["fork", "edit"], "description": "fork: a copy to the end of a turn; edit: a copy to just before a person's message, followed by the edited message" },
        "title": { "type": "string", "description": "The parent's title when the fork was made, which is the fork's" },
        "target": { "type": "object", "required": ["agentId"], "properties": { "agentId": { "type": "string" }, "release": { "type": "string" } }, "description": "The agent the fork talks to: the parent's, unless the person chose another" },
        "at": { "$ref": "#/$defs/at" }
      }
    },
    "vymalo.ask": {
      "type": "object",
      "required": ["ask", "agent", "by", "depth", "text", "stepId", "state", "startedAt", "at"],
      "additionalProperties": false,
      "description": "An agent the thread's agent asked (ADR 0026): the activity's id is ask-<ask>, said again with replace when the ask ends. text, answer, question and error are agents' words, untrusted",
      "properties": {
        "ask": { "type": "integer", "minimum": 1, "description": "The ask's number in the job" },
        "agent": { "type": "string", "description": "The agent asked: its id" },
        "by": { "type": "string", "pattern": "^(main|ask:[1-9][0-9]*)$", "description": "Who asked: the thread's agent, or the n-th ask of the job" },
        "depth": { "type": "integer", "minimum": 1, "description": "1 for the thread's agent's ask, one more for an ask of an asked agent" },
        "text": { "type": "string", "description": "What was asked, at most 16 KiB" },
        "stepId": { "type": "string", "pattern": "^ask-[1-9][0-9]*$", "description": "The ask's step: ask-<ask>" },
        "parentStepId": { "type": "string", "description": "The step of the asking agent the ask runs under, when the call named one" },
        "state": { "enum": ["running", "completed", "input_required", "auth_required", "failed", "rejected", "canceled", "timed_out"] },
        "answer": { "type": "string", "description": "The asked agent's last words, at most 64 KiB; with the end" },
        "question": { "type": "string", "description": "What the asked agent asks back, at most 4 KiB; with input_required or auth_required" },
        "artifacts": { "type": "array", "maxItems": 20, "items": { "type": "object", "required": ["name"], "properties": { "name": { "type": "string" }, "uri": { "type": "string" }, "mimeType": { "type": "string" } } }, "description": "What the asked agent handed back, by name; never its bytes" },
        "error": { "type": "string", "description": "Why it did not complete, at most 4 KiB" },
        "startedAt": { "$ref": "#/$defs/at", "description": "When the ask started" },
        "at": { "$ref": "#/$defs/at" }
      }
    },
    "vymalo.session": {
      "type": "object",
      "required": ["session", "agent", "keepOpen", "state", "at"],
      "additionalProperties": false,
      "description": "A child session the agent opened (ADR 0072): the activity's id is session-<seq> of the child_session_opened, said again with replace at every event of the session. agent and description are an agent's words, untrusted",
      "properties": {
        "session": { "type": "string", "minLength": 1, "maxLength": 128, "description": "The session's id, the agent's own" },
        "threadId": { "type": "string", "format": "uuid", "description": "The child thread that holds the session's log; in the parent's card, absent from the child's own (S3)" },
        "agent": { "type": "string", "description": "The helper's name" },
        "description": { "type": "string", "description": "What the helper was asked to do; in the parent's card, absent from the child's own (S3)" },
        "keepOpen": { "type": "boolean", "description": "Whether the session goes idle after a round instead of closing" },
        "state": { "enum": ["working", "idle", "closed"] },
        "round": { "type": "integer", "minimum": 1, "description": "The newest round the log names" },
        "report": { "enum": ["done", "failed", "canceled", "blocked"], "description": "How that round ended; absent while it runs" },
        "by": { "enum": ["agent", "person"], "description": "Who started the session (in the parent's card)" },
        "closing": { "type": "boolean", "description": "A close waits for the round to end or is on its way (the child's own card, S3)" },
        "closeAsked": { "type": "boolean", "description": "A person asked for the close (the child's own card, S3)" },
        "at": { "$ref": "#/$defs/at" }
      }
    },
    "vymalo.sessionStart": {
      "type": "object",
      "required": ["request", "agent", "description", "keepOpen", "state", "at"],
      "additionalProperties": false,
      "description": "A person asked to start a helper session (ADR 0072): the activity's id is session-start-<request>, said again with replace when the outcome arrives. description is the person's; reason is the agent's words, untrusted",
      "properties": {
        "request": { "type": "string", "format": "uuid", "description": "The id of the startChildSession request" },
        "agent": { "type": "string", "description": "The helper the person chose" },
        "description": { "type": "string", "maxLength": 80, "description": "What the person said the session is for" },
        "keepOpen": { "type": "boolean" },
        "state": { "enum": ["starting", "opened", "failed"] },
        "threadId": { "type": "string", "format": "uuid", "description": "The child thread; with opened" },
        "session": { "type": "string", "minLength": 1, "maxLength": 128, "description": "The session's id; with opened" },
        "reason": { "type": "string", "maxLength": 512, "description": "Why it failed, the agent's own words (untrusted); with failed" },
        "at": { "$ref": "#/$defs/at" }
      }
    },
    "vymalo.trustedRequest": {
      "type": "object",
      "required": ["component", "hints", "at"],
      "additionalProperties": false,
      "description": "An agent asked the client to draw a trusted component (ADR 0083, trusted-components/v1): the activity's id is trusted-<seq> of the trusted_request event and it never replaces. The client draws the interface and its frame; hints are the agent's bounded suggestions (untrusted), and no secret is ever in the card",
      "properties": {
        "component": { "enum": ["McpCredential"], "description": "The component asked for; a closed set this build can draw" },
        "hints": {
          "type": "object",
          "additionalProperties": false,
          "properties": {
            "name": { "type": "string", "minLength": 1, "maxLength": 80, "description": "A name to suggest" },
            "scopes": { "type": "array", "maxItems": 32, "items": { "type": "string", "minLength": 1, "maxLength": 128 }, "description": "Scopes to suggest" },
            "expiresInDays": { "type": "integer", "minimum": 1, "maximum": 3650 }
          }
        },
        "at": { "$ref": "#/$defs/at" }
      }
    },
    "vymalo.tools": {
      "type": "object",
      "required": ["at"],
      "minProperties": 2,
      "additionalProperties": false,
      "description": "MCP servers were attached to the thread, or detached from it (ADR 0024): the activity's id is evt-<seq> of the tools_attached or tools_detached event. One of attached and detached; ids only",
      "properties": {
        "attached": { "type": "array", "minItems": 1, "items": { "type": "string", "pattern": "^[a-z0-9][a-z0-9-]{0,30}$" }, "description": "The ids that were attached by this event, sorted" },
        "detached": { "type": "array", "minItems": 1, "items": { "type": "string", "pattern": "^[a-z0-9][a-z0-9-]{0,30}$" }, "description": "The ids that were detached by this event, sorted" },
        "at": { "$ref": "#/$defs/at" }
      }
    },
    "at": { "type": "string", "format": "date-time", "description": "When the activity's log event happened (Event.at)" }
  }
}
```
