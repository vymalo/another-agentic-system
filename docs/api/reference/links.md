# Linked accounts

[Index](../reference.md).

A person's own links to external accounts (GitHub). No token is in an argument or an answer.

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `listMyLinks` | query | Lists the person's links to external accounts (GitHub). | none | `MyLinks` |
| `startGithubLink` | mutation | Starts the link of the person's GitHub account and returns the URL to send them to. | `body`: `StartGithubLinkRequest` | `StartedGithubLink` |
| `completeGithubLink` | mutation | Finishes the link with the code and state GitHub sent the browser back with. | `body`: `CompleteGithubLinkRequest` | `AccountLinkView` |
| `deleteGithubLink` | mutation | Unlinks the person's GitHub account and revokes the authorization at GitHub. | `force?`: `Boolean` | `DeletedGithubLink` |
