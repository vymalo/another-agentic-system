# AG-UI binding: Forks (12 of 13)

[All parts](../forks.md)

- **Log:** `user_message.tier`, the tier the message was sent under (named, continued from the job or decided for a capped role), written only after the checks; `user_message.tierCap` when a cap applied and the agent's card offered no tier then (the dispatcher decides the tier from the live card at every send); `mentions[].tierCap`, the person's cap on a mentioned agent; and `ui_action.tier` / `ui_action.tierCap`, what an action went out under. The agent's echo is `agent_status.data.tier`.

- **Out:** `TEXT_MESSAGE_START.metadata["vymalo.tier"]` of the user message, so a reload and another tab show the badge. A run
  does not hear its own message back, so it is on the connect stream and on a later load of the thread.

- **Capabilities:** `custom["https://agents.vymalo.com/a2a/extensions/access-tier/v1"] = {tiers, default, maxTier?}` while the live
  card lists the extension with well-formed `params` (see [Capabilities document](../reading-a-shared-thread/capabilities-document.md#capabilities-document)); `maxTier` is the highest
  tier the person asking may use **of this agent**. The web draws its chip from it.
