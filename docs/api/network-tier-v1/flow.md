# Network tier (v1): the flow

Part of [A2A extension: network tier (v1)](../network-tier-v1.md).

![A message under a network tier](flow.svg)

## What can happen to a message's tier

| Step | Outcome |
|---|---|
| The card does not list the extension, or lists it badly | No chip: plain A2A |
| The person picks nothing | Not activated, nothing named: the agent works under its `default` |
| A pick is malformed | `400`. Above the role's cap, or not honoured by the live card: `422`. Card unreadable: `503`. Nothing is written |
| The card at the send no longer honours it | The job fails and nothing is sent |
| Sent | Header, `message.extensions` and metadata. The agent echoes the tier it works under, or refuses one it does not honour (an A2A error) |
| A later message names another tier | The newest holds from the agent's next step |
