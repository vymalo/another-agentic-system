# Memory

[Index](../reference.md). More: [what agents learned](memory-lessons.md).

A person's own notes and which agents may read and write them. Off unless the deployment sets `memory`; see [a person's memory](../memory-v1.md).

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `listMyMemories` | query | Lists the person's own memory notes, newest first, paged. | `limit?`: `Int`, `offset?`: `Int` | `MemoryList` |
| `createMyMemory` | mutation | Writes a memory note of the person's own. | `body`: `MemoryTextRequest` | `Memory` |
| `editMyMemory` | mutation | Replaces the words of one of the person's notes. | `memoryId`: `String`, `body`: `MemoryTextRequest` | `Memory` |
| `deleteMyMemory` | mutation | Deletes one of the person's notes; a note that is gone is a success. | `memoryId`: `String` | `NoContent` (`{}`) |
| `getMyMemorySettings` | query | Reads which agents may read and write the person's memory. | none | `MemorySettings` |
| `putMyMemorySettings` | mutation | Sets what one agent may read and write of the person's memory. | `body`: `MemoryGrantRequest` | `MemorySettings` |
| `putThreadMemory` | mutation | Turns the memory switch of one of the person's threads on or off. | `threadId`: `String`, `body`: `ThreadMemory` | `ThreadMemory` |
