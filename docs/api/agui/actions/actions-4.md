# AG-UI binding: Actions (4 of 7)

[All parts](../actions.md)

the web draws a right-aligned "Your answers" bubble above the agent's turn. It shows the question and the labels of the options chosen, the words typed and the note, resolved from the surface the action names. When that surface is not in the transcript, it shows the question ids and the option values themselves. The five kinds of question of catalog version 7 answer in the same shape. For example `{"id": "budget", "values": ["250.5"]}`. A yes or no is sent so. So is a decimal string, a whole number, a day `YYYY-MM-DD`, or every option of a `rank` in the person's order. The orchestrator does not read them either, the agent that asked checks them again ([`ui-catalog-v1.md`](../../ui-catalog-v1/receiving-an-answer/1-the-catalog-continued.md#receiving-an-answer)).
