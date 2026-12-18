# Mentions: the mentioned set

Part of [A2A extension: mentions (v1)](../mentions-v1.md).

## What a passing reference does

It is stored **as sent** in `user_message.mentions` and shown as chips (`TEXT_MESSAGE_START.metadata["vymalo.mentions"]`). It is added to the **job's mentioned set**: the agents the addressed agent may ask in this job. The next job starts with its own message's mentions. A message sent while a job runs ([ADR 0036](../../architecture/09-architecture-decisions.md)) adds its mentions to the running set. A Stop & send carries them to the next job. That job's text is the stopping messages joined by a blank line, so each reference moves by the UTF-16 length before it. Sixteen are kept in all.
