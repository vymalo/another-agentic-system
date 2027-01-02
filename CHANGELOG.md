# Changelog

## [0.85.0](https://github.com/adam-gateway/adam-system/compare/v0.84.0...v0.85.0) (2027-01-02)


### Features

* **orchestrator:** a person lists, removes and replaces all their files ([#1529](https://github.com/adam-gateway/adam-system/issues/1529)) ([d51d531](https://github.com/adam-gateway/adam-system/commit/d51d5310772f90da8e112fbca3bf8515b3ab4f46))

## [0.84.0](https://github.com/adam-gateway/adam-system/compare/v0.83.0...v0.84.0) (2027-01-02)


### Features

* **orchestrator:** get a person's tool servers ready while they type ([#1527](https://github.com/adam-gateway/adam-system/issues/1527)) ([ec4a035](https://github.com/adam-gateway/adam-system/commit/ec4a0359bcc60e769aa2d13fdf6d4ee3ec421493))

## [0.83.0](https://github.com/adam-gateway/adam-system/compare/v0.82.0...v0.83.0) (2027-01-01)


### Features

* **orchestrator:** hand pictures to the document server, and name who sent a file ([#1526](https://github.com/adam-gateway/adam-system/issues/1526)) ([eee5aba](https://github.com/adam-gateway/adam-system/commit/eee5abacfffb6c1f7fdaa0e751333325abd74a0e))
* **web:** edit resource classes and hosted tool servers in the admin area ([#1523](https://github.com/adam-gateway/adam-system/issues/1523)) ([2c90e79](https://github.com/adam-gateway/adam-system/commit/2c90e790248009491247be3d5b9d295117aff3a9))


### Chores

* **deploy:** bump orchestrator to sha-2c90e79 ([c94191a](https://github.com/adam-gateway/adam-system/commit/c94191a8877886044c411a182f8efaef34df5d98))
* **deploy:** bump orchestrator to sha-9133127 ([9288854](https://github.com/adam-gateway/adam-system/commit/928885440b3629f6c35e4b08abe551d55d0d109b))
* **deploy:** bump web to sha-2c90e79 ([77b5260](https://github.com/adam-gateway/adam-system/commit/77b5260412f5290303cd9af781abc7e516df978a))
* **deps:** move adam-rs to cbe0aa8, a run's last events are not lost ([#1525](https://github.com/adam-gateway/adam-system/issues/1525)) ([9133127](https://github.com/adam-gateway/adam-system/commit/9133127f8c9c709d71fd9e2e76dc67c6002ab0d3))

## [0.82.0](https://github.com/adam-gateway/adam-system/compare/v0.81.1...v0.82.0) (2027-01-01)


### Features

* **cloud-agents:** an agent made in an account has a GitHub App for everyone it is shared with ([#1522](https://github.com/adam-gateway/adam-system/issues/1522)) ([698f990](https://github.com/adam-gateway/adam-system/commit/698f9906143ddea5e0eb2a701979a3682c9019b5))


### Chores

* **deploy:** bump orchestrator to sha-172618d ([62c755c](https://github.com/adam-gateway/adam-system/commit/62c755cfa909f494c66aac84104583875d609208))
* **deps:** move adam-rs to 2c55c76, a smaller model gets a summary first ([#1520](https://github.com/adam-gateway/adam-system/issues/1520)) ([172618d](https://github.com/adam-gateway/adam-system/commit/172618d2ae417e109b0e8022f9583e72f0ee6b30))

## [0.81.1](https://github.com/adam-gateway/adam-system/compare/v0.81.0...v0.81.1) (2026-12-31)


### Bug Fixes

* **projects:** delete a project while a provisioned kind's own entry does not answer ([#1519](https://github.com/adam-gateway/adam-system/issues/1519)) ([713b4b8](https://github.com/adam-gateway/adam-system/commit/713b4b89c0cd6a8f8dbb4a9ad8cc5cf641a9c8d3))


### Documentation

* say how soon the docs site shows a change ([#1518](https://github.com/adam-gateway/adam-system/issues/1518)) ([d3bbdb2](https://github.com/adam-gateway/adam-system/commit/d3bbdb2652104fe950e8d6f6ec1ed9bf3361cfb4))


### Continuous Integration

* **docs:** leave publishing the docs to the one Adam site ([#1516](https://github.com/adam-gateway/adam-system/issues/1516)) ([a6280a0](https://github.com/adam-gateway/adam-system/commit/a6280a0290472770e9d70cc1121f8ceb743af181))
* publish from adam-gateway/adam-system ([#1512](https://github.com/adam-gateway/adam-system/issues/1512)) ([309ba06](https://github.com/adam-gateway/adam-system/commit/309ba06d3c24e7ac3344bebe8e65b3e3b16e5164))


### Chores

* **deploy:** bump orchestrator to sha-050c25e ([7cced63](https://github.com/adam-gateway/adam-system/commit/7cced63822298fd5192e316660804c880997a81a))
* **deploy:** bump orchestrator to sha-6633d16 ([80fdbfa](https://github.com/adam-gateway/adam-system/commit/80fdbfa3eccff22104fcad27243ab5017979a1c8))
* **deploy:** bump searxng-mcp to sha-309ba06 ([618b62b](https://github.com/adam-gateway/adam-system/commit/618b62ba3b3a7abbeb38dea4813c325356b23e9e))
* **deploy:** bump web to sha-309ba06 ([fb4681c](https://github.com/adam-gateway/adam-system/commit/fb4681c441a9d56f43d56c971fdd205fdc4abdfb))
* **deploy:** bump web to sha-b4a752c ([f40d530](https://github.com/adam-gateway/adam-system/commit/f40d53020eec0fdd12c266c2cedb38213a50d026))
* **orchestrator:** move the adam-rs crates to 206b0c0d ([#1514](https://github.com/adam-gateway/adam-system/issues/1514)) ([050c25e](https://github.com/adam-gateway/adam-system/commit/050c25ea35b9b3cd2734f564c729360e5f426c17))
* **orchestrator:** move the adam-rs crates to d06b341e ([#1513](https://github.com/adam-gateway/adam-system/issues/1513)) ([2c6b23e](https://github.com/adam-gateway/adam-system/commit/2c6b23eb7f77f2347415220ea0c1ef5bf45e388f))
* **orchestrator:** name the Adam crates at their new addresses ([#1517](https://github.com/adam-gateway/adam-system/issues/1517)) ([6633d16](https://github.com/adam-gateway/adam-system/commit/6633d16f0be773110a56c274ec018021cfc1afb3))

## [0.81.0](https://github.com/vymalo/another-agentic-system/compare/v0.80.1...v0.81.0) (2026-12-30)


### Features

* **tools:** a person's own tool servers are on in every chat of theirs ([#1510](https://github.com/vymalo/another-agentic-system/issues/1510)) ([b4a752c](https://github.com/vymalo/another-agentic-system/commit/b4a752ce316356cc88c2a280fd299c2ca6736354))

## [0.80.1](https://github.com/vymalo/another-agentic-system/compare/v0.80.0...v0.80.1) (2026-12-30)


### Bug Fixes

* **schedules:** a scheduled message does not wait for a yes about its model ([#1508](https://github.com/vymalo/another-agentic-system/issues/1508)) ([6827b08](https://github.com/vymalo/another-agentic-system/commit/6827b081ea197718b13b76225562704e0334233f))


### Documentation

* **api:** shorter sentences on the confirmed model pick ([#1509](https://github.com/vymalo/another-agentic-system/issues/1509)) ([ae1a283](https://github.com/vymalo/another-agentic-system/commit/ae1a28368af99f011dbc64bc1bf5688f75b6f4a8))


### Build System

* **orchestrator:** move CrateStack to 0.26.1 ([#1506](https://github.com/vymalo/another-agentic-system/issues/1506)) ([9e1754e](https://github.com/vymalo/another-agentic-system/commit/9e1754e14738b68db4eda816113279b4fe2ab63a))


### Chores

* **deploy:** bump orchestrator to sha-5ff235b ([a528f25](https://github.com/vymalo/another-agentic-system/commit/a528f251fd03f9802c4a4a9572c46a57dcc43be6))
* **deploy:** bump orchestrator to sha-9e1754e ([28fdc2f](https://github.com/vymalo/another-agentic-system/commit/28fdc2fdbd0374dd8e30ba09916cd05194e5ac3e))
* **deploy:** bump web to sha-5ff235b ([6bb8514](https://github.com/vymalo/another-agentic-system/commit/6bb8514c7c88641f97b93170e2fae507623890e8))
* **deploy:** bump web to sha-9e1754e ([485d495](https://github.com/vymalo/another-agentic-system/commit/485d4955e5b0bd4cfea1578631937a8656d0c64e))

## [0.80.0](https://github.com/vymalo/another-agentic-system/compare/v0.79.0...v0.80.0) (2026-12-30)


### Features

* **agui:** say what a starting cloud agent waits for, and wake it on request ([#1504](https://github.com/vymalo/another-agentic-system/issues/1504)) ([5ff235b](https://github.com/vymalo/another-agentic-system/commit/5ff235be19f14523aa6b5c4932295d9053a9eac2))

## [0.79.0](https://github.com/vymalo/another-agentic-system/compare/v0.78.1...v0.79.0) (2026-12-30)


### Features

* **orchestrator:** report the embedded agent's sub-agents as threads of their chat ([#1500](https://github.com/vymalo/another-agentic-system/issues/1500)) ([ec94c4f](https://github.com/vymalo/another-agentic-system/commit/ec94c4f425e4f67aa89041102b0da9d76b98f8aa))
* **thread-tools:** give cloud chats a headless browser of their own ([#1502](https://github.com/vymalo/another-agentic-system/issues/1502)) ([211864b](https://github.com/vymalo/another-agentic-system/commit/211864b09e7ad01402b24b8b90db88c84c584f96))


### Bug Fixes

* **cloud-agents:** a stored digest does not depend on the field order ([#1501](https://github.com/vymalo/another-agentic-system/issues/1501)) ([b5e49d4](https://github.com/vymalo/another-agentic-system/commit/b5e49d41d08a7038432e8fb7699746c1642f76a7))
* **deps:** take the fixed zbus and zvariant in the desktop app ([#1503](https://github.com/vymalo/another-agentic-system/issues/1503)) ([d884ed4](https://github.com/vymalo/another-agentic-system/commit/d884ed449407885df07f6d91f88fad34b2af86c1))


### Build System

* **orchestrator:** move the adam-rs crates to 714efe49, sub-agents in the background ([#1499](https://github.com/vymalo/another-agentic-system/issues/1499)) ([8000c0e](https://github.com/vymalo/another-agentic-system/commit/8000c0e97e21e449585632a6543225d4362f2c33))


### Continuous Integration

* name every action by its commit ([#1490](https://github.com/vymalo/another-agentic-system/issues/1490)) ([7c49d37](https://github.com/vymalo/another-agentic-system/commit/7c49d37ae6780ad23800c7297671fd79e924a2df))


### Chores

* **deploy:** bump orchestrator to sha-7c49d37 ([ad185e6](https://github.com/vymalo/another-agentic-system/commit/ad185e694badecfad45469a33830f62163f5398a))
* **deploy:** bump orchestrator to sha-b5e49d4 ([3603e0b](https://github.com/vymalo/another-agentic-system/commit/3603e0b12e22d7de8ced30ffe11811c6a6b23005))
* **deploy:** bump orchestrator to sha-ec94c4f ([490652e](https://github.com/vymalo/another-agentic-system/commit/490652eaa73b47262e07f3dad73c6cd70553092c))
* **deploy:** bump searxng-mcp to sha-7c49d37 ([86374a6](https://github.com/vymalo/another-agentic-system/commit/86374a6fad78439c9a3bcedf6a8d7bc4175fb077))
* **deploy:** bump web to sha-7c49d37 ([506430f](https://github.com/vymalo/another-agentic-system/commit/506430fad84aae84f74244d51eaf9331b1da27b5))

## [0.78.1](https://github.com/vymalo/another-agentic-system/compare/v0.78.0...v0.78.1) (2026-12-29)


### Bug Fixes

* **agui-projection:** nested subagents are told parents first, and end before what holds them ([#1494](https://github.com/vymalo/another-agentic-system/issues/1494)) ([728890f](https://github.com/vymalo/another-agentic-system/commit/728890f519dd52483b6a62b3f4647c782193ce60))
* **schedules:** work whose limit was ended early waits for its person ([#1496](https://github.com/vymalo/another-agentic-system/issues/1496)) ([a9d1655](https://github.com/vymalo/another-agentic-system/commit/a9d1655006bc8e45a5fff053e745fd053006a999))


### Tests

* **e2e:** a shared chat's reader is told the level its link is served at ([#1493](https://github.com/vymalo/another-agentic-system/issues/1493)) ([82d710f](https://github.com/vymalo/another-agentic-system/commit/82d710f432be1e410ad561f1fb165e89f6e0aecb))


### Chores

* **deploy:** bump web to sha-7c7e632 ([441b95c](https://github.com/vymalo/another-agentic-system/commit/441b95cb0dd389f18c3f5c71c7f3af183f3ca5e4))

## [0.78.0](https://github.com/vymalo/another-agentic-system/compare/v0.77.0...v0.78.0) (2026-12-29)


### Features

* **orchestrator:** stopped runs of an account's member can go on at once ([#1488](https://github.com/vymalo/another-agentic-system/issues/1488)) ([2c73693](https://github.com/vymalo/another-agentic-system/commit/2c73693b12f3757c4aa18a34968832398fc7fdf5))


### Bug Fixes

* **deps:** clear the known vulnerabilities that have a fix ([#1487](https://github.com/vymalo/another-agentic-system/issues/1487)) ([6d71382](https://github.com/vymalo/another-agentic-system/commit/6d71382c532c8f179cd15d85e070b2d985790f29))
* **schedules:** a task of a person whose sign-in names no role runs ([#1491](https://github.com/vymalo/another-agentic-system/issues/1491)) ([f7c0f35](https://github.com/vymalo/another-agentic-system/commit/f7c0f35e8989804208dba7e458c8786f843487b6))
* **web:** put the mock's goOnInAccount row where the server's table has it ([#1492](https://github.com/vymalo/another-agentic-system/issues/1492)) ([7c7e632](https://github.com/vymalo/another-agentic-system/commit/7c7e6321008036cec169a221690ea047237b6e50))


### Chores

* **deploy:** bump orchestrator to sha-13652c3 ([536062a](https://github.com/vymalo/another-agentic-system/commit/536062a673fa2cd6a681cce0465331b37cfb9c80))

## [0.77.0](https://github.com/vymalo/another-agentic-system/compare/v0.76.0...v0.77.0) (2026-12-29)


### Features

* **chat:** set when a long chat is summarised, per cloud agent and per chat ([#1472](https://github.com/vymalo/another-agentic-system/issues/1472)) ([0d9236c](https://github.com/vymalo/another-agentic-system/commit/0d9236ccce0796daef9b8e25301f53a58be9fa7e))
* **orchestrator:** an account of several members says what a link to its chats may open (ADR 0152) ([#1478](https://github.com/vymalo/another-agentic-system/issues/1478)) ([601e3f8](https://github.com/vymalo/another-agentic-system/commit/601e3f8650f01ded47a13499b0799c100d6b32bb))


### Bug Fixes

* **link-github:** a moment without the store no longer loses a renewed token ([#1483](https://github.com/vymalo/another-agentic-system/issues/1483)) ([3010ffa](https://github.com/vymalo/another-agentic-system/commit/3010ffaa078f0957e6ed14edcf3a5f1d72205b48))
* **schedules:** a store out of reach no longer loses the event a task waits for ([#1484](https://github.com/vymalo/another-agentic-system/issues/1484)) ([f17e9ec](https://github.com/vymalo/another-agentic-system/commit/f17e9ecf9abcf6620bf2763df750454568dd4766))
* **store:** an outbox row that cannot be read leaves the rest of its claim ([#1473](https://github.com/vymalo/another-agentic-system/issues/1473)) ([926c8c6](https://github.com/vymalo/another-agentic-system/commit/926c8c63e5151963a2dfde8e666aa3a1f3d8b8ea))
* **teams:** a team goes on when a member that works is taken off it ([#1485](https://github.com/vymalo/another-agentic-system/issues/1485)) ([4def744](https://github.com/vymalo/another-agentic-system/commit/4def744204fd64b671beb561eb0a66f798fe4e90))


### Tests

* **chart:** the setting for accounts of several members reaches the configuration ([#1480](https://github.com/vymalo/another-agentic-system/issues/1480)) ([adc2f9e](https://github.com/vymalo/another-agentic-system/commit/adc2f9e46b78a1ae54fc50916690a675fe292d5c))


### Build System

* **deps:** take the fixed quinn and curve25519-dalek ([#1486](https://github.com/vymalo/another-agentic-system/issues/1486)) ([13652c3](https://github.com/vymalo/another-agentic-system/commit/13652c3a165d0c0e96618409a695711961f17d40))
* **orchestrator:** move the adam-rs crates to 2789cead, a freeze on SQLite is fixed ([#1482](https://github.com/vymalo/another-agentic-system/issues/1482)) ([499ea38](https://github.com/vymalo/another-agentic-system/commit/499ea3873723dacf6fa4f4d56ce51b2fbcc4e395))
* **orchestrator:** move the adam-rs crates to v0.56.0 ([#1481](https://github.com/vymalo/another-agentic-system/issues/1481)) ([4725c08](https://github.com/vymalo/another-agentic-system/commit/4725c085f774f7429c11d2b08bf42daca04e97e2))


### Continuous Integration

* **security:** scan the code weekly with CodeQL and Scorecard ([#1468](https://github.com/vymalo/another-agentic-system/issues/1468)) ([7c30ad1](https://github.com/vymalo/another-agentic-system/commit/7c30ad1239fb71210f85773177ff4aa881ec9521))

## [0.76.0](https://github.com/vymalo/another-agentic-system/compare/v0.75.0...v0.76.0) (2026-12-29)


### Features

* **chart:** a deployment can turn on accounts of several members ([#1474](https://github.com/vymalo/another-agentic-system/issues/1474)) ([1cad42e](https://github.com/vymalo/another-agentic-system/commit/1cad42eee8d5306fe8ff92a23024c73d413f9bab))
* **orchestrator:** a chat suggests a task on a card (ADR 0151) ([#1469](https://github.com/vymalo/another-agentic-system/issues/1469)) ([2425981](https://github.com/vymalo/another-agentic-system/commit/2425981aaf285f980da949b899a2473c722ff8e3))
* **orchestrator:** a person rates an answer with a thumb ([#1461](https://github.com/vymalo/another-agentic-system/issues/1461)) ([b834d48](https://github.com/vymalo/another-agentic-system/commit/b834d484fc3b1619e811b89af56f51d375bb5c87))
* **retention:** erase a person's files whose thread does not exist ([#1466](https://github.com/vymalo/another-agentic-system/issues/1466)) ([902baf6](https://github.com/vymalo/another-agentic-system/commit/902baf66bb0d7b6d4279b4a142bf9a420644c440))
* **schedules:** a call to a task as our signed compact stream (ADR 0151) ([#1465](https://github.com/vymalo/another-agentic-system/issues/1465)) ([f2c51f6](https://github.com/vymalo/another-agentic-system/commit/f2c51f6607729c09e828854b000cf5a7072f5d0d))
* **schedules:** a person's tasks with triggers (ADR 0151) ([#1462](https://github.com/vymalo/another-agentic-system/issues/1462)) ([bfd32d9](https://github.com/vymalo/another-agentic-system/commit/bfd32d9195228886e565b2c45e744b606a16745d))


### Bug Fixes

* **chart:** the document server's rule speaks before the one of accounts ([#1477](https://github.com/vymalo/another-agentic-system/issues/1477)) ([66863e6](https://github.com/vymalo/another-agentic-system/commit/66863e6a2baf418d560d450aaa1b16e4ec0fe0bf))
* **orchestrator:** put back what [#1469](https://github.com/vymalo/another-agentic-system/issues/1469) took out of [#1466](https://github.com/vymalo/another-agentic-system/issues/1466) and [#1467](https://github.com/vymalo/another-agentic-system/issues/1467) ([#1470](https://github.com/vymalo/another-agentic-system/issues/1470)) ([6d1fa32](https://github.com/vymalo/another-agentic-system/commit/6d1fa320f26f832f43f5747f9b8e22c48bde573c))
* **orchestrator:** the build without the webhook surface has no unused code ([#1476](https://github.com/vymalo/another-agentic-system/issues/1476)) ([bf2ddee](https://github.com/vymalo/another-agentic-system/commit/bf2ddee70ad39bc3eaede619d3cf8fc03cb132f4))
* **schedules:** a held schedule no longer keeps everybody else's from firing ([#1467](https://github.com/vymalo/another-agentic-system/issues/1467)) ([4ddf90c](https://github.com/vymalo/another-agentic-system/commit/4ddf90c69058c4937c2d0575906cbf7d628414c1))


### Documentation

* **site:** list the page on tasks in the sidebar ([#1464](https://github.com/vymalo/another-agentic-system/issues/1464)) ([48c521b](https://github.com/vymalo/another-agentic-system/commit/48c521bbe634351b523541f2b52e1820f9864432))


### Tests

* **api:** the retention counter lists the rated texts ([#1475](https://github.com/vymalo/another-agentic-system/issues/1475)) ([cea7c29](https://github.com/vymalo/another-agentic-system/commit/cea7c29a2a10ed64b07bc1e87e59b641d852a2c7))
* **store-postgres:** the store has 115 migrations ([#1471](https://github.com/vymalo/another-agentic-system/issues/1471)) ([7f862c0](https://github.com/vymalo/another-agentic-system/commit/7f862c0f43fcd825d4ee07285270c5349f754197))


### Chores

* **deploy:** bump orchestrator to sha-bf2ddee ([4807c23](https://github.com/vymalo/another-agentic-system/commit/4807c231cf00f9d7c0dd42c708e787e1006513e1))
* **deploy:** bump web to sha-b834d48 ([3f4041a](https://github.com/vymalo/another-agentic-system/commit/3f4041a6c26b5d953d8e5f4e5a2ef1fade4c6959))

## [0.75.0](https://github.com/vymalo/another-agentic-system/compare/v0.74.0...v0.75.0) (2026-12-28)


### Features

* **embed:** adam-rs with calls that send and receive only what is new ([#1457](https://github.com/vymalo/another-agentic-system/issues/1457)) ([8ae72c0](https://github.com/vymalo/another-agentic-system/commit/8ae72c01ef69753f5d57e423d3af298abd1f1278))
* **orchestrator:** a person may pay for their own message in an account's chat ([#1458](https://github.com/vymalo/another-agentic-system/issues/1458)) ([4c62b23](https://github.com/vymalo/another-agentic-system/commit/4c62b235cb1e3d19585d2d0c2d240fa6cc39d26b))
* projects and cloud agents of an account are opened to its members (ADR 0149, 0150) ([#1454](https://github.com/vymalo/another-agentic-system/issues/1454)) ([762b50d](https://github.com/vymalo/another-agentic-system/commit/762b50ddf753547b19570ac7abb39f9ce0d95450))
* **sharing:** show links under an origin of their own ([#1460](https://github.com/vymalo/another-agentic-system/issues/1460)) ([a322d1a](https://github.com/vymalo/another-agentic-system/commit/a322d1ac406c0f62e2f921e6f20b61238b25ba54))

## [0.74.0](https://github.com/vymalo/another-agentic-system/compare/v0.73.0...v0.74.0) (2026-12-28)


### Features

* **orchestrator:** a coder works in one chat only, or keeps files for a number of days ([#1452](https://github.com/vymalo/another-agentic-system/issues/1452)) ([1589f63](https://github.com/vymalo/another-agentic-system/commit/1589f6397c3065eec97dce325cbef6771dcc8148))
* **orchestrator:** say which helper sessions a person may write to, and why one refused ([#1451](https://github.com/vymalo/another-agentic-system/issues/1451)) ([a8d89bf](https://github.com/vymalo/another-agentic-system/commit/a8d89bf4176fe4b90f3ceb27037dbdd0f8f29214))


### Continuous Integration

* the orchestrator's tests run as five parallel parts ([#1455](https://github.com/vymalo/another-agentic-system/issues/1455)) ([f1519a3](https://github.com/vymalo/another-agentic-system/commit/f1519a316dfb280c8aaebd312727141275720c25))

## [0.73.0](https://github.com/vymalo/another-agentic-system/compare/v0.72.1...v0.73.0) (2026-12-28)


### Features

* a person's chats in an account are paid by the account (ADR 0147) ([#1453](https://github.com/vymalo/another-agentic-system/issues/1453)) ([70ffedc](https://github.com/vymalo/another-agentic-system/commit/70ffedc39791f3441e291f543b9c82c69f1cab68))
* **orchestrator:** a person sets what each cloud agent may do with their GitHub ([#1449](https://github.com/vymalo/another-agentic-system/issues/1449)) ([a4b746d](https://github.com/vymalo/another-agentic-system/commit/a4b746da222ac4cf87dbe5375888a202dfc5d572))


### Chores

* **deploy:** bump web to sha-a4b746d ([669e83d](https://github.com/vymalo/another-agentic-system/commit/669e83ddbfa9d04712d13c79d3b2112d6cdb4a12))

## [0.72.1](https://github.com/vymalo/another-agentic-system/compare/v0.72.0...v0.72.1) (2026-12-28)


### Bug Fixes

* **user-tools:** a person reads a server's tools also when the agents have their own listener ([#1448](https://github.com/vymalo/another-agentic-system/issues/1448)) ([8d17e80](https://github.com/vymalo/another-agentic-system/commit/8d17e80fe1612f29c93135e93867166b78cc60ff))


### Tests

* **xtask:** the tool server scenario expects the answer without the old limit ([#1446](https://github.com/vymalo/another-agentic-system/issues/1446)) ([7735429](https://github.com/vymalo/another-agentic-system/commit/77354294232a7ca5b623db5c1c6be2c0205c4f95))

## [0.72.0](https://github.com/vymalo/another-agentic-system/compare/v0.71.0...v0.72.0) (2026-12-28)


### Features

* **app:** a schedule and a GitHub App pay with a limit their person signed ([#1443](https://github.com/vymalo/another-agentic-system/issues/1443)) ([bc25360](https://github.com/vymalo/another-agentic-system/commit/bc25360cbdba91d815bb6d84241d2e086b032b27))
* **user-tools:** no limit on a person's servers, their tools shown, and their use in cloud agents ([#1444](https://github.com/vymalo/another-agentic-system/issues/1444)) ([575ff98](https://github.com/vymalo/another-agentic-system/commit/575ff98b971156ed22e308264c211329c57e0d43))


### Bug Fixes

* **orchestrator:** the agent of a project line sees its two tools at once and gets no shell ([#1442](https://github.com/vymalo/another-agentic-system/issues/1442)) ([ad64bed](https://github.com/vymalo/another-agentic-system/commit/ad64bed405c92404b3661a934fbac57ec502554b))


### Chores

* **deploy:** bump orchestrator to sha-13d3e2e ([d2d411b](https://github.com/vymalo/another-agentic-system/commit/d2d411bb5292dcb7ff70211dc535807abcc661f7))

## [0.71.0](https://github.com/vymalo/another-agentic-system/compare/v0.70.0...v0.71.0) (2026-12-28)


### Features

* **orchestrator:** agents erase their copy of a deleted thread, off by default ([#1437](https://github.com/vymalo/another-agentic-system/issues/1437)) ([1975cfb](https://github.com/vymalo/another-agentic-system/commit/1975cfb2150fa57de691b8efcc8b0a173a5a66ed))
* **orchestrator:** small tool servers of a person are in every request ([#1441](https://github.com/vymalo/another-agentic-system/issues/1441)) ([97bca65](https://github.com/vymalo/another-agentic-system/commit/97bca65cc747d989e2b1f193701a3ba6a1e7bc75))
* **orchestrator:** the server says whether a thread was erased by age or deleted ([#1440](https://github.com/vymalo/another-agentic-system/issues/1440)) ([13d3e2e](https://github.com/vymalo/another-agentic-system/commit/13d3e2ed97a84b76d8825e29157f2ff8ebbe641d))


### Tests

* **chart:** the tool servers of people are held by the chart's checks ([#1438](https://github.com/vymalo/another-agentic-system/issues/1438)) ([0cf515f](https://github.com/vymalo/another-agentic-system/commit/0cf515ff7109d0859f9d092f5fd009b591e10dc6))


### Chores

* **deploy:** bump web to sha-1660446 ([0b4871d](https://github.com/vymalo/another-agentic-system/commit/0b4871da35fd2f8d38e80d1ebad0d8292bd70f31))

## [0.70.0](https://github.com/vymalo/another-agentic-system/compare/v0.69.0...v0.70.0) (2026-12-28)


### Features

* **api:** a file sent in parts is joined with joinFile ([#1433](https://github.com/vymalo/another-agentic-system/issues/1433)) ([9ad5f87](https://github.com/vymalo/another-agentic-system/commit/9ad5f87ac12477333a79cbc4d934b705baf2074e))
* **chart:** people can add tool servers of their own ([#1436](https://github.com/vymalo/another-agentic-system/issues/1436)) ([02d8f22](https://github.com/vymalo/another-agentic-system/commit/02d8f22d5524522ec3c48e82e10cce5b710c43c8))


### Bug Fixes

* **projects:** an older Kombi's refusal no longer asks its owner to save it ([#1434](https://github.com/vymalo/another-agentic-system/issues/1434)) ([2f26d6b](https://github.com/vymalo/another-agentic-system/commit/2f26d6b3fdb4dbee31e54f3768594aee853d1ca6))
* **web:** the mock knows joinFile, and main's checks can pass again ([#1435](https://github.com/vymalo/another-agentic-system/issues/1435)) ([1660446](https://github.com/vymalo/another-agentic-system/commit/1660446d4486a27d607a9a62bcb6cfa7b4d39d1d))


### Continuous Integration

* on main, a newer commit's extra checks replace the older ones ([#1431](https://github.com/vymalo/another-agentic-system/issues/1431)) ([5a38520](https://github.com/vymalo/another-agentic-system/commit/5a38520514cebf223fd1363f6fa5b006228c776a))


### Chores

* **deploy:** bump orchestrator to sha-2f26d6b ([b9f8d6c](https://github.com/vymalo/another-agentic-system/commit/b9f8d6c27c5b79346a5a40e13af38a40cd7c4c94))

## [0.69.0](https://github.com/vymalo/another-agentic-system/compare/v0.68.0...v0.69.0) (2026-12-27)


### Features

* **app:** a changed deployment reaches the cloud agents made before it ([#1426](https://github.com/vymalo/another-agentic-system/issues/1426)) ([7dfd6a3](https://github.com/vymalo/another-agentic-system/commit/7dfd6a39a3c6e49e3773a4772b96d36fd4c14b0f))


### Tests

* **api:** give the invitation of the off test a real id ([#1430](https://github.com/vymalo/another-agentic-system/issues/1430)) ([44a0589](https://github.com/vymalo/another-agentic-system/commit/44a058934d780c7485cc91dff3111f1f112edea6))
* **e2e:** compare the times of an export as times ([#1428](https://github.com/vymalo/another-agentic-system/issues/1428)) ([3d8c01d](https://github.com/vymalo/another-agentic-system/commit/3d8c01dbad7ca1e99fed7c9b9e0dab22318a3735))

## [0.68.0](https://github.com/vymalo/another-agentic-system/compare/v0.67.0...v0.68.0) (2026-12-27)


### ⚠ BREAKING CHANGES

* **api:** orch-sdk's types hold `uuid::Uuid` and `chrono::DateTime<Utc>` where they held `String`. An installed app is not affected.

### Features

* **api:** real types for ids and times, and packed bodies ([#1421](https://github.com/vymalo/another-agentic-system/issues/1421)) ([625da67](https://github.com/vymalo/another-agentic-system/commit/625da679b81dfcc36e60d22964a2e97424f5345e))
* **chart:** notifications to people's devices can be switched on ([#1424](https://github.com/vymalo/another-agentic-system/issues/1424)) ([2fee05e](https://github.com/vymalo/another-agentic-system/commit/2fee05ef3b218d492f671270c372e8a25cdf0694))


### Bug Fixes

* **agent-a2a:** use the cratestack client that adam-rs uses ([#1419](https://github.com/vymalo/another-agentic-system/issues/1419)) ([a2e42a0](https://github.com/vymalo/another-agentic-system/commit/a2e42a053a98175433b95b39239e4d7ccaf6ee31))
* **projects:** a line uses the deployment's own agent, and its tools say what to do ([#1422](https://github.com/vymalo/another-agentic-system/issues/1422)) ([34e1861](https://github.com/vymalo/another-agentic-system/commit/34e1861f9c9dc89733ac3c13e1c3cc5149694abd))
* **provisioner-platform:** a save of a sleeping cloud agent no longer stops it ([#1425](https://github.com/vymalo/another-agentic-system/issues/1425)) ([27818dc](https://github.com/vymalo/another-agentic-system/commit/27818dc77e15870202b1f34688776c5584702fb1))
* **rpc:** a call that names no contract gets its ids as text ([#1427](https://github.com/vymalo/another-agentic-system/issues/1427)) ([745e4ea](https://github.com/vymalo/another-agentic-system/commit/745e4eabc3a778520acf1570b213858d244890e7))


### Documentation

* **api:** the reference shows the real types of ids and times ([#1423](https://github.com/vymalo/another-agentic-system/issues/1423)) ([58d1f08](https://github.com/vymalo/another-agentic-system/commit/58d1f080fb13b2f6940de2d2b8c3d953d88a5139))


### Chores

* **deploy:** bump web to sha-625da67 ([8122191](https://github.com/vymalo/another-agentic-system/commit/812219148926dffb6cd1c28092ac22179a34deb9))

## [0.67.0](https://github.com/vymalo/another-agentic-system/compare/v0.66.0...v0.67.0) (2026-12-27)


### Features

* **links:** a cloud agent can have a GitHub App of its own ([#1416](https://github.com/vymalo/another-agentic-system/issues/1416)) ([e3be0a7](https://github.com/vymalo/another-agentic-system/commit/e3be0a78071c6df2b55fdf655740714bc8eb91c3))
* **webhooks:** an App's event finds the person's own Kombi, and the chart can switch the events on ([#1417](https://github.com/vymalo/another-agentic-system/issues/1417)) ([aecf61e](https://github.com/vymalo/another-agentic-system/commit/aecf61e42667ca43a28eed5fb79e0fa4b49afaef))


### Documentation

* **api:** shorter sentences on the pages of a chat's documents ([#1414](https://github.com/vymalo/another-agentic-system/issues/1414)) ([bdb5006](https://github.com/vymalo/another-agentic-system/commit/bdb5006228aeea6d5c0720339fa8e57bd8e3db54))
* **chart:** split a long list line ([#1413](https://github.com/vymalo/another-agentic-system/issues/1413)) ([04eac9b](https://github.com/vymalo/another-agentic-system/commit/04eac9b0d28e187fd7399566404237a7a85341a9))


### Chores

* **deploy:** bump web to sha-cd9759d ([5dc4820](https://github.com/vymalo/another-agentic-system/commit/5dc48202e351a64665498467257bb7a361e85f67))

## [0.66.0](https://github.com/vymalo/another-agentic-system/compare/v0.65.0...v0.66.0) (2026-12-27)


### Features

* **agui:** say the answer to a question set as a frame ([#1407](https://github.com/vymalo/another-agentic-system/issues/1407)) ([5e7eed7](https://github.com/vymalo/another-agentic-system/commit/5e7eed73bc3d440a935a0353d6f637158954ec00))
* **app:** one way to list and open the files of a chat ([#1404](https://github.com/vymalo/another-agentic-system/issues/1404)) ([5540ba8](https://github.com/vymalo/another-agentic-system/commit/5540ba811ec64761c738b63bff350c141a081ab5))
* **thread-tools:** agents of every chat read its documents with tools ([#1410](https://github.com/vymalo/another-agentic-system/issues/1410)) ([a6114bc](https://github.com/vymalo/another-agentic-system/commit/a6114bc400407d958f29ffcff1c15e57ec47067d))
* **thread-tools:** quick commands for agents without a sandbox ([#1409](https://github.com/vymalo/another-agentic-system/issues/1409)) ([a303957](https://github.com/vymalo/another-agentic-system/commit/a303957a0577069331e13d8921fbdc4a446607f8))


### Bug Fixes

* **core:** show the question of a long message, not its report ([#1412](https://github.com/vymalo/another-agentic-system/issues/1412)) ([ee6ee82](https://github.com/vymalo/another-agentic-system/commit/ee6ee82262ae6f6d35a5c228cb9db53d71bb8294))
* **store-sqlite:** lock the store's file on Windows too ([#1406](https://github.com/vymalo/another-agentic-system/issues/1406)) ([8819b44](https://github.com/vymalo/another-agentic-system/commit/8819b44cd7f826071bfd0696d10813def12bc9b0))
* tell each Kombi its model's own context window, and keep helpers out of the chat's ([#1411](https://github.com/vymalo/another-agentic-system/issues/1411)) ([cd9759d](https://github.com/vymalo/another-agentic-system/commit/cd9759d567aca9609f138e8b757b44f160c27ad6))


### Build System

* **deps:** allow Python's and bzip2's licences for the quick commands' packages ([#1408](https://github.com/vymalo/another-agentic-system/issues/1408)) ([c35c6a8](https://github.com/vymalo/another-agentic-system/commit/c35c6a81eb4c876bddb847a4f8153bb8deb2a43e))


### Chores

* **deploy:** bump web to sha-5e7eed7 ([d645b6e](https://github.com/vymalo/another-agentic-system/commit/d645b6e4b952fd5472938acc5f30a12d8dcb818a))
* **deploy:** bump web to sha-619cfd4 ([bd02fe1](https://github.com/vymalo/another-agentic-system/commit/bd02fe13b315debc08502be1b0a6b58c1c531373))

## [0.65.0](https://github.com/vymalo/another-agentic-system/compare/v0.64.0...v0.65.0) (2026-12-27)


### Features

* **cloud-agents:** a person's own agent may run commands, off until a form offers it, behind a proof ([#1399](https://github.com/vymalo/another-agentic-system/issues/1399)) ([cb21e78](https://github.com/vymalo/another-agentic-system/commit/cb21e7832ea7d35a74d27ed2cf8e2453c470efe7))


### Continuous Integration

* leave no job waiting once a pull request is closed ([#1402](https://github.com/vymalo/another-agentic-system/issues/1402)) ([619cfd4](https://github.com/vymalo/another-agentic-system/commit/619cfd4b9fbfedb28b06acd575b9c35ff80971bd))
* stop a pull request's runs when it closes ([#1401](https://github.com/vymalo/another-agentic-system/issues/1401)) ([ec59676](https://github.com/vymalo/another-agentic-system/commit/ec596768018c32cedc84ca8d5a63c2f4840472cf))


### Chores

* **deploy:** bump orchestrator to sha-cb21e78 ([3d56bee](https://github.com/vymalo/another-agentic-system/commit/3d56bee6e61afce0270deb835fbe9bf7ede5b272))
* **deploy:** bump searxng-mcp to sha-ec59676 ([cc89ffe](https://github.com/vymalo/another-agentic-system/commit/cc89ffe185dea2c808bf6de04546b611bac9e19f))

## [0.64.0](https://github.com/vymalo/another-agentic-system/compare/v0.63.0...v0.64.0) (2026-12-27)


### Features

* **agui:** short live pieces, and an off-by-default gzip for chat lists ([#1395](https://github.com/vymalo/another-agentic-system/issues/1395)) ([4847756](https://github.com/vymalo/another-agentic-system/commit/48477564593c9a857ec8e9ed18782af3939a50d8))


### Refactoring

* **rpc:** ask for short live pieces by a query, so a new app works with an older server ([#1397](https://github.com/vymalo/another-agentic-system/issues/1397)) ([4b936b7](https://github.com/vymalo/another-agentic-system/commit/4b936b7ca8afb1d5623f023385a51da21f699afd))


### Tests

* **web:** the mock's route check reads the live rows of the orchestrator's table ([#1398](https://github.com/vymalo/another-agentic-system/issues/1398)) ([a69cc40](https://github.com/vymalo/another-agentic-system/commit/a69cc404ff52c78ff319e9be777824e928706bd4))

## [0.63.0](https://github.com/vymalo/another-agentic-system/compare/v0.62.0...v0.63.0) (2026-12-27)


### Features

* **cloud-agents:** a cloud agent may name 16 tool servers, as a thread may ([#1392](https://github.com/vymalo/another-agentic-system/issues/1392)) ([4b6aeea](https://github.com/vymalo/another-agentic-system/commit/4b6aeea4f81b449b2c42129c3ab8b4c2ea76f100))


### Bug Fixes

* **app:** a process without its leaf takes no work ([#1393](https://github.com/vymalo/another-agentic-system/issues/1393)) ([d5993a1](https://github.com/vymalo/another-agentic-system/commit/d5993a1025dbc4fc3fb407c57361085800634dc4))
* **dispatcher:** wait out the start of an agent that needs a new server ([#1394](https://github.com/vymalo/another-agentic-system/issues/1394)) ([6ca3692](https://github.com/vymalo/another-agentic-system/commit/6ca36923f00696a9191f2188c0c6c540ae87fdb8))


### Tests

* **chart:** name key-pledges in the order of the render check ([#1389](https://github.com/vymalo/another-agentic-system/issues/1389)) ([fc0ae5a](https://github.com/vymalo/another-agentic-system/commit/fc0ae5abeba5dadcb224d59536ca43b969a2fd16))


### Continuous Integration

* **orchestrator:** give the test databases 1 GiB of shared memory ([#1391](https://github.com/vymalo/another-agentic-system/issues/1391)) ([34b6be6](https://github.com/vymalo/another-agentic-system/commit/34b6be6f847a6c02d069c5b300bac03a32b94661))


### Chores

* **deploy:** bump orchestrator to sha-34b6be6 ([c0eac9b](https://github.com/vymalo/another-agentic-system/commit/c0eac9b3cb4d19cac750c1fe638fff72489d9c89))
* **deploy:** bump web to sha-6db7216 ([2902141](https://github.com/vymalo/another-agentic-system/commit/290214149cd7d664442e6665bf8c6c9320cfd342))

## [0.62.0](https://github.com/vymalo/another-agentic-system/compare/v0.61.0...v0.62.0) (2026-12-26)


### Features

* **links:** connect GitHub through an App of the person's own ([#1387](https://github.com/vymalo/another-agentic-system/issues/1387)) ([8f768df](https://github.com/vymalo/another-agentic-system/commit/8f768df11e3d196dbae8c7f6fc81c1a68c31762a))


### Bug Fixes

* **dispatcher:** an agent that does not start is said so after three tries ([#1385](https://github.com/vymalo/another-agentic-system/issues/1385)) ([9a87344](https://github.com/vymalo/another-agentic-system/commit/9a873445ede1331a5ab3d4fd1282f62db8fdab1f))


### Documentation

* **links:** give the diagrams of links.githubApps a title ([#1388](https://github.com/vymalo/another-agentic-system/issues/1388)) ([814f120](https://github.com/vymalo/another-agentic-system/commit/814f1205b18d4967d360c652184b7d13470a048c))

## [0.61.0](https://github.com/vymalo/another-agentic-system/compare/v0.60.0...v0.61.0) (2026-12-26)


### Features

* **auth:** an API key opens a person's chats within a limit they signed ([#1383](https://github.com/vymalo/another-agentic-system/issues/1383)) ([6db7216](https://github.com/vymalo/another-agentic-system/commit/6db7216cdf0add454181b405a90ec21659933b8a))

## [0.60.0](https://github.com/vymalo/another-agentic-system/compare/v0.59.1...v0.60.0) (2026-12-26)


### Features

* **skills:** each person may keep skills of their own, apart from their cloud agents ([#1382](https://github.com/vymalo/another-agentic-system/issues/1382)) ([f99c568](https://github.com/vymalo/another-agentic-system/commit/f99c56824b299527fb5aa7c8a2f96414b9bb62f0))


### Bug Fixes

* **thread-tools:** keep a Kombi's own tool servers in its first request ([#1380](https://github.com/vymalo/another-agentic-system/issues/1380)) ([0330870](https://github.com/vymalo/another-agentic-system/commit/0330870caadb4b60931660e832a9b79b546c6ab1))


### Chores

* **deploy:** bump orchestrator to sha-0330870 ([f7716ce](https://github.com/vymalo/another-agentic-system/commit/f7716ceae48cd51e9c2a7d72409ce539cc65d7cc))
* **deploy:** bump orchestrator to sha-9630bf6 ([5f1f3d9](https://github.com/vymalo/another-agentic-system/commit/5f1f3d949bc7ee1af6895afa7366b787a7c91633))

## [0.59.1](https://github.com/vymalo/another-agentic-system/compare/v0.59.0...v0.59.1) (2026-12-26)


### Bug Fixes

* **projects:** make one try at a time to go on with a stopped run ([#1377](https://github.com/vymalo/another-agentic-system/issues/1377)) ([0803637](https://github.com/vymalo/another-agentic-system/commit/0803637bac33c8ab952fdd8113a74b3501c0c675))


### Build System

* **orchestrator:** move the Adam pin to v0.47.0 ([#1379](https://github.com/vymalo/another-agentic-system/issues/1379)) ([9630bf6](https://github.com/vymalo/another-agentic-system/commit/9630bf62ab938de485f6fc06d77ecb46c6a1c4e8))

## [0.59.0](https://github.com/vymalo/another-agentic-system/compare/v0.58.1...v0.59.0) (2026-12-26)


### Features

* **chart:** switch shared projects on by a value ([#1359](https://github.com/vymalo/another-agentic-system/issues/1359)) ([b8c2a66](https://github.com/vymalo/another-agentic-system/commit/b8c2a6673b1c4d25d8a368dc7003c73477523be6))
* **chart:** turn a person's memory and the MCP server on ([#1373](https://github.com/vymalo/another-agentic-system/issues/1373)) ([2c20d75](https://github.com/vymalo/another-agentic-system/commit/2c20d75cd60bc668a1a0716939b0f0d80911d06f))
* **mcp:** a key reads a project's and a chat's memory, and lessons ([#1371](https://github.com/vymalo/another-agentic-system/issues/1371)) ([a1bc00e](https://github.com/vymalo/another-agentic-system/commit/a1bc00e9eac6080a0a36dcae6865dfee1a140c4c))
* **memory:** a person says where agents learn ([#1369](https://github.com/vymalo/another-agentic-system/issues/1369)) ([0c7d254](https://github.com/vymalo/another-agentic-system/commit/0c7d254d7eb9486435692190111ebd6c40244281))
* **memory:** let an agent read, save and forget the person's notes ([#1349](https://github.com/vymalo/another-agentic-system/issues/1349)) ([5f78623](https://github.com/vymalo/another-agentic-system/commit/5f78623eeef331ce4d4acb3ddd29894556433255))
* **memory:** list and delete what agents learned ([#1368](https://github.com/vymalo/another-agentic-system/issues/1368)) ([79b457f](https://github.com/vymalo/another-agentic-system/commit/79b457f96ae34b1ff23dd5be0fb70960e659111e))
* **projects:** a project's agents and teams ([#1370](https://github.com/vymalo/another-agentic-system/issues/1370)) ([f5c22fa](https://github.com/vymalo/another-agentic-system/commit/f5c22fa77572419b017ec73b8caf1a8373426649))
* **projects:** copy a chat of one's own into a project ([#1374](https://github.com/vymalo/another-agentic-system/issues/1374)) ([7f3d0ee](https://github.com/vymalo/another-agentic-system/commit/7f3d0ee6ddf8bacdf15f2df449bdf10f260e180a))
* **projects:** give a project its own memory ([#1367](https://github.com/vymalo/another-agentic-system/issues/1367)) ([c56ec49](https://github.com/vymalo/another-agentic-system/commit/c56ec49531f84aae8e67f9efdb7fcd0b13f351b0))
* **projects:** give a shared project its documents ([#1366](https://github.com/vymalo/another-agentic-system/issues/1366)) ([6796062](https://github.com/vymalo/another-agentic-system/commit/67960620c927eac984687897cf73486abeb10901))
* **projects:** send the owner's statement with every run ([#1358](https://github.com/vymalo/another-agentic-system/issues/1358)) ([d606632](https://github.com/vymalo/another-agentic-system/commit/d606632eeabccd3e05a18883e1b7ba4533d0ae45))
* **projects:** several people share one chat ([#1357](https://github.com/vymalo/another-agentic-system/issues/1357)) ([21d62bc](https://github.com/vymalo/another-agentic-system/commit/21d62bc7554a99a4ea80c79a276cd5bde5437dc5))
* **projects:** show what each person used, and check a pledge before it is kept ([#1356](https://github.com/vymalo/another-agentic-system/issues/1356)) ([164ff9e](https://github.com/vymalo/another-agentic-system/commit/164ff9e8b3a489ff7da8ba158f45f11f6e341a30))
* **projects:** the line finds the right chat and suggests it ([#1365](https://github.com/vymalo/another-agentic-system/issues/1365)) ([8d5624b](https://github.com/vymalo/another-agentic-system/commit/8d5624b7eb77f6887ee5673d44772bd209d2ffd7))


### Bug Fixes

* **app:** start a chat's title with plain words ([#1372](https://github.com/vymalo/another-agentic-system/issues/1372)) ([a94bc6a](https://github.com/vymalo/another-agentic-system/commit/a94bc6a14acc6b5d0664faabd05f923d477932d0))
* **dev:** expect the two memory tools in the mcp scenario ([#1363](https://github.com/vymalo/another-agentic-system/issues/1363)) ([f0cc953](https://github.com/vymalo/another-agentic-system/commit/f0cc9539e4606da9cf7c6d00c14d0089c8e9d44f))
* **projects:** go on when a project's limit is raised ([#1376](https://github.com/vymalo/another-agentic-system/issues/1376)) ([00e8aac](https://github.com/vymalo/another-agentic-system/commit/00e8aac319d98bad39e7b314e6c09ba825a0bd73))
* **thread-tools:** keep a server's tools listed when it cannot be reached ([#1360](https://github.com/vymalo/another-agentic-system/issues/1360)) ([22d7fa5](https://github.com/vymalo/another-agentic-system/commit/22d7fa526f832f1e982e3774f4cfc32a9a3017db))


### Documentation

* **projects:** split a long sentence about a project's usage ([#1362](https://github.com/vymalo/another-agentic-system/issues/1362)) ([3c4c297](https://github.com/vymalo/another-agentic-system/commit/3c4c297924d4543c83545e67af877a54f8ba3e54))


### Tests

* **chart:** layer the GitHub link under the memory case of config-check ([#1375](https://github.com/vymalo/another-agentic-system/issues/1375)) ([b46fe4d](https://github.com/vymalo/another-agentic-system/commit/b46fe4db58e93ceca8f6ebe2b10e4988353c9cbe))


### Build System

* **deps:** move adam-rs to v0.46.0 ([#1364](https://github.com/vymalo/another-agentic-system/issues/1364)) ([1677a3e](https://github.com/vymalo/another-agentic-system/commit/1677a3e38723cccc521457856a38f2be21503b36))


### Chores

* **deploy:** bump web to sha-7f3d0ee ([89c7a58](https://github.com/vymalo/another-agentic-system/commit/89c7a580641c69d3a6e72636fb945563aa6cc08c))

## [0.58.1](https://github.com/vymalo/another-agentic-system/compare/v0.58.0...v0.58.1) (2026-12-26)


### Bug Fixes

* **store:** count the 96th migration, so the server image is published ([#1354](https://github.com/vymalo/another-agentic-system/issues/1354)) ([376e6e7](https://github.com/vymalo/another-agentic-system/commit/376e6e766499f20e9074a71ebf0da9f546f7a78d))

## [0.58.0](https://github.com/vymalo/another-agentic-system/compare/v0.57.0...v0.58.0) (2026-12-26)


### Features

* **agui:** say a drawn answer while the agent still writes it ([#1345](https://github.com/vymalo/another-agentic-system/issues/1345)) ([e771320](https://github.com/vymalo/another-agentic-system/commit/e7713201b97bc34cbca44e760f657d24dac9dbad))
* **mcp:** let a person's API key read their memory over MCP ([#1347](https://github.com/vymalo/another-agentic-system/issues/1347)) ([2a1987d](https://github.com/vymalo/another-agentic-system/commit/2a1987d3b27b891aa33f912bf4e38ab0712536f6))
* **models:** give an agent a model address for each chat ([#1344](https://github.com/vymalo/another-agentic-system/issues/1344)) ([1ec1ce9](https://github.com/vymalo/another-agentic-system/commit/1ec1ce962badd5577600d071cd5341ab4eb1b63d))
* **projects:** people, invitations and the owner's pledge ([#1350](https://github.com/vymalo/another-agentic-system/issues/1350)) ([b9fb271](https://github.com/vymalo/another-agentic-system/commit/b9fb271d15f37ef0ffbab436ce4311a4a15461b8))
* **projects:** the contract of shared projects, not built ([#1346](https://github.com/vymalo/another-agentic-system/issues/1346)) ([a05aa08](https://github.com/vymalo/another-agentic-system/commit/a05aa087a6da6514cae35f7a69542385f43afa2b))


### Bug Fixes

* **api:** always send a cloud agent's empty maps ([#1353](https://github.com/vymalo/another-agentic-system/issues/1353)) ([05d01b6](https://github.com/vymalo/another-agentic-system/commit/05d01b6f64585c583204e2818eb1c4f8bfabdc9e))
* **orchestrator:** keep the words of a stopped answer ([#1343](https://github.com/vymalo/another-agentic-system/issues/1343)) ([62c7705](https://github.com/vymalo/another-agentic-system/commit/62c7705e84a39434dd31f1c8eb36bd8c51477344))
* **provisioner:** give a Kombi the name and description adam needs ([#1351](https://github.com/vymalo/another-agentic-system/issues/1351)) ([130f5f7](https://github.com/vymalo/another-agentic-system/commit/130f5f762131115be74bc4988ffe9c45c35081e2))
* **registry:** ask again before saying a new agent does not exist ([#1352](https://github.com/vymalo/another-agentic-system/issues/1352)) ([213e57e](https://github.com/vymalo/another-agentic-system/commit/213e57e6c1b0820fbcfc9e71d5b276159865d08d))
* **teams:** stop a team's running members and keep their words ([#1348](https://github.com/vymalo/another-agentic-system/issues/1348)) ([f844eab](https://github.com/vymalo/another-agentic-system/commit/f844eabfab5ea2d68236aa769cd80eb5791d13ca))
* **tools:** another person's agent counts as somebody else writing in a thread ([#1340](https://github.com/vymalo/another-agentic-system/issues/1340)) ([d6fbc02](https://github.com/vymalo/another-agentic-system/commit/d6fbc02846619dded02944f6516d5e81241e72b9))


### Documentation

* **tools:** ADR 0138 is accepted ([#1341](https://github.com/vymalo/another-agentic-system/issues/1341)) ([a7ac2c2](https://github.com/vymalo/another-agentic-system/commit/a7ac2c21d22a534d70735253fe45cef1bdffab1a))

## [0.57.0](https://github.com/vymalo/another-agentic-system/compare/v0.56.0...v0.57.0) (2026-12-25)


### Features

* **chart:** erase an account, and let one service ask for it ([#1312](https://github.com/vymalo/another-agentic-system/issues/1312)) ([e76faf8](https://github.com/vymalo/another-agentic-system/commit/e76faf8b2f22d04526dc21b39db8c3de63d04877))
* **chart:** turn on the kill switch, and let one service block for staff ([#1321](https://github.com/vymalo/another-agentic-system/issues/1321)) ([299ec9d](https://github.com/vymalo/another-agentic-system/commit/299ec9da3ec99b97ae9d29f2983055b9f50daa7a))
* **chart:** turn on the sign-up gate and its hook ([#1322](https://github.com/vymalo/another-agentic-system/issues/1322)) ([d7b3cba](https://github.com/vymalo/another-agentic-system/commit/d7b3cba81d52575365cffd70c9f6c9da38a62b1b))
* **orchestrator:** a service with a token of its own may list the answer reports ([#1324](https://github.com/vymalo/another-agentic-system/issues/1324)) ([61fb027](https://github.com/vymalo/another-agentic-system/commit/61fb02791f78d00f637d98ae1f94c6d16a24d884))
* **orchestrator:** one address per cloud agent on a server that takes signed requests ([#1338](https://github.com/vymalo/another-agentic-system/issues/1338)) ([f4eb88f](https://github.com/vymalo/another-agentic-system/commit/f4eb88f0f2805115b269af5758701c4ad3c5baeb))
* **orchestrator:** the report reader opens one answer report with its text ([#1326](https://github.com/vymalo/another-agentic-system/issues/1326)) ([f668b20](https://github.com/vymalo/another-agentic-system/commit/f668b20c16a84b3d11eb94477af9aadcf934329c))
* **questions:** show the code of an option to the clients that read it ([#1337](https://github.com/vymalo/another-agentic-system/issues/1337)) ([8a7d0bf](https://github.com/vymalo/another-agentic-system/commit/8a7d0bffc1e9d75a6949c72154fd4e742d310d45))
* **threads:** let a person pick the network level of a message ([#1335](https://github.com/vymalo/another-agentic-system/issues/1335)) ([7ce816f](https://github.com/vymalo/another-agentic-system/commit/7ce816fc71475f62ed347570b9d092bbb8cab340))
* **threads:** say which threads changed since a cursor ([#1331](https://github.com/vymalo/another-agentic-system/issues/1331)) ([5885c2a](https://github.com/vymalo/another-agentic-system/commit/5885c2a6e98a4b706505c445c177c1fb5d18b0fa))
* **tools:** send the person's stamp to a tool server, at one address per Kombi ([#1334](https://github.com/vymalo/another-agentic-system/issues/1334)) ([08167c4](https://github.com/vymalo/another-agentic-system/commit/08167c481faca531fecdfb4d886a515ba01cad29))


### Bug Fixes

* **cloud-agents:** send nothing to a shared cloud agent for a person who was removed ([#1333](https://github.com/vymalo/another-agentic-system/issues/1333)) ([e4590c0](https://github.com/vymalo/another-agentic-system/commit/e4590c0d87331f94bf581c6cf9e5af330cccde64))
* **orchestrator:** ask the configured speech model for a voice note ([#1339](https://github.com/vymalo/another-agentic-system/issues/1339)) ([4af9490](https://github.com/vymalo/another-agentic-system/commit/4af9490c41a0eeabfd577fb0f426971d6e9235bb))
* **thread-tools:** give the comment tools names a model can be shown ([#1325](https://github.com/vymalo/another-agentic-system/issues/1325)) ([c8b74d7](https://github.com/vymalo/another-agentic-system/commit/c8b74d753c0fd7940f1bbb35267b6be10484f8f4))


### Documentation

* **api:** adam sends changed files, sources and an option's code ([#1332](https://github.com/vymalo/another-agentic-system/issues/1332)) ([4d9e1a5](https://github.com/vymalo/another-agentic-system/commit/4d9e1a5543ece8fa70d1d3bed6c0bb5ea548e391))
* **api:** the web's child session cards ran against the real agent ([#1330](https://github.com/vymalo/another-agentic-system/issues/1330)) ([cb62e71](https://github.com/vymalo/another-agentic-system/commit/cb62e7112fed65a2c903f6e32341bfda701103bc))
* **roadmap:** a cloud agent's tool approvals are built, and off ([#1327](https://github.com/vymalo/another-agentic-system/issues/1327)) ([8496ff3](https://github.com/vymalo/another-agentic-system/commit/8496ff355dcce938f981c9b533c74550a5dd0180))


### Tests

* **chart:** the config check covers the service that erases accounts ([#1320](https://github.com/vymalo/another-agentic-system/issues/1320)) ([f1e190c](https://github.com/vymalo/another-agentic-system/commit/f1e190c50a099d6cd9fa8db6086800c26b686a94))
* **e2e:** a person starts, steers and stops a real child session ([#1329](https://github.com/vymalo/another-agentic-system/issues/1329)) ([c1387ae](https://github.com/vymalo/another-agentic-system/commit/c1387aee8814c98d1697b83500ce791176ff3de7))
* prove the sign-up gate end to end, with a stand-in for the hook ([#1323](https://github.com/vymalo/another-agentic-system/issues/1323)) ([e54d709](https://github.com/vymalo/another-agentic-system/commit/e54d709673af2769503ec1ed9e786f54b1b70fe9))


### Build System

* **deps:** move adam-rs to v0.45.0 ([#1336](https://github.com/vymalo/another-agentic-system/issues/1336)) ([216de0f](https://github.com/vymalo/another-agentic-system/commit/216de0faccded3633c4c285715b325c9e3ad1c74))


### Chores

* **deploy:** bump web to sha-5885c2a ([ebbd2e3](https://github.com/vymalo/another-agentic-system/commit/ebbd2e3526f6e181a95e094824792f1c5652d443))
* **xtask:** keep the check of the macOS release as a shell script ([#1328](https://github.com/vymalo/another-agentic-system/issues/1328)) ([0d9a5f1](https://github.com/vymalo/another-agentic-system/commit/0d9a5f191429e5f2f8d6fe9b69cac1b9aa143fb7))

## [0.56.0](https://github.com/vymalo/another-agentic-system/compare/v0.55.1...v0.56.0) (2026-12-25)


### Features

* **approvals:** hold a cloud agent's tool call until the person presses Allow or Cancel ([#1308](https://github.com/vymalo/another-agentic-system/issues/1308)) ([ee2b93d](https://github.com/vymalo/another-agentic-system/commit/ee2b93d9849c68eb9f33be970a8e8b451c95d4f3))
* **cloud-agents:** let a creator share a cloud agent by invitation ([#1310](https://github.com/vymalo/another-agentic-system/issues/1310)) ([c8db579](https://github.com/vymalo/another-agentic-system/commit/c8db57900b1d05da5615890aafea0e04a39b4a46))
* **limits:** limit the sandbox time of a person in a day or a month ([#1316](https://github.com/vymalo/another-agentic-system/issues/1316)) ([1b77ab8](https://github.com/vymalo/another-agentic-system/commit/1b77ab820dfc9d8c6d4cc6cb03d077579f53a19c))
* **orchestrator:** a named service may erase one account ([#1313](https://github.com/vymalo/another-agentic-system/issues/1313)) ([07fc05e](https://github.com/vymalo/another-agentic-system/commit/07fc05ef4e44a3ed17e8e9b72ad552439bfcbe8d))
* **orchestrator:** a service with a token of its own may block a person ([#1317](https://github.com/vymalo/another-agentic-system/issues/1317)) ([c1cd504](https://github.com/vymalo/another-agentic-system/commit/c1cd504f7f1ad0976fb5d067b19b857771fcdc5d))
* **orchestrator:** person.block, and signup.mode verify, a proof before a first run ([#1311](https://github.com/vymalo/another-agentic-system/issues/1311)) ([68b8aaa](https://github.com/vymalo/another-agentic-system/commit/68b8aaa51403d0c7666a7d620648fc5686cf9ef9))
* **orchestrator:** record a run a safety check stopped and alert the operators ([#1309](https://github.com/vymalo/another-agentic-system/issues/1309)) ([ff564da](https://github.com/vymalo/another-agentic-system/commit/ff564dad2a6a8abb038a64111c9c0be7d8338f6e))
* **orchestrator:** refuse a held call nobody answers before the agent stops waiting ([#1314](https://github.com/vymalo/another-agentic-system/issues/1314)) ([2a57374](https://github.com/vymalo/another-agentic-system/commit/2a57374b50cc39c8fb427593e9fb3e96ecfde635))
* **surface-mcp:** search, list and read a person's threads over MCP ([#1307](https://github.com/vymalo/another-agentic-system/issues/1307)) ([e64f162](https://github.com/vymalo/another-agentic-system/commit/e64f1622cff100967ffec807fc755359e0ac21d0)), closes [#404](https://github.com/vymalo/another-agentic-system/issues/404)


### Bug Fixes

* **own-keys:** only a late steer takes the job's model ([#1306](https://github.com/vymalo/another-agentic-system/issues/1306)) ([c121f8a](https://github.com/vymalo/another-agentic-system/commit/c121f8a02c26bb871cb6df88b5c5e6598e357a3b))


### Refactoring

* **xtask:** e2e-all, the token and the RPC helper are xtask jobs ([#1301](https://github.com/vymalo/another-agentic-system/issues/1301)) ([9c8490f](https://github.com/vymalo/another-agentic-system/commit/9c8490ffee1e7eea83b808a39e759e71990efea5))


### Documentation

* **roadmap:** bring the roadmap up to date with main on 2026-12-24 ([#1304](https://github.com/vymalo/another-agentic-system/issues/1304)) ([05b2c66](https://github.com/vymalo/another-agentic-system/commit/05b2c6611d5fb46d4e0e7fa0448610e5dea79353))


### Tests

* **dev:** prove a linked GitHub account end to end on mocks ([#1298](https://github.com/vymalo/another-agentic-system/issues/1298)) ([e125e74](https://github.com/vymalo/another-agentic-system/commit/e125e74a3d80cdfdf274e89b843027f8c03e0d31)), closes [#280](https://github.com/vymalo/another-agentic-system/issues/280)
* **e2e:** a blocked person is stopped, refused and let back in ([#1315](https://github.com/vymalo/another-agentic-system/issues/1315)) ([ecf68ac](https://github.com/vymalo/another-agentic-system/commit/ecf68ac207e0d495c661ac6cac7b58b6544a1d8c))
* **surface-agui:** a run on a busy model says the queue, then the answer ([#1305](https://github.com/vymalo/another-agentic-system/issues/1305)) ([b581d5b](https://github.com/vymalo/another-agentic-system/commit/b581d5bf4be1fff02edf437a1a9f81b4c10926f9))


### Build System

* **deps:** move adam-rs to v0.43.2 ([#1303](https://github.com/vymalo/another-agentic-system/issues/1303)) ([fe659ae](https://github.com/vymalo/another-agentic-system/commit/fe659ae8dd4fb952044b6bcafe6255483bdd684d))


### Continuous Integration

* **orchestrator:** give the pooler job's Postgres 1 GB of shared memory ([#1318](https://github.com/vymalo/another-agentic-system/issues/1318)) ([3c4fdc1](https://github.com/vymalo/another-agentic-system/commit/3c4fdc11e3d0288fd6d8ea27c5b50cb0473a0528))


### Chores

* **deploy:** bump orchestrator to sha-07fc05e ([150eb71](https://github.com/vymalo/another-agentic-system/commit/150eb7163fcb7f7ef96a8c0cd6552b7fa67d68e5))
* **deploy:** bump orchestrator to sha-1b77ab8 ([286c50d](https://github.com/vymalo/another-agentic-system/commit/286c50dff254e894248faf9cddb33a84c6bcc756))
* **deploy:** bump orchestrator to sha-9c8490f ([7975d44](https://github.com/vymalo/another-agentic-system/commit/7975d44a27323b294ff4ea405ad768a92db3058f))
* **deploy:** bump orchestrator to sha-e64f162 ([5657d52](https://github.com/vymalo/another-agentic-system/commit/5657d5211d79f0a20cbb3ef0c2e4c630852b9f6e))
* **deploy:** bump web to sha-1b77ab8 ([3e3690e](https://github.com/vymalo/another-agentic-system/commit/3e3690e79e453aec05b48a4aa13f4d133aa1dd6b))
* **deploy:** bump web to sha-68b8aaa ([29b69d6](https://github.com/vymalo/another-agentic-system/commit/29b69d61a7c68da7d82651ed44faaf0cc71ee7bf))
* **deploy:** bump web to sha-c8db579 ([ff6935f](https://github.com/vymalo/another-agentic-system/commit/ff6935f7203b81670c18fc9fee2a0ad707db0218))
* **deploy:** bump web to sha-ff564da ([811c446](https://github.com/vymalo/another-agentic-system/commit/811c44634bf885bd08e213c8efceabea0035f3f4))

## [0.55.1](https://github.com/vymalo/another-agentic-system/compare/v0.55.0...v0.55.1) (2026-12-24)


### Bug Fixes

* **orchestrator:** let a person pick their own model for a chat ([#1294](https://github.com/vymalo/another-agentic-system/issues/1294)) ([d4319a1](https://github.com/vymalo/another-agentic-system/commit/d4319a147dea8132edb6f413b0f1dcc0ae59dff3))
* **own-keys:** never leave a person's own model without saying so ([#1300](https://github.com/vymalo/another-agentic-system/issues/1300)) ([941ca91](https://github.com/vymalo/another-agentic-system/commit/941ca911e70b5c5defebed05ef07e32ab5ab0121))


### Refactoring

* **xtask:** move fifteen scenarios to Rust ([#1295](https://github.com/vymalo/another-agentic-system/issues/1295)) ([e1eeac3](https://github.com/vymalo/another-agentic-system/commit/e1eeac3aa9cb13f798c58cc9b6fc129d7e97f779))


### Tests

* **e2e:** eleven more scenarios are xtask jobs ([#1297](https://github.com/vymalo/another-agentic-system/issues/1297)) ([3c859bc](https://github.com/vymalo/another-agentic-system/commit/3c859bc7f8d2b3750a81ee1e8e91c0c7b7468a4e))
* **web:** run the admin area against the real Platform API ([#1299](https://github.com/vymalo/another-agentic-system/issues/1299)) ([a26705a](https://github.com/vymalo/another-agentic-system/commit/a26705ae8225af5bab082915221f5b96ae63a7cf))


### Chores

* **deploy:** bump orchestrator to sha-d4319a1 ([9d09cce](https://github.com/vymalo/another-agentic-system/commit/9d09cced0f27b6eb8753563dce5ecc92e2181df3))
* **deploy:** bump orchestrator to sha-e1eeac3 ([62d2204](https://github.com/vymalo/another-agentic-system/commit/62d220470470bc832e44477443a144bc05581747))
* **deploy:** bump web to sha-7919003 ([7237aeb](https://github.com/vymalo/another-agentic-system/commit/7237aeb5aba4200f9799abe39d88dead15c01a9e))
* **deploy:** bump web to sha-a26705a ([eb1065e](https://github.com/vymalo/another-agentic-system/commit/eb1065eb5164dd4c3e2436bd6fe3e291d3880b02))

## [0.55.0](https://github.com/vymalo/another-agentic-system/compare/v0.54.0...v0.55.0) (2026-12-23)


### Features

* **orchestrator:** wire people's own model keys, switched off by default ([194ad1b](https://github.com/vymalo/another-agentic-system/commit/194ad1b0faae111411f0fef3bcc8ce685b422a00))
* **web:** create and edit agents, access and deployment in the admin area (ADR 0045) ([#1281](https://github.com/vymalo/another-agentic-system/issues/1281)) ([67a0032](https://github.com/vymalo/another-agentic-system/commit/67a003274371cc83080cac4df4f01aa801b40b4c))


### Bug Fixes

* **agui:** end the wait of an approval at its answer ([#1292](https://github.com/vymalo/another-agentic-system/issues/1292)) ([7919003](https://github.com/vymalo/another-agentic-system/commit/7919003869bbf868d6c292f5005744ea00c4ae66))
* **web:** refuse an A2A image an environment with service account tokens (ADR 0045) ([#1283](https://github.com/vymalo/another-agentic-system/issues/1283)) ([8d79522](https://github.com/vymalo/another-agentic-system/commit/8d795228874630dc51a9af1309ab276637eadce2))
* **web:** say a blocked agent is stopped, and let the mock suspend it ([#1290](https://github.com/vymalo/another-agentic-system/issues/1290)) ([09be51c](https://github.com/vymalo/another-agentic-system/commit/09be51cf57a62601dc3f775b079b30359623fb27))


### Performance

* **embed:** read the log once when a live stream opens ([#1293](https://github.com/vymalo/another-agentic-system/issues/1293)) ([ba639f1](https://github.com/vymalo/another-agentic-system/commit/ba639f12b3b609f83a839d6b090ac86909af8acc))


### Refactoring

* **xtask:** move fifteen scenarios of the local stack to Rust ([#1282](https://github.com/vymalo/another-agentic-system/issues/1282)) ([670778b](https://github.com/vymalo/another-agentic-system/commit/670778b02a14a73b74f45d9beba3ad63742b1b9c))
* **xtask:** move sixteen more scenarios of the local stack to Rust ([#1287](https://github.com/vymalo/another-agentic-system/issues/1287)) ([314098f](https://github.com/vymalo/another-agentic-system/commit/314098fe6e0969a29db8341b24be8a6bb90a2db2))


### Tests

* **web:** make the remaining fixed waits wait for what they look for ([#1288](https://github.com/vymalo/another-agentic-system/issues/1288)) ([ae95757](https://github.com/vymalo/another-agentic-system/commit/ae957573c44ea2ac4ae36d373d1f1e8544a1c8ac))


### Continuous Integration

* put back the comments of coder-e2e.yml as they were in the release commit ([#1289](https://github.com/vymalo/another-agentic-system/issues/1289)) ([23f6feb](https://github.com/vymalo/another-agentic-system/commit/23f6feb06cc55a931647c3be56e0b5bfdc6e48a1))


### Chores

* **deploy:** bump orchestrator to sha-670778b ([3190427](https://github.com/vymalo/another-agentic-system/commit/319042793427907b94a13df8d323d126d85f2264))
* **deploy:** bump web to sha-670778b ([9c510b7](https://github.com/vymalo/another-agentic-system/commit/9c510b79b5de94544e602270cb9371e213b4d4c3))

## [0.54.0](https://github.com/vymalo/another-agentic-system/compare/v0.53.0...v0.54.0) (2026-12-23)


### ⚠ BREAKING CHANGES

* **orchestrator:** ModelKeyLine.models is a list of {name, label}. No client calls these procedures yet.

### Features

* **api:** say where a notification message came from ([#1230](https://github.com/vymalo/another-agentic-system/issues/1230)) ([bece7c7](https://github.com/vymalo/another-agentic-system/commit/bece7c7b369dad4c8b3b0378f9c9d7a351fd0223))
* **chart:** serve the Platform API under /v1 for the admin area ([#1246](https://github.com/vymalo/another-agentic-system/issues/1246)) ([58eeb02](https://github.com/vymalo/another-agentic-system/commit/58eeb02d656d4bea5ac3bce5118784ab9373a725))
* **keycloak:** add the dashboard's platform roles and composites ([#1245](https://github.com/vymalo/another-agentic-system/issues/1245)) ([3c1e5ec](https://github.com/vymalo/another-agentic-system/commit/3c1e5ec7b508449a2bb2663bf31456b50f3ebbcd))
* **limits:** hold agents' sandboxes to the sandbox limit rules ([#1264](https://github.com/vymalo/another-agentic-system/issues/1264)) ([ba8bc46](https://github.com/vymalo/another-agentic-system/commit/ba8bc467ec99646926a0d6aa8fc4161434a56dc7))
* **orchestrator:** name an own model own.&lt;provider&gt;.&lt;slug&gt; ([#1233](https://github.com/vymalo/another-agentic-system/issues/1233)) ([1faa141](https://github.com/vymalo/another-agentic-system/commit/1faa141d4eadc1a19223cc9cb51751e08204174b))
* **orchestrator:** report cloud agents that have no row here ([#1254](https://github.com/vymalo/another-agentic-system/issues/1254)) ([c508e5a](https://github.com/vymalo/another-agentic-system/commit/c508e5a53e1edc57a37abb5d3ad7e8e39b836014))
* **sdk:** codec-json, a default-on feature, so a CBOR-only build leaves the JSON codec out ([#1231](https://github.com/vymalo/another-agentic-system/issues/1231)) ([bfd1253](https://github.com/vymalo/another-agentic-system/commit/bfd12536b9ad6b2b879a040c721dbee2aa24891a))
* show a team member's reason when its turn fails ([#1249](https://github.com/vymalo/another-agentic-system/issues/1249)) ([9afc0ed](https://github.com/vymalo/another-agentic-system/commit/9afc0ed50667507786d943c99869bd18fbece29b))
* **web:** a read-only agents list in a new admin area (ADR 0045) ([#1244](https://github.com/vymalo/another-agentic-system/issues/1244)) ([5780d07](https://github.com/vymalo/another-agentic-system/commit/5780d0796567ab9fd7a8d3b32ca242d195befe29))
* **web:** view and edit agents, models and shared objects in the admin area (ADR 0045) ([#1269](https://github.com/vymalo/another-agentic-system/issues/1269)) ([8147393](https://github.com/vymalo/another-agentic-system/commit/8147393f5fc68af5a9eab25926fa8f92b0dc15ec))
* **web:** write a team member's failure reason in the Markdown export ([#1268](https://github.com/vymalo/another-agentic-system/issues/1268)) ([ae962e9](https://github.com/vymalo/another-agentic-system/commit/ae962e948e723cf1a25d939d3f5216fd5cdc2d2b))


### Bug Fixes

* **auth:** remember a DPoP proof until it has expired ([#1217](https://github.com/vymalo/another-agentic-system/issues/1217)) ([0be13bb](https://github.com/vymalo/another-agentic-system/commit/0be13bb46a53facab597818986616e33d4386385))
* close review findings left open in memory, OpenBao, config and agent-verify ([#1225](https://github.com/vymalo/another-agentic-system/issues/1225)) ([609b3c2](https://github.com/vymalo/another-agentic-system/commit/609b3c2309b40c9d82016be9f00b8f19fc0a8652))
* **config:** refuse a key that another secret of the file holds ([#1226](https://github.com/vymalo/another-agentic-system/issues/1226)) ([db09663](https://github.com/vymalo/another-agentic-system/commit/db09663c8e2f57ac5440636883ad6416cb1a8cf6))
* **config:** reserve /v1 and /admin for the edge and the admin area ([#1255](https://github.com/vymalo/another-agentic-system/issues/1255)) ([532ef9b](https://github.com/vymalo/another-agentic-system/commit/532ef9bdb7912105cb68eb26cd3e1cac95303936))
* **dev:** stop the team-lead script tripping the doom loop ([#1221](https://github.com/vymalo/another-agentic-system/issues/1221)) ([6ff19db](https://github.com/vymalo/another-agentic-system/commit/6ff19db82ff51ae954597c59feb509b39f1d7031))
* end push calls that cannot be made, and read a usage day as Postgres does ([#1218](https://github.com/vymalo/another-agentic-system/issues/1218)) ([99f8c04](https://github.com/vymalo/another-agentic-system/commit/99f8c046354be884b19ee7e37ceacf2e5b14984e))
* **limits:** hold a helper session's thread to its parent's token allowance ([#1274](https://github.com/vymalo/another-agentic-system/issues/1274)) ([3d0127b](https://github.com/vymalo/another-agentic-system/commit/3d0127b9d7a09ebee5119d677345f6c741853113))
* **orchestrator:** build blocks, sign-up and limits in worker processes ([#1222](https://github.com/vymalo/another-agentic-system/issues/1222)) ([757c982](https://github.com/vymalo/another-agentic-system/commit/757c98216b40f557aa4eda781e5bd5378b4e46c6))
* **orchestrator:** delete a person's cloud agents when their account is erased ([#1239](https://github.com/vymalo/another-agentic-system/issues/1239)) ([e83ff06](https://github.com/vymalo/another-agentic-system/commit/e83ff06c17eaa1f0dfa0c6fdf6ff20c910204823))
* **orchestrator:** erase a person's rows when their section is off ([#1229](https://github.com/vymalo/another-agentic-system/issues/1229)) ([757c982](https://github.com/vymalo/another-agentic-system/commit/757c98216b40f557aa4eda781e5bd5378b4e46c6))
* **orchestrator:** keep no cloud agent without a row after a lost create answer ([#1238](https://github.com/vymalo/another-agentic-system/issues/1238)) ([bef0c15](https://github.com/vymalo/another-agentic-system/commit/bef0c1566684abbc611f119b39700a51d1d4623e))
* small findings that review left open ([#1223](https://github.com/vymalo/another-agentic-system/issues/1223)) ([b0d3680](https://github.com/vymalo/another-agentic-system/commit/b0d3680d9334245074a7678cde66843589ed9e12))
* **store:** keep the owner on a purge row so the sweep erases their files ([#1227](https://github.com/vymalo/another-agentic-system/issues/1227)) ([9608071](https://github.com/vymalo/another-agentic-system/commit/9608071d00b6039bd75566ae9e05329bbe36ab70))
* **web:** keep a selection and an open step where the page redrew them, and fix the flaky web tests ([#1270](https://github.com/vymalo/another-agentic-system/issues/1270)) ([9547a75](https://github.com/vymalo/another-agentic-system/commit/9547a759fc03c9913fc2ac4c1f7d965601f0befd))
* **web:** say that deleting the account deletes the cloud agents ([#1237](https://github.com/vymalo/another-agentic-system/issues/1237)) ([41963b1](https://github.com/vymalo/another-agentic-system/commit/41963b114be69bed1ece9aaf3b1c5608663fb2e9))
* **web:** settle four review findings and one more of the same kind ([#1219](https://github.com/vymalo/another-agentic-system/issues/1219)) ([f0289e9](https://github.com/vymalo/another-agentic-system/commit/f0289e933202a142e0746e40a7ecd83062989dda))
* **web:** three small findings: failed sign-out, failed notification save, lost focus ([#1247](https://github.com/vymalo/another-agentic-system/issues/1247)) ([6039622](https://github.com/vymalo/another-agentic-system/commit/603962232c6550b15d9b3aed743d626db41e4c25))
* **workers:** keep the files a resumed thread writes while the age sweep erases ([#1228](https://github.com/vymalo/another-agentic-system/issues/1228)) ([3c326a7](https://github.com/vymalo/another-agentic-system/commit/3c326a7333a0140b4ade3b54ede8fd08ee644a36))


### Performance

* **web:** build the text for Read aloud on the press, not at every render ([#1271](https://github.com/vymalo/another-agentic-system/issues/1271)) ([ee28ad5](https://github.com/vymalo/another-agentic-system/commit/ee28ad50993f2059e237cfe8f2b9e7668175447b))
* **web:** draw the turns of a thread again only when their mentions change ([#1252](https://github.com/vymalo/another-agentic-system/issues/1252)) ([6a8bd92](https://github.com/vymalo/another-agentic-system/commit/6a8bd9237189a70236677e93e0ccbf5b73b63c0e))


### Refactoring

* **ci:** check the vendored coder files with cargo xtask ([#1216](https://github.com/vymalo/another-agentic-system/issues/1216)) ([833bc52](https://github.com/vymalo/another-agentic-system/commit/833bc52d4a50c43fa9c39c8aeb55599a820f2a67))
* **ci:** run the mock agent checks with cargo xtask ([#1214](https://github.com/vymalo/another-agentic-system/issues/1214)) ([1bf9a97](https://github.com/vymalo/another-agentic-system/commit/1bf9a97662969e75eaebdbfd5e87ba37fa0e46c7))
* **ci:** run the small helper scripts with cargo xtask ([#1224](https://github.com/vymalo/another-agentic-system/issues/1224)) ([3eb8d46](https://github.com/vymalo/another-agentic-system/commit/3eb8d46312e8b045709cec17f036660aa80a5afc))
* **xtask:** move ci-webhook and the stack isolation test to Rust ([#1275](https://github.com/vymalo/another-agentic-system/issues/1275)) ([0436a10](https://github.com/vymalo/another-agentic-system/commit/0436a10631f1b18701148b1e56d9c06f15ce6e35))
* **xtask:** move the chart's render checks to Rust and tighten the weak ones ([#1273](https://github.com/vymalo/another-agentic-system/issues/1273)) ([05e89c3](https://github.com/vymalo/another-agentic-system/commit/05e89c395f98179428680eadf125ab832a2daea3))
* **xtask:** port four bash scripts to cargo xtask ([#1243](https://github.com/vymalo/another-agentic-system/issues/1243)) ([8ad82ba](https://github.com/vymalo/another-agentic-system/commit/8ad82ba179fe0025f4266d21cae7a29872f94dc7))


### Documentation

* list ADRs 0126 to 0128 and say one database per install ([#1242](https://github.com/vymalo/another-agentic-system/issues/1242)) ([8e38429](https://github.com/vymalo/another-agentic-system/commit/8e384292f09d10363a6fbae968661058fdf6b01a))


### Tests

* **store:** keep the tests' btree_gin out of the schemas the sweep drops ([#1234](https://github.com/vymalo/another-agentic-system/issues/1234)) ([59e59de](https://github.com/vymalo/another-agentic-system/commit/59e59de301fc8be882de43ef9bc1fd34ad7d5cdc))
* **web:** hover Read aloud only when the answer has come to rest ([#1236](https://github.com/vymalo/another-agentic-system/issues/1236)) ([501f9e3](https://github.com/vymalo/another-agentic-system/commit/501f9e3ac6ef63ae375c9b72e44fb175d0ade3a3))
* **web:** look for what should not happen once it could have happened ([#1278](https://github.com/vymalo/another-agentic-system/issues/1278)) ([9392326](https://github.com/vymalo/another-agentic-system/commit/9392326e458b58bc7fc35f609f6aad017ce9585f))
* **web:** remove two races in the browser tests ([#1232](https://github.com/vymalo/another-agentic-system/issues/1232)) ([4ba7226](https://github.com/vymalo/another-agentic-system/commit/4ba7226a0b279ffbfbc8d6eb249feedb7327d22b))


### Continuous Integration

* build both Apple embed targets in one macOS job ([#1240](https://github.com/vymalo/another-agentic-system/issues/1240)) ([ffb1fda](https://github.com/vymalo/another-agentic-system/commit/ffb1fdaec15f5f0e755e5be59c2ce2f0dd7d3840))
* close gaps that review found in the guardrails ([#1220](https://github.com/vymalo/another-agentic-system/issues/1220)) ([efedc28](https://github.com/vymalo/another-agentic-system/commit/efedc2883fa643e295e803ca31ba6903118b4e12))


### Chores

* **deploy:** bump orchestrator to sha-1bf9a97 ([8e0546a](https://github.com/vymalo/another-agentic-system/commit/8e0546a4c4d35d152405493f90a35082ac567de0))
* **deploy:** bump searxng-mcp to sha-efedc28 ([69db472](https://github.com/vymalo/another-agentic-system/commit/69db47296d37f7d5cd495556938ced9b70bd82a0))
* **deploy:** bump web to sha-1faa141 ([3eacfa8](https://github.com/vymalo/another-agentic-system/commit/3eacfa8dbd20e18f05f7559e4c8b52dbe15a119e))
* **deploy:** bump web to sha-3eb8d46 ([473dc5a](https://github.com/vymalo/another-agentic-system/commit/473dc5a746db4679b1f49f53ff0796ae0e25657e))
* **deploy:** bump web to sha-41963b1 ([fcb7415](https://github.com/vymalo/another-agentic-system/commit/fcb74154e32a85fdf9a84e8c4d58b2f172cb75a6))

## [0.53.0](https://github.com/vymalo/another-agentic-system/compare/v0.52.0...v0.53.0) (2026-12-20)


### ⚠ BREAKING CHANGES

* **api:** `githubCall` and the enum `GithubCall` are removed from `CloudAgent` and `CloudAgentForm`. An app built with the 0.52.0 contract is refused (415) on `createCloudAgent`, `updateCloudAgent` and `listMyCloudAgents` until it updates; its generation is pruned from the contract lock.

### Features

* **api:** a kind and a source on every message, and every GitHub trigger makes a GitHub run ([#1213](https://github.com/vymalo/another-agentic-system/issues/1213)) ([df210dc](https://github.com/vymalo/another-agentic-system/commit/df210dc1f15559bf4a1ccf40a76e6efc82d39640))


### Refactoring

* **rpc:** serve chat.cstack as four transport modules behind one front router ([#1210](https://github.com/vymalo/another-agentic-system/issues/1210)) ([89ba5fa](https://github.com/vymalo/another-agentic-system/commit/89ba5fa8c6e4a3274d9c62b12886ae090814d42f))


### Build System

* **rpc:** drop the opt-level 1 override now that the dispatchers are split ([#1212](https://github.com/vymalo/another-agentic-system/issues/1212)) ([77bc19d](https://github.com/vymalo/another-agentic-system/commit/77bc19dea599c880ea3527d0f7b638191d597212))


### Chores

* **deploy:** bump orchestrator to sha-77bc19d ([48e025b](https://github.com/vymalo/another-agentic-system/commit/48e025b0b127f4c3c3556917a172104f733afd73))
* **deploy:** bump orchestrator to sha-89ba5fa ([5cd5a73](https://github.com/vymalo/another-agentic-system/commit/5cd5a73d2571af9b247937a2f66430603cc06e07))
* **deploy:** bump web to sha-89ba5fa ([22d1e28](https://github.com/vymalo/another-agentic-system/commit/22d1e2878347caaf69d4ec509e9f9ffc92228321))

## [0.52.0](https://github.com/vymalo/another-agentic-system/compare/v0.51.0...v0.52.0) (2026-12-20)


### Features

* **api:** a role and a GitHub-call setting for a person's cloud agent ([#1209](https://github.com/vymalo/another-agentic-system/issues/1209)) ([82a627a](https://github.com/vymalo/another-agentic-system/commit/82a627a3f403c433b0f0dabb36ede3e0f0145978))
* **orchestrator:** a person's own model key, write only ([#1201](https://github.com/vymalo/another-agentic-system/issues/1201)) ([13c1804](https://github.com/vymalo/another-agentic-system/commit/13c18047ae6ffe3d36f87adca32de531947c3fe0))
* **web:** preview a PDF in the file card ([#1187](https://github.com/vymalo/another-agentic-system/issues/1187)) ([fd310b8](https://github.com/vymalo/another-agentic-system/commit/fd310b8225980f85ee98dbf4a8987f9c46a82a95))


### Bug Fixes

* **coder:** vendor adam's git-data mock-github mapping and check the mock whole ([#1205](https://github.com/vymalo/another-agentic-system/issues/1205)) ([5db457b](https://github.com/vymalo/another-agentic-system/commit/5db457b1d0992c638517aed5c4d77b24f4e34cff))
* **orchestrator:** rename the model key lock column so the no-key-column test passes ([#1206](https://github.com/vymalo/another-agentic-system/issues/1206)) ([557a427](https://github.com/vymalo/another-agentic-system/commit/557a427f036da0585b9fff4911f431fc6b9d895a))


### Refactoring

* **tools:** port the upload e2e to cargo xtask ([#1207](https://github.com/vymalo/another-agentic-system/issues/1207)) ([231e290](https://github.com/vymalo/another-agentic-system/commit/231e290aefe3979b82c82dd0d88d887064465fc4))


### Tests

* **dev:** upload e2e, the real coder shares an 11 MiB file by an upload slot to RustFS ([#1197](https://github.com/vymalo/another-agentic-system/issues/1197)) ([37b67cb](https://github.com/vymalo/another-agentic-system/commit/37b67cb5a0bdf97a914e8d4333614f6e76d1ff69))
* **rpc:** keep each dispatcher module's stack under 1 MiB ([#1208](https://github.com/vymalo/another-agentic-system/issues/1208)) ([3e55956](https://github.com/vymalo/another-agentic-system/commit/3e5595629783821a4d1f119068f56890c7438b49))


### Chores

* **coder:** move the coder image and the vendored mocks to adam v0.40.0 ([#1203](https://github.com/vymalo/another-agentic-system/issues/1203)) ([120442d](https://github.com/vymalo/another-agentic-system/commit/120442d392563ad47f1e8b084be8ce0259a56e31))
* **deploy:** bump web to sha-fd310b8 ([85d21cb](https://github.com/vymalo/another-agentic-system/commit/85d21cbf0353c5da7e5f7bf827b297f4bfc464c7))

## [0.51.0](https://github.com/vymalo/another-agentic-system/compare/v0.50.0...v0.51.0) (2026-12-19)


### Features

* **api:** a thread of the kind hook for the runs a GitHub App webhook started ([#1196](https://github.com/vymalo/another-agentic-system/issues/1196)) ([93e54db](https://github.com/vymalo/another-agentic-system/commit/93e54dbb47a17af9998debf9b54e208ea9df8c56))
* **chart:** check the lease Redis CA, expose the sharing rate limit, refuse unknown person agents ([#1193](https://github.com/vymalo/another-agentic-system/issues/1193)) ([7650e8f](https://github.com/vymalo/another-agentic-system/commit/7650e8f5b5d0009131e367ebb8f8cfae5f5c9ee6))
* **web:** pick the redirect members of a hand-off from the team's card ([#1194](https://github.com/vymalo/another-agentic-system/issues/1194)) ([bdc0881](https://github.com/vymalo/another-agentic-system/commit/bdc088129aabde042c2ed3f7babb32567789e4b1))


### Bug Fixes

* **config:** --check reads the CA file of sharing.rateLimit.redis ([#1195](https://github.com/vymalo/another-agentic-system/issues/1195)) ([3f81523](https://github.com/vymalo/another-agentic-system/commit/3f81523f8b5ebe46985dbb5d52ececfdd48e8abf))
* **deps:** move adam to v0.40.0 for the group-kill fix ([#1200](https://github.com/vymalo/another-agentic-system/issues/1200)) ([23de924](https://github.com/vymalo/another-agentic-system/commit/23de924d85cff433bf66290a9822aa7089d7e2c0))
* **rpc:** lock the contract, so a field added later does not refuse installed clients ([#1199](https://github.com/vymalo/another-agentic-system/issues/1199)) ([1488f86](https://github.com/vymalo/another-agentic-system/commit/1488f866fb5e5d5f0b9fc689a30810f1fefb8a0c))
* **rpc:** record the contract of the hook threads in the contract lock ([#1202](https://github.com/vymalo/another-agentic-system/issues/1202)) ([063563f](https://github.com/vymalo/another-agentic-system/commit/063563f13142552a00baba93cc5d8c0084ca5ccf))


### Documentation

* push titles for Android and ntfy; Idle edge in the verify states ([#1191](https://github.com/vymalo/another-agentic-system/issues/1191)) ([f5d63b1](https://github.com/vymalo/another-agentic-system/commit/f5d63b1713311b6d9b966a1b3c1b906919363bf0))
* **roadmap:** epic counts verified on 2026-12-19 ([#1192](https://github.com/vymalo/another-agentic-system/issues/1192)) ([d3dda83](https://github.com/vymalo/another-agentic-system/commit/d3dda83d6a0556f2070a50da5ec07f9b4926270e))


### Tests

* **orchestrator:** probe the bucket the racing charges leave ([#1190](https://github.com/vymalo/another-agentic-system/issues/1190)) ([98e6f4b](https://github.com/vymalo/another-agentic-system/commit/98e6f4baccf3a2182cee94662f66bc12bf056e74))


### Continuous Integration

* fail an incompatible schema or golden change without a version note ([#1189](https://github.com/vymalo/another-agentic-system/issues/1189)) ([8abafbe](https://github.com/vymalo/another-agentic-system/commit/8abafbe706601e8099532f5477a07fd4b3186057))


### Chores

* **deploy:** bump web to sha-1488f86 ([87b9e77](https://github.com/vymalo/another-agentic-system/commit/87b9e779818c6842f8c3e3cab8b6f8c0711eca89))
* **deploy:** bump web to sha-a865ad5 ([eeaba00](https://github.com/vymalo/another-agentic-system/commit/eeaba0097e02e47eec957c6728efd520edb6878e))
* **deploy:** bump web to sha-bdc0881 ([da149ab](https://github.com/vymalo/another-agentic-system/commit/da149aba901fb67fc4a45139f16df6de31dac6fc))

## [0.50.0](https://github.com/vymalo/another-agentic-system/compare/v0.49.0...v0.50.0) (2026-12-19)


### Features

* **app:** transcribe a voice note for the agent and keep the file attached ([#1177](https://github.com/vymalo/another-agentic-system/issues/1177)) ([ab85167](https://github.com/vymalo/another-agentic-system/commit/ab85167830f519686249557f77b6203e9e444224))
* **orchestrator:** add and remove a member of a running team, and say the roster on a thread ([#1180](https://github.com/vymalo/another-agentic-system/issues/1180)) ([7cdb60b](https://github.com/vymalo/another-agentic-system/commit/7cdb60b32c57c4bc43d2f11cba59fd60dadd7ec5))
* **orchestrator:** comments and pins on a thread, with the agent's comment tools ([#1183](https://github.com/vymalo/another-agentic-system/issues/1183)) ([11893fe](https://github.com/vymalo/another-agentic-system/commit/11893feb779c10d50f7551fd78785f43c1872f65))
* **orchestrator:** serve a skills catalogue for Kombis ([#1179](https://github.com/vymalo/another-agentic-system/issues/1179)) ([5f943e8](https://github.com/vymalo/another-agentic-system/commit/5f943e8ad77639902df8017085dca1f4ae57fa76))
* Redis backend for the public limiter; idle push at urgency normal ([#1155](https://github.com/vymalo/another-agentic-system/issues/1155)) ([6b4ae52](https://github.com/vymalo/another-agentic-system/commit/6b4ae520b1802859f16cead1e4b402b1099040ed))
* **schedules:** per-firing in-flight marks, 45 s lease, missed backfill, named stale limit ([#1156](https://github.com/vymalo/another-agentic-system/issues/1156)) ([1fb1286](https://github.com/vymalo/another-agentic-system/commit/1fb12867ded7c81a1f1d94455289a0a222e8c6f7))
* **web:** a Linked accounts page for the GitHub link ([#1152](https://github.com/vymalo/another-agentic-system/issues/1152)) ([0ff2e0d](https://github.com/vymalo/another-agentic-system/commit/0ff2e0d72f5766b65e6fbead23c839358eb9c3ce))
* **web:** upload a file for a file question through uploadAttachment ([#1186](https://github.com/vymalo/another-agentic-system/issues/1186)) ([71fbac3](https://github.com/vymalo/another-agentic-system/commit/71fbac3f6b96353f0bae3a4fda39a585a9472adb))


### Bug Fixes

* **api:** a temporary chat is in no thread listing ([#1176](https://github.com/vymalo/another-agentic-system/issues/1176)) ([fa08682](https://github.com/vymalo/another-agentic-system/commit/fa08682678711e98a05f680f751d752cbbd7355d))
* **config:** pin the marketplace skill cap and drop a key-shaped test literal ([#1181](https://github.com/vymalo/another-agentic-system/issues/1181)) ([99ef712](https://github.com/vymalo/another-agentic-system/commit/99ef7122392bdcdee586e9fac3df00b9a0d8dc8a))
* **orchestrator:** give voice note transcription its own timeout ([#1178](https://github.com/vymalo/another-agentic-system/issues/1178)) ([76f6bd7](https://github.com/vymalo/another-agentic-system/commit/76f6bd74fcbc931ff0a526f09e388605c0e79351))
* **orchestrator:** repair every check red on main after [#1164](https://github.com/vymalo/another-agentic-system/issues/1164) and [#1166](https://github.com/vymalo/another-agentic-system/issues/1166) ([#1174](https://github.com/vymalo/another-agentic-system/issues/1174)) ([ce2866f](https://github.com/vymalo/another-agentic-system/commit/ce2866fcac101c43ea0ec1b0a485b51aebae614d))
* **orchestrator:** say an agent's words once when they follow an approval's answer with no working status ([#1182](https://github.com/vymalo/another-agentic-system/issues/1182)) ([ef77448](https://github.com/vymalo/another-agentic-system/commit/ef774484bad274a09458a59b9cfd9d2e23d59426))
* **store-sqlite:** read the search rank by name, not by column number ([#1172](https://github.com/vymalo/another-agentic-system/issues/1172)) ([4592fd9](https://github.com/vymalo/another-agentic-system/commit/4592fd97473b1c22a13eb714f1ff8c1824359ec1))
* **web:** capture stills with animations allowed so a slow runner draws the repainted page ([#1188](https://github.com/vymalo/another-agentic-system/issues/1188)) ([a865ad5](https://github.com/vymalo/another-agentic-system/commit/a865ad5432cec2ee5b74e191e222b3573303ba9b))
* **web:** the mock lists the skills catalogue routes in the orchestrator's order ([#1184](https://github.com/vymalo/another-agentic-system/issues/1184)) ([d14b968](https://github.com/vymalo/another-agentic-system/commit/d14b968632bb328e210ed77ea42a22d416a510b6))


### Documentation

* **roadmap:** correct stale rows on 2026-12-19 ([#1185](https://github.com/vymalo/another-agentic-system/issues/1185)) ([305f18e](https://github.com/vymalo/another-agentic-system/commit/305f18e11735aee23e5c6806b73d7d93d0dc7a5d))


### Tests

* **chart:** config-check also renders the links.github features ([#1158](https://github.com/vymalo/another-agentic-system/issues/1158)) ([8fa5c21](https://github.com/vymalo/another-agentic-system/commit/8fa5c21b8eca74a4269e42407d937d5ce117303c))


### Chores

* **deploy:** bump orchestrator to sha-1fb1286 ([7705a5e](https://github.com/vymalo/another-agentic-system/commit/7705a5eb24f3c5cdca867ad3cc606f4bc5e1e260))
* **deploy:** bump orchestrator to sha-6b4ae52 ([30f37f5](https://github.com/vymalo/another-agentic-system/commit/30f37f5bbd7767a92573c72f0a4eeeb07d5b1a74))
* **deploy:** bump web to sha-1fb1286 ([ed83dc9](https://github.com/vymalo/another-agentic-system/commit/ed83dc917073ee41f4c7dbe3dcd0072965dd8f8a))
* **deploy:** bump web to sha-71fbac3 ([9aae194](https://github.com/vymalo/another-agentic-system/commit/9aae194606c4d1e3cb15c319827a19184374481d))
* **deploy:** bump web to sha-d14b968 ([7221a67](https://github.com/vymalo/another-agentic-system/commit/7221a672d6edca3af08c1a3775871d80167c5fa8))
* **deploy:** bump web to sha-d4fbefa ([f3f962e](https://github.com/vymalo/another-agentic-system/commit/f3f962e533752f969e27a4cf9fb3856f6ec3ed1d))

## [0.49.0](https://github.com/vymalo/another-agentic-system/compare/v0.48.1...v0.49.0) (2026-12-18)


### Features

* **agui:** say a run that waits on a busy model as a vymalo.limit activity ([#1167](https://github.com/vymalo/another-agentic-system/issues/1167)) ([3c5604a](https://github.com/vymalo/another-agentic-system/commit/3c5604a27adb0aec6d1aa634d971e054703b631e))
* **agui:** the steps view's fields: canWrite, a message's sources, the files a run changed ([#1169](https://github.com/vymalo/another-agentic-system/issues/1169)) ([d689476](https://github.com/vymalo/another-agentic-system/commit/d68947674a1d1161263be54c59ad64f89715d07a))
* **api:** one main thread for each person and agent, opened by openMainThread ([#1164](https://github.com/vymalo/another-agentic-system/issues/1164)) ([d4fbefa](https://github.com/vymalo/another-agentic-system/commit/d4fbefa8598bff9748ea8301fd065fafe9e31c5e))
* **chart:** render person, refuse memory lease limit with replicas, mount the lease Redis CA ([#1157](https://github.com/vymalo/another-agentic-system/issues/1157)) ([c4b288b](https://github.com/vymalo/another-agentic-system/commit/c4b288b40b9a6fe93106aa295cc484a77616d2c8))
* **files:** a voice note is audio/ogg, read from its Ogg page ([#1168](https://github.com/vymalo/another-agentic-system/issues/1168)) ([ca65add](https://github.com/vymalo/another-agentic-system/commit/ca65add2e1e74331145678f73e028ba695bcd506))
* **webhook:** a GitHub App's webhooks, checked, deduped, limited and stored in the inbox ([#1162](https://github.com/vymalo/another-agentic-system/issues/1162)) ([5caa0aa](https://github.com/vymalo/another-agentic-system/commit/5caa0aaade0bae26a7883856cfe03ae8100615ae))
* **webhook:** mount the GitHub App webhooks and route each event to its owner's Kombi ([#1166](https://github.com/vymalo/another-agentic-system/issues/1166)) ([e846fe1](https://github.com/vymalo/another-agentic-system/commit/e846fe1027a49e9e621372ac4a78d7975e4fde62))


### Bug Fixes

* **orchestrator:** commit the lockfile of the cratestack 0.25.0 move, and make cbor-field-paths an orch-sdk feature ([#1161](https://github.com/vymalo/another-agentic-system/issues/1161)) ([6f1f73c](https://github.com/vymalo/another-agentic-system/commit/6f1f73cadb68d3ad2c1ebb9f0cd6aff84137495f))


### Documentation

* **roadmap:** re-read the milestone epic counts ([#1153](https://github.com/vymalo/another-agentic-system/issues/1153)) ([e347873](https://github.com/vymalo/another-agentic-system/commit/e347873ac4be20bd265a21f19d4813a434c92e64))
* the webhooks ADR is 0136, not 0135 ([#1165](https://github.com/vymalo/another-agentic-system/issues/1165)) ([356dd32](https://github.com/vymalo/another-agentic-system/commit/356dd3237a6f7400a01d34568cfab8f2de6e813b))

## [0.48.1](https://github.com/vymalo/another-agentic-system/compare/v0.48.0...v0.48.1) (2026-12-18)


### Bug Fixes

* count 82 migrations and repair the chart's links config link (main red) ([#1146](https://github.com/vymalo/another-agentic-system/issues/1146)) ([40dd3bf](https://github.com/vymalo/another-agentic-system/commit/40dd3bf3ceb3842bf4b9f0805d0986e33213b38b))


### Documentation

* **api:** rewrite nine API folders by hand to pages of 400 tokens or fewer ([#1143](https://github.com/vymalo/another-agentic-system/issues/1143)) ([7373a97](https://github.com/vymalo/another-agentic-system/commit/7373a97975ebc10edcabc213fdfc94a9f7b07d85))
* **roadmap:** re-check every row against main on 2026-12-18 ([#1150](https://github.com/vymalo/another-agentic-system/issues/1150)) ([61d278a](https://github.com/vymalo/another-agentic-system/commit/61d278ac64242720c1ce3cd3dfa4944a02c7e76d))

## [0.48.0](https://github.com/vymalo/another-agentic-system/compare/v0.47.0...v0.48.0) (2026-12-18)


### Features

* **orchestrator:** an idle team pushes `idle` and returns to idle after its gate ([#1142](https://github.com/vymalo/another-agentic-system/issues/1142)) ([de55062](https://github.com/vymalo/another-agentic-system/commit/de550623065c627c0eed6a60c39a9823bde03b3f))
* **orchestrator:** the public sharing limiter is on the RateLimiter port ([#1144](https://github.com/vymalo/another-agentic-system/issues/1144)) ([5f31565](https://github.com/vymalo/another-agentic-system/commit/5f31565d2acda14df9fa0d105901cbd0837c19fe))
* **schedules:** close the erase race for agent-kept firings, stop a missed one-time schedule as missed ([#1140](https://github.com/vymalo/another-agentic-system/issues/1140)) ([e4c5db9](https://github.com/vymalo/another-agentic-system/commit/e4c5db9851ab27f5be59f7e5c59f44dbff873591))


### Documentation

* **api:** rewrite the UI catalog and configuration pages by hand ([#1141](https://github.com/vymalo/another-agentic-system/issues/1141)) ([c101193](https://github.com/vymalo/another-agentic-system/commit/c10119367c6e43a5db79445f70f7113671bbd3e3))

## [0.47.0](https://github.com/vymalo/another-agentic-system/compare/v0.46.2...v0.47.0) (2026-12-18)


### Features

* **chart:** render the GitHub link and lease config (orchestrator.links.github) ([#1139](https://github.com/vymalo/another-agentic-system/issues/1139)) ([fdb651a](https://github.com/vymalo/another-agentic-system/commit/fdb651a642cad60afd88dda8bde264fcd2483ead))


### Documentation

* **api:** cut 20 extension and team API pages to 400 tokens or fewer ([#1136](https://github.com/vymalo/another-agentic-system/issues/1136)) ([7811ba4](https://github.com/vymalo/another-agentic-system/commit/7811ba4c679c1669cbf1248e5ca349e75c4812bf))

## [0.46.2](https://github.com/vymalo/another-agentic-system/compare/v0.46.1...v0.46.2) (2026-12-18)


### Documentation

* **api:** cut the pages of the API subfolders to 400 tokens ([#1130](https://github.com/vymalo/another-agentic-system/issues/1130)) ([0cdc112](https://github.com/vymalo/another-agentic-system/commit/0cdc112cf6fb7c6aaf0d82e097a32d9ba8c0cb3d))
* **orchestrator:** keep every page at most 400 tokens ([#1129](https://github.com/vymalo/another-agentic-system/issues/1129)) ([54870bd](https://github.com/vymalo/another-agentic-system/commit/54870bdb2ac6838281bd44985d97ec2bd95ed8e9))

## [0.46.1](https://github.com/vymalo/another-agentic-system/compare/v0.46.0...v0.46.1) (2026-12-18)


### Bug Fixes

* **dev:** sign the summary run of the team-lead e2e ([#1122](https://github.com/vymalo/another-agentic-system/issues/1122)) ([8bf77b1](https://github.com/vymalo/another-agentic-system/commit/8bf77b14ee3e35b5352d144c23a729eeb0fb9766))


### Refactoring

* **tools:** add xtask and port the repository-rule checks ([#1119](https://github.com/vymalo/another-agentic-system/issues/1119)) ([8b36705](https://github.com/vymalo/another-agentic-system/commit/8b3670508943f905e023672e04eb3b55df1e5a6a))
* **tools:** port the CI helper scripts to cargo xtask (group 1) ([#1121](https://github.com/vymalo/another-agentic-system/issues/1121)) ([bbcc520](https://github.com/vymalo/another-agentic-system/commit/bbcc52049d75468c2ba87aa0e84ced8b8ffb678f))
* **tools:** port the CI plumbing scripts to cargo xtask (group 2) ([#1123](https://github.com/vymalo/another-agentic-system/issues/1123)) ([63cf4ee](https://github.com/vymalo/another-agentic-system/commit/63cf4ee7c8e92208b024d023f212b46766416a29))
* **tools:** port the config and chart checks to cargo xtask (group 3) ([#1124](https://github.com/vymalo/another-agentic-system/issues/1124)) ([6f68cd1](https://github.com/vymalo/another-agentic-system/commit/6f68cd1ea2b70ba2478bd0e8e7ec92d71eeb6211))
* **tools:** port the kagent and spike cluster scripts to cargo xtask (group 4) ([#1125](https://github.com/vymalo/another-agentic-system/issues/1125)) ([96026d7](https://github.com/vymalo/another-agentic-system/commit/96026d706a37deffb514673e975b98576ba7bfc8))


### Documentation

* **api:** cut the top-level API pages to 400 tokens or fewer ([#1127](https://github.com/vymalo/another-agentic-system/issues/1127)) ([eef6e27](https://github.com/vymalo/another-agentic-system/commit/eef6e2741bbb6e010ab6c907c1848ec72e6e7fd3))
* datasheet cards for the README and the docs home page ([#1126](https://github.com/vymalo/another-agentic-system/issues/1126)) ([4feb5a9](https://github.com/vymalo/another-agentic-system/commit/4feb5a9d922481dfbe55b9db665009f237e24e06))
* **roadmap:** a preview of a large thread file ([#1117](https://github.com/vymalo/another-agentic-system/issues/1117)) ([735580d](https://github.com/vymalo/another-agentic-system/commit/735580dfa8303eed5db289e1bc99482e5a3814c2))


### Chores

* **deploy:** bump orchestrator to sha-63cf4ee ([c0d3470](https://github.com/vymalo/another-agentic-system/commit/c0d34702863cb24d9f43d2a2c2c29b920d27dbea))
* **deploy:** bump orchestrator to sha-6f68cd1 ([0964bfb](https://github.com/vymalo/another-agentic-system/commit/0964bfbe573648c5d85a145c29b4c4eb0ee79f66))
* **deploy:** bump orchestrator to sha-8b36705 ([f9992bd](https://github.com/vymalo/another-agentic-system/commit/f9992bd97c9b97e79f4a63aa82e0f0be2c701133))
* **deploy:** bump orchestrator to sha-96026d7 ([e686fca](https://github.com/vymalo/another-agentic-system/commit/e686fcaaf9e9ba0ab610407660785d3e88e7e122))
* **deploy:** bump searxng-mcp to sha-63cf4ee ([b79f17e](https://github.com/vymalo/another-agentic-system/commit/b79f17e85934c587caa6c553ad105098c4fee8ea))
* **deploy:** bump searxng-mcp to sha-bbcc520 ([4d283e2](https://github.com/vymalo/another-agentic-system/commit/4d283e22e32216fcdb17f05f5a1ca1bc1ff84904))
* **deploy:** bump web to sha-39d523e ([f6221e5](https://github.com/vymalo/another-agentic-system/commit/f6221e5333c1e0a0b154d6cc2511a3a4e02806ef))
* **deploy:** bump web to sha-63cf4ee ([348ac42](https://github.com/vymalo/another-agentic-system/commit/348ac428bf46ee1d6663b1bf98d4bb5ab878c217))
* **deploy:** bump web to sha-6f68cd1 ([895b360](https://github.com/vymalo/another-agentic-system/commit/895b3607c6ab39267162ce4037e14ee2e0978e57))
* **deploy:** bump web to sha-bbcc520 ([3ec0186](https://github.com/vymalo/another-agentic-system/commit/3ec01861e8927223c9a97cfa0302ae6ff23115a4))

## [0.46.0](https://github.com/vymalo/another-agentic-system/compare/v0.45.0...v0.46.0) (2026-12-16)


### Features

* **orchestrator:** a metrics reference page; counters for API keys and schedule firings ([#1109](https://github.com/vymalo/another-agentic-system/issues/1109)) ([5a0d876](https://github.com/vymalo/another-agentic-system/commit/5a0d876412af856bb175e9e9357adacf790e7f02))
* **orchestrator:** push an idle team and run the gate when it pushed work ([#1101](https://github.com/vymalo/another-agentic-system/issues/1101)) ([ec52990](https://github.com/vymalo/another-agentic-system/commit/ec52990b54007e5bc182a03a7adba3a7ac0ea363))
* **orchestrator:** skip the stale slot after a lift, pause agent schedules on a block, show the block message (sys[#295](https://github.com/vymalo/another-agentic-system/issues/295)) ([#1087](https://github.com/vymalo/another-agentic-system/issues/1087)) ([be83a1d](https://github.com/vymalo/another-agentic-system/commit/be83a1d6898ae2cc4a2dffa6891054373fbc235d))
* **web:** a keys page with revoke; name the stale-roles limit ([#1113](https://github.com/vymalo/another-agentic-system/issues/1113)) ([39d523e](https://github.com/vymalo/another-agentic-system/commit/39d523e4f56030b1950472aeb3146ef841a6d592))


### Bug Fixes

* **agui-projection:** draw a team's settling note as the orchestrator's, not as an extra lead ([#1108](https://github.com/vymalo/another-agentic-system/issues/1108)) ([0486639](https://github.com/vymalo/another-agentic-system/commit/0486639e416ee480429d595217e71e7aebb47e4b))


### Documentation

* **dev:** a team lead that reads its thread and its summary on the local stack ([#1112](https://github.com/vymalo/another-agentic-system/issues/1112)) ([41f057d](https://github.com/vymalo/another-agentic-system/commit/41f057dc205101c274d2fc4fabcda742e8f56025))


### Build System

* **orchestrator:** build orch-rpc at opt-level 1 in debug ([#1107](https://github.com/vymalo/another-agentic-system/issues/1107)) ([2fb03aa](https://github.com/vymalo/another-agentic-system/commit/2fb03aa91d97f6bb308a932736a8b946bc8c4925))

## [0.45.0](https://github.com/vymalo/another-agentic-system/compare/v0.44.0...v0.45.0) (2026-12-16)


### Features

* **chart:** auth.followRoles.maxAgeHours as a chart value ([#1111](https://github.com/vymalo/another-agentic-system/issues/1111)) ([d254ab2](https://github.com/vymalo/another-agentic-system/commit/d254ab2c75ea7d3e7b82f0f19745a81ab0650809))
* **dev:** prove a push notification end to end on the local stack (N8, [#384](https://github.com/vymalo/another-agentic-system/issues/384)) ([#1092](https://github.com/vymalo/another-agentic-system/issues/1092)) ([30182c6](https://github.com/vymalo/another-agentic-system/commit/30182c6860e9f7aa3159ddbc657ce2946ebfbaa8))
* **orchestrator:** a block also stops running jobs, schedules and account erasure (sys[#295](https://github.com/vymalo/another-agentic-system/issues/295)) ([#1082](https://github.com/vymalo/another-agentic-system/issues/1082)) ([c146b38](https://github.com/vymalo/another-agentic-system/commit/c146b38d398f42dab005e3679d0c3e3ca7e80f81))
* **orchestrator:** a person's own memory notes and grants, off by default ([#337](https://github.com/vymalo/another-agentic-system/issues/337) M1) ([#1071](https://github.com/vymalo/another-agentic-system/issues/1071)) ([b618df1](https://github.com/vymalo/another-agentic-system/commit/b618df132b676a76d08d1b6372c62614e6306074))
* **orchestrator:** a schedule records the credential it was made with (API key roles S3, [#414](https://github.com/vymalo/another-agentic-system/issues/414)) ([#1090](https://github.com/vymalo/another-agentic-system/issues/1090)) ([0971cd5](https://github.com/vymalo/another-agentic-system/commit/0971cd564c942bb03d60a6de6a4d5fcc3af26330))
* **orchestrator:** a temporary chat, erased 24 hours after its last activity ([#335](https://github.com/vymalo/another-agentic-system/issues/335) slice 13) ([#1069](https://github.com/vymalo/another-agentic-system/issues/1069)) ([ab0c236](https://github.com/vymalo/another-agentic-system/commit/ab0c23655df576f209d377eba473d45fd72ff443))
* **orchestrator:** an idle thread state for a stopped, expired or continued team ([#377](https://github.com/vymalo/another-agentic-system/issues/377), [#1049](https://github.com/vymalo/another-agentic-system/issues/1049)) ([#1093](https://github.com/vymalo/another-agentic-system/issues/1093)) ([f00e980](https://github.com/vymalo/another-agentic-system/commit/f00e980a5e2aa1ebc117da9a64e08d380295d8fc))
* **orchestrator:** choose the roles of an API key, snapshot or follow (API key roles S2, [#430](https://github.com/vymalo/another-agentic-system/issues/430)) ([#1088](https://github.com/vymalo/another-agentic-system/issues/1088)) ([cc98877](https://github.com/vymalo/another-agentic-system/commit/cc988771f25945681cd9fe672ca1e8bc22505cc9))
* **orchestrator:** import our own export file as a thread an agent continues ([#335](https://github.com/vymalo/another-agentic-system/issues/335) I1) ([#1067](https://github.com/vymalo/another-agentic-system/issues/1067)) ([4ed31f4](https://github.com/vymalo/another-agentic-system/commit/4ed31f460779a3901cfc2db29dd5d181d92d0fac))
* **orchestrator:** keep the roles a person was last seen with (API key roles S1, [#430](https://github.com/vymalo/another-agentic-system/issues/430)) ([#1086](https://github.com/vymalo/another-agentic-system/issues/1086)) ([2fe7241](https://github.com/vymalo/another-agentic-system/commit/2fe72413e22e6e1f1d6dd45eefa5222f73c963ce))
* **orchestrator:** lease a person's GitHub token to the agent that runs the job (sys[#279](https://github.com/vymalo/another-agentic-system/issues/279), ADR 0064) ([#1062](https://github.com/vymalo/another-agentic-system/issues/1062)) ([26e2398](https://github.com/vymalo/another-agentic-system/commit/26e2398535be06c7aa16c73428bc9162e04627f1))
* **orchestrator:** pause defers a run to the turn of its window; a run that crosses a limit is stopped mid-run ([#282](https://github.com/vymalo/another-agentic-system/issues/282)) ([#1094](https://github.com/vymalo/another-agentic-system/issues/1094)) ([2f4c6d5](https://github.com/vymalo/another-agentic-system/commit/2f4c6d55a9064b7fffa43e29c5b483d30927700c))
* **orchestrator:** person-made schedules follow the person, stop first on erase, reap at the agent (API key roles S5, [#414](https://github.com/vymalo/another-agentic-system/issues/414)) ([#1096](https://github.com/vymalo/another-agentic-system/issues/1096)) ([d05fd95](https://github.com/vymalo/another-agentic-system/commit/d05fd95898ab058822abc9231dae6de76bd427de))
* **orchestrator:** renew a GitHub token lease without a fresh assertion and rate limit lease keys ([#1084](https://github.com/vymalo/another-agentic-system/issues/1084)) ([f1f1898](https://github.com/vymalo/another-agentic-system/commit/f1f1898e1fa41c766063d2d710825c31047fbc0a))
* **orchestrator:** reports on an answer, kept 90 days ([#1070](https://github.com/vymalo/another-agentic-system/issues/1070)) ([5ac9f8a](https://github.com/vymalo/another-agentic-system/commit/5ac9f8ac18efdc70e894cb0244cb6e84455bfb84))
* **orchestrator:** stop a schedule when its authority ends (API key roles S4, [#414](https://github.com/vymalo/another-agentic-system/issues/414)) ([#1095](https://github.com/vymalo/another-agentic-system/issues/1095)) ([383be98](https://github.com/vymalo/another-agentic-system/commit/383be98b2ca7831fbb8ce3e78e484777b134458a))
* **orchestrator:** the vymalo.team frame and the member of each turn ([#377](https://github.com/vymalo/another-agentic-system/issues/377), T8b) ([#1064](https://github.com/vymalo/another-agentic-system/issues/1064)) ([bfa0d95](https://github.com/vymalo/another-agentic-system/commit/bfa0d95bf893f90d1b4ded7b516067d94a1ed461))
* **web:** key roles choice, key modes, schedule state and reason (API keys and schedules S6) ([#1098](https://github.com/vymalo/another-agentic-system/issues/1098)) ([00bbc2a](https://github.com/vymalo/another-agentic-system/commit/00bbc2ade2386562f94b416bf2698c1845d6d986))
* **web:** name the team member whose turn it is in the turn header ([#1110](https://github.com/vymalo/another-agentic-system/issues/1110)) ([a56b711](https://github.com/vymalo/another-agentic-system/commit/a56b711b4da10c161933a6c2666caab54ab26dbe))
* **web:** the web push client (N9, [#384](https://github.com/vymalo/another-agentic-system/issues/384)) ([#1065](https://github.com/vymalo/another-agentic-system/issues/1065)) ([a7f4b62](https://github.com/vymalo/another-agentic-system/commit/a7f4b62510a1ce004cfb4ea04e2db790276e261a))


### Bug Fixes

* **agui-projection:** never reuse a verifier's subagent id in one thread ([#1103](https://github.com/vymalo/another-agentic-system/issues/1103)) ([b4ae3ef](https://github.com/vymalo/another-agentic-system/commit/b4ae3efe8ca9f0f3ddc1b09d920516b5fe4ae998))
* **orchestrator:** reserve the web push client's paths for the client metadata document ([#1089](https://github.com/vymalo/another-agentic-system/issues/1089)) ([40442fb](https://github.com/vymalo/another-agentic-system/commit/40442fbb8b37d926fba3fa0f23ec9e630dd1dca7))
* **provisioner-platform:** merge the chosen model into the form's model, keeping auth ([#1100](https://github.com/vymalo/another-agentic-system/issues/1100)) ([51b356f](https://github.com/vymalo/another-agentic-system/commit/51b356fbd6332b30e9623ffd91e2e0a39b6e28c8))
* **schedules:** close the erase window, limit held at-schedules to 24 h, clear lastRefusal on success ([#1102](https://github.com/vymalo/another-agentic-system/issues/1102)) ([050e125](https://github.com/vymalo/another-agentic-system/commit/050e125ab1c54f37638cee17fddc0667110f22d5))
* **web:** caddy built with x/net v0.64.0 and Go 1.27.5 (CVE-2026-97044 and 4 more) ([#1104](https://github.com/vymalo/another-agentic-system/issues/1104)) ([ae77c42](https://github.com/vymalo/another-agentic-system/commit/ae77c42d0278022ebdd9a7816f32da2ade00de9d))
* **web:** wait for the read-aloud tooltip before its still; docs: split the orch-app README ([#1076](https://github.com/vymalo/another-agentic-system/issues/1076)) ([b9ec8be](https://github.com/vymalo/another-agentic-system/commit/b9ec8be03d522b8839970559dab781d0af16c242))


### Documentation

* **api:** API key roles and schedule binding, docs pass (S7, [#430](https://github.com/vymalo/another-agentic-system/issues/430)) ([#1097](https://github.com/vymalo/another-agentic-system/issues/1097)) ([e6a8c6f](https://github.com/vymalo/another-agentic-system/commit/e6a8c6f11c830d658d056dcf61e744c86fb9382f))
* **dev:** a runnable team chat example on the local stack ([#377](https://github.com/vymalo/another-agentic-system/issues/377)) ([#1091](https://github.com/vymalo/another-agentic-system/issues/1091)) ([e688ff1](https://github.com/vymalo/another-agentic-system/commit/e688ff1b9926a8fa58e1b58c0e5374e32a39155a))


### Continuous Integration

* **orchestrator:** pin the Redis test service by digest (Q169) ([#1105](https://github.com/vymalo/another-agentic-system/issues/1105)) ([977596c](https://github.com/vymalo/another-agentic-system/commit/977596cc060489a3297098145a32cc528d8493ab))


### Chores

* **deploy:** bump orchestrator to sha-0971cd5 ([b8d8a2f](https://github.com/vymalo/another-agentic-system/commit/b8d8a2f192441c5bbe10e740f2b2182c82f3562d))
* **deploy:** bump orchestrator to sha-2fe7241 ([3ba9919](https://github.com/vymalo/another-agentic-system/commit/3ba991961b049e9f9ff7d9da73267b1471b192dd))
* **deploy:** bump orchestrator to sha-383be98 ([abde455](https://github.com/vymalo/another-agentic-system/commit/abde455b27c2e5223795f1151da134ed393394ea))
* **deploy:** bump orchestrator to sha-5ac9f8a ([9b9a640](https://github.com/vymalo/another-agentic-system/commit/9b9a6409e01dc32ed98ebcfc3db3c87844758a7b))
* **deploy:** bump orchestrator to sha-adba7bb ([0e8b1bd](https://github.com/vymalo/another-agentic-system/commit/0e8b1bd70b61c2e66b171a52acff9103262a7e5a))
* **deploy:** bump orchestrator to sha-cc98877 ([08574e8](https://github.com/vymalo/another-agentic-system/commit/08574e82f4d8b09dda54b1832a86b71ddb7feaff))
* **deploy:** bump orchestrator to sha-d05fd95 ([7c82f80](https://github.com/vymalo/another-agentic-system/commit/7c82f8087c358418b1108047f0ca017b4deffcb1))
* **deploy:** bump web to sha-00bbc2a ([1b82120](https://github.com/vymalo/another-agentic-system/commit/1b821209f07fac21b0006375bd77fb557c8bb260))
* **deploy:** bump web to sha-0971cd5 ([ed79f89](https://github.com/vymalo/another-agentic-system/commit/ed79f898aabdc95704cd9d92fffec4b176c02e93))
* **deploy:** bump web to sha-2f4c6d5 ([42b8227](https://github.com/vymalo/another-agentic-system/commit/42b8227535faa05ce46d72e3af507994ecfa628d))
* **deploy:** bump web to sha-383be98 ([24c9dee](https://github.com/vymalo/another-agentic-system/commit/24c9dee51c9b3ec95796994a58581ab8d4be21be))
* **deploy:** bump web to sha-4ed31f4 ([0b469a6](https://github.com/vymalo/another-agentic-system/commit/0b469a641b277ffa7ae033e58b723d573fb0857c))
* **deploy:** bump web to sha-5ac9f8a ([acc478a](https://github.com/vymalo/another-agentic-system/commit/acc478a763905868b72d6702544509037d3e89c1))
* **deploy:** bump web to sha-ae77c42 ([fe01fbe](https://github.com/vymalo/another-agentic-system/commit/fe01fbececc179fd8c59ca44b20d639e165c8efa))
* **deploy:** bump web to sha-b9ec8be ([7340850](https://github.com/vymalo/another-agentic-system/commit/73408502bf1818795ea8a503a5aa3e0ce7d01ea8))
* **deploy:** bump web to sha-cc98877 ([ba2d0af](https://github.com/vymalo/another-agentic-system/commit/ba2d0af4cc4b63cb6a6721af7704b17ec67a1e19))
* **deploy:** bump web to sha-f00e980 ([810f948](https://github.com/vymalo/another-agentic-system/commit/810f94834b2577bd236c1897bf57eef734150c9f))

## [0.44.0](https://github.com/vymalo/another-agentic-system/compare/v0.43.0...v0.44.0) (2026-12-14)


### ⚠ BREAKING CHANGES

* **orchestrator:** auth.defaultLimits and auth.roles.<role>.limits are removed and refused; there is no alias.

### Features

* **orchestrator:** accept an API key as a credential ([#430](https://github.com/vymalo/another-agentic-system/issues/430)) ([#1053](https://github.com/vymalo/another-agentic-system/issues/1053)) ([506a2ba](https://github.com/vymalo/another-agentic-system/commit/506a2ba6c1dad90193d229b1c3b21d860da6a4a9))
* **orchestrator:** atomic delete of a person's tool server (compare-and-delete) ([#1054](https://github.com/vymalo/another-agentic-system/issues/1054)) ([a7b4d11](https://github.com/vymalo/another-agentic-system/commit/a7b4d113292c3643d7c58dd95e33f3fc8c6a5ad4))
* **orchestrator:** erase a very large account in batches (sys[#294](https://github.com/vymalo/another-agentic-system/issues/294)) ([#1057](https://github.com/vymalo/another-agentic-system/issues/1057)) ([5940a9e](https://github.com/vymalo/another-agentic-system/commit/5940a9ee71361bffaf08f3eda3d23bfbdc3d071f))
* **orchestrator:** limit meters for thread count and file storage ([#282](https://github.com/vymalo/another-agentic-system/issues/282)) ([#1072](https://github.com/vymalo/another-agentic-system/issues/1072)) ([0816acb](https://github.com/vymalo/another-agentic-system/commit/0816acb2fe1ddfb1dc62df4789df014791c029cd))
* **orchestrator:** list a thread's artifacts by name, with their versions ([#335](https://github.com/vymalo/another-agentic-system/issues/335) A1) ([#1060](https://github.com/vymalo/another-agentic-system/issues/1060)) ([81b1f02](https://github.com/vymalo/another-agentic-system/commit/81b1f02ffba56188af9c1c54b9a353a9a87a15dc))
* **orchestrator:** notification settings, the test push and the device on connectThread (sys[#384](https://github.com/vymalo/another-agentic-system/issues/384), N3d) ([#1051](https://github.com/vymalo/another-agentic-system/issues/1051)) ([18addf8](https://github.com/vymalo/another-agentic-system/commit/18addf8867d16d61d974f0fb94c94196c527d52c))
* **orchestrator:** per-person kill switch, off by default (sys[#295](https://github.com/vymalo/another-agentic-system/issues/295)) ([#1046](https://github.com/vymalo/another-agentic-system/issues/1046)) ([422d52c](https://github.com/vymalo/another-agentic-system/commit/422d52c3ad92e38cf21496ec737bde3bf8ec4a66))
* **orchestrator:** rebuild default limits as rules over meters, with profiles ([#282](https://github.com/vymalo/another-agentic-system/issues/282)) ([#1048](https://github.com/vymalo/another-agentic-system/issues/1048)) ([9454d64](https://github.com/vymalo/another-agentic-system/commit/9454d6448611be845a003e11bb90060386a01b6f))
* **orchestrator:** route an approved team hand-off to its member ([#377](https://github.com/vymalo/another-agentic-system/issues/377) T3d 3/3) ([#1043](https://github.com/vymalo/another-agentic-system/issues/1043)) ([7f4c46b](https://github.com/vymalo/another-agentic-system/commit/7f4c46b596640d0ae53a6a65b50c221d82f03776))
* **orchestrator:** skills in a cloud agent's form ([#1073](https://github.com/vymalo/another-agentic-system/issues/1073)) ([efdf785](https://github.com/vymalo/another-agentic-system/commit/efdf7859af7934e7bc57dc4f77c2903b1a2d1857))
* **orchestrator:** tell a person from the log and read a notification back by id ([#384](https://github.com/vymalo/another-agentic-system/issues/384)) ([#1063](https://github.com/vymalo/another-agentic-system/issues/1063)) ([9704a00](https://github.com/vymalo/another-agentic-system/commit/9704a009b4f5f8025927e2b250c9de22bfb32aa0))
* **orchestrator:** the operator's signed sign-up verification hook ([#295](https://github.com/vymalo/another-agentic-system/issues/295)) ([#1055](https://github.com/vymalo/another-agentic-system/issues/1055)) ([283edf5](https://github.com/vymalo/another-agentic-system/commit/283edf57ce234b67cde98f9d77d89d4aba58423d))
* **orchestrator:** the read_thread tool, its grant and the read of a child thread ([#377](https://github.com/vymalo/another-agentic-system/issues/377) T5) ([#1045](https://github.com/vymalo/another-agentic-system/issues/1045)) ([f511a53](https://github.com/vymalo/another-agentic-system/commit/f511a53af3ff66744555744bf036e9ed47342de0))
* **orchestrator:** the team dispatcher: forming, member turns, settling ([#377](https://github.com/vymalo/another-agentic-system/issues/377)) ([#1049](https://github.com/vymalo/another-agentic-system/issues/1049)) ([084845f](https://github.com/vymalo/another-agentic-system/commit/084845fd27734577e657ed047a829dac72258fb1))
* **orchestrator:** the team summary and the newest-end read of a long thread ([#377](https://github.com/vymalo/another-agentic-system/issues/377) T5) ([#1047](https://github.com/vymalo/another-agentic-system/issues/1047)) ([6739291](https://github.com/vymalo/another-agentic-system/commit/67392911f6361585a7c8d3190a041bfb139933a5))
* **orchestrator:** the timers of a team's hand-off ([#377](https://github.com/vymalo/another-agentic-system/issues/377) T3d 2/3) ([#1042](https://github.com/vymalo/another-agentic-system/issues/1042)) ([64326c1](https://github.com/vymalo/another-agentic-system/commit/64326c1fd269e3bf3412aa32945bd6e47767a42b))
* **orchestrator:** the tool, the answer and the frames of a team's checkpoint ([#377](https://github.com/vymalo/another-agentic-system/issues/377) T4) ([#1044](https://github.com/vymalo/another-agentic-system/issues/1044)) ([fb0a03a](https://github.com/vymalo/another-agentic-system/commit/fb0a03a3cc14255fca15ef7237fdfadc44f7f303))
* **orchestrator:** the writer of a team's hand-off and where notes and results live ([#377](https://github.com/vymalo/another-agentic-system/issues/377) T3d 1/3) ([#1041](https://github.com/vymalo/another-agentic-system/issues/1041)) ([66876ed](https://github.com/vymalo/another-agentic-system/commit/66876ed02bd2d7ec50325de9f0134a2b3e6f9c13))
* **web:** team hand-off and checkpoint cards, preset picker ([#377](https://github.com/vymalo/another-agentic-system/issues/377) T8) ([#1061](https://github.com/vymalo/another-agentic-system/issues/1061)) ([2904401](https://github.com/vymalo/another-agentic-system/commit/29044019d5c1f68bad824a7cd966d1f6fa20e082))


### Bug Fixes

* **cloud-agents:** refuse instructions that open a frontmatter block ([#1050](https://github.com/vymalo/another-agentic-system/issues/1050)) ([9736bb1](https://github.com/vymalo/another-agentic-system/commit/9736bb158f90d1dee37f4d65c26a5b3bbb3fb72c))
* make main's tests and API reference check pass again ([#1074](https://github.com/vymalo/another-agentic-system/issues/1074)) ([adba7bb](https://github.com/vymalo/another-agentic-system/commit/adba7bb4695fcf68bdc0183f0d94dde9b61c09d6))
* **orchestrator:** retention follow-ups: thread sweep interval, orphan floor, lifecycle exit codes ([#1052](https://github.com/vymalo/another-agentic-system/issues/1052)) ([f8f4caa](https://github.com/vymalo/another-agentic-system/commit/f8f4caaed95cc21b0b82da4d4424fe937237d970))
* **web:** an abort lets go of a stream whatever the send does with the signal ([#1056](https://github.com/vymalo/another-agentic-system/issues/1056)) ([87d9fa5](https://github.com/vymalo/another-agentic-system/commit/87d9fa51b7911b5a44ee50294daabb80fbd7cb2f))


### Documentation

* **api:** split the API index into topic pages ([#1066](https://github.com/vymalo/another-agentic-system/issues/1066)) ([630d12c](https://github.com/vymalo/another-agentic-system/commit/630d12ca53816ed162fe55ccba9a08c01e182914))
* **ports:** a person's own cloud agents move to a page of their own ([#1039](https://github.com/vymalo/another-agentic-system/issues/1039)) ([925ce59](https://github.com/vymalo/another-agentic-system/commit/925ce5995093f962e8a78c2bb4d70b067537db73))


### Tests

* **orchestrator:** a continued team checkpoint settles the thread done ([#377](https://github.com/vymalo/another-agentic-system/issues/377)) ([#1058](https://github.com/vymalo/another-agentic-system/issues/1058)) ([8b74c32](https://github.com/vymalo/another-agentic-system/commit/8b74c323bdbad2bb687af8830ac6bb249857ff2c))


### Continuous Integration

* drop the runner's Microsoft apt source before any apt-get ([#1068](https://github.com/vymalo/another-agentic-system/issues/1068)) ([3e5efbf](https://github.com/vymalo/another-agentic-system/commit/3e5efbf6e19922304d81671095dcda323358cdde))
* **orchestrator:** compile the embedded set for iOS, Android, macOS and Linux, and report its size ([#382](https://github.com/vymalo/another-agentic-system/issues/382) E5) ([#1059](https://github.com/vymalo/another-agentic-system/issues/1059)) ([3b9fc0e](https://github.com/vymalo/another-agentic-system/commit/3b9fc0efffafd0f763a5a8c50a0b78b02ab3a375))


### Chores

* **deploy:** bump orchestrator to sha-422d52c ([f7134c5](https://github.com/vymalo/another-agentic-system/commit/f7134c5504822d8af13c14cd394a83585e3a4d07))
* **deploy:** bump orchestrator to sha-64326c1 ([a7db799](https://github.com/vymalo/another-agentic-system/commit/a7db799961c61eaf1344de47e21be8b11c113472))
* **deploy:** bump orchestrator to sha-66876ed ([f84f3f8](https://github.com/vymalo/another-agentic-system/commit/f84f3f8e94fe5306ef7d5f85d56ac241c48819c6))
* **deploy:** bump orchestrator to sha-6739291 ([f33611f](https://github.com/vymalo/another-agentic-system/commit/f33611fd65f7cbd3b416f4268941861a4e006fc3))
* **deploy:** bump orchestrator to sha-7f4c46b ([dcc95f9](https://github.com/vymalo/another-agentic-system/commit/dcc95f93b52770808fa999570b9f03c5619db448))
* **deploy:** bump orchestrator to sha-925ce59 ([474d8f4](https://github.com/vymalo/another-agentic-system/commit/474d8f40345767ff089ef9845bca87cee11f6231))
* **deploy:** bump orchestrator to sha-9454d64 ([515b0bd](https://github.com/vymalo/another-agentic-system/commit/515b0bdbd0010fd95fc6576ad18645923f486370))
* **deploy:** bump orchestrator to sha-f511a53 ([34c9af8](https://github.com/vymalo/another-agentic-system/commit/34c9af8bbf57d0ba4aeda017d4c238e744c41461))
* **deploy:** bump orchestrator to sha-fb0a03a ([9ad6a2d](https://github.com/vymalo/another-agentic-system/commit/9ad6a2d2b2cea0d0762f27aca1bcd8c12167e9b1))
* **deploy:** bump web to sha-18addf8 ([b4794df](https://github.com/vymalo/another-agentic-system/commit/b4794dfc8c0742fecfe15fef506e8d1dff2f9c87))
* **deploy:** bump web to sha-2904401 ([d6311ac](https://github.com/vymalo/another-agentic-system/commit/d6311aca4a628d3246c858f44d90eba691035789))
* **deploy:** bump web to sha-422d52c ([6ed1a4e](https://github.com/vymalo/another-agentic-system/commit/6ed1a4e8cc9dfe15667135b944aff8fa8b8ae38a))
* **deploy:** bump web to sha-87d9fa5 ([0ee2261](https://github.com/vymalo/another-agentic-system/commit/0ee226108f8403b3866f43bfcb6485e96ddee3f6))
* **deploy:** bump web to sha-9454d64 ([7fcd62e](https://github.com/vymalo/another-agentic-system/commit/7fcd62e716f145069c655e898f4bb6ad0ce981a6))
* **deploy:** bump web to sha-efdf785 ([b4af19a](https://github.com/vymalo/another-agentic-system/commit/b4af19a09906f268aaf86d689c8617327baa7e39))
* **deploy:** bump web to sha-fb0a03a ([8dd983b](https://github.com/vymalo/another-agentic-system/commit/8dd983bdb459f3930c5465dcd244654e0634a8e7))

## [0.43.0](https://github.com/vymalo/another-agentic-system/compare/v0.42.0...v0.43.0) (2026-12-13)


### Features

* **authz:** a person's own cloud agent is a registry agent whose audience is its owner ([#1038](https://github.com/vymalo/another-agentic-system/issues/1038)) ([486f0df](https://github.com/vymalo/another-agentic-system/commit/486f0df3c6587f2dfa8df8ece2cfe36352e006f5))
* **notifications:** presence and the notify dispatcher ([#384](https://github.com/vymalo/another-agentic-system/issues/384) N3c) ([#1037](https://github.com/vymalo/another-agentic-system/issues/1037)) ([a13385c](https://github.com/vymalo/another-agentic-system/commit/a13385c3c770a5d3a88505e7a9e54c31e423065d))


### Tests

* **orchestrator:** stop five e2e files racing a lapsing lease ([#1035](https://github.com/vymalo/another-agentic-system/issues/1035)) ([ef6fac5](https://github.com/vymalo/another-agentic-system/commit/ef6fac597ea4ac12d76e55b028264f98116e010b))


### Chores

* **deploy:** bump orchestrator to sha-ef6fac5 ([89d3537](https://github.com/vymalo/another-agentic-system/commit/89d3537238200ec5feae9fb2da41e114d3ea99f9))

## [0.42.0](https://github.com/vymalo/another-agentic-system/compare/v0.41.0...v0.42.0) (2026-12-13)


### Features

* **orchestrator:** invite-only sign-up gate, off by default (sys[#295](https://github.com/vymalo/another-agentic-system/issues/295)) ([#1032](https://github.com/vymalo/another-agentic-system/issues/1032)) ([530e158](https://github.com/vymalo/another-agentic-system/commit/530e15845e98737a93d1252ed469576d29588b60))


### Tests

* **orchestrator:** stop three tests racing a lease release and a stalled lease ([#1034](https://github.com/vymalo/another-agentic-system/issues/1034)) ([c460142](https://github.com/vymalo/another-agentic-system/commit/c460142a96478cd3a61194ec12f5cfa9b938819b))


### Chores

* **deploy:** bump orchestrator to sha-530e158 ([faadd6e](https://github.com/vymalo/another-agentic-system/commit/faadd6e5febedf5258ed3db329d397317dd0908d))
* **deploy:** bump orchestrator to sha-7a71bae ([78843f0](https://github.com/vymalo/another-agentic-system/commit/78843f07203c2032b5016247ec0d162245e6de33))
* **deploy:** bump web to sha-530e158 ([6b43443](https://github.com/vymalo/another-agentic-system/commit/6b4344331924918584d08dcfbace45e5e2de4133))

## [0.41.0](https://github.com/vymalo/another-agentic-system/compare/v0.40.0...v0.41.0) (2026-12-13)


### Features

* **orchestrator:** a person's own cloud agents: create, list, edit, delete and the offer ([#1026](https://github.com/vymalo/another-agentic-system/issues/1026)) ([df24563](https://github.com/vymalo/another-agentic-system/commit/df245632bdd3e993e446f92227bc4ccb9873b740))
* **orchestrator:** a person's push devices, sealed by the app (sys[#384](https://github.com/vymalo/another-agentic-system/issues/384), slice N3b) ([#1027](https://github.com/vymalo/another-agentic-system/issues/1027)) ([173cc84](https://github.com/vymalo/another-agentic-system/commit/173cc840a4c5f1146f98aeb330a9e2fc8136ec83))
* **orchestrator:** ApiKeyCreate, a trusted component that issues an API key ([#430](https://github.com/vymalo/another-agentic-system/issues/430)) ([#1028](https://github.com/vymalo/another-agentic-system/issues/1028)) ([db40487](https://github.com/vymalo/another-agentic-system/commit/db4048783a6c1800fc4b832453345a62606dcaba))
* **orchestrator:** auth.defaultLimits, conservative per-person limits off by default (sys[#282](https://github.com/vymalo/another-agentic-system/issues/282)) ([#1030](https://github.com/vymalo/another-agentic-system/issues/1030)) ([7a71bae](https://github.com/vymalo/another-agentic-system/commit/7a71bae33bbbe080aed6dfcbcf7d120b81bf6e19))
* **orchestrator:** erase a person's own account, served as a procedure (sys[#294](https://github.com/vymalo/another-agentic-system/issues/294)) ([#1021](https://github.com/vymalo/another-agentic-system/issues/1021)) ([02fe79a](https://github.com/vymalo/another-agentic-system/commit/02fe79ab4165a6678a4ef2dfd71fa479c835d519))
* **orchestrator:** link a person's GitHub account, served as procedures (sys[#279](https://github.com/vymalo/another-agentic-system/issues/279), slice 3b) ([#1018](https://github.com/vymalo/another-agentic-system/issues/1018)) ([928c6ae](https://github.com/vymalo/another-agentic-system/commit/928c6aeaba36889ff40ef95e75285607bb5bffa9))
* **orchestrator:** the owner approves or refuses a team's hand-off ([#377](https://github.com/vymalo/another-agentic-system/issues/377) T2) ([#1025](https://github.com/vymalo/another-agentic-system/issues/1025)) ([d1ef257](https://github.com/vymalo/another-agentic-system/commit/d1ef25779bd37a7768fc5b32219296565f5e7c7f))
* **orchestrator:** usage reports carry the size of the tool list ([#1017](https://github.com/vymalo/another-agentic-system/issues/1017)) ([6e5566a](https://github.com/vymalo/another-agentic-system/commit/6e5566abbd89bbf15d99f01f4672e7e1d297cb7d))
* **provisioner-platform:** a person's own cloud agents on the platform, and the chart value ([#1024](https://github.com/vymalo/another-agentic-system/issues/1024)) ([cfcec26](https://github.com/vymalo/another-agentic-system/commit/cfcec264f42cd7fc512b500ce6b2787cbd3bfbf2))
* **web:** a dialog to delete my account, and its end-to-end scenario (sys[#294](https://github.com/vymalo/another-agentic-system/issues/294)) ([#1022](https://github.com/vymalo/another-agentic-system/issues/1022)) ([f40003f](https://github.com/vymalo/another-agentic-system/commit/f40003f1ba312dc31d2742a069df6eb260e5b0a0))


### Tests

* **web:** the account dialog's contrast is read once its animations end ([#1029](https://github.com/vymalo/another-agentic-system/issues/1029)) ([0353ef8](https://github.com/vymalo/another-agentic-system/commit/0353ef8922222c226de58b5081f763e9c8194769))


### Build System

* **orchestrator:** bump the engine pin to adam-rs 94589229 (the engine-process profile) ([#1020](https://github.com/vymalo/another-agentic-system/issues/1020)) ([86b2a34](https://github.com/vymalo/another-agentic-system/commit/86b2a3443e64f7bb3e298618043eb2f57b489cf1))


### Chores

* **deploy:** bump orchestrator to sha-02fe79a ([a178bcf](https://github.com/vymalo/another-agentic-system/commit/a178bcf31c0d4fa93490d5c4369077ec0acb04d7))
* **deploy:** bump orchestrator to sha-173cc84 ([5ebc288](https://github.com/vymalo/another-agentic-system/commit/5ebc288aba0bcf0d7c896b753fee9195a42b300e))
* **deploy:** bump orchestrator to sha-cfcec26 ([2e03229](https://github.com/vymalo/another-agentic-system/commit/2e03229f42cbaba9940dc9b09c21f089f9d0d254))
* **deploy:** bump orchestrator to sha-f40003f ([888d20b](https://github.com/vymalo/another-agentic-system/commit/888d20bf2ff77d569384146fe003d8130c1ba753))
* **deploy:** bump web to sha-02fe79a ([e16e318](https://github.com/vymalo/another-agentic-system/commit/e16e318e1cf34aa9b5bb5522876764d224fc0045))
* **deploy:** bump web to sha-928c6ae ([99f04e0](https://github.com/vymalo/another-agentic-system/commit/99f04e0a716d3f3510a5d4660cae66078019a558))
* **deploy:** bump web to sha-d1ef257 ([faef5c0](https://github.com/vymalo/another-agentic-system/commit/faef5c0473274c1512ac77598ff18d8ae16678c1))
* **deploy:** bump web to sha-db40487 ([157aa74](https://github.com/vymalo/another-agentic-system/commit/157aa749bb17dbc19a4256dd5cd7f3f2f34e1c5f))
* **deploy:** bump web to sha-f40003f ([1ff49b0](https://github.com/vymalo/another-agentic-system/commit/1ff49b0f8523a33edd0934298d3ff045459e8c2f))

## [0.40.0](https://github.com/vymalo/another-agentic-system/compare/v0.39.0...v0.40.0) (2026-12-12)


### Features

* **api:** announce own tool servers, name their auth kind, delete by revision ([#1008](https://github.com/vymalo/another-agentic-system/issues/1008)) ([94a15d0](https://github.com/vymalo/another-agentic-system/commit/94a15d09513e2b32bf8b8ae0021359def265d0ee))
* **core:** team event kinds, their replay and the member binding store ([#377](https://github.com/vymalo/another-agentic-system/issues/377) T1d) ([#994](https://github.com/vymalo/another-agentic-system/issues/994)) ([0a2cf0a](https://github.com/vymalo/another-agentic-system/commit/0a2cf0ab64049a964ba2615b936a4e13b97be180))
* **core:** the push a team member is told at the start of its turn ([#377](https://github.com/vymalo/another-agentic-system/issues/377) T1c) ([#995](https://github.com/vymalo/another-agentic-system/issues/995)) ([61cd191](https://github.com/vymalo/another-agentic-system/commit/61cd1912ee57b40dacac3ab0526cef6d29c29820))
* **orchestrator:** count the title and description calls in the usage of the thread's owner ([#1005](https://github.com/vymalo/another-agentic-system/issues/1005)) ([afed7c3](https://github.com/vymalo/another-agentic-system/commit/afed7c32000ea292ac1d042b598277c36cd62991))
* **orchestrator:** count the usage ledger by day and kind of work ([#998](https://github.com/vymalo/another-agentic-system/issues/998)) ([da1286e](https://github.com/vymalo/another-agentic-system/commit/da1286e6b6ceb67e4dd6b0cfbcf51d974772cbcd)), closes [#338](https://github.com/vymalo/another-agentic-system/issues/338)
* **orchestrator:** count what the retention sweeps remove, by class (ADR 0094 R8) ([#1014](https://github.com/vymalo/another-agentic-system/issues/1014)) ([a6a2be0](https://github.com/vymalo/another-agentic-system/commit/a6a2be0df79f5d1cbd4474109057d16c252e91b7))
* **orchestrator:** erase an idle thread's files after retention.filesDays (ADR 0094 R5) ([#1010](https://github.com/vymalo/another-agentic-system/issues/1010)) ([101a9f9](https://github.com/vymalo/another-agentic-system/commit/101a9f927cc1c847e248a167f19b5378477b06e4)), closes [#157](https://github.com/vymalo/another-agentic-system/issues/157)
* **orchestrator:** leave files to the bucket's lifecycle rule with retention.files: bucket (ADR 0094 R7) ([#1013](https://github.com/vymalo/another-agentic-system/issues/1013)) ([3a9c54a](https://github.com/vymalo/another-agentic-system/commit/3a9c54aaff4a0c394f6613b2b86eefd2707e1e4e)), closes [#157](https://github.com/vymalo/another-agentic-system/issues/157)
* **orchestrator:** Postgres and SQLite stores of the account links (ADR 0064, slice 3a) ([#1015](https://github.com/vymalo/another-agentic-system/issues/1015)) ([621fc4b](https://github.com/vymalo/another-agentic-system/commit/621fc4bd5a2fbcbfed488ebfbb83c839e1d69da6)), closes [#279](https://github.com/vymalo/another-agentic-system/issues/279)
* **orchestrator:** read a month of usage cut by day, kind, conversation or agent ([#999](https://github.com/vymalo/another-agentic-system/issues/999)) ([f66f99d](https://github.com/vymalo/another-agentic-system/commit/f66f99d6373017a11846b58202da159c0cedba64))
* **orchestrator:** remove objects no artifact names after retention.orphanFilesDays (ADR 0094 R6) ([#1012](https://github.com/vymalo/another-agentic-system/issues/1012)) ([e803616](https://github.com/vymalo/another-agentic-system/commit/e803616c9c40f2895f9b5cfdc97fb622dee35f19)), closes [#157](https://github.com/vymalo/another-agentic-system/issues/157)
* **orchestrator:** retention keys and the inbox and watches sweeps (ADR 0094 R1 to R3) ([#1006](https://github.com/vymalo/another-agentic-system/issues/1006)) ([c74f74b](https://github.com/vymalo/another-agentic-system/commit/c74f74bb876c0b0b9180d6bb43f6ada76ebc0cd5))
* **orchestrator:** sweep the local agents' journal after retention.agentJournalDays (ADR 0094 R4) ([#1009](https://github.com/vymalo/another-agentic-system/issues/1009)) ([c60c127](https://github.com/vymalo/another-agentic-system/commit/c60c127aad9653368f29d963e121a40aa7c735a1)), closes [#157](https://github.com/vymalo/another-agentic-system/issues/157)
* **push:** the Web Push sender, orch-push-webpush ([#384](https://github.com/vymalo/another-agentic-system/issues/384) slice N4) ([#992](https://github.com/vymalo/another-agentic-system/issues/992)) ([273313a](https://github.com/vymalo/another-agentic-system/commit/273313ae5c4e5f244fb6cf64add354b74791e9df))
* **web:** a My teams page lists and deletes team presets ([#377](https://github.com/vymalo/another-agentic-system/issues/377) slice T8, first part) ([#983](https://github.com/vymalo/another-agentic-system/issues/983)) ([f4d8dd8](https://github.com/vymalo/another-agentic-system/commit/f4d8dd8f4ac198d5dbbd7143ab7a8eaf56ee1fa9))
* **web:** a team preset is made and edited in a form on the My teams page ([#377](https://github.com/vymalo/another-agentic-system/issues/377) slice T8, editor) ([#987](https://github.com/vymalo/another-agentic-system/issues/987)) ([96bba37](https://github.com/vymalo/another-agentic-system/commit/96bba37e9ef6ecfd5c772b54df66c877415432ff))
* **web:** show in the conversation what it used this month and its share ([#1003](https://github.com/vymalo/another-agentic-system/issues/1003)) ([faec2e3](https://github.com/vymalo/another-agentic-system/commit/faec2e3ef78ef58f4c14c8a3006ff8d53b7484e6))
* **web:** show the usage breakdowns by conversation, agent, kind and day ([#1001](https://github.com/vymalo/another-agentic-system/issues/1001)) ([cf08ace](https://github.com/vymalo/another-agentic-system/commit/cf08ace09039daa06ad168b55134e6327ccb2b60))
* **web:** the mock serves team presets, with an e2e spec ([#377](https://github.com/vymalo/another-agentic-system/issues/377) slice T8c) ([#988](https://github.com/vymalo/another-agentic-system/issues/988)) ([b01cc26](https://github.com/vymalo/another-agentic-system/commit/b01cc26d2b6c01201bc53a98bda05697af639433))


### Bug Fixes

* **dev:** search-e2e run id cannot start the mid-word fragment (sys[#434](https://github.com/vymalo/another-agentic-system/issues/434)) ([#1016](https://github.com/vymalo/another-agentic-system/issues/1016)) ([5bbffa9](https://github.com/vymalo/another-agentic-system/commit/5bbffa9ff35056bbd99cf6845d06b4ceec6e82cb))
* **web:** focus the message editor field in the commit that shows it ([#1007](https://github.com/vymalo/another-agentic-system/issues/1007)) ([65c1965](https://github.com/vymalo/another-agentic-system/commit/65c19650d001832eb7f25434780a008d238e4155))
* **web:** move focus to a refused schedule field in the commit that shows the refusal ([#1000](https://github.com/vymalo/another-agentic-system/issues/1000)) ([23e55f7](https://github.com/vymalo/another-agentic-system/commit/23e55f7237de5167ab7e35a8c929cce19ac4c649))


### Tests

* **orchestrator:** hold the scripted model until the live-pieces test has its stream ([#997](https://github.com/vymalo/another-agentic-system/issues/997)) ([29e36ec](https://github.com/vymalo/another-agentic-system/commit/29e36ec7138078671e1c3d55cc19cc9792ea8ea1))
* **push-webpush:** conformance cases for UnifiedPush distributor endpoints ([#996](https://github.com/vymalo/another-agentic-system/issues/996)) ([430eeb2](https://github.com/vymalo/another-agentic-system/commit/430eeb25d908f775f525192de18e60f9c1a82810))


### Build System

* **orchestrator:** bump the engine pin to adam-rs 34f17022 (host tool groups) ([#1011](https://github.com/vymalo/another-agentic-system/issues/1011)) ([52d4999](https://github.com/vymalo/another-agentic-system/commit/52d49991505e7178ef529cbdd7948b12d623a3e5))
* **orchestrator:** the engine pin moves to adam-rs 43198f2a ([#933](https://github.com/vymalo/another-agentic-system/issues/933)) ([#993](https://github.com/vymalo/another-agentic-system/issues/993)) ([b4a6d75](https://github.com/vymalo/another-agentic-system/commit/b4a6d75c389b30ea0aa035693cd9dd45c7b70975))
* **orchestrator:** the engine pin moves to adam-rs 6af06d4c ([#984](https://github.com/vymalo/another-agentic-system/issues/984)) ([8b3c6ca](https://github.com/vymalo/another-agentic-system/commit/8b3c6ca04c5303077aa0f26a4a88634f4a19c878))


### Chores

* **deploy:** bump orchestrator to sha-101a9f9 ([f44581a](https://github.com/vymalo/another-agentic-system/commit/f44581af2e254ff349a56adcb3f7902d00a672f9))
* **deploy:** bump orchestrator to sha-273313a ([88128e1](https://github.com/vymalo/another-agentic-system/commit/88128e1027bd745e39f3ff8e581bba7e6e6a9e73))
* **deploy:** bump orchestrator to sha-29e36ec ([5513f23](https://github.com/vymalo/another-agentic-system/commit/5513f2377b0bd5333de3f5aed62fd19bbb08bbaa))
* **deploy:** bump orchestrator to sha-3a9c54a ([256c611](https://github.com/vymalo/another-agentic-system/commit/256c61195272d1494aea524fe660a5f9886b0724))
* **deploy:** bump orchestrator to sha-430eeb2 ([6abfe01](https://github.com/vymalo/another-agentic-system/commit/6abfe01bde8cc798ed47263777fd974137deccac))
* **deploy:** bump orchestrator to sha-61cd191 ([3282183](https://github.com/vymalo/another-agentic-system/commit/3282183e0bca39bee6b4cb475c2092ff318a1c20))
* **deploy:** bump orchestrator to sha-8b3c6ca ([c0c2704](https://github.com/vymalo/another-agentic-system/commit/c0c270431d043319e0adc677b923a3100632ead8))
* **deploy:** bump orchestrator to sha-94a15d0 ([b697959](https://github.com/vymalo/another-agentic-system/commit/b697959712e7465529119c2d1faec4dc3eeee4e9))
* **deploy:** bump orchestrator to sha-a6a2be0 ([bd8f1b5](https://github.com/vymalo/another-agentic-system/commit/bd8f1b5e4103e6223ece22d7916303ec1a599d62))
* **deploy:** bump orchestrator to sha-afed7c3 ([7651c64](https://github.com/vymalo/another-agentic-system/commit/7651c647e8b7832c5ab830587339ac40e71bbfc7))
* **deploy:** bump orchestrator to sha-c60c127 ([1c30fc1](https://github.com/vymalo/another-agentic-system/commit/1c30fc1a5165649d89a21e2f1e7090dc6785f6cc))
* **deploy:** bump orchestrator to sha-c74f74b ([58187e7](https://github.com/vymalo/another-agentic-system/commit/58187e72201a120bbbcbe8aeab239667a7b98a8c))
* **deploy:** bump orchestrator to sha-da1286e ([a03d430](https://github.com/vymalo/another-agentic-system/commit/a03d4301e9f7ab5665651464399fe95b85f5ce8d))
* **deploy:** bump orchestrator to sha-e803616 ([a9a2e1c](https://github.com/vymalo/another-agentic-system/commit/a9a2e1cc0580dcaa0a1e85055acfa7403b538dd2))
* **deploy:** bump orchestrator to sha-f66f99d ([13e03f9](https://github.com/vymalo/another-agentic-system/commit/13e03f9241d78045377e0f70f137253dfcd6296c))
* **deploy:** bump web to sha-101a9f9 ([978e3c6](https://github.com/vymalo/another-agentic-system/commit/978e3c6cc13f6ebe1698bbbde11f7475bfcf65cb))
* **deploy:** bump web to sha-23e55f7 ([813d944](https://github.com/vymalo/another-agentic-system/commit/813d9444900ab469f50c5c7521da9465141403e4))
* **deploy:** bump web to sha-65c1965 ([cea9975](https://github.com/vymalo/another-agentic-system/commit/cea9975776de361234841a4803929fffdb54a06b))
* **deploy:** bump web to sha-94a15d0 ([b1e30e6](https://github.com/vymalo/another-agentic-system/commit/b1e30e6fbf99819f91fee90cb2638ff4d10ffb5d))
* **deploy:** bump web to sha-96bba37 ([4a7bb86](https://github.com/vymalo/another-agentic-system/commit/4a7bb86f757eea14d8e70a4f9c186a1f37098b9a))
* **deploy:** bump web to sha-b01cc26 ([ec4d9f6](https://github.com/vymalo/another-agentic-system/commit/ec4d9f6f491735a6313eca177b11b0924322a8d6))
* **deploy:** bump web to sha-cf08ace ([e62728f](https://github.com/vymalo/another-agentic-system/commit/e62728f09db0243ded5d7361c266dae48320ec72))
* **deploy:** bump web to sha-f4d8dd8 ([9fcd7d4](https://github.com/vymalo/another-agentic-system/commit/9fcd7d42d431a385af29bcdce6de9f0a6ab483fe))
* **deploy:** bump web to sha-faec2e3 ([ca1411a](https://github.com/vymalo/another-agentic-system/commit/ca1411a8aa13b966a5070f084a81f768b9ed588c))

## [0.39.0](https://github.com/vymalo/another-agentic-system/compare/v0.38.0...v0.39.0) (2026-12-11)


### Features

* **core:** read_thread pages steps at 10 KiB with a cursor, and a summary is cut, framed and cached by range ([#377](https://github.com/vymalo/another-agentic-system/issues/377) slice T5, core) ([#981](https://github.com/vymalo/another-agentic-system/issues/981)) ([870b01d](https://github.com/vymalo/another-agentic-system/commit/870b01d1cb0fdff4feb5d5a1db14cf63d8317d8f))

## [0.38.0](https://github.com/vymalo/another-agentic-system/compare/v0.37.0...v0.38.0) (2026-12-11)


### Features

* **core:** a team checkpoint has a reason, a line or a call asks for it, and the preset rules pause ([#377](https://github.com/vymalo/another-agentic-system/issues/377) slice T4, core) ([#977](https://github.com/vymalo/another-agentic-system/issues/977)) ([053ba83](https://github.com/vymalo/another-agentic-system/commit/053ba83aee1d8a55268156ce04bd3a7120379aa0))
* **core:** Send steers the running members it names and Stop & send stops them all ([#377](https://github.com/vymalo/another-agentic-system/issues/377) slice T6, core) ([#980](https://github.com/vymalo/another-agentic-system/issues/980)) ([6f6cfd3](https://github.com/vymalo/another-agentic-system/commit/6f6cfd33879a48627d89c47d9f18634926348d63))
* **orchestrator:** a model endpoint can name the reasoning effort of its calls ([#978](https://github.com/vymalo/another-agentic-system/issues/978)) ([5675f69](https://github.com/vymalo/another-agentic-system/commit/5675f693a1039f0af27429ebd3976895bd0f0e37))


### Chores

* **deploy:** bump orchestrator to sha-5675f69 ([a06f6ad](https://github.com/vymalo/another-agentic-system/commit/a06f6ada2d41fd359e1e4e574430b849df279c1e))
* **deploy:** bump orchestrator to sha-879d370 ([0f5a294](https://github.com/vymalo/another-agentic-system/commit/0f5a2944fcd7f785f22ed85f6466763f84e86524))

## [0.37.0](https://github.com/vymalo/another-agentic-system/compare/v0.36.0...v0.37.0) (2026-12-11)


### Features

* **identity:** sign who the person is for agents, and publish the keys ([#279](https://github.com/vymalo/another-agentic-system/issues/279) slice 2) ([#973](https://github.com/vymalo/another-agentic-system/issues/973)) ([67a820b](https://github.com/vymalo/another-agentic-system/commit/67a820b64e9bbbe74b8177a5d56a0803d2ac32a1))
* **ports:** the push notification ports, in-memory stores and testkits ([#384](https://github.com/vymalo/another-agentic-system/issues/384) slice N2) ([#975](https://github.com/vymalo/another-agentic-system/issues/975)) ([70e9f3c](https://github.com/vymalo/another-agentic-system/commit/70e9f3c50066ef7198c8a9ef4480fcb2ecf9189e))


### Chores

* **deploy:** bump orchestrator to sha-67a820b ([dd0447c](https://github.com/vymalo/another-agentic-system/commit/dd0447c47fa3e1b5a4383ce612a834391ec3f79d))

## [0.36.0](https://github.com/vymalo/another-agentic-system/compare/v0.35.0...v0.36.0) (2026-12-10)


### Features

* **embed:** a tool approval is asked as data and answered once, embedded only ([#967](https://github.com/vymalo/another-agentic-system/issues/967)) ([4df5a61](https://github.com/vymalo/another-agentic-system/commit/4df5a61f15ff1d0f11cac851b1705f92d450db2b))
* **orchestrator:** refuse a steer whose files the agent card does not take ([#969](https://github.com/vymalo/another-agentic-system/issues/969)) ([b68a5e1](https://github.com/vymalo/another-agentic-system/commit/b68a5e175caad124a1c2a54085e157ca28962e9d))
* **ports:** the account-links port, a closed key kind for links and account.link ([#279](https://github.com/vymalo/another-agentic-system/issues/279)) ([#968](https://github.com/vymalo/another-agentic-system/issues/968)) ([5d2d510](https://github.com/vymalo/another-agentic-system/commit/5d2d51042a9de67da4cfdf835085a85d94d423a1))


### Bug Fixes

* **agent-adam:** the embedded client judges files only, never a data part ([#972](https://github.com/vymalo/another-agentic-system/issues/972)) ([b46e134](https://github.com/vymalo/another-agentic-system/commit/b46e13401d3deee4a9eb2f290a47506c138bdbfe))


### Build System

* **orchestrator:** pin adam-rs at 17ba9b51 ([#970](https://github.com/vymalo/another-agentic-system/issues/970)) ([89d0b0c](https://github.com/vymalo/another-agentic-system/commit/89d0b0c11cdaa755ed3f2ed21e35444105cd62cd))
* **orchestrator:** pin adam-rs at 8c24ee5d ([#971](https://github.com/vymalo/another-agentic-system/issues/971)) ([2dd5653](https://github.com/vymalo/another-agentic-system/commit/2dd56534c6e51659bfca638b6fc84e67c885114d))


### Continuous Integration

* **release:** make the release PR check wait for the images ([#965](https://github.com/vymalo/another-agentic-system/issues/965)) ([324b443](https://github.com/vymalo/another-agentic-system/commit/324b443b570ee4081755c386ec6831904458f7ee))


### Chores

* **deploy:** bump orchestrator to sha-4df5a61 ([b8f0509](https://github.com/vymalo/another-agentic-system/commit/b8f05094cb5e64ba6d5b218ea936914c3a0c5bff))

## [0.35.0](https://github.com/vymalo/another-agentic-system/compare/v0.34.0...v0.35.0) (2026-12-10)


### Features

* **core:** read the tool approval kinds everywhere, written by nobody ([#962](https://github.com/vymalo/another-agentic-system/issues/962)) ([da148aa](https://github.com/vymalo/another-agentic-system/commit/da148aaf0ee1bb3d972932c52a7c87724b782b1f))


### Bug Fixes

* **core:** a picked model with levels takes them, or the refusal says why ([#964](https://github.com/vymalo/another-agentic-system/issues/964)) ([c3e0bc4](https://github.com/vymalo/another-agentic-system/commit/c3e0bc4282a905cb100c0e8741ab54532ad5af30))


### Chores

* **deploy:** bump orchestrator to sha-da148aa ([2f627a4](https://github.com/vymalo/another-agentic-system/commit/2f627a4bd2bfa58f58030a8571179f89387e1eac))

## [0.34.0](https://github.com/vymalo/another-agentic-system/compare/v0.33.0...v0.34.0) (2026-12-10)


### Features

* **agent-adam:** adam 0.28.0 pins and a reasoning level per message ([#958](https://github.com/vymalo/another-agentic-system/issues/958)) ([dd38a3e](https://github.com/vymalo/another-agentic-system/commit/dd38a3eb30c62e164058b3d70bcb97c9df9eab96))
* **config:** a tool server can be attached to every agent by default ([#959](https://github.com/vymalo/another-agentic-system/issues/959)) ([ee2f764](https://github.com/vymalo/another-agentic-system/commit/ee2f76404a9fe03be5ca3f83f3ce2706c7b27f7c))
* **config:** cloud agent forms must carry idleTimeout, and the A2A call timeout covers a wake ([#941](https://github.com/vymalo/another-agentic-system/issues/941)) ([03180c5](https://github.com/vymalo/another-agentic-system/commit/03180c55a783770328a59210fe69ed1ebd7b0607))
* **core:** a model-pick choice with efforts [] takes no level ([#961](https://github.com/vymalo/another-agentic-system/issues/961)) ([2e25c8d](https://github.com/vymalo/another-agentic-system/commit/2e25c8d9ca93f5cffadaa734a90dc72cd4edd22b))


### Bug Fixes

* **pg-migrate:** the test cleanup drops only databases no live test owns ([#955](https://github.com/vymalo/another-agentic-system/issues/955)) ([032a262](https://github.com/vymalo/another-agentic-system/commit/032a262d6ca2d3f131a555ebe0618062f1a3faaf))


### Refactoring

* a2a-mapping and the orchestrator's config become module trees ([#950](https://github.com/vymalo/another-agentic-system/issues/950)) ([05dc77d](https://github.com/vymalo/another-agentic-system/commit/05dc77db776aa70aed9694746acaedb5448f6853))
* **app:** schedules move into orch-schedules behind ScheduleHost ([#956](https://github.com/vymalo/another-agentic-system/issues/956)) ([ce801b8](https://github.com/vymalo/another-agentic-system/commit/ce801b8ff318dbbda72fe6a1b25e9eb0e0ffc963))
* **app:** user tool servers move into orch-user-tools behind UserToolHost ([#954](https://github.com/vymalo/another-agentic-system/issues/954)) ([da58e97](https://github.com/vymalo/another-agentic-system/commit/da58e97f6b3d78a54cc44989f24bec3b60b68fcb))
* **workers:** the background workers depend on narrow traits, in their own crate orch-workers ([#951](https://github.com/vymalo/another-agentic-system/issues/951)) ([70d9890](https://github.com/vymalo/another-agentic-system/commit/70d989063a57c12e5182f46317b19b7094e3c584))


### Documentation

* **roadmap:** the application core in crates behind traits ([#957](https://github.com/vymalo/another-agentic-system/issues/957)) ([5fc6304](https://github.com/vymalo/another-agentic-system/commit/5fc630468e5f7e1171ffb45b5850b7c6fd7e4c8f))


### Tests

* **api:** the file procedures through the generated client, with compact keys ([#952](https://github.com/vymalo/another-agentic-system/issues/952)) ([f9e3de7](https://github.com/vymalo/another-agentic-system/commit/f9e3de7f6268aa77a258c60ace0ab5cbc07a8f54))
* **e2e:** the chat keeps every attached tool, and the pick lists the own model ([#960](https://github.com/vymalo/another-agentic-system/issues/960)) ([890b390](https://github.com/vymalo/another-agentic-system/commit/890b3902d1456f5582f895f19103fe20b81649d4))


### Chores

* **deploy:** bump orchestrator to sha-70d9890 ([09b1ff9](https://github.com/vymalo/another-agentic-system/commit/09b1ff9d6c17d36563f07c092dbb4863baa67430))
* **deploy:** bump orchestrator to sha-ce801b8 ([1ecc958](https://github.com/vymalo/another-agentic-system/commit/1ecc958844b375e9a4f532b2c8533ad1b604c59d))
* **deploy:** bump orchestrator to sha-da58e97 ([c39b055](https://github.com/vymalo/another-agentic-system/commit/c39b055976d8d5ed1c47338848641ef80402117f))
* **deploy:** bump orchestrator to sha-dd38a3e ([b22305c](https://github.com/vymalo/another-agentic-system/commit/b22305c34faefde59139cee82eab3c583ec72f41))
* **deploy:** bump orchestrator to sha-f9e3de7 ([b5b69aa](https://github.com/vymalo/another-agentic-system/commit/b5b69aa027d3732955368f92d945cdc56126a4e2))

## [0.33.0](https://github.com/vymalo/another-agentic-system/compare/v0.32.0...v0.33.0) (2026-12-10)


### ⚠ BREAKING CHANGES

* **api:** GET /api/threads/{id}/export, the artifact download routes, POST /api/threads/{id}/attachments and /api/files/* are gone. Clients call the procedures of the same names (CBOR for an upload).

### Features

* **api:** the orchestrator serves no REST: the export, the files and the downloads are CrateStack procedures (ADR 0133) ([81553b7](https://github.com/vymalo/another-agentic-system/commit/81553b7bad7d9ca3b1f56345c0763cbe025fa490))


### Bug Fixes

* ecdsa 0.17.1 (0.17.0 yanked) and a distroless digest with the fixed libc6 ([#948](https://github.com/vymalo/another-agentic-system/issues/948)) ([36c1339](https://github.com/vymalo/another-agentic-system/commit/36c1339e3a21c16b591a68b50ec3a4c33604103a))


### Refactoring

* **app:** split App's single impl into files by concern ([#946](https://github.com/vymalo/another-agentic-system/issues/946)) ([a549d25](https://github.com/vymalo/another-agentic-system/commit/a549d25ee57b5a3b59dfcdda70dfbc64b1ac3494))
* **authz:** the authorization model is its own crate orch-authz ([#949](https://github.com/vymalo/another-agentic-system/issues/949)) ([708f515](https://github.com/vymalo/another-agentic-system/commit/708f515bc1424eb13a79d822159ea105e53cc6af))


### Documentation

* container and component views of the orchestrator crates ([#943](https://github.com/vymalo/another-agentic-system/issues/943)) ([ac3694d](https://github.com/vymalo/another-agentic-system/commit/ac3694dcb8de540306a837a05d2c87a5b9cb50c4))


### Build System

* unblock the release, with ecdsa 0.17.1 and a distroless base with libc6 deb13u6 ([#947](https://github.com/vymalo/another-agentic-system/issues/947)) ([de5d417](https://github.com/vymalo/another-agentic-system/commit/de5d417d241746cd7b20d85fe5b32ea46fef36f2))


### Continuous Integration

* **orchestrator:** nextest and a partitioned pooler; fix the race and the test it exposed ([#945](https://github.com/vymalo/another-agentic-system/issues/945)) ([675af8c](https://github.com/vymalo/another-agentic-system/commit/675af8cd571d3e7ac44dc18aa61c39d717d186a4))


### Chores

* **deploy:** bump web to sha-81553b7 ([c4036da](https://github.com/vymalo/another-agentic-system/commit/c4036da1b5e29106b12c74aa59da30d84f643974))

## [0.32.0](https://github.com/vymalo/another-agentic-system/compare/v0.31.0...v0.32.0) (2026-12-09)


### Features

* **agent-adam:** pass the engine's usage report on as usage/v1 ([#938](https://github.com/vymalo/another-agentic-system/issues/938)) ([f3338c5](https://github.com/vymalo/another-agentic-system/commit/f3338c50347fe6c1518da2d624de62d141b54d9a))


### Chores

* **deploy:** bump web to sha-ebc13f0 ([b01cfd0](https://github.com/vymalo/another-agentic-system/commit/b01cfd00467c7c1ec7c4f0c7f9f0fc4df67cb40b))

## [0.31.0](https://github.com/vymalo/another-agentic-system/compare/v0.30.0...v0.31.0) (2026-12-09)


### Features

* **core:** cloud agent form and ports, and a cloudAgents section, off and unlimited by default ([#933](https://github.com/vymalo/another-agentic-system/issues/933)) ([bb8ff42](https://github.com/vymalo/another-agentic-system/commit/bb8ff42f83da251a8b20d9b652e1832936c873a5))
* serve the web behind an external edge ([#939](https://github.com/vymalo/another-agentic-system/issues/939)) ([ebc13f0](https://github.com/vymalo/another-agentic-system/commit/ebc13f024094b5a4b0006498a2f8571964f861d1))


### Bug Fixes

* **chart:** render the provisioner without the chart's own model ([#931](https://github.com/vymalo/another-agentic-system/issues/931)) ([7aba5f6](https://github.com/vymalo/another-agentic-system/commit/7aba5f6e725e76261e50b2b6893272a523033e69))


### Documentation

* **architecture:** list ADR 0131, a person's own cloud agents through the orchestrator ([#932](https://github.com/vymalo/another-agentic-system/issues/932)) ([75ea81e](https://github.com/vymalo/another-agentic-system/commit/75ea81eba4fa302e55f6bd38d8a73e247eb226ca))
* refresh ROADMAP.md to the 2026-12-09 state, drop a dangling dev/README.md entry ([#937](https://github.com/vymalo/another-agentic-system/issues/937)) ([f7c7c68](https://github.com/vymalo/another-agentic-system/commit/f7c7c68dc946e845dc02291cca7b86d314f7555b))


### Tests

* **e2e:** read a given-up reasoning from the id the log said it under ([#936](https://github.com/vymalo/another-agentic-system/issues/936)) ([36a44fd](https://github.com/vymalo/another-agentic-system/commit/36a44fd81e4e90664d0e7fd2fdca4df200d612b5)), closes [#417](https://github.com/vymalo/another-agentic-system/issues/417)
* use a neutral currency in fixtures ([#929](https://github.com/vymalo/another-agentic-system/issues/929)) ([4fb4b4d](https://github.com/vymalo/another-agentic-system/commit/4fb4b4d06809a85b63d3489876cc2a833dd927ca))


### Continuous Integration

* **docs-site:** move upload-pages-artifact to v5, off Node 20 ([#934](https://github.com/vymalo/another-agentic-system/issues/934)) ([db26e6f](https://github.com/vymalo/another-agentic-system/commit/db26e6fa81f00359cb7a30902cb43750e3880fea))
* pin rust-cache and pnpm/action-setup to peeled release commits ([#935](https://github.com/vymalo/another-agentic-system/issues/935)) ([0f4b849](https://github.com/vymalo/another-agentic-system/commit/0f4b849239db4a16b7a9d1863965660b9453a985))


### Chores

* **deploy:** bump orchestrator to sha-0f4b849 ([7f44380](https://github.com/vymalo/another-agentic-system/commit/7f44380f0a004b91be37322c0675002f9c343066))
* **deploy:** bump orchestrator to sha-36a44fd ([adf9a0c](https://github.com/vymalo/another-agentic-system/commit/adf9a0c5b79b01ceb97a549cf8d29d025ff29704))
* **deploy:** bump orchestrator to sha-4fb4b4d ([202ec68](https://github.com/vymalo/another-agentic-system/commit/202ec6858f34eeba5b230e2c67990a9ab62772a4))
* **deploy:** bump orchestrator to sha-bb8ff42 ([51d04b8](https://github.com/vymalo/another-agentic-system/commit/51d04b8e1efd94d0be8c8f9e66638ad27f0f620c))
* **deploy:** bump orchestrator to sha-fb1ad48 ([5efa789](https://github.com/vymalo/another-agentic-system/commit/5efa7893d3d2a16994d6d3a624c75cd9071fba4d))
* **deploy:** bump web to sha-4fb4b4d ([31378c9](https://github.com/vymalo/another-agentic-system/commit/31378c9f9c4e911ddc9e6450e17851d03b5e91c6))

## [0.30.0](https://github.com/vymalo/another-agentic-system/compare/v0.29.2...v0.30.0) (2026-12-08)


### Features

* **chart:** render auth.signingClients, server.publicOrigin and server.minClientVersion ([#921](https://github.com/vymalo/another-agentic-system/issues/921)) ([f84ad02](https://github.com/vymalo/another-agentic-system/commit/f84ad0295bba974aaccd53e6d7efebb59403a4be))
* **orchestrator:** a default server's relayed tools say loading eager (thread-tools/v1) ([#927](https://github.com/vymalo/another-agentic-system/issues/927)) ([c4d41fc](https://github.com/vymalo/another-agentic-system/commit/c4d41fccac1ce74ab0a17d55034107581c46379f))
* **orchestrator:** attach a tool server to every new thread of an agent by default ([#925](https://github.com/vymalo/another-agentic-system/issues/925)) ([f48c068](https://github.com/vymalo/another-agentic-system/commit/f48c068e4486c8be1f17fe82d1adc8a80c488f7f))
* **pick:** list the agent's own model and each model's levels ([#926](https://github.com/vymalo/another-agentic-system/issues/926)) ([037af09](https://github.com/vymalo/another-agentic-system/commit/037af091b519adcd8ca11e308f302b8168017f8d))
* **usage:** carry the gateway's response id on a model call's usage ([#923](https://github.com/vymalo/another-agentic-system/issues/923)) ([b8e23ac](https://github.com/vymalo/another-agentic-system/commit/b8e23acebbf7ea514d09d23b8d136cb8689fd42a))


### Bug Fixes

* **orchestrator:** send a message's parts on the compact wire, so an answer reaches the agent ([#924](https://github.com/vymalo/another-agentic-system/issues/924)) ([d4ba259](https://github.com/vymalo/another-agentic-system/commit/d4ba2592d1d394c63ec17e692e075cea82b53899))


### Documentation

* **thread-tools:** split the long sentence on a default server's loading ([#928](https://github.com/vymalo/another-agentic-system/issues/928)) ([fb1ad48](https://github.com/vymalo/another-agentic-system/commit/fb1ad487f49d7b6d58968fdb5708fd662dfb446e))


### Chores

* **deploy:** bump orchestrator to sha-037af09 ([ba466bf](https://github.com/vymalo/another-agentic-system/commit/ba466bf0fbb6b56d03fc125b7927ae65cce23cdd))
* **deploy:** bump orchestrator to sha-c4d41fc ([717ef7b](https://github.com/vymalo/another-agentic-system/commit/717ef7ba0b417d4b89b541c591662ef3083f0e04))
* **deploy:** bump web to sha-037af09 ([2b4e756](https://github.com/vymalo/another-agentic-system/commit/2b4e7568a03be1f9c78ae2e8516ea47a806e5ec5))

## [0.29.2](https://github.com/vymalo/another-agentic-system/compare/v0.29.1...v0.29.2) (2026-12-07)


### Bug Fixes

* **release:** bump the app's own version in Cargo.lock on release ([#917](https://github.com/vymalo/another-agentic-system/issues/917)) ([8f3a897](https://github.com/vymalo/another-agentic-system/commit/8f3a89711f0a9dfaee7d3bc0b8d83596ea52a018))
* **release:** match the lockfile package on the tagged name value ([#920](https://github.com/vymalo/another-agentic-system/issues/920)) ([9e4809d](https://github.com/vymalo/another-agentic-system/commit/9e4809d17ad38b892ebb4501bcdd594c2c5597d9))


### Tests

* **web:** a wait a surface asks draws no stand-in stepper ([#918](https://github.com/vymalo/another-agentic-system/issues/918)) ([faac631](https://github.com/vymalo/another-agentic-system/commit/faac6319e13845c867535e30c597403f0fe79ac9))

## [0.29.1](https://github.com/vymalo/another-agentic-system/compare/v0.29.0...v0.29.1) (2026-12-07)


### Bug Fixes

* **image:** orchestrator on distroless cc debian 13, clears the fixable HIGH finding ([#912](https://github.com/vymalo/another-agentic-system/issues/912)) ([52574c4](https://github.com/vymalo/another-agentic-system/commit/52574c4ce1269d59e26aff2117a434a8f41179f7))
* **image:** searxng-mcp on node 26 alpine 3.23, clears the fixable HIGH and CRITICAL findings ([#911](https://github.com/vymalo/another-agentic-system/issues/911)) ([55004a3](https://github.com/vymalo/another-agentic-system/commit/55004a34601342cf12559d986a508e0dcf9041e5))
* **image:** web on caddy 2.11.9 alpine 3.24, clears the fixable HIGH and CRITICAL findings ([#913](https://github.com/vymalo/another-agentic-system/issues/913)) ([10b467c](https://github.com/vymalo/another-agentic-system/commit/10b467c2ce928ab6c8e87e91c217d709e0eecc18))
* **web:** green main after the questions stepper ([#904](https://github.com/vymalo/another-agentic-system/issues/904)) ([#914](https://github.com/vymalo/another-agentic-system/issues/914)) ([93d4a3b](https://github.com/vymalo/another-agentic-system/commit/93d4a3bf26e48a308d89c845cc6fef8355c0dd7a))


### Continuous Integration

* **image:** scan the images with Trivy before they are pushed ([#910](https://github.com/vymalo/another-agentic-system/issues/910)) ([e2fb8bf](https://github.com/vymalo/another-agentic-system/commit/e2fb8bf95360978fcfc9be8f35fd13d92450a223))

## [0.29.0](https://github.com/vymalo/another-agentic-system/compare/v0.28.0...v0.29.0) (2026-12-07)


### Features

* **web:** the questions/v1 stepper ([#904](https://github.com/vymalo/another-agentic-system/issues/904)) ([2dc2140](https://github.com/vymalo/another-agentic-system/commit/2dc214023d04d04dd759f3513c72c2cd45bcf3a3))


### Bug Fixes

* **chart:** the chat's browser helper returns words, not files (adam-rs 0.25) ([#908](https://github.com/vymalo/another-agentic-system/issues/908)) ([0c9fbe8](https://github.com/vymalo/another-agentic-system/commit/0c9fbe8c585ca6cb596c115bd930bd6e4df9fb56))
* **dev:** coder-e2e green on adam-rs v0.25.0 ([#906](https://github.com/vymalo/another-agentic-system/issues/906)) ([6075e11](https://github.com/vymalo/another-agentic-system/commit/6075e11c741bc2922cca77fa7ff20f0d768f480e))
* **orchestrator:** coder-e2e green on adam-rs v0.25.0, the answers to question sets ([#907](https://github.com/vymalo/another-agentic-system/issues/907)) ([78ad7d9](https://github.com/vymalo/another-agentic-system/commit/78ad7d96382902557e4338102425fe87dcab59fc))
* **orchestrator:** the tests that questions/v1 left stale ([#903](https://github.com/vymalo/another-agentic-system/issues/903)) ([9dc0e84](https://github.com/vymalo/another-agentic-system/commit/9dc0e84c6ffdf858ed572847bc75d9ea89b54561))
* **store-sqlite:** accept the questions/v1 event kinds ([#909](https://github.com/vymalo/another-agentic-system/issues/909)) ([757db47](https://github.com/vymalo/another-agentic-system/commit/757db473b93dd8b3bb2295efa4909c06912f921e))


### Chores

* **deploy:** bump orchestrator to sha-6075e11 ([8e6c7d2](https://github.com/vymalo/another-agentic-system/commit/8e6c7d2bb886e80097c880ddeccd6b99e68e4315))
* **deploy:** bump orchestrator to sha-78ad7d9 ([424192e](https://github.com/vymalo/another-agentic-system/commit/424192e1a20275b863142199ee73454354b8a7fc))
* **deploy:** bump web to sha-94bc2f7 ([1e9aa6c](https://github.com/vymalo/another-agentic-system/commit/1e9aa6cb4efb384f5ca4a1acee60048eda866496))

## [0.28.0](https://github.com/vymalo/another-agentic-system/compare/v0.27.0...v0.28.0) (2026-12-07)


### ⚠ BREAKING CHANGES

* **orchestrator:** in-process adam asks questions/v1, on adam-rs 0.25.0 ([#899](https://github.com/vymalo/another-agentic-system/issues/899))
* **orchestrator:** questions/v1 events, interrupt and answers ([#897](https://github.com/vymalo/another-agentic-system/issues/897))

### Features

* **orchestrator:** in-process adam asks questions/v1, on adam-rs 0.25.0 ([#899](https://github.com/vymalo/another-agentic-system/issues/899)) ([3e735cf](https://github.com/vymalo/another-agentic-system/commit/3e735cf5af606fa753dae663dadf8a5689c97c84))
* **orchestrator:** questions/v1 events, interrupt and answers ([#897](https://github.com/vymalo/another-agentic-system/issues/897)) ([81113f5](https://github.com/vymalo/another-agentic-system/commit/81113f53f9d5b9d15637e253a3fbee90b71f2740))


### Bug Fixes

* **deps:** move serde_json to 1.0.157 (RUSTSEC-2026-0649) ([#900](https://github.com/vymalo/another-agentic-system/issues/900)) ([c1d8ca2](https://github.com/vymalo/another-agentic-system/commit/c1d8ca25de5532e11ec048154539e8d2196f890e))
* main after questions/v1 (migration count, coder profile, projection version) ([#901](https://github.com/vymalo/another-agentic-system/issues/901)) ([94bc2f7](https://github.com/vymalo/another-agentic-system/commit/94bc2f78e269d9b7db1593b53dd7726b5895ff7a))


### Continuous Integration

* **kagent:** build model-unwrap before starting the orchestrator ([#902](https://github.com/vymalo/another-agentic-system/issues/902)) ([97bbee1](https://github.com/vymalo/another-agentic-system/commit/97bbee1794a5b3924c652dee851dddc324a24348))


### Chores

* **deploy:** bump web to sha-81113f5 ([3e85122](https://github.com/vymalo/another-agentic-system/commit/3e851220b176c503fa5c300a0684afa336d07eb8))

## [0.27.0](https://github.com/vymalo/another-agentic-system/compare/v0.26.0...v0.27.0) (2026-12-07)


### ⚠ BREAKING CHANGES

* **adam:** move adam-rs to v0.24.0 ([#896](https://github.com/vymalo/another-agentic-system/issues/896))

### Bug Fixes

* **deploy:** pooler-e2e speaks the RPC wire and applies the ServiceAccount ([#895](https://github.com/vymalo/another-agentic-system/issues/895)) ([8bc0d6c](https://github.com/vymalo/another-agentic-system/commit/8bc0d6c5a3fd3439b99206ad16595db743f3dcab))


### Documentation

* **api:** wire-v1, standard for every client and compact for first-party clients ([#893](https://github.com/vymalo/another-agentic-system/issues/893)) ([ced07bd](https://github.com/vymalo/another-agentic-system/commit/ced07bdd470ab1d20fa03068583254e9a8aa2978))


### Build System

* **adam:** move adam-rs to v0.24.0 ([#896](https://github.com/vymalo/another-agentic-system/issues/896)) ([d82ec6f](https://github.com/vymalo/another-agentic-system/commit/d82ec6fea86de898c6411c3aa313bb3a83274cb2))
* move Node to 26 ([#892](https://github.com/vymalo/another-agentic-system/issues/892)) ([f5e9ff9](https://github.com/vymalo/another-agentic-system/commit/f5e9ff9d9b7c0fedaa0580ca4c398d534011fe5c))


### Chores

* **deploy:** bump orchestrator to sha-1044e47 ([5207166](https://github.com/vymalo/another-agentic-system/commit/5207166d762fe8ceb6bc5345bb8196f2f3cd685b))
* **deploy:** bump searxng-mcp to sha-f5e9ff9 ([61dfae9](https://github.com/vymalo/another-agentic-system/commit/61dfae9b6249de11377b776d0d77a1a039882200))

## [0.26.0](https://github.com/vymalo/another-agentic-system/compare/v0.25.1...v0.26.0) (2026-12-07)


### ⚠ BREAKING CHANGES

* **embed:** `orch-agent-adam` has no default feature; a consumer of `LocalAgents` enables `server`. `LocalAgents::sqlite` is gone.
* **agent-adam:** `orch-agent-adam` has no default feature; a consumer of `LocalAgents` enables `server`. `LocalAgents::sqlite` is gone.

### Features

* **agent-adam:** the embedded build drives adam's engine ([#889](https://github.com/vymalo/another-agentic-system/issues/889)) ([304b8d8](https://github.com/vymalo/another-agentic-system/commit/304b8d81aac965bff00f044b550563306d1c8d7c))
* **embed:** a message carries the person's model pick, and the live stream shows reasoning ([#890](https://github.com/vymalo/another-agentic-system/issues/890)) ([1044e47](https://github.com/vymalo/another-agentic-system/commit/1044e47d17b6df98c7aa2f3536b8d4409fa5f7c6))

## [0.25.1](https://github.com/vymalo/another-agentic-system/compare/v0.25.0...v0.25.1) (2026-12-06)


### Documentation

* **api:** questions/v1, the contract of a step-by-step question set ([#888](https://github.com/vymalo/another-agentic-system/issues/888)) ([21a2e13](https://github.com/vymalo/another-agentic-system/commit/21a2e13a8792684d7d87750f45af7924dbdc9e50))


### Tests

* **agent-adam:** serve adam's standard bindings in the parity test, a feature since adam-rs 0.23.0 ([#886](https://github.com/vymalo/another-agentic-system/issues/886)) ([931911f](https://github.com/vymalo/another-agentic-system/commit/931911f7709cf74524ce217ea00b16efb57d7ab9))


### Chores

* **deploy:** bump orchestrator to sha-931911f ([ef1718e](https://github.com/vymalo/another-agentic-system/commit/ef1718e7ab9f3a528fcafc42fc52e0655bdbc457))

## [0.25.0](https://github.com/vymalo/another-agentic-system/compare/v0.24.0...v0.25.0) (2026-12-06)


### Features

* **orchestrator:** chat.parts defaults to true, message parts are on ([#882](https://github.com/vymalo/another-agentic-system/issues/882)) ([c3414a5](https://github.com/vymalo/another-agentic-system/commit/c3414a5c01081fc06e116b55922e25c01427b5d0))


### Bug Fixes

* **orchestrator:** chat.parts is on by default when the configuration comes from variables too ([#885](https://github.com/vymalo/another-agentic-system/issues/885)) ([d9853e8](https://github.com/vymalo/another-agentic-system/commit/d9853e8e2360734244fc4300fbccee529c82d8cb))
* **orchestrator:** cut the recovery path peak stack from 1.6 MiB to 0.4 MiB ([#884](https://github.com/vymalo/another-agentic-system/issues/884)) ([b0f08b2](https://github.com/vymalo/another-agentic-system/commit/b0f08b28ab363c9dc7816c5148ae4d8693e824cd))

## [0.24.0](https://github.com/vymalo/another-agentic-system/compare/v0.23.0...v0.24.0) (2026-12-06)


### Features

* **api:** routes to upload, read and delete a person's files (S4) ([#877](https://github.com/vymalo/another-agentic-system/issues/877)) ([673b773](https://github.com/vymalo/another-agentic-system/commit/673b7733970840e343b78d6f844e86a855e5f5ff))
* **embed:** a message carries parts and the application supplies its files (S8) ([#880](https://github.com/vymalo/another-agentic-system/issues/880)) ([1721004](https://github.com/vymalo/another-agentic-system/commit/172100488746e82b671cf7886b8ed50ea964f101))
* **orchestrator:** the application takes the parts of a message (S6) ([#879](https://github.com/vymalo/another-agentic-system/issues/879)) ([e36f34c](https://github.com/vymalo/another-agentic-system/commit/e36f34cff67dd494eb8d49cfb56b1f7cab77a67a))
* **orchestrator:** the chat surface takes the parts of a message (S7) ([#881](https://github.com/vymalo/another-agentic-system/issues/881)) ([3e8b54e](https://github.com/vymalo/another-agentic-system/commit/3e8b54e9c5e17342ffa18d937364ee7117403771))


### Continuous Integration

* **coder-e2e:** keep container logs and health records for the failure dump ([#876](https://github.com/vymalo/another-agentic-system/issues/876)) ([393e88e](https://github.com/vymalo/another-agentic-system/commit/393e88e419a373310d076e11382969cc05da5614))


### Chores

* **deploy:** bump orchestrator to sha-673b773 ([979be36](https://github.com/vymalo/another-agentic-system/commit/979be36cd4e1fa77e824a126c26aa028f82f78d0))

## [0.23.0](https://github.com/vymalo/another-agentic-system/compare/v0.22.0...v0.23.0) (2026-12-06)


### Features

* **artifacts:** PersonFiles adapters over a directory and an S3 bucket ([#874](https://github.com/vymalo/another-agentic-system/issues/874)) ([b482dce](https://github.com/vymalo/another-agentic-system/commit/b482dcec4198d76f93d206f09c24915aadcde59f))
* **core:** carry typed message parts in the log (S1 of the message-parts plan) ([#871](https://github.com/vymalo/another-agentic-system/issues/871)) ([8713d3a](https://github.com/vymalo/another-agentic-system/commit/8713d3a574fefc6dddfdf1bcd758b78ea8fb433e))
* **orchestrator:** A2A adapter sends data parts and file ids ([#875](https://github.com/vymalo/another-agentic-system/issues/875)) ([9ea3ae6](https://github.com/vymalo/another-agentic-system/commit/9ea3ae6ecf68bf36db1ea85ef5c95e709f58973e))
* **ports:** data and file ids on the send request, and the PersonFiles port ([#873](https://github.com/vymalo/another-agentic-system/issues/873)) ([a8a0fcc](https://github.com/vymalo/another-agentic-system/commit/a8a0fcce4036812328f77da071a40b6e71c7ff66))


### Chores

* **deploy:** bump orchestrator to sha-b482dce ([6c54491](https://github.com/vymalo/another-agentic-system/commit/6c54491ac851c4ef18d1b8b13addb681b87959a2))

## [0.22.0](https://github.com/vymalo/another-agentic-system/compare/v0.21.1...v0.22.0) (2026-12-06)


### Features

* **api:** orch_agent_call_duration_seconds, orch_hop_added_seconds and orch_agent_streams_open (ADR 0127, part 2) ([#864](https://github.com/vymalo/another-agentic-system/issues/864)) ([c2521dd](https://github.com/vymalo/another-agentic-system/commit/c2521dd873c9379d0f82b44d48242e9a281d0ad6))
* **api:** orch_rpc_duration_seconds, how long each procedure takes (ADR 0127, part 1) ([#863](https://github.com/vymalo/another-agentic-system/issues/863)) ([d56687f](https://github.com/vymalo/another-agentic-system/commit/d56687f0370a9ec2f019b9c31a9ff46d714ab247))
* **api:** orch_stream_lagged_events_total, the events a stream's queue overflowed (ADR 0127) ([#868](https://github.com/vymalo/another-agentic-system/issues/868)) ([fd5c33f](https://github.com/vymalo/another-agentic-system/commit/fd5c33fa06969b4b366a83a996e386ff464b923d))
* **app:** orch_hop_added_seconds{phase=first_byte}, the orchestrator's time before it calls the agent (ADR 0127) ([#866](https://github.com/vymalo/another-agentic-system/issues/866)) ([fd18c0e](https://github.com/vymalo/another-agentic-system/commit/fd18c0ef6d16372c67d48d72602fdbcfaa510308))
* **chart:** an alert on the orchestrator's own time per event (ADR 0127) ([#865](https://github.com/vymalo/another-agentic-system/issues/865)) ([de67c6b](https://github.com/vymalo/another-agentic-system/commit/de67c6b85c172fea8db4ecd26bace0f1d1b08a0a))
* **chart:** an alert on the orchestrator's time before it calls an agent (ADR 0127) ([#867](https://github.com/vymalo/another-agentic-system/issues/867)) ([f178275](https://github.com/vymalo/another-agentic-system/commit/f178275e43a85a8be042ec4a6b3f87579f5270ed))
* **chart:** the orchestrator dashboard as code (ADR 0127) ([#870](https://github.com/vymalo/another-agentic-system/issues/870)) ([2013a61](https://github.com/vymalo/another-agentic-system/commit/2013a61a8f1d291f68244679d9477280ce8eca9d))
* **chart:** the saturation alerts at the ADR's 80 percent, and an alert on CPU throttling (ADR 0127) ([#869](https://github.com/vymalo/another-agentic-system/issues/869)) ([c15a690](https://github.com/vymalo/another-agentic-system/commit/c15a690f577cd6f7b15684cb2b41c3a657349916))
* **usage:** carry the gateway's billing id on a model call's usage ([#858](https://github.com/vymalo/another-agentic-system/issues/858)) ([4f3168b](https://github.com/vymalo/another-agentic-system/commit/4f3168bcc1de30d05730225a1efcd854dd2da48a))


### Tests

* **orchestrator:** the parity test serves the standard A2A bindings, which adam no longer serves unless asked ([#862](https://github.com/vymalo/another-agentic-system/issues/862)) ([bb8c345](https://github.com/vymalo/another-agentic-system/commit/bb8c345864c27d66be101f81edaaf5f7be56c205))


### Chores

* **deploy:** bump web to sha-4f3168b ([db5d6c5](https://github.com/vymalo/another-agentic-system/commit/db5d6c5f6d40ffc3880afcfde57c5aedb8cfdcc8))
* **orchestrator:** bump adam-rs to f3bcfc7, which reports billingId in the usage call report ([#861](https://github.com/vymalo/another-agentic-system/issues/861)) ([c177f39](https://github.com/vymalo/another-agentic-system/commit/c177f3904a646e05541bd6057d6e6c762da98d25))

## [0.21.1](https://github.com/vymalo/another-agentic-system/compare/v0.21.0...v0.21.1) (2026-12-06)


### Bug Fixes

* **agent-a2a:** a compact call to an agent whose card names no interface goes to where the card was read ([#859](https://github.com/vymalo/another-agentic-system/issues/859)) ([cbb5441](https://github.com/vymalo/another-agentic-system/commit/cbb5441e60f6544638506e2a77bd5f1f61cb7a9c))
* **chart:** the releases section is a page of its own, and the verify flags split on purpose ([#854](https://github.com/vymalo/another-agentic-system/issues/854)) ([3dc9199](https://github.com/vymalo/another-agentic-system/commit/3dc9199679874553f9482b57407c950a36950595))
* **e2e:** read a fired schedule's prompt and origin where the history puts them ([#857](https://github.com/vymalo/another-agentic-system/issues/857)) ([cadc6dc](https://github.com/vymalo/another-agentic-system/commit/cadc6dcd6f6d12cd7207208a160c901bc9681734))


### Tests

* **web:** the screens the pinned browser renders after the schedules screen ([#855](https://github.com/vymalo/another-agentic-system/issues/855)) ([c0e56bf](https://github.com/vymalo/another-agentic-system/commit/c0e56bf6d6baf544f5a2e1547c503695cc1d9f71))


### Chores

* **deploy:** bump orchestrator to sha-11e337a ([499543d](https://github.com/vymalo/another-agentic-system/commit/499543d6542aa178c9ea557de3e51b5aa0cb6e3d))
* **deploy:** bump web to sha-c0e56bf ([26bb04f](https://github.com/vymalo/another-agentic-system/commit/26bb04fe6196d7c60a54f2865263ccd672c9a758))

## [0.21.0](https://github.com/vymalo/another-agentic-system/compare/v0.20.0...v0.21.0) (2026-12-06)


### Features

* **agent-verify:** the check of an agent's Request-Signature for the agents' listener ([#850](https://github.com/vymalo/another-agentic-system/issues/850)) ([45e983d](https://github.com/vymalo/another-agentic-system/commit/45e983dd9b11886b9842fb2ffe0f786da9e961e2))
* **chart:** render server.agentListener.verify, off by default ([#852](https://github.com/vymalo/another-agentic-system/issues/852)) ([5508825](https://github.com/vymalo/another-agentic-system/commit/55088251ac82fd6c88365f99f1afe6e953a14997))
* **config:** server.agentListener.verify, the check of an agent's signature on the thread tools ([#851](https://github.com/vymalo/another-agentic-system/issues/851)) ([524efcb](https://github.com/vymalo/another-agentic-system/commit/524efcb320953f1e52be61cc5385955833a9dac2))
* **schedules:** a schedule kept by the agent through schedules/v1 ([#844](https://github.com/vymalo/another-agentic-system/issues/844)) ([2cb5696](https://github.com/vymalo/another-agentic-system/commit/2cb56964c44917e8bedc59dfdc80f27a34b277ef))


### Bug Fixes

* **dev:** schedules-e2e sends the body of createSchedule as JSON ([#847](https://github.com/vymalo/another-agentic-system/issues/847)) ([06271f1](https://github.com/vymalo/another-agentic-system/commit/06271f1128290031ace53944c46d0aa07243b40d))
* **store-postgres:** list migration 0048_schedules_agent_source ([#849](https://github.com/vymalo/another-agentic-system/issues/849)) ([dbaf83f](https://github.com/vymalo/another-agentic-system/commit/dbaf83fe8a8662b6736c0724a6a98b6027e2c513))


### Chores

* **deploy:** bump web to sha-2cb5696 ([50fde3c](https://github.com/vymalo/another-agentic-system/commit/50fde3c045b87d4d88088a30cdcc8407238fc0ff))

## [0.20.0](https://github.com/vymalo/another-agentic-system/compare/v0.19.0...v0.20.0) (2026-12-06)


### Features

* **web:** the schedules screen and the scheduled-message badge ([#842](https://github.com/vymalo/another-agentic-system/issues/842)) ([3d1f902](https://github.com/vymalo/another-agentic-system/commit/3d1f902c31981a936487e9e11db877aa1a28d941))


### Bug Fixes

* **dev:** give the dev stack orchestrator a leaf, and an unwrap shim in front of its mock model ([#843](https://github.com/vymalo/another-agentic-system/issues/843)) ([94ccdb1](https://github.com/vymalo/another-agentic-system/commit/94ccdb1f6d451b7b608593f5f6ab531c5c95485b))
* **store-postgres:** the migration count test counts 0047_schedules ([#846](https://github.com/vymalo/another-agentic-system/issues/846)) ([9829d0d](https://github.com/vymalo/another-agentic-system/commit/9829d0dfa9905a7f48709776d54dde2d2882e409))

## [0.19.0](https://github.com/vymalo/another-agentic-system/compare/v0.18.0...v0.19.0) (2026-12-05)


### ⚠ BREAKING CHANGES

* **orchestrator:** an agent with a tokenEnv and no wire is refused at startup; set `wire: a2a` for it, or move it to `compact` and drop its token.
* **orchestrator:** orchestrator.provisioner.serviceAccount moved to orchestrator.serviceAccount, which is always rendered; orchestrator.tasks.baseUrl is the model gateway and needs orchestrator.leaf.enabled; without a leaf source no utility model call is made.

### Features

* **orchestrator:** call the agents of ours on the compact signed wire with the person's stamp ([#839](https://github.com/vymalo/another-agentic-system/issues/839)) ([8b04107](https://github.com/vymalo/another-agentic-system/commit/8b041071e34e2688d5068fe8f89352ecf4052997))
* **orchestrator:** the orchestrator holds its own signing leaf and signs utility model calls with it ([#833](https://github.com/vymalo/another-agentic-system/issues/833)) ([7a75ff8](https://github.com/vymalo/another-agentic-system/commit/7a75ff861b1548f41b2b3de5623135375e2784b7))
* **schedules:** orchestrator-owned schedules that fire into a thread ([#841](https://github.com/vymalo/another-agentic-system/issues/841)) ([5ae1719](https://github.com/vymalo/another-agentic-system/commit/5ae171975dc08c045a400c0f3e592f8522846627))


### Documentation

* **api:** the per-message pick is built as model-pick/v1 and reasoning/v1 ([#838](https://github.com/vymalo/another-agentic-system/issues/838)) ([046060c](https://github.com/vymalo/another-agentic-system/commit/046060c3d175cb50a2ae0f4013017b7dd7973d0a))
* **usage-v1:** document the urgency member of a call report ([#840](https://github.com/vymalo/another-agentic-system/issues/840)) ([d47ff55](https://github.com/vymalo/another-agentic-system/commit/d47ff5536253405293e911f1dd232c3f1a4d3fef))


### Tests

* **surface-thread-tools:** give each rig's dispatcher an owner of its own ([#837](https://github.com/vymalo/another-agentic-system/issues/837)) ([670114d](https://github.com/vymalo/another-agentic-system/commit/670114dd17dddda9cc1851058e4a1c539a59e6f8))
* **tools-mcp:** gate the redirect test's imports to Linux like the test ([#835](https://github.com/vymalo/another-agentic-system/issues/835)) ([df7d37e](https://github.com/vymalo/another-agentic-system/commit/df7d37e966d8c5e31697c64fada90f2d7d46157d))


### Chores

* **deploy:** bump orchestrator to sha-670114d ([1da3f6e](https://github.com/vymalo/another-agentic-system/commit/1da3f6e360ee675191945114b32ae6b33826b435))

## [0.18.0](https://github.com/vymalo/another-agentic-system/compare/v0.17.1...v0.18.0) (2026-12-05)


### ⚠ BREAKING CHANGES

* **orchestrator:** the /api/* and /agui/* routes of the chat API are removed, but the probes, the OAuth callback, the client metadata, /api/threads/{threadId}/export, the attachment upload and the three artifact downloads. A client calls POST /rpc/procedure.<name> (or /public/rpc/procedure.<name>) instead; the web and the desktop and mobile apps must move to the generated client.

### Features

* **orchestrator:** errors carry a Problem's other members as details, and a Thread carries its default pick ([#829](https://github.com/vymalo/another-agentic-system/issues/829)) ([81416f3](https://github.com/vymalo/another-agentic-system/commit/81416f392601bf5282ea66869705d4e09d6a75ea))
* **orchestrator:** serve the agents' listener over TLS ([#832](https://github.com/vymalo/another-agentic-system/issues/832)) ([8e57edf](https://github.com/vymalo/another-agentic-system/commit/8e57edf049518467ebe048e9629885d6f83ae06e))
* **orchestrator:** the chat API is CrateStack schemas, served on /rpc only, with a generated SDK and web client (0.18) ([#823](https://github.com/vymalo/another-agentic-system/issues/823)) ([2fa4784](https://github.com/vymalo/another-agentic-system/commit/2fa4784f91ac737afb470a30ab77d0019b974589))


### Bug Fixes

* **dev:** bring seven coder-e2e scenarios to /rpc ([#828](https://github.com/vymalo/another-agentic-system/issues/828)) ([dd9a3bc](https://github.com/vymalo/another-agentic-system/commit/dd9a3bced007863625a27f5bdb7d5044eaafaa01))
* **dev:** e2e-all.sh keeps id_header, which the RPC helper reads ([#825](https://github.com/vymalo/another-agentic-system/issues/825)) ([a8acab9](https://github.com/vymalo/another-agentic-system/commit/a8acab96f2ca609df946375e72409c4ffb275cfd))
* **dev:** the RPC helper gives a success without its null members, as the old routes did ([#827](https://github.com/vymalo/another-agentic-system/issues/827)) ([4b9590e](https://github.com/vymalo/another-agentic-system/commit/4b9590e3308a252a7f630519278730e5580dbb83))
* **web:** read an RPC error's details as the members of the problem, and bring four e2e tests to /rpc ([#830](https://github.com/vymalo/another-agentic-system/issues/830)) ([296662e](https://github.com/vymalo/another-agentic-system/commit/296662e01d4cafa0fd6452975f81529f84932f95))
* **web:** the refused-save stills show the selected braces again, and the browser-auth spec counts a kept file's route ([#831](https://github.com/vymalo/another-agentic-system/issues/831)) ([04b7983](https://github.com/vymalo/another-agentic-system/commit/04b7983962cf410695b2bf6cc8b2a0e5264aa9df))


### Chores

* **deploy:** bump orchestrator to sha-2fa4784 ([a40c1ff](https://github.com/vymalo/another-agentic-system/commit/a40c1ff3b25d9399078bbd7ef05e6d19e4df580e))
* **deploy:** bump orchestrator to sha-81416f3 ([41943c0](https://github.com/vymalo/another-agentic-system/commit/41943c08ee1e67607e9534cecec3fc7313b02462))
* **web:** re-baseline six screens from CI's image after the move to RPC ([#826](https://github.com/vymalo/another-agentic-system/issues/826)) ([bc6b044](https://github.com/vymalo/another-agentic-system/commit/bc6b04401cda779cded166968dd3cb3512f65707))

## [0.17.1](https://github.com/vymalo/another-agentic-system/compare/v0.17.0...v0.17.1) (2026-12-05)


### Build System

* **deps:** allow the BlueOak-1.0.0 licence ([#821](https://github.com/vymalo/another-agentic-system/issues/821)) ([d215a6f](https://github.com/vymalo/another-agentic-system/commit/d215a6fe9cd2df1bad1f98b026b98aaad1e0363b))

## [0.17.0](https://github.com/vymalo/another-agentic-system/compare/v0.16.0...v0.17.0) (2026-12-04)


### Features

* **provisioning:** add dac-plane as an optional agent backend ([#818](https://github.com/vymalo/another-agentic-system/issues/818)) ([d832faf](https://github.com/vymalo/another-agentic-system/commit/d832faf36b23ccb2456365a0201c83b188a569b3))


### Tests

* **e2e:** sign the utility scenarios and follow the Responses API of the orchestrator's model calls ([#820](https://github.com/vymalo/another-agentic-system/issues/820)) ([2641d40](https://github.com/vymalo/another-agentic-system/commit/2641d4054c86ca2248797bd8202dacfdb33ddb24))


### Chores

* **deploy:** bump orchestrator to sha-d832faf ([84c9db2](https://github.com/vymalo/another-agentic-system/commit/84c9db2951352521f8808b94006e5eadb03d1dda))
* **deploy:** bump orchestrator to sha-f3f8e7e ([c8030df](https://github.com/vymalo/another-agentic-system/commit/c8030df509ef150f75649993e0945f56e16e1734))

## [0.16.0](https://github.com/vymalo/another-agentic-system/compare/v0.15.0...v0.16.0) (2026-12-03)


### ⚠ BREAKING CHANGES

* **orchestrator:** the model API key setting is removed. A configuration that names models.endpoints.<name>.apiKey, or sets ORCH_MODEL_API_KEY, is refused at load. The chart gains orchestrator.tasks.baseUrl and no longer gives the orchestrator a model key or a projected token.

### Features

* **orchestrator:** send the orchestrator's own model calls with the person's signed prompt ([#816](https://github.com/vymalo/another-agentic-system/issues/816)) ([82ae9c7](https://github.com/vymalo/another-agentic-system/commit/82ae9c77e5903333f26a2237396b99bb0013b09d))


### Tests

* **orchestrator:** the binary tests take the removed model key out of their configuration ([#817](https://github.com/vymalo/another-agentic-system/issues/817)) ([f3f8e7e](https://github.com/vymalo/another-agentic-system/commit/f3f8e7e2f7bb8fd7125d6b61cbcde89bc22c07e9))

## [0.15.0](https://github.com/vymalo/another-agentic-system/compare/v0.14.0...v0.15.0) (2026-12-03)


### ⚠ BREAKING CHANGES

* **orchestrator:** the prompt signer settings and the JWS envelope form are removed; the prompt-statement/v1 entry has a new shape.

### Features

* **orchestrator:** forward the person's envelope and its binding, and sign nothing ([#811](https://github.com/vymalo/another-agentic-system/issues/811)) ([4f81dcd](https://github.com/vymalo/another-agentic-system/commit/4f81dcd22789efd05cf5d5c9417a2e68c59cb67d))


### Continuous Integration

* **release:** the release pull request fails when an image it would copy is missing ([#814](https://github.com/vymalo/another-agentic-system/issues/814)) ([a0dab14](https://github.com/vymalo/another-agentic-system/commit/a0dab142996f07558c5885b9f55b204b045c5726))


### Chores

* **deploy:** bump orchestrator to sha-7915efc ([1fa2ca4](https://github.com/vymalo/another-agentic-system/commit/1fa2ca424693b778d343e34032d7ce8414607c45))

## [0.14.0](https://github.com/vymalo/another-agentic-system/compare/v0.13.0...v0.14.0) (2026-12-03)


### ⚠ BREAKING CHANGES

* **orchestrator:** `auth.edge` is an unknown key. An edge mode with the thread tools needs `server.agentListener`, and the agents call its port.

### Features

* **chart:** make the bearer of a tool server optional ([#808](https://github.com/vymalo/another-agentic-system/issues/808)) ([a2391f5](https://github.com/vymalo/another-agentic-system/commit/a2391f5e576416e6e0ef16939583d404a750719c))
* **orchestrator:** give the agents a listener of their own and drop auth.edge.trustedPeers ([#806](https://github.com/vymalo/another-agentic-system/issues/806)) ([76b7c8b](https://github.com/vymalo/another-agentic-system/commit/76b7c8b66a47a97da151dc1da0b94047f8a839f1))
* **orchestrator:** record the client kind of a thread, a job and its usage ([#809](https://github.com/vymalo/another-agentic-system/issues/809)) ([7915efc](https://github.com/vymalo/another-agentic-system/commit/7915efc7a433c30725a2461ebf1bbba84fc30b31))
* **orchestrator:** serve every route under a configurable server.basePath ([#803](https://github.com/vymalo/another-agentic-system/issues/803)) ([9b4219a](https://github.com/vymalo/another-agentic-system/commit/9b4219ad5c4a33720b0d0bde8655bdf9cecb1dc0))


### Documentation

* a public roadmap of this repository's own work ([#802](https://github.com/vymalo/another-agentic-system/issues/802)) ([a82e38a](https://github.com/vymalo/another-agentic-system/commit/a82e38ac29657b99f5af08dd04a806012257dd53))
* **api:** cut the API pages over 2,400 words into pages and parts, with their readers ([#807](https://github.com/vymalo/another-agentic-system/issues/807)) ([0b31d44](https://github.com/vymalo/another-agentic-system/commit/0b31d443ed91077876fab993639bbf72571d43ef))
* fix the links into another-adam-rs that its docs revamp broke ([#805](https://github.com/vymalo/another-agentic-system/issues/805)) ([680b149](https://github.com/vymalo/another-agentic-system/commit/680b1490bbdb9d52728b5a312d42afbfa48b333b))
* move design, plans and status out and add a small arc42 ([#797](https://github.com/vymalo/another-agentic-system/issues/797)) ([983afcc](https://github.com/vymalo/another-agentic-system/commit/983afccb224d1476c4de3db2d6f7c43e30401106))


### Build System

* **deps:** move pin-project-lite off the yanked 0.2.17 ([#801](https://github.com/vymalo/another-agentic-system/issues/801)) ([4609ac3](https://github.com/vymalo/another-agentic-system/commit/4609ac3eb8c3ab95f5431e187c5561a0f4fba67f))
* pin the local toolchain in mise.toml ([#796](https://github.com/vymalo/another-agentic-system/issues/796)) ([175aa82](https://github.com/vymalo/another-agentic-system/commit/175aa82722287cbc237b008457372c0faf45bd1e))


### Continuous Integration

* **docs:** limit pages to 2,400 words and put the first pages in plain language ([#800](https://github.com/vymalo/another-agentic-system/issues/800)) ([699b58d](https://github.com/vymalo/another-agentic-system/commit/699b58d34d4edd1379b76057277ac405536da1be))


### Chores

* **deploy:** bump orchestrator to sha-0b31d44 ([79e3afb](https://github.com/vymalo/another-agentic-system/commit/79e3afbc30898dcc0fdec81d4a6012682923d6e5))
* **deploy:** bump orchestrator to sha-76b7c8b ([0191f72](https://github.com/vymalo/another-agentic-system/commit/0191f728a5e654dd1bfe701a73431e5a6b667da2))
* **deploy:** bump orchestrator to sha-9b4219a ([4a9d549](https://github.com/vymalo/another-agentic-system/commit/4a9d54906106886109cd6e8abde3a342ea44a84f))
* **deploy:** bump web to sha-0b31d44 ([d3452ff](https://github.com/vymalo/another-agentic-system/commit/d3452fff4863fbb8521a7bdb7e97bda502a56880))
* **deploy:** bump web to sha-699b58d ([1d3c27d](https://github.com/vymalo/another-agentic-system/commit/1d3c27d12fdf85a32d46aa3920376d4c1a9a55d9))
* **deploy:** bump web to sha-983afcc ([30f6c3e](https://github.com/vymalo/another-agentic-system/commit/30f6c3e62d313da1f02009b28ab28a8c4432092d))
* **web:** re-baseline the screens from CI's own image ([#804](https://github.com/vymalo/another-agentic-system/issues/804)) ([1c1a7e0](https://github.com/vymalo/another-agentic-system/commit/1c1a7e0b3f6e8daa4b01db061e67c3108fee9bd3))

## [0.13.0](https://github.com/vymalo/another-agentic-system/compare/v0.12.0...v0.13.0) (2026-12-02)


### Features

* **agui:** answer a CBOR sequence beside SSE ([#789](https://github.com/vymalo/another-agentic-system/issues/789)) ([d85fc32](https://github.com/vymalo/another-agentic-system/commit/d85fc3282295909fab81b51995ded08b0ff40529))
* **api:** read a run request sent as CBOR up to the run limit ([#790](https://github.com/vymalo/another-agentic-system/issues/790)) ([d565eb5](https://github.com/vymalo/another-agentic-system/commit/d565eb50f670416a837efe06edc3c20982ae1007))
* **auth:** trust the edge identity stamp from the edge peers only ([#791](https://github.com/vymalo/another-agentic-system/issues/791)) ([1ca5b94](https://github.com/vymalo/another-agentic-system/commit/1ca5b94defaf07ace4b38f52bfe43a82c6904a91))
* **chart:** add auth.mode for the edge's identity stamp and networkPolicy.callers ([#794](https://github.com/vymalo/another-agentic-system/issues/794)) ([7c70d8e](https://github.com/vymalo/another-agentic-system/commit/7c70d8eb2aa4bac06d3c8a2adbc1f1e17f76fdda))
* **prompt:** accept a COSE_Sign1 prompt envelope beside the compact JWS ([#792](https://github.com/vymalo/another-agentic-system/issues/792)) ([d8b8486](https://github.com/vymalo/another-agentic-system/commit/d8b84863f9c90b7c332c993d47302bf736731acb))


### Documentation

* **api:** record how the body limits line up with the edge limits ([#793](https://github.com/vymalo/another-agentic-system/issues/793)) ([be21bd3](https://github.com/vymalo/another-agentic-system/commit/be21bd33ef1b3884728f137ccc7db5c73d2647f9))


### Build System

* **store-sqlite:** accept rusqlite 0.38 to 0.41 ([#786](https://github.com/vymalo/another-agentic-system/issues/786)) ([e115bfd](https://github.com/vymalo/another-agentic-system/commit/e115bfd054c187462455bd217c249aac6c519110))


### Chores

* **deploy:** bump orchestrator to sha-3842db0 ([dda65af](https://github.com/vymalo/another-agentic-system/commit/dda65af3c0565b19be641a4905396784a12a65e2))
* **deploy:** bump orchestrator to sha-be21bd3 ([94f79b9](https://github.com/vymalo/another-agentic-system/commit/94f79b92f280163bd99e98e7fac4399c10cdb32d))
* **deploy:** bump orchestrator to sha-e115bfd ([1c2bde2](https://github.com/vymalo/another-agentic-system/commit/1c2bde2a71db7bafcc74c734b0c2797b153ed76a))
* **deploy:** bump web to sha-d8b8486 ([e696479](https://github.com/vymalo/another-agentic-system/commit/e696479942f0c80c972ca3f43ee5a61c5eadebf7))

## [0.12.0](https://github.com/vymalo/another-agentic-system/compare/v0.11.0...v0.12.0) (2026-12-01)


### ⚠ BREAKING CHANGES

* **provisioner:** a configuration whose provisioner.kinds or provisioner.forms names workspace or factory no longer loads (exit 78), and neither does a chart value that does.

### Features

* **api:** serve a public API catalogue at /.well-known/api-catalog ([#783](https://github.com/vymalo/another-agentic-system/issues/783)) ([9dc97cd](https://github.com/vymalo/another-agentic-system/commit/9dc97cd35643c87dcf58acd36c2feb7253f033e7))
* **chart:** the injector as the bridge: optional budget, NetworkPolicy identity, account header ([#777](https://github.com/vymalo/another-agentic-system/issues/777)) ([7309a64](https://github.com/vymalo/another-agentic-system/commit/7309a64089fd0cb1e347b412b3d7c3ba3ce19eba))
* **orchestrator:** server.internal.injector gives the injector's lease lookups a caller ([#776](https://github.com/vymalo/another-agentic-system/issues/776)) ([d3620c6](https://github.com/vymalo/another-agentic-system/commit/d3620c6db4f0ebbc6f103620f845321fb04ee79e))


### Bug Fixes

* **agui:** hold the snapshot cache with tokio's Mutex ([#784](https://github.com/vymalo/another-agentic-system/issues/784)) ([3842db0](https://github.com/vymalo/another-agentic-system/commit/3842db0691ecd54ad3e09d2e832eaa86f189343a))
* **store-postgres:** the routines test ignores functions an extension owns ([#779](https://github.com/vymalo/another-agentic-system/issues/779)) ([4819167](https://github.com/vymalo/another-agentic-system/commit/48191675e45c2e273034d91baf4a7d5356e68a92))


### Performance

* **agui:** fold a thread's log once and keep the projection (ANR-1701) ([#780](https://github.com/vymalo/another-agentic-system/issues/780)) ([4c69fe7](https://github.com/vymalo/another-agentic-system/commit/4c69fe7c4b172596eb51782599ae3031d65bddc5))
* **app:** person_said reads only the person's messages (ANR-1717) ([#781](https://github.com/vymalo/another-agentic-system/issues/781)) ([79a351a](https://github.com/vymalo/another-agentic-system/commit/79a351acf6129ad2aeae971dd8728b3bf2f5a8ad))
* **store-postgres:** index the thread search and latest_events ([#775](https://github.com/vymalo/another-agentic-system/issues/775)) ([66867dc](https://github.com/vymalo/another-agentic-system/commit/66867dcf41f039508a5187b8bd0bb3d127e63233))
* **store-postgres:** one pg_notify per commit over unnest (ANR-1703) ([#773](https://github.com/vymalo/another-agentic-system/issues/773)) ([8936bc8](https://github.com/vymalo/another-agentic-system/commit/8936bc8ba9e7929adff420b2c2a4cacd62f59545))


### Refactoring

* **provisioner:** remove the workspace and factory agent kinds; only coder remains ([#778](https://github.com/vymalo/another-agentic-system/issues/778)) ([a11f8e9](https://github.com/vymalo/another-agentic-system/commit/a11f8e9a0b17d7d6bb3072780a76caa56cfb66ca))


### Chores

* **deploy:** bump orchestrator to sha-4819167 ([7dff7ae](https://github.com/vymalo/another-agentic-system/commit/7dff7aeb741c727df266073d5a8cd224c4dfe48d))
* **deploy:** bump orchestrator to sha-a11f8e9 ([76e71ae](https://github.com/vymalo/another-agentic-system/commit/76e71ae56a03eb237db692108d7811facb5fba98))
* **deploy:** bump orchestrator to sha-dc64336 ([35fe5f9](https://github.com/vymalo/another-agentic-system/commit/35fe5f9b0eedd06f2e09c93017a1e66f27a44c79))
* **deploy:** bump web to sha-a11f8e9 ([0de6b98](https://github.com/vymalo/another-agentic-system/commit/0de6b9851861ba1f42dd72f8b17055e09cfeed85))

## [0.11.0](https://github.com/vymalo/another-agentic-system/compare/v0.10.0...v0.11.0) (2026-11-29)


### ⚠ BREAKING CHANGES

* **provisioner:** send the person\x27s account in the agent form (ANR-1321)

### Features

* **agent-a2a:** a prompt statement is built and signed at send time (ANR-1425) ([a8b5b69](https://github.com/vymalo/another-agentic-system/commit/a8b5b69cb21b1da1fd7680ea8170613c67198133))
* **agent:** a message\x27s files reach the agent as URL parts, never bytes (ANR-1434) ([2644733](https://github.com/vymalo/another-agentic-system/commit/26447333cae3ce284df5df60e7abd58fbdb41468))
* **api:** a helper-session start carries the prompt signature (ANR-1383) ([3578e31](https://github.com/vymalo/another-agentic-system/commit/3578e31b589cfe94bd5e38c563ef9108f2c6cc6e))
* **api:** a helper-session start keeps the claims it signs (ANR-1441) ([#711](https://github.com/vymalo/another-agentic-system/issues/711)) ([92e6a13](https://github.com/vymalo/another-agentic-system/commit/92e6a130a1b268672a1c8e8cd57ee6344c8aeccd))
* **api:** a signed prompt carries the claims computed at intake (ANR-1422) ([05d6821](https://github.com/vymalo/another-agentic-system/commit/05d68215bdfc55e00690d12837f5aa88e4fbd9a2))
* **api:** utoipa on the thread routes, the openapi command and the drift test (ANR-1120) ([#752](https://github.com/vymalo/another-agentic-system/issues/752)) ([b37990a](https://github.com/vymalo/another-agentic-system/commit/b37990abea47ea9c3a62e17c7ce8611d9cc2694d))
* **app:** a brand-new thread's first message is admitted too (ANR-1650) ([#758](https://github.com/vymalo/another-agentic-system/issues/758)) ([5ccb26b](https://github.com/vymalo/another-agentic-system/commit/5ccb26b16b553992b2e952a9a799abba8cb0e174))
* **app:** a job waits for a slot and parks past admission_wait, never fails (ANR-775) ([#753](https://github.com/vymalo/another-agentic-system/issues/753)) ([e981ba4](https://github.com/vymalo/another-agentic-system/commit/e981ba47d8cfaef2992c9764f068524a21414c68))
* **auth:** a signing client's prompt is checked at intake (ANR-1338) ([d69c4ce](https://github.com/vymalo/another-agentic-system/commit/d69c4cefa3abdf9f0bd4b42faca7b84bb86ec5f6))
* **auth:** read the issuer's keys over http at a cluster-local name in production ([#730](https://github.com/vymalo/another-agentic-system/issues/730)) ([9a4dfe6](https://github.com/vymalo/another-agentic-system/commit/9a4dfe64667dff22d727530f73776f9593943456))
* **bin:** --profile local, and the internal auth mode it needs (ANR-787, ADR 0099 T1) ([#756](https://github.com/vymalo/another-agentic-system/issues/756)) ([3d42dfc](https://github.com/vymalo/another-agentic-system/commit/3d42dfc9568d57234627110dcf4472d48a19ba9a))
* **chart:** an external database, no CNPG cluster ([#718](https://github.com/vymalo/another-agentic-system/issues/718)) ([ccc7aa5](https://github.com/vymalo/another-agentic-system/commit/ccc7aa5f3886b9bfa3d60dc3b6715ed0eb2711d2))
* **chart:** attach an MCP search server by URL, with no search pod (ANR-1648) ([#759](https://github.com/vymalo/another-agentic-system/issues/759)) ([0f29fa6](https://github.com/vymalo/another-agentic-system/commit/0f29fa6d8710229d11a6e394f1642c85c5fbac49))
* **chart:** example alert rules for running out, off by default (ANR-339) ([65ec31a](https://github.com/vymalo/another-agentic-system/commit/65ec31ad535fc8758474c2f322ac587dbcbce3cb))
* **chart:** orchestrator.replicas, a rolling update and a disruption budget above one ([#729](https://github.com/vymalo/another-agentic-system/issues/729)) ([1f930ae](https://github.com/vymalo/another-agentic-system/commit/1f930aea2394eae5656d7f1b91bd741922f2705c))
* **chart:** the orchestrator's identity for OpenBao and CA bundles for the provisioner ([#770](https://github.com/vymalo/another-agentic-system/issues/770)) ([ccdd6cc](https://github.com/vymalo/another-agentic-system/commit/ccdd6ccc27787cb7d58232e753a367f6a9a578a6))
* **child-sessions:** the card says what a helper takes, and a person edits or deletes a session (ANR-224) ([c0cd230](https://github.com/vymalo/another-agentic-system/commit/c0cd23023d8291e89f1daa6ea993d9f3ed30f3b8))
* **config:** log.filter in the file, --check, and the chart on the file (ANR-959) ([#755](https://github.com/vymalo/another-agentic-system/issues/755)) ([80206bc](https://github.com/vymalo/another-agentic-system/commit/80206bc8f2c5618cfa8abdeb4b240a6a7d96c677))
* **config:** the prompt statement's aud and signer, and the production refusals (ANR-1430) ([#709](https://github.com/vymalo/another-agentic-system/issues/709)) ([229baec](https://github.com/vymalo/another-agentic-system/commit/229baec6a1cdc839bba7ab630b844ca600f99c34))
* **memory:** erase a person's notes and settings (ANR-314, WIP checkpoint) ([#751](https://github.com/vymalo/another-agentic-system/issues/751)) ([cf15021](https://github.com/vymalo/another-agentic-system/commit/cf15021f40dc0b6c5a7799a3899b467ba854ee79))
* **memory:** the memory notes port, its testkit and the Postgres adapter (ANR-294) ([#662](https://github.com/vymalo/another-agentic-system/issues/662)) ([6a4efcb](https://github.com/vymalo/another-agentic-system/commit/6a4efcbc39afdbcb08810a350342be6b4928fe70))
* **orchestrator:** suggestions as the third utility-model task (ANR-1407) ([8a5c263](https://github.com/vymalo/another-agentic-system/commit/8a5c2631c53cb9e7afb574fb217d9098ac7775ad))
* **orchestrator:** the database pool is set from the configuration and the chart ([#728](https://github.com/vymalo/another-agentic-system/issues/728)) ([a7e2683](https://github.com/vymalo/another-agentic-system/commit/a7e2683ebb52a057ec0b1b98027e3e7c1ce12705))
* **owners:** move every owner key to the sub, operator-driven and reversible (ANR-1524) ([6a681c4](https://github.com/vymalo/another-agentic-system/commit/6a681c420c7bd7c3553466c8b515600f11b79422))
* **owners:** the dry run of the owner-key migration, and the map it reads (ANR-1523) ([0704a08](https://github.com/vymalo/another-agentic-system/commit/0704a08b166103c9475f5f86c6e5421d9160113e))
* **provisioner:** send the person\x27s account in the agent form (ANR-1321) ([1839b91](https://github.com/vymalo/another-agentic-system/commit/1839b913d9c950bc0f86427e62133cb68163e8eb))
* **provisioner:** the chart can configure a provisioner, and there is a factory kind (ANR-1655) ([#757](https://github.com/vymalo/another-agentic-system/issues/757)) ([7bafa90](https://github.com/vymalo/another-agentic-system/commit/7bafa90b11e9015d2a9dab86a3836116e619140b))
* **statement:** the token's subject, and the leaf's end, bound the statement (ANR-1429) ([#747](https://github.com/vymalo/another-agentic-system/issues/747)) ([b0561f0](https://github.com/vymalo/another-agentic-system/commit/b0561f0e89ec0cee1920da21038b60b9e4ae5d99))
* **store:** admission is one function in the commit\x27s transaction (ANR-1149) ([a9d89e8](https://github.com/vymalo/another-agentic-system/commit/a9d89e8463c32f5f291dd0e805813200092a159f))
* **store:** bound a transaction\x27s statements with database.statementTimeoutMs (ANR-845) ([3a467be](https://github.com/vymalo/another-agentic-system/commit/3a467beac56d72944b6f9f8d55b70cc7490f92fd))
* **store:** claims, watches and the park in PostgreSQL, ADR 0107 slice P3 (ANR-1372) ([ca06575](https://github.com/vymalo/another-agentic-system/commit/ca06575448f6accb80d5ba5199ef0313bd2e0f07))
* **thread-tools:** a pasted key is checked, proved and kept (ANR-644) ([#742](https://github.com/vymalo/another-agentic-system/issues/742)) ([330934e](https://github.com/vymalo/another-agentic-system/commit/330934e40069f42c399501a91bd117020a7bc888))
* **thread-tools:** the window tools open, look, act and close on the fake adapter (ANR-332) ([#661](https://github.com/vymalo/another-agentic-system/issues/661)) ([05d0e8c](https://github.com/vymalo/another-agentic-system/commit/05d0e8cc9b1703ba91616fdbd29a30d0630fb3d8))
* **web:** name the stills that sit above half of the screenshot bound (ANR-1351) ([#659](https://github.com/vymalo/another-agentic-system/issues/659)) ([0dfb8ba](https://github.com/vymalo/another-agentic-system/commit/0dfb8bad6fea1b9f64c7282ddc303b481e8afed4))
* **web:** suggestion chips under the last answer (ANR-1408) ([917e5c1](https://github.com/vymalo/another-agentic-system/commit/917e5c11557275dda252aa36493089bdb714ef46))
* **web:** the person picks the interface language from the deployment's list (ANR-957) ([#667](https://github.com/vymalo/another-agentic-system/issues/667)) ([bbed34b](https://github.com/vymalo/another-agentic-system/commit/bbed34bd1dbef1d609ed0d5c4de1b9a209978375))
* **web:** the screenshot bound is configuration with a documented default (ANR-Q149) ([#664](https://github.com/vymalo/another-agentic-system/issues/664)) ([92eff3b](https://github.com/vymalo/another-agentic-system/commit/92eff3b030ec06d2565678de4cfcd8cf97c7a9a5))
* **web:** the screenshot bound's default is 0.1 % (owner's answer to ANR-Q149) ([#665](https://github.com/vymalo/another-agentic-system/issues/665)) ([3fd5ff3](https://github.com/vymalo/another-agentic-system/commit/3fd5ff339fe4e3354f89015355b486ddacb54fbb))


### Bug Fixes

* **agent-a2a:** one Payloads alias in the prompt-statement tests ([#737](https://github.com/vymalo/another-agentic-system/issues/737)) ([467a417](https://github.com/vymalo/another-agentic-system/commit/467a417396421ecbe1c4524957d905b13be4e7ba))
* **api:** a signing client's fork and edit are checked for a prompt signature (ANR-1375) ([#694](https://github.com/vymalo/another-agentic-system/issues/694)) ([d4e78d0](https://github.com/vymalo/another-agentic-system/commit/d4e78d06a506d0891dd9ad28ca16a9e774d81917))
* **api:** a Stop & send keeps its message\x27s prompt signature (ANR-1376) ([11e7c5e](https://github.com/vymalo/another-agentic-system/commit/11e7c5eaeafcb0e45849dcca138b8a918ee58f6e))
* **api:** main compiles again and the fork carries the checked envelope (ANR-1375 follow-up) ([#697](https://github.com/vymalo/another-agentic-system/issues/697)) ([3b54a44](https://github.com/vymalo/another-agentic-system/commit/3b54a44ce2e932794d57a968580356005fc25774))
* **chart:** regenerate the chat folder golden after the tools selection (ANR-394) ([b077261](https://github.com/vymalo/another-agentic-system/commit/b0772610942ab4b3471e6b8a235490cc1eab53e2))
* **chart:** render the MCP protocol of a tool server from values ([#766](https://github.com/vymalo/another-agentic-system/issues/766)) ([2d8e551](https://github.com/vymalo/another-agentic-system/commit/2d8e5513134147b985d28323afcce06a59c0f233))
* **chart:** the alert thresholds are read from the rule's expr block (ANR-1450) ([#710](https://github.com/vymalo/another-agentic-system/issues/710)) ([00d7aac](https://github.com/vymalo/another-agentic-system/commit/00d7aacce3c777a2ba38b80f86a290c4d4515fbe))
* **chart:** write server.listen in the orchestrator's configuration ([#727](https://github.com/vymalo/another-agentic-system/issues/727)) ([eb5bc8c](https://github.com/vymalo/another-agentic-system/commit/eb5bc8c539cf0f01d1b2b9ced066eb8a11959755))
* **compose:** one mock-injector block in the live override (ANR-1586) ([#740](https://github.com/vymalo/another-agentic-system/issues/740)) ([7d492bd](https://github.com/vymalo/another-agentic-system/commit/7d492bdb83b04a5a2eb5321570debacb740d0bc4))
* **compose:** the live override puts the mock injector with the mocks (ANR-332 follow-up) ([#736](https://github.com/vymalo/another-agentic-system/issues/736)) ([6acc2b7](https://github.com/vymalo/another-agentic-system/commit/6acc2b7875c412a8814497bbfa59e36ab01ea11f))
* **docs-check:** fail on a committed merge conflict (ANR-1359) ([a7036b0](https://github.com/vymalo/another-agentic-system/commit/a7036b0dd5c947317c8246257c98c322586aed63))
* **docs:** name the three diagrams the accessible-name rule reached after they merged (ANR-1105) ([e48335a](https://github.com/vymalo/another-agentic-system/commit/e48335a67d0f4b68394ecec6e8094dd2838b7148))
* **docs:** the current pin does have a real-image run of the child-sessions scenario (ANR-1377) ([027ae5c](https://github.com/vymalo/another-agentic-system/commit/027ae5c7a2010cef320ab6afac6c41c82f3d1d96))
* **docs:** the suggestions example's history golden (ANR-1504) ([#720](https://github.com/vymalo/another-agentic-system/issues/720)) ([995af18](https://github.com/vymalo/another-agentic-system/commit/995af1818403e8a1b8e20fa0a505f4fa1ec70094))
* **orchestrator:** the auth-limits test's Principal names no token subject (ANR-1429) ([#754](https://github.com/vymalo/another-agentic-system/issues/754)) ([1f2d64c](https://github.com/vymalo/another-agentic-system/commit/1f2d64cd661de8fb69ca83f0d7ee18eaaf90cbfd))
* **orchestrator:** the lints toolchain 1.98's clippy adds (ANR-1404) ([#691](https://github.com/vymalo/another-agentic-system/issues/691)) ([5c20992](https://github.com/vymalo/another-agentic-system/commit/5c20992c4dee0a5f18271b2550bc527c11d2ec5a))
* **ports:** an Anthropic key is not an OpenAI key ([#744](https://github.com/vymalo/another-agentic-system/issues/744)) ([1938cdb](https://github.com/vymalo/another-agentic-system/commit/1938cdb74ecd85509ae6faf4d583a16d60d5a869))
* **ports:** bind the account before tokio::join! in the provisioner testkit (ANR-1404) ([#674](https://github.com/vymalo/another-agentic-system/issues/674)) ([213a7c6](https://github.com/vymalo/another-agentic-system/commit/213a7c61b78381c26a32390fa162e681f76d92dd))
* **store-postgres:** drop the redundant FromSql import in codec's tests (ANR-1404) ([#701](https://github.com/vymalo/another-agentic-system/issues/701)) ([aca4611](https://github.com/vymalo/another-agentic-system/commit/aca4611b19e8d1759e18f84f0931cee51612cc30))
* **store:** main compiles its test targets and the derived dev configs agree again ([be7f323](https://github.com/vymalo/another-agentic-system/commit/be7f323dab009a9956a2272d995128f9217bae56))
* **store:** the usage reads begin REPEATABLE READ instead of setting it after a query (ANR-845) ([a572024](https://github.com/vymalo/another-agentic-system/commit/a572024ef418534410690334a7edbd91e167d7ab))
* **test:** main's check and coder-e2e flakes, by their root causes ([#739](https://github.com/vymalo/another-agentic-system/issues/739)) ([1e67777](https://github.com/vymalo/another-agentic-system/commit/1e67777e355049fb2ceb5394cf9722c8dfdafe66))
* **thread-token:** use as_chunks in the test, as the source already does ([b898f41](https://github.com/vymalo/another-agentic-system/commit/b898f4131863414a25048b109bf8dac45bbbb26d))


### Refactoring

* **orchestrator:** only tokio::sync, no std lock, once-cell or channel anywhere ([#765](https://github.com/vymalo/another-agentic-system/issues/765)) ([51cb262](https://github.com/vymalo/another-agentic-system/commit/51cb262440f38d03bd20d3380a018616ca96b45b))
* **signed-request:** write and open the claims with cratestack-cose (ANR-1342) ([b2fb09c](https://github.com/vymalo/another-agentic-system/commit/b2fb09ca6cc310228d41129ead7b7474c50d39e8))


### Documentation

* adopt the AA-SSDLC skills ([#768](https://github.com/vymalo/another-agentic-system/issues/768)) ([5501534](https://github.com/vymalo/another-agentic-system/commit/5501534b5d0230f6c8e2e03927d122a7299ca732))
* **adr:** suggestions are a third utility-model task (ANR-1406) ([1e3ad08](https://github.com/vymalo/another-agentic-system/commit/1e3ad08d3a7db42fd26e47af10c0df0edeee1956))
* **adr:** what a helper-session start signs, and which clock checks iat (ANR-1424) ([#705](https://github.com/vymalo/another-agentic-system/issues/705)) ([0c66917](https://github.com/vymalo/another-agentic-system/commit/0c669177bb00ba9af0e45cecd4e9dac17e57e1f9))
* **adr:** what ADR 0008's "nothing is cached" forbids, and what it does not (ANR-1702) ([#761](https://github.com/vymalo/another-agentic-system/issues/761)) ([132c590](https://github.com/vymalo/another-agentic-system/commit/132c5904467f2ff29f70ce7bd1750528085cea57))
* **api:** a fork keeps the parent\x27s suggestions as history; its own jobs ask again (ANR-1510) ([acd51c6](https://github.com/vymalo/another-agentic-system/commit/acd51c61dcfb8d715b24fdebadbb0bd307834a0b))
* **api:** a Reference to Extensions group and a checked status on every contract page (ANR-925) ([5de555d](https://github.com/vymalo/another-agentic-system/commit/5de555df98e51bd6bec4ba1be924197ea774f387))
* **api:** make four extension statuses and pages say what is true (ANR-1377) ([76960e8](https://github.com/vymalo/another-agentic-system/commit/76960e8181231f6f654eacb4ef174e3d374d099b))
* **api:** record the attachment decisions and the planned message contract (ANR-1433) ([36851a8](https://github.com/vymalo/another-agentic-system/commit/36851a801f1c3e100cc4a8e6aaccbfeec2847c93))
* **api:** the prompt-statement/v1 contract page and its two index rows (ANR-1432) ([#725](https://github.com/vymalo/another-agentic-system/issues/725)) ([1df7d58](https://github.com/vymalo/another-agentic-system/commit/1df7d5856c59362ad0650234c3c04fda4bbc92e9))
* **architecture:** a run is open while the thread is verifying too (ANR-1394) ([3699850](https://github.com/vymalo/another-agentic-system/commit/36998504934d25d73ab8951fada21b31f8dc51d6))
* **child-sessions:** the start config, and the session config (ANR-1094) ([#702](https://github.com/vymalo/another-agentic-system/issues/702)) ([4050654](https://github.com/vymalo/another-agentic-system/commit/405065456af16e86a063f0e9bc1543b1162b4646))
* **concepts:** the remaining terms, a diagram and the glossary (ANR-926) ([681d832](https://github.com/vymalo/another-agentic-system/commit/681d832fe5ae0d328b4eb5282264529dc22ae5cc))
* **contributing:** the Contributing section and a Writing docs page (ANR-927) ([ee0d17a](https://github.com/vymalo/another-agentic-system/commit/ee0d17a868fe0bae976d0da52de37a8c43c5da87))
* **contributing:** tokio-postgres, not sqlx, and one home for the docs rules (ANR-1411) ([9fa6a32](https://github.com/vymalo/another-agentic-system/commit/9fa6a32d77613d19042aa8d3af6931fcf65d1d71))
* **decisions:** accept 0116 ([#771](https://github.com/vymalo/another-agentic-system/issues/771)) ([dd8d71f](https://github.com/vymalo/another-agentic-system/commit/dd8d71f2cb0d72fa815e020945f03e6c6e97e109))
* **diagrams:** name every Mermaid diagram for a screen reader (ANR-1105) ([#668](https://github.com/vymalo/another-agentic-system/issues/668)) ([263194d](https://github.com/vymalo/another-agentic-system/commit/263194da7f0240b3109d3ad6dd61cb34794536fc))
* docs for people and docs for agents live apart (ANR-1003) ([#735](https://github.com/vymalo/another-agentic-system/issues/735)) ([b95a118](https://github.com/vymalo/another-agentic-system/commit/b95a11869e4115bbd50b0b1d253e8a9aa54548ef))
* **getting-started:** a real first success on the local stack (ANR-921) ([7e7cf6f](https://github.com/vymalo/another-agentic-system/commit/7e7cf6fdb566506f024f233781e11384e0b21b8e))
* **getting-started:** the Deploy next step links the Guides page (ANR-1414) ([a2a2c6b](https://github.com/vymalo/another-agentic-system/commit/a2a2c6b3ae2bb82b72abc2fc584bd9b4b60a73ed))
* **guides:** a Guides → Operate section for the day-2 work (ANR-924) ([#685](https://github.com/vymalo/another-agentic-system/issues/685)) ([afcac00](https://github.com/vymalo/another-agentic-system/commit/afcac00dcc9ca76fac5718f17ff95aa6b82859dc))
* **guides:** read the Guides pages in layers (ANR-1421) ([#690](https://github.com/vymalo/another-agentic-system/issues/690)) ([b851c3c](https://github.com/vymalo/another-agentic-system/commit/b851c3ca42147a203f5120b899b5c951057203ce))
* **guides:** the Deploy guide, from an empty cluster to a signed-in person (ANR-923) ([e1ec41a](https://github.com/vymalo/another-agentic-system/commit/e1ec41ad1a7c032aedf21570354040cd906c07af))
* **questions:** a routed thread's mention and ask still reach the shared coder (ANR-1079) ([#658](https://github.com/vymalo/another-agentic-system/issues/658)) ([91c4975](https://github.com/vymalo/another-agentic-system/commit/91c497540a6d7fcc7f1d43130629b26bee35b8c8))
* restructure the docs by AA-SSDLC ([#769](https://github.com/vymalo/another-agentic-system/issues/769)) ([5d941b6](https://github.com/vymalo/another-agentic-system/commit/5d941b6205c8b061f8baaa8bc1cf2dc8de1a4315))
* **roadmap:** what is missing, incomplete and long, per repository ([#671](https://github.com/vymalo/another-agentic-system/issues/671)) ([5646ed3](https://github.com/vymalo/another-agentic-system/commit/5646ed3744c3a725817c86ae03a26248c080056a))
* writing-docs.md states the two trees, and the ADR says it is built (ANR-1570) ([#741](https://github.com/vymalo/another-agentic-system/issues/741)) ([1001420](https://github.com/vymalo/another-agentic-system/commit/10014206485e803051ddccf9171e753af11aac22))


### Tests

* **agent-a2a:** a steer carries its own statement, and the statement is in no log line (ANR-1431) ([#734](https://github.com/vymalo/another-agentic-system/issues/734)) ([3764db9](https://github.com/vymalo/another-agentic-system/commit/3764db9aa68ad1d69382821509f99be5c03c07ab))
* **chat:** the chat folder's first request stays under 5,000 tokens (ANR-394) ([#676](https://github.com/vymalo/another-agentic-system/issues/676)) ([18bd2be](https://github.com/vymalo/another-agentic-system/commit/18bd2be6fea8c83d09255027065c7081f6b1adeb))
* **dev:** a child round is counted once in the person\x27s month (ANR-633) ([7f6ef63](https://github.com/vymalo/another-agentic-system/commit/7f6ef631b05d2448408a6810a5d02e96e034a45a))
* **dev:** name a busy port, and prove two stacks do not share volumes (ANR-136) ([#698](https://github.com/vymalo/another-agentic-system/issues/698)) ([08c7e9f](https://github.com/vymalo/another-agentic-system/commit/08c7e9f6f38820e1c51f04072704f4334deddd61))
* **dev:** the owner-key move on the API, under the sub claim (ANR-1525) ([e069b50](https://github.com/vymalo/another-agentic-system/commit/e069b50483480d7eae272c34a9869a582c9f95b0))
* **dev:** the prompt statement on the real coder, behind a mock injector (ANR-1540) ([84ce4e2](https://github.com/vymalo/another-agentic-system/commit/84ce4e2243ff2e851436a351c07b2b152af5807a))
* **dev:** the scenarios make v7 thread ids, so recent is creation order (ANR-1340) ([#695](https://github.com/vymalo/another-agentic-system/issues/695)) ([9b30afb](https://github.com/vymalo/another-agentic-system/commit/9b30afb7506a0ab1e611bee0879a4a792be207ef))
* **dev:** the split scenario counts the agent's answer, not a late status run (ANR-1593) ([#743](https://github.com/vymalo/another-agentic-system/issues/743)) ([7bd06a2](https://github.com/vymalo/another-agentic-system/commit/7bd06a21d115ec496e2afeed4c7f5a3e54721a23))
* **dev:** the suggestions scenario, and what a slow model costs (ANR-1409) ([3b124c3](https://github.com/vymalo/another-agentic-system/commit/3b124c3b7ca8e37930a4f50bcf5a5bc2c4a0c87a))
* main's CI green again (sub-e2e map, live compose, shellcheck, stale core tests, digest) ([#733](https://github.com/vymalo/another-agentic-system/issues/733)) ([fe3b674](https://github.com/vymalo/another-agentic-system/commit/fe3b6742cb42b2739c38e4bd3503e09a07ac28db))
* **ports:** a prefix another provider issues inside one of ours is refused (ANR-644) ([#749](https://github.com/vymalo/another-agentic-system/issues/749)) ([80942c5](https://github.com/vymalo/another-agentic-system/commit/80942c5c6012110fff2c5b307c6fb4b686d77b15))


### Build System

* **adam:** the stack's pin to adam-rs 5883708, with the chat's modes (ANR-983) ([#663](https://github.com/vymalo/another-agentic-system/issues/663)) ([58ccfd4](https://github.com/vymalo/another-agentic-system/commit/58ccfd43ba80a991e7a853349a6af98087b1c9cf))
* internal crates come from the root workspace ([#748](https://github.com/vymalo/another-agentic-system/issues/748)) ([9c1aa6c](https://github.com/vymalo/another-agentic-system/commit/9c1aa6cd0664c2548c3eda2fb7cc440f41d9c594))
* **orchestrator:** the workspace's Rust toolchain to 1.98 (ANR-1328) ([#655](https://github.com/vymalo/another-agentic-system/issues/655)) ([e9a4e7d](https://github.com/vymalo/another-agentic-system/commit/e9a4e7dd7549c3a8b56da24663e19f5e82dd09dd))
* **rust:** cargo-deny in both workspaces, and one place for the versions (ANR-1602) ([#745](https://github.com/vymalo/another-agentic-system/issues/745)) ([a364836](https://github.com/vymalo/another-agentic-system/commit/a36483608812f7326c5fb1a16a9a5df5b603679e))


### Continuous Integration

* cancel only a closed pull request's own pull_request and push runs ([#746](https://github.com/vymalo/another-agentic-system/issues/746)) ([a79cecb](https://github.com/vymalo/another-agentic-system/commit/a79cecb6fc7869426f0c785fe729fc1f9053776d))
* **orchestrator:** lint and test side by side, with check the one required status (ANR-1706) ([#760](https://github.com/vymalo/another-agentic-system/issues/760)) ([68b0ed2](https://github.com/vymalo/another-agentic-system/commit/68b0ed2d3b4ff7ca07e4ff0d52a90264dca027ea))
* **orchestrator:** the check job's test build fits a runner's disk (ANR-1491) ([#712](https://github.com/vymalo/another-agentic-system/issues/712)) ([1c8c820](https://github.com/vymalo/another-agentic-system/commit/1c8c8209cb5a093fd2c3275eeebde250a7450d76))
* **workflows:** decide which jobs run before the heavy ones (ANR-1682) ([#762](https://github.com/vymalo/another-agentic-system/issues/762)) ([afd1520](https://github.com/vymalo/another-agentic-system/commit/afd1520e34cf2c95a1a8bf35b968fef9172c74ba))


### Chores

* **deploy:** bump orchestrator to sha-3d42dfc ([4f1e14b](https://github.com/vymalo/another-agentic-system/commit/4f1e14b9aff67f372b4cf2f189e7a8c00e1da67d))
* **deploy:** bump orchestrator to sha-51cb262 ([99d8532](https://github.com/vymalo/another-agentic-system/commit/99d85328599ffffe8354a5fc507c21048b176e3b))
* **deploy:** bump orchestrator to sha-5ccb26b ([c706a96](https://github.com/vymalo/another-agentic-system/commit/c706a962766c2c706b4666a66eb6c876ad0257e3))
* **deploy:** bump orchestrator to sha-68b0ed2 ([52328b2](https://github.com/vymalo/another-agentic-system/commit/52328b27caf71cadba9b0b297224e932dd317a52))
* **deploy:** bump orchestrator to sha-7bafa90 ([b37b832](https://github.com/vymalo/another-agentic-system/commit/b37b832f03a49e406cd2b75a425b5119171d623d))
* **deploy:** bump orchestrator to sha-80206bc ([74ad91a](https://github.com/vymalo/another-agentic-system/commit/74ad91a7f2a162ddfd31796fa99485125426fd42))
* **deploy:** bump orchestrator to sha-a364836 ([c34d82c](https://github.com/vymalo/another-agentic-system/commit/c34d82c13adce77e429ab76c17a94edb30857f89))
* **deploy:** bump web to sha-05d0e8c ([1c1b265](https://github.com/vymalo/another-agentic-system/commit/1c1b265561f5405f52aae9c2e67836e34f821631))
* **deploy:** bump web to sha-0c66917 ([81c3896](https://github.com/vymalo/another-agentic-system/commit/81c38967ee8b4e02ffdd78e7e9d5d482bd49ce5a))
* **deploy:** bump web to sha-8a5c263 ([b7c5c5f](https://github.com/vymalo/another-agentic-system/commit/b7c5c5f61feb3a9dce2a935156365ac39535c769))
* **deploy:** bump web to sha-92e6a13 ([9d8fa8f](https://github.com/vymalo/another-agentic-system/commit/9d8fa8fc2735804cef2dbeb1eb2b7c1c75d956f4))
* **deploy:** bump web to sha-995af18 ([8818061](https://github.com/vymalo/another-agentic-system/commit/88180618ab0dd7f064732122998f31e31ea78f9e))
* **deploy:** bump web to sha-acd51c6 ([7f97304](https://github.com/vymalo/another-agentic-system/commit/7f97304da81d724c6b00c29a7740ed1880562043))
* **deploy:** bump web to sha-afd1520 ([f951647](https://github.com/vymalo/another-agentic-system/commit/f9516476bd2c4d199a8bedea8fb2dfdf34838b94))
* **deploy:** bump web to sha-e981ba4 ([09f9131](https://github.com/vymalo/another-agentic-system/commit/09f9131c5c70719ad28e695222a8d66ed50576d4))
* **deps:** rmcp 3.9.0, the version that clears three RustSec advisories (ANR-1615) ([#750](https://github.com/vymalo/another-agentic-system/issues/750)) ([1de970d](https://github.com/vymalo/another-agentic-system/commit/1de970da6f07f7b2a7908b43b57c8293e7e43d0a))

## [0.10.0](https://github.com/vymalo/another-agentic-system/compare/v0.9.0...v0.10.0) (2026-11-27)


### Features

* **broker:** a run is charged to the IdP sub, and an ended run is still answered to the meter (ANR-1099) ([#619](https://github.com/vymalo/another-agentic-system/issues/619)) ([4e942d2](https://github.com/vymalo/another-agentic-system/commit/4e942d202a69402184f030f65ced0a93d3892959))
* **chat-kit:** a chat conformance kit over an HTTP and an embed home (ANR-758) ([#649](https://github.com/vymalo/another-agentic-system/issues/649)) ([255a5c0](https://github.com/vymalo/another-agentic-system/commit/255a5c00fad01fe91e6d6e3a42cdc6f1cce34404))
* **dev:** prove reasoning/v1 on the real adam (ANR-900) ([#645](https://github.com/vymalo/another-agentic-system/issues/645)) ([e26d54a](https://github.com/vymalo/another-agentic-system/commit/e26d54a793677a58254c18f1c30d2b7a433861b1))
* **provisioner:** the orchestrator's workload certificate from OpenBao PKI (ANR-809, ADR 0110) ([#629](https://github.com/vymalo/another-agentic-system/issues/629)) ([8aef18a](https://github.com/vymalo/another-agentic-system/commit/8aef18acf4b0c3f776fc2c968ee41abc9a03f962))
* **store:** the log's append in PostgreSQL, ADR 0107 slice P1 (ANR-1149) ([#647](https://github.com/vymalo/another-agentic-system/issues/647)) ([7fa89cd](https://github.com/vymalo/another-agentic-system/commit/7fa89cdedeaa3b836a10c7e0d285eed978a28124))
* **store:** the PostgreSQL 18 floor and the OR error class, ADR 0107 slice P0 (ANR-1149) ([#626](https://github.com/vymalo/another-agentic-system/issues/626)) ([0b92836](https://github.com/vymalo/another-agentic-system/commit/0b928362c53c89f6eac3457de461b86eb99f81a9))


### Bug Fixes

* **ci:** a push to main is never cancelled, so a release keeps its sha image ([#633](https://github.com/vymalo/another-agentic-system/issues/633)) ([001fa33](https://github.com/vymalo/another-agentic-system/commit/001fa339dfad08ca038e8717f0fe6a0da96e57be))
* **config:** an MCP tokens-file user is an IdP sub under userClaim sub (ANR-1163) ([#627](https://github.com/vymalo/another-agentic-system/issues/627)) ([962584d](https://github.com/vymalo/another-agentic-system/commit/962584d88a3831d1e589e83ff601cda1e2a1c9f4))
* **config:** an MCP tokens-file user is what the deployment claim yields; no refusal prints a secret (ANR-1186) ([#631](https://github.com/vymalo/another-agentic-system/issues/631)) ([d19319f](https://github.com/vymalo/another-agentic-system/commit/d19319f9a69f2d8bb0795e979e92fa30721da0c6))
* **dispatcher:** a claim that only waited for an agent to wake is refunded (ANR-1078) ([#618](https://github.com/vymalo/another-agentic-system/issues/618)) ([0e6d34f](https://github.com/vymalo/another-agentic-system/commit/0e6d34f0c9899e5db2b113cf0f4833460e019dbc))
* **dispatcher:** a routed row waits for its agent between short probes, holding no slot (ANR-1078) ([#622](https://github.com/vymalo/another-agentic-system/issues/622)) ([a53a37c](https://github.com/vymalo/another-agentic-system/commit/a53a37cd9dd71e6c77cfc5fa07c3c1ef9c5540f9))
* **dispatcher:** a wake give-up refuses a session row and does not fail the job (ANR-1176) ([#625](https://github.com/vymalo/another-agentic-system/issues/625)) ([8eb5850](https://github.com/vymalo/another-agentic-system/commit/8eb58502ab8d5b25278c48271c78bd8373510d08))
* **docs:** put agent-mode-v1 in the extensions sidebar group (ANR-979) ([#624](https://github.com/vymalo/another-agentic-system/issues/624)) ([44ac740](https://github.com/vymalo/another-agentic-system/commit/44ac7408e8be2e1c3872fc97299d895eed9d9ebe))
* **provisioner:** refuse a blocked agent only when waiting cannot help (ANR-1062) ([#617](https://github.com/vymalo/another-agentic-system/issues/617)) ([1ed5335](https://github.com/vymalo/another-agentic-system/commit/1ed5335f876610d35b5b753f5e4b1d9e50177d41))
* **store:** a person due rows are claimed in the order they became due (ANR-1175) ([#628](https://github.com/vymalo/another-agentic-system/issues/628)) ([750af8d](https://github.com/vymalo/another-agentic-system/commit/750af8d6a0099b299cd4f2d0927cb54bee13d787))


### Documentation

* **adr:** 0107, the SQL adapters keep their rules in the database, PostgreSQL 18 floor (ANR-1149) ([#620](https://github.com/vymalo/another-agentic-system/issues/620)) ([6543465](https://github.com/vymalo/another-agentic-system/commit/65434650222df92c535a2c6aab03406198bb7a2f))
* **adr:** 0109, a person picks an agent mode per thread or message (agent-mode/v1) (ANR-979) ([#623](https://github.com/vymalo/another-agentic-system/issues/623)) ([c82d335](https://github.com/vymalo/another-agentic-system/commit/c82d335aca659821af53d4ef89648bf5649f4499))
* **adr:** ADR 0062 accepted with its two amendments (ANR-1290) ([#646](https://github.com/vymalo/another-agentic-system/issues/646)) ([e084f3a](https://github.com/vymalo/another-agentic-system/commit/e084f3ad571971466b5019981ac0c8514be25165))
* **adr:** the run-certificate contract v1, its names, and who holds the run's key (ANR-1306) ([#644](https://github.com/vymalo/another-agentic-system/issues/644)) ([720a674](https://github.com/vymalo/another-agentic-system/commit/720a674ab2384171a3eb455bf804b8bf9968bce3))
* **adr:** the run-certificate fixtures link to GitHub, not a page the site does not build (ANR-1336) ([#654](https://github.com/vymalo/another-agentic-system/issues/654)) ([41a771f](https://github.com/vymalo/another-agentic-system/commit/41a771f20ee7c0ad134d054567a9e57b591297af))
* **api:** signed-turns/v1, what a client does with the rows an agent signs (ADR 0111) ([#641](https://github.com/vymalo/another-agentic-system/issues/641)) ([c333f99](https://github.com/vymalo/another-agentic-system/commit/c333f994fdcfc3231864c0e6f6899c43bef77afd))
* **api:** uploads, locale and model-pick claims name the adam revision they hold for (ANR-1205) ([#638](https://github.com/vymalo/another-agentic-system/issues/638)) ([59c8974](https://github.com/vymalo/another-agentic-system/commit/59c8974088a7ab0b4dca3cf3f45d9468cf6f1403))
* **decisions:** accept ADR 0063, the model relay stays for agents that do not sign (ANR-994) ([#643](https://github.com/vymalo/another-agentic-system/issues/643)) ([4189081](https://github.com/vymalo/another-agentic-system/commit/41890812998a61935495beb353d4da54ec81a88a))
* **site:** build api/chat-api.yaml into the site, stop committing a copy (ANR-1124) ([#639](https://github.com/vymalo/another-agentic-system/issues/639)) ([b26fe8b](https://github.com/vymalo/another-agentic-system/commit/b26fe8ba231c009b3aeddfccccc7d0901cbe6d19))
* **site:** crawl the built site for dead links; links that leave docs/ go to GitHub (ANR-1072) ([#637](https://github.com/vymalo/another-agentic-system/issues/637)) ([3940958](https://github.com/vymalo/another-agentic-system/commit/394095899a5392670832a70c65e7f29febfe4fe4))
* **skills:** re-vendor adam-a2a-extensions with agent-mode/v1 (ANR-1184) ([#635](https://github.com/vymalo/another-agentic-system/issues/635)) ([1de380e](https://github.com/vymalo/another-agentic-system/commit/1de380e5a37af9c738ccff077a6fe58a61ea3c71))
* withdraw the app-factory plan and ADR 0073 from this repository ([#632](https://github.com/vymalo/another-agentic-system/issues/632)) ([f41d929](https://github.com/vymalo/another-agentic-system/commit/f41d929014883b97831b7c225aee0f345f8b39a4))


### Tests

* **dev:** access-tier/v1 against the real coder (ANR-898) ([#636](https://github.com/vymalo/another-agentic-system/issues/636)) ([2b9b6ca](https://github.com/vymalo/another-agentic-system/commit/2b9b6ca5662f9d6358621afdb987e947d4f7f796))
* **dev:** commands/v1 against the real coder (ANR-901) ([#634](https://github.com/vymalo/another-agentic-system/issues/634)) ([c82625e](https://github.com/vymalo/another-agentic-system/commit/c82625ee37f7fb00be75711540660e6cbcec2e1b))
* **orchestrator:** a taken port may be given up more than once (ANR-1178) ([#630](https://github.com/vymalo/another-agentic-system/issues/630)) ([bcc6f89](https://github.com/vymalo/another-agentic-system/commit/bcc6f8957637730f28cdef5c81354962f22ad019))


### Chores

* **deploy:** bump orchestrator to sha-0e6d34f ([f00013f](https://github.com/vymalo/another-agentic-system/commit/f00013f232dbab15fb6b18e7ccace9d865701b4f))
* **deploy:** bump orchestrator to sha-1ed5335 ([65ab77c](https://github.com/vymalo/another-agentic-system/commit/65ab77c453d491ccb5859719a96bbc7f5932aca9))
* **deploy:** bump web to sha-1ed5335 ([92bb4e0](https://github.com/vymalo/another-agentic-system/commit/92bb4e0d0cc41034081b7f52607c6750225d64be))
* **deploy:** bump web to sha-98c20b6 ([0076728](https://github.com/vymalo/another-agentic-system/commit/0076728b440b41546b154961360c78314b21f5d7))

## [0.9.0](https://github.com/vymalo/another-agentic-system/compare/v0.8.0...v0.9.0) (2026-11-27)


### Features

* **app:** send a person's message to their own provisioned agent ([#590](https://github.com/vymalo/another-agentic-system/issues/590)) ([794618a](https://github.com/vymalo/another-agentic-system/commit/794618a4b83e0c62861944a852b6993252ea9f5f))


### Documentation

* **adr:** renumber the later ADR of each duplicated number, 0094 and 0103 (ANR-1096) ([#603](https://github.com/vymalo/another-agentic-system/issues/603)) ([8610c68](https://github.com/vymalo/another-agentic-system/commit/8610c687bdaf3e983259408a8e11668db8716a84))
* **api:** tags, examples and unwrapped descriptions in chat-api.yaml (ANR-1083) ([#605](https://github.com/vymalo/another-agentic-system/issues/605)) ([5f56692](https://github.com/vymalo/another-agentic-system/commit/5f566925ee78a8c64699edb2a261bfdd6c600da4))
* fix stale built and not-built facts in vision, architecture, orchestrator and the api index (ANR-1125) ([#608](https://github.com/vymalo/another-agentic-system/issues/608)) ([830e4eb](https://github.com/vymalo/another-agentic-system/commit/830e4eb9cadb285ba26e25fa63139718aaeb25c0))
* GitHub slugs on the site and a docs-check rule for dead #anchors (ANR-1127) ([#610](https://github.com/vymalo/another-agentic-system/issues/610)) ([663af83](https://github.com/vymalo/another-agentic-system/commit/663af83965197d1a8a3540922049e0e8f6087b67))
* name no private repository, and a check that keeps it so ([#615](https://github.com/vymalo/another-agentic-system/issues/615)) ([63e0f92](https://github.com/vymalo/another-agentic-system/commit/63e0f92403176891fa6ae2f6519af2e0fc5f8cca))
* progressive pages with in-depth blocks and one status-icon rule (ANR-1087) ([#606](https://github.com/vymalo/another-agentic-system/issues/606)) ([926cb1d](https://github.com/vymalo/another-agentic-system/commit/926cb1ddeeb6c7af9f09c3e6b1b3423fef245462))
* **readme:** a features table with a status per row, and the ADR notes and counts it found stale ([#614](https://github.com/vymalo/another-agentic-system/issues/614)) ([e48f649](https://github.com/vymalo/another-agentic-system/commit/e48f649df483c5608f4280ebb7b288c385df9dac))
* short sidebar labels with a 40-character guard, starting with the ADRs (ANR-1092) ([#599](https://github.com/vymalo/another-agentic-system/issues/599)) ([35f8e4b](https://github.com/vymalo/another-agentic-system/commit/35f8e4baa8162e8d55c3be429595dcd87004f0a1))
* STRUCTURE.md v3, a wider sidebar, in-depth blocks and status icons (ANR-1084) ([#594](https://github.com/vymalo/another-agentic-system/issues/594)) ([f98fb19](https://github.com/vymalo/another-agentic-system/commit/f98fb196181767c86e662823bf9e515438a6857c))


### Tests

* **config:** read titled yaml fences of config.md ([#613](https://github.com/vymalo/another-agentic-system/issues/613)) ([1b075e6](https://github.com/vymalo/another-agentic-system/commit/1b075e62a77ebfe39c3022c9b7a56965a6a6d63b))
* **web:** scroll to the log's own turn in the cards and done screens (ANR-1004) ([#600](https://github.com/vymalo/another-agentic-system/issues/600)) ([df5ace5](https://github.com/vymalo/another-agentic-system/commit/df5ace5ba710405df01e0ab54c06fe532584151a))
* **web:** wait for a mention pick before typing on, in the mentions-warning screen ([#595](https://github.com/vymalo/another-agentic-system/issues/595)) ([2720425](https://github.com/vymalo/another-agentic-system/commit/2720425d5fd354392901f527fdc0cc5c87120f0b))
* **web:** wait for the focus and the error words of a refused audience (ANR-1138) ([#611](https://github.com/vymalo/another-agentic-system/issues/611)) ([dbafabb](https://github.com/vymalo/another-agentic-system/commit/dbafabb2060107028e72a9ef398d94bc27fc3ae7))


### Build System

* **deploy:** Helm 4 only and Kubernetes 1.37 as the floor (ADR 0103) ([#591](https://github.com/vymalo/another-agentic-system/issues/591)) ([0cc6b29](https://github.com/vymalo/another-agentic-system/commit/0cc6b29ce36c12f7ecac372efee32b086dccc4b7))
* **docs:** draw diagrams with vitepress-mermaid-renderer in the Material 3 colours (ANR-1091) ([#601](https://github.com/vymalo/another-agentic-system/issues/601)) ([030e2e0](https://github.com/vymalo/another-agentic-system/commit/030e2e0c38933c67ec0fb53528b47b858dc04ab3))
* **docs:** group icons on titled fences and code groups (ANR-1089) ([#602](https://github.com/vymalo/another-agentic-system/issues/602)) ([8ea1cdb](https://github.com/vymalo/another-agentic-system/commit/8ea1cdb320e5cdd0c2939a9f63aeb2098c4db51b))
* **docs:** mermaid 12.3.0 in the docs checker, the docs site and the web ([#612](https://github.com/vymalo/another-agentic-system/issues/612)) ([a6fb6d7](https://github.com/vymalo/another-agentic-system/commit/a6fb6d7946be65611564b0c5cdf3a85b315a6995))
* **docs:** publish llms.txt, llms-full.txt and a .md per page (ANR-1088) ([#598](https://github.com/vymalo/another-agentic-system/issues/598)) ([4a301c5](https://github.com/vymalo/another-agentic-system/commit/4a301c5089587ee9961e2e60aa416c3e19fd1c00))


### Continuous Integration

* **release:** a tag publishes the orchestrator and web images and the chart at X.Y.Z, signed (ADR 0106) ([#616](https://github.com/vymalo/another-agentic-system/issues/616)) ([98c20b6](https://github.com/vymalo/another-agentic-system/commit/98c20b6af15e5ca4d1c198d080cd16cf1cbabf12))
* **web:** update-screens commits only the stills beyond the bound (ANR-1128) ([#607](https://github.com/vymalo/another-agentic-system/issues/607)) ([a7ce933](https://github.com/vymalo/another-agentic-system/commit/a7ce9334e19b866ffe98829c6afc4b1443dbcdff))


### Chores

* **deploy:** bump orchestrator to sha-63e0f92 ([86845b6](https://github.com/vymalo/another-agentic-system/commit/86845b62a30cf2005fde7650657c582eb7533d7c))
* **deploy:** bump orchestrator to sha-794618a ([e1dd01b](https://github.com/vymalo/another-agentic-system/commit/e1dd01b264608d7ace2061720fc747652cb5c78b))
* **deploy:** bump web to sha-2720425 ([01598f4](https://github.com/vymalo/another-agentic-system/commit/01598f4ea27ddaeb987465fad93606e666717567))
* **deploy:** bump web to sha-3ec5059 ([a84b5ee](https://github.com/vymalo/another-agentic-system/commit/a84b5ee09b2847a7e607703ea8842fa719e7dce9))
* **deploy:** bump web to sha-663af83 ([5864ef5](https://github.com/vymalo/another-agentic-system/commit/5864ef5e5b7ba3454592049c95abcc6622a0ba87))
* **deploy:** bump web to sha-a6fb6d7 ([a948ef4](https://github.com/vymalo/another-agentic-system/commit/a948ef444925fcba7b5c7f2db64fac76ee3d9da3))
* **deploy:** bump web to sha-dbafabb ([76ff3e0](https://github.com/vymalo/another-agentic-system/commit/76ff3e034bdc682b4ecf3990672ec49887449ee9))
* **deploy:** bump web to sha-df5ace5 ([179aefd](https://github.com/vymalo/another-agentic-system/commit/179aefd4cc0330b385aea382a0154aa41ff5eb34))
* **web:** re-baseline the screens from CI's own image ([#597](https://github.com/vymalo/another-agentic-system/issues/597)) ([6743129](https://github.com/vymalo/another-agentic-system/commit/6743129cd7eb86c661300c005340eb85f57713e1))
* **web:** re-baseline the screens from CI's own image ([#604](https://github.com/vymalo/another-agentic-system/issues/604)) ([3ec5059](https://github.com/vymalo/another-agentic-system/commit/3ec5059fd3e67aeb810fd2ce1465004c7137272f))

## [0.8.0](https://github.com/vymalo/another-agentic-system/compare/v0.7.1...v0.8.0) (2026-11-27)


### ⚠ BREAKING CHANGES

* **api:** a store outside this repository must implement PromptStore.

### Features

* a person drives a child session: start, send, stop and close (S3 of [#332](https://github.com/vymalo/another-agentic-system/issues/332)) ([#395](https://github.com/vymalo/another-agentic-system/issues/395)) ([eb0bed7](https://github.com/vymalo/another-agentic-system/commit/eb0bed7057f4bd21c346709e7d5de1f32981edd2))
* **a2a:** parse and activate child-sessions/v1 on the agent side (S2c) ([#352](https://github.com/vymalo/another-agentic-system/issues/352)) ([469e1ee](https://github.com/vymalo/another-agentic-system/commit/469e1eed42eca23d6d0fa5942e8841a203fdfea2))
* **agent-adam:** LocalAgents::sqlite runs the local agents on the SQLite store in the embedded build ([#558](https://github.com/vymalo/another-agentic-system/issues/558)) ([2b2f08f](https://github.com/vymalo/another-agentic-system/commit/2b2f08f9ccc37380407d9d7f84e80cb7a29562f2))
* **agui:** a child session is a subagent and a card in the parent's stream (S2e) ([#356](https://github.com/vymalo/another-agentic-system/issues/356)) ([fe055cb](https://github.com/vymalo/another-agentic-system/commit/fe055cba9e5308e0546532d9c0930e91276ddab4))
* **agui:** a stream ends after a minute and reopens; a message keeps the id its client made ([#427](https://github.com/vymalo/another-agentic-system/issues/427)) ([98d6d61](https://github.com/vymalo/another-agentic-system/commit/98d6d61e29f80efbb53aa4da81608d9a9a89a689))
* **agui:** a trusted request reaches the client as an activity, not a surface ([#433](https://github.com/vymalo/another-agentic-system/issues/433)) ([05c8acc](https://github.com/vymalo/another-agentic-system/commit/05c8acc976612de2481e8e30fb1fd90d3cda7226))
* **api:** a person searches their own threads (the API, the index, the contract and the mock) ([#322](https://github.com/vymalo/another-agentic-system/issues/322)) ([00a4a30](https://github.com/vymalo/another-agentic-system/commit/00a4a306023da8f0fa14ca4f21387dbf1701f710))
* **api:** a person's prompt library, the API half (ADR 0070) ([#324](https://github.com/vymalo/another-agentic-system/issues/324)) ([bb4d722](https://github.com/vymalo/another-agentic-system/commit/bb4d72275353d9ab166eea924cc9b9e6ff846fd0))
* **api:** a saved typed key returns its last four characters ([#494](https://github.com/vymalo/another-agentic-system/issues/494)) ([40b4467](https://github.com/vymalo/another-agentic-system/commit/40b4467f183051796caa25317ac2a7d974c88486))
* **api:** attachments upload with a hard 10 MiB ceiling ([#492](https://github.com/vymalo/another-agentic-system/issues/492)) ([474aa20](https://github.com/vymalo/another-agentic-system/commit/474aa20617f84764f613d371c02437641b0fc55d))
* **api:** CBOR as a second media type of the chat API's JSON bodies ([#569](https://github.com/vymalo/another-agentic-system/issues/569)) ([be42527](https://github.com/vymalo/another-agentic-system/commit/be42527fb26be9754047fd698bd9a2f968d2c577))
* **api:** database pool gauges on /metrics and the run-pod quota query ([7a5044d](https://github.com/vymalo/another-agentic-system/commit/7a5044df3c80cfe55ac7dda7bdf53ce238d593c3))
* **api:** refuse an application below the minimum client version ([#500](https://github.com/vymalo/another-agentic-system/issues/500)) ([ede3b13](https://github.com/vymalo/another-agentic-system/commit/ede3b134ee539bde26c9853eb9ef5154e7c66db4))
* **api:** team presets API, /api/teams and teams in /api/config ([#511](https://github.com/vymalo/another-agentic-system/issues/511)) ([ec03b58](https://github.com/vymalo/another-agentic-system/commit/ec03b58597d003fa311d592225e3ca5183bf8797))
* **api:** the agent list carries the card's model and reasoning listings ([#459](https://github.com/vymalo/another-agentic-system/issues/459)) ([e2891dc](https://github.com/vymalo/another-agentic-system/commit/e2891dc16803673fbc998eda5c80c0d816802f36))
* **app:** a title's lease is the thread's, through the injector (ANR-670) ([#538](https://github.com/vymalo/another-agentic-system/issues/538)) ([58c58d9](https://github.com/vymalo/another-agentic-system/commit/58c58d97cffa12c050ff7e08c38953556f9d4313))
* **app:** bind a run when its task id is seen, unbind it at every end (ADR 0084) ([#462](https://github.com/vymalo/another-agentic-system/issues/462)) ([6a64770](https://github.com/vymalo/another-agentic-system/commit/6a64770d54dad2490339d2a7bf911e4d958ff604))
* **app:** follow child sessions and make their threads (S2d) ([#355](https://github.com/vymalo/another-agentic-system/issues/355)) ([a900bc3](https://github.com/vymalo/another-agentic-system/commit/a900bc334f70403f8570c0f39cb2541c4302a398))
* **app:** make or resume a person's own agent before a message is accepted ([e4080c7](https://github.com/vymalo/another-agentic-system/commit/e4080c7016a8bd3e5e4b126811a1636182371aae))
* **app:** refuse a message over the role's tokensPerPeriod with 403 allowance_spent before any agent is called ([#553](https://github.com/vymalo/another-agentic-system/issues/553)) ([0b85cb3](https://github.com/vymalo/another-agentic-system/commit/0b85cb391798c359b10bea85aed4f0c1d85ee415))
* **broker:** an internal route from run to account id, for the meter identity alone (ANR-663) ([#510](https://github.com/vymalo/another-agentic-system/issues/510)) ([f4f8641](https://github.com/vymalo/another-agentic-system/commit/f4f8641f85b15c31adc862e5ea55ecf58ebe11ef))
* **broker:** the run lease carries the person's ledger account id ([#505](https://github.com/vymalo/another-agentic-system/issues/505)) ([13060ae](https://github.com/vymalo/another-agentic-system/commit/13060ae7bd4ae8b98d35696f2eb4807adae5154a))
* **chart:** a rate limit per client address at the Ingress, off by default ([#307](https://github.com/vymalo/another-agentic-system/issues/307)) ([a34c14c](https://github.com/vymalo/another-agentic-system/commit/a34c14c4756da103c3bebddc626bf34a2881dadf))
* **chart:** three database instances, resources and a transaction pooler (sys[#290](https://github.com/vymalo/another-agentic-system/issues/290), PR 2) ([#310](https://github.com/vymalo/another-agentic-system/issues/310)) ([26d9c17](https://github.com/vymalo/another-agentic-system/commit/26d9c17494696024bfeb2dd4482e314a4e36046c))
* **chart:** web search over our own SearXNG by default, Brave by choice ([#580](https://github.com/vymalo/another-agentic-system/issues/580)) ([886a1c2](https://github.com/vymalo/another-agentic-system/commit/886a1c2013e9b18b3fdd28e49bdd78a1e2015be5))
* **chat:** language and trusted-string rules in the chat folder ([#446](https://github.com/vymalo/another-agentic-system/issues/446)) ([4e2e161](https://github.com/vymalo/another-agentic-system/commit/4e2e16115b4bd099d170b38657e23fc045aec0ec))
* **chat:** locale/v1 on the chat's card, the language rules, and the adam pin ([#451](https://github.com/vymalo/another-agentic-system/issues/451)) ([033b071](https://github.com/vymalo/another-agentic-system/commit/033b071100b7e87c15e21ac92a6e88c54e766ea2))
* **child-sessions:** child-sessions/v1 contract, ADR 0072, the card read into an offer (S1) ([#347](https://github.com/vymalo/another-agentic-system/issues/347)) ([2654109](https://github.com/vymalo/another-agentic-system/commit/26541095e4d2560f373625800bb7b81fb515d249))
* **config:** auth.signingClients and the presence check of a signing client's envelope ([#535](https://github.com/vymalo/another-agentic-system/issues/535)) ([1320d8c](https://github.com/vymalo/another-agentic-system/commit/1320d8c3939311909af95d46f6312423ad14f6cf))
* **config:** per-role limits section with its schema, runs_at_once defaulting to 4 ([#543](https://github.com/vymalo/another-agentic-system/issues/543)) ([a079e92](https://github.com/vymalo/another-agentic-system/commit/a079e9244b25f9293f9bd94004e79664b7aad3fa))
* **core:** child sessions in the core, the parent's three events and the observed round (S2a) ([#349](https://github.com/vymalo/another-agentic-system/issues/349)) ([af1a5f1](https://github.com/vymalo/another-agentic-system/commit/af1a5f1adb8636ea9d1998fba65b612ecd0699d0))
* **core:** hand_off, the trailing [@member](https://github.com/member) line and fan-in results (ANR-169) ([#498](https://github.com/vymalo/another-agentic-system/issues/498)) ([0ccff4f](https://github.com/vymalo/another-agentic-system/commit/0ccff4ff90b0a6416b91608f17b913fe978b0b87))
* **core:** notification intents folded from the log ([#490](https://github.com/vymalo/another-agentic-system/issues/490)) ([67455b7](https://github.com/vymalo/another-agentic-system/commit/67455b74c0356a8758570a3de82c6afcf7f302c4))
* **core:** the approval gate of a team hand-off (ANR-180) ([#537](https://github.com/vymalo/another-agentic-system/issues/537)) ([d44f5b9](https://github.com/vymalo/another-agentic-system/commit/d44f5b9632fcaae3bf5829e0cea5e381d7bcaa4f))
* **core:** the memory types and rules, and the web mock's, both pass the memory-v1 vectors ([#517](https://github.com/vymalo/another-agentic-system/issues/517)) ([fc9b293](https://github.com/vymalo/another-agentic-system/commit/fc9b293aa42d8bea8238644e0235184b6eca0925))
* **core:** the pure mission core, its events, states and transitions (ADR 0095 slice 3a) ([#539](https://github.com/vymalo/another-agentic-system/issues/539)) ([47bda3a](https://github.com/vymalo/another-agentic-system/commit/47bda3a623a06d06c848986c551aee8f52293b4f))
* **core:** the team ledger, its routing, its cap and its fan-in (ANR-163) ([#491](https://github.com/vymalo/another-agentic-system/issues/491)) ([2c15aa7](https://github.com/vymalo/another-agentic-system/commit/2c15aa77a5e1e249b970c407f107649fc64be637))
* **credential-broker:** the internal run routes (ADR 0084 decisions 1, 2, 5, 6) ([#457](https://github.com/vymalo/another-agentic-system/issues/457)) ([f6aee00](https://github.com/vymalo/another-agentic-system/commit/f6aee0056528a64759b51d4b70cd90fe33244d03))
* **credential-broker:** the RunBindings port and the orchestrator's client of it ([#458](https://github.com/vymalo/another-agentic-system/issues/458)) ([1c70dd7](https://github.com/vymalo/another-agentic-system/commit/1c70dd723ddb7af465c9bf12f645337877c14841))
* **deploy:** inject the run lease's key and account id ([#514](https://github.com/vymalo/another-agentic-system/issues/514)) ([64f97e7](https://github.com/vymalo/another-agentic-system/commit/64f97e7d4a7ce25b87b79f3ab4e6d824b26d08cb))
* **deploy:** the chart can prepare the run routes' internal listener ([#460](https://github.com/vymalo/another-agentic-system/issues/460)) ([81c8b5a](https://github.com/vymalo/another-agentic-system/commit/81c8b5a278afe3bb3431787b0d6babbd2c71c193))
* **deploy:** the chart names the platform's agent registry, url and token reference (ANR-685) ([#499](https://github.com/vymalo/another-agentic-system/issues/499)) ([48ce1a2](https://github.com/vymalo/another-agentic-system/commit/48ce1a23aec8341a7085c8e74951bc43d0913d7b))
* **deploy:** the database cluster follows the release's node selector and tolerations ([#529](https://github.com/vymalo/another-agentic-system/issues/529)) ([3adf3b7](https://github.com/vymalo/another-agentic-system/commit/3adf3b742bd543e476531e29ac729700f2f3a49d))
* **deploy:** the model-credential injector, off by default (S9) ([#488](https://github.com/vymalo/another-agentic-system/issues/488)) ([4c8befd](https://github.com/vymalo/another-agentic-system/commit/4c8befd5489a95129a2ccef528837b53d21b0f2f))
* **deploy:** the orchestrator chart behind the BFF only — web and edge off, the BFF as the one peer, sub claim ([#497](https://github.com/vymalo/another-agentic-system/issues/497)) ([05ef902](https://github.com/vymalo/another-agentic-system/commit/05ef902206ad38ccc9acc1ca0eba7829a1a14035))
* **dev:** the S9 spike — Agent Router, a mock model and the ext-auth header proof ([#437](https://github.com/vymalo/another-agentic-system/issues/437)) ([61776db](https://github.com/vymalo/another-agentic-system/commit/61776db8efefe4f91a2d97aa1460e904bfdbeafd))
* **dispatcher:** a fair share of the dispatcher for each person (ADR 0066) ([#306](https://github.com/vymalo/another-agentic-system/issues/306)) ([f3ea64f](https://github.com/vymalo/another-agentic-system/commit/f3ea64ff2daf13fefa19990b9313da4380351c7b))
* **dispatcher:** bind the run's model endpoint from the live card's pick (ANR-624) ([#470](https://github.com/vymalo/another-agentic-system/issues/470)) ([52d2a74](https://github.com/vymalo/another-agentic-system/commit/52d2a74099dfa58b4a65fed1e664049588199e54))
* **embed:** hand the application's model, file store and user-tool ports to the embedded root ([#525](https://github.com/vymalo/another-agentic-system/issues/525)) ([613cc72](https://github.com/vymalo/another-agentic-system/commit/613cc7272eeb2b51df7d54dc85241f26f85b9854))
* **embed:** replay from a seq, a client message id, the limit event and the version gate (ANR-757) ([#546](https://github.com/vymalo/another-agentic-system/issues/546)) ([e9b11c5](https://github.com/vymalo/another-agentic-system/commit/e9b11c5911c816915a41075f30ea2912ecccf94f))
* **embed:** the library composition root and a thread example (E3 part 1) ([#467](https://github.com/vymalo/another-agentic-system/issues/467)) ([c3438b3](https://github.com/vymalo/another-agentic-system/commit/c3438b3dc6e7c9e585cc3fa5467e95a5c820da80))
* **injector:** read the person's balance at every model call and answer 402 when it is spent ([#533](https://github.com/vymalo/another-agentic-system/issues/533)) ([d8eb54f](https://github.com/vymalo/another-agentic-system/commit/d8eb54f3affb5b8d90682b3b65a41962d6b2a06b))
* **limits:** refuse a message over the role's messages per minute, naming the limit ([#557](https://github.com/vymalo/another-agentic-system/issues/557)) ([a819d16](https://github.com/vymalo/another-agentic-system/commit/a819d16f0676381fdd304bf61e564c2aa5e9a65f))
* **locale:** the interface language travels with a message, as a hint ([#443](https://github.com/vymalo/another-agentic-system/issues/443)) ([9febb68](https://github.com/vymalo/another-agentic-system/commit/9febb6895e77008dbb10d63a11a04952ab6dfaee))
* **mcp:** add initial MCP server configuration ([f925db4](https://github.com/vymalo/another-agentic-system/commit/f925db4b0e365642823b4841c2f9f0d5a5be612e))
* **mcp:** serve a person's prompt library as MCP prompts (ANR-189) ([#487](https://github.com/vymalo/another-agentic-system/issues/487)) ([84ec815](https://github.com/vymalo/another-agentic-system/commit/84ec81501abd0d236231625495b5ce1eefe558f3))
* **metrics:** dispatcher slots in use and open SSE subscribers, with no label ([#509](https://github.com/vymalo/another-agentic-system/issues/509)) ([58d76cb](https://github.com/vymalo/another-agentic-system/commit/58d76cb026ea0ad6f7d0b4a8ea2768fdb37b1960))
* **model-pick:** the orchestrator carries a per-message model and reasoning pick and stores it ([#454](https://github.com/vymalo/another-agentic-system/issues/454)) ([5d1b830](https://github.com/vymalo/another-agentic-system/commit/5d1b83020decebb9acc3a6e0fc42fa61d1444bad))
* **opencode:** add MCP server configuration for corntchap-and ([9f837a6](https://github.com/vymalo/another-agentic-system/commit/9f837a6dbe88b62f7516c85162143bf95ad4ef62))
* **orch:** A2UI v1.0 only, a hard cutover (S1 of [#380](https://github.com/vymalo/another-agentic-system/issues/380), ADR 0075) ([#410](https://github.com/vymalo/another-agentic-system/issues/410)) ([ebcee35](https://github.com/vymalo/another-agentic-system/commit/ebcee3509985ba9966d1dc5461c3f61898f9162e))
* **orchestrator:** AgentProvisioner port and a Platform API adapter ([#547](https://github.com/vymalo/another-agentic-system/issues/547)) ([bff02c8](https://github.com/vymalo/another-agentic-system/commit/bff02c85a267a1a4d6e57cc24775767b4624dca6))
* **orchestrator:** database.directUrl, so a transaction pooler can carry the rest (sys[#290](https://github.com/vymalo/another-agentic-system/issues/290), PR 1) ([#309](https://github.com/vymalo/another-agentic-system/issues/309)) ([c777d29](https://github.com/vymalo/another-agentic-system/commit/c777d29bfb23f92a208e44180bd530efd0e178fa))
* **orchestrator:** erase idle threads after retention.threads.days, default 90 ([#549](https://github.com/vymalo/another-agentic-system/issues/549)) ([a1a5312](https://github.com/vymalo/another-agentic-system/commit/a1a53127c15b845a7f9b93b43c41fccd685d1414))
* **orchestrator:** serve the run routes on an internal listener ([#463](https://github.com/vymalo/another-agentic-system/issues/463)) ([b35ecc3](https://github.com/vymalo/another-agentic-system/commit/b35ecc303e329147a0273f5efc1f4dadfe0b1e14))
* **orch:** list an agent's own commands from its card (ADR 0079) ([#394](https://github.com/vymalo/another-agentic-system/issues/394)) ([4d7c915](https://github.com/vymalo/another-agentic-system/commit/4d7c915f2d8a10af005fa299b15ee40ad6ca88f7))
* **pg:** a migration runner and a connection that continue what sqlx did ([#425](https://github.com/vymalo/another-agentic-system/issues/425)) ([7fcad12](https://github.com/vymalo/another-agentic-system/commit/7fcad125745961e603a1e8077978092e9c8f22f7))
* **ports:** AccountErase port, conformance testkit and in-memory adapter (ADR 0098, slice E2) ([#552](https://github.com/vymalo/another-agentic-system/issues/552)) ([9750523](https://github.com/vymalo/another-agentic-system/commit/9750523910e2d93ab706fd8d27517c4fdc9709e1))
* **ports:** admit_commit admits a message under a per-person lock, runs_at_once ([#555](https://github.com/vymalo/another-agentic-system/issues/555)) ([4268e9d](https://github.com/vymalo/another-agentic-system/commit/4268e9d587a789a3efb7af03113e0d7dfbf72446))
* **ports:** an entitlement source port with a memory fake and a conformance testkit ([#550](https://github.com/vymalo/another-agentic-system/issues/550)) ([baf90ff](https://github.com/vymalo/another-agentic-system/commit/baf90ff085ff00ae377f81b735b4a0ef02c0e35a))
* **ports:** the PromptSigner port, the prompt statement builder and a static test signer (ANR-715) ([#530](https://github.com/vymalo/another-agentic-system/issues/530)) ([ba532a6](https://github.com/vymalo/another-agentic-system/commit/ba532a6c667ac432e2ff2b19505913f0c5f35e7d))
* **ports:** the run lease — the broker's first part (B1, ADR 0084) ([#441](https://github.com/vymalo/another-agentic-system/issues/441)) ([4b6c5b7](https://github.com/vymalo/another-agentic-system/commit/4b6c5b78b98a4ef1842028c71fd8d7fb666df417))
* **ports:** the TeamPresetStore port, its conformance testkit and the Postgres adapter (ANR-166) ([#493](https://github.com/vymalo/another-agentic-system/issues/493)) ([b7cbece](https://github.com/vymalo/another-agentic-system/commit/b7cbecee0629bc1fbe207eb28136b5f231197a7f))
* **provisioner:** the provisioner config, the PlatformCredentials port and a dev adapter ([#563](https://github.com/vymalo/another-agentic-system/issues/563)) ([b7f3e5e](https://github.com/vymalo/another-agentic-system/commit/b7f3e5e4689c0f5062ff97cc4cabacf589c730d3))
* **secrets:** a versioned sealed store for vault:&lt;name&gt;#v&lt;n&gt; (ANR-642) ([#486](https://github.com/vymalo/another-agentic-system/issues/486)) ([d88d8b7](https://github.com/vymalo/another-agentic-system/commit/d88d8b70a5906e7fa23f396be0cb1811bbc8efd0))
* **secrets:** an OpenBao adapter behind the secret store port ([#526](https://github.com/vymalo/another-agentic-system/issues/526)) ([e894aea](https://github.com/vymalo/another-agentic-system/commit/e894aea05d2b833e13779efbb2a2db8f5eb05cb7))
* **secrets:** choose the OpenBao secret store in the configuration and the chart (ANR-709) ([#527](https://github.com/vymalo/another-agentic-system/issues/527)) ([1f553fc](https://github.com/vymalo/another-agentic-system/commit/1f553fc14772cefb336dc6360bab3b9be4295987))
* **store-sqlite:** a ThreadStore on SQLite for a thread whose home is an application ([#382](https://github.com/vymalo/another-agentic-system/issues/382) E2) ([#439](https://github.com/vymalo/another-agentic-system/issues/439)) ([e95eafc](https://github.com/vymalo/another-agentic-system/commit/e95eafcdfb7d8e151e155eb6410e5619af89673e))
* **store-sqlite:** PendingAuthorizations, its migration and the conformance (ANR-125) ([#465](https://github.com/vymalo/another-agentic-system/issues/465)) ([324ed15](https://github.com/vymalo/another-agentic-system/commit/324ed157655c38d509dd0458df231b0bc42f6768))
* **store-sqlite:** PromptStore and an in-process Wakeup (ANR-123, ANR-126) ([#448](https://github.com/vymalo/another-agentic-system/issues/448)) ([edf180b](https://github.com/vymalo/another-agentic-system/commit/edf180b697890732ca15a4d3d10ab99c7016dac3))
* **store-sqlite:** the usage ledger and the search index, on SQLite ([#444](https://github.com/vymalo/another-agentic-system/issues/444)) ([714da1e](https://github.com/vymalo/another-agentic-system/commit/714da1e43f139c0a8c47a4173d124ffb426c2055))
* **store-sqlite:** UserToolServerStore, the conformance and the migration (ANR-124) ([#461](https://github.com/vymalo/another-agentic-system/issues/461)) ([797fc7f](https://github.com/vymalo/another-agentic-system/commit/797fc7fa4c6dd370df952fe3768fd0164631555c))
* **store:** child threads, migration 0027 and the Observe outbox payload (S2b) ([#351](https://github.com/vymalo/another-agentic-system/issues/351)) ([6105fe2](https://github.com/vymalo/another-agentic-system/commit/6105fe29036a8953ebcbd7bba158230707a63408))
* **tools-mcp:** call 2026-07-28 tool servers with requests signed for the thread's owner ([#311](https://github.com/vymalo/another-agentic-system/issues/311)) ([b8b112f](https://github.com/vymalo/another-agentic-system/commit/b8b112f9c3bae68152da9d3777fcb4ab3ef1d4a4))
* **usage:** a usage ledger per person, written in the commit of the event (ADR 0065, PR 1) ([#303](https://github.com/vymalo/another-agentic-system/issues/303)) ([0d50c42](https://github.com/vymalo/another-agentic-system/commit/0d50c4275edc86ee28b1f4c9bb4cf9d2cd730cfa))
* **usage:** price a person's month and answer GET /api/me/usage, with a retention sweep (ADR 0065, PR 2) ([#305](https://github.com/vymalo/another-agentic-system/issues/305)) ([b97de39](https://github.com/vymalo/another-agentic-system/commit/b97de39811ef9a93dffb8ebd467cb0405ec88308))
* **usage:** read and log the sandbox time a task reports in usage/v1 ([#302](https://github.com/vymalo/another-agentic-system/issues/302)) ([6fc8060](https://github.com/vymalo/another-agentic-system/commit/6fc80609f246b5c68f20950d54b4bfc8c492c219))
* **web:** a My tool servers page for the MCP servers a person adds, with a client recipe in the contract (ADR 0046) ([#316](https://github.com/vymalo/another-agentic-system/issues/316)) ([716c260](https://github.com/vymalo/another-agentic-system/commit/716c260afa7047b043c173ddf2d810c9ebed6368))
* **web:** a theme the person chooses, system, light or dark, set before the first paint ([#318](https://github.com/vymalo/another-agentic-system/issues/318)) ([b79132a](https://github.com/vymalo/another-agentic-system/commit/b79132aa9a4507e75a0c81791e16a7227a09f55d))
* **web:** a usage page over GET /api/me/usage (ADR 0065) ([#312](https://github.com/vymalo/another-agentic-system/issues/312)) ([f63fde1](https://github.com/vymalo/another-agentic-system/commit/f63fde1492d879f1af00c5d4c4f9d15e432df518))
* **web:** highlighted code and display math in answers, with a message-text contract for any client ([#314](https://github.com/vymalo/another-agentic-system/issues/314)) ([632384f](https://github.com/vymalo/another-agentic-system/commit/632384fb7f367d36d84eb4196951e638a0699503))
* **web:** one slash menu with the agent's commands and the person's prompts (ANR-187, wip) ([#484](https://github.com/vymalo/another-agentic-system/issues/484)) ([729dbdb](https://github.com/vymalo/another-agentic-system/commit/729dbdb81dbbfaef026fba2478afd363206592a9))
* **web:** quote a message, copy it as Markdown, export a thread as Markdown ([#319](https://github.com/vymalo/another-agentic-system/issues/319)) ([2273c9b](https://github.com/vymalo/another-agentic-system/commit/2273c9be215b797d2a939a04a0c96d8680722add))
* **web:** read an answer aloud, and the keyboard help (ADR 0078) ([#388](https://github.com/vymalo/another-agentic-system/issues/388)) ([3875e07](https://github.com/vymalo/another-agentic-system/commit/3875e0709aba10ceb0f85f774804fca7ccaaa2c7))
* **web:** regenerate the last answer, with a client-neutral recipe in the API ([#313](https://github.com/vymalo/another-agentic-system/issues/313)) ([d5e48f5](https://github.com/vymalo/another-agentic-system/commit/d5e48f590f1519af5a48ab3b79d4e0806cc7148f))
* **web:** search my chats from a box under New chat ([#323](https://github.com/vymalo/another-agentic-system/issues/323)) ([37600d7](https://github.com/vymalo/another-agentic-system/commit/37600d76a867cf09c08195f51e443fc825c31676))
* **web:** state the application version and show an update screen on client_update_required ([#534](https://github.com/vymalo/another-agentic-system/issues/534)) ([49eef15](https://github.com/vymalo/another-agentic-system/commit/49eef15eb9795db11cfe400178316c4d6ca2a374))
* **web:** subagents in the web: cards, the Subagents tab, the child view (S4 of [#332](https://github.com/vymalo/another-agentic-system/issues/332)) ([#411](https://github.com/vymalo/another-agentic-system/issues/411)) ([71d1fe2](https://github.com/vymalo/another-agentic-system/commit/71d1fe2faf0a6ba841621abc1e10f6aa16fa5d18))
* **web:** the / menu of an agent's own commands (slice 11) ([#398](https://github.com/vymalo/another-agentic-system/issues/398)) ([89762da](https://github.com/vymalo/another-agentic-system/commit/89762da4c7a680870545cd066f38192c41562455))
* **web:** the / menu of prompts and the form that fills one ([#350](https://github.com/vymalo/another-agentic-system/issues/350)) ([9c626db](https://github.com/vymalo/another-agentic-system/commit/9c626dbe1e8c73c717d4886deb73003cdcc11272))
* **web:** the client draws a trusted component and answers with a receipt ([#438](https://github.com/vymalo/another-agentic-system/issues/438)) ([2522fcd](https://github.com/vymalo/another-agentic-system/commit/2522fcde457a73b7fa9e388c2e0251e7b20c3c95))
* **web:** the model and reasoning chips, sent with each message, and the dev/ pick e2e ([#466](https://github.com/vymalo/another-agentic-system/issues/466)) ([6e75e47](https://github.com/vymalo/another-agentic-system/commit/6e75e47397b1d86819a704983e43ad221c16c2e1))
* **web:** the page "My prompts" (ADR 0070, slice P1) ([#325](https://github.com/vymalo/another-agentic-system/issues/325)) ([f367469](https://github.com/vymalo/another-agentic-system/commit/f367469b8ab5b1919c95aafc92ed48e2be4abd53))
* **web:** the pick listing, read and sent as the contract has it ([#464](https://github.com/vymalo/another-agentic-system/issues/464)) ([92613d5](https://github.com/vymalo/another-agentic-system/commit/92613d5f8197521d5a5a77d1f507dcf3c9178365))
* **web:** UI catalog version 7 with confirm, number, scale, date and rank questions, and a contract with conformance vectors ([#317](https://github.com/vymalo/another-agentic-system/issues/317)) ([5ed8950](https://github.com/vymalo/another-agentic-system/commit/5ed8950f09383220cc1bca26c7798b0c7ea135c7))
* **web:** UI catalog version 8: a question that shows what it asks about, and a plan ([#320](https://github.com/vymalo/another-agentic-system/issues/320)) ([d0a732f](https://github.com/vymalo/another-agentic-system/commit/d0a732f21d93485835d7287e9f09a25d2b4fb338))
* **window:** the Window port, its URL guard, a conformance testkit and a fake adapter ([#522](https://github.com/vymalo/another-agentic-system/issues/522)) ([7d18087](https://github.com/vymalo/another-agentic-system/commit/7d180879869c388b770683f53e8069fbd60927e5))


### Bug Fixes

* **agui:** a surface sent again keeps only its live copy for replay; an asked agent's forms catalog has no show ([#321](https://github.com/vymalo/another-agentic-system/issues/321)) ([5cab8fc](https://github.com/vymalo/another-agentic-system/commit/5cab8fc8216921d0567e1d2bd65a9bdec8d48680))
* **broker:** a run's lease answers the orchestrator and the injector, never an agent ([#481](https://github.com/vymalo/another-agentic-system/issues/481)) ([7a509cb](https://github.com/vymalo/another-agentic-system/commit/7a509cb2c3089ed10616f7c7e3736e0e2982979a))
* **chart:** the cert-manager pin of backup-e2e names the digest of v1.21.3 ([#582](https://github.com/vymalo/another-agentic-system/issues/582)) ([79337f4](https://github.com/vymalo/another-agentic-system/commit/79337f4b99d4001a54661dea12eaac9706e74ca7))
* **ci:** fail the pooler job where PgBouncer is not ready ([#416](https://github.com/vymalo/another-agentic-system/issues/416)) ([d0b2dec](https://github.com/vymalo/another-agentic-system/commit/d0b2decf38aef10faf4333c3c08a24aa3c3cceb8))
* **ci:** start the Postgres 19 containers and read the JSON entry of the contract ([#575](https://github.com/vymalo/another-agentic-system/issues/575)) ([1fd60d0](https://github.com/vymalo/another-agentic-system/commit/1fd60d08954b804c35e96916e7e35c89a5d9d994))
* **core:** refuse the four catalog rules ui-catalog/v2 names ([#431](https://github.com/vymalo/another-agentic-system/issues/431)) ([#442](https://github.com/vymalo/another-agentic-system/issues/442)) ([35d1001](https://github.com/vymalo/another-agentic-system/commit/35d1001d36ec29f8b19bd7a7128ccde2f071b271))
* **deps:** take the advisories of tokio, rustls-webpki, webpki-roots, ctutils and zip ([#300](https://github.com/vymalo/another-agentic-system/issues/300)) ([6224b9c](https://github.com/vymalo/another-agentic-system/commit/6224b9c82f56c28ef1cdd21f2220f454973c6d70))
* **dev:** no compose project name, so each worktree has its own stack ([#489](https://github.com/vymalo/another-agentic-system/issues/489)) ([df2d993](https://github.com/vymalo/another-agentic-system/commit/df2d9939cf55594ae63da4d12aa8c62012536a0e))
* **dev:** one compose project per checkout, no fixed name ([#449](https://github.com/vymalo/another-agentic-system/issues/449)) ([0c770d8](https://github.com/vymalo/another-agentic-system/commit/0c770d8220757ba76d811371af2ab37d8f910545))
* **mcp:** correct server name from 'corntchap-anr' to 'corntchap-anr-sys' ([e19279a](https://github.com/vymalo/another-agentic-system/commit/e19279a868636aecb3ed6a524e3f9b689dd98dae))
* **orchestrator:** arm SIGTERM before the address is bound, and make three test suites deterministic ([#304](https://github.com/vymalo/another-agentic-system/issues/304)) ([6739a06](https://github.com/vymalo/another-agentic-system/commit/6739a06ef286474024e38d049ca016e50ede8e62))
* **secrets-pg:** a per-name high-water mark makes a vault version never reissued (ANR-688) ([#506](https://github.com/vymalo/another-agentic-system/issues/506)) ([be1c068](https://github.com/vymalo/another-agentic-system/commit/be1c06873a2b161d51e6c774f0a265478ac2ef1a))
* **web:** pause the dead-stream watchdog while the tab is hidden ([#453](https://github.com/vymalo/another-agentic-system/issues/453)) ([1b62770](https://github.com/vymalo/another-agentic-system/commit/1b627700c63364b3477c483f1a65e338bb133646))


### Refactoring

* **dev:** the dev stack without Podman (epic [#359](https://github.com/vymalo/another-agentic-system/issues/359), [#372](https://github.com/vymalo/another-agentic-system/issues/372)) ([#375](https://github.com/vymalo/another-agentic-system/issues/375)) ([3fe1537](https://github.com/vymalo/another-agentic-system/commit/3fe1537f666b9f5e173f4686b1eb645795e90be4))
* **locale:** neutral example tags in the locale code, tests and dev stack ([#455](https://github.com/vymalo/another-agentic-system/issues/455)) ([c026a7a](https://github.com/vymalo/another-agentic-system/commit/c026a7a4b51f21da5bd5cd641f374804a115dc06))
* **secrets-pg:** off sqlx, onto tokio-postgres ([#382](https://github.com/vymalo/another-agentic-system/issues/382) E1) ([#426](https://github.com/vymalo/another-agentic-system/issues/426)) ([a21bb2e](https://github.com/vymalo/another-agentic-system/commit/a21bb2ee86f9c009d58c32fe24959ef82bd2d720))
* **store-postgres:** off sqlx, onto tokio-postgres ([#382](https://github.com/vymalo/another-agentic-system/issues/382) E1) ([#428](https://github.com/vymalo/another-agentic-system/issues/428)) ([dbff063](https://github.com/vymalo/another-agentic-system/commit/dbff063c7ddc8005b3c6498901ba107c6b3e1ff2))


### Documentation

* a VitePress site with vitepress-md3, on GitHub Pages ([#565](https://github.com/vymalo/another-agentic-system/issues/565)) ([ef53d8e](https://github.com/vymalo/another-agentic-system/commit/ef53d8e50da067232678011591bb910d5823e100))
* ADR 0098 and contract for deleting an account ([#542](https://github.com/vymalo/another-agentic-system/issues/542)) ([9c5116e](https://github.com/vymalo/another-agentic-system/commit/9c5116e0cc22574eca2dfa8d999b59ddba22de25))
* **adr:** 0019 amended, search and read through the MCP server ([#521](https://github.com/vymalo/another-agentic-system/issues/521)) ([c0c8a68](https://github.com/vymalo/another-agentic-system/commit/c0c8a68682ce8bde3125ddf9af212a41c73097b5))
* **adr:** 0074 agent-team, several primary agents in one chat ([#378](https://github.com/vymalo/another-agentic-system/issues/378)) ([16ff595](https://github.com/vymalo/another-agentic-system/commit/16ff5951266ecbdd0a4ea7417db0e187bd0cd7ea))
* **adr:** 0075, A2UI v1.0 as a hard cutover in R1, and ui-catalog/v2 ([#381](https://github.com/vymalo/another-agentic-system/issues/381)) ([745418a](https://github.com/vymalo/another-agentic-system/commit/745418a9ae78802bddb9d79401532b9a68e0a0f2))
* **adr:** 0076, the orchestrator as a library in an application ([#383](https://github.com/vymalo/another-agentic-system/issues/383)) ([e2ebb09](https://github.com/vymalo/another-agentic-system/commit/e2ebb0950a728656bd4fc46995c992260ff6fd84))
* **adr:** 0077, push notifications for a person's runs ([#385](https://github.com/vymalo/another-agentic-system/issues/385)) ([1b60302](https://github.com/vymalo/another-agentic-system/commit/1b6030212b5806444566448e545f9b759d361021))
* **adr:** 0083 names the vault reference form, and how a rotation ages ([#432](https://github.com/vymalo/another-agentic-system/issues/432)) ([7d1051b](https://github.com/vymalo/another-agentic-system/commit/7d1051ba047e189a840d6d34f8b25a03a99ef53d))
* **adr:** 0083, trusted components — the agent names, the client draws ([#429](https://github.com/vymalo/another-agentic-system/issues/429)) ([5de27b6](https://github.com/vymalo/another-agentic-system/commit/5de27b63259e5b0dde0ccc109521604f5b1a5652))
* **adr:** 0091, a person's memory is off until they turn it on ([#495](https://github.com/vymalo/another-agentic-system/issues/495)) ([76f1e87](https://github.com/vymalo/another-agentic-system/commit/76f1e870fae74936984c449a1ad2864a77c45608))
* **adr:** 0092, a window is a port on the run's side ([#503](https://github.com/vymalo/another-agentic-system/issues/503)) ([2f06109](https://github.com/vymalo/another-agentic-system/commit/2f06109c162b51c135d1ade6f20cc434c4d79bb4))
* **adr:** 0093, a project groups repositories, instructions and defaults for chats; docs/api/projects-v1.md ([#508](https://github.com/vymalo/another-agentic-system/issues/508)) ([94d0989](https://github.com/vymalo/another-agentic-system/commit/94d09896f2316cf147d242545d5d76afb8122139))
* **adr:** 0095, the mission's ADR and missions-v1 (ANR-364) ([#518](https://github.com/vymalo/another-agentic-system/issues/518)) ([3db5ff6](https://github.com/vymalo/another-agentic-system/commit/3db5ff655462778cdddd2a3d45a4c58ce3a49f7b))
* **adr:** 0096, a held stream is a projection of the log ([#520](https://github.com/vymalo/another-agentic-system/issues/520)) ([0b7579a](https://github.com/vymalo/another-agentic-system/commit/0b7579a844cda1b4c4cca5d9c4779a40dda111a2))
* **adr:** a terminal client and a headless server as thin clients of the one API ([#544](https://github.com/vymalo/another-agentic-system/issues/544)) ([177fac9](https://github.com/vymalo/another-agentic-system/commit/177fac91d18d759a3c9b04875459b43618871739))
* **adr:** ADR 0064 accepted, the extension named identity/v1 (ANR-72) ([#476](https://github.com/vymalo/another-agentic-system/issues/476)) ([ada446c](https://github.com/vymalo/another-agentic-system/commit/ada446c064977e7812702be5e9df25dc30a86930))
* **adr:** ADR 0081 accepted; no default token allowance (ANR-622) ([#474](https://github.com/vymalo/another-agentic-system/issues/474)) ([5d1ff07](https://github.com/vymalo/another-agentic-system/commit/5d1ff0747798dc0ab9a9ab72b56565a9230fba20))
* **adr:** ADR 0084 question 4 answered — the binding names the endpoint, the card lists it (ANR-612) ([#468](https://github.com/vymalo/another-agentic-system/issues/468)) ([a4fd9a0](https://github.com/vymalo/another-agentic-system/commit/a4fd9a07dcad6bdce33788c2cb0ba278d404f34d))
* **adr:** ADR 0087, a signing app signs each prompt and the orchestrator refuses an unsigned one (ANR-576) ([#477](https://github.com/vymalo/another-agentic-system/issues/477)) ([637fa63](https://github.com/vymalo/another-agentic-system/commit/637fa63bb7c5b2c6e37f1e6c5ec5dca5886cd3dd))
* **adr:** ADR 0088, a person's schedules live in the orchestrator and each firing is a thread ([#479](https://github.com/vymalo/another-agentic-system/issues/479)) ([42ed0d2](https://github.com/vymalo/another-agentic-system/commit/42ed0d28464343655ac89813d3e95d401297dbbe))
* **adr:** ADR 0097, a deployment in several regions, with its slice table ([#523](https://github.com/vymalo/another-agentic-system/issues/523)) ([08a99ad](https://github.com/vymalo/another-agentic-system/commit/08a99ad274f72d7f02ca47b824824378f302d14b))
* **adr:** ADR 0101, a cloud run's model calls are signed for the run ([#570](https://github.com/vymalo/another-agentic-system/issues/570)) ([d50fa1d](https://github.com/vymalo/another-agentic-system/commit/d50fa1dc672ae687e559100e529da7eb4f6988ac))
* **adr:** amend 0074, bounded push, sub-agents, approval expiry ([#379](https://github.com/vymalo/another-agentic-system/issues/379)) ([8fc131f](https://github.com/vymalo/another-agentic-system/commit/8fc131f188da52e97ca12439887df2e8d0fe51f9))
* **adr:** an inspector reads a run, and replay is a fork of the journal ([#515](https://github.com/vymalo/another-agentic-system/issues/515)) ([8a41b00](https://github.com/vymalo/another-agentic-system/commit/8a41b0051c4ddda4b1a6a5356391579875e38c94))
* **adr:** cold threads are archived to object storage and rehydrated on the next message ([#564](https://github.com/vymalo/another-agentic-system/issues/564)) ([6936b91](https://github.com/vymalo/another-agentic-system/commit/6936b915b64e32b4574febd6b33b32c6ccb60cb2))
* **adr:** propose ADR 0067, the plan to LibreChat-grade and the client-agnostic rule ([#315](https://github.com/vymalo/another-agentic-system/issues/315)) ([60cb754](https://github.com/vymalo/another-agentic-system/commit/60cb75459d7226be729b8f25c605436bcd333593))
* **adr:** record the retention ages and close open questions 28, 29 and 46 ([#531](https://github.com/vymalo/another-agentic-system/issues/531)) ([ed04ba6](https://github.com/vymalo/another-agentic-system/commit/ed04ba632894ed13fade541a510a0248cd5564e6))
* **adr:** retention is one sweep per class with a key each and a default of 90 days ([#516](https://github.com/vymalo/another-agentic-system/issues/516)) ([1aa4b8c](https://github.com/vymalo/another-agentic-system/commit/1aa4b8c14377bcee986e39658110f483c30ea2d6))
* **adr:** the private repository's name and issue numbers leave ADR 0081-0083 (ANR-626) ([#471](https://github.com/vymalo/another-agentic-system/issues/471)) ([97107ff](https://github.com/vymalo/another-agentic-system/commit/97107ff1761c2948a7a79163c5f1d85587f3f327))
* amend ADR 0073 for one SQLite container per app, model pick by ADR 0086 and child sessions ([#573](https://github.com/vymalo/another-agentic-system/issues/573)) ([ca7aa81](https://github.com/vymalo/another-agentic-system/commit/ca7aa81a18bbfbe014d305c6e54db909ac986755))
* **api:** the model injector's header contract, and a stand-in test that a client cannot supply it ([#532](https://github.com/vymalo/another-agentic-system/issues/532)) ([8ff6b05](https://github.com/vymalo/another-agentic-system/commit/8ff6b051a3a48c201703c11ce324f997fd8c4000))
* **api:** ui-catalog/v2, the A2UI v1.0 catalog contract (C0 of [#380](https://github.com/vymalo/another-agentic-system/issues/380)) ([#396](https://github.com/vymalo/another-agentic-system/issues/396)) ([66db4ee](https://github.com/vymalo/another-agentic-system/commit/66db4ee5c885c12f28367a4c623f9c97c38e0930))
* close open question 45, the operator alone chooses the utility model (ANR-610) ([#475](https://github.com/vymalo/another-agentic-system/issues/475)) ([e755e1c](https://github.com/vymalo/another-agentic-system/commit/e755e1c13c5e417c7e1fec094d73dd6d7fb1021d))
* **decisions:** ADR 0084 — the run lease (B1's design) ([#436](https://github.com/vymalo/another-agentic-system/issues/436)) ([58fdcbc](https://github.com/vymalo/another-agentic-system/commit/58fdcbc104f9615d74b5ede578de15fe9a419a29))
* **decisions:** ADR 0084 decided — the deployment's key, a 30 s lease ([#440](https://github.com/vymalo/another-agentic-system/issues/440)) ([a453d21](https://github.com/vymalo/another-agentic-system/commit/a453d218c862a787c4199dceb2233b0f1be49604))
* **decisions:** ADR 0089, the run identity stays the agent's task id (proposed) ([#480](https://github.com/vymalo/another-agentic-system/issues/480)) ([eddee8f](https://github.com/vymalo/another-agentic-system/commit/eddee8f9cc800f507294facc54c3dffdee8a1fa2))
* **decisions:** ADR 0090, published clients of the chat API (proposed) ([#482](https://github.com/vymalo/another-agentic-system/issues/482)) ([f035fd6](https://github.com/vymalo/another-agentic-system/commit/f035fd68cab40206b23c74f792b4dc9b342cd84b))
* **decisions:** limits per person before a run starts (ADR 0081) ([#424](https://github.com/vymalo/another-agentic-system/issues/424)) ([82e4a33](https://github.com/vymalo/another-agentic-system/commit/82e4a336951850c280871098d3f23d2cf1ca7b8c))
* gVisor is back in milestone M1, and the goal rows are current ([#326](https://github.com/vymalo/another-agentic-system/issues/326)) ([3e3bf12](https://github.com/vymalo/another-agentic-system/commit/3e3bf128594583f3bea9c2d01d7b45d590fe262f))
* **model-pick:** ADR 0086 and the model-pick/v1 contract ([#450](https://github.com/vymalo/another-agentic-system/issues/450)) ([9029e69](https://github.com/vymalo/another-agentic-system/commit/9029e699ee3041e8237ba3cb6c8fce5b6b055b3b))
* **open-questions:** move question 6 to ADR 0081, recommend waiting on question 27 (ANR-331) ([#513](https://github.com/vymalo/another-agentic-system/issues/513)) ([32fdb60](https://github.com/vymalo/another-agentic-system/commit/32fdb60b5e9470c6bdf397e6bf453bb82a31b3a8))
* **orchestrator:** the two composition roots, and the embedded one in the system diagram ([#473](https://github.com/vymalo/another-agentic-system/issues/473)) ([797073f](https://github.com/vymalo/another-agentic-system/commit/797073f98dfa291fa1fd4a78f516a676d187dc22))
* payments, pricing and the market plan leave the public roadmap ([#327](https://github.com/vymalo/another-agentic-system/issues/327)) ([50650e6](https://github.com/vymalo/another-agentic-system/commit/50650e6fd1f01ed9b2727ab43bb3136b64cadaa0))
* pgvector for embeddings and vector search, behind a port (ADR 0071) ([#329](https://github.com/vymalo/another-agentic-system/issues/329)) ([291379f](https://github.com/vymalo/another-agentic-system/commit/291379f1156776af3f996026c499fb1843931c9f))
* **plan:** the app-factory board and model selection (ADR 0073) ([#358](https://github.com/vymalo/another-agentic-system/issues/358)) ([78bbe49](https://github.com/vymalo/another-agentic-system/commit/78bbe49bdb8f8a0b9b0b7fe6b0b0d768af412ad9))
* record the owner's PKI and orchestrator-signing answers on the signing ADRs ([#572](https://github.com/vymalo/another-agentic-system/issues/572)) ([e81be7a](https://github.com/vymalo/another-agentic-system/commit/e81be7ae50bfae2b8733e7333a9aa34687379841))
* relations beside the vectors, in two plain tables (ADR 0071 amended) ([#330](https://github.com/vymalo/another-agentic-system/issues/330)) ([cf33afa](https://github.com/vymalo/another-agentic-system/commit/cf33afa651c664606bbcaf902272b0524aa09e4e))
* render the chat API on the docs site with vitepress-openapi (ANR-922) ([#593](https://github.com/vymalo/another-agentic-system/issues/593)) ([5e6dff4](https://github.com/vymalo/another-agentic-system/commit/5e6dff48bfe5d3447f7360cef629fa8a0b9da542))
* **roadmap:** A2UI v1.0 is 7 of 7, S4 merged in sys[#418](https://github.com/vymalo/another-agentic-system/issues/418) ([#422](https://github.com/vymalo/another-agentic-system/issues/422)) ([3d1fdb1](https://github.com/vymalo/another-agentic-system/commit/3d1fdb152fe89f76bb3430aa7f85073f47fc74f8))
* **roadmap:** adam-rs is 16 of 17, images in is merged ([#331](https://github.com/vymalo/another-agentic-system/issues/331)) ([661b7da](https://github.com/vymalo/another-agentic-system/commit/661b7da18287f290b20c181d7527f3f9c1ff4aed))
* **roadmap:** background sessions 3/8, LibreChat-grade 12/35, kagent-grade 9/16 ([#354](https://github.com/vymalo/another-agentic-system/issues/354)) ([f3e5f57](https://github.com/vymalo/another-agentic-system/commit/f3e5f57e5956f6b0a20f85f7832ccd58bc7e16ac))
* **roadmap:** link the epics of M6 to M11 ([#408](https://github.com/vymalo/another-agentic-system/issues/408)) ([fd5d814](https://github.com/vymalo/another-agentic-system/commit/fd5d814a5599d0eebbb7e83b36cf0a6a8fab028f))
* **roadmap:** progress per goal and step, checked 2026-11-21 ([#420](https://github.com/vymalo/another-agentic-system/issues/420)) ([4e2ac02](https://github.com/vymalo/another-agentic-system/commit/4e2ac0278e40be09edbe2868e418e0c91f8f9033))
* **roadmap:** propose a release sequence, R1 to R3, with what waits ([#376](https://github.com/vymalo/another-agentic-system/issues/376)) ([7eb661f](https://github.com/vymalo/another-agentic-system/commit/7eb661f50ad63ff928d6e4a50a73817798443f5d))
* **roadmap:** say what M2 has built (usage ledger, sandbox time, fair share, edge limit) ([#308](https://github.com/vymalo/another-agentic-system/issues/308)) ([6b1d0f0](https://github.com/vymalo/another-agentic-system/commit/6b1d0f0fb1a7282a5f23e96d3cf8805a1564ad6a))
* **roadmap:** six milestones from Rivet's feature list, M6 to M11 ([#401](https://github.com/vymalo/another-agentic-system/issues/401)) ([c2c1383](https://github.com/vymalo/another-agentic-system/commit/c2c1383e6a2a17b2ba48c71cd693a7d9236d9e3c))
* **roadmap:** the coder plan is 17 of 17; one epic per track ([#346](https://github.com/vymalo/another-agentic-system/issues/346)) ([470e156](https://github.com/vymalo/another-agentic-system/commit/470e1564a30e0c9d0bfee545fb9ded04ee2adfe8))
* **roadmap:** the releases agreed, embedded adam exempt, the counts of 2026-11-19 ([#386](https://github.com/vymalo/another-agentic-system/issues/386)) ([1092ee2](https://github.com/vymalo/another-agentic-system/commit/1092ee220430b75ee6de7e72671fa5f4c45fd437))
* **roadmap:** two production layers, adam-rs, agents and A2UI at the centre ([#391](https://github.com/vymalo/another-agentic-system/issues/391)) ([536b6b1](https://github.com/vymalo/another-agentic-system/commit/536b6b19a3af23eb810521863067eaec29e75234))
* structure v2 of the docs site and its sidebar (ANR-920) ([#592](https://github.com/vymalo/another-agentic-system/issues/592)) ([c791f17](https://github.com/vymalo/another-agentic-system/commit/c791f1722231f6cef0128025a888180dfb6a4068))
* the extensions index says what is built, with the missing rows ([c6d3de6](https://github.com/vymalo/another-agentic-system/commit/c6d3de628587e45f611d5d54a52e4c419de2dae3))
* the vendor check for an outside worker (missions slice 1) ([#483](https://github.com/vymalo/another-agentic-system/issues/483)) ([c5e75ee](https://github.com/vymalo/another-agentic-system/commit/c5e75ee8fcac67e7aeb7efb654592d50651308d1))
* two sentences name no head count ([#328](https://github.com/vymalo/another-agentic-system/issues/328)) ([bd204d6](https://github.com/vymalo/another-agentic-system/commit/bd204d6d20fb6ed3772f7d1af33774d382705e9d))
* use neutral locale examples in the locale/v1 spec and ADRs ([#447](https://github.com/vymalo/another-agentic-system/issues/447)) ([6683fae](https://github.com/vymalo/another-agentic-system/commit/6683fae1b4dbe51e9e1c58325d1b6cdd40791c09))
* **vendor-check:** the second pass, with what was read and what stays unverified (ANR-631) ([#504](https://github.com/vymalo/another-agentic-system/issues/504)) ([f444bca](https://github.com/vymalo/another-agentic-system/commit/f444bca399793cc84ffd351ae9e20af768ee1197))


### Tests

* **agent-adam:** the embedded and the remote path give equal A2A envelopes ([#571](https://github.com/vymalo/another-agentic-system/issues/571)) ([90c4415](https://github.com/vymalo/another-agentic-system/commit/90c44154995abc73d3410fa3b660a04617770f0a))
* **chart:** the database goldens carry the pinned CNPG image ([#578](https://github.com/vymalo/another-agentic-system/issues/578)) ([80a7b95](https://github.com/vymalo/another-agentic-system/commit/80a7b9528d849dbf5b25b13c45588a973b0958f7))
* **dev:** a load test of the dev stack's mocks, one command, ramping concurrent runs ([#524](https://github.com/vymalo/another-agentic-system/issues/524)) ([a313231](https://github.com/vymalo/another-agentic-system/commit/a31323122eadfac87e0a23dd520a55de4bbc93dc))
* **dev:** child sessions end to end on mocks (S2f) ([#357](https://github.com/vymalo/another-agentic-system/issues/357)) ([118907e](https://github.com/vymalo/another-agentic-system/commit/118907e92e5384593853ffa23de12c765dea78a6))
* **dev:** prompts-e2e gains an MCP leg for prompts/list and prompts/get ([#502](https://github.com/vymalo/another-agentic-system/issues/502)) ([96bbc04](https://github.com/vymalo/another-agentic-system/commit/96bbc046c1e1ffc69824d6dc0220a73580b74e13))
* **dev:** prove the model pick on the real adam (pick-real-e2e) ([#587](https://github.com/vymalo/another-agentic-system/issues/587)) ([a3aceef](https://github.com/vymalo/another-agentic-system/commit/a3aceef1f9f1874c9ce1d0de33cbfe85b51edfbb))
* **dev:** search-e2e says what matched when the mid-word prefix check fails ([#445](https://github.com/vymalo/another-agentic-system/issues/445)) ([049767b](https://github.com/vymalo/another-agentic-system/commit/049767b4eef9a0745310118fb823645acb1c34b8))
* **dev:** the interface language on the real chat agent, end to end ([#456](https://github.com/vymalo/another-agentic-system/issues/456)) ([a1a01a2](https://github.com/vymalo/another-agentic-system/commit/a1a01a2da855ce558b3b78fd98317850773d241d))
* **dev:** the pick e2e compares against sorted keys, as jq -cS writes them (ANR-625) ([#469](https://github.com/vymalo/another-agentic-system/issues/469)) ([a58ed8a](https://github.com/vymalo/another-agentic-system/commit/a58ed8a036b9358d08c7d146981cba4082c017c9))
* **e2e:** wait on the event log for an unreachable agent ([#519](https://github.com/vymalo/another-agentic-system/issues/519)) ([466c35a](https://github.com/vymalo/another-agentic-system/commit/466c35a4afa99b1a8003c402cb153d11aee2caf2))
* **embed:** a killed embedded application resumes its thread and its local run ([#576](https://github.com/vymalo/another-agentic-system/issues/576)) ([de56950](https://github.com/vymalo/another-agentic-system/commit/de56950fe032067bbacbbb71cf9693d07603a476))
* **provisioner:** prove the AgentProvisioner testkit can fail and narrow create's 409 ([#551](https://github.com/vymalo/another-agentic-system/issues/551)) ([d8a4243](https://github.com/vymalo/another-agentic-system/commit/d8a4243fc7c942164279ed06c6dd57513d440580))
* **web:** settle the still before the shot, and re-baseline the screens from the image ([#589](https://github.com/vymalo/another-agentic-system/issues/589)) ([fad481f](https://github.com/vymalo/another-agentic-system/commit/fad481fa8214e25f49729b7467b3ee111bb88486))
* **web:** the child session's stream test waits for the session, not the clock ([#419](https://github.com/vymalo/another-agentic-system/issues/419)) ([4a53090](https://github.com/vymalo/another-agentic-system/commit/4a53090eb52efb5a7d29c4dd5d607c0fdc80fbb2))
* **web:** wait a frame after a mention pick so the caret has moved ([#584](https://github.com/vymalo/another-agentic-system/issues/584)) ([7273ebc](https://github.com/vymalo/another-agentic-system/commit/7273ebc23b3ff18fdbeff4c311a17239c43f0f6e))
* **web:** wait for each mention pick to land before typing on in the screens spec ([#579](https://github.com/vymalo/another-agentic-system/issues/579)) ([5ecbc4f](https://github.com/vymalo/another-agentic-system/commit/5ecbc4f07f9a85458b9da92766db416bcc792dca))


### Build System

* adam-rs 7ac3281 for the crates and the coder image, sqlx out of the orchestrator ([#382](https://github.com/vymalo/another-agentic-system/issues/382) E1) ([#435](https://github.com/vymalo/another-agentic-system/issues/435)) ([26126c7](https://github.com/vymalo/another-agentic-system/commit/26126c74abe13c1b70d823735faba30d07092e28))
* **agent-adam:** wire adam-engine and adam-store-sqlite behind an embedded feature ([#545](https://github.com/vymalo/another-agentic-system/issues/545)) ([705d0af](https://github.com/vymalo/another-agentic-system/commit/705d0aff48e2bc4c334ba782cfaa0c85db39635d))
* bump adam-rs to 7418467 (coder sha-7418467) ([#397](https://github.com/vymalo/another-agentic-system/issues/397)) ([868f84a](https://github.com/vymalo/another-agentic-system/commit/868f84a5ef557ec5775ded67647f8255fc3ca93d))
* **compose:** pin the coder to adam-rs 9f90f1e (model pick, reasoning, prompt statement) ([#586](https://github.com/vymalo/another-agentic-system/issues/586)) ([e501f2c](https://github.com/vymalo/another-agentic-system/commit/e501f2c57ddb54875ab05fafdd9aec777e262a3d))
* **deps:** PostgreSQL 19.0 in CI and the local stack, pinned CNPG standard image in the chart ([#567](https://github.com/vymalo/another-agentic-system/issues/567)) ([a219682](https://github.com/vymalo/another-agentic-system/commit/a219682c3a12d1b68ec5786b734e3feeb57db01d))
* pin the coder to adam-rs 8501494 (A2UI v1.0 and [#273](https://github.com/vymalo/another-agentic-system/issues/273)) ([#418](https://github.com/vymalo/another-agentic-system/issues/418)) ([9654158](https://github.com/vymalo/another-agentic-system/commit/9654158d458617f4519450e967ffc2a816c2bbbc))


### Continuous Integration

* **api:** fail a pull request that breaks a client of chat-api.yaml (ANR-761) ([#540](https://github.com/vymalo/another-agentic-system/issues/540)) ([76afeb3](https://github.com/vymalo/another-agentic-system/commit/76afeb32fd0b842b66d219a6c5f75b8647d74950))
* **deploy:** azure/setup-helm moves to the major that runs on node24 ([#485](https://github.com/vymalo/another-agentic-system/issues/485)) ([dc75af3](https://github.com/vymalo/another-agentic-system/commit/dc75af3ec659cd06449a440cafb0448a81c451b5))
* **embed:** the embedded build's dependency tree holds no server and one SQLite driver (ANR-390) ([#472](https://github.com/vymalo/another-agentic-system/issues/472)) ([136463d](https://github.com/vymalo/another-agentic-system/commit/136463d32d548c400115d3271400b871bdc2c0bf))
* **web:** generate the committed screenshots in the web image and fail on drift (ANR-687) ([#507](https://github.com/vymalo/another-agentic-system/issues/507)) ([d23db8a](https://github.com/vymalo/another-agentic-system/commit/d23db8a151ca749967ba1fd927194951885e9bf9))


### Chores

* **deploy:** bump orchestrator to sha-00a4a30 ([25f4baf](https://github.com/vymalo/another-agentic-system/commit/25f4bafa667e1d5561fa5e66441ea3cf5e26f368))
* **deploy:** bump orchestrator to sha-05c8acc ([2ae76bf](https://github.com/vymalo/another-agentic-system/commit/2ae76bfbbc41ca9670c8e5aca6aac2ef56168d3b))
* **deploy:** bump orchestrator to sha-0ccff4f ([8452d65](https://github.com/vymalo/another-agentic-system/commit/8452d657ed8947a00ea3778efbbf53397ac7e11c))
* **deploy:** bump orchestrator to sha-0d50c42 ([795ebe8](https://github.com/vymalo/another-agentic-system/commit/795ebe8d6ca1bfa6f42f74ec185b8c9e83068d9a))
* **deploy:** bump orchestrator to sha-118907e ([84ea30f](https://github.com/vymalo/another-agentic-system/commit/84ea30f92df18451bfe8fbe9dd26b63b72b5bd79))
* **deploy:** bump orchestrator to sha-1c70dd7 ([2ab6991](https://github.com/vymalo/another-agentic-system/commit/2ab69911a0e98b6dcfc8006bbe6cf7646e2d689b))
* **deploy:** bump orchestrator to sha-1fd60d0 ([2a3f460](https://github.com/vymalo/another-agentic-system/commit/2a3f460d8bc259d8ac4ec59cd8c9fe150792bdcf))
* **deploy:** bump orchestrator to sha-2273c9b ([55bd07f](https://github.com/vymalo/another-agentic-system/commit/55bd07f69fb26f698e0544a6f0cbcc0e04a3ba3a))
* **deploy:** bump orchestrator to sha-2522fcd ([744e8a9](https://github.com/vymalo/another-agentic-system/commit/744e8a99c35b43099bba8f70ce006ef36c0872fe))
* **deploy:** bump orchestrator to sha-26126c7 ([435fb5a](https://github.com/vymalo/another-agentic-system/commit/435fb5a3ad52666d0bfe614dc5dc8d4d176db11d))
* **deploy:** bump orchestrator to sha-2654109 ([17ff793](https://github.com/vymalo/another-agentic-system/commit/17ff7935a8e57eb2cf90a236574b618ab6068eb2))
* **deploy:** bump orchestrator to sha-26d9c17 ([9afaad3](https://github.com/vymalo/another-agentic-system/commit/9afaad3258c098e09794d083a3f3f79821c5450c))
* **deploy:** bump orchestrator to sha-324ed15 ([408566c](https://github.com/vymalo/another-agentic-system/commit/408566cdbe51f922a9e5279d02f46e28de6b0f0b))
* **deploy:** bump orchestrator to sha-35d1001 ([3c36b6a](https://github.com/vymalo/another-agentic-system/commit/3c36b6a3ed01e38e20b107396c02936e105d8e44))
* **deploy:** bump orchestrator to sha-4268e9d ([efcef2f](https://github.com/vymalo/another-agentic-system/commit/efcef2fc04f0d492173499d466f2ce58bc355b16))
* **deploy:** bump orchestrator to sha-466c35a ([75d8cb8](https://github.com/vymalo/another-agentic-system/commit/75d8cb81b9d3ce75c9b30f0790da1efa57c042c0))
* **deploy:** bump orchestrator to sha-469e1ee ([d1fcf83](https://github.com/vymalo/another-agentic-system/commit/d1fcf83ae9932fc132bb7d68f8af5a371769157e))
* **deploy:** bump orchestrator to sha-47bda3a ([ae3af9f](https://github.com/vymalo/another-agentic-system/commit/ae3af9f0dd15756642da3d8387a307ae173bafa4))
* **deploy:** bump orchestrator to sha-4b6c5b7 ([e7e77c7](https://github.com/vymalo/another-agentic-system/commit/e7e77c78248e74f20d439f0731d3f7e1175013a3))
* **deploy:** bump orchestrator to sha-4d7c915 ([e7ea2ad](https://github.com/vymalo/another-agentic-system/commit/e7ea2ad223d2d2fd2047f53edc02676e1ae9d450))
* **deploy:** bump orchestrator to sha-5cab8fc ([794050e](https://github.com/vymalo/another-agentic-system/commit/794050e62079b75da13b6919b0dd0ba1338ec8f2))
* **deploy:** bump orchestrator to sha-5ed8950 ([dbeeca1](https://github.com/vymalo/another-agentic-system/commit/dbeeca168c9debcd7371798945bf0c4dea5f5e29))
* **deploy:** bump orchestrator to sha-6105fe2 ([190d1a5](https://github.com/vymalo/another-agentic-system/commit/190d1a55d9ad1774c1b64963253e88690788d7b0))
* **deploy:** bump orchestrator to sha-6224b9c ([15cb544](https://github.com/vymalo/another-agentic-system/commit/15cb5447dc2bd42b3087be0c1bf2a6cb48762e99))
* **deploy:** bump orchestrator to sha-6739a06 ([bbdbb4b](https://github.com/vymalo/another-agentic-system/commit/bbdbb4bfe6ad862fa54f26cd5f7ac2e5d4f19f03))
* **deploy:** bump orchestrator to sha-67455b7 ([a3a3bb7](https://github.com/vymalo/another-agentic-system/commit/a3a3bb72c9d4c679c782b9149d58eb6b01f9c3ff))
* **deploy:** bump orchestrator to sha-6a64770 ([f80511b](https://github.com/vymalo/another-agentic-system/commit/f80511b03c32ca4999b00c3eff369611304d672d))
* **deploy:** bump orchestrator to sha-6e75e47 ([45bc2c0](https://github.com/vymalo/another-agentic-system/commit/45bc2c0d4b28184243efffd7117fb5fe657c4e44))
* **deploy:** bump orchestrator to sha-6fc8060 ([61a9cd6](https://github.com/vymalo/another-agentic-system/commit/61a9cd665b316e3453304a2f3d874c453a70ea2a))
* **deploy:** bump orchestrator to sha-714da1e ([a67dae7](https://github.com/vymalo/another-agentic-system/commit/a67dae7ad4905eb1cf77dbbd68dc79c0eb18762c))
* **deploy:** bump orchestrator to sha-716c260 ([cb3a7f9](https://github.com/vymalo/another-agentic-system/commit/cb3a7f9e7c45a9b76351cc286c61c954cd36332c))
* **deploy:** bump orchestrator to sha-797073f ([72755bc](https://github.com/vymalo/another-agentic-system/commit/72755bcb8ee912c68d7a59594f5f1c4bc0420ccc))
* **deploy:** bump orchestrator to sha-7a5044d ([a7e1eb8](https://github.com/vymalo/another-agentic-system/commit/a7e1eb8afcd30eb62ee169ae3c2423f7da78009a))
* **deploy:** bump orchestrator to sha-7a509cb ([72c735f](https://github.com/vymalo/another-agentic-system/commit/72c735fff79fff5f438398940e51969dfdd9bd10))
* **deploy:** bump orchestrator to sha-7fcad12 ([cb58255](https://github.com/vymalo/another-agentic-system/commit/cb58255c8e1acbf6fedae72b4dfba9199c71d4a0))
* **deploy:** bump orchestrator to sha-868f84a ([01f51a9](https://github.com/vymalo/another-agentic-system/commit/01f51a96203c3b34d4833bbc8b8265a8908fb1e6))
* **deploy:** bump orchestrator to sha-98d6d61 ([d49dd31](https://github.com/vymalo/another-agentic-system/commit/d49dd310af7fa91bd6c5c4e3e4a9c387fb2bd99a))
* **deploy:** bump orchestrator to sha-9febb68 ([3658cee](https://github.com/vymalo/another-agentic-system/commit/3658cee03c735399d1fbbc823b7a2d3f03866e4f))
* **deploy:** bump orchestrator to sha-a079e92 ([85ff9b5](https://github.com/vymalo/another-agentic-system/commit/85ff9b55f335b0ccb8fe84f4c4941edb3cdf30dd))
* **deploy:** bump orchestrator to sha-a21bb2e ([cf6ed05](https://github.com/vymalo/another-agentic-system/commit/cf6ed058bece89b44302040db3cee7e9ed6ebff2))
* **deploy:** bump orchestrator to sha-a900bc3 ([392a156](https://github.com/vymalo/another-agentic-system/commit/392a1569225885d02e59f20e2396ca9baf278c7a))
* **deploy:** bump orchestrator to sha-af1a5f1 ([536577a](https://github.com/vymalo/another-agentic-system/commit/536577ae1c9af6df4f19884038b3f9b7a3482738))
* **deploy:** bump orchestrator to sha-b35ecc3 ([ff2c911](https://github.com/vymalo/another-agentic-system/commit/ff2c91110a703b6013c72f3709cc3a12fbbba507))
* **deploy:** bump orchestrator to sha-b8b112f ([c1b2593](https://github.com/vymalo/another-agentic-system/commit/c1b2593f833863465eea6c12f6ef146370033817))
* **deploy:** bump orchestrator to sha-b97de39 ([ad2326f](https://github.com/vymalo/another-agentic-system/commit/ad2326f5508b61839f2f8994d1277d6437efd69d))
* **deploy:** bump orchestrator to sha-ba532a6 ([db2a3cd](https://github.com/vymalo/another-agentic-system/commit/db2a3cd81e1f4139e7437adb2006f6d57c86530e))
* **deploy:** bump orchestrator to sha-bb4d722 ([438509a](https://github.com/vymalo/another-agentic-system/commit/438509a6d044593170b78115d943dafcc9f7e0d9))
* **deploy:** bump orchestrator to sha-c026a7a ([8d586e1](https://github.com/vymalo/another-agentic-system/commit/8d586e140620116cadfa4b2d61bf7c232df88f35))
* **deploy:** bump orchestrator to sha-c3438b3 ([ddc1cf7](https://github.com/vymalo/another-agentic-system/commit/ddc1cf7aca240efd96ac2e0137f8f0f89963c944))
* **deploy:** bump orchestrator to sha-c777d29 ([ab49f87](https://github.com/vymalo/another-agentic-system/commit/ab49f877494a853af2efd4b217fbe23e0b0ef665))
* **deploy:** bump orchestrator to sha-d0a732f ([a548f06](https://github.com/vymalo/another-agentic-system/commit/a548f0623b605e0a6a202ddb5ad1db3fcaee645e))
* **deploy:** bump orchestrator to sha-d0b2dec ([0fc8a0a](https://github.com/vymalo/another-agentic-system/commit/0fc8a0ad99a8631e4d9f7713df0adba9ac35ee9b))
* **deploy:** bump orchestrator to sha-d5e48f5 ([d416a96](https://github.com/vymalo/another-agentic-system/commit/d416a9601cb3f691b71d444f5364b27f99b40bdc))
* **deploy:** bump orchestrator to sha-d8a4243 ([32671f8](https://github.com/vymalo/another-agentic-system/commit/32671f818f8606367689f2dcb93b00bf0b09278f))
* **deploy:** bump orchestrator to sha-de56950 ([199fabf](https://github.com/vymalo/another-agentic-system/commit/199fabf4db1c1e5b440ad50453e46fcae0223bc9))
* **deploy:** bump orchestrator to sha-e2891dc ([3ff5c73](https://github.com/vymalo/another-agentic-system/commit/3ff5c73a55bca136a07d67e01fdc7efb363de1d4))
* **deploy:** bump orchestrator to sha-e4080c7 ([866ff3a](https://github.com/vymalo/another-agentic-system/commit/866ff3a6b23dc446421c9f477cff7ff611c954bd))
* **deploy:** bump orchestrator to sha-e501f2c ([9795cd9](https://github.com/vymalo/another-agentic-system/commit/9795cd97aca0474d67dfa8ce5e89de28d6b3b4b7))
* **deploy:** bump orchestrator to sha-e95eafc ([bb1648b](https://github.com/vymalo/another-agentic-system/commit/bb1648b1c520aca09c703703f72765f1e7a72b22))
* **deploy:** bump orchestrator to sha-eb0bed7 ([04df012](https://github.com/vymalo/another-agentic-system/commit/04df01281146b7e15e43888da478d2d7a13dcb42))
* **deploy:** bump orchestrator to sha-ebcee35 ([52747ea](https://github.com/vymalo/another-agentic-system/commit/52747ea795703768b9de3fe2ae3a3092bef8eb87))
* **deploy:** bump orchestrator to sha-f3ea64f ([c03035c](https://github.com/vymalo/another-agentic-system/commit/c03035cedf5ccafd3160526636035302ea34ad2b))
* **deploy:** bump orchestrator to sha-fe055cb ([ae4b54d](https://github.com/vymalo/another-agentic-system/commit/ae4b54d94c0c2c144e529556619b5127d8d01689))
* **deploy:** bump web to sha-00a4a30 ([cd70908](https://github.com/vymalo/another-agentic-system/commit/cd70908f54bcd740fdf96906037cfd188a47adf3))
* **deploy:** bump web to sha-05c8acc ([b2ab38e](https://github.com/vymalo/another-agentic-system/commit/b2ab38e8664b029695b78e3b53b3e0e21d727062))
* **deploy:** bump web to sha-2273c9b ([97876ff](https://github.com/vymalo/another-agentic-system/commit/97876ffbf81700a389da20ff39e3185d70859507))
* **deploy:** bump web to sha-2522fcd ([e93f7b5](https://github.com/vymalo/another-agentic-system/commit/e93f7b5cc515b032e3629a1e8e5f2f6242ce8c32))
* **deploy:** bump web to sha-37600d7 ([d70436d](https://github.com/vymalo/another-agentic-system/commit/d70436d361317b0edb91be4ab04aa03f96e754ff))
* **deploy:** bump web to sha-3875e07 ([0c96dcf](https://github.com/vymalo/another-agentic-system/commit/0c96dcfaad2bd102cc4e17e3fb7e5c41fdd7ef00))
* **deploy:** bump web to sha-49eef15 ([a9b21cb](https://github.com/vymalo/another-agentic-system/commit/a9b21cbb8851618dafd676a5401e06e2c0260cbf))
* **deploy:** bump web to sha-4a53090 ([34c9e29](https://github.com/vymalo/another-agentic-system/commit/34c9e291284126d8ac999e3a39cfe9de8b0ab89b))
* **deploy:** bump web to sha-4d7c915 ([306da5b](https://github.com/vymalo/another-agentic-system/commit/306da5ba3a1f2974511c86d05ca8d59b7bf15f65))
* **deploy:** bump web to sha-5cab8fc ([36a9abb](https://github.com/vymalo/another-agentic-system/commit/36a9abbc2a3c9c04e9fbab365a0f2017f6dae592))
* **deploy:** bump web to sha-5d1b830 ([81ef618](https://github.com/vymalo/another-agentic-system/commit/81ef618d476749b84c32de97660ea5aa09f9bfab))
* **deploy:** bump web to sha-5ecbc4f ([d545227](https://github.com/vymalo/another-agentic-system/commit/d5452278ee716763b339f21a8b443078756fe0eb))
* **deploy:** bump web to sha-5ed8950 ([5b8f009](https://github.com/vymalo/another-agentic-system/commit/5b8f0090256c0017d0042d6e1c8a6d28990012fd))
* **deploy:** bump web to sha-632384f ([542505c](https://github.com/vymalo/another-agentic-system/commit/542505cc975616f883d312e7cda6ce4b57493614))
* **deploy:** bump web to sha-67455b7 ([2b0d32a](https://github.com/vymalo/another-agentic-system/commit/2b0d32ab112c96e88b652bcf23544098ce9697fd))
* **deploy:** bump web to sha-6e75e47 ([e4a7de7](https://github.com/vymalo/another-agentic-system/commit/e4a7de7f9743a1010e048170bfff59426f0da737))
* **deploy:** bump web to sha-6fc8060 ([6b1ab65](https://github.com/vymalo/another-agentic-system/commit/6b1ab65c79f4367180ea5ad0aabf16212ee3eb3e))
* **deploy:** bump web to sha-716c260 ([fafb16d](https://github.com/vymalo/another-agentic-system/commit/fafb16dd90b9a2bce78961f65949eff441349683))
* **deploy:** bump web to sha-71d1fe2 ([8fa5d75](https://github.com/vymalo/another-agentic-system/commit/8fa5d757cfd7a1a5ddfb1fd12610efc4d81c56a8))
* **deploy:** bump web to sha-7273ebc ([e9c6f52](https://github.com/vymalo/another-agentic-system/commit/e9c6f52a9af7ec3b4ce12d91f83b13b48d190677))
* **deploy:** bump web to sha-729dbdb ([f9f25cb](https://github.com/vymalo/another-agentic-system/commit/f9f25cba20b61b60192cf17fb70e7f28a7fd316e))
* **deploy:** bump web to sha-76f1e87 ([f7d1c2f](https://github.com/vymalo/another-agentic-system/commit/f7d1c2fe026cafdd156bc3cace4f7b14c23fb9b2))
* **deploy:** bump web to sha-89762da ([5f23c59](https://github.com/vymalo/another-agentic-system/commit/5f23c59fa16bcdb48cb67ce1cc66085c1295c00e))
* **deploy:** bump web to sha-92613d5 ([2443684](https://github.com/vymalo/another-agentic-system/commit/2443684d033345cf08b178706efef28c577f7ee6))
* **deploy:** bump web to sha-94d0989 ([f005588](https://github.com/vymalo/another-agentic-system/commit/f00558868d03747f07d31c2edd182c2aedd7d9a1))
* **deploy:** bump web to sha-98d6d61 ([cf4c4e0](https://github.com/vymalo/another-agentic-system/commit/cf4c4e0f294fcca4a21eea357399608afd125e12))
* **deploy:** bump web to sha-9c626db ([3212875](https://github.com/vymalo/another-agentic-system/commit/3212875e0253768884a9bd17b7848e18a9a466df))
* **deploy:** bump web to sha-9febb68 ([5e54e00](https://github.com/vymalo/another-agentic-system/commit/5e54e0043a8621e3baf1e65f93425e60ba78c0e8))
* **deploy:** bump web to sha-a900bc3 ([e98be7f](https://github.com/vymalo/another-agentic-system/commit/e98be7fb05bc2228d0cbda697aad7853f35c6e8c))
* **deploy:** bump web to sha-af1a5f1 ([3761d29](https://github.com/vymalo/another-agentic-system/commit/3761d29044b4ee00e7c9527ef11fc06c7491a30c))
* **deploy:** bump web to sha-af95948 ([9dc6907](https://github.com/vymalo/another-agentic-system/commit/9dc6907a75b0b98ebf4f663d277d8973d03fa639))
* **deploy:** bump web to sha-b79132a ([d278240](https://github.com/vymalo/another-agentic-system/commit/d278240cfdf03d3dc2f3f014897392260a273999))
* **deploy:** bump web to sha-b97de39 ([e978437](https://github.com/vymalo/another-agentic-system/commit/e97843743226fe404c60262ec09c8624feb55e3b))
* **deploy:** bump web to sha-bb4d722 ([f0a2745](https://github.com/vymalo/another-agentic-system/commit/f0a2745bff7c57d52143b289fcb3ec565fb656c7))
* **deploy:** bump web to sha-d0a732f ([c860609](https://github.com/vymalo/another-agentic-system/commit/c860609c5a7862b46f91a86b7345b141b3b19e73))
* **deploy:** bump web to sha-d23db8a ([ab1aa4a](https://github.com/vymalo/another-agentic-system/commit/ab1aa4a85d1351eb68a24c9dbe1ee95692235981))
* **deploy:** bump web to sha-d5e48f5 ([59c5ce5](https://github.com/vymalo/another-agentic-system/commit/59c5ce53d8527c546c0003f7ae8493cdf4f7b82d))
* **deploy:** bump web to sha-e2891dc ([b2e2d4b](https://github.com/vymalo/another-agentic-system/commit/b2e2d4be5a78e4669cb5813d631079a6f37c249e))
* **deploy:** bump web to sha-e4080c7 ([cd4a030](https://github.com/vymalo/another-agentic-system/commit/cd4a030308c3fd04b47f500becb6fc3daf4fdeb2))
* **deploy:** bump web to sha-e9b11c5 ([d7bd017](https://github.com/vymalo/another-agentic-system/commit/d7bd017afbc803d0ec319f3f7c64bbabb2a563ef))
* **deploy:** bump web to sha-eb0bed7 ([eaecb7b](https://github.com/vymalo/another-agentic-system/commit/eaecb7bd00dd87da04194b2fcd5101402c72502b))
* **deploy:** bump web to sha-f367469 ([2527b34](https://github.com/vymalo/another-agentic-system/commit/2527b34d5ca52516b7accff4692892bce1515d4d))
* **deploy:** bump web to sha-f63fde1 ([7578dfc](https://github.com/vymalo/another-agentic-system/commit/7578dfc907b01b5db21dc2b0a97c70c536275586))
* **deploy:** bump web to sha-fc9b293 ([4417d7f](https://github.com/vymalo/another-agentic-system/commit/4417d7fc9ed6c75febc33445bbdb64ff6766646b))
* **deploy:** bump web to sha-fe055cb ([ce1c62f](https://github.com/vymalo/another-agentic-system/commit/ce1c62fba28da09ad4f2a8011b8b3823aa4f5ad6))
* **dev:** an api-docs profile with Swagger UI and Swagger Editor over every OpenAPI document ([#559](https://github.com/vymalo/another-agentic-system/issues/559)) ([2714ed6](https://github.com/vymalo/another-agentic-system/commit/2714ed6e8bae0b8a9d3537fcfc3175c48e583fb9))
* **dev:** drop Swagger Editor from the api-docs profile ([#561](https://github.com/vymalo/another-agentic-system/issues/561)) ([1e07c8f](https://github.com/vymalo/another-agentic-system/commit/1e07c8febafceb65178fc901adcd6f2d9e64921c))
* **skills:** update the vendored skills, and bump-adam names them ([#421](https://github.com/vymalo/another-agentic-system/issues/421)) ([9989590](https://github.com/vymalo/another-agentic-system/commit/9989590137509974869f47c18244cdb381e87e29))

## [0.7.1](https://github.com/vymalo/another-agentic-system/compare/v0.7.0...v0.7.1) (2026-10-19)


### Documentation

* a public roadmap, and how to contribute and report security issues ([#298](https://github.com/vymalo/another-agentic-system/issues/298)) ([ce39839](https://github.com/vymalo/another-agentic-system/commit/ce39839cecea81c22202f34b8b93706251a380f2))

## [0.7.0](https://github.com/vymalo/another-agentic-system/compare/v0.6.0...v0.7.0) (2026-10-18)


### Features

* **asks:** an asked agent is told what the person said in the thread ([#271](https://github.com/vymalo/another-agentic-system/issues/271)) ([db42511](https://github.com/vymalo/another-agentic-system/commit/db42511b670ac671c474cc3cd4afe4b75aa2f051))


### Bug Fixes

* **asks:** an ask is never sent without its grant, and an asked agent gets a forms-only catalog ([#270](https://github.com/vymalo/another-agentic-system/issues/270)) ([591fc28](https://github.com/vymalo/another-agentic-system/commit/591fc280fb9b98d28bd743449c9fe2713ddf7533))
* **tiers:** the role cap holds at every send and ask, and an asked agent's shown form ends the ask ([#267](https://github.com/vymalo/another-agentic-system/issues/267)) ([d774cd9](https://github.com/vymalo/another-agentic-system/commit/d774cd9b1ee3a2ab2b35fcf24e6267146df76548))


### Build System

* **adam:** bump adam-rs to 8847c28 (access tiers, Questions v5 forms, asked-coder consent) ([#269](https://github.com/vymalo/another-agentic-system/issues/269)) ([64d230d](https://github.com/vymalo/another-agentic-system/commit/64d230d1bfd42db13a8f737d9adc1522730fec9d))


### Chores

* **adam:** bump adam-rs to ddef35e (an asked coder hears the person only through person.said) ([#272](https://github.com/vymalo/another-agentic-system/issues/272)) ([3f7bda0](https://github.com/vymalo/another-agentic-system/commit/3f7bda098029cecbe5f31e1246210b8bb3065ced))
* **deploy:** bump orchestrator to sha-591fc28 ([cbaf6e1](https://github.com/vymalo/another-agentic-system/commit/cbaf6e14d31c4a6732af9c6b5f5d80db56a15acf))
* **deploy:** bump orchestrator to sha-64d230d ([522b535](https://github.com/vymalo/another-agentic-system/commit/522b5358ae233142f307f7ba11c4d93704eb2c96))
* **deploy:** bump orchestrator to sha-d774cd9 ([cb8483c](https://github.com/vymalo/another-agentic-system/commit/cb8483c32535e906e77d1e0e3d9232e246947a38))
* **deploy:** bump orchestrator to sha-db42511 ([4dbc5d2](https://github.com/vymalo/another-agentic-system/commit/4dbc5d2f71c095e48134936bc612aabcf9dfcfd9))
* **deploy:** bump web to sha-d774cd9 ([a8457e8](https://github.com/vymalo/another-agentic-system/commit/a8457e8a642f4e7953176dd9ac949ff267338b62))

## [0.6.0](https://github.com/vymalo/another-agentic-system/compare/v0.5.0...v0.6.0) (2026-10-17)


### Features

* **chart:** continuous backups of the database with the barman-cloud plugin, off by default ([#151](https://github.com/vymalo/another-agentic-system/issues/151)) ([#264](https://github.com/vymalo/another-agentic-system/issues/264)) ([9e682b2](https://github.com/vymalo/another-agentic-system/commit/9e682b2a2afda10f93a4608bcf165b5fa787373d))
* **orchestrator:** a platform agent's audience decides who may use it (ADR 0045, D8) ([#263](https://github.com/vymalo/another-agentic-system/issues/263)) ([8df44c6](https://github.com/vymalo/another-agentic-system/commit/8df44c6f88f0d9eb47aa7c9f5874a914765c8376))


### Bug Fixes

* **auth-jwt:** never hold the key lock across a fetch; serve a stale copy while refreshing ([#262](https://github.com/vymalo/another-agentic-system/issues/262)) ([da4056d](https://github.com/vymalo/another-agentic-system/commit/da4056db6aea1230fe46b0eb0154e9b861a6b494))
* **auth-jwt:** read every valid Ed25519, RSA and P-256 key; check iss and the user strictly ([#261](https://github.com/vymalo/another-agentic-system/issues/261)) ([b630adf](https://github.com/vymalo/another-agentic-system/commit/b630adff3b9bc91780a6ac05ae5af062a04ad3ff))
* **orchestrator:** lock hyper 1.12.0 and want 0.3.2, and guard the lock against going back ([#258](https://github.com/vymalo/another-agentic-system/issues/258)) ([8af4f74](https://github.com/vymalo/another-agentic-system/commit/8af4f7490b45373a644460fe8882f8f18aa8f927))
* **orchestrator:** lock rustls 0.23.46 for RUSTSEC-2026-0346 to 0349 ([#260](https://github.com/vymalo/another-agentic-system/issues/260)) ([1525e81](https://github.com/vymalo/another-agentic-system/commit/1525e81f3705a40c80b3b6e5adf8b33d73f3e8b3))


### Documentation

* the platform's registry is read by this orchestrator in the platform's CI ([#266](https://github.com/vymalo/another-agentic-system/issues/266)) ([33645d1](https://github.com/vymalo/another-agentic-system/commit/33645d199438507d2696e86012906c6f26874d70))


### Tests

* **chart:** a kind end-to-end backs up the database and restores it ([#151](https://github.com/vymalo/another-agentic-system/issues/151)) ([#265](https://github.com/vymalo/another-agentic-system/issues/265)) ([a2be5e2](https://github.com/vymalo/another-agentic-system/commit/a2be5e28e325e290084a7e572bd24f201d123722))


### Chores

* **deploy:** bump orchestrator to sha-1525e81 ([f367e0f](https://github.com/vymalo/another-agentic-system/commit/f367e0f551917b5803633482947c18c02b0a0624))
* **deploy:** bump orchestrator to sha-8af4f74 ([cec9268](https://github.com/vymalo/another-agentic-system/commit/cec926856b9e08d19b428972c28c8ff97a4f479d))
* **deploy:** bump orchestrator to sha-8df44c6 ([66bea6c](https://github.com/vymalo/another-agentic-system/commit/66bea6cf245e61430373a8df6983f11ae0599f3a))
* **deploy:** bump orchestrator to sha-b630adf ([58cca23](https://github.com/vymalo/another-agentic-system/commit/58cca23e0604b727088112ba6554e9f25b264b35))
* **deploy:** bump web to sha-8df44c6 ([2120423](https://github.com/vymalo/another-agentic-system/commit/2120423325ac12c3bb5f6525af527dd437fbed84))

## [0.5.0](https://github.com/vymalo/another-agentic-system/compare/v0.4.3...v0.5.0) (2026-10-15)


### Features

* **api:** add, list, edit and delete people's own MCP servers (ADR 0046, slice 4b) ([#254](https://github.com/vymalo/another-agentic-system/issues/254)) ([34e5ef8](https://github.com/vymalo/another-agentic-system/commit/34e5ef8cdb127d65a2f98eb272e5446fcf1182ad))
* **api:** authorize a person's own oauth2 MCP server, its callback and client document (ADR 0046, 4c) ([#255](https://github.com/vymalo/another-agentic-system/issues/255)) ([5d967b9](https://github.com/vymalo/another-agentic-system/commit/5d967b9a8922146bd3e3027c80d720ceae6d07b3))
* **credential-broker:** the CredentialBroker with OAuth and the egress guard (ADR 0046, slice 2) ([#251](https://github.com/vymalo/another-agentic-system/issues/251)) ([804b67a](https://github.com/vymalo/another-agentic-system/commit/804b67af7ca0a66abaf7c17d8f073da4c35e5011))
* **deploy:** the public files host of RustFS, a Caddy proxy behind a Traefik Ingress (ADR 0058 A5.2) ([#247](https://github.com/vymalo/another-agentic-system/issues/247)) ([d2ca24e](https://github.com/vymalo/another-agentic-system/commit/d2ca24eeadd19137fe5ddc4433090967e3fa8628))
* downloads by a 302 to a presigned GET, opt-in by artifacts.s3.downloads (ADR 0058 A1) ([#246](https://github.com/vymalo/another-agentic-system/issues/246)) ([1dc6c21](https://github.com/vymalo/another-agentic-system/commit/1dc6c2151afdb3672a40c17db956c37430ba2b56))
* large files uploaded by an agent through a presigned URL, the orchestrator's side (ADR 0058, uploads/v1) ([#245](https://github.com/vymalo/another-agentic-system/issues/245)) ([312ad2a](https://github.com/vymalo/another-agentic-system/commit/312ad2a05631805b656f022b5aff9fb3b9b0c8ce))
* orchestrator artifacts migrate --from fs --to s3, and the chart Job that runs it (ADR 0058 A5.4) ([#248](https://github.com/vymalo/another-agentic-system/issues/248)) ([2a0cc6e](https://github.com/vymalo/another-agentic-system/commit/2a0cc6e348ac0f3f124fc93335e662618498900f))
* **orchestrator:** people's MCP server definitions, config and wiring (ADR 0046, slice 4a) ([#253](https://github.com/vymalo/another-agentic-system/issues/253)) ([bfafb08](https://github.com/vymalo/another-agentic-system/commit/bfafb08f7cfd7c7b15caa54da9eb44a72322af71))
* **ports:** the ports of a person's MCP servers and their secrets, and the egress guard (ADR 0046, slice 1) ([#250](https://github.com/vymalo/another-agentic-system/issues/250)) ([7ca5e05](https://github.com/vymalo/another-agentic-system/commit/7ca5e0506876336ade847f03d538cb3166348ce8))
* **relay:** attach a person's own MCP server and relay it with a lease per call (ADR 0046, 5a) ([#256](https://github.com/vymalo/another-agentic-system/issues/256)) ([1612f61](https://github.com/vymalo/another-agentic-system/commit/1612f612e7e20e2f5fe696c33b810f73fd2c9fe0))
* **secrets-pg:** the sealed SecretStore in Postgres, its key and rewrap (ADR 0046, slice 3) ([#252](https://github.com/vymalo/another-agentic-system/issues/252)) ([22b6f9b](https://github.com/vymalo/another-agentic-system/commit/22b6f9b695a704b5e2b32ca382f3f5162dd2c0c3))
* **web:** the owner's thread list (Pinned, Chats, Archived, row menu) and thread deletion ([#242](https://github.com/vymalo/another-agentic-system/issues/242)) ([7f7c596](https://github.com/vymalo/another-agentic-system/commit/7f7c59648ec5718e1fd84a058b9e86c57f2725e3))


### Bug Fixes

* **agui:** a shared reader gets the link's file route, the stream says where the log ends, and the agent's name ([#249](https://github.com/vymalo/another-agentic-system/issues/249)) ([6fbd910](https://github.com/vymalo/another-agentic-system/commit/6fbd910c2ea90c8aba4661cb7a89c7a4c29d2906))


### Tests

* **dev:** an agent calls a person's own MCP server through the relay (ADR 0046, 5b) ([#257](https://github.com/vymalo/another-agentic-system/issues/257)) ([3e0bb1e](https://github.com/vymalo/another-agentic-system/commit/3e0bb1e92990eeb74922b4797edd4d6c997c6cb3))
* **dev:** share-e2e.sh through the real edge, the dev carve-outs, and the chart's routes that skip sign-in ([#244](https://github.com/vymalo/another-agentic-system/issues/244)) ([0f50cd5](https://github.com/vymalo/another-agentic-system/commit/0f50cd5c987bb98401ddce21da9874a0dcdc6b18))


### Chores

* **deploy:** bump orchestrator to sha-1612f61 ([426e633](https://github.com/vymalo/another-agentic-system/commit/426e6335104dd960efac724880af6ff836ff2e85))
* **deploy:** bump orchestrator to sha-1dc6c21 ([91c3b1a](https://github.com/vymalo/another-agentic-system/commit/91c3b1abaee230eb0f0a113a8aaf62d948d6f88e))
* **deploy:** bump orchestrator to sha-22b6f9b ([2dd2614](https://github.com/vymalo/another-agentic-system/commit/2dd2614233438a6617622c0a5484d98369e796e6))
* **deploy:** bump orchestrator to sha-2a0cc6e ([9ba9211](https://github.com/vymalo/another-agentic-system/commit/9ba921186366d4079aefa297df150e38ee0b399f))
* **deploy:** bump orchestrator to sha-312ad2a ([6171bf0](https://github.com/vymalo/another-agentic-system/commit/6171bf082281cc5a73ae38ee024353069dee79f5))
* **deploy:** bump orchestrator to sha-34e5ef8 ([3e54d8c](https://github.com/vymalo/another-agentic-system/commit/3e54d8c8419659d87616753fdf510ac3863b970a))
* **deploy:** bump orchestrator to sha-5d967b9 ([ea46173](https://github.com/vymalo/another-agentic-system/commit/ea4617332682f593df5a2acb0b71f9b3e1a6b904))
* **deploy:** bump orchestrator to sha-6fbd910 ([fc6d29c](https://github.com/vymalo/another-agentic-system/commit/fc6d29cf5e743401b639a8b5ee5ca77a36c10f1a))
* **deploy:** bump orchestrator to sha-7ca5e05 ([40ebc2b](https://github.com/vymalo/another-agentic-system/commit/40ebc2b1bf9ea9f7dc3a8291bde28378a4ae8ad0))
* **deploy:** bump orchestrator to sha-804b67a ([2189f37](https://github.com/vymalo/another-agentic-system/commit/2189f37325966cf059669d9aeb9d0a5f0ca51d35))
* **deploy:** bump orchestrator to sha-bfafb08 ([dc4d87f](https://github.com/vymalo/another-agentic-system/commit/dc4d87f836d630e156eb8768da79a74b483dc9d4))
* **deploy:** bump orchestrator to sha-d2ca24e ([6cd8633](https://github.com/vymalo/another-agentic-system/commit/6cd863315df6f4244dd59748bf847b5b9a823957))
* **deploy:** bump web to sha-1612f61 ([1398bc6](https://github.com/vymalo/another-agentic-system/commit/1398bc65a47934c6f83d3842d7d5339cd99f802e))
* **deploy:** bump web to sha-1dc6c21 ([1bd16ad](https://github.com/vymalo/another-agentic-system/commit/1bd16ad582bb7e44daf982a425395c149ee0f85d))
* **deploy:** bump web to sha-34e5ef8 ([0ef5554](https://github.com/vymalo/another-agentic-system/commit/0ef5554850dc0edd41cec6f1a6a2afc7d690f252))
* **deploy:** bump web to sha-5d967b9 ([ab749ea](https://github.com/vymalo/another-agentic-system/commit/ab749ea27ec6ba2c275531b27a46b4e2e5d7ecbc))
* **deploy:** bump web to sha-6fbd910 ([b074d58](https://github.com/vymalo/another-agentic-system/commit/b074d58784bdb69dbd7a785a850b1f17006dab65))
* **deploy:** bump web to sha-7f7c596 ([3e0974a](https://github.com/vymalo/another-agentic-system/commit/3e0974a1e1888261089ce28be8837f905626d8f6))
* **deploy:** bump web to sha-bfafb08 ([25f598f](https://github.com/vymalo/another-agentic-system/commit/25f598fd069b8d90e86ad6939c619b5b525a9512))

## [0.4.3](https://github.com/vymalo/another-agentic-system/compare/v0.4.2...v0.4.3) (2026-10-12)


### Bug Fixes

* **release:** sign and verify Apple app bundles before delivery ([#241](https://github.com/vymalo/another-agentic-system/issues/241)) ([4c6406b](https://github.com/vymalo/another-agentic-system/commit/4c6406b0f4f964b26f548a22d970902d953b68ad))


### Chores

* **deploy:** bump web to sha-d26dc86 ([e2bc9b0](https://github.com/vymalo/another-agentic-system/commit/e2bc9b0befeebfff475dd0d6309e23cad47359ad))
* disable mobile app links in values.yaml ([0e486f8](https://github.com/vymalo/another-agentic-system/commit/0e486f853612fe96b1ab9e0b20a497822ea9ede1))

## [0.4.2](https://github.com/vymalo/another-agentic-system/compare/v0.4.1...v0.4.2) (2026-10-11)


### Bug Fixes

* **release:** verify installers and make tap upgrades idempotent ([#238](https://github.com/vymalo/another-agentic-system/issues/238)) ([d26dc86](https://github.com/vymalo/another-agentic-system/commit/d26dc86300c4c83635795d3158b2a0b2e9b14aa9))

## [0.4.1](https://github.com/vymalo/another-agentic-system/compare/v0.4.0...v0.4.1) (2026-10-11)


### Bug Fixes

* **release:** install Homebrew smoke assets from tap ([#236](https://github.com/vymalo/another-agentic-system/issues/236)) ([38de368](https://github.com/vymalo/another-agentic-system/commit/38de368c8408e14d8ce04d07ff6f683d00455d42))

## [0.4.0](https://github.com/vymalo/another-agentic-system/compare/v0.3.0...v0.4.0) (2026-10-11)


### Features

* **release:** distribute Linux arm64 desktop app ([#233](https://github.com/vymalo/another-agentic-system/issues/233)) ([89faa3c](https://github.com/vymalo/another-agentic-system/commit/89faa3cc0379472cd2ce3079f990e4584d0de0aa))


### Bug Fixes

* **release:** preserve Linux bundle asset paths ([#235](https://github.com/vymalo/another-agentic-system/issues/235)) ([40035c2](https://github.com/vymalo/another-agentic-system/commit/40035c2ba17bb9ac2c5f330f5a3cf9f2ea98ae90))


### Chores

* **deploy:** bump orchestrator to sha-8746765 ([bfc9f46](https://github.com/vymalo/another-agentic-system/commit/bfc9f46609afc9ac90efc46dec79760cc76e6071))
* **deploy:** bump web to sha-8746765 ([ae2f8e9](https://github.com/vymalo/another-agentic-system/commit/ae2f8e9005caa2f35307f800d9302416de4d21ee))

## [0.3.0](https://github.com/vymalo/another-agentic-system/compare/v0.2.0...v0.3.0) (2026-10-11)


### Features

* access tiers per message (access-tier/v1), orchestrator and web ([#228](https://github.com/vymalo/another-agentic-system/issues/228)) ([8746765](https://github.com/vymalo/another-agentic-system/commit/87467651668812af3dbadbab91f6a36771db8b0f))


### Bug Fixes

* **release:** use macOS 26 desktop runners ([#232](https://github.com/vymalo/another-agentic-system/issues/232)) ([1611fcf](https://github.com/vymalo/another-agentic-system/commit/1611fcf5a287eb1411d512a750fed4444cec08d7))

## [0.2.0](https://github.com/vymalo/another-agentic-system/compare/v0.1.0...v0.2.0) (2026-10-11)


### Features

* **desktop:** automate desktop and mobile releases ([#227](https://github.com/vymalo/another-agentic-system/issues/227)) ([3c4cc21](https://github.com/vymalo/another-agentic-system/commit/3c4cc21731438efbc1c4104fadeeed3f5c6bd308))
* **web:** A2UI components for code, structure, data and media (UI catalog version 6) ([#221](https://github.com/vymalo/another-agentic-system/issues/221)) ([cf1f4fc](https://github.com/vymalo/another-agentic-system/commit/cf1f4fc37a236a87c9470b062ad6864dc7dd8231))


### Chores

* **deploy:** bump orchestrator to sha-cf1f4fc ([ad07cd3](https://github.com/vymalo/another-agentic-system/commit/ad07cd3e9e45bce54b0a72836cbcc5e2dbbd0015))
* **deploy:** bump web to sha-3c4cc21 ([6810c9c](https://github.com/vymalo/another-agentic-system/commit/6810c9c04322c9232f4ed069981df2a3512c573b))
* **deploy:** bump web to sha-cf1f4fc ([6dca7f2](https://github.com/vymalo/another-agentic-system/commit/6dca7f22e647be6f201ea69d3271e43684756014))
