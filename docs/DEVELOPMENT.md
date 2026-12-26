# Rustgex 开发与构建

本文档面向想从源码构建、阅读架构或参与开发的读者。使用方式与功能细节见 [功能与使用指南](USAGE.md)。

## 环境与构建

环境：Windows 10/11，Rust 工具链支持 edition 2024（已在 `rustc 1.100.1` / `cargo 1.100.1` 上实测）。仓库带 `Cargo.lock`，首次构建会编译 GPUI 依赖。

```powershell
# 开发版（首次构建约数分钟）
cargo build -p rustgex-app
.\target\debug\rustgex.exe

# 发布版
cargo build --release -p rustgex-app
.\target\release\rustgex.exe

# 安装包（需要 NSIS 3 的 makensis.exe）
.\packaging\build-installer.ps1

# 若 makensis 不在 PATH 或默认安装位置，可显式指定
.\packaging\build-installer.ps1 -MakeNSIS 'C:\Program Files (x86)\NSIS\makensis.exe'
```

也可以 `cargo run -p rustgex-app`。Windows 发布构建隐藏控制台窗口，产物为 `target\release\rustgex.exe`。

安装包由 NSIS 3 生成，输出 `dist\Rustgex-v<版本>-windows-x64-setup.exe` 与对应的 `.sha256`。当前版本为按用户安装（安装到 `%LOCALAPPDATA%\Programs\Rustgex`，无需管理员权限），会创建开始菜单和桌面快捷方式、注册 `.rustgex` 文件与 `rustgex://` 分享链接协议，并提供控制面板卸载项；卸载不会删除 `%APPDATA%\rustgex` 下的用户数据。`dist/` 不纳入 Git。

## 架构

```text
crates/
  rustgex-core/            纯逻辑，无 GUI 依赖，可独立测试
    src/language.rs         Language（english / chinese）及本地化辅助函数
    src/parser.rs          可视化友好 AST 解析器（环视、量词、内联标志、转义…）
    src/diagram.rs         Fragment/AST → 轨道布局 → SVG；标签与字体随 Language 本地化
    src/matcher.rs         regress / fancy-regex 编译、起点锚定匹配、全局匹配列表与捕获
    src/samples.rs         18 个中英双语离线示例（START 均为 0，测试串内至少有一个匹配）
    src/snippets.rs        JavaScript / Python / PCRE(PHP) 代码片段（中英文注释与提示）
    src/cheatsheet.rs      中英双语速查表数据
    src/lib.rs             analyze() / analyze_language() 汇总入口
  rustgex-app/             gpui-kit 1.1 桌面应用（bin: rustgex）
    build.rs                Windows 资源编译：嵌入应用图标（embed-resource）
    rustgex.rc              资源脚本：1 ICON "../../assets/icon.ico"
    src/main.rs            应用启动、本地化窗口标题、全局快捷键绑定
    src/app.rs             页面、编辑、语言切换、双柄滑块、全局预览、视口、菜单、弹层和交互
    src/doc.rs             文档（含 language / sample_id）、分享链接、CLI 打开、自动保存
    src/raster.rs          SVG → RenderImage（含 RGBA→BGRA 修正与像素上限）
    src/theme.rs           应用配色
packaging/
  rustgex.nsi               NSIS 安装脚本（按用户安装、快捷方式、文件/URL 关联与卸载）
  build-installer.ps1       读取版本、调用 makensis 并生成安装包与 SHA-256
```

`gpui-kit` 是唯一直接声明的 UI 框架依赖，统一提供 GPUI、GPUI Base、GPUI Component、Lucide 图标资源；没有另外直接依赖 `gpui` 或 `gpui-component`。`embed-resource` 只是构建期依赖，用于把 `assets/icon.ico` 写入 Windows 可执行文件。`resvg` 只用于把图模型生成的 SVG 转成 GPUI 的位图源。

## 测试与验证

```powershell
cargo test -p rustgex-core -p rustgex-app
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
cargo build --release -p rustgex-app
```

当前共 **51 项自动化测试**（39 core + 12 app）：

- **rustgex-core（39）**：解析器、命名组/捕获计数、布局/SVG、中文图示标签与 AST 大纲、匹配起点语义、JavaScript/Python/PCRE 三种风味的全局匹配与 Unicode 字符索引、零宽匹配、`hel{2}o`/`hello` 在起点不匹配时仍保留全局预览、标志与回溯引用、中英文代码片段、18 个示例的 `start_at` 全部为 0 且整串至少有一个非空匹配、18 个示例双语元数据完整性、48 条速查表中文释义完整性、语言 serde 小写序列化、步进 NFA 的字面量/`{2}` 重复/分组/交替/字符类进度位置与相对 START 偏移、活动原子集合与接受态、多条活动 NFA 路径同时标记、轨道图活动原子竖线/接受态圆环、字符类成员展开与量词排版。
- **rustgex-app（12）**：`doc` 8 个（分享链接回环、从整条 `rustgex --open` 命令/引号/聊天文本中提取链接、语言/示例字段保留、旧文档缺字段兼容、文件名 slug、匹配位置字段清理、“起点不写入会话/分享链接”“旧 start_at 可读但不再写回”）；`app` 4 个（示例识别在中英文间保持、默认标题/说明哨兵双向本地化、示例库中英文与分类搜索、双柄滑块指针位置映射与边界夹取）。

在 Windows 原生窗口中，debug 与 release 构建都进行过人工烟测，覆盖实时编辑与错误提示、示例库与语言切换、双圆钮滑块与 Result 光标联动、轨道图活动标记、SVG 导出、文件对话框、分享链接生成与应用内打开、`.rustgex` 读写、会话恢复等流程。

安装包以静默模式实测过安装与卸载：安装后的 `rustgex.exe` 与发布版 SHA-256 一致，开始菜单/桌面快捷方式、`.rustgex` 文件关联、`rustgex://` URL 协议及 HKCU 卸载项均正确创建并在卸载后清理。

## 第三方与致谢

- [Debuggex](https://www.debuggex.com/)：原始在线可视化正则测试器的交互与视觉灵感；原站及其素材版权归原作者所有，本项目不包含或再分发其代码。
- [gpui-kit](https://gpui-kit.com) / [longbridge/gpui-kit](https://github.com/longbridge/gpui-kit)（Apache-2.0）：GPUI 套件与组件。
- [resvg / usvg](https://github.com/linebender/resvg)：SVG 渲染（MPL-2.0）。
- [regress](https://github.com/jneckles/regress)（MIT）：ECMAScript 正则引擎。
- [fancy-regex](https://github.com/fancy-regex/fancy-regex)（MIT）：支持回溯、环视和反向引用的 Rust 正则引擎。
- [rfd](https://github.com/PolyMeilex/rfd)（MIT）：原生文件对话框。
- [NSIS](https://nsis.sourceforge.io/)（zlib/libpng 许可）：生成 Windows 安装包。

Rustgex 本身以 [MIT License](../LICENSE) 发布。
