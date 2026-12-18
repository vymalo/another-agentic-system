# Sending while an agent works

A person can write while the agent works. The consumer posts the message as a run like any other and sets `forwardedProps["vymalo.send"]` to `"steer"` (Send) or `"interrupt"` (Stop & send). The core logs the message at once with `delivery: steer` or `delivery: interrupt` (it decides; the consumer only asks). The projection treats **every** `user_message` that arrives inside an open run alike (the MCP surface's too): the open run ends and the message opens its own.

![Two responses: run-1 ends at the message, run-2 starts](send-while-working.svg)

`vymalo.send` is served only for one new user message; an A2UI action, nothing new, a second new message or a reused `runId` are refused as always. It is read on every run: any other value (`"stop"`, a boolean, an object) is 400 whatever the thread is doing; `null` is no member. With no run open the member changes nothing, except that `"interrupt"` is `Input::StopAndSend` for an existing thread (the core treats it as a plain message when nothing runs).

