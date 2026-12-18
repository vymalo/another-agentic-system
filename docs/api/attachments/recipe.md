# Attachments: a client recipe

Part of [Attachments (v1)](../attachments.md).

A first-party client uses the generated one (`orch-sdk`, or `cratestack generate-typescript`), which writes CBOR. Another language sends CBOR by hand:

```ts [uploadAttachment.ts]
import { encode, decode } from "cborg";

async function uploadAttachment(threadId: string, file: File) {
  const response = await fetch("/rpc/procedure.uploadAttachment", {
    method: "POST",
    headers: { "content-type": "application/cbor", accept: "application/cbor" },
    body: encode({
      threadId,
      data: new Uint8Array(await file.arrayBuffer()),
      ...(file.type ? { mediaType: file.type } : {}),
      ...(file.name ? { filename: file.name } : {}),
    }),
    credentials: "same-origin",
  });
  const answer = decode(new Uint8Array(await response.arrayBuffer())) as Record<string, unknown>;
  if (!response.ok) throw new Error(String(answer.message)); // "<code>: <detail>"
  return answer;
}
```

Check the size on the client only to spare the upload; the server refuses it anyway.
