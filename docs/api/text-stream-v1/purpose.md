# Text stream: the purpose of the words

The status the text is stated on says what it is for ([ADR 0031](../../architecture/09-architecture-decisions.md)). The `agent_message` gets `purpose: "working"` on a `working` status and `"answer"` on `completed`, `input_required` or `auth_required`. A `failed` status or a plain A2A `Message` is not marked.

So state the words before a tool call on a `working` status and the reply on the status that ends the turn. A screen shows the answer in the conversation and working text with the steps.

An agent that lists `thread-tools/v1` can announce its answer with [`turn_output`](../thread-tools-v1/the-tools.md#turn_output). From then on everything else it says that turn is written as `working`, the ending status's words included, and nothing is said twice.
