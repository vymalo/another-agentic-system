# How a client draws what a question shows

| | A client must |
|---|---|
| Place | draw the shown components **inside the question's group**, after its words and `help`, before its control, in the order of `show`: the DOM order is the order a screen reader meets them |
| An image | has its `alt` as its name and is never hidden from assistive technology (there is no decorative image); its `caption` is text under it |
| A diagram, a chart | keeps the text alternative it has: the graph's source one click away, the chart's data behind its **Data** disclosure and accessible name |
| A form that has stopped taking input | still lets the person read, copy and open what it shows: [answered forms](../answers/answered-forms.md) switch off the question's controls, not a shown `Code`'s **Copy** or a `Cards` link |
| Not part of the answer | nothing shown sends anything or changes the answer: the form's one button, its held state and its answer are what they were |
| A phone | one column, never scrolling sideways, both colour schemes |
