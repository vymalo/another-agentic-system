# The fixture chain

Part of the [run-certificate fixtures](README.md).

The certificates in `answer.v1.json` are a real Ed25519 chain made once with `openssl`: an intermediate and a leaf whose CSR is the one in `request.v1.json`. A test can check that the leaf belongs to the request's key. The root is not in the file.

The leaf has client-authentication EKU, `digitalSignature` key usage, and the critical URI SAN `urn:another:person:alice@example.com:agent:run-1`.

**The certificates live 100 years, on purpose.** A real leaf lives at most as long as its binding (24 h). These files pin the shape and the key match only. A test of a lifetime, of renewal at two thirds of the life, or of a chain that verifies against a configured root must mint its own, because the root is not committed and the chain does not verify alone. No private key is committed.
