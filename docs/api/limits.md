# Limits

Limits say what one person may use. They cover jobs at once, messages in a window, tokens in a month, threads, file storage, sandbox size and sandbox time. Off by default: without a `limits` section nobody is limited and nothing is read. A rule can refuse a run, make a job wait for a slot, or defer a run to the turn of its window. A run that reaches the token allowance stops.

This page replaces `auth.defaultLimits` and `auth.roles.<role>.limits`, which are refused now.

## Turn it on

```yaml
limits:
  groups:
    pilots: [ana@example.com]
  profiles:
    free:
      - { resource: runsAtOnce, max: 2, onExceed: queue, waitSecs: 5 }
      - { resource: tokens, window: month, max: 2000000 }
  rules:
    - { resource: messages, window: minute, max: 10 }
    - { resource: messages, window: minute, max: 30, appliesTo: { group: pilots } }
    - { resource: tokens, window: month, max: 5000000, appliesTo: { role: user }, onExceed: pause }
```

`limits: {}` is on and limits nobody until a rule is added.

## Parts

- [A rule](limits/rule.md): its keys, and which rule wins.
- [Profiles](limits/profiles.md): a bundle of rules assigned to a person.
- [At the limit](limits/at-the-limit.md): what each resource does, and the [problems](limits/problems.md).
- [A run a limit holds](limits/held-runs.md): deferral and the stop mid-run.
- [Meters](limits/meters.md): what each resource counts.
- [Sandbox size](limits/sandbox.md): the caps on one run's CPU and memory.
- [Sandbox time](limits/sandbox-time.md): the seconds of commands in a day or a month.
