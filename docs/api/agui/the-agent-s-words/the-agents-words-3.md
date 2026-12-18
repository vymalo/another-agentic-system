# AG-UI binding: The agent's words (3 of 11)

[All parts](../the-agent-s-words.md)

- **A generic AG-UI client reads today's transcript**: the working sentences and the answer are all assistant
  messages, in order. A screen that knows the key can keep the answer in the conversation and put the working text with
  the steps. The web does: one answer per turn in the chat, the rest as notes among the steps in
  its Activity tab ([`web/README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/web/README.md#the-answer-and-the-working-text)). The words stated on a status with no stream marker are the [status words](outbound-log-event--ag-ui-continued.md#the-agents-words) above, `st-<seq>`,
  and carry no purpose: an agent that does not state its reply as a stream gets the screen's fallback (in an ended turn
  the last text is the answer).

- **Reasoning is `REASONING_*`, not text** ([ADR 0044](../../../architecture/09-architecture-decisions.md), 2026-10-05;
  amends the first draft, which rejected it: *a live text message cannot become a reasoning message after the fact, so a generic client
  would show both*). That objection was about text that turns out to be thinking; a model's reasoning is reasoning from its first
  piece, so it has its own events from the first frame and never appears as an assistant message. See [Reasoning](../reasoning/outbound-log-event--ag-ui-continued.md#reasoning).
