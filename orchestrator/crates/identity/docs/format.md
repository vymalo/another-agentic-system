# The assertion's format

```text
header  {"alg":"EdDSA","typ":"person+jwt","kid":"<kid>"}
claims  {"iss":"<issuer>","aud":"<card URL>","sub":"<pseudonym>","thr":"<thread>","job":<n>,
         "caller":"main"|"ask:<n>","depth":<0..255>,"jti":"<A2A message id>","iat":<s>,"exp":<s>,
         "links":{"github":{"state":"linked","id":<n>,"login":"<login>"}|{"state":"needs_relink"}},
         "project":{"id":"<uuid>","role":"owner"|"manager"|"member","memory":"write"|"read"}}
token   base64url(header) "." base64url(claims) "." base64url(Ed25519(first two segments))
```

`links` is left out unless the person linked an account, the agent's card asks for it and the deployment names the agent. `project` is left out unless the message belongs to a project, and its `memory` when the run has none. Base64url is the strict unpadded alphabet. An assertion is read from 30 s before `iat` to 29 s after `exp`.
