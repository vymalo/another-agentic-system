# The token's format

```text
header  {"alg":"HS256","typ":"JWT","kid":"<first 16 hex of SHA-256(key)>"}
claims  {"iss":"orch","aud":"thread-tools","sub":"<thread>","job":<n>,"agt":"<agent>",
         "caller":"main"|"ask:<n>","depth":<0..255>,"jti":"<A2A message id>","iat":<s>,"exp":<s>}
token   base64url(header) "." base64url(claims) "." base64url(HMAC-SHA-256(key, first two segments))
```

Base64url is the strict unpadded alphabet. A padded token, another alphabet or non-canonical trailing bits is refused. So no single-character change can be accepted (a property test checks every position and character). The key is the configured string's bytes as written.
