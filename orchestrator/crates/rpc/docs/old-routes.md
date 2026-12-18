# What the old route had that a procedure does not

- The headers of an answer: `Retry-After`, `Location`, `ETag`.
- The status of a success: `201`, `202` and `204` are `200`.
- An HTTP status for a refusal before a stream.
- A refusal of a body member the type does not name: the types drop it where REST refused it.
- Detection of a body that carries the same member twice.
- The difference between an absent member and `null`.
