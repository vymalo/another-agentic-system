# Webhooks: a worked example and known-answer vectors

Take the compose stack's secret `dev-webhook-secret-0123456789abcdef0123` and a body like the one in [the generic route](generic.md#body), with no trailing newline (the signature covers every byte). Use a current timestamp, since a fixed one is outside a live skew window:

```sh [terminal]
SECRET=dev-webhook-secret-0123456789abcdef0123
BODY='{"version":1,"repository":"https://github.com/acme/widgets","sha":"0123456789abcdef0123456789abcdef01234567","branch":"agent/fix-flaky-test","name":"ci/build","conclusion":"success","url":"https://ci.example.com/runs/42","summary":"212 tests passed"}'
TS=$(date +%s)
SIG=$(printf '%s.%s' "$TS" "$BODY" | openssl dgst -sha256 -hmac "$SECRET" -r | cut -d' ' -f1)
curl -sS -i https://orchestrator.example.com/webhooks/ci \
  -H 'Content-Type: application/json' \
  -H "X-Vymalo-Timestamp: $TS" \
  -H "X-Vymalo-Signature-256: sha256=$SIG" \
  --data-binary "$BODY"
```

`--data-binary` sends the bytes as signed; `-d` strips newlines. Expect `202`. Change one byte or send an old timestamp and expect `401` and nothing stored. [`dev/ci-webhook.sh`](../../../dev/ci-webhook.sh) does this for either shape, and `dev/ci-e2e.sh` uses it to drive a gated job to `done`.
