# Attachments: decision 2, how long the link lasts

Part of [attachments (v1)](../attachments.md).

## 2. How long the link lasts

- **Question:** does the agent's link last as long as a download's?
- **Decision:** no. The agents' links have their own setting, apart from `artifacts.s3.presignTtlSecs` (default 300 s). Its key, default and bounds are not decided here. The port refuses a lifetime over seven days.
- **Reason:** a browser follows a download's redirect at once. An agent may fetch later, or retry.
- **Rules out:** reusing the 300 seconds, and a link that never expires.

A link already in an agent's history expires. An agent that rereads an old message may hold a dead link. Another send signs a new link for what it sends and does not change what the agent keeps.
