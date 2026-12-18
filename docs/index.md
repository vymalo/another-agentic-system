---
layout: home
hero:
  name: another-agentic-system
  text: Orchestration for multi-agent work
  tagline: A chat surface and a stateless Rust orchestrator over one Postgres event log. It drives any A2A agent, uses tools over MCP and reacts to webhooks.
  actions:
    - theme: brand
      text: Run it locally
      link: /getting-started
    - theme: alt
      text: Architecture
      link: /architecture
    - theme: alt
      text: More pages
      link: /more
    - theme: alt
      text: GitHub
      link: https://github.com/vymalo/another-agentic-system
features:
  - title: A job from a chat
    details: You start a job from the chat. An agent works it, the system checks it, and a pull request comes back.
    link: /getting-started
  - title: Protocols only
    details: An agent is an A2A agent-card URL; tools are MCP; models are OpenAI-compatible endpoints.
    link: /protocols
  - title: One event log
    details: Stateless processes over a single Postgres log. The core is pure and every infrastructure boundary is a trait.
  - title: Decided in the open
    details: Every decision is an ADR, each with a dated status.
    link: /architecture/09-architecture-decisions
  - title: Checked before it returns
    details: The system verifies the work against real checks, such as CI results by webhook or a verifier agent.
    link: /orchestrator
  - title: Deploy with Helm
    details: One chart takes you from an empty namespace to a person signed in.
    link: /guides/deploy
---
