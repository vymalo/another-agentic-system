# What the OpenBao side needs

The PKI role must match what the adapter checks, or the leaf is refused here. This crate creates none of it.

PKI role:

- `client_flag=true`, `server_flag=false`
- `allowed_uri_sans` exactly the configured id; `use_csr_sans=false`
- `require_cn=false` (and no `use_csr_common_name`)
- `key_type=ec`, `key_bits=256`
- no extra `ext_key_usage`
- a short `max_ttl`: at most the configured `ttl` and greater than the renewal margin

Kubernetes auth role: binds the orchestrator's service account and namespace and grants only `update` on `<pki>/sign/<role>`.

**Status: unverified against a live OpenBao.** The tests use a stand-in built from OpenBao's documentation. That the real answer has the fields read here, that the role settings produce a leaf this adapter accepts, and that the Kubernetes login works with the pod's token remain for the live PKI to show.
