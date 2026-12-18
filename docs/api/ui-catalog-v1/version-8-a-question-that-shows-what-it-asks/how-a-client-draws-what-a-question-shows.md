# A2A extension: UI catalog (v1): Version 8: a question that shows what it asks about, and a plan (8 of 9)

[All parts](../version-8-a-question-that-shows-what-it-asks.md)

##### How a client draws what a question shows

| | A client must |
|---|---|
| Place | draw the shown components **inside the question's group** (the group that its words name), after its words and its `help` and before its control, in the order of `show`. The order of the DOM is the order a screen reader meets them: the question, what it asks about, then the control |
| An image | has its `alt` as its name and is never hidden from assistive technology (the schema makes `alt` required, so there is no decorative image); its `caption` is text under it |
| A diagram, a chart | has the text alternative the component already has: the graph's source one click away, the chart's data behind its **Data** disclosure and its accessible name |
| A form that has stopped taking input | still lets the person read, copy and open what it shows: [Answered forms](../1-the-catalog-continued/answered-forms.md#answered-forms) switch off the controls of the question, not the **Copy** of a shown `Code` or a link of a shown `Cards` |
| Not part of the answer | nothing shown sends anything or changes the answer: the form's one button, its held state and its answer are what they were |
| A phone | one column; the page never scrolls sideways; both colour schemes |
