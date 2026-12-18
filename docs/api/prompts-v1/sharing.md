# Prompt library (v1): owning and sharing

Part of [A person's prompt library (v1)](../prompts-v1.md); using a prompt is in [the recipe](recipe.md).

**Owning prompts:** `createPrompt`; `updatePrompt` with the `revision` last read (`409 stale_revision`: read again); `deletePrompt`. Offer sharing only when `getMe` lists `prompts.share`.

## Sharing and its life

| From | To | Needs |
|---|---|---|
| (new) | private (`audience` empty) | nothing |
| (new), private | shared | `prompts.share` |
| shared | private (`audience: []`) | nothing |
| shared | shared (any edit) | `prompts.share` |
| either | deleted | nothing |

A prompt shared before the person lost `prompts.share` stays shared and **frozen**: only the write that empties `audience` and the delete are accepted. An edit that leaves the share in place is `403 forbidden`, so a client offers "stop sharing" beside the edit.
