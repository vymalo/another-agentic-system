# A proof before a first run

Part of [the sign-up gate](../signup.md).

With `signup.mode: verify` anyone who signs in may talk to an agent that runs no commands. Before a person's first run on any other agent, the orchestrator asks the operator's [hook](../signup-hook.md) once.

```yaml
signup:
  mode: verify
  hook:
    url: https://verify.example.com/first-run
    secret: { env: SIGNUP_HOOK_SECRET }
```

The hook is required: without it the file is refused (exit 78). People may be named by e-mail, by `sub` or by the edge. There are no invitations: those procedures answer 404 `signup_disabled`.

## Which agents need a proof

- An agent of the person's own: a cloud agent, or one the deployment makes for each person.
- Any agent that doesn't declare `none` as its sandbox environment, on its card or in the operator's `agents[].sandbox`. An agent that declares nothing needs a proof.

**Before you turn it on, state `sandbox: { environment: none }` for your chat agents** whose cards say nothing.

## What happens

```mermaid
sequenceDiagram
  accTitle: The hook is asked before a first run, and allows it, denies it or gives no answer
  participant P as Person
  participant O as Orchestrator
  participant H as Operator's hook
  P->>O: message to an agent that needs a proof
  O->>O: blocked? admin? already proven?
  O->>H: signed request, version 2
  alt allow
    H-->>O: allow
    O->>O: record the person
    O-->>P: the run starts
  else deny
    H-->>O: deny
    O-->>P: 403 verification_required
  else no valid answer
    O-->>P: 503 signup_hook_unavailable
  end
```

```mermaid
stateDiagram-v2
  accTitle: A person is unproven until the hook allows them, and again after an account erase
  [*] --> Unproven
  Unproven --> Proven: hook says allow
  Unproven --> Unproven: deny, or no answer
  Proven --> Unproven: account erased
```

- An allow is kept until the account is erased. To stop a proven person, use the [kill switch](../kill-switch.md), which is checked first.
- A deny isn't kept: the next attempt asks again.
- `admin` is never asked about.
- A refusal comes before anything is written, and before the person's own agent is made or woken.
- Agents that a job starts later (a mentioned agent, a team member, the verifier) are held to the same question. A refused one isn't sent anything, and the thread says why.
