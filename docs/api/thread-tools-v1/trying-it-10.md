# A2A extension: thread tools (v1): Trying it, part 10

Part 10 of [A2A extension: thread tools (v1): Trying it](trying-it.md).

```text
key 1   000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f
kid     6c86c6aac5fb24bc
header  {"alg":"HS256","typ":"JWT","kid":"6c86c6aac5fb24bc"}
claims  {"iss":"orch","aud":"thread-tools","sub":"01927a4e-3b00-7000-8000-000000000001","job":3,"agt":"coder","caller":"main","depth":0,"jti":"5b0b9c2e-7f61-4d1c-9a43-2f3f6d0f9c11","iat":1790856000,"exp":1790863200}
token   eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCIsImtpZCI6IjZjODZjNmFhYzVmYjI0YmMifQ.eyJpc3MiOiJvcmNoIiwiYXVkIjoidGhyZWFkLXRvb2xzIiwic3ViIjoiMDE5MjdhNGUtM2IwMC03MDAwLTgwMDAtMDAwMDAwMDAwMDAxIiwiam9iIjozLCJhZ3QiOiJjb2RlciIsImNhbGxlciI6Im1haW4iLCJkZXB0aCI6MCwianRpIjoiNWIwYjljMmUtN2Y2MS00ZDFjLTlhNDMtMmYzZjZkMGY5YzExIiwiaWF0IjoxNzkwODU2MDAwLCJleHAiOjE3OTA4NjMyMDB9.jloITlRjG0bpM62IXeLGZq-mUH1badzKsCjKn0E5vvM
```

**Vector 2: an asked agent**, signed with key 2 (a replica holding key 2 as its current key, or as its previous key,
verifies it; one holding neither refuses it), valid for 60 seconds.

Next: [part 11](trying-it-11.md).
