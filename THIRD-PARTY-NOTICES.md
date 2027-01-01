# 第三方参考与许可声明

本项目在协议研究、接口字段与实现思路上参考了以下开源项目。除非明确标注，本项目不直接复制其源代码；参考项目的版权归各自作者所有。

| 项目 | 许可 | 参考内容 |
| --- | --- | --- |
| [beilunyang/openhongguo](https://github.com/beilunyang/openhongguo) | Apache License 2.0 | 匿名设备注册、请求签名、目录 / 搜索 / 分集 / 播放模型接口与字段 |
| [sunnysky123/hongguo-web](https://github.com/sunnysky123/hongguo-web) | MIT License | 匿名设备注册、Medusa v5 请求签名、Spade 密钥解包、接口与播放解析；CENC-AES-CTR 流式解密、MP4 容器重写 |
| [Zhaokangbo/hongguo-rust](https://github.com/Zhaokangbo/hongguo-rust) | GPL-3.0 | Tauri 2 桌面端架构；v3 请求签名、扫码登录、DPAPI 会话存储与云同步协议参考；榜单页 SSR 数据解析参考（部分代码改写移植，见下） |
| [yingyinwu-com/hongguo-tauri](https://github.com/yingyinwu-com/hongguo-tauri) | GPL-3.0 | Tauri 2 桌面功能、播放与账号协议参考 |
| [N3urda/hongguoTV](https://github.com/N3urda/hongguoTV) | GPL-3.0 | 红果协议与登录流程参考 |
| [jackotom/hongguo-drama](https://github.com/jackotom/hongguo-drama) | GPL-3.0 | 新版书架列表、云端收藏夹分页读取与合并解析参考（PR #234） |

## 直接移植说明

`src-tauri/src/hongguo/` 下的签名、设备注册、Spade 解包与接口解析代码移植并改写自 [sunnysky123/hongguo-web](https://github.com/sunnysky123/hongguo-web)（MIT License，Copyright (c) 2026 sunnysky123）的以下文件：

- `server/src/core/medusa-v5.js`、`spade.js`、`pure-sign.js`、`device.js`
- `server/src/service/client.js`、`app-source.js`、`playback-device.js`
- `server/config/config.json`

该项目以 MIT License 发布，许可证全文如下：

```
MIT License

Copyright (c) 2026 sunnysky123

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## 账号与 v3 签名移植说明

`src-tauri/src/account/`（`mod.rs`、`cloud.rs`、`qr_login.rs`、`store.rs`）、`src-tauri/src/hongguo/signer.rs` 中的 v3 请求签名部分，以及 `src/pages/SettingsPage.tsx` 的扫码登录流程，改写移植自 [Zhaokangbo/hongguo-rust](https://github.com/Zhaokangbo/hongguo-rust)（GNU General Public License v3.0）的 `src-tauri/src/account/*`、`src-tauri/src/catalog/hg_signer.rs`、`src/account/*` 与 `src/pages/SettingsPage.tsx`，其中 v3 签名实现改编自 [N3urda/hongguoTV](https://github.com/N3urda/hongguoTV)（GPL-3.0-only）。相关版权归各上游作者所有，按 GNU General Public License v3.0 提供；本项目同样以 GPL-3.0 发布，许可证全文见 `LICENSE`。

## 榜单解析参考

`src-tauri/src/hongguo/client.rs` 中的榜单页 `_ROUTER_DATA` 提取、`rankList` 字段解析与榜单定义参考并改写自 [Zhaokangbo/hongguo-rust](https://github.com/Zhaokangbo/hongguo-rust)（GNU General Public License v3.0）的 `src-tauri/src/catalog/hongguo.rs`。相关版权归上游作者所有，按 GNU General Public License v3.0 提供；本项目同样以 GPL-3.0 发布，许可证全文见 `LICENSE`。

## 云端收藏夹解析参考

`src-tauri/src/account/cloud.rs` 中 `/reading/bookapi/bookshelf/video/list/v1/`、`/reading/distribution/bookshelf_folder/list/v1/` 与 `/reading/distribution/bookshelf_folder/detail/v1/` 的接口路径、分页读取方式和书架 / 收藏夹条目合并去重思路，参考并改写自 [jackotom/hongguo-drama](https://github.com/jackotom/hongguo-drama)（GNU General Public License v3.0）的 PR #234。相关版权归上游作者所有，按 GNU General Public License v3.0 提供；本项目同样以 GPL-3.0 发布，许可证全文见 `LICENSE`。

若后续直接移植或修改上述其他项目的代码片段，将在此文件补充具体文件、版权声明与许可证全文。

本项目自身以 GNU General Public License v3.0 发布。所有第三方内容、商标与接口归其各自权利人所有。
