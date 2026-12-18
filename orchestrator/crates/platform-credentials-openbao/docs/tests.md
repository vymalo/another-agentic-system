# Tests

`tests/fake_pki.rs` runs the adapter against an in-process stand-in of OpenBao written from its documented API: a root and intermediate minted with `rcgen`, a login that reads the token, a signing endpoint that parses the CSR and answers a leaf dated by a `FixedClock`, and modes that refuse (403), fail (500), answer non-JSON or mis-issue. It checks:

- a leaf for our key with the one URI name and the chain without the root (a root sent anyway is not presented);
- no call outside the margin; a renewal inside it with a new serial and key; one signing under eight concurrent callers;
- past `not_after` with the PKI down is `Unavailable`; inside the margin the old leaf is served and not hammered;
- a refused login or signing is `Refused`, a down or unreadable OpenBao `Unavailable`, nothing kept;
- each leaf that is not ours is refused (wrong usage, wrong or extra names, another key, expired, too short, a CA, self-signed);
- a chain of eight is presented, nine refused; a `null` `ca_chain` falls back to `issuing_ca`;
- a burst with no leaf makes one login and every caller gets the same error, with the pause after a failure and after a refusal;
- the token file is read again at each login; no sentinel, `BEGIN`, token or key bytes in a `Debug`, error or captured log; settings are checked at build.

The port's conformance kit (`orch_ports::platform_client_certificates_conformance!`) runs against it, with a fixture whose `set_issuer_failing` moves the fake clock 61 s forward, past the longest pause. The provisioner side is proven against a real TLS listener in [`orch-provisioner-platform`](../../provisioner-platform/docs/tests-more.md).
