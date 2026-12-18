# Signed turns (v1): purpose

Part of [A2A extension: signed turns (v1)](../signed-turns-v1.md).

adam signs each assistant message and tool result it commits, and refuses a history that returns with a forged, misplaced or wrongly signed turn. This extension hands a **client** the same rows to **compare** with what it shows. The final message text is checked against the last assistant row, and each tool step's output against its tool row. A match is marked verified. A mismatch, refused rows or no rows is marked unverified and never presented as the agent's verified content. The client may send the rows back to continue from them (a fork). An agent that does not list the extension is plain A2A.

