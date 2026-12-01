# Changelog

## [2.1.3](https://github.com/klab365/worklog/compare/worklog-v2.1.2...worklog-v2.1.3) (2026-12-01)


### Bug Fixes

* launch Windows login with ShellExecuteW ([#62](https://github.com/klab365/worklog/issues/62)) ([34a26d6](https://github.com/klab365/worklog/commit/34a26d61c7815f860a2052f2925dd4f04eea07d4))

## [2.1.2](https://github.com/klab365/worklog/compare/worklog-v2.1.1...worklog-v2.1.2) (2026-12-01)


### Bug Fixes

* open login browser on Windows ([#60](https://github.com/klab365/worklog/issues/60)) ([2d502dd](https://github.com/klab365/worklog/commit/2d502dd4dc100d3081c91ad3c9338a7c5e371ebe))

## [2.1.1](https://github.com/klab365/worklog/compare/worklog-v2.1.0...worklog-v2.1.1) (2026-12-01)


### Bug Fixes

* reset options when changing space provider ([#59](https://github.com/klab365/worklog/issues/59)) ([7a3d0b7](https://github.com/klab365/worklog/commit/7a3d0b7b9e86a682bd209a56d0b4b666381be7c9))
* route interactive lookups to Dataverse ([#57](https://github.com/klab365/worklog/issues/57)) ([62448c0](https://github.com/klab365/worklog/commit/62448c0ddb57e9e19d3cf447991b7fea3e52cae8))

## [2.1.0](https://github.com/klab365/worklog/compare/worklog-v2.0.1...worklog-v2.1.0) (2026-11-30)


### Features

* add local default provider ([#55](https://github.com/klab365/worklog/issues/55)) ([80df523](https://github.com/klab365/worklog/commit/80df5239cba191b78830b0a02f310b3d6b2a451f))

## [2.0.1](https://github.com/klab365/worklog/compare/worklog-v2.0.0...worklog-v2.0.1) (2026-11-30)


### Bug Fixes

* discover and persist Dataverse resource ID ([#54](https://github.com/klab365/worklog/issues/54)) ([63cfab1](https://github.com/klab365/worklog/commit/63cfab12ba6e2f87b00e269963ecddddddca16e1))
* use supported macOS release runner ([#52](https://github.com/klab365/worklog/issues/52)) ([7c8602b](https://github.com/klab365/worklog/commit/7c8602b4602569a587035bb8d0a0b36357e16aa9))

## [2.0.0](https://github.com/klab365/worklog/compare/worklog-v1.7.0...worklog-v2.0.0) (2026-11-29)


### ⚠ BREAKING CHANGES

* The Rust package and library crate are now named worklog instead of psa-tool/psa_tool. Release Please will use the worklog package identity.
* The CLI command changes from psa to worklog. Configuration and data move to XDG-style paths under the home directory; existing config, SQLite data, and token caches are copied on first run.
* migrate CLI implementation to Rust ([#3](https://github.com/klab365/worklog/issues/3))

### Features

* add diagnostics, restore and discover improvements ([#21](https://github.com/klab365/worklog/issues/21)) ([42304f8](https://github.com/klab365/worklog/commit/42304f84272c7a333c20b572181784f238572c30))
* add interactive time entry capture ([#11](https://github.com/klab365/worklog/issues/11)) ([a045e95](https://github.com/klab365/worklog/commit/a045e95cc6b1cd24dcc85012ee8df5bb6b0af84f))
* add JSON and calendar views for weekly entries ([#40](https://github.com/klab365/worklog/issues/40)) ([9a5eef3](https://github.com/klab365/worklog/commit/9a5eef3a235ab8c40e0f52495fef82f9f29653c7))
* allow choosing browser for login ([#43](https://github.com/klab365/worklog/issues/43)) ([2cbe0d7](https://github.com/klab365/worklog/commit/2cbe0d72fc6f94e3ca49d60fb19688387ee0c97a))
* cache access token and rotate refresh token silently ([#17](https://github.com/klab365/worklog/issues/17)) ([75b203c](https://github.com/klab365/worklog/commit/75b203ce8cd35940e13ea9b3454e1fe320318290))
* dispatch local commands through mediator ([#9](https://github.com/klab365/worklog/issues/9)) ([f87eef7](https://github.com/klab365/worklog/commit/f87eef75bd4b66c8940e9b2dc6bbc9c962c4657c))
* improve CLI tables, history picker and interactive add ([#15](https://github.com/klab365/worklog/issues/15)) ([d644ace](https://github.com/klab365/worklog/commit/d644acefb0c432fa76b47277fb69b711d338b8fc))
* improve interactive project and task selection ([1ba3dae](https://github.com/klab365/worklog/commit/1ba3dae6dd00030bbe265450f27e6b66e3ecf8fd))
* make Worklog local-first and rename CLI ([#47](https://github.com/klab365/worklog/issues/47)) ([af4c056](https://github.com/klab365/worklog/commit/af4c0568dba6f1624330bce870d633916f66698f))
* migrate CLI implementation to Rust ([#3](https://github.com/klab365/worklog/issues/3)) ([2d0a19f](https://github.com/klab365/worklog/commit/2d0a19f9a292e6cc419d341b961fa77c63e02421))
* publish release binaries ([#5](https://github.com/klab365/worklog/issues/5)) ([d512359](https://github.com/klab365/worklog/commit/d512359cd132566196e6eb3ac7776286fae5343c))
* refine interactive capture and project filtering ([#19](https://github.com/klab365/worklog/issues/19)) ([3ccc71b](https://github.com/klab365/worklog/commit/3ccc71bb18ba2f8d78ed0e2acce6b58fda269a9d))
* rename Cargo package to worklog ([#49](https://github.com/klab365/worklog/issues/49)) ([c648f02](https://github.com/klab365/worklog/commit/c648f02c23d2a5e92f95a9803ea42191526ed1e2))
* use browser PKCE flow for login ([#38](https://github.com/klab365/worklog/issues/38)) ([6d28ec2](https://github.com/klab365/worklog/commit/6d28ec2c17b83c38cf7b9e974c1310df1d0104c5))


### Bug Fixes

* correct resource assignment lookup fields and speed up project picker ([#24](https://github.com/klab365/worklog/issues/24)) ([c87286c](https://github.com/klab365/worklog/commit/c87286c710e76043f913a73404f4ae721ec5efa7))
* include local date boundaries in pull ([#33](https://github.com/klab365/worklog/issues/33)) ([e592f08](https://github.com/klab365/worklog/commit/e592f0839cb973ac844fcc11f69d3e5315a09b98))
* remove vulnerable OAuth2 transport dependency ([#44](https://github.com/klab365/worklog/issues/44)) ([6d2d150](https://github.com/klab365/worklog/commit/6d2d150a1e45f7b591763edbcac97a1b8aed7918))
* request Dataverse delegated auth scope ([#29](https://github.com/klab365/worklog/issues/29)) ([6a3ba78](https://github.com/klab365/worklog/commit/6a3ba7869a57756e9e7920567a5be4632fde29a6))
* require explicit login for Dataverse commands ([#31](https://github.com/klab365/worklog/issues/31)) ([b25a194](https://github.com/klab365/worklog/commit/b25a194c10722c6139b4b60b91ae2f467f64a790))
* start device flow when logging in ([#36](https://github.com/klab365/worklog/issues/36)) ([7e8eaca](https://github.com/klab365/worklog/commit/7e8eacaa2dabfecf047c25e862404124827d26fb))
* stop publishing Intel macOS binaries ([#13](https://github.com/klab365/worklog/issues/13)) ([2a85d66](https://github.com/klab365/worklog/commit/2a85d66efed4807d074d6680767169dc91df36c0))
* update rustls to patched version ([#42](https://github.com/klab365/worklog/issues/42)) ([6955b06](https://github.com/klab365/worklog/commit/6955b064dca2d041b840f67b4a2a26df1b9a4908))
* use cached refresh token during login ([#27](https://github.com/klab365/worklog/issues/27)) ([8dca3b6](https://github.com/klab365/worklog/commit/8dca3b602520883156121bb1b20558b32567e5ff))

## [1.7.0](https://github.com/klab365/worklog/compare/psa-tool-v1.6.6...psa-tool-v1.7.0) (2026-11-27)


### Features

* use browser PKCE flow for login ([#38](https://github.com/klab365/worklog/issues/38)) ([6d28ec2](https://github.com/klab365/worklog/commit/6d28ec2c17b83c38cf7b9e974c1310df1d0104c5))

## [1.6.6](https://github.com/klab365/worklog/compare/psa-tool-v1.6.5...psa-tool-v1.6.6) (2026-10-29)


### Bug Fixes

* start device flow when logging in ([#36](https://github.com/klab365/worklog/issues/36)) ([7e8eaca](https://github.com/klab365/worklog/commit/7e8eacaa2dabfecf047c25e862404124827d26fb))

## [1.6.5](https://github.com/klab365/worklog/compare/psa-tool-v1.6.4...psa-tool-v1.6.5) (2026-10-26)


### Bug Fixes

* include local date boundaries in pull ([#33](https://github.com/klab365/worklog/issues/33)) ([e592f08](https://github.com/klab365/worklog/commit/e592f0839cb973ac844fcc11f69d3e5315a09b98))

## [1.6.4](https://github.com/klab365/worklog/compare/psa-tool-v1.6.3...psa-tool-v1.6.4) (2026-10-21)


### Bug Fixes

* require explicit login for Dataverse commands ([#31](https://github.com/klab365/worklog/issues/31)) ([b25a194](https://github.com/klab365/worklog/commit/b25a194c10722c6139b4b60b91ae2f467f64a790))

## [1.6.3](https://github.com/klab365/worklog/compare/psa-tool-v1.6.2...psa-tool-v1.6.3) (2026-10-12)


### Bug Fixes

* request Dataverse delegated auth scope ([#29](https://github.com/klab365/worklog/issues/29)) ([6a3ba78](https://github.com/klab365/worklog/commit/6a3ba7869a57756e9e7920567a5be4632fde29a6))

## [1.6.2](https://github.com/klab365/worklog/compare/psa-tool-v1.6.1...psa-tool-v1.6.2) (2026-10-06)


### Bug Fixes

* use cached refresh token during login ([#27](https://github.com/klab365/worklog/issues/27)) ([8dca3b6](https://github.com/klab365/worklog/commit/8dca3b602520883156121bb1b20558b32567e5ff))

## [1.6.1](https://github.com/klab365/worklog/compare/psa-tool-v1.6.0...psa-tool-v1.6.1) (2026-09-30)


### Bug Fixes

* correct resource assignment lookup fields and speed up project picker ([#24](https://github.com/klab365/worklog/issues/24)) ([c87286c](https://github.com/klab365/worklog/commit/c87286c710e76043f913a73404f4ae721ec5efa7))

## [1.6.0](https://github.com/klab365/worklog/compare/psa-tool-v1.5.0...psa-tool-v1.6.0) (2026-09-30)


### Features

* add diagnostics, restore and discover improvements ([#21](https://github.com/klab365/worklog/issues/21)) ([42304f8](https://github.com/klab365/worklog/commit/42304f84272c7a333c20b572181784f238572c30))

## [1.5.0](https://github.com/klab365/worklog/compare/psa-tool-v1.4.0...psa-tool-v1.5.0) (2026-09-30)


### Features

* refine interactive capture and project filtering ([#19](https://github.com/klab365/worklog/issues/19)) ([3ccc71b](https://github.com/klab365/worklog/commit/3ccc71bb18ba2f8d78ed0e2acce6b58fda269a9d))

## [1.4.0](https://github.com/klab365/worklog/compare/psa-tool-v1.3.0...psa-tool-v1.4.0) (2026-09-29)


### Features

* cache access token and rotate refresh token silently ([#17](https://github.com/klab365/worklog/issues/17)) ([75b203c](https://github.com/klab365/worklog/commit/75b203ce8cd35940e13ea9b3454e1fe320318290))

## [1.3.0](https://github.com/klab365/worklog/compare/psa-tool-v1.2.1...psa-tool-v1.3.0) (2026-09-29)


### Features

* improve CLI tables, history picker and interactive add ([#15](https://github.com/klab365/worklog/issues/15)) ([d644ace](https://github.com/klab365/worklog/commit/d644acefb0c432fa76b47277fb69b711d338b8fc))

## [1.2.1](https://github.com/klab365/worklog/compare/psa-tool-v1.2.0...psa-tool-v1.2.1) (2026-09-28)


### Bug Fixes

* stop publishing Intel macOS binaries ([#13](https://github.com/klab365/worklog/issues/13)) ([2a85d66](https://github.com/klab365/worklog/commit/2a85d66efed4807d074d6680767169dc91df36c0))

## [1.2.0](https://github.com/klab365/worklog/compare/psa-tool-v1.1.0...psa-tool-v1.2.0) (2026-09-28)


### Features

* add interactive time entry capture ([#11](https://github.com/klab365/worklog/issues/11)) ([a045e95](https://github.com/klab365/worklog/commit/a045e95cc6b1cd24dcc85012ee8df5bb6b0af84f))

## [1.1.0](https://github.com/klab365/worklog/compare/psa-tool-v1.0.0...psa-tool-v1.1.0) (2026-09-28)


### Features

* dispatch local commands through mediator ([#9](https://github.com/klab365/worklog/issues/9)) ([f87eef7](https://github.com/klab365/worklog/commit/f87eef75bd4b66c8940e9b2dc6bbc9c962c4657c))

## [1.0.0](https://github.com/klab365/worklog/compare/psa-tool-v0.2.0...psa-tool-v1.0.0) (2026-09-28)


### ⚠ BREAKING CHANGES

* migrate CLI implementation to Rust ([#3](https://github.com/klab365/worklog/issues/3))

### Features

* migrate CLI implementation to Rust ([#3](https://github.com/klab365/worklog/issues/3)) ([2d0a19f](https://github.com/klab365/worklog/commit/2d0a19f9a292e6cc419d341b961fa77c63e02421))
* publish release binaries ([#5](https://github.com/klab365/worklog/issues/5)) ([d512359](https://github.com/klab365/worklog/commit/d512359cd132566196e6eb3ac7776286fae5343c))

## [0.2.0](https://github.com/klab365/worklog/compare/psa-tool-v0.1.0...psa-tool-v0.2.0) (2026-09-28)


### Features

* improve interactive project and task selection ([1ba3dae](https://github.com/klab365/worklog/commit/1ba3dae6dd00030bbe265450f27e6b66e3ecf8fd))
