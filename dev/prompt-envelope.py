#!/usr/bin/env python3
"""The person's prompt envelope of ADR 0123, built by hand for the scripts of this directory.

    python3 -I dev/prompt-envelope.py AGENT THREAD MSG TEXT

Prints the envelope (an untagged COSE_Sign1 of the profile, base64url) and, on a second line, the binding (the CBOR array whose
hash is `p`, base64url), for a run whose one message `MSG` says TEXT and whose `forwardedProps` is `{}`.

  p = SHA-256(CBOR[agent, content_sha256, msg, props_sha256, thread])

Each hash is the SHA-256 of the RFC 8785 form of the JSON as sent: a string's is its JSON form (`json.dumps` with no ASCII
escaping and no spaces is that form for the plain text the scripts send), and `{}`'s is `{}`. The signature is a placeholder:
nothing in the local stack verifies it (the verifier behind the model gateway does).

A script sends the envelope as the header `Prompt-User-Signature` of a run made with a token of a signing client
(`OIDC_AZP=dev-signing cargo xtask dev auth-header EMAIL`, `auth.signingClients` of dev/orchestrator.yaml). The orchestrator stores it
with the message and sends it, with the binding, on its own model calls of the thread (titles, descriptions, suggestions: ADR 0123);
a thread whose latest message carried none makes none.
"""
import base64
import hashlib
import json
import os
import sys
import time


def head(major, n):
    m = major << 5
    if n < 24:
        return bytes([m | n])
    if n < 256:
        return bytes([m | 24, n])
    if n < 65536:
        return bytes([m | 25]) + n.to_bytes(2, "big")
    return bytes([m | 26]) + n.to_bytes(4, "big")


def tstr(s):
    b = s.encode()
    return head(3, len(b)) + b


def bstr(b):
    return head(2, len(b)) + b


def sha(b):
    return hashlib.sha256(b).digest()


def b64(b):
    return base64.urlsafe_b64encode(b).rstrip(b"=").decode()


def main(argv):
    if len(argv) != 4:
        sys.stderr.write("usage: prompt-envelope.py AGENT THREAD MSG TEXT\n")
        return 2
    agent, thread, msg, text = argv
    content = sha(json.dumps(text, ensure_ascii=False, separators=(",", ":")).encode())
    props = sha(b"{}")
    binding = head(4, 5) + tstr(agent) + bstr(content) + tstr(msg) + bstr(props) + tstr(thread)
    p = sha(binding)
    protected = (
        head(5, 2) + head(0, 4) + bstr(os.urandom(8)) + head(0, 15)
        + head(5, 2) + head(0, 6) + head(0, int(time.time())) + head(0, 7) + bstr(os.urandom(8))
    )
    cose = head(4, 4) + bstr(protected) + head(5, 0) + bstr(p) + bstr(os.urandom(64))
    print(b64(cose))
    print(b64(binding))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
