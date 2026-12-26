# Memory: lessons

[Index](../reference.md). What agents learned with the person: [the contract](../memory-v1/lessons.md).

A person's own notes and which agents may read and write them. Off unless the deployment sets `memory`; see [a person's memory](../memory-v1.md).

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `listMyLessonPlaces` | query | Lists where the person's agents keep what they learned, and how much. | none | `LessonPlaces` |
| `listMyLessons` | query | Lists what agents learned in one place, the last changed first. | `place`: `String`, `placeId?`: `String`, `search?`: `String`, `cursor?`: `String`, `limit?`: `Int` | `LessonList` |
| `forgetMyLesson` | mutation | Deletes one lesson with its evidence, at every agent that may hold it. | `lessonId`: `String`, `place`: `String`, `placeId?`: `String` | `LessonsForgotten` |
| `forgetMyLessons` | mutation | Deletes every lesson of one place that the person may delete. | `place`: `String`, `placeId?`: `String` | `LessonsForgotten` |
| `getMyLearning` | query | Reads where agents may keep what they learn with the person. | none | `Learning` |
| `putMyLearning` | mutation | Sets where agents may keep what they learn with the person. | `body`: `Learning` | `Learning` |
