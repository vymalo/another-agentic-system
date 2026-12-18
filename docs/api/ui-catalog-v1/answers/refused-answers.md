# What a receiver does with a refused answer

These rules cover the five kinds. The older types have only their answer shape: an agent checks a `single`, `multiple`, `select`, `images` or typed answer against the question's own limits (`required`, option values, `min`, `max`, the lengths of `other` and `text`) as it sees fit.

An answer that fails any rule is **not acted on**. The receiver tells the person, in words, in a message of the same task, the question (`id` and words) and the rule: `The answer to "budget" was not used (above_max): 1500 is above the most, 1000 EUR.` It then **asks again** with the same form as **a new surface with a new `surfaceId`** (the earlier one stays, answered), each valid question carrying the person's answer as its `default` (or it asks only the failed ones). It never repairs an answer: no clamping, rounding, sorting or default. A conforming client does not send such an answer, so a refusal means a stale form, another client or a hand-made action.
