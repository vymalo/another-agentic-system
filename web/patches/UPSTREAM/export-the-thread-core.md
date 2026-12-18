# Export the thread core

Part of [Upstream twins of the patches](../UPSTREAM.md).

**Title:** Export `AgUiThreadRuntimeCore` as a subpath, so a thread can be built without React

**Problem.** `AgUiThreadRuntimeCore` holds everything a transcript is made of (the run aggregator, the interrupts, the
messages) and has no React in it, but the package's `exports` map has only `.`, and `.` does not export the class. An
application that has to make the messages of many past runs at once (opening a long thread from a page of its history, ADR 0059 of
this repository) can only drive the visible runtime a run at a time: each run is `append`, a wait for React to show it, `startRun`,
and a wait again, about a quarter of a second a run whatever the transcript. The same code run directly takes 4 to 10 ms a run.

**Finding.** The class needs an agent (`AbstractAgent`), a logger and `notifyUpdate`; `getMessages()` is the transcript after
`append` and `reload` resolve. Nothing in it reads the DOM. Our test: `web/src/features/chat/lib/agui/seed.dom.test.tsx` makes the
messages of every golden both ways and they are equal (ids the runtime invents aside).

**Proposed change.** One entry in `exports`: `"./runtime/core": { "types": "./dist/runtime/AgUiThreadRuntimeCore.d.ts",
"default": "./dist/runtime/AgUiThreadRuntimeCore.js" }`. No code change. A supported way to make a transcript without a render
would be better than a deep import, but the export is what we need.

