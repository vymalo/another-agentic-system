# Extensions: questions and schedules

**Questions.** The client activates `questions/v1` on a send and a resubscribe when the card read for that call lists it, and not otherwise. An agent that does not list it pauses with words. To an agent that lists it, every message, answer and steer says `{"optionCode": true}` in the metadata: this build reads the `code` of an option. The projection then gives each client the form it knows.

**Schedules** (`schedules/v1`). `A2aAgentClient` implements `AgentClient::schedule_call` and `scheduled_firings`.

- `schedule_call` sends a message that activates the extension, only when the card read for that call lists it.
- `scheduled_firings` runs a bounded `ListTasks` for the contexts `schedule/<id>@<due>`.
- An endpoint on the compact wire gets `NotOffered`.
- Draft: `pause` and `resume` go only to a card whose `schedules/v1` entry has `params.pause == true` (`pause_from_card`). Any other card gets `PauseNotOffered` and nothing is sent.

**Sandbox size** (`params.sandbox` of `usage/v1`, sys#1077). `sandbox_from_card` reads it into `AgentCardInfo::sandbox`. Anything unreadable is `None`.

**The model relay** (`model-relay/v1`). A send activates it when the card lists it and the request carries a `RelayGrant`. The message then holds the address, a token minted for this send, and the models. A pick is checked against those models, not against the card. No event, outbox row or log line holds the token.
