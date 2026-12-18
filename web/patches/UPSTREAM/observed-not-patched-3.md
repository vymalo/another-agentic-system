# Observed, not patched, continued

Part of [Observed, not patched](observed-not-patched.md).

**Proposed change.** Accept `"v0.9.1"` (as `"v0.9"`). We do not patch it: the web hands surfaces to its
own validator, which maps `v0.9.1` to `v0.9` before the reducer sees them
([`../README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/web/README.md#a2ui-surfaces)).

A second observation belongs with it: the runtime converts an `a2ui-surface` snapshot in the run
aggregator, the moment it arrives, so a host has no place to validate before conversion (the
conversion is bounded, at depth 32 and 5000 nodes, but not by the host's rules). We rename the activity
in `ThreadAgent` so the runtime never converts, and convert after our checks.

## A2UI: `sendA2uiAction` throws while an interrupt is open

**Title:** `useAgUiSendA2uiAction` cannot answer a thread that is waiting on an interrupt

Continued: [observed-not-patched-3](observed-not-patched-3.md).
