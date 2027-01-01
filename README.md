# 红果短剧电脑端

非官方红果短剧 Windows 桌面客户端，基于 **Tauri 2 + Rust + React 19 + TypeScript**。

> 本项目仅供个人学习、技术研究与合法使用，与红果短剧及其运营方无任何隶属、授权或合作关系。所有视频、图片、文本内容版权归原平台及权利人所有。请遵守所在地法律法规与平台服务条款，不得用于商业用途、侵权传播或绕过付费 / DRM。

## 当前版本

- 版本：**1.0.0**（versionCode 100）
- 应用标识：`com.hongguo.desktop`

## 发布记录

- **1.0.0**（versionCode 100）：初始 Git 基线，汇总项目已实现功能。
  - 客户端基础：暗色无边框界面、系统托盘、全局快捷键、迷你小窗、窗口位置与尺寸记忆、关闭到托盘，以及版本 / 验证 / 打包脚本。
  - 协议与媒体：匿名设备注册、Medusa v5 请求签名、搜索 / 详情 / 播放 / 首页接口、Spade 密钥解包、SQLite 缓存；MP4 CENC-AES-CTR 解密、加密信令剥离、本地视频缓存与 LRU 清理、127.0.0.1 Range 流代理与流式下载写盘。
  - 内容与本地数据：首页推荐（短剧 / 漫剧 / AI 短剧、今日上新、题材筛选）、搜索、播放页与选集、本地收藏、观看历史、断点续播、搜索历史与清理；收藏夹支持默认分组、新建 / 重命名 / 删除 / 移动与按时间 / 名称升降序排序，收藏页提供小 / 大 / 超大 / 列表四种视图及单击选中 / 双击打开；历史页展示简介、观看进度与单选交互；接入官方 10 个排行榜分组切换、分页与刷新。
  - 账号与同步：扫码登录、DPAPI 加密会话、云端收藏 / 历史 / 预约同步与观看进度上传、设置页账号管理；同步手机端收藏夹分类（云端分类优先、缺失收藏夹自动创建、只增不删）；账号同步保留收藏时间并同步已看分集进度。
  - 播放与辅助：全屏连续播放、选集当前 / 已看 / 未看状态、跨集后台预取并在切集时保留上一集画面；启动、回到前台及进入播放页时自动合并云端观看进度，切集 / 暂停 / 离开播放页时上传最新进度；新增稍后再看、首页 / 排行榜 / 搜索右键菜单、封面观看进度、我的预约上线进度、侧边栏账号与同步状态及全应用删除确认。

## 功能规划

- [x] 自定义无边框标题栏、暗色沉浸界面
- [x] 竖屏迷你小窗 + 置顶播放
- [x] 系统托盘、全局快捷键
- [x] 窗口位置 / 尺寸记忆、关闭到托盘
- [x] 首页发现、搜索、剧集详情与选集
- [x] Rust 原生协议层（匿名设备、请求签名、播放解析）
- [x] Spade-A 密钥派生、CENC-AES-CTR 解密、本地 Range 流代理
- [x] 账号扫码登录、DPAPI 加密会话、云端收藏 / 历史同步
- [x] 本地收藏、观看历史、断点续播
- [x] 收藏夹分组与排序（时间 / 名称，升降序分段切换）
- [x] 手机端收藏夹分类同步到本地（手机分类优先、只增不删）
- [x] 收藏视图切换（小 / 大 / 超大 / 列表）
- [x] 首页好剧题材类型筛选
- [x] 官方排行榜（10 个榜单、分组切换、分页与刷新）
- [x] 稍后再看、首页 / 排行榜 / 搜索右键菜单、封面观看进度
- [x] 账号同步观看进度、已看分集与收藏时间
- [x] 我的预约上线进度、侧边栏账号与同步状态
- [x] 全屏连续播放、删除确认与选中交互优化
- [x] 跨集预取与流式缓存、启动自动同步云端观看进度
- [x] NSIS 安装包与便携版打包

## 开发环境

- Windows 10/11 x64，WebView2 Runtime
- Node.js 22+、npm
- Rust stable（`x86_64-pc-windows-msvc`）+ Visual Studio Build Tools（C++ 工作负载）

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
npm install
npm run tauri:dev
```

## 验证与打包

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/verify.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/build.ps1
```

打包产物输出到 `release/v<version>/`，文件名包含版本号。

## 项目结构

```
src/                     React 前端
src-tauri/               Tauri / Rust 后端
scripts/                 开发、验证、打包脚本
docs/                    架构与协议说明
THIRD-PARTY-NOTICES.md   第三方参考与许可声明
```

## 参考项目与致谢

- [beilunyang/openhongguo](https://github.com/beilunyang/openhongguo)（Apache-2.0）：红果匿名 SDK 与协议接口参考
- [sunnysky123/hongguo-web](https://github.com/sunnysky123/hongguo-web)（MIT）：CENC 流解密与 MP4 重写参考
- [Zhaokangbo/hongguo-rust](https://github.com/Zhaokangbo/hongguo-rust)（GPL-3.0）：Tauri 2 桌面端架构与账号协议参考
- [yingyinwu-com/hongguo-tauri](https://github.com/yingyinwu-com/hongguo-tauri)（GPL-3.0）：Tauri 2 功能与协议参考
- [N3urda/hongguoTV](https://github.com/N3urda/hongguoTV)（GPL-3.0）：红果协议与登录流程参考
- [jackotom/hongguo-drama](https://github.com/jackotom/hongguo-drama)（GPL-3.0）：新版书架列表与云端收藏夹接口解析参考

## 许可

本项目以 GNU General Public License v3.0 发布，详见 `LICENSE` 与 `THIRD-PARTY-NOTICES.md`。
