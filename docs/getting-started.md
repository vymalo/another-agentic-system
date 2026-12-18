# Run it locally

The first success: one command brings up the chat, the orchestrator, a Postgres and adam-coder. Stand-ins replace its model, GitHub, a git remote and CI. A real oauth2-proxy signs you in against a mock issuer. You need no account and no key. Once the images are built, nothing leaves the machine. Every credential is a dummy and every port listens on `127.0.0.1`.

![Docker Compose starts the stack with the app profile; you open 127.0.0.1:8080, are signed in as dev@example.com, say hi, and give the coder a task.](getting-started/steps.svg)

1. [Prerequisites](getting-started/prerequisites.md)
2. [Start it](getting-started/start.md)
3. [Sign in and say hello](getting-started/hello.md)
4. [When it does not work](getting-started/problems.md)

**Next steps.**

- **Write an agent:** an agent is a folder, see [`dev/README.md`](../dev/README.md).
- **Deploy it:** [Deploy to Kubernetes](guides/deploy.md); the chart's reference is [`deploy/chart/README.md`](../deploy/chart/README.md).
- **Drive it from a program:** [`api/README.md`](api/README.md).
