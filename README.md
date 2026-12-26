# Rustgex

<img src="assets/icon.png" width="104" align="right" alt="Rustgex 应用图标">

Rustgex 是一个用 **Rust 2024 + [gpui-kit](https://gpui-kit.com)** 构建的原生桌面正则表达式可视化调试器。它把正则画成轨道图，在指定起点测试字符串，并按捕获组着色显示匹配；全程离线运行，无需浏览器或账号。界面与交互灵感来自 [Debuggex](https://www.debuggex.com/)。

## 界面

![Rustgex 中文界面：IPv4 地址示例，START 0 / POSITION 11，Result 输入 gateway 192.168.1.42 is online](docs/screenshot-main-zh.png)

*IPv4 地址示例：在 Result 中输入测试字符串，拖动 `POSITION` 圆钮查看当前位置与轨道图状态。*

## 下载

从 [GitHub Releases](https://github.com/qux-bbb/rustgex/releases) 下载最新版：

- `Rustgex-v0.1.0-windows-x64-setup.exe`：Windows x64 安装包（推荐；按用户安装，无需管理员权限，创建开始菜单/桌面快捷方式，并注册 `.rustgex` 文件与 `rustgex://` 分享链接）
- `Rustgex-v0.1.0-windows-x64.exe`：Windows x64 便携版，单文件，无需安装
- `Rustgex-v0.1.0-windows-x64-setup.sha256` / `Rustgex-v0.1.0-windows-x64.sha256`：对应 SHA-256 校验文件

当前版本为 **v0.1.0**。需要从源码构建时，见 [开发与构建](docs/DEVELOPMENT.md)。

## 快速使用

1. 运行安装包安装 Rustgex（或直接运行便携版 `Rustgex-v0.1.0-windows-x64.exe`）；应用会自动载入一个示例。
2. 在上方正则编辑框输入表达式，在下方 Result 编辑框输入测试字符串；轨道图、匹配结果和捕获组会即时更新。
3. 拖动 `POSITION` 圆钮改变位置；先把它拖开露出 `START`，再拖动 `START` 改变匹配起点。
4. 在风味下拉框选择 JavaScript / Python / PCRE，按需勾选标志；点击 `图示` / `文本` 切换轨道图与 AST 文本。
5. 顶栏可打开示例库、速查表、代码片段、快捷键与关于；应用内点击 `打开链接`（或按 `Ctrl + Shift + O`）可以粘贴并还原别人发来的分享链接。

常用快捷键：`Ctrl + L` 示例库 · `Ctrl + O` 打开 `.rustgex` 文档 · `Ctrl + Shift + O` 打开分享链接 · `Ctrl + S` 保存 · `F1` 速查表。

## 更多文档

- [功能与使用指南](docs/USAGE.md)：完整功能、操作细节、快捷键、命令行、文件格式与详细截图
- [开发与构建](docs/DEVELOPMENT.md)：环境要求、构建命令、项目架构、测试与致谢
- [与 debuggex.com 的关系与差异](docs/DEBUGGEX.md)
- [MIT License](LICENSE)

本项目是对 Debuggex 核心工作流的独立原生重制，不是原站代码、素材或后端的打包；原站及其素材版权归原作者所有。
