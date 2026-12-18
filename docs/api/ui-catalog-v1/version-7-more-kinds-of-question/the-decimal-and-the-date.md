# A2A extension: UI catalog (v1): Version 7: more kinds of question (4 of 12)

[All parts](../version-7-more-kinds-of-question.md)

#### The decimal and the date

A `number` is **a decimal string, never a JSON number**, in the question (`minValue`, `maxValue`, `step`, `default`) and in
the answer. The reason is the wire: an A2A server holds a number of a message's metadata as a double
([section 5](../4-in-the-log/5-to-the-agent-the-extension.md#5-to-the-agent-the-extension)), so `0.1`, `12.50` or a number of sixteen digits would not come out as it went in. A
string comes out as it went in, and the receiver reads it with its own decimal type.
