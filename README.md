<p align="center">
  <img src="src-tauri/icons/128x128.png" width="112" height="112" alt="红果短剧电脑端图标">
</p>

<h1 align="center">红果短剧电脑端</h1>

<p align="center">
  <strong>非官方红果短剧 Windows 桌面客户端</strong><br>
  Tauri 2 &nbsp;·&nbsp; Rust &nbsp;·&nbsp; React 19 &nbsp;·&nbsp; TypeScript &nbsp;·&nbsp; Vite
</p>

<p align="center">
  <a href="https://github.com/dangks/hongguo-desktop/releases"><img src="https://img.shields.io/badge/version-v2.0.0-E50914?style=for-the-badge" alt="Version v2.0.0"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-blue?style=for-the-badge" alt="License GPL-3.0"></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%2F11%20x64-0078D6?style=for-the-badge&amp;logo=windows&amp;logoColor=white" alt="Platform Windows 10/11 x64">
  <img src="https://img.shields.io/badge/status-unofficial-orange?style=for-the-badge" alt="Unofficial project">
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Tauri-2-24C8DB?style=for-the-badge&amp;logo=tauri&amp;logoColor=white" alt="Tauri 2">
  <img src="https://img.shields.io/badge/Rust-stable-DEA584?style=for-the-badge&amp;logo=rust&amp;logoColor=black" alt="Rust stable">
  <img src="https://img.shields.io/badge/React-19-61DAFB?style=for-the-badge&amp;logo=react&amp;logoColor=black" alt="React 19">
  <img src="https://img.shields.io/badge/TypeScript-7-3178C6?style=for-the-badge&amp;logo=typescript&amp;logoColor=white" alt="TypeScript 7">
  <img src="https://img.shields.io/badge/Vite-8-646CFF?style=for-the-badge&amp;logo=vite&amp;logoColor=white" alt="Vite 8">
  <img src="https://img.shields.io/badge/Tailwind_CSS-4-06B6D4?style=for-the-badge&amp;logo=tailwindcss&amp;logoColor=white" alt="Tailwind CSS 4">
</p>

<p align="center">
  <code>红果短剧</code> <code>Windows 桌面客户端</code> <code>Tauri 2</code> <code>Rust</code> <code>React</code> <code>TypeScript</code> <code>短剧播放器</code> <code>GPL-3.0</code>
</p>

## 项目简介

红果短剧电脑端是一款面向 Windows 的非官方桌面客户端，基于 **Tauri 2 + Rust + React 19 + TypeScript** 构建。应用采用暗色影院风界面与自定义无边框窗口，针对竖屏短剧的发现、播放、剧评互动和本地内容管理进行了深度适配。

> 本项目仅供个人学习、技术研究与合法使用，与红果短剧及其运营方无任何隶属、授权或合作关系。所有视频、图片、文本内容版权归原平台及权利人所有。请遵守所在地法律法规与平台服务条款，不得用于商业用途、侵权传播或绕过付费 / DRM。

## 界面预览

### 首页推荐

<img src="docs/screenshots/home.png" alt="首页推荐界面" width="100%">

### 播放页与排行榜

<table>
  <tr>
    <td width="50%" valign="top"><img src="docs/screenshots/play.png" alt="播放页与选集界面" width="100%"></td>
    <td width="50%" valign="top"><img src="docs/screenshots/rankings.png" alt="排行榜界面" width="100%"></td>
  </tr>
  <tr>
    <td align="center">播放页：视频 / 评论 / 推荐三标签、剧集信息与选集</td>
    <td align="center">排行榜：多榜单分组切换、分页与刷新</td>
  </tr>
</table>

## 下载安装

安装包与便携版均通过 GitHub Releases 发布，下载链接与对应版本的附件文件名一一对应。

| 版本 | 类型 | 文件名 | 下载 |
| --- | --- | --- | --- |
| v2.0.0 | Windows 安装版（NSIS，x64） | `hongguo_2.0.0_x64-setup.exe` | [下载](https://github.com/dangks/hongguo-desktop/releases/download/v2.0.0/hongguo_2.0.0_x64-setup.exe) |
| v2.0.0 | 便携版（免安装） | `hongguo-desktop.exe` | [下载](https://github.com/dangks/hongguo-desktop/releases/download/v2.0.0/hongguo-desktop.exe) |
| v1.0.0 | Windows 安装版（NSIS，x64） | `hongguo_1.0.0_x64-setup.exe` | [下载](https://github.com/dangks/hongguo-desktop/releases/download/v1.0.0/hongguo_1.0.0_x64-setup.exe) |
| v1.0.0 | 便携版（免安装） | `hongguo-desktop.exe` | [下载](https://github.com/dangks/hongguo-desktop/releases/download/v1.0.0/hongguo-desktop.exe) |

- [v2.0.0 发布页](https://github.com/dangks/hongguo-desktop/releases/tag/v2.0.0) · [v1.0.0 发布页](https://github.com/dangks/hongguo-desktop/releases/tag/v1.0.0) · [全部 Releases](https://github.com/dangks/hongguo-desktop/releases)
- 系统要求：Windows 10 / 11 x64，Microsoft Edge WebView2 Runtime。

## 功能特性

### 播放体验

- 重构自定义播放器控制栏，支持切集 / 切画质不断播、7 档倍速、竖向音量与全屏。
- 双缓冲切集 / 切画质，修复换集与路由切换闪屏。
- 播放键前后新增上一集 / 下一集按钮；支持左键双击播放 / 暂停、右键双击全屏与 Space / Enter 快捷键。
- 全屏控制栏默认隐藏，鼠标移到底部时显示。
- 全屏连续播放、跨集后台预取、本地视频缓存与 LRU 清理，以及 127.0.0.1 Range 流代理。
- 竖屏迷你小窗与置顶播放，支持迷你标题栏和窗口控制。

### 发现与搜索

- 首页推荐：短剧 / 漫剧 / AI 短剧、今日上新与题材筛选。
- 首页内联搜索：展开搜索框直接展示结果，清空后恢复首页推荐。
- 官方排行榜：10 个榜单分组切换、分页与刷新。
- 剧集详情与选集、同剧各季与同类推荐、官方 10 个排行榜分组。
- 首页 / 排行榜 / 搜索右键菜单、封面观看进度与我的预约上线进度。

### 剧评与弹幕

- 播放页右侧“视频 / 评论 / 推荐”三标签；评论与推荐延迟加载并保留各页状态。
- 视频页提供剧集封面、评分与按实际溢出展开的完整简介。
- 剧评支持列表、评分、AI 总结折叠展示、发剧评、回复、点赞、图片展示与分页。
- 只读弹幕及透明度 / 字号 / 区域 / 速度 / 屏蔽词设置并持久化，默认字号 16、显示区域 30%、慢速。

### 收藏与记录

- 本地收藏、观看历史、稍后再看、我的预约与断点续播。
- 收藏夹支持默认分组、新建 / 重命名 / 删除 / 移动，以及按时间 / 名称升降序排序。
- 收藏页提供小 / 大 / 超大 / 列表四种视图，支持单击选中 / 双击打开与右键菜单。
- 历史页展示简介、观看进度与单选交互；自动合并与上传云端观看进度、已看分集。

### 账号与同步

- 支持扫码登录与 Windows DPAPI 加密会话，登录凭据仅保存在本机。
- 云端收藏 / 历史 / 预约同步与观看进度上传；启动时已登录账号自动同步，未登录静默跳过。
- 同步手机端收藏夹分类：云端分类优先、缺失收藏夹自动创建、只增不删。
- 同步保留收藏时间并同步已看分集进度；设置页提供账号管理与退出登录。

### 桌面体验

- 暗色无边框界面、自定义标题栏、系统托盘与全局快捷键。
- 窗口位置与尺寸记忆、关闭到托盘、折叠侧边栏。
- 统一暗色确认弹窗，替换原生确认框并避免显示来源地址。
- 启动新版本时自动关闭旧实例并打开目标版本。

## 版本信息

- 版本：**2.0.0**（versionCode 200）
- 应用标识：`com.hongguo.desktop`
- 支持平台：Windows 10 / 11 x64
- 开源许可：GNU General Public License v3.0

## 发布记录

- **2.0.0**（versionCode 200）：播放体验、剧评互动与交互体验全面升级。
  - 播放器：重构自定义控制栏，支持切集 / 切画质不断播、7 档倍速、竖向音量与全屏；双缓冲切集 / 切画质并修复换集与路由切换闪屏；播放键前后新增上一集 / 下一集按钮；支持左键双击播放 / 暂停、右键双击全屏与 Space / Enter 快捷键；全屏控制栏默认隐藏并在鼠标移到底部时显示。
  - 播放页：右侧提供“视频 / 评论 / 推荐”三标签，视频页上方显示剧集信息、下方显示选集，评论与推荐延迟加载并保留各页状态；视频页新增剧集封面、醒目评分与按实际溢出展开的完整简介；接入同季与推荐 plan 接口。
  - 剧评与弹幕：剧评支持列表、评分、AI 总结折叠展示（仅在存在 AI 内容时显示）、发剧评、回复、点赞、图片展示与分页；新增只读弹幕及透明度 / 字号 / 区域 / 速度 / 屏蔽词设置并持久化，默认字号 16、显示区域 30%、慢速，按钮显示“弹”。
  - 搜索与弹窗：搜索入口移至首页并移除侧栏搜索项，首页内展开搜索框、直接展示结果并在清空后恢复默认推荐；全应用确认弹窗改为自定义暗色弹窗，不再显示原生来源地址。
  - 数据与稳定性：缓存元数据记录画质与编码；修复推荐与同季封面链接归一化问题并增加加载失败占位；启动时已登录账号自动同步收藏、历史与预约，未登录静默跳过；启动新版本时自动关闭旧实例并打开目标版本。
- **1.0.0**（versionCode 100）：初始 Git 基线，汇总项目已实现功能。
  - 客户端基础：暗色无边框界面、系统托盘、全局快捷键、迷你小窗、窗口位置与尺寸记忆、关闭到托盘，以及版本 / 验证 / 打包脚本。
  - 协议与媒体：匿名设备注册、Medusa v5 请求签名、搜索 / 详情 / 播放 / 首页接口、Spade 密钥解包、SQLite 缓存；MP4 CENC-AES-CTR 解密、加密信令剥离、本地视频缓存与 LRU 清理、127.0.0.1 Range 流代理与流式下载写盘。
  - 内容与本地数据：首页推荐（短剧 / 漫剧 / AI 短剧、今日上新、题材筛选）、搜索、播放页与选集、本地收藏、观看历史、断点续播、搜索历史与清理；收藏夹支持默认分组、新建 / 重命名 / 删除 / 移动与按时间 / 名称升降序排序，收藏页提供小 / 大 / 超大 / 列表四种视图及单击选中 / 双击打开；历史页展示简介、观看进度与单选交互；接入官方 10 个排行榜分组切换、分页与刷新。
  - 账号与同步：扫码登录、DPAPI 加密会话、云端收藏 / 历史 / 预约同步与观看进度上传、设置页账号管理；同步手机端收藏夹分类（云端分类优先、缺失收藏夹自动创建、只增不删）；账号同步保留收藏时间并同步已看分集进度。
  - 播放与辅助：全屏连续播放、选集当前 / 已看 / 未看状态、跨集后台预取并在切集时保留上一集画面；启动、回到前台及进入播放页时自动合并云端观看进度，切集 / 暂停 / 离开播放页时上传最新进度；新增稍后再看、首页 / 排行榜 / 搜索右键菜单、封面观看进度、我的预约上线进度、侧边栏账号与同步状态及全应用删除确认。

## 技术栈

| 层次 | 技术 | 说明 |
| --- | --- | --- |
| 桌面容器 | Tauri 2 | 无边框窗口、系统托盘、窗口状态与全局快捷键 |
| 后端 | Rust（2021 edition，MSVC） | 协议层、请求签名、媒体解密、本地存储与窗口管理 |
| 前端 | React 19 + TypeScript 7 | 页面、组件与类型安全 |
| 构建工具 | Vite 8 + Tailwind CSS 4 | 前端开发与生产构建 |
| 状态与路由 | Zustand + React Router | 应用状态与播放页路由 |
| 本地存储 | SQLite（rusqlite）+ Tauri Store | 收藏、历史、预约、进度与配置持久化 |
| 网络与媒体 | Tokio + reqwest + CENC-AES-CTR | 异步请求、Range 流代理与 MP4 解密 |
| 认证与安全 | Windows DPAPI + 本地会话加密 | 扫码登录、凭据本机加密保存与云端同步 |

## 开发环境

- Windows 10 / 11 x64，已安装 Microsoft Edge WebView2 Runtime
- Node.js 22+、npm
- Rust stable（`x86_64-pc-windows-msvc`）
- Visual Studio Build Tools（C++ 工作负载）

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

```text
hongguo-desktop/
├─ src/                          React 前端
│  ├─ components/                通用组件与播放器界面
│  ├─ pages/                     首页、播放页、收藏、历史、预约与设置等页面
│  ├─ stores/                    状态管理
│  └─ lib/                       接口、事件与工具函数
├─ src-tauri/                    Tauri / Rust 后端
│  ├─ src/                       协议、媒体解密、账号、存储、窗口与实例管理
│  ├─ tests/fixtures/            离线测试固件
│  └─ tauri.conf.json            Tauri 应用配置
├─ scripts/                      开发、检查、验证与打包脚本
├─ docs/screenshots/             README 界面截图
├─ release/                      本地打包输出（Git 忽略）
├─ THIRD-PARTY-NOTICES.md        第三方参考与许可声明
├─ LICENSE                       GPL-3.0 许可证
└─ README.md
```

## 参考项目与致谢

- [beilunyang/openhongguo](https://github.com/beilunyang/openhongguo)（Apache-2.0）：红果匿名 SDK 与协议接口参考
- [sunnysky123/hongguo-web](https://github.com/sunnysky123/hongguo-web)（MIT）：CENC 流解密与 MP4 重写参考
- [Zhaokangbo/hongguo-rust](https://github.com/Zhaokangbo/hongguo-rust)（GPL-3.0）：Tauri 2 桌面端架构与账号协议参考
- [yingyinwu-com/hongguo-tauri](https://github.com/yingyinwu-com/hongguo-tauri)（GPL-3.0）：Tauri 2 功能与协议参考
- [N3urda/hongguoTV](https://github.com/N3urda/hongguoTV)（GPL-3.0）：红果协议与登录流程参考
- [jackotom/hongguo-drama](https://github.com/jackotom/hongguo-drama)（GPL-3.0）：新版书架列表与云端收藏夹接口解析参考

## 许可证

本项目以 GNU General Public License v3.0 发布，详见 [LICENSE](LICENSE) 与 [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md)。
