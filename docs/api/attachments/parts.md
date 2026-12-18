# Attachments: parts in the core and the adapters

Part of [attachments (v1)](../attachments.md).

The core has the typed `MessagePart`, its pure check and the optional `user_message.parts`. The outbox rows of a delegation and a steer carry them. The `PersonFiles` port keeps files at `files/<account>/<thread>/<sha256>`, named `file-<thread>-<sha256>`.

- Every adapter refuses a part it cannot carry. The A2A adapter carries them to a card that lists the type and [`file-refs/v1`](../file-refs-v1.md).
- The application takes parts (`App::submit`) and checks each file is the sender's own for the thread. The dispatcher sends the file ids on a delegation, a steer and a redelivery.
- No surface writes a part yet. A directory and an S3 adapter keep the files, and routes to upload, read and delete them exist ([`files.md`](../files.md)).
- A fork copies the files its messages name. A share link serves none.
