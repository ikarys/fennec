# Changelog

## [0.11.1](https://github.com/ikarys/fennec/compare/v0.11.0...v0.11.1) (2026-12-14)


### Bug Fixes

* **deps:** update crates and packages with published advisories ([d0f30fd](https://github.com/ikarys/fennec/commit/d0f30fd3a1b94b1d886ed460f460733e7037e330))
* **deps:** update dependencies with published advisories ([f6ac00c](https://github.com/ikarys/fennec/commit/f6ac00ce5a2707ec163dfa5534d4ea2b64a36398))

## [0.11.0](https://github.com/ikarys/fennec/compare/v0.10.1...v0.11.0) (2026-12-14)


### Features

* **mcp:** accept a registered OAuth client for an http server ([81e5a1c](https://github.com/ikarys/fennec/commit/81e5a1ca219db8147c99f15636eabe3543058b59))
* **mcp:** show why an MCP server refused with a 401 ([4d9b0a3](https://github.com/ikarys/fennec/commit/4d9b0a3f93646f49b103daf05360eee2fd52cd1b))
* **mcp:** show why an MCP server refused with a 401 ([7c736e1](https://github.com/ikarys/fennec/commit/7c736e1f2add6959a3d736f6bf58b978dbd3fe5d))

## [0.10.1](https://github.com/ikarys/fennec/compare/v0.10.0...v0.10.1) (2026-12-11)


### Bug Fixes

* **update:** offer no update a development or local build cannot install ([#488](https://github.com/ikarys/fennec/issues/488)) ([d886b53](https://github.com/ikarys/fennec/commit/d886b53acdd5168ccaf478995276566f12ea9a15))

## [0.10.0](https://github.com/ikarys/fennec/compare/v0.9.1...v0.10.0) (2026-12-11)


### Features

* run a ! command as the human from the composer ([#483](https://github.com/ikarys/fennec/issues/483)) ([38bcbfa](https://github.com/ikarys/fennec/commit/38bcbfab62f3b29590c17c6c9c01acf2041585f7))
* **ui:** make the composer's shell mode unmistakable ([#485](https://github.com/ikarys/fennec/issues/485)) ([bb0cc7b](https://github.com/ikarys/fennec/commit/bb0cc7b16705322d0b76f13dc1d63f4aaf857e30))
* work outside a project (host commands on approval, undo for in-place edits) ([#482](https://github.com/ikarys/fennec/issues/482)) ([8b72ec2](https://github.com/ikarys/fennec/commit/8b72ec2bdfbccb861e5669bd8d94f0e91d15ef44))


### Bug Fixes

* **ui:** apply the text size and language on the first render ([#484](https://github.com/ikarys/fennec/issues/484)) ([81569cf](https://github.com/ikarys/fennec/commit/81569cf22017cbf740694ecf48f34e702fdba5fb))

## [0.9.1](https://github.com/ikarys/fennec/compare/v0.9.0...v0.9.1) (2026-11-26)


## [0.9.0](https://github.com/ikarys/fennec/compare/v0.8.0...v0.9.0) (2026-11-19)


### Features

* make plan-build-verify runs cheaper in model calls ([#458](https://github.com/ikarys/fennec/issues/458)) ([8297288](https://github.com/ikarys/fennec/commit/8297288b5b9dd5501baf42cc6cbb822616f0646c))


### Bug Fixes

* address the v0.8.0 user-test report ([#457](https://github.com/ikarys/fennec/issues/457)) ([bc87d64](https://github.com/ikarys/fennec/commit/bc87d64282d0af521feb604c987a7e307cea555f))
* **workflow:** stop the review loop from stalling on the protected tests ([#459](https://github.com/ikarys/fennec/issues/459)) ([6997ddf](https://github.com/ikarys/fennec/commit/6997ddfd2f356bdca23eb14cfc1b4c583fa935fe))

## [0.8.0](https://github.com/ikarys/fennec/compare/v0.7.0...v0.8.0) (2026-11-19)


### Features

* replace the font size segmented control with an 11 to 24 dropdown ([d4e7dc9](https://github.com/ikarys/fennec/commit/d4e7dc9278ce6b9c7ae8e6547b70ecb68f06cc3c))
* **site:** add Open Graph card, canonical URL and sitemap ([#445](https://github.com/ikarys/fennec/issues/445)) ([f2b7fa8](https://github.com/ikarys/fennec/commit/f2b7fa8bbcbfbb1b2285f4d4233c961318aca42c))


### Bug Fixes

* match the sidebar font and enlarge its small icons ([2433781](https://github.com/ikarys/fennec/commit/2433781d839fa9471263c4f48308ada0a73c1d9b))
* open the terminal in the right bar without an error ([87bb184](https://github.com/ikarys/fennec/commit/87bb1848adb5ce8eb3816c908378ba24c25fae3f))
* accept font sizes 11 to 24 in the stored preferences ([da53621](https://github.com/ikarys/fennec/commit/da5362132bb3471117ffa56f8cc30f76a6c3a45f))
* review fixes for the font size, scanner cache and terminal commits ([#444](https://github.com/ikarys/fennec/issues/444)) ([c3bbb7f](https://github.com/ikarys/fennec/commit/c3bbb7f3289debfa1125fb19844d41303b716b9c))
* scale the side rail with the font size ([114fe99](https://github.com/ikarys/fennec/commit/114fe99d527619a563d00df3001e15c38825a94c))
* scale the whole UI with the font size, not just rem elements ([1b7620d](https://github.com/ikarys/fennec/commit/1b7620dcf6d5c89a00897997c505201e2036621a))
* update dropdown colors in model section ([cffcb6f](https://github.com/ikarys/fennec/commit/cffcb6fcb6eee408c890ebbe6f6a8f5d343a61d3))


### Performance

* stop settings saves re-listing providers and re-scanning PATH ([96b804f](https://github.com/ikarys/fennec/commit/96b804fc08be75f279efc9f38b23f190d9f527b9))

## [0.7.0](https://github.com/ikarys/fennec/compare/v0.6.0...v0.7.0) (2026-11-15)


### Features

* **workflow:** add handoff context to agent nodes ([#438](https://github.com/ikarys/fennec/issues/438)) ([688fe05](https://github.com/ikarys/fennec/commit/688fe05919fd4bd8607ac56ac93dcaa91c1bd11b))


### Bug Fixes

* **workflow:** read a verdict the model wrote in bold ([#437](https://github.com/ikarys/fennec/issues/437)) ([1c606a5](https://github.com/ikarys/fennec/commit/1c606a5a8baf87a036b17509ed38eefac14c2a6e))

## [0.6.0](https://github.com/ikarys/fennec/compare/v0.5.1...v0.6.0) (2026-11-15)


### Features

* a lighter fennec with one choice in the composer ([#433](https://github.com/ikarys/fennec/issues/433)) ([b1f92c9](https://github.com/ikarys/fennec/commit/b1f92c97d99e52b50572c91ffcb5bbc6c2881779))
* **composer:** say how much context a mid-session effort or MCP change re-reads ([#424](https://github.com/ikarys/fennec/issues/424)) ([10e1325](https://github.com/ikarys/fennec/commit/10e1325651c5dbce46ec18f218d8b8f908943a8c))
* **servers:** keep dev servers running across a fennec restart ([#419](https://github.com/ikarys/fennec/issues/419)) ([5bfa0aa](https://github.com/ikarys/fennec/commit/5bfa0aa21ffbbc7cdf9f4902c2a851430b21a40d))
* **servers:** read the ports a server really listens on ([#418](https://github.com/ikarys/fennec/issues/418)) ([72d5c2c](https://github.com/ikarys/fennec/commit/72d5c2c14e367f69cdb93f42c180c4a771950994))
* **settings:** redesign the MCP page as an accordion of servers ([#422](https://github.com/ikarys/fennec/issues/422)) ([1c285b8](https://github.com/ikarys/fennec/commit/1c285b85f64ca7fa59bbe63101b1d79bfb7ad366))
* **workflow:** answer the tests gate when every check proves itself ([#432](https://github.com/ikarys/fennec/issues/432)) ([36c052e](https://github.com/ikarys/fennec/commit/36c052e4ade41f0980da3a2b5b0c20b5b7f0a1de))
* **workflow:** review once and let the human pick the fixes ([#429](https://github.com/ikarys/fennec/issues/429)) ([0d17c30](https://github.com/ikarys/fennec/commit/0d17c302b0dae27ee990f75c8310272d6193c420))


### Bug Fixes

* **agents:** cut sandbox friction rounds ([#430](https://github.com/ikarys/fennec/issues/430)) ([f6cb480](https://github.com/ikarys/fennec/commit/f6cb4800641695d505e5f4b102ddacc385304e34))
* **agents:** make criteria checks find the tests written for them ([#431](https://github.com/ikarys/fennec/issues/431)) ([0b073e6](https://github.com/ikarys/fennec/commit/0b073e6bf7bacfc491d169438e3ff059c9bd0ca8))
* **integration:** keep installed dependencies out of agent commits ([#427](https://github.com/ikarys/fennec/issues/427)) ([8231fb0](https://github.com/ikarys/fennec/commit/8231fb04a383e4027cb0173f98d4b9ba3ce07719))
* **perf:** count a question as a finished turn with a real model ([#420](https://github.com/ikarys/fennec/issues/420)) ([02ad3c6](https://github.com/ikarys/fennec/commit/02ad3c62a361fa98e72b5c33ad61cdd2d2c58dd4))
* **settings:** normalize MCP server names and stop the autosave retry loop ([#421](https://github.com/ikarys/fennec/issues/421)) ([73cba99](https://github.com/ikarys/fennec/commit/73cba99ec069672270f1c91d94cb7d608429c890))
* **ui:** enlarge the emblem on the About page ([#426](https://github.com/ikarys/fennec/issues/426)) ([8222dfe](https://github.com/ikarys/fennec/commit/8222dfebca25b6caa09d1c24dff2b8d049fba857))
* **ui:** tool cards and thinking follow the open-by-default settings ([#417](https://github.com/ikarys/fennec/issues/417)) ([1359353](https://github.com/ikarys/fennec/commit/1359353927aa7dc2dda0141993e7c6f07d8463ab))
* **ui:** use the emblem for the installed app's icons ([#425](https://github.com/ikarys/fennec/issues/425)) ([cbc128d](https://github.com/ikarys/fennec/commit/cbc128d2f5e6a35e0f3c6b155e7ffa713c74ed09))

## [0.5.1](https://github.com/ikarys/fennec/compare/v0.5.0...v0.5.1) (2026-11-14)


### Bug Fixes

* **mcp:** follow tools/list pagination and keep non-text content ([#409](https://github.com/ikarys/fennec/issues/409)) ([e98b2c6](https://github.com/ikarys/fennec/commit/e98b2c64f237f73aeca31b34ac51f63e7de7b676))
* **ui:** offer a finished run's work once, in the decision bar ([#410](https://github.com/ikarys/fennec/issues/410)) ([a57f926](https://github.com/ikarys/fennec/commit/a57f9265e531b35b42c09aa46641be279555697a))

## [0.5.0](https://github.com/ikarys/fennec/compare/v0.4.1...v0.5.0) (2026-11-13)


### Features

* **mcp:** offer MCP servers through two frozen meta tools ([#405](https://github.com/ikarys/fennec/issues/405)) ([4c94331](https://github.com/ikarys/fennec/commit/4c943311fe96440d7ecee6c5b24e0ef5798808ba))
* **ui:** use the About emblem as favicon and header logo ([#406](https://github.com/ikarys/fennec/issues/406)) ([9b76f7f](https://github.com/ikarys/fennec/commit/9b76f7f921b4da2be86e0ed9da85c2c8681eb584))


### Bug Fixes

* **agents:** give the builder's result its own place, count a session node's real working time ([#397](https://github.com/ikarys/fennec/issues/397)) ([a4bae15](https://github.com/ikarys/fennec/commit/a4bae153ab4952041f6176823ab2ce161204d81f))
* **gate:** count validated tests in the plan, flag committed artifacts ([#401](https://github.com/ikarys/fennec/issues/401)) ([4c41de3](https://github.com/ikarys/fennec/commit/4c41de3dadd3b6813b815fc03cbc68638050633c))
* **plan:** keep the planning node open while it talks, tighten the plan format ([#396](https://github.com/ikarys/fennec/issues/396)) ([3eee5e5](https://github.com/ikarys/fennec/commit/3eee5e58da63d99529bf7b3e13d398cbe7f9c36e))
* **rules:** enforce absolute Block write rules in the sandbox, Never blocks the exact path ([#393](https://github.com/ikarys/fennec/issues/393)) ([98eeaf3](https://github.com/ikarys/fennec/commit/98eeaf3998336556ad874288d9eecf3e4c4292fa))
* **sandbox:** read the main checkout from a worktree, report failed commits ([#395](https://github.com/ikarys/fennec/issues/395)) ([725d726](https://github.com/ikarys/fennec/commit/725d726f22a39262e3b143aa6457db49a44eebbb))
* **ui:** name the controls and the actions the blind tests stumbled on ([#399](https://github.com/ikarys/fennec/issues/399)) ([fea0a4d](https://github.com/ikarys/fennec/commit/fea0a4dde8ad492f863095d99479908cf7fbfbd4))
* **ui:** run a workflow from its editor, show a labelled Enable on plugins ([#402](https://github.com/ikarys/fennec/issues/402)) ([06a1dd7](https://github.com/ikarys/fennec/commit/06a1dd7895d0bae57f5940ea3bc408be07dcfa3f))
* **ui:** say where recorded decisions live on the Decisions page ([#400](https://github.com/ikarys/fennec/issues/400)) ([23f0b12](https://github.com/ikarys/fennec/commit/23f0b1255aa6e9177e9625bfa68c9aad348ce71a))
* **ui:** show the numbers the run really has ([#398](https://github.com/ikarys/fennec/issues/398)) ([fd5c30d](https://github.com/ikarys/fennec/commit/fd5c30d1351e6ee934e7f3ffd510907787841966))
* **waiver:** a granted waiver overrides the matching path rule ([#394](https://github.com/ikarys/fennec/issues/394)) ([986c0c5](https://github.com/ikarys/fennec/commit/986c0c5b1629d86db828b5ce887907ed9d070e77))
* **workflow:** a message after a finished run is a plain turn ([#404](https://github.com/ikarys/fennec/issues/404)) ([3a107ae](https://github.com/ikarys/fennec/commit/3a107ae99e05f890f2d1c02c99dbfe5d7515659d))

## [0.4.1](https://github.com/ikarys/fennec/compare/v0.4.0...v0.4.1) (2026-11-12)


### Bug Fixes

* question mode keeps its workflow and reads HTTP MCP tools declared read-only ([#390](https://github.com/ikarys/fennec/issues/390)) ([cc53c6c](https://github.com/ikarys/fennec/commit/cc53c6c63f1c2e07e35f404e4637b77c5c27270a))

## [0.4.0](https://github.com/ikarys/fennec/compare/v0.3.0...v0.4.0) (2026-11-12)


### Features

* **night:** answer workflow gates, halt risky tasks, detail the report ([#385](https://github.com/ikarys/fennec/issues/385)) ([0cafb6a](https://github.com/ikarys/fennec/commit/0cafb6a5e4e96148f55747ec28031625a26ea925))


### Bug Fixes

* **workflow:** let a fresh step's question be answered in its child ([#386](https://github.com/ikarys/fennec/issues/386)) ([f35eae0](https://github.com/ikarys/fennec/commit/f35eae0560cd6d662fcce8e2e2da6e78d99aa690))

## [0.3.0](https://github.com/ikarys/fennec/compare/v0.2.3...v0.3.0) (2026-11-12)


### ⚠ BREAKING CHANGES

* settings sub-pages, framed pages, split tabs and clearer plan/report cards ([#319](https://github.com/ikarys/fennec/issues/319))

### Features

* a click on a run step scrolls the thread to it ([#304](https://github.com/ikarys/fennec/issues/304)) ([46c009a](https://github.com/ikarys/fennec/commit/46c009a6b72c99b732b0b57d52499840dc7fc81b))
* a decision bar above the composer for the pending plan ([#287](https://github.com/ikarys/fennec/issues/287)) ([3932e92](https://github.com/ikarys/fennec/commit/3932e92d8e2ae2049da9d7a2b1622878e1af7806))
* a file explorer on the project page, linked from the report card and the right panel ([#320](https://github.com/ikarys/fennec/issues/320)) ([32bef09](https://github.com/ikarys/fennec/commit/32bef091e3a73aef0781d332ce6d48acaeac2e76))
* a short sound when something new needs the human ([#332](https://github.com/ikarys/fennec/issues/332)) ([b95d86d](https://github.com/ikarys/fennec/commit/b95d86db9cb337d72e8568d597d5ed7370948b49))
* add header tab to file editor ([225b7e2](https://github.com/ikarys/fennec/commit/225b7e29ef526e4ed3c8d946a24f25b5ab6a116e))
* add header tab to file editor; enlarge the About emblem ([392c025](https://github.com/ikarys/fennec/commit/392c02569371df603b8d33a27ddbeb4be63c9d6b))
* **backlog:** add the task sheet and fold its edits ([#359](https://github.com/ikarys/fennec/issues/359)) ([a2a11c4](https://github.com/ikarys/fennec/commit/a2a11c47fe3e62a2b5563f075e0febcce7bbf9d5))
* blocking decisions join the decision bar ([#289](https://github.com/ikarys/fennec/issues/289)) ([d6709b2](https://github.com/ikarys/fennec/commit/d6709b2cf9b002c3a4f704ad1086a58a20ce9e5e))
* choose the IDE the open-in-editor links target ([#293](https://github.com/ikarys/fennec/issues/293)) ([4ae1b41](https://github.com/ikarys/fennec/commit/4ae1b41d2c4861dd27d6bc64d6ddea09610ffd57))
* **cli:** open the server to the network with `fennec remote` ([#379](https://github.com/ikarys/fennec/issues/379)) ([be2723c](https://github.com/ikarys/fennec/commit/be2723c9f7fda920ee022bc8474fd77730b817a9))
* commit new files from the editor's changes panel ([#356](https://github.com/ikarys/fennec/issues/356)) ([a8855bd](https://github.com/ikarys/fennec/commit/a8855bdab9b9bcf3cb42d34c9c83c91253d4a6f8))
* configurable keyboard shortcuts for the main pages and agents ([#333](https://github.com/ikarys/fennec/issues/333)) ([496a897](https://github.com/ikarys/fennec/commit/496a89792c4c0e85c5fb2c62e9eec49180c5f9f3))
* edit a task sheet in a drawer from the board ([#362](https://github.com/ikarys/fennec/issues/362)) ([5c877fa](https://github.com/ikarys/fennec/commit/5c877fa37061c8ad9e5728563e29f137d696c0df))
* editor reads by default, autosaves while editing, resets a file; session files open their diff ([#322](https://github.com/ikarys/fennec/issues/322)) ([252888f](https://github.com/ikarys/fennec/commit/252888fcd04e5d7ec7a5bb8a934285f885b91f01))
* every page opens on the same header, and counts pluralise themselves ([#309](https://github.com/ikarys/fennec/issues/309)) ([906e751](https://github.com/ikarys/fennec/commit/906e751f87dc79c9fa4f9e7ff230aa5419fde127))
* fennec service status and uninstall ([#284](https://github.com/ikarys/fennec/issues/284)) ([6f08a16](https://github.com/ikarys/fennec/commit/6f08a16df869ccc38ea96d0431044e8d5c00b188))
* frame a task with its sheet: plan sections, apply to the sheet, sheet notices ([#361](https://github.com/ikarys/fennec/issues/361)) ([2b4da76](https://github.com/ikarys/fennec/commit/2b4da76cfbfe5ddb557eb26dbc7fb71c8eaa2fe5))
* just perf measures fennec on a scripted session workload ([#329](https://github.com/ikarys/fennec/issues/329)) ([0cf3702](https://github.com/ikarys/fennec/commit/0cf3702906f9528d8dfb66b44b714f9f12c74d24))
* let the human pick how the agents write (agent style) ([#374](https://github.com/ikarys/fennec/issues/374)) ([8c1749c](https://github.com/ikarys/fennec/commit/8c1749c2c4f200a752a51f27fb56d009c30912db))
* make turn into a task the draft's primary action, frame in the menu ([#364](https://github.com/ikarys/fennec/issues/364)) ([c733457](https://github.com/ikarys/fennec/commit/c733457c2fe16114eee644f2299016b2d6f9dea4))
* open a terminal and the IDE from the project and editor pages ([#357](https://github.com/ikarys/fennec/issues/357)) ([7ddfc24](https://github.com/ikarys/fennec/commit/7ddfc2497e5b2ad383ceca7896e1cd020299b94f))
* pick the reasoning effort per session, among the efforts the model accepts ([#334](https://github.com/ikarys/fennec/issues/334)) ([f39e160](https://github.com/ikarys/fennec/commit/f39e1608ff37f9cc952d314043e8a1db7cc00acb))
* plugins can show fennec's own RAM and CPU in a footer the human toggles ([#308](https://github.com/ikarys/fennec/issues/308)) ([e15daf2](https://github.com/ikarys/fennec/commit/e15daf220c35b823d0c6ff5595a7bcf6a7195a9d))
* plugins get rail tabs of their own ([#297](https://github.com/ikarys/fennec/issues/297)) ([d76d43e](https://github.com/ikarys/fennec/commit/d76d43e85245687a43c43ecf2aef679469dd4bf6))
* Question answers keep their sources folded away ([#283](https://github.com/ikarys/fennec/issues/283)) ([469b660](https://github.com/ikarys/fennec/commit/469b66062f51b953557ce6e3a138b84e311a947d))
* save, ready and suggest a task sheet from the API ([#360](https://github.com/ikarys/fennec/issues/360)) ([7eb301c](https://github.com/ikarys/fennec/commit/7eb301c38999618af282d67652d279351a9ffaf8))
* settings sub-pages, framed pages, split tabs and clearer plan/report cards ([#319](https://github.com/ikarys/fennec/issues/319)) ([08c73ef](https://github.com/ikarys/fennec/commit/08c73ef5c88def818862619319c375b6b76f898e))
* the "New idea" button shows on every Tasks sub-tab ([#285](https://github.com/ikarys/fennec/issues/285)) ([0984ebd](https://github.com/ikarys/fennec/commit/0984ebdba27a2b3ddec7086919caf09cde01611d))
* the agent's proposals join the decision bar ([#291](https://github.com/ikarys/fennec/issues/291)) ([e6f2bb0](https://github.com/ikarys/fennec/commit/e6f2bb00cd85d8d6a499b24d287c66aae22c9d5f))
* the changes page greets an empty diff with a state, not a blank header ([#312](https://github.com/ikarys/fennec/issues/312)) ([dd95571](https://github.com/ikarys/fennec/commit/dd955719a8de3d12377fef2c5da8344dbbb886ba))
* the composer shows the effort a turn will use, not "auto" ([#337](https://github.com/ikarys/fennec/issues/337)) ([6a32d7e](https://github.com/ikarys/fennec/commit/6a32d7e934b54e8cec51f3e82b256b0dbfc591cb))
* the context detail moves into the Session drawer ([#298](https://github.com/ikarys/fennec/issues/298)) ([db6a8fb](https://github.com/ikarys/fennec/commit/db6a8fba1675149196a71a7c4b99c206b1b7b537))
* the context panel becomes a rail of three drawers ([#294](https://github.com/ikarys/fennec/issues/294)) ([968c538](https://github.com/ikarys/fennec/commit/968c5387fb6cbbbb2b149a0c48486b304b0145cc))
* the display tab aligns its settings in two columns and uses switches ([#315](https://github.com/ikarys/fennec/issues/315)) ([cac96a0](https://github.com/ikarys/fennec/commit/cac96a0dc34da1fb01c65c26ddb10115660a5567))
* the drawer sections explain themselves behind an info icon ([#296](https://github.com/ikarys/fennec/issues/296)) ([4cb2ecc](https://github.com/ikarys/fennec/commit/4cb2eccbcaa38a027412fc36140c6ec286619626))
* the editor shows images and gets a tab per project ([#325](https://github.com/ikarys/fennec/issues/325)) ([7f3bd47](https://github.com/ikarys/fennec/commit/7f3bd475e070397a109afdd5bf9a2e7023789790))
* the extensions tab aligns its lists and turns row actions into icons ([#313](https://github.com/ikarys/fennec/issues/313)) ([fa3c04d](https://github.com/ikarys/fennec/commit/fa3c04d89ebc8b337cc917dabc81c4f5d663c3ab))
* the file editor gets its own page, with syntax highlighting and one commit for many files ([#321](https://github.com/ikarys/fennec/issues/321)) ([3b48ce8](https://github.com/ikarys/fennec/commit/3b48ce815b8a71474c5d4d16e54b8c8443fbabd7))
* the header groups its actions and splits into one file per part ([#307](https://github.com/ikarys/fennec/issues/307)) ([bc2f27f](https://github.com/ikarys/fennec/commit/bc2f27fdd95aad56971bf93c273302feeef40370))
* the model probe button reads "Auto config" ([#336](https://github.com/ikarys/fennec/issues/336)) ([6b4820e](https://github.com/ikarys/fennec/commit/6b4820e635b798ed819742b81b63edb06f688ca1))
* the models tab marks providers with a tile and counts their models in pills ([#314](https://github.com/ikarys/fennec/issues/314)) ([e35e77f](https://github.com/ikarys/fennec/commit/e35e77f69aaaf22603ddffd41f11dbffc98f5bae))
* the plugin rail tabs follow what the active plugins declare ([#302](https://github.com/ikarys/fennec/issues/302)) ([e2bde26](https://github.com/ikarys/fennec/commit/e2bde26102e2cb8cce68d01c20b36ff71d2aa2d0))
* the project page opens on the shared page header ([#316](https://github.com/ikarys/fennec/issues/316)) ([3fad75d](https://github.com/ikarys/fennec/commit/3fad75de3a54d5c4a5ab3e4968fa674f6c062179))
* the run bar becomes a side rail with a run drawer, like the context bar ([#303](https://github.com/ikarys/fennec/issues/303)) ([e757e00](https://github.com/ikarys/fennec/commit/e757e002312ca357d65de605c10385f078d3a28c))
* the session header groups its actions and binds compaction to the context gauge ([#327](https://github.com/ikarys/fennec/issues/327)) ([e715878](https://github.com/ikarys/fennec/commit/e7158780989411c00f7d09279f15058bca37e7f4))
* the tasks page tints its table and colours its counts ([#311](https://github.com/ikarys/fennec/issues/311)) ([9329fce](https://github.com/ikarys/fennec/commit/9329fced8f3b0f262fdd1a112e764d869e31d079))
* the UI shows a connection-lost page when the server goes away ([#330](https://github.com/ikarys/fennec/issues/330)) ([117c84a](https://github.com/ikarys/fennec/commit/117c84ac7011fa043f1b7dc3b931bbc87b810a05))
* the waiting workflow and the retry join the decision bar ([#290](https://github.com/ikarys/fennec/issues/290)) ([99acea3](https://github.com/ikarys/fennec/commit/99acea3ac4997df6101fd3062d3ffe6e25b3473e))
* the workflows page lists its graphs on a tinted card ([#310](https://github.com/ikarys/fennec/issues/310)) ([e03a920](https://github.com/ikarys/fennec/commit/e03a9209431414dd157c3207650b662aa9e9155e))
* **web:** move Try and canvases to the side rail ([#368](https://github.com/ikarys/fennec/issues/368)) ([49227e4](https://github.com/ikarys/fennec/commit/49227e42ee49326e8147c659f0d1a61d0a6328f5))


### Bug Fixes

* a divider separates the brand from the session tabs in the header ([#318](https://github.com/ikarys/fennec/issues/318)) ([5b9a75c](https://github.com/ikarys/fennec/commit/5b9a75c6ac0a3475a08ebcd245136d65fca84c6b))
* a plan proposed inside a run never waits in the decision bar ([#292](https://github.com/ikarys/fennec/issues/292)) ([a4d7817](https://github.com/ikarys/fennec/commit/a4d7817d44ecd91c094fd24abc26b0ba64c5b893))
* a session's modified files open where they can be read, not an empty diff ([#323](https://github.com/ikarys/fennec/issues/323)) ([3308517](https://github.com/ikarys/fennec/commit/33085175cad5d05cfed2d332c5f3851bf41d6d20))
* make the model's answers easier to read ([#282](https://github.com/ikarys/fennec/issues/282)) ([20a587f](https://github.com/ikarys/fennec/commit/20a587f53ff759d3e9696eec1bdb01ec577c5099))
* remote access always needs a password, and the sandbox CSP is tested ([#342](https://github.com/ikarys/fennec/issues/342)) ([17c1a9b](https://github.com/ikarys/fennec/commit/17c1a9b4b71798a94b3326d4daddf22199fbd60b))
* serve the criteria bar's percentage from the server ([#351](https://github.com/ikarys/fennec/issues/351)) ([a2d70f7](https://github.com/ikarys/fennec/commit/a2d70f71cffe1b1d15f4ce5b0072d1cc6b221134))
* start readied tasks without a session and rework the docs for 0.3.0 ([#380](https://github.com/ikarys/fennec/issues/380)) ([ea5b504](https://github.com/ikarys/fennec/commit/ea5b5047d233d02fc0ec97b18656ae99ab8cd292))
* the connection-lost page shows its fennec once the server is gone ([#331](https://github.com/ikarys/fennec/issues/331)) ([374d148](https://github.com/ikarys/fennec/commit/374d148c6b9d39ade8d7f0f6cc1225712cf49527))
* the context rail is pinned by default ([#306](https://github.com/ikarys/fennec/issues/306)) ([03129ee](https://github.com/ikarys/fennec/commit/03129ee73179b260adc63e87550713425d1f2d5e))
* the Contributions tab leaves out branches already squashed in ([#286](https://github.com/ikarys/fennec/issues/286)) ([cf26582](https://github.com/ikarys/fennec/commit/cf265821fcc5ee24b2f99df769ad9a1d408502da))
* the copy button follows the answer's stats line ([#300](https://github.com/ikarys/fennec/issues/300)) ([5d6ea28](https://github.com/ikarys/fennec/commit/5d6ea283cf8a5160d7b37e32fb70889b25e9a292))
* the editor colours justfiles as shell ([#324](https://github.com/ikarys/fennec/issues/324)) ([c2c85a4](https://github.com/ikarys/fennec/commit/c2c85a4bd507f7c3c9c971410ce9d76fd8679f07))
* the footer shows itself when a plugin places a block, the version is back by the brand ([#317](https://github.com/ikarys/fennec/issues/317)) ([a097f82](https://github.com/ikarys/fennec/commit/a097f82dd23152bbb6d0aaf476c38e4c435db1e2))
* the model's answers take the thread column's full width ([#301](https://github.com/ikarys/fennec/issues/301)) ([832f26c](https://github.com/ikarys/fennec/commit/832f26c13fd1de3d4c13c4961fa2f7ae8eecde2a))
* the run rail drops its step dots ([#305](https://github.com/ikarys/fennec/issues/305)) ([10a266c](https://github.com/ikarys/fennec/commit/10a266c78f723defc88133992c69c7a4f845d931))
* the server never takes a sandboxed command for the human ([#340](https://github.com/ikarys/fennec/issues/340)) ([5d828ce](https://github.com/ikarys/fennec/commit/5d828ce81c1cf92b1f31d3496e75a8a057955657))
* the servers' terminal joins the toolbar above the list ([#295](https://github.com/ikarys/fennec/issues/295)) ([2dbc933](https://github.com/ikarys/fennec/commit/2dbc933367f444a1fbb8f08eedcfd7e8ceab4184))
* the thread's scrollbar sits beside its column ([#299](https://github.com/ikarys/fennec/issues/299)) ([221ff8c](https://github.com/ikarys/fennec/commit/221ff8cf64e437702032a0a3c2edfb319f9174e4))
* **web:** fold a report row's explanation by default ([#367](https://github.com/ikarys/fennec/issues/367)) ([bdcf40b](https://github.com/ikarys/fennec/commit/bdcf40b26909f6c14af6dc80c7802804c99e9500))
* **web:** give the server editor labels, a header and Enter to save ([#369](https://github.com/ikarys/fennec/issues/369)) ([4f9ac3b](https://github.com/ikarys/fennec/commit/4f9ac3b41fc5a87bbce46a542b2d587b6d2af056))
* **web:** let a chat switch agents like any session ([#366](https://github.com/ikarys/fennec/issues/366)) ([70d8f63](https://github.com/ikarys/fennec/commit/70d8f6374ae1444464626cd992b7e6f604ed263b))
* **web:** make notice sounds audible and playable from settings ([6dad5c6](https://github.com/ikarys/fennec/commit/6dad5c6ebe373ae685d3c2b64bbbdc85c8671d6c))
* **web:** make notice sounds audible and playable from settings ([#371](https://github.com/ikarys/fennec/issues/371)) ([601345a](https://github.com/ikarys/fennec/commit/601345ad004cbdfd816fa53ca8a4dc866d09a077))
* **web:** offer to resolve a conflict from the integration dialog ([#370](https://github.com/ikarys/fennec/issues/370)) ([2fa10b2](https://github.com/ikarys/fennec/commit/2fa10b298c579d8f942d4fbf6d88913682742672))
* **web:** show a turn-into-task button on a board row ([#363](https://github.com/ikarys/fennec/issues/363)) ([504e9b4](https://github.com/ikarys/fennec/commit/504e9b4b2a029985e57c4f3a20a3f5d8878ca4f5))
* **web:** spin the suggest button while the model writes ([#365](https://github.com/ikarys/fennec/issues/365)) ([83ced18](https://github.com/ikarys/fennec/commit/83ced18ebaa58ba5e5823594b69de42565477254))
* **workflow:** keep the run going after an approval inside an agent node ([#373](https://github.com/ikarys/fennec/issues/373)) ([6911dbc](https://github.com/ikarys/fennec/commit/6911dbc97fa6562a8b2bf909466c2cee5dfa742c))


### Performance

* faster pages, a lighter insight query, a state pill and compact token tooltips ([#328](https://github.com/ikarys/fennec/issues/328)) ([3f4c385](https://github.com/ikarys/fennec/commit/3f4c385d0f9184b6ff82ea80a771502008ed870c))
* the home page shows its last figures at once instead of flashing "Loading" ([9a793c6](https://github.com/ikarys/fennec/commit/9a793c6f3d4253974223e944aede5df35c411633))
* the home page shows its last figures at once instead of flashing Loading ([#326](https://github.com/ikarys/fennec/issues/326)) ([9a793c6](https://github.com/ikarys/fennec/commit/9a793c6f3d4253974223e944aede5df35c411633))


### Reverts

* split [#371](https://github.com/ikarys/fennec/issues/371) back into its two changes ([6d0a7dd](https://github.com/ikarys/fennec/commit/6d0a7dd29d2f56d364e01e1ea507414bcb0d6a67))
* split [#371](https://github.com/ikarys/fennec/issues/371) back into its two changes ([496be5e](https://github.com/ikarys/fennec/commit/496be5e6079af44ea76e454a453af3ef0e3e8096))

## [0.2.3](https://github.com/ikarys/fennec/compare/v0.2.2...v0.2.3) (2026-11-09)


### Features

* add fennec service commands ([#279](https://github.com/ikarys/fennec/issues/279)) ([d6b6f00](https://github.com/ikarys/fennec/commit/d6b6f00fe65a0b619114efb9e949dadea3f0a4bf))

## [0.2.2](https://github.com/ikarys/fennec/compare/v0.2.1...v0.2.2) (2026-11-09)


### Bug Fixes

* default to a provider's model when none is selected ([#276](https://github.com/ikarys/fennec/issues/276)) ([9d3a209](https://github.com/ikarys/fennec/commit/9d3a209d4576641377cef3cea00091ba3acc6a28))

## [0.2.1](https://github.com/ikarys/fennec/compare/v0.2.0...v0.2.1) (2026-11-09)


### Bug Fixes

* bump every workspace crate in the lock file and offer the update in Settings ([#273](https://github.com/ikarys/fennec/issues/273)) ([6d833e7](https://github.com/ikarys/fennec/commit/6d833e724a03176298f0060c249c72db356849bb))

## [0.2.0](https://github.com/ikarys/fennec/compare/v0.1.0...v0.2.0) (2026-11-09)


### Features

* ask for a model at first run instead of assuming a local endpoint ([#270](https://github.com/ikarys/fennec/issues/270)) ([77432c8](https://github.com/ikarys/fennec/commit/77432c80552508b45440a5bb7a2b98d378b39c6d))

## 0.1.0 (2026-11-09)


### Features

* accept the composer's images when starting a workflow ([#2](https://github.com/ikarys/fennec/issues/2)) ([a800580](https://github.com/ikarys/fennec/commit/a800580bcd862e5f647801695cb582fe3cda709b))
* add a learning mode where the human writes the code ([#134](https://github.com/ikarys/fennec/issues/134)) ([042bbbd](https://github.com/ikarys/fennec/commit/042bbbd1acbb7410767901e7b1b5af580ae6095a))
* add a mockup agent that builds HTML mockups ([2e73657](https://github.com/ikarys/fennec/commit/2e73657daddd5ecfb5a2029bbe6c44d12fc90c54))
* add a project dashboard as the project page's first tab ([#31](https://github.com/ikarys/fennec/issues/31)) ([45b54b6](https://github.com/ikarys/fennec/commit/45b54b6a087833ec6ea08c1d12156f9237f8bd75))
* add a project indicators dashboard ([#137](https://github.com/ikarys/fennec/issues/137)) ([f1e7a1c](https://github.com/ikarys/fennec/commit/f1e7a1c77125e9c68af77a6dbebee599cb8daa57))
* add a quick build workflow and skip noop criteria updates ([2d5c56c](https://github.com/ikarys/fennec/commit/2d5c56c75b6f6951cb6ef1183b3bff36d8060703))
* add a settings page for per-model parameters and display defaults ([fd319cc](https://github.com/ikarys/fennec/commit/fd319cc9587572e4f984e9dde0ef98f99c67478a))
* add a test gate before the build in the default workflow ([#138](https://github.com/ikarys/fennec/issues/138)) ([123def4](https://github.com/ikarys/fennec/commit/123def4389f9b08ac935fcc588bebd0f46817e7f))
* add mcp management to fennec ([15d4882](https://github.com/ikarys/fennec/commit/15d48821cae2216c2377446c48b2c224d0a086db))
* add mcp support to fennec ([16adfd5](https://github.com/ikarys/fennec/commit/16adfd5cf20ee1335bf8663be4b3dd99e9cfa29c))
* add models by hand and fold the settings' model lists ([4c68d1a](https://github.com/ikarys/fennec/commit/4c68d1acb2694b7a9e1c4e965f689fb972b0bbf0))
* add reasoning effort, text size and a lazily loaded thread ([e9935bd](https://github.com/ikarys/fennec/commit/e9935bd1444a33baec1e2bdbf6d1a13b4d2b3a03))
* add the Insight page with lost prompt cache ([e14ff19](https://github.com/ikarys/fennec/commit/e14ff198ba3a709b80d352c18429fc4637029a1a))
* add version number to fennec UI ([a91259e](https://github.com/ikarys/fennec/commit/a91259e726d94b04a1522e24bc427108aff187e3))
* affichage de l'analyse en cours ([399715d](https://github.com/ikarys/fennec/commit/399715deae3affb85fdb075b326b33fa1878dfec))
* affichage de l'analyse en cours ([3b68f25](https://github.com/ikarys/fennec/commit/3b68f254368c712b1c7df1f0d7446984a56ecd91))
* agent without project, localhost 404 redirect, new chat button in topbar ([4c87cf9](https://github.com/ikarys/fennec/commit/4c87cf93c065c56ce73953777469f704843faabe))
* agents as files with plan and builder modes, vision and replay ([90bd4ad](https://github.com/ikarys/fennec/commit/90bd4ad5d0ef09f60942e3e458164b65d6a1f098))
* ajouter dashboard Backlog dans Insight Workflows ([bbef184](https://github.com/ikarys/fennec/commit/bbef184991ee3ee344c9f9ec5cc05f4faaf3ba62))
* aligner les checkbox dans les criteria ([e2213f4](https://github.com/ikarys/fennec/commit/e2213f460d9ce04220008ddce3f5a6a6f55da3e9))
* améliorer la UI des tabs ([5c4c9e5](https://github.com/ikarys/fennec/commit/5c4c9e5983ae96654ce2b9e609ac3ba799ea4b08))
* apply the design critique to the UI ([983f002](https://github.com/ikarys/fennec/commit/983f002391654a6f010f95af447aec8f533ae228))
* architecture audit agent whose findings become backlog tasks ([0301931](https://github.com/ikarys/fennec/commit/030193133d5ade74eb939758a04752f9d4e18da7))
* ask a read-only agent a question from the project page ([#42](https://github.com/ikarys/fennec/issues/42)) ([f297f8c](https://github.com/ikarys/fennec/commit/f297f8cdbd1fa94d03071848a92a999564b1b8c9))
* ask the human before a tool call an "ask" rule holds ([#50](https://github.com/ikarys/fennec/issues/50)) ([caf1283](https://github.com/ikarys/fennec/commit/caf1283e38ec198f353765c48769af4a662cfa3f))
* attach files and images to ideas ([146512b](https://github.com/ikarys/fennec/commit/146512b5d9698bcac14355da4bc0949ed54942b4))
* authorize HTTP MCP servers with OAuth ([#174](https://github.com/ikarys/fennec/issues/174)) ([7b2f021](https://github.com/ikarys/fennec/commit/7b2f0212ac0feda61fc67f417eb2dbb3a5b436f3))
* auto-configure a model by probing its endpoint ([aba4d9a](https://github.com/ikarys/fennec/commit/aba4d9a5e41bacaf0b11f8b7d47eb06aadf59612))
* autosave the Settings page, switch an MCP server on or off from its line ([#183](https://github.com/ikarys/fennec/issues/183)) ([931c8ae](https://github.com/ikarys/fennec/commit/931c8aed0a2ef8ad59045ca0914cc8f3da16f90c))
* **backlog:** move the ideas backlog into a crate and serve a board ([5e23901](https://github.com/ikarys/fennec/commit/5e23901e6ece7ff893dfaa31e0149db31770fba4))
* **backlog:** show the cross-project backlog as one row per project ([d3de450](https://github.com/ikarys/fennec/commit/d3de4501204f37d53f346b6c878097fc3e32ba8c))
* **backlog:** show what waits, runs and is queued across projects, with queue controls ([4438905](https://github.com/ikarys/fennec/commit/443890550eab626d962d7eaaf35b7564e303f00d))
* badge sessions awaiting integration on the home page ([dd87adb](https://github.com/ikarys/fennec/commit/dd87adb958ccfbecd629d0f365c1be2813f1f45e))
* bloc « Serveurs » : configurer et lancer les se... ([0035744](https://github.com/ikarys/fennec/commit/003574427541b5eb8e53269632a60c301dc679fa))
* block integrations that silence checks or weaken tests ([7311845](https://github.com/ikarys/fennec/commit/7311845415f6e0aedf4e6f93fa4407c92683fc46))
* block the git commands that push or move a branch with fennec's own rules ([#87](https://github.com/ikarys/fennec/issues/87)) ([9eec612](https://github.com/ikarys/fennec/commit/9eec612b5fd473d349968440f6f77db2a7b478e1))
* bound concurrent model rounds per endpoint and cut a dead stream ([c3a3421](https://github.com/ikarys/fennec/commit/c3a342156b14dbac83d214266bca2edd3dee8c83))
* bouton nouveau chat dans la barre du haut ([cefb929](https://github.com/ikarys/fennec/commit/cefb929c0d8a702eda6838b8a491874413d043b4))
* bring the page icons back to the top bar and name the "+" target ([#80](https://github.com/ikarys/fennec/issues/80)) ([c851cc0](https://github.com/ikarys/fennec/commit/c851cc05c49b1062fe86c123b0036a74989524f0))
* **canvas:** iterate on a versioned document with the agent ([#118](https://github.com/ikarys/fennec/issues/118)) ([46a2be7](https://github.com/ikarys/fennec/commit/46a2be7b355bb183c76b12db07ea56ecafa53384))
* **canvas:** let the agent open and revise a canvas with a tool ([#121](https://github.com/ikarys/fennec/issues/121)) ([cccf810](https://github.com/ikarys/fennec/commit/cccf81096e7b8f74637a1db11360c09e6cf8810e))
* **canvas:** render PDF, Mermaid and JSON documents ([#122](https://github.com/ikarys/fennec/issues/122)) ([a81f8aa](https://github.com/ikarys/fennec/commit/a81f8aae8cd27356e3cc988ef2e160f1455d8c6f))
* cap a project's monthly model spend with a budget ([#136](https://github.com/ikarys/fennec/issues/136)) ([93476cc](https://github.com/ikarys/fennec/commit/93476cc64b8a594e6fbd622e556f67b50f1615e7))
* carry global instructions and AGENTS.md into a new session's prompt ([bbd4ded](https://github.com/ikarys/fennec/commit/bbd4ded2743b26397df32c66b97bd21e20dc92ce))
* check architecture rules in the integration review ([c18f251](https://github.com/ikarys/fennec/commit/c18f251ed71daea4bca8fb3f3e18352f6d624fd4))
* choose a session's model from the composer, with favourites ([eea3df0](https://github.com/ikarys/fennec/commit/eea3df0df7cff31a5f563d142d3ef17e54b8c028))
* clarify the integration review dialog and the agent workspace ([#73](https://github.com/ikarys/fennec/issues/73)) ([0834cb1](https://github.com/ikarys/fennec/commit/0834cb17a52b851a64338a899fb6404350494a0d))
* compact the context automatically and on demand ([35a25a7](https://github.com/ikarys/fennec/commit/35a25a78bbd956d3a9da93f1813b132c4fcfaaed))
* compare the produced architecture with the human's module rules ([#52](https://github.com/ikarys/fennec/issues/52)) ([01e4059](https://github.com/ikarys/fennec/commit/01e4059baf9db5c3750b3965d88152c52d8f29d4))
* complete an idea by hand; restart a halted or failed one ([ef40edd](https://github.com/ikarys/fennec/commit/ef40eddb91c8d0a7f1377f6af84d730b430238ce))
* compute the context gauge and the live speed on the server ([69f1616](https://github.com/ikarys/fennec/commit/69f1616ed066c51a775015366dd9cd5b59670f41))
* count Qwen, Mistral, Llama, DeepSeek and Grok commits as AI-written ([#212](https://github.com/ikarys/fennec/issues/212)) ([2322de0](https://github.com/ikarys/fennec/commit/2322de072f547ae00a729c160ef9edfcffcbe872))
* create new project in Accueil ([8265965](https://github.com/ikarys/fennec/commit/8265965ad4447241d3263178bf61395c5c8ab3e3))
* custom workflows with a node-graph editor ([468a239](https://github.com/ikarys/fennec/commit/468a2399ce71e22059a787d23c2611cfa59b6a49))
* delegate a read-only task to an agent in a child session ([#235](https://github.com/ikarys/fennec/issues/235)) ([0213ea2](https://github.com/ikarys/fennec/commit/0213ea22b2b583bb9e15afb0c2a074223c9ed627))
* delete a project, its source folder on request ([#51](https://github.com/ikarys/fennec/issues/51)) ([95ec61b](https://github.com/ikarys/fennec/commit/95ec61bf2037d2b0a16f349de4f917cfac08618a))
* delete sessions, pause a running workflow, filter the thread ([1d547ef](https://github.com/ikarys/fennec/commit/1d547ef8d7ffad1bb096b97842d31ce8f2f0ec53))
* draw the context composition in a popover ([77d1d81](https://github.com/ikarys/fennec/commit/77d1d816e4e4dd896b28fa2aa1f78ce0143bac5a))
* draw the run rail as a vertical stepper; tell interrupted, upcoming and ending steps apart ([#7](https://github.com/ikarys/fennec/issues/7)) ([d0725d6](https://github.com/ikarys/fennec/commit/d0725d64945aeb482d5a485196f58b0360c559ff))
* drop the file list from the integration dialog ([#171](https://github.com/ikarys/fennec/issues/171)) ([9d9c94b](https://github.com/ikarys/fennec/commit/9d9c94b7d37c49b0fcad590b4b81f73fc5d7190a))
* edit an idea's text ([#25](https://github.com/ikarys/fennec/issues/25)) ([bd88a9a](https://github.com/ikarys/fennec/commit/bd88a9ac19a21efe00e006e94755e74a64e2254c))
* end a run waiting on the human when its work is discarded ([3b7a6a7](https://github.com/ikarys/fennec/commit/3b7a6a7cac70c81c1ddd5768bcd8e53df8a2e784))
* end the run timeline with its last node pass ([#170](https://github.com/ikarys/fennec/issues/170)) ([73f8ae6](https://github.com/ikarys/fennec/commit/73f8ae62a2227d6fb2a359898f6237b523d711f1))
* estimated cost in Insight at a reference tariff ([a004222](https://github.com/ikarys/fennec/commit/a004222f856a188aed386da65e94db886b18dc15))
* estimated cost in the session's tokens panel ([0c531bb](https://github.com/ikarys/fennec/commit/0c531bb8a70e04ec037e4a1e09bb5fb609991ce5))
* extract turn wiring into shared builder ([9ee9cba](https://github.com/ikarys/fennec/commit/9ee9cbad7fb28b5d1a043d62d2b06e60352412fa))
* fermer onglet par clic molette ([cd7b9e3](https://github.com/ikarys/fennec/commit/cd7b9e3c224e2583fc5f55b703da9dce8852eaf5))
* fetch web pages into a cache the model reads by parts ([#11](https://github.com/ikarys/fennec/issues/11)) ([1f6eded](https://github.com/ikarys/fennec/commit/1f6ededb9054a9c1f9ffba3c6da9830cfd7bdeaa))
* flag always-on skills a started session lacks ([9074c53](https://github.com/ikarys/fennec/commit/9074c53915160150ef100bf2f322d60080b3acf4))
* flag criteria whose check only proves the code exists ([#207](https://github.com/ikarys/fennec/issues/207)) ([28a4fc5](https://github.com/ikarys/fennec/commit/28a4fc5db13bd4a7b33a9d4cf416232b13683a5c))
* flag the files a branch changed outside the approved plan ([#132](https://github.com/ikarys/fennec/issues/132)) ([aad8cbf](https://github.com/ikarys/fennec/commit/aad8cbf14ebcd2c9ab6d09e494575ef1475fe545))
* fold each MCP server card by default to a one-line summary ([#182](https://github.com/ikarys/fennec/issues/182)) ([43f298b](https://github.com/ikarys/fennec/commit/43f298bc10235e1a3283549818ce61a7f1761dc9))
* fold fennec's default agents on the Settings page ([#156](https://github.com/ikarys/fennec/issues/156)) ([57d94b9](https://github.com/ikarys/fennec/commit/57d94b9cbb7288ae8373a5c69aef88a08c262585))
* fold risk zones by module and add a "Remédier" button ([#67](https://github.com/ikarys/fennec/issues/67)) ([626b76b](https://github.com/ikarys/fennec/commit/626b76ba72c0811bdaf61c74fdc1d9302a610eb1))
* fold the MCP tool list by default, store tool switches at once, tokens in k ([#181](https://github.com/ikarys/fennec/issues/181)) ([8e2fe58](https://github.com/ikarys/fennec/commit/8e2fe58a741da58ca5d00a61a2df9ce13936f9f3))
* fold the report's changed files and keep small tiles on one line ([#167](https://github.com/ikarys/fennec/issues/167)) ([91a00e4](https://github.com/ikarys/fennec/commit/91a00e4b4b84727440d8d4e57167afdb41e5bcd0))
* frame plan and builder with a working method ([#10](https://github.com/ikarys/fennec/issues/10)) ([c24daad](https://github.com/ikarys/fennec/commit/c24daad3157a0813967b5a22b38475b4b812f642))
* freeze the tool definitions with the system prompt ([933776a](https://github.com/ikarys/fennec/commit/933776ab4ea1a4043c1da43a3cf75b0a967bf492))
* give each agent a default workflow, selected when it is picked ([#153](https://github.com/ikarys/fennec/issues/153)) ([aa81f9a](https://github.com/ikarys/fennec/commit/aa81f9a37ed549b393cd5cdb45497557b651286f))
* give the agent fennec's own system prompt and compaction brief ([#83](https://github.com/ikarys/fennec/issues/83)) ([bb8dd33](https://github.com/ikarys/fennec/commit/bb8dd3356ece622c811830158525ae89f0cf09bc))
* give the fixed pages a tab in the bar ([c9229cb](https://github.com/ikarys/fennec/commit/c9229cb251fa04b1fda4e401e5c3d7214a05ebab))
* give the four themes contrast and an attention state ([#78](https://github.com/ikarys/fennec/issues/78)) ([3a3d6d8](https://github.com/ikarys/fennec/commit/3a3d6d814dac3492e64ec9ac636eb257bc2d86f1))
* give the project and settings pages a never dull look ([#89](https://github.com/ikarys/fennec/issues/89)) ([5107387](https://github.com/ikarys/fennec/commit/510738762d5912cb1cd9111e92392be9ace9fd74))
* give the project page one entry point and name its tasks ([#76](https://github.com/ikarys/fennec/issues/76)) ([b310543](https://github.com/ikarys/fennec/commit/b3105438604c06493ffeb56ae692413e85c65b42))
* give the review agent an ordered checklist and a bar for findings ([14625c2](https://github.com/ikarys/fennec/commit/14625c25d68729885b2fb2845cd16c71c1f8f4d8))
* give the UI a denser, flatter look ([8f9bb50](https://github.com/ikarys/fennec/commit/8f9bb50bb4d133ac2c22df87335e5bb59e67e97e))
* group an MCP server's tools in tabs by declared access, with token costs ([#180](https://github.com/ikarys/fennec/issues/180)) ([f4a63d9](https://github.com/ikarys/fennec/commit/f4a63d9c77b3e4764c4147c96aaa04782384663e))
* group the agent menu by project phase ([#47](https://github.com/ikarys/fennec/issues/47)) ([fd8c2b8](https://github.com/ikarys/fennec/commit/fd8c2b86f8043001a53b4fa0ba2f919323e0be9e))
* group the settings and give the plan card one action ([#79](https://github.com/ikarys/fennec/issues/79)) ([14d8dc2](https://github.com/ikarys/fennec/commit/14d8dc28ebea5ae81a0ffb704c47be923bc1acfb))
* group the slash menu into commands and skills ([#154](https://github.com/ikarys/fennec/issues/154)) ([08a53b2](https://github.com/ikarys/fennec/commit/08a53b250c76abbe0d9ecc58ac667672580b6a9b))
* hold a comprehension dialogue on a branch before integrating it ([#131](https://github.com/ikarys/fennec/issues/131)) ([57031a1](https://github.com/ikarys/fennec/commit/57031a10e7cb0274a8e69659042fa0f0ec9ec734))
* hold a comprehension dialogue on any part of the project ([#133](https://github.com/ikarys/fennec/issues/133)) ([65efdd6](https://github.com/ikarys/fennec/commit/65efdd641048434c8b94be8256e63eba80a85ac0))
* hover overlay for Idées page ([9ed5d24](https://github.com/ikarys/fennec/commit/9ed5d2479a921c47f07642c1ebce25b04d9b41c8))
* **ideas:** rework the Tasks tab into an overview, a decisions tab and the backlog ([cec9f46](https://github.com/ikarys/fennec/commit/cec9f46c48a55968cf6bd3249bb29bc514743b63))
* improve question output format in QuestionCard ([89932e2](https://github.com/ikarys/fennec/commit/89932e28c720dcd503bd51c421a64737021b1eda))
* install and build fennec on macOS, Windows through WSL2 ([#198](https://github.com/ikarys/fennec/issues/198)) ([8dbe40c](https://github.com/ikarys/fennec/commit/8dbe40c86cae3525318f7abd459d9b0271e12628))
* install local release builds with a build number ([#188](https://github.com/ikarys/fennec/issues/188)) ([ac83577](https://github.com/ikarys/fennec/commit/ac83577f9bfb2f1e61db4960ce65032d003c1ad4))
* integrate a session as one commit with the human's message ([#8](https://github.com/ikarys/fennec/issues/8)) ([1c21024](https://github.com/ikarys/fennec/commit/1c21024d8f1c9ecaf07acf7d29938fc6a2798647))
* **integration:** name AI models in Assisted-by trailers, not Co-Authored-By ([#248](https://github.com/ikarys/fennec/issues/248)) ([265a72d](https://github.com/ikarys/fennec/commit/265a72df711610e4c1b329c84344ce0585cf6f49))
* **integration:** run the security scanners in the review gate ([#115](https://github.com/ikarys/fennec/issues/115)) ([8962c47](https://github.com/ikarys/fennec/commit/8962c47d8646d589c47c11d6c1cb29346a43f4cc))
* **integration:** show the security scanners' progress in the dialog ([#116](https://github.com/ikarys/fennec/issues/116)) ([17f8fd5](https://github.com/ikarys/fennec/commit/17f8fd5017e2fcbdfc6d8e358e3c915d349ded29))
* invite to integrate at a run's end, guard the target branch, header context gauge ([#3](https://github.com/ikarys/fennec/issues/3)) ([c8d5edb](https://github.com/ikarys/fennec/commit/c8d5edbc0b7f7931f93675707cc84eb112d45c57))
* keep chosen skills active in every new session ([eb25292](https://github.com/ikarys/fennec/commit/eb25292458825f26b282d824d129632764ba393e))
* keep following the thread as its content grows ([59135cd](https://github.com/ikarys/fennec/commit/59135cd68e90f3bb59e7a0a03e4e9e0e2bff9dda))
* keep one draft per session and refuse fennec's store as a project ([#74](https://github.com/ikarys/fennec/issues/74)) ([93416f5](https://github.com/ikarys/fennec/commit/93416f57c0f293362a9b883deb8332e4e87fd901))
* keep the composer's agent menu to the agents one talks to ([#146](https://github.com/ikarys/fennec/issues/146)) ([605114c](https://github.com/ikarys/fennec/commit/605114c0827faf347ebd819b8adfea9e16ed1ab0))
* keep the local model on one session between its rounds ([#82](https://github.com/ikarys/fennec/issues/82)) ([fea746a](https://github.com/ikarys/fennec/commit/fea746a22b7f48ea6065d426298e98658ea70e8a))
* keep the session's context reachable at every width ([#77](https://github.com/ikarys/fennec/issues/77)) ([77ea7dd](https://github.com/ikarys/fennec/commit/77ea7dda87f8113bc2a61a03d455547f049d67df))
* let a read run without approval when the human wrote its path ([#202](https://github.com/ikarys/fennec/issues/202)) ([0159c16](https://github.com/ikarys/fennec/commit/0159c16082bc08e4ef78e168c140edc3f8a54074))
* let an agent file set its own reasoning effort ([010bbc0](https://github.com/ikarys/fennec/commit/010bbc03f9d6386c48f366050d541c81c9450c84))
* let an agent suggest a new session on another agent ([#48](https://github.com/ikarys/fennec/issues/48)) ([808ed15](https://github.com/ikarys/fennec/commit/808ed15c0e6470f60bb4c4761fb8fc8965a17c2a))
* let the builder submit its report with a submit_report tool ([#161](https://github.com/ikarys/fennec/issues/161)) ([9e08526](https://github.com/ikarys/fennec/commit/9e08526b405e5fd5611426e733a198fd177a6683))
* let the plan agent propose its plan with a propose_plan tool ([#160](https://github.com/ikarys/fennec/issues/160)) ([ffbbf74](https://github.com/ikarys/fennec/commit/ffbbf749dce3e1d3106a03b745123f2ac7514495))
* list a project's ADRs on an Architecture page ([fd623ef](https://github.com/ikarys/fennec/commit/fd623ef420d002d0b51411b6d0b7864d55765130))
* list an MCP server's tools as compact rows ([#176](https://github.com/ikarys/fennec/issues/176)) ([088cf46](https://github.com/ikarys/fennec/commit/088cf4640044177d2c16f040dd6c4fb511fc91ed))
* load skills from .agents/skills with load_skill ([6c5ee88](https://github.com/ikarys/fennec/commit/6c5ee88590bc662ceda1d7f47fb21855b67f70da))
* lockfiles are writable in a session worktree ([2ac7249](https://github.com/ikarys/fennec/commit/2ac7249c3e78793683f67ebafa272d7b5514f50d))
* make agents confirm guesses about outside input instead of inventing it ([#206](https://github.com/ikarys/fennec/issues/206)) ([136bc48](https://github.com/ikarys/fennec/commit/136bc48b29fd64ee11948f3e16bcf4c4c1280061))
* make criteria checks a contract robust to the implementation ([7be3fb5](https://github.com/ikarys/fennec/commit/7be3fb5500bfdfaf18004cf0617e476858b55d3f))
* make fennec installable as an app, with the tile icon ([#195](https://github.com/ikarys/fennec/issues/195)) ([4c053d2](https://github.com/ikarys/fennec/commit/4c053d23c417abf2629725bb0af40c815f9633b8))
* manage the human's agents from the settings page ([64b63a0](https://github.com/ikarys/fennec/commit/64b63a0beeee50a8bdfe5aaa0498abb1e21ee83b))
* map a project's modules on its project page ([bbdc35f](https://github.com/ikarys/fennec/commit/bbdc35f184eeab4e36dc1baaedabcb9923371396))
* mettre récents en haut et replier ([d78f233](https://github.com/ikarys/fennec/commit/d78f233bf5093c482739b9b0a114de63ca6a22e0))
* moderniser la page Insight ([bc459b6](https://github.com/ikarys/fennec/commit/bc459b6aeafb85d3bb0fe38cb625197aa573f513))
* move the session header's project and date to a quieter second line ([#162](https://github.com/ikarys/fennec/issues/162)) ([d6bf848](https://github.com/ikarys/fennec/commit/d6bf848047efde2bf0303d405dbf24074a177f92))
* move theme buttons to Settings ([bddca6c](https://github.com/ikarys/fennec/commit/bddca6c98d12b7c91c60632de37884793d5632c4))
* name the models that wrote the work in the integration commit ([#213](https://github.com/ikarys/fennec/issues/213)) ([7b870d3](https://github.com/ikarys/fennec/commit/7b870d37e6a4cfea2d74f7d68df5501ae89cacb5))
* narrate a branch's change in the review order ([#45](https://github.com/ikarys/fennec/issues/45)) ([f94204a](https://github.com/ikarys/fennec/commit/f94204aa50e7c555a8ff561d439aefcf95daa3f6))
* network settings: remote access and its password from the UI ([#221](https://github.com/ikarys/fennec/issues/221)) ([ba588f6](https://github.com/ikarys/fennec/commit/ba588f63a8ffced746e5725c2a88e42bf0b03c9a))
* never offer an audit finding twice, notify a turn's end anywhere in fennec ([a9d3316](https://github.com/ikarys/fennec/commit/a9d3316e5a6a923f9f8d94607ee99b3abfaf0dcb))
* normalise the UI font sizes on the Tailwind scale ([a6ff0d4](https://github.com/ikarys/fennec/commit/a6ff0d474cf7bafc3273a75026f6127671af1c61))
* offer to remove the agent's worktree when integrating ([1de7e69](https://github.com/ikarys/fennec/commit/1de7e69bab11cd05275dc790fb4c78bc3fa7cefe))
* one Cargo target per project shared by its worktrees ([#59](https://github.com/ikarys/fennec/issues/59)) ([8aa3dbd](https://github.com/ikarys/fennec/commit/8aa3dbd97df4fe76807149a4977c4e9946485315))
* open a session's changes on a page with a colored diff per file ([#172](https://github.com/ikarys/fennec/issues/172)) ([30d053b](https://github.com/ikarys/fennec/commit/30d053bdd0040a7fd2f5c393273a0e78c371d174))
* open the human's repository in the file manager ([#61](https://github.com/ikarys/fennec/issues/61)) ([f707100](https://github.com/ikarys/fennec/commit/f7071009b814fbc569da56fa5bc0b6c4aca6821c))
* open the project in VS Code from the project page ([#37](https://github.com/ikarys/fennec/issues/37)) ([6f84b48](https://github.com/ikarys/fennec/commit/6f84b48818172a31fc1f9b207870409378c6a5d2))
* opt-in remote access behind a password ([#220](https://github.com/ikarys/fennec/issues/220)) ([386cf6b](https://github.com/ikarys/fennec/commit/386cf6b74f0df12c634f1157342f3c205e05e0e9))
* optimize session display on homepage ([05deca9](https://github.com/ikarys/fennec/commit/05deca99cce0df72f727345ce6ba214bbdae2bbf))
* order the "+" menu by recent use and drop its New chat item ([#187](https://github.com/ikarys/fennec/issues/187)) ([c58417a](https://github.com/ikarys/fennec/commit/c58417a9af2cc003b6cec2c0c77f949a40a06838))
* order the integration dialog's files by review risk ([#44](https://github.com/ikarys/fennec/issues/44)) ([e697a36](https://github.com/ikarys/fennec/commit/e697a3600ab7212c67690ec42272e50e00852ef0))
* pause for the human with ask_user and stop cleanly ([437b3aa](https://github.com/ikarys/fennec/commit/437b3aa701d1ef3b5cc223566d2e1486c4366bb4))
* place plugin blocks across the UI, with richer elements and live refresh ([#150](https://github.com/ikarys/fennec/issues/150)) ([ae94261](https://github.com/ikarys/fennec/commit/ae942615c4fc763ef73ec61576a763218d1a09db))
* plan collapsible right sidebar ([3f253bb](https://github.com/ikarys/fennec/commit/3f253bb92aae418aefe41e60eb315772d52cbb67))
* plan: Project pages vertical tabs ([86f8093](https://github.com/ikarys/fennec/commit/86f80935ae4b7a853e9304d58758e0dc1915b1ea))
* **plugins:** add observer plugins that show data blocks ([#112](https://github.com/ikarys/fennec/issues/112)) ([e317411](https://github.com/ikarys/fennec/commit/e31741121808f2d92fcaac63dce9745c1f90997c))
* port findings cliquable dans le rail du workflow ([3024bed](https://github.com/ikarys/fennec/commit/3024bedf44be6d5aa3c44ec672050f3dbaf8036b))
* pre-flight the plan's checks and mount dependencies in worktrees ([24cbf8f](https://github.com/ikarys/fennec/commit/24cbf8fc145146218165644b528c2b31c300d2f9))
* preview HTML code blocks by default; untrack web/node_modules ([#4](https://github.com/ikarys/fennec/issues/4)) ([74175c1](https://github.com/ikarys/fennec/commit/74175c1dca18058534b60ccf5fd0b23c38870f39))
* preview Markdown and HTML, verify and review in the default workflow ([cb49ac8](https://github.com/ikarys/fennec/commit/cb49ac84b3c0bed1404bbbbda334881dfe31812b))
* project page: clickable repo link ([615a33e](https://github.com/ikarys/fennec/commit/615a33e85bbd05246c003ba66a6993eabd231475))
* **project:** analyze the project from its page ([9e6f3a2](https://github.com/ikarys/fennec/commit/9e6f3a2a272743913342c39055274b0dce906c8e))
* **project:** keep an ideas backlog on the project page ([f4fcc0a](https://github.com/ikarys/fennec/commit/f4fcc0a82e47244abaf1c1b90e0642872ed9a676))
* **project:** run the ideas backlog, as a queue or one idea at a time ([de2cf7e](https://github.com/ikarys/fennec/commit/de2cf7e30c4e6d6028d5d65d7ab290b705ee371a))
* **project:** run the ideas queue overnight, with the human away ([c0e0953](https://github.com/ikarys/fennec/commit/c0e09534d9639d2756539cb64cdbb9e0b9942d3b))
* propose an English commit subject in the integration dialog ([#71](https://github.com/ikarys/fennec/issues/71)) ([bc5564a](https://github.com/ikarys/fennec/commit/bc5564a2a529db3fbaa6606bfb5d96572a5829f0))
* protect the tests an integration validates ([a19ba0f](https://github.com/ikarys/fennec/commit/a19ba0fb1f4219d29c154a3550697e29af024d56))
* queue the messages typed while a turn runs ([#55](https://github.com/ikarys/fennec/issues/55)) ([2cdd6c5](https://github.com/ikarys/fennec/commit/2cdd6c595528abb17e4e7b82deebbb105b44074c))
* re-list a provider's models on demand and show what each model resolves to ([420193b](https://github.com/ikarys/fennec/commit/420193b0381ee48136244702db2111097247974a))
* rebuild the timeline of runs finished before node spans existed ([#169](https://github.com/ikarys/fennec/issues/169)) ([47c5da1](https://github.com/ikarys/fennec/commit/47c5da15a69bd2358eab50552cde4656bdd253b1))
* record design decisions with record_decision ([06da78b](https://github.com/ikarys/fennec/commit/06da78b189403bdb487c2736ac685f03116ca650))
* record what each call's prompt was made of in the usage ledger ([d7dddaf](https://github.com/ikarys/fennec/commit/d7dddaf1220aa445f8083856826194c765e3e98f))
* record when each workflow node started ([6b77db4](https://github.com/ikarys/fennec/commit/6b77db413f9ef62a4e9a78e4876b5844fa812193))
* redesign the tasks page (ready cards, new idea dialog) ([#63](https://github.com/ikarys/fennec/issues/63)) ([3e7136c](https://github.com/ikarys/fennec/commit/3e7136ccc18748e1a999bb7d309e79bf9040cc37))
* regroup Settings into Agents & skills and Extensions tabs ([#214](https://github.com/ikarys/fennec/issues/214)) ([4dff325](https://github.com/ikarys/fennec/commit/4dff3259c2d0d5d7c39d207aa2b2d78b1eb7981e))
* relaunch a run after an error, and the idea row (work recovered from a stash) ([14b5028](https://github.com/ikarys/fennec/commit/14b50289f8407f02333b59eadbe2358f8f9c0fed))
* remove done tasks, keep integration after session deletion, show the Cargo cache ([#69](https://github.com/ikarys/fennec/issues/69)) ([1cfc231](https://github.com/ikarys/fennec/commit/1cfc231889d5cbde0ef323d84aaa5e0e0367beda))
* remplacer icône folder et ajouter bouton "Add b... ([38a4d91](https://github.com/ikarys/fennec/commit/38a4d9103df730efcf6d282972d8ff0086f56bd3))
* resolve /compact and /&lt;skill&gt; in messages, with a composer menu ([5cf2249](https://github.com/ikarys/fennec/commit/5cf224949acab28a82d433d4dc14492b1592c610))
* resume Claude session a9fe451c ([066c64a](https://github.com/ikarys/fennec/commit/066c64a34120d6de514d74c5bfe5d4dc1029f5ed))
* retravail UI de la barre ([5ba2404](https://github.com/ikarys/fennec/commit/5ba2404e8090968cefbf26dced6999ad90a51777))
* review incoming contributions through the integration gate ([#141](https://github.com/ikarys/fennec/issues/141)) ([5baa6d8](https://github.com/ikarys/fennec/commit/5baa6d885cd7601bc3585ad019a629f32f939879))
* revue des blocs de la barre de droite ([03d4917](https://github.com/ikarys/fennec/commit/03d4917649d29ccecce1bfd3a0f14e66f81f5789))
* route every token figure through the token-usage ledger ([85cbe0d](https://github.com/ikarys/fennec/commit/85cbe0d60581d3591a102ae47a96d168420e07c4))
* route pages and projects through the palette, lighten the top bar ([#75](https://github.com/ikarys/fennec/issues/75)) ([9dc447f](https://github.com/ikarys/fennec/commit/9dc447ff863bc4a34f78a3ef9504bd9e06ef0bbe))
* rules owned by their own crate, enforced by fennec, edited in Settings ([#49](https://github.com/ikarys/fennec/issues/49)) ([4c81138](https://github.com/ikarys/fennec/commit/4c81138786385c2ce2be22dda168115ca4edd919))
* run a session's workflow in its own git worktree ([0639f16](https://github.com/ikarys/fennec/commit/0639f16c2e7019206ede604d675f05332f1e3d23))
* run models from several providers, with API keys sealed at rest ([a356fbf](https://github.com/ikarys/fennec/commit/a356fbf102d2cacd3613e2d514c35b7de59ac45b))
* sandbox commands on macOS with Seatbelt ([#199](https://github.com/ikarys/fennec/issues/199)) ([53ab068](https://github.com/ikarys/fennec/commit/53ab068d1d0c3adda7db7fcbb973ed9a1faf72bb))
* save the MCP settings when a server is connected or authorized ([#175](https://github.com/ikarys/fennec/issues/175)) ([2b48ca1](https://github.com/ikarys/fennec/commit/2b48ca1e13801e0c108e8fef5d9cd8508fcf6628))
* security audit agent whose findings become backlog tasks ([924ea9a](https://github.com/ikarys/fennec/commit/924ea9a4f3c6c7896e1b5bbfffea2b2e8999c1b1))
* security scanners in Settings, found on PATH, never installed ([a635af4](https://github.com/ikarys/fennec/commit/a635af498afab22962ecb0c7f04630a121a6ad40))
* sensitive zones whose change needs the human's review ([#56](https://github.com/ikarys/fennec/issues/56)) ([3d6eac2](https://github.com/ikarys/fennec/commit/3d6eac2ee073b7dbcb20f195dc3ca4c4f68242b5))
* **servers:** try a session's change in its worktree ([#117](https://github.com/ikarys/fennec/issues/117)) ([1ad22ce](https://github.com/ikarys/fennec/commit/1ad22cefba0fd83865dc3ec132fb670eb1c49277))
* session summary: times & duration ([2501613](https://github.com/ikarys/fennec/commit/2501613bf363b852bfe69c5b8561cd2feadde960))
* session titles name the subject and are unique within a project ([432e398](https://github.com/ikarys/fennec/commit/432e3984621c4899fb03876fb7b75de69ac3b2e4))
* **session:** open a terminal in the session's folder ([2e58649](https://github.com/ikarys/fennec/commit/2e586490930dececbaad82971b7dc610ba86369d))
* **session:** put a plan in the ideas backlog from its card ([5acef89](https://github.com/ikarys/fennec/commit/5acef892465d7c18d613b71e53424cc992ca7f04))
* set each agent group on a card with a tinted header ([#157](https://github.com/ikarys/fennec/issues/157)) ([811bf39](https://github.com/ikarys/fennec/commit/811bf39424c7f31eada669f8bff6ac5b2f7c0c5e))
* set the server's port in settings.yaml or on the Settings page ([#165](https://github.com/ikarys/fennec/issues/165)) ([0c03d56](https://github.com/ikarys/fennec/commit/0c03d56c9160024e19d0fe4b89d7a5e501a93023))
* set the Settings page's lists on cards with a tinted header ([#158](https://github.com/ikarys/fennec/issues/158)) ([3a3ed17](https://github.com/ikarys/fennec/commit/3a3ed17d376d863422e84b1af8f9ca8855ce2b83))
* **settings:** a per-model billed flag decides what counts toward budgets ([#239](https://github.com/ikarys/fennec/issues/239)) ([f86e1c5](https://github.com/ikarys/fennec/commit/f86e1c538277375fa453886eb6a50b970ca9ba56))
* **settings:** allow or forbid delegation, and cap it per turn ([#238](https://github.com/ikarys/fennec/issues/238)) ([be58ffe](https://github.com/ikarys/fennec/commit/be58ffe547e5be118b0725bae068b72af6018cd2))
* **settings:** set the default model from the model list ([5c837db](https://github.com/ikarys/fennec/commit/5c837dbfcaf390833e56509481cca1e17d854865))
* show a first-run checklist on the home page and in fennec doctor ([#201](https://github.com/ikarys/fennec/issues/201)) ([46c3a82](https://github.com/ikarys/fennec/commit/46c3a8229d3ae9e9287a8074fb98083361b05619))
* show a merge conflict and resolve it with the agent ([#23](https://github.com/ikarys/fennec/issues/23)) ([d735d40](https://github.com/ikarys/fennec/commit/d735d40792d4518d09a56780e659034a6a44f175))
* show a merge conflict in the integration preview ([#21](https://github.com/ikarys/fennec/issues/21)) ([1709242](https://github.com/ikarys/fennec/commit/17092423960c1d1f9a1459caec7c81b5435a1246))
* show a run's node passes on a timeline in the time detail ([#168](https://github.com/ikarys/fennec/issues/168)) ([d00f4bb](https://github.com/ikarys/fennec/commit/d00f4bbf996ebc849b0635a92be84135c54147bc))
* show a session's skills in the context panel, loaded and still active ([d29b365](https://github.com/ikarys/fennec/commit/d29b36564d523592946a007f3f615aa2d2622e2b))
* show a turn recap with the speed the human feels ([57ca033](https://github.com/ikarys/fennec/commit/57ca0333b5e107f47d95407010da1763d1074684))
* show lines added and removed per file in the integration review ([b67c3db](https://github.com/ikarys/fennec/commit/b67c3dba0fefacbe08ba72eecc009d51ecc03703))
* show model stats on workflow nodes ([7f063b2](https://github.com/ikarys/fennec/commit/7f063b229f873dd85b7512bda95b8de5a58fc3e4))
* show only what a criteria proposal changes ([#9](https://github.com/ikarys/fennec/issues/9)) ([51f28c3](https://github.com/ikarys/fennec/commit/51f28c3b0d0bb5e46642326b071b8ecbd2c8d3e2))
* show recorded decisions in the integration review ([5fbf719](https://github.com/ikarys/fennec/commit/5fbf71916bd738258733d47add9ca016cc358245))
* show status, attachments and run meta on ready cards ([#64](https://github.com/ikarys/fennec/issues/64)) ([e2962d7](https://github.com/ikarys/fennec/commit/e2962d7c2f1bccb6a4347a8e45bc21eb9c7a777c))
* show the changelog in the app and what is new since the last look ([#205](https://github.com/ikarys/fennec/issues/205)) ([a0f1596](https://github.com/ikarys/fennec/commit/a0f1596a58588c8b99143af3e5507c923df99a20))
* show the context panel as collapsible blocks grouped in pages ([#1](https://github.com/ikarys/fennec/issues/1)) ([0a54f8b](https://github.com/ikarys/fennec/commit/0a54f8ba445bf7c03619de3ab4089e80e5301443))
* show the fennec emblem on the About tab and in the README ([#196](https://github.com/ikarys/fennec/issues/196)) ([31e8165](https://github.com/ikarys/fennec/commit/31e816587ed90927d9b16418f19e30dca03fe906))
* show the project's risk zones on the project page ([#41](https://github.com/ikarys/fennec/issues/41)) ([1a9032e](https://github.com/ikarys/fennec/commit/1a9032eca52b1967642006be3f962c92bd406aad))
* show the version, build, changelog and an update check in Settings' About tab ([#189](https://github.com/ikarys/fennec/issues/189)) ([749899b](https://github.com/ikarys/fennec/commit/749899bd7b3fe62ecc43ae74ad8900ca6ef94074))
* show the worktrees' disk usage and free it on the human's click ([#27](https://github.com/ikarys/fennec/issues/27)) ([9ab021a](https://github.com/ikarys/fennec/commit/9ab021a2391bf22ea682022d660bfd476771fc8e))
* show what needs the human's eye in the top bar ([#17](https://github.com/ikarys/fennec/issues/17)) ([9d937eb](https://github.com/ikarys/fennec/commit/9d937ebc4095ccfbf937cf17855d6e70a28c879f))
* show what the context is made of in the gauge's tooltip ([7b7af45](https://github.com/ikarys/fennec/commit/7b7af4561110a5851434325d8607ed5e59031f4f))
* **site:** a landing page on GitHub Pages ([#246](https://github.com/ikarys/fennec/issues/246)) ([8786e3b](https://github.com/ikarys/fennec/commit/8786e3b274df0374f13a0462f66c059278f9df92))
* split SessionPage god component ([ea29bf6](https://github.com/ikarys/fennec/commit/ea29bf6264c94392ea11897a97a3765255ee0c2f))
* split the settings page into tabs ([3af1a3f](https://github.com/ikarys/fennec/commit/3af1a3f8ccdd3f7dd5e00db19daaa415ed31d2c1))
* split web/src/lib/api.ts by area ([767bb60](https://github.com/ikarys/fennec/commit/767bb60f68f7f683fadeaf10e281f51431291bfd))
* standardize confirmation modals to replace browser dialogs ([a1a2ab4](https://github.com/ikarys/fennec/commit/a1a2ab4c8a18ae16b1a2cdc59f82af93eb0db143))
* standardize project confirmation modals ([353b692](https://github.com/ikarys/fennec/commit/353b69238b50e363c4bd6f36786aebc37b73bf20))
* start a new project with a read-only kickoff agent ([#46](https://github.com/ikarys/fennec/issues/46)) ([6cf121c](https://github.com/ikarys/fennec/commit/6cf121cb75e8e55442381a786355d84ae2e2039c))
* start a session's servers in its worktree, on a free port ([#32](https://github.com/ikarys/fennec/issues/32)) ([de2f84d](https://github.com/ikarys/fennec/commit/de2f84d511a093529151ae0812cb8ef6bd0d2dfa))
* stepper times and verify loop ([651037f](https://github.com/ikarys/fennec/commit/651037fece4d691cc3601cdac57f5f3413b702db))
* surface uncommitted changes that block an integration in the review gate ([4d86bc2](https://github.com/ikarys/fennec/commit/4d86bc242d931c44040b80d060b0ff402e668539))
* switch MCP servers in the composer with a Switch and show their tools' cost ([#184](https://github.com/ikarys/fennec/issues/184)) ([bb19677](https://github.com/ikarys/fennec/commit/bb1967707bc0365865a25aa2bbc7044473367b92))
* système de split view vertical ([7a8b955](https://github.com/ikarys/fennec/commit/7a8b955f365625b393fc67d27b30d86eca141eb8))
* the session's first request in a "Demande" panel block ([4c0178b](https://github.com/ikarys/fennec/commit/4c0178b41a1a691fa034be63768c388de4ab1149))
* turn checkable guidelines into executable architecture rules ([#135](https://github.com/ikarys/fennec/issues/135)) ([58124c1](https://github.com/ikarys/fennec/commit/58124c19cc63b80e1d483819f317fadac0c61782))
* **ui:** a Tasks tab with backlog, ready and done sub-tabs ([ca109c6](https://github.com/ikarys/fennec/commit/ca109c67f4643374e3220cd4e84d26258d8b5447))
* **ui:** clearer tasks board: queue bar card, guiding empty state, running idea card ([324e527](https://github.com/ikarys/fennec/commit/324e527d2533c42c6068a25e225a2155a1bc59a3))
* **ui:** cyber theme ([9e660e5](https://github.com/ikarys/fennec/commit/9e660e5d22f15f3d4e47076fd85baad8dbf01a30))
* **ui:** drag ready ideas to reorder the queue; soft row actions ([263a1e8](https://github.com/ikarys/fennec/commit/263a1e805141cfa51884e300d0879ef3805b06a3))
* **ui:** framing an idea prefills the composer instead of sending ([3403975](https://github.com/ikarys/fennec/commit/34039759fb05226e7972c16a00fa79b5715f005f))
* **ui:** give Ardoise its own blue slate and periwinkle accent ([0708821](https://github.com/ikarys/fennec/commit/0708821f1025dc7cd26d2f68a0d044c91e790005))
* **ui:** ideas board grouped by stage, queue bar and night report ([be2f245](https://github.com/ikarys/fennec/commit/be2f245ebb3fac94089c2da1ec49643f4ee1b007))
* **ui:** middle click closes a session tab ([f337c90](https://github.com/ikarys/fennec/commit/f337c9040acd7e8f836a29518a07c4ddca526c92))
* **ui:** offer an audit's findings as tasks in the thread, notify when a turn ends ([166ee4e](https://github.com/ikarys/fennec/commit/166ee4ee97d31f1930f2a69b5abd8053411139b0))
* **ui:** offer the chat in the top bar's "+" menu ([#125](https://github.com/ikarys/fennec/issues/125)) ([c426ffb](https://github.com/ikarys/fennec/commit/c426ffb88c284df48f19ff1e1800124e36ecc3cc))
* **ui:** polish the Backlog page ([a209ca7](https://github.com/ikarys/fennec/commit/a209ca7251409f0f22b03b565ae80237d17dbe7b))
* **ui:** polish the Home page ([23c5b18](https://github.com/ikarys/fennec/commit/23c5b18b503a82513b15153f0ca36acd5b693349))
* **ui:** polish the Insight page ([d14e4e8](https://github.com/ikarys/fennec/commit/d14e4e8cf3cf6e76a60091cc0b82b846113f244d))
* **ui:** polish the project page ([4bfb6cf](https://github.com/ikarys/fennec/commit/4bfb6cf39cf6db5a5e865f69ab5f3fc3d25c1f2b))
* **ui:** polish the session page on narrow screens ([5fde480](https://github.com/ikarys/fennec/commit/5fde480a0229e467a7d701187807e1f127aa137b))
* **ui:** polish the Settings page ([0fe9e9b](https://github.com/ikarys/fennec/commit/0fe9e9bb8c94fee5bc093ca019b45fa03df3a431))
* **ui:** polish the Workflows page ([612d66a](https://github.com/ikarys/fennec/commit/612d66a1d03aac73d3c006458912464fb9ae9e94))
* **ui:** project analyses in their own tab with uniform launch buttons ([352766f](https://github.com/ikarys/fennec/commit/352766f1dcb93cedf7fd959d02b016e8462065c2))
* **ui:** replace the Brume theme with Monokai ([0be5573](https://github.com/ikarys/fennec/commit/0be5573d4571aff3f590e76694d24db705b0f1d9))
* **ui:** replace the Monokai theme with Ardoise ([e0e3d9d](https://github.com/ikarys/fennec/commit/e0e3d9dae4de50ccfe3936ea59b61590b11f2d6f))
* **ui:** start a chat from the top bar ([#124](https://github.com/ikarys/fennec/issues/124)) ([08ddb9a](https://github.com/ikarys/fennec/commit/08ddb9a3eec02996078f3636b064525cca6e66d7))
* **ui:** the plan card shows the pre-flight of its checks ([c879d1a](https://github.com/ikarys/fennec/commit/c879d1a6788cc8f58cefb26fa36918b2eed50cef))
* **ui:** title a new chat "New chat" ([#128](https://github.com/ikarys/fennec/issues/128)) ([cb71d18](https://github.com/ikarys/fennec/commit/cb71d183d8244aef0154675618fd1df358f6c2c2))
* update fennec from the CLI or one click in the UI, run it as a service ([#164](https://github.com/ikarys/fennec/issues/164)) ([450b746](https://github.com/ikarys/fennec/commit/450b7465dad52f89d99812150a0049b20faff7b0))
* use the fennec disc as the favicon and the top bar logo ([#194](https://github.com/ikarys/fennec/issues/194)) ([38fbdec](https://github.com/ikarys/fennec/commit/38fbdec4b653b0d93470069f3d5a5c723c194664))
* waivers of protected files, requested by the agent, granted by the human ([#54](https://github.com/ikarys/fennec/issues/54)) ([b4da252](https://github.com/ikarys/fennec/commit/b4da2524eb1f6f8ea522c6565fe7428132c27ae3))
* warn on the Settings page when bwrap cannot run ([#15](https://github.com/ikarys/fennec/issues/15)) ([f45fef7](https://github.com/ikarys/fennec/commit/f45fef74214fab483a3b4d8d459b9b4c65f3178c))
* **web:** add English and French i18n and expandable session cards ([795890e](https://github.com/ikarys/fennec/commit/795890e1b9a44d8948e3a7a9cbf680634427db7f))
* **web:** drag and drop the context panel pages in Settings ([#114](https://github.com/ikarys/fennec/issues/114)) ([c835447](https://github.com/ikarys/fennec/commit/c8354479f24852bb445395c2d0b8a3a3c63e2b89))
* **web:** finish moving the UI's strings to the i18n dictionaries ([#102](https://github.com/ikarys/fennec/issues/102)) ([8d837f8](https://github.com/ikarys/fennec/commit/8d837f843ff1bbcd4f54989a73c0fe0472b4a776))


### Bug Fixes

* a delegated child leaves nothing for the human in its hidden log ([#236](https://github.com/ikarys/fennec/issues/236)) ([8cc10fa](https://github.com/ikarys/fennec/commit/8cc10fa6a83eb94ca87e6f0efdefadf8582ab7e4))
* a one-off model call no longer makes the next session wait ([#237](https://github.com/ikarys/fennec/issues/237)) ([9c0c224](https://github.com/ikarys/fennec/commit/9c0c224c724316cf8b726599a5512a675f66e766))
* add space between tag and text in night report ([1f40211](https://github.com/ikarys/fennec/commit/1f402118f298423b17d4bd02849e7cbdc3cfb428))
* adjust session run display column in ui ([e6869c2](https://github.com/ikarys/fennec/commit/e6869c2643fe9b1b872e3ebd0ab2d10c5d870154))
* align change criteria buttons and color rejection options red ([337c904](https://github.com/ikarys/fennec/commit/337c90432ad17673ed0caeee12b80b02b881b107))
* badge a session only while its branch holds unintegrated commits ([91070be](https://github.com/ikarys/fennec/commit/91070be6386e4a323814d3ba23f130800e8ce148))
* build the criteria question, context labels and scanner texts in the display language ([#105](https://github.com/ikarys/fennec/issues/105)) ([714154f](https://github.com/ikarys/fennec/commit/714154f6d1782e2c7938b7841e466572efb8b0ec))
* **build:** install the web dependencies again when the lockfile changes ([#127](https://github.com/ikarys/fennec/issues/127)) ([e8b7e27](https://github.com/ikarys/fennec/commit/e8b7e27e8f77a4e4d46cffdee4f8d6ba33d342f8))
* calibrate the live speed estimate over the whole session ([a9e65da](https://github.com/ikarys/fennec/commit/a9e65daf095dbd17c523eaa45ec10676344eaa0e))
* **canvas:** send a note to the run's comment while the workflow waits ([#119](https://github.com/ikarys/fennec/issues/119)) ([2ca8194](https://github.com/ikarys/fennec/commit/2ca8194b3710920f70f8d4b379d43d8095a54dc0))
* **canvas:** take a pinned block's next versions from the agent's later blocks ([#120](https://github.com/ikarys/fennec/issues/120)) ([876679e](https://github.com/ikarys/fennec/commit/876679ed83c82f0b32038b41d9d1421844d8f8a7))
* close the turns a crash left open when the server starts ([0868831](https://github.com/ikarys/fennec/commit/0868831c12da9586dffe79fd36523a58a7d7f151))
* commit a session's work under the human's git identity ([d39549b](https://github.com/ikarys/fennec/commit/d39549bafe7ec7767c9bf696cd1da9c13a37983f))
* complete the i18n refactor so the merged UI compiles ([e64eb56](https://github.com/ikarys/fennec/commit/e64eb5684fa84e26462f441779577f7e3b96591a))
* compute the Vision block on the server, keep the images just read ([#36](https://github.com/ikarys/fennec/issues/36)) ([a88b52c](https://github.com/ikarys/fennec/commit/a88b52ca45bde7613ca4952d08030a2c6b380987))
* count staged changes among those that block an integration ([2bc6e0b](https://github.com/ikarys/fennec/commit/2bc6e0b79cfcddb706175fe781a22eb5dc669fb3))
* drop an idea when the human abandons its work ([#28](https://github.com/ikarys/fennec/issues/28)) ([7934737](https://github.com/ikarys/fennec/commit/793473726aace9f69174f15d975e763b5607da1e))
* drop integration notices whose branch holds no work ([#20](https://github.com/ikarys/fennec/issues/20)) ([a74e601](https://github.com/ikarys/fennec/commit/a74e6012f29e12bfd0a65f4ef44ec7322bb4901f))
* drop the plan block from ready cards ([#65](https://github.com/ikarys/fennec/issues/65)) ([10f3cc8](https://github.com/ikarys/fennec/commit/10f3cc8a83c71b5697a87e26dcf2bb5c99fcf4fb))
* embed every file of the UI build ([9d3c7a7](https://github.com/ikarys/fennec/commit/9d3c7a7b06b0b0cb5669468d6628db616053901a))
* end a turn cut by a restart with a done event ([#34](https://github.com/ikarys/fennec/issues/34)) ([2bf4203](https://github.com/ikarys/fennec/commit/2bf42032f02c34146f1b4a10007fa9b3137c28b1))
* end a turn whose thread panics instead of leaving it running ([#163](https://github.com/ikarys/fennec/issues/163)) ([8c1147d](https://github.com/ikarys/fennec/commit/8c1147d172ee9b0525f28905020ae73de9e1a794))
* end the plan node with the full plan, keep the run strip and file list readable ([6ef96e7](https://github.com/ikarys/fennec/commit/6ef96e7647d4daeee9664eb9684bb025db3b77e1))
* fail loudly when the dev UI port is busy ([2d164f9](https://github.com/ikarys/fennec/commit/2d164f9a62afa04444cd4ad73aa425aa0f07ee84))
* finish an idea from the integration dialog when nothing is left to integrate ([1f12395](https://github.com/ikarys/fennec/commit/1f12395473bf7ea404f80d3fcbbf42921a00a56e))
* fold each criterion to one line and explain a local build's updates ([#204](https://github.com/ikarys/fennec/issues/204)) ([2804043](https://github.com/ikarys/fennec/commit/280404326763f3d2ad29828780d11110e9c21ff1))
* fold the compaction summary into its note and hide fennec's prompts ([4adefbf](https://github.com/ikarys/fennec/commit/4adefbfc5379918eb006aef6ab4dfd0078dc934b))
* **gate:** fail closed when git cannot diff; recover poisoned locks ([#250](https://github.com/ikarys/fennec/issues/250)) ([e965be1](https://github.com/ikarys/fennec/commit/e965be14d259686764f147bda3dfe049c3e0e3b3))
* **gate:** fail closed when git cannot diff; recover poisoned locks everywhere ([e965be1](https://github.com/ikarys/fennec/commit/e965be14d259686764f147bda3dfe049c3e0e3b3))
* give a stream's first token a long budget and notice a stop while it is silent ([f07f168](https://github.com/ikarys/fennec/commit/f07f168c0cff39beb0102127efb12127bf0e217c))
* give the header's Compacter a button's look ([#5](https://github.com/ikarys/fennec/issues/5)) ([9902031](https://github.com/ikarys/fennec/commit/9902031a73290259a00d219fdcf4e8dd17363df1))
* import the notifier from its new place in notice_stream's tests ([35e9389](https://github.com/ikarys/fennec/commit/35e9389ec2c67b5e042cd846202c8a9174eac860))
* improve new chat button styling ([9331aed](https://github.com/ikarys/fennec/commit/9331aedca7fb30798c8fdf1a872ad0ce69667fe0))
* **insight:** build the Insight texts in the human's display language ([#103](https://github.com/ikarys/fennec/issues/103)) ([5dbc7ee](https://github.com/ikarys/fennec/commit/5dbc7ee0d897e36d86f58abcb1312afd00e9a9d8))
* **integration:** describe only what changed since the last integration ([#107](https://github.com/ikarys/fennec/issues/107)) ([6bad5d7](https://github.com/ikarys/fennec/commit/6bad5d7e886eda73dc14224c98ce509b96ed4bd3))
* **integration:** start the merge from the fork point after a manual merge ([e147d7c](https://github.com/ikarys/fennec/commit/e147d7ce92afddd342deace21b3388d0f095cefc))
* keep an activated plugin alive and its latest block ([#149](https://github.com/ikarys/fennec/issues/149)) ([b233068](https://github.com/ikarys/fennec/commit/b233068456731b9189abc4c4bda542f3e2acdc49))
* keep fennec's store owner-only; state where protected renames slip ([#222](https://github.com/ikarys/fennec/issues/222)) ([9da748a](https://github.com/ikarys/fennec/commit/9da748a5a962352864835987337ec590ba6c2873))
* keep model-written git hooks and config from running on the host ([#217](https://github.com/ikarys/fennec/issues/217)) ([91894de](https://github.com/ikarys/fennec/commit/91894de7410f023423b5d5d570572bb72695728c))
* keep repository text in English and fennec's format headings untranslated ([#166](https://github.com/ikarys/fennec/issues/166)) ([98feb82](https://github.com/ikarys/fennec/commit/98feb8291e5e7d43e27c679cdf76e2f93d46f390))
* keep the agent in its worktree and let the human grant a folder ([#62](https://github.com/ikarys/fennec/issues/62)) ([8c1775e](https://github.com/ikarys/fennec/commit/8c1775e0377b8ad9ac37865340b92e01b4f1f128))
* keep the slash menu's selected entry in view ([#155](https://github.com/ikarys/fennec/issues/155)) ([cd131fe](https://github.com/ikarys/fennec/commit/cd131fe2a1f6d0b23a1326b9e0ea1aefa51ae463))
* keep the tests' temp dirs in one folder emptied at each run ([#203](https://github.com/ikarys/fennec/issues/203)) ([81dd6ab](https://github.com/ikarys/fennec/commit/81dd6ab34f29a5e1b8fbd6cfeed6e9ebed31a258))
* leave the human's tree untouched when an integration fails ([4da1fa0](https://github.com/ikarys/fennec/commit/4da1fa025aa678993dcf5cfe26a8fbad1819c9ec))
* let read_file reach a skill package by absolute path ([c314aec](https://github.com/ikarys/fennec/commit/c314aecf14ad3784d877a635c2885d7e960f755e))
* let sandboxed commands write cargo's download cache ([#173](https://github.com/ikarys/fennec/issues/173)) ([b8a3a22](https://github.com/ikarys/fennec/commit/b8a3a22294e77b06ae5da794157f7bac49528160))
* link a worktree's dependencies over the sandbox's empty mount points ([#33](https://github.com/ikarys/fennec/issues/33)) ([b4e6d58](https://github.com/ikarys/fennec/commit/b4e6d589dc0fb86260c345ac4e40b2fd912b053a))
* **login:** test the remote gate; end sessions on a password change and after 30 days ([#251](https://github.com/ikarys/fennec/issues/251)) ([e9a735a](https://github.com/ikarys/fennec/commit/e9a735ae9d145ff04837eba679f8b99a3cbb9e30))
* loop the review back through verify, keep the run strip, scope filesChanged ([825ee09](https://github.com/ikarys/fennec/commit/825ee092568463dff0a4c4bb008d1ea6feb369aa))
* make adding a model by hand actually add it ([aae7789](https://github.com/ikarys/fennec/commit/aae7789f5e87230b60fa4202c59df77656d92203))
* make loops and edge roles readable in the workflow editor ([7d7e8ff](https://github.com/ikarys/fennec/commit/7d7e8ff63e4301475ed67219320d069248b304d1))
* mark a workflow node's child session as running ([9ba7a38](https://github.com/ikarys/fennec/commit/9ba7a38f4b25e16c6585f150986bae27ae5456ad))
* measure an idea's run from its running spans ([#24](https://github.com/ikarys/fennec/issues/24)) ([1ea3fae](https://github.com/ikarys/fennec/commit/1ea3fae8360c1f193af5150accf61f5ef3ba3860))
* name the plugin toggle's action and the empty panel's real reason ([#151](https://github.com/ikarys/fennec/issues/151)) ([3951ac2](https://github.com/ikarys/fennec/commit/3951ac28737b5bea858b51446f37c2630e90c9c5))
* never leave a cherry-pick in progress after a refused integration ([95e4c98](https://github.com/ikarys/fennec/commit/95e4c989fc0f262f94a56027e28f9fa8a05c13d7))
* never send a stored API key to another URL when probing a provider ([3e07fbc](https://github.com/ikarys/fennec/commit/3e07fbcf1e065ca70fa0cfdf5ec2e415993c3583))
* no integration invite when the agent's branch has no commit ([#60](https://github.com/ikarys/fennec/issues/60)) ([abffdaf](https://github.com/ikarys/fennec/commit/abffdaf71d9d929b3a1dff547a87ca41371f1cf1))
* one compact row for ready ideas and ideas; a bare folder is no worktree ([#66](https://github.com/ikarys/fennec/issues/66)) ([3709e4b](https://github.com/ikarys/fennec/commit/3709e4ba4c686450d648a6a3f754a3714f9e6272))
* picking an agent drops the default workflow ([#145](https://github.com/ikarys/fennec/issues/145)) ([ebd6691](https://github.com/ikarys/fennec/commit/ebd6691a4092e90173500baecd1aa7515ae7a575))
* prevent menu overlap with scroll ([7ba0315](https://github.com/ikarys/fennec/commit/7ba03152acb7cb38241baed9c2f61e70ad7bbe4d))
* **project:** a framing session that ran a workflow shows its run ([d422093](https://github.com/ikarys/fennec/commit/d4220936261abce3ce60cc8fa0e5a1cfe5f8a699))
* **project:** no Abandonner on an integrated idea ([979d8ba](https://github.com/ikarys/fennec/commit/979d8ba1b96bab0fe216b0a9a9cc419d55e26ab0))
* **project:** show an integrated idea as integrated ([3bfc0ee](https://github.com/ikarys/fennec/commit/3bfc0ee19d9a342223f03217ce76576574014295))
* put the workflow Pause button next to Stop in the composer ([e4ebfee](https://github.com/ikarys/fennec/commit/e4ebfeeda0c8bd439e487eb2425d3e63191cb72c))
* queue the messages typed while a workflow runs ([#57](https://github.com/ikarys/fennec/issues/57)) ([7babce2](https://github.com/ikarys/fennec/commit/7babce238bd47effa9090b665dafe6c2e57d9f2f))
* **queue:** resume an ideas queue cut by a server restart ([7c8958d](https://github.com/ikarys/fennec/commit/7c8958d39eaabc1c3ff87153b9d520c1d4a97e20))
* read a plan heading with a qualifier before the colon ([#159](https://github.com/ikarys/fennec/issues/159)) ([b0c2599](https://github.com/ikarys/fennec/commit/b0c2599b17d61c3176c543cbe919179535d77c3a))
* read the project's last activity by index and embed this worktree's UI ([#190](https://github.com/ikarys/fennec/issues/190)) ([747197b](https://github.com/ikarys/fennec/commit/747197b643ea70f7ed26d6dc77d5d30b4084ec8a))
* read the settings back after an MCP server is connected ([#179](https://github.com/ikarys/fennec/issues/179)) ([347308f](https://github.com/ikarys/fennec/commit/347308fbe4090085c534835a2a892eb298b9ab22))
* remove a worktree's sandbox temp dir with the worktree ([#200](https://github.com/ikarys/fennec/issues/200)) ([4b3f39b](https://github.com/ikarys/fennec/commit/4b3f39b575849a35f1d48cedb1f4614ee67eea9d))
* remove folder and branch after integration ([bda6b0b](https://github.com/ikarys/fennec/commit/bda6b0bbb8b26c97e18fbf6f1396ff97e3384e9f))
* reopen a new-session tab on its own page ([fd2c8e5](https://github.com/ikarys/fennec/commit/fd2c8e5eaa6cb23ef0a57f45706a21a62eea6da2))
* report an unreachable model at once instead of a silent run ([#38](https://github.com/ikarys/fennec/issues/38)) ([cff817c](https://github.com/ikarys/fennec/commit/cff817ce38b1f14a15183be2a99c23be78158e93))
* resolve merge conflicts in AgentsSection.tsx ([f4068b7](https://github.com/ikarys/fennec/commit/f4068b7c43ab35c09c96e205fd551ef7bc6d1016))
* resume a workflow run after a model error ([#22](https://github.com/ikarys/fennec/issues/22)) ([343b141](https://github.com/ikarys/fennec/commit/343b14167a5f6ccc1e9bbf72837b6ff56f4fdeaf))
* resume an interrupted node on its own pass; show upcoming steps in the run rail ([#6](https://github.com/ikarys/fennec/issues/6)) ([24fd838](https://github.com/ikarys/fennec/commit/24fd838f29b9ff5f6b90d5b51cbddd00ab4fc974))
* scan from the gate's start and test the base after an integration ([#142](https://github.com/ikarys/fennec/issues/142)) ([62de017](https://github.com/ikarys/fennec/commit/62de017bc4bf04bc54b6283e7b1287c0b4ca7912))
* send tool-call arguments back as the model streamed them ([cb9ffa4](https://github.com/ikarys/fennec/commit/cb9ffa402b3f7d42e811964243d210ea452eda0b))
* serialize model rounds on local endpoints only, and let a stop leave the queue ([ac343d8](https://github.com/ikarys/fennec/commit/ac343d80ac45851afb9151a42265c913ba7da363))
* session thread scroll and integration dead ends ([#58](https://github.com/ikarys/fennec/issues/58)) ([27cc3f0](https://github.com/ikarys/fennec/commit/27cc3f086a3c0338d1e502e1b993344bed7749f1))
* **session:** accept a space before the colon in plan and report headings ([7432a31](https://github.com/ikarys/fennec/commit/7432a3118be32cf30aa0152a2486440a98413bd2))
* **session:** no default workflow in a backlog framing session ([0b3d0c7](https://github.com/ikarys/fennec/commit/0b3d0c725deb5b439ea09ea86d0cbfe3208ac9cf))
* **settings:** a short Billed label, its explanation in a tooltip and the README ([#243](https://github.com/ikarys/fennec/issues/243)) ([a38a398](https://github.com/ikarys/fennec/commit/a38a398c075e079b04c67984b7355e522400d447))
* **settings:** every model starts collapsed on the Models page ([#241](https://github.com/ikarys/fennec/issues/241)) ([bf38724](https://github.com/ikarys/fennec/commit/bf387240cf5c25729ffe3bbfb846391fab0ced6a))
* **settings:** narrow the model fields so they share one line ([#242](https://github.com/ikarys/fennec/issues/242)) ([ca9a956](https://github.com/ikarys/fennec/commit/ca9a956f74f735efe6d296d28cf790b98209ea79))
* show a chevron on every choice menu's trigger ([#152](https://github.com/ikarys/fennec/issues/152)) ([8b231b8](https://github.com/ikarys/fennec/commit/8b231b831d9020b017c42ab7d4b99c559237009c))
* show one row for a resumed workflow node ([98188e8](https://github.com/ikarys/fennec/commit/98188e8b1d1d2e574ffa068117d6b1701274b903))
* show the MCP picker in a new session's composer ([#224](https://github.com/ikarys/fennec/issues/224)) ([91892dd](https://github.com/ikarys/fennec/commit/91892ddf7104d74b0d4fa707259e4249b9d3cdd6))
* show the project card buttons at all times ([#70](https://github.com/ikarys/fennec/issues/70)) ([851d381](https://github.com/ikarys/fennec/commit/851d381866376a4d72888709adc9c89998eb07f6))
* skip a sandbox mount whose mount point became a link ([#35](https://github.com/ikarys/fennec/issues/35)) ([cc74640](https://github.com/ikarys/fennec/commit/cc746406738f5547af371dc0540fb1384e0834aa))
* skip the files that need no test of their own in the untested signal ([#95](https://github.com/ikarys/fennec/issues/95)) ([380e0b7](https://github.com/ikarys/fennec/commit/380e0b7cdf0f4fe6a0c87b9bc20e90e2001e1b69))
* start the integration gate from the merge start after a manual merge ([#140](https://github.com/ikarys/fennec/issues/140)) ([164cf47](https://github.com/ikarys/fennec/commit/164cf47382a90d9373add3c07075f9ee76fde021))
* start the server when the model endpoint does not answer ([d2587d6](https://github.com/ikarys/fennec/commit/d2587d6a87b3cd0ccbb47c0a3008e6929a66dcd5))
* track load_skill calls in loaded pages so their result refreshes the skills ([5705844](https://github.com/ikarys/fennec/commit/57058443a5d8d33dac612013166b0c63d624bdd4))
* **ui:** a dashboard icon for the project page link ([90a9204](https://github.com/ikarys/fennec/commit/90a9204693f91dbd3b7ab7057e598b9d93266554))
* **ui:** a folder with its contents for the project page link ([fe42abd](https://github.com/ikarys/fennec/commit/fe42abdca03defe982696ac2752cde1f84b0c1c1))
* **ui:** a running idea opens its session with an eye icon; ignore .impeccable/ ([eb78f7f](https://github.com/ikarys/fennec/commit/eb78f7f99b739869b62373b1c676b7c62a994b38))
* **ui:** add an idea from the tabs' row, its field opens above the tasks ([1fcc837](https://github.com/ikarys/fennec/commit/1fcc83784429f48b80338691c9fd66954679e9c6))
* **ui:** an add button for backlog ideas ([a8bb064](https://github.com/ikarys/fennec/commit/a8bb06453ac66656fc5817fc371aef845d8a891f))
* **ui:** autoscroll stays on while a run grows the thread ([f72746c](https://github.com/ikarys/fennec/commit/f72746cbd4f0d50a2662a18508cf97c9623938c6))
* **ui:** corners from the px radius scale, not the rem default ([#234](https://github.com/ikarys/fennec/issues/234)) ([11918f3](https://github.com/ikarys/fennec/commit/11918f3d5a2603070e6928bbff317070f60cf8e8))
* **ui:** follow the thread on one click, an auto-scroll switch ([779ca28](https://github.com/ikarys/fennec/commit/779ca285f8435e937e33b85b2e423e7cdba6e2c9))
* **ui:** hide the agent and workflow pickers in a chat ([#130](https://github.com/ikarys/fennec/issues/130)) ([e1a38db](https://github.com/ikarys/fennec/commit/e1a38db0aff49a184b4ab58528f2078e60967ef4))
* **ui:** home project card: an icon to see the project, a + Session button ([d1a44bd](https://github.com/ikarys/fennec/commit/d1a44bd82ff39e8a63e2a3824d32ad0b61602e50))
* **ui:** home session rows show their state as a coloured glyph ([e410e4f](https://github.com/ikarys/fennec/commit/e410e4f239ecc95a45e9e0cad36cbced2e5adbca))
* **ui:** icon buttons in sessions, home, settings and the workflow editor ([62269c1](https://github.com/ikarys/fennec/commit/62269c11f61c3cd04bbbf7ee439ae6177cefb978))
* **ui:** icon buttons on the project page and the preview ([34fd840](https://github.com/ikarys/fennec/commit/34fd84083cccf5c968e8f22595890dfdae33f48f))
* **ui:** keep a menu open while its own panel scrolls ([#126](https://github.com/ikarys/fennec/issues/126)) ([602aecc](https://github.com/ikarys/fennec/commit/602aecc7a1f66e69474e21ca899e48aca026d6b6))
* **ui:** keep useT stable so effects depending on it stop looping ([#245](https://github.com/ikarys/fennec/issues/245)) ([990291e](https://github.com/ikarys/fennec/commit/990291e2c2d9eddaf651509ac90a05f26bd1835f))
* **ui:** label the auto-scroll switch Autoscroll ON or OFF again ([#40](https://github.com/ikarys/fennec/issues/40)) ([1b65428](https://github.com/ikarys/fennec/commit/1b654281a952368805aafb0d2f061dbd9f309044))
* **ui:** leaner done table, durations in hours ([fe79cbf](https://github.com/ikarys/fennec/commit/fe79cbf2746a406f1bde8155606865524a26891b))
* **ui:** let colour utilities win over the global link rule ([6af1176](https://github.com/ikarys/fennec/commit/6af1176d1c3777a844de5901a7b89a10f2f6899b))
* **ui:** one-line idea field with its add button inside ([04dbdd1](https://github.com/ikarys/fennec/commit/04dbdd1b280ea33f6a02595341f65c2d86770d58))
* **ui:** scope the task-list checkbox style to Markdown task lists ([#129](https://github.com/ikarys/fennec/issues/129)) ([826884d](https://github.com/ikarys/fennec/commit/826884d1bcdb3e8dc6fd1eec050eab4c579d7df1))
* **ui:** show token counts past a million in M, like the server ([a37503f](https://github.com/ikarys/fennec/commit/a37503fb39480d7fa776b39480e4c4b0755c5fa3))
* **ui:** state glyphs in the palette and the session tabs ([5fc7184](https://github.com/ikarys/fennec/commit/5fc7184a047e45bc9c864761d51941d19c11d467))
* **ui:** tab counts as pills, the active one in the accent ([b73e32b](https://github.com/ikarys/fennec/commit/b73e32b8f167f502f36fdfdb39cad3499aca8f7c))
* **ui:** the add-idea field folded above the backlog, opened on click ([8fdd249](https://github.com/ikarys/fennec/commit/8fdd249bfa1992b990d0af2c7b6f9818248a5fc5))
* **ui:** the auto-scroll switch says Autoscroll ON or OFF ([086b8df](https://github.com/ikarys/fennec/commit/086b8dfe06e4570f4e765c109ed3b970810a2a0c))
* **ui:** the plan card's idea button says what it did ([6930720](https://github.com/ikarys/fennec/commit/6930720f6f09e63f9646668904336286e1dfd0bd))
* **ui:** the project analysis button says what it does ([ae36d60](https://github.com/ikarys/fennec/commit/ae36d60dbdbc969aa3fb36b740faaa1fbc179a41))
* **ui:** the run end card's integration line uses the card's text size ([64032eb](https://github.com/ikarys/fennec/commit/64032eb45ddc1620f9416e831f0b03ecf7d9d210))
* use the emblem as drawn, without the cut-out ([#197](https://github.com/ikarys/fennec/issues/197)) ([ffa26c9](https://github.com/ikarys/fennec/commit/ffa26c976df56b88647663f4c806d66b11376a97))
* wake the plugin pump on appends only ([#191](https://github.com/ikarys/fennec/issues/191)) ([005a8a0](https://github.com/ikarys/fennec/commit/005a8a05306f8ac94211738c20db5aaefb2a6c56))
* **web:** ignore a second send while the first one is in flight ([#108](https://github.com/ikarys/fennec/issues/108)) ([86f907c](https://github.com/ikarys/fennec/commit/86f907c1102da704233617f6218d8e992acc4fcf))
* **web:** let the human stop a run waiting on a human node ([#109](https://github.com/ikarys/fennec/issues/109)) ([f531207](https://github.com/ikarys/fennec/commit/f531207d18a540abb6e919865b17ebbef28267e0))
* **web:** write the server's figures and texts in the display language ([#104](https://github.com/ikarys/fennec/issues/104)) ([827225c](https://github.com/ikarys/fennec/commit/827225c763d0eeb34740e55182e38be84e89f758))
* **workflow:** take a plan node's output from its plan, not its closing line ([#110](https://github.com/ikarys/fennec/issues/110)) ([b2a52b2](https://github.com/ikarys/fennec/commit/b2a52b20141ed70fc91ed2839db79e4b05746b24))
* wrap question choices inside their card ([3514f89](https://github.com/ikarys/fennec/commit/3514f89137779792e66a2d3a342bf78c358844b7))


### Performance

* cache each idea's board report by its log's max seq ([#26](https://github.com/ikarys/fennec/issues/26)) ([a92d6d1](https://github.com/ikarys/fennec/commit/a92d6d1c32aa954464c6eaef745244bd2573c3c2))
* read the session log by window and by kind where reads repeat ([#263](https://github.com/ikarys/fennec/issues/263)) ([8dd0d29](https://github.com/ikarys/fennec/commit/8dd0d2932e880122cea116affbba28ecb4ed49c3))
* scan the usage ledger twice for the insight page ([b891d71](https://github.com/ikarys/fennec/commit/b891d719760f14160561c9d3dd86589df7653bd1))
* **settings:** show the last model listing at once, refresh it in the background ([#240](https://github.com/ikarys/fennec/issues/240)) ([2abe2b1](https://github.com/ikarys/fennec/commit/2abe2b1c9c2948d873e9153e86bf31fccfe5e703))

## Changelog
