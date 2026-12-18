# Access tier: log and frames

- **Log.** `user_message.tier` (named, continued or decided) after the checks. `user_message.tierCap` is there when a cap applied and the card offered no tier; `mentions[].tierCap`; `ui_action.tier` and `.tierCap`; the agent's echo `agent_status.data.tier`.
- **Out.** `TEXT_MESSAGE_START.metadata["vymalo.tier"]`, on the connect stream and later loads, not on the run that sent it. The capabilities document carries `maxTier` per agent ([capabilities](../share/capabilities-extensions.md)); the web draws its chip from it.
- **To the agent.** Only when the live card read at the send still honours the tier. Messages sent on the thread's behalf (rework, action, answer) go under the tier of the person's last message of the job.
