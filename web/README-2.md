# web — chat surface, continued

Part of [web — chat surface](README.md).

The UI renders what the server says. It never invents state: "running" is the thread state the
server sent, a refused send is taken back out of the transcript, and everything after a reload is
the log replayed.

## Parts

- [What it looks like](readme/what-it-looks-like.md)
- [Suggestions](readme/suggestions.md)
- [Questions](readme/questions.md)
- [Scripts](readme/scripts.md)
- [The API: CrateStack RPC](readme/the-api-cratestack-rpc.md)
- [System tests](readme/system-tests.md)
- [Platform tests](readme/platform-tests.md)
- [The full description](readme/the-full-description.md)
