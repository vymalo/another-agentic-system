# Extensions: questions and schedules

**Questions.** The client activates `questions/v1` on a send and a resubscribe when the card read for that call lists it, and not otherwise. An agent that does not list it pauses with words.

**Schedules** (`schedules/v1`). `A2aAgentClient` implements `AgentClient::schedule_call` and `scheduled_firings`.

- `schedule_call` sends a message that activates the extension, only when the card read for that call lists it.
- `scheduled_firings` runs a bounded `ListTasks` for the contexts `schedule/<id>@<due>`.
- An endpoint on the compact wire gets `NotOffered`.
- Draft: `pause` and `resume` go only to a card whose `schedules/v1` entry has `params.pause == true` (`pause_from_card`). Any other card gets `PauseNotOffered` and nothing is sent.

**Sandbox size** (`params.sandbox` of `usage/v1`, sys#1077). `sandbox_from_card` reads it into `AgentCardInfo::sandbox`. Anything unreadable is `None`.
