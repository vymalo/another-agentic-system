# Sign in and say hello

Part of [Run it locally](../getting-started.md). Open <http://127.0.0.1:8080>. You land in the chat already signed in as `dev@example.com`: the edge hands the browser to a mock issuer that approves and returns it. The coder is preselected.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../web/e2e/__screens__/desktop-dark-sign-in.png">
  <img src="../../web/e2e/__screens__/desktop-light-sign-in.png" alt="The web's sign-in page: the wordmark another·agentic, the line “Sign in with your acme account at auth.example.com.” and a Sign in button." width="640">
</picture>

*The sign-in page, which the local stack skips. From the web's mock server.*

Send `hi`. You get a greeting, and the thread waits: the pill in the top bar reads **Your turn**. To be an administrator, tell the issuer first, then sign in again: <http://127.0.0.1:8099/login-as?user=admin@example.com>, then <http://127.0.0.1:8080/oauth2/sign_out>.

Then give it work in the same thread:

```text
In http://git-server:8080/local/sandbox.git (base branch main), add hello.txt containing hello.
```

The scripted model always does the same job: it clones the repository, writes the file, pushes a branch and opens a pull request on the mock GitHub. The side panel shows its steps.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../web/e2e/__screens__/desktop-dark-done-answer.png">
  <img src="../../web/e2e/__screens__/desktop-light-done-answer.png" alt="A finished answer: Adam's words, a Rust code block, the line that all 42 tests pass, a pull request card with a View pull request button, and the Activity panel listing the turn's steps." width="640">
</picture>

*A finished answer, on another task. Locally the job ends in a file card holding the pull request's JSON, because the mock GitHub speaks plain `http`. From the web's mock server.*
