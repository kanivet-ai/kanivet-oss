# Changelog

## [0.9.3](https://github.com/kanivet-ai/kanivet-oss/compare/v0.9.2...v0.9.3) (2026-12-26)


### Performance

* **frontend:** stop looping animations from draining energy ([#89](https://github.com/kanivet-ai/kanivet-oss/issues/89)) ([97caba1](https://github.com/kanivet-ai/kanivet-oss/commit/97caba187aff9650468411b87b6ba537bebeff32))

## [0.9.2](https://github.com/kanivet-ai/kanivet-oss/compare/v0.9.1...v0.9.2) (2026-12-22)


### Bug Fixes

* require explicit reconnect for interactive kubeconfig logins ([#87](https://github.com/kanivet-ai/kanivet-oss/issues/87)) ([d1089ef](https://github.com/kanivet-ai/kanivet-oss/commit/d1089ef32fbb678efb5fe23d6f141866c208a059))

## [0.9.1](https://github.com/kanivet-ai/kanivet-oss/compare/v0.9.0...v0.9.1) (2026-12-22)


### Bug Fixes

* **spaces:** open terminals at home and find agents on the shell PATH ([#84](https://github.com/kanivet-ai/kanivet-oss/issues/84)) ([ed43edc](https://github.com/kanivet-ai/kanivet-oss/commit/ed43edc1fd6b1e322c47ca0bdc4f352051c2f605))


### Tests

* **metrics:** run the cached stream test on a fake clock ([#85](https://github.com/kanivet-ai/kanivet-oss/issues/85)) ([a2b6d5f](https://github.com/kanivet-ai/kanivet-oss/commit/a2b6d5faceab68ad544ace4638bcbe28b721a1e1))

## [0.9.0](https://github.com/kanivet-ai/kanivet-oss/compare/v0.8.0...v0.9.0) (2026-12-19)


### Features

* **audit:** land CIS benchmarks and chat table rendering missed by [#67](https://github.com/kanivet-ai/kanivet-oss/issues/67) ([#71](https://github.com/kanivet-ai/kanivet-oss/issues/71)) ([006abd5](https://github.com/kanivet-ai/kanivet-oss/commit/006abd5f5457543908f229e1d8a1f179d3aabd9b))
* connect health findings to scoped cluster investigations and re… ([#76](https://github.com/kanivet-ai/kanivet-oss/issues/76)) ([2916d04](https://github.com/kanivet-ai/kanivet-oss/commit/2916d0470700468b0fdaa392726546a13e9967c9))
* **desktop:** bring agent and terminal Spaces into Kanivet ([#77](https://github.com/kanivet-ai/kanivet-oss/issues/77)) ([1b8a26e](https://github.com/kanivet-ai/kanivet-oss/commit/1b8a26eafa5b329c25488cd2c3d3855a16c04e77))
* MCP server, AI chat and remediation, and cluster insight features ([#67](https://github.com/kanivet-ai/kanivet-oss/issues/67)) ([be6c0b1](https://github.com/kanivet-ai/kanivet-oss/commit/be6c0b1279e3c7f8d469a7b11815b14004250517))
* **network:** manage pod and service port forwards ([#79](https://github.com/kanivet-ai/kanivet-oss/issues/79)) ([c894476](https://github.com/kanivet-ai/kanivet-oss/commit/c894476a1ccbc63b37f1e9b2f95a3eba48d6d527))
* **nodes:** list the pods running on a node in its detail view ([#75](https://github.com/kanivet-ai/kanivet-oss/issues/75)) ([edfa185](https://github.com/kanivet-ai/kanivet-oss/commit/edfa185f84dfb1cdca42151074809a880b760506))
* **spaces:** browse working files and review Git and GitHub changes ([#82](https://github.com/kanivet-ai/kanivet-oss/issues/82)) ([0be2b51](https://github.com/kanivet-ai/kanivet-oss/commit/0be2b515c001767820fe2e20577d4b7612345b6d))


### Bug Fixes

* **lists:** stop lists from staying partly empty after a lost resync ([#70](https://github.com/kanivet-ai/kanivet-oss/issues/70)) ([07da84c](https://github.com/kanivet-ai/kanivet-oss/commit/07da84c71334b2b65141e709a54361d58c2cba35))
* **search:** watch VolumeAttributesClass at storage.k8s.io/v1, not v1… ([#72](https://github.com/kanivet-ai/kanivet-oss/issues/72)) ([b3b6c29](https://github.com/kanivet-ai/kanivet-oss/commit/b3b6c2937c7244819c9c9eb27fc930ccbda37f43))
* **spaces:** close tabs across clients and keep the terminal sidebar … ([#81](https://github.com/kanivet-ai/kanivet-oss/issues/81)) ([5effff5](https://github.com/kanivet-ai/kanivet-oss/commit/5effff5b9343e1384a456f184572afec80a451c8))
* **spaces:** recover when the Herdr Core socket path is too long ([#80](https://github.com/kanivet-ai/kanivet-oss/issues/80)) ([6f23b62](https://github.com/kanivet-ai/kanivet-oss/commit/6f23b6295102e945d2c5bb964bf68397e53f84d6))


### Documentation

* refresh the Kanivet README ([#78](https://github.com/kanivet-ai/kanivet-oss/issues/78)) ([3a1ee65](https://github.com/kanivet-ai/kanivet-oss/commit/3a1ee65afad709cdba0aaba20e94d0ab9eb0c8e8))

## [0.8.0](https://github.com/kanivet-ai/kanivet-oss/compare/v0.7.0...v0.8.0) (2026-11-02)


### Features

* **nodes:** show nodepool, capacity, zone and load in the node list ([#65](https://github.com/kanivet-ai/kanivet-oss/issues/65)) ([1de1c31](https://github.com/kanivet-ai/kanivet-oss/commit/1de1c3134d583902c155582cf7b1802994f94db2))


### Bug Fixes

* **nodes:** read version and system info from nodeInfo in node list ([#64](https://github.com/kanivet-ai/kanivet-oss/issues/64)) ([a62f9ec](https://github.com/kanivet-ai/kanivet-oss/commit/a62f9ecc1ef23a8e761f431cfc53f5d8a0d31815))

## [0.7.0](https://github.com/kanivet-ai/kanivet-oss/compare/v0.6.1...v0.7.0) (2026-10-24)


### Features

* **detail:** show referenced ConfigMaps and their values on pods ([#63](https://github.com/kanivet-ai/kanivet-oss/issues/63)) ([f70de71](https://github.com/kanivet-ai/kanivet-oss/commit/f70de7136f77d68f0c28d98518ee0df210f02a97))


### Bug Fixes

* allow scaling workloads from zero replicas ([#59](https://github.com/kanivet-ai/kanivet-oss/issues/59)) ([f909683](https://github.com/kanivet-ai/kanivet-oss/commit/f909683b274755b876b0b1fec48da67abaeec456))
* never present stale or wrong cluster data as live ([#58](https://github.com/kanivet-ai/kanivet-oss/issues/58)) ([a6881f0](https://github.com/kanivet-ai/kanivet-oss/commit/a6881f0a5bb5966f5214429d3d2c165c9d03d21f))
* **websocket:** synchronize registration with shutdown ([#60](https://github.com/kanivet-ai/kanivet-oss/issues/60)) ([3b461be](https://github.com/kanivet-ai/kanivet-oss/commit/3b461be263097a88b0d1585ea946e76f8f6aff61))


### Tests

* **rightsizing:** stabilize adaptive limiter simulations ([#61](https://github.com/kanivet-ai/kanivet-oss/issues/61)) ([65cc076](https://github.com/kanivet-ai/kanivet-oss/commit/65cc076c6f629b6f6548affae68e45e5e2068f0f))

## [0.6.1](https://github.com/kanivet-ai/kanivet-oss/compare/v0.6.0...v0.6.1) (2026-10-12)


### Bug Fixes

* Fix/list detached after reconnect ([#54](https://github.com/kanivet-ai/kanivet-oss/issues/54)) ([26a99f6](https://github.com/kanivet-ai/kanivet-oss/commit/26a99f6a64e3034d922fb04dc7bb33b9228a33e0))
* **helm:** sort releases by update timestamp ([#55](https://github.com/kanivet-ai/kanivet-oss/issues/55)) ([89eade8](https://github.com/kanivet-ai/kanivet-oss/commit/89eade891621c6b8e944abf790640cc1c61bff35))
* **navigation:** restore history across clusters and pages ([#52](https://github.com/kanivet-ai/kanivet-oss/issues/52)) ([206cb65](https://github.com/kanivet-ai/kanivet-oss/commit/206cb655b5633d26a9ac6b6882f3b94891b82ba0))


### Performance

* **lists:** stream list rows as they download and share one pod watc… ([#50](https://github.com/kanivet-ai/kanivet-oss/issues/50)) ([a8e0a23](https://github.com/kanivet-ai/kanivet-oss/commit/a8e0a2393d7126b5e78f37c1cf20d06e74b47681))


### Maintenance

* add repository code owners ([#56](https://github.com/kanivet-ai/kanivet-oss/issues/56)) ([f451ace](https://github.com/kanivet-ai/kanivet-oss/commit/f451ace48f9f9897365f591d649de3b20655b94d))

## [0.6.0](https://github.com/kanivet-ai/kanivet-oss/compare/v0.5.0...v0.6.0) (2026-10-06)


### Features

* **detail:** view-parent button, even action pills, and vcluster pod metrics ([#48](https://github.com/kanivet-ai/kanivet-oss/issues/48)) ([72d9547](https://github.com/kanivet-ai/kanivet-oss/commit/72d954705bc1277435d3dc0cb2d0d13ab30f3d4d))
* improve cluster metrics settings and rightsizing ([#40](https://github.com/kanivet-ai/kanivet-oss/issues/40)) ([300af92](https://github.com/kanivet-ai/kanivet-oss/commit/300af92bf85b1d3ea07930a7e204eed6b3fbb4eb))
* restore workspace ([#44](https://github.com/kanivet-ai/kanivet-oss/issues/44)) ([6118a28](https://github.com/kanivet-ai/kanivet-oss/commit/6118a28d4c8834270e575e6cb7f0a1039369084a))
* rightsizing ([#38](https://github.com/kanivet-ai/kanivet-oss/issues/38)) ([c5ad944](https://github.com/kanivet-ai/kanivet-oss/commit/c5ad94472c339ab2eb67ace8032b0ec8fa49c357))


### Bug Fixes

* **db:** close the rightsizing cache before the test removes its dire… ([#39](https://github.com/kanivet-ai/kanivet-oss/issues/39)) ([ba8d871](https://github.com/kanivet-ai/kanivet-oss/commit/ba8d8713bb9fa2038b36d8d4bfe1ec32f0ccd269))
* Fix/websocket reliability ([#46](https://github.com/kanivet-ai/kanivet-oss/issues/46)) ([9a61c8c](https://github.com/kanivet-ai/kanivet-oss/commit/9a61c8ceccfa8a424aa0540c9b0695ba578c255f))
* rightsizing correctness, AIMD limiter fixes, and app-wide performance ([#42](https://github.com/kanivet-ai/kanivet-oss/issues/42)) ([43fa832](https://github.com/kanivet-ai/kanivet-oss/commit/43fa832b78d9d4f15e7efabc4b9d5c9f1a42aae7))
* **sidebar:** keep resource counts through an outage and fetch missin… ([#49](https://github.com/kanivet-ai/kanivet-oss/issues/49)) ([1b2acd9](https://github.com/kanivet-ai/kanivet-oss/commit/1b2acd9d28b06466da43a6cf568cf30b81a8d5f4))


### Performance

* share one watch-backed pod cache between the overview and FinOps ([#36](https://github.com/kanivet-ai/kanivet-oss/issues/36)) ([f0031d6](https://github.com/kanivet-ai/kanivet-oss/commit/f0031d68a243030eefb6ef183042a18c4fdd4cb3))


### Tests

* **rightsizing:** fix a race in the fairness simulation and an over-… ([#41](https://github.com/kanivet-ai/kanivet-oss/issues/41)) ([99f8142](https://github.com/kanivet-ai/kanivet-oss/commit/99f81423a6142e0eab00ae92963739e830a79d2a))

## [0.5.0](https://github.com/kanivet-ai/kanivet-oss/compare/v0.4.0...v0.5.0) (2026-10-01)


### Features

* **crossplane:** add Trace to the resource context menu ([#34](https://github.com/kanivet-ai/kanivet-oss/issues/34)) ([8bd25aa](https://github.com/kanivet-ai/kanivet-oss/commit/8bd25aa3bbdba4b9be91fe7673062843febb6f8f))
* **finops:** rework cost engine, fix accuracy bugs, price vclusters … ([#35](https://github.com/kanivet-ai/kanivet-oss/issues/35)) ([887bfc1](https://github.com/kanivet-ai/kanivet-oss/commit/887bfc1970c4dbe6b27782fcc5e30298c7bfda5e))
* **frontend:** Perf/fast tab switching ([#30](https://github.com/kanivet-ai/kanivet-oss/issues/30)) ([0dfbe38](https://github.com/kanivet-ai/kanivet-oss/commit/0dfbe38eda9dd4a9bd4b1510235823e6ebc528be))
* show the real host node and pod for pods inside a vcluster ([#33](https://github.com/kanivet-ai/kanivet-oss/issues/33)) ([6f7bd2b](https://github.com/kanivet-ai/kanivet-oss/commit/6f7bd2bdb6253d0e35ec3590e1699e8f1339a90f))


### Bug Fixes

* normalize CRLF when testing workflow files on Windows ([#28](https://github.com/kanivet-ai/kanivet-oss/issues/28)) ([95bef09](https://github.com/kanivet-ai/kanivet-oss/commit/95bef096b9617e91efa54eaf19d4733946b45d7b))
* resolve Windows release-candidate AWS config test failure ([#31](https://github.com/kanivet-ai/kanivet-oss/issues/31)) ([914195a](https://github.com/kanivet-ai/kanivet-oss/commit/914195a6f2f6ed09e82aaa2b1206cdb1db7a6e7c))

## [0.4.0](https://github.com/kanivet-ai/kanivet-oss/compare/v0.3.0...v0.4.0) (2026-09-22)


### Features

* add GitHub star prompt and bug reporting with persistent opt-out ([9c08c20](https://github.com/kanivet-ai/kanivet-oss/commit/9c08c20a2a8dbfe9b60aabdd130dcaedd4af4b93))


### CI

* validate release eligibility and test app before publishing ([#26](https://github.com/kanivet-ai/kanivet-oss/issues/26)) ([a0657a3](https://github.com/kanivet-ai/kanivet-oss/commit/a0657a3a8ab64e28d863f4eeec3e5305f61cd92b))

## [0.3.0](https://github.com/kanivet-ai/kanivet-oss/compare/v0.2.0...v0.3.0) (2026-09-21)


### Features

* **cloud:** reach EKS contexts through AWS SSO with a chosen role ([7da0065](https://github.com/kanivet-ai/kanivet-oss/commit/7da0065c08324b27c1a596c2e607381a8e911ca1))
* **frontend:** adopt the macOS-native design system ([158069e](https://github.com/kanivet-ai/kanivet-oss/commit/158069e849bc7a5d5017523dde0873fd8c2ec6e9))
* **frontend:** layered Kanivet mark and regenerated app icons ([fe95db4](https://github.com/kanivet-ai/kanivet-oss/commit/fe95db42209874003bb7b4254a94ce72ee7c4097))
* **frontend:** purpose-built Kubernetes resource icon pack ([6f030ed](https://github.com/kanivet-ai/kanivet-oss/commit/6f030eddc38163f51e24463f69a8b6b66634b770))
* **frontend:** refresh resource icon pack and Kanivet mark ([3996cef](https://github.com/kanivet-ai/kanivet-oss/commit/3996ceff76aea5eb660b9c308211537cff6eef1b))
* **pods:** link a pod to its node and match node names in list search ([48949cb](https://github.com/kanivet-ai/kanivet-oss/commit/48949cbcf3e96532f89f519aaa094175dde3195c))


### Bug Fixes

* bounded startup index load, DB retention, vcluster health recovery ([e7d9ed8](https://github.com/kanivet-ai/kanivet-oss/commit/e7d9ed801b9d5ca6d40fddda249c8557a744b887))
* **cloud:** read sso_region from legacy AWS profiles ([032141f](https://github.com/kanivet-ai/kanivet-oss/commit/032141faaaa4f88d442ab80e6c91da44072be0a0))
* **cloud:** read sso_region from legacy AWS profiles ([dab641e](https://github.com/kanivet-ai/kanivet-oss/commit/dab641e5a1fe97fe4841594c160ba38c7057ef17))
* **cloud:** rework AWS SSO, GCP and Azure sign-in around the shared CLI caches ([b98dc6a](https://github.com/kanivet-ai/kanivet-oss/commit/b98dc6ae8106b8c418746c60e60f496ee4ca6ace))
* **cloud:** rework AWS SSO, GCP and Azure sign-in; make the title bar draggable ([c27d2cb](https://github.com/kanivet-ai/kanivet-oss/commit/c27d2cbea394677b256351ba055fd9e9f20e9c8b))
* **cloud:** stop counting down the hourly AWS access token ([983bc83](https://github.com/kanivet-ai/kanivet-oss/commit/983bc831c46731c0e10798c2fc84eb7110d71104))
* consistent kind and resource naming in search, single sidebar selection, detail pane styling ([f434c63](https://github.com/kanivet-ai/kanivet-oss/commit/f434c63a5017f19a3be0b902690559a9c0c7e8b5))
* **db:** purge search rows written before kind normalization ([0b4ebc9](https://github.com/kanivet-ai/kanivet-oss/commit/0b4ebc9829494362f857250ce18d09429e7e9411))
* **db:** version the schema, purge stale and orphaned rows, reclaim space ([1122727](https://github.com/kanivet-ai/kanivet-oss/commit/1122727db947f832d68a4710d8a60a54e77c2875))
* **details:** keep a detail load that finishes after a cluster tab switch ([e9b3b91](https://github.com/kanivet-ai/kanivet-oss/commit/e9b3b91c7eaff67d2e5664a03b57fedfd4ce7cf0))
* **edit:** never recreate a deleted resource when saving from the YAML editor ([78e0a8f](https://github.com/kanivet-ai/kanivet-oss/commit/78e0a8fda4ed7685f0fc9aee8e2febd9b724047d))
* **events:** scope resource events by kind, not just name and namespace ([2db4412](https://github.com/kanivet-ai/kanivet-oss/commit/2db441269d4bb6246043c8cab1792eadf40d35b6))
* **frontend:** give discovered kinds a fitting icon instead of a document ([e18ca88](https://github.com/kanivet-ai/kanivet-oss/commit/e18ca881be9d52991f53df4ff656da32ada3d372))
* **frontend:** open search results through the tree's resource node ([e883448](https://github.com/kanivet-ai/kanivet-oss/commit/e8834482f32b3fff48e1a82f50c355a4881cfd4b))
* **frontend:** preserve conflict protection when saving YAML ([4fe7ad8](https://github.com/kanivet-ai/kanivet-oss/commit/4fe7ad838e8ef4c1956c3d021124c20a83213ab0))
* **frontend:** preserve conflict protection when saving YAML ([af33937](https://github.com/kanivet-ai/kanivet-oss/commit/af33937c42c0ed7b09a9c25b088de42430934e05))
* **frontend:** report failed resource actions accurately ([54a3af2](https://github.com/kanivet-ai/kanivet-oss/commit/54a3af27baeaf7da23ed36b0d7fed1f1ef9a25ff))
* **frontend:** report failed resource actions accurately ([65ad270](https://github.com/kanivet-ai/kanivet-oss/commit/65ad2701231863dec6d22efe7e7e9c2399765254))
* **frontend:** resume log streams after reconnecting ([1ac561d](https://github.com/kanivet-ai/kanivet-oss/commit/1ac561df026dc8da6f81de8d51ef074c55924e18))
* **frontend:** resume log streams after reconnecting ([aa7bb88](https://github.com/kanivet-ai/kanivet-oss/commit/aa7bb88110dcf9aa4c8ac0d7edaec054c7f4ebea))
* **k8s:** count resources without downloading the whole list ([702ab2d](https://github.com/kanivet-ai/kanivet-oss/commit/702ab2d10cee69cba6e9a40496f7cadaa51e704b))
* **logs:** stop log streams from outliving their handler ([33b949a](https://github.com/kanivet-ai/kanivet-oss/commit/33b949ab16d787081b08e76a18dd4c3c3ab02cd6))
* **logs:** stop log streams from outliving their handler ([75acef1](https://github.com/kanivet-ai/kanivet-oss/commit/75acef1f220f604dd1fe6abb59006845c3b78fc7))
* **metrics:** show Mimir discovery failures instead of an empty list ([430b67e](https://github.com/kanivet-ai/kanivet-oss/commit/430b67ea23eacbea19161be402f72336023f8448))
* **panes:** give each cluster tab its own pane layout ([6df842d](https://github.com/kanivet-ai/kanivet-oss/commit/6df842dc602c483d199be7ca6fb5995b077dde52))
* **panes:** give each cluster tab its own pane layout ([0e60732](https://github.com/kanivet-ai/kanivet-oss/commit/0e6073250f23ed519f71c1d134808fb4e662ea41))
* **search:** index one document per object, with the discovery kind and resource name ([b5ff5f7](https://github.com/kanivet-ai/kanivet-oss/commit/b5ff5f7c3e5c2c77e3b95d874296ea51d4775406))
* **search:** search every selected cluster instead of only the first ([37d9381](https://github.com/kanivet-ai/kanivet-oss/commit/37d93815e0ffe052dfafa852fd760d1a232193ef))
* **sidebar,metrics:** keep the outline indented and the metric controls compact ([94d4ef9](https://github.com/kanivet-ai/kanivet-oss/commit/94d4ef99b384154f07d8f6dc74cda70b5d9815e0))
* **sidebar:** drop the kanivetIDE root node and highlight a single selected row ([e813c9a](https://github.com/kanivet-ai/kanivet-oss/commit/e813c9acfd02ce75b729abb44b2bfe7c6c4eee9f))
* **sidebar:** keep resource counts on screen while a category refreshes ([d8f7ce2](https://github.com/kanivet-ai/kanivet-oss/commit/d8f7ce2fe2ccd91f921c2e7404f7f2c5dac0ff2a))
* six behaviour fixes — terminal reconnect, kind-scoped events, action error toasts, no recreate on edit, multi-cluster search, Mimir discovery errors ([a59cc01](https://github.com/kanivet-ai/kanivet-oss/commit/a59cc0126af3e160a117613a2fe36bbf5f29f99c))
* **tabbar:** make the title bar draggable and zoomable again ([fedd992](https://github.com/kanivet-ai/kanivet-oss/commit/fedd992a21018e3ed852cac1a3e95d6f7ce98b68))
* **tabs:** start keyboard focus in the sidebar for a newly opened cluster ([8a24272](https://github.com/kanivet-ai/kanivet-oss/commit/8a2427211905fd7ee0f5701494f9e292ec8a1f6f))
* **terminal:** recreate the shell session after a WebSocket reconnect ([a2a03c3](https://github.com/kanivet-ai/kanivet-oss/commit/a2a03c3fba5627e4dab6131592953ea6e181220e))
* **ui:** surface failed operational actions as error toasts ([03d25f3](https://github.com/kanivet-ai/kanivet-oss/commit/03d25f3546c8e28986270c00a74ce692362951a8))
* **vcluster:** return the supervisor to healthy after a transient probe failure ([dd25b7f](https://github.com/kanivet-ai/kanivet-oss/commit/dd25b7f4484302c74c70ca910cc3b40da17bbc08))


### Performance

* **search:** load the persisted index once, into shards, within a budget ([bcbf17b](https://github.com/kanivet-ai/kanivet-oss/commit/bcbf17bcdd79ed514ed883ff295e739d16d93787))
* **websocket:** assemble batch envelopes without re-encoding raw events ([1301edb](https://github.com/kanivet-ai/kanivet-oss/commit/1301edb40165ed6c68b6195d803b78920f0121df))


### Documentation

* **readme:** center the new Kanivet logo above the title ([5763a7c](https://github.com/kanivet-ai/kanivet-oss/commit/5763a7c24ebb3908b9ef3a1382ac0275eb4cd9ad))
* **readme:** improve Kubernetes feature discovery and getting started ([f1d6a27](https://github.com/kanivet-ai/kanivet-oss/commit/f1d6a273b3cb910f3106d01cbbed60f39814d56f))


### Maintenance

* Upgrade backend to latest Go version (1.27), replace json library with recent builtin JSON v2, added optional devbox ([#6](https://github.com/kanivet-ai/kanivet-oss/issues/6)) ([e0164a2](https://github.com/kanivet-ai/kanivet-oss/commit/e0164a2f2132fe891efddcfa723340525db686a4))

## [0.2.0](https://github.com/kanivet-ai/kanivet-oss/compare/v0.1.2...v0.2.0) (2026-09-11)


### Features

* show CRD printer columns on custom resource lists ([9d3212c](https://github.com/kanivet-ai/kanivet-oss/commit/9d3212c8372fe148c4210a0d9c95bd2e7e410a36))
* show CRD printer columns on custom resource lists ([03b572e](https://github.com/kanivet-ai/kanivet-oss/commit/03b572e8e16da4869b5ff4469e696b478348962c))

## [0.1.2](https://github.com/kanivet-ai/kanivet-oss/compare/v0.1.1...v0.1.2) (2026-09-10)


### Documentation

* add project governance and adopt Apache-2.0 ([#4](https://github.com/kanivet-ai/kanivet-oss/issues/4)) ([2ec6cb8](https://github.com/kanivet-ai/kanivet-oss/commit/2ec6cb8c7e4476667e58814de3a9fb24a9b6270f))

## [0.1.1](https://github.com/kanivet-ai/kanivet-oss/compare/v0.1.0...v0.1.1) (2026-09-08)


### Bug Fixes

* enable automated releases and resolve platform failures ([#2](https://github.com/kanivet-ai/kanivet-oss/issues/2)) ([4bcea66](https://github.com/kanivet-ai/kanivet-oss/commit/4bcea669a47a2a6209379d2833f120601d855a30))


### Performance

* port upstream PR [#121](https://github.com/kanivet-ai/kanivet-oss/issues/121) efficiency improvements ([33bf576](https://github.com/kanivet-ai/kanivet-oss/commit/33bf5760ec3af6626b92f017ab575121d459b8de))
* reduce idle CPU, network and re-render churn ([3d7681f](https://github.com/kanivet-ai/kanivet-oss/commit/3d7681fd56112038d043e3f81b0ef5fd94c6c1ed))


### Maintenance

* create clean Kanivet source export ([179a87c](https://github.com/kanivet-ai/kanivet-oss/commit/179a87cb1c92add10599788c6a2f7d3384c1ae6e))
