# Rustgex — Debuggex 的原生 Rust / GPUI Kit 复刻

<img src="assets/icon.png" width="104" align="right" alt="Rustgex 应用图标">

一个用 **Rust 2024 + [gpui-kit](https://gpui-kit.com) 1.1** 实现的桌面正则可视化调试器，复刻 [Debuggex](https://www.debuggex.com/) 的核心体验：**把正则画成轨道图，在指定起点测试字符串，按捕获组着色显示匹配**。整个应用离线运行，不依赖浏览器或账号。

![Rustgex 主界面](docs/screenshot-main.png)

![Rustgex 中文界面](docs/screenshot-main-zh.png)

## 功能

- **应用图标**：蓝底金色轨道的圆角方形图标，中间是奶油色 `.*` 正则 token，右侧是洋红色接受态圆点。`assets/icon.svg` 是矢量母版，`assets/icon.png` 是 512px 预览，`assets/icon.ico` 含 16/24/32/48/64/128/256px 多尺寸；`assets/generate_icon.py` 可重新生成光栅资产。Windows 构建通过 `crates/rustgex-app/build.rs` 与 `rustgex.rc` 将图标嵌入可执行文件的资源 ID 1，GPUI 的 Windows 后端启动时用 `LoadImageW` 读取它，资源管理器、标题栏、任务栏与 Alt+Tab 都显示同一图标。

### 中英文界面切换

- 顶栏右侧的 **`EN` / `中文`** 分段开关一键切换，不需要重启。
- 切换立即作用于：全部导航与按钮、提示条与 Toast、图示标签（如“捕获组 / Group”“词边界 / word boundary”“一个数字 / digit”）、结果行、匹配高亮图例、文本模式 AST 大纲、示例库标题/说明/分类、速查表、代码片段中的注释与提示、快捷键说明、关于页、编辑详情页，以及原生窗口标题和保存/导出对话框标题。
- 切换语言时，内置示例的标题与说明会自动换成当前语言；你手动编辑的标题、说明和自定义正则不会被改写。
- 正则本身、标志字母、测试字符串、示例的测试用例文本与代码标识符保持原样，避免翻译破坏可执行语义。
- 语言偏好写入 `%APPDATA%\rustgex\session.json`（`"language": "english"` 或 `"chinese"`），重启后保持；也随 `.rustgex` 文档和分享链接保存。旧文档缺少 `language` 字段时仍可正常打开。

### 正则可视化

- 自研的 Debuggex 风格轨道图：从左到右阅读，实心黑点出发，空心圆接受。
- 支持字面量、字符类（`[a-z]`、`\d`、`\w`、`\p{...}`）、`.`、锚点、捕获/非捕获组、命名组、环视、原子组、分支、量词（`? * + {m,n}`，贪婪 / 惰性 / 占有）、反向引用、内联标志。
- 捕获组使用蓝 / 粉 / 紫 / 橙 / 棕 / 青六色标识；量词在图上显示次数、循环回边和方向箭头。
- `图示 / Visual` 与 `文本 / Text` 一键切换：文本模式显示解析后的本地化 AST 大纲。
- 视口内缩放与滚动：`−` / `+` 调整到 15%–300%，点百分比或 `适应 / Fit` 恢复视图；高图可垂直滚动。
- 画布由 SVG 生成并用 `resvg` 光栅化，可原样 **导出 SVG / Export SVG**。

### 实时测试

- 正则与测试字符串都是真实的多行文本编辑器（`gpui-component` 的 `Textarea`），输入即更新图与匹配结果。
- 测试串下方的手柄完全按 Debuggex 的视觉与叠放实现：**两个都是带黑色 `▲` 与下方标签的白色圆钮**，分别标 `START` / `起点`（`Start At`）和 `POSITION` / `位置`（网页源码中的 `Step` 手柄）。默认两者重合时较宽的 `POSITION` 盖住 `START`，此时直接拖动可见的 `POSITION` 只移动位置读数，**匹配结果保持 `Matches`**；先把它拖开露出 `START`，再拖 `START` 才会改变匹配起点。右侧读数分别为 `Start / 起点` 与 `Position / 位置`。
- 起点判定与网页版一致：只有存在一个**恰好从黑三角位置开始**的匹配时才显示 `匹配 / Matches`；例如 `hel{2}o` 配 `hello`，黑三角在 0 时匹配，在 1 时结果不匹配。
- **位置是临时视图状态（与官网一致）**：官网的 `startAt`/`pos` 不写入历史状态，刷新或打开分享链接都会回到 0。本应用同样在启动（包括 `--open` 与旧会话恢复）、用“打开”载入 `.rustgex`、打开分享链接时把 `START` 与 `POSITION` 重置为 0；会话、`.rustgex` 与分享链接都不再写入起点。加载示例（快捷示例 / 示例库）则保留当前两个手柄位置，只按新测试串长度夹取，对应官网 `setExample` 不重置滑块。
- **无需终端的分享链接打开**：收到 `rustgex://open?d=…`（或旧式 `https://rustgex.local/open?d=…`）时，在应用内点顶部「打开链接」或按 `Ctrl + Shift + O`，粘贴后按 Enter / 点「打开」即可；若链接已在剪贴板，直接点「粘贴并打开」一次完成。对话框能从整条 `rustgex --open "…"` 命令、引号/尖括号或聊天文本中提取链接，非法内容会在框内标红提示，链接只在本地解码。
- **Result 光标联动（官网 `changeCursor` 规则）**：在 Result / 测试字符串编辑框内点击、拖选或用方向键移动光标时，`POSITION` 圆钮、位置读数与两钮之间的洋红色区间会跟随光标的字符位置移动；在测试框里打字时光标前进，`POSITION` 也同步前进。拖动 `START` 圆钮时，Result 中 `[0, START)` 前缀以官网 Ace `ds-marker` 风格的灰色底纹标出；它只是文本背景标记，不是真实选区，不移动编辑器光标或改变选区，`POSITION` 圆钮保持原位。修改 Result 内容时，`POSITION` 仍按光标→位置规则实时跟随（`START` 数值只在文本变短时按长度夹取），不会因前缀标记而停住。拖动 `POSITION` 圆钮时选择折叠为光标并同步到对应字符位置（测试编辑器保持焦点，光标可见），与官网的“光标/位置”双向联动一致。真实文本选区底色统一使用官网的灰色 `#D7D7D7`（全局 `Theme.colors.selection`，`Textarea` 每帧读取），前缀底纹也使用同一灰色。正则输入框会在**每个**当前活动的 NFA 状态原子入口画一条**洋红色竖线**，接受态还会在正则末尾画线；当 `+` / `*` 的循环让多条 NFA 路径同时存活时，这些竖线会同时出现（例如邮箱示例 `START=9`、`POSITION=31` 时，第二字符类、转义点号、第三字符类和末尾同时显示），方向与官网正则输入框中的粉色状态标记一致；所有线在 14px 文本行内垂直居中，不贴着编辑框上沿。光标与进度不属于匹配判定，`START` 和结果不变。
- **Result 编辑框内联匹配高亮（对齐官网）**：所有非空的全局匹配区间会直接在 Result 文本框里铺上暖黄色底色（约 `#ffeb99`），所以即使结果行显示“不匹配”，`hello.rust@example.com` 这样的匹配仍会在原文本中显眼标出；下方独立的“匹配高亮”预览条与捕获组图例继续保留，作为更细的分解。高亮是 `Textarea` 的文本装饰区间，会随输入、换行、Unicode 字符编辑与撤销重做自动调整，不影响选区、光标或复制。
- **轨道图活动状态标识（对齐官网）**：同一份部分 NFA 状态还会驱动铁路图本身：当前步所有活动的字面量/字符类/点号等原子，都会在其轨道节点的**入口边界**画一条**洋红色竖线**——也就是该 token 开始之前，而不是穿过字形中心。共享字面量方框里，标记落在两个字符之间：`hel{2}o` 配 `hello` 时，`POSITION 1` 的竖线在 `he` 方框内 `h` 与 `e` 之间，`POSITION 2` 在 `l` 方框左侧内边距处，`POSITION 4` 移到 `o` 方框入口，`POSITION 5` 时节点竖线消失、右侧终点圆变成**洋红填充、黑色描边**的圆环。随着 Result 光标或 `POSITION` / `START` 圆钮变化，轨道图会同步重绘；同时有多个活动原子时各自都会标出。
- **字符类与量词排版（对齐官网）**：字符类方框不再拼原始 `[a-zA-Z0-9._%+-]`，而是像官网那样去掉外层方括号、把成员以单空格分开并把范围展开成 `a - z A - Z 0 - 9 . _ % + -`；`\d`、`\p{L}` 等简写仍保持一个转义字形。`+` / `*` 的回环不额外写数量文字；显式次数（`{4}`、`{2,5}`、`{2,}` 等）放到回环下方，其中 `{2,}` 英文显示 `2+ times`、中文显示 `至少 2 次`，不再挤在节点标签上方。
- 这些标识由可视化 AST 编译出的轻量 NFA 近似计算（`crates/rustgex-core/src/stepper.rs` 与 `diagram.rs` 的 atom hits），不参与实际匹配；锚点/环视按零宽处理、反向引用按单个字符前进。NFA 没有活动状态时（例如邮箱串读到末尾、路径在空格处失败），**正则输入框的进度线和轨道图的活动标记都不会绘制**，不会误停在正则开头。真实引擎仍是 `regress` / `fancy-regex`。
- 结果行显示 `匹配 / Matches`、`不匹配 / Does not match`、`空匹配 / Empty match`、`未运行 / Not run`，并给出引擎错误信息。
- **全局匹配预览**：与网页版一样，Result 编辑框内联黄色高亮每一段非空匹配，下方预览条也高亮测试串中从左到右的全部非重叠匹配（不只是起点处的那一个）；即使起点不匹配、结果行为 `不匹配`，其他位置已有的匹配仍然高亮。完整匹配在预览条中为淡绿色底，捕获组按嵌套层级着不同颜色，空格、换行、制表符与零宽匹配（绿色小竖条）可见；同时给出每个组的捕获文本与未参与匹配的组。只有 `START` 影响结果与代码片段，`POSITION`（Step）不影响。当 `POSITION` 位于 `START` 右侧时，两钮之间的滑轨以**洋红色**显示（对应网页版 powerSlider 的 `START→POSITION` 区间）。`POSITION` 的状态进度同时体现在正则输入框的洋红色原子进度条、轨道图内的洋红色活动节点竖线和接受态圆环上；滑轨未覆盖的左右两段与官网一致为深灰色，`START`–`POSITION` 已覆盖区间为洋红色。轨道图仍是本项目自有的可视化布局，并非复制原站 D3 内部布局。
- 无效正则在图视口和结果行给出清晰错误，不会崩溃。

![Result 光标联动与轨道图活动标识：`hel{2}o` 配 `hello`，Result 光标移到 `he` 后，POSITION 为 2、START 仍为 0，洋红色区间为 0–2，正则输入的洋红色进度线与轨道图 `l` 节点的洋红色竖线同时标出当前活动原子，结果保持匹配](docs/screenshot-slider-zh.png)

![POSITION 1 的入口边界对齐：在共享的 `he` 方框里，洋红色竖线位于 `h` 与 `e` 之间，而不是压在 `e` 字形上](docs/screenshot-step1-zh.png)

![邮箱示例（起点 0、位置 0）：Result 文本框内用黄色直接高亮 `hello.rust@example.com`，轨道图把字符类展开为 `a - z A - Z 0 - 9 . _ % + -` 等字形，`+` 回环不再多写一行数量，只有 `{2,}` 在回环下方写“至少 2 次”](docs/screenshot-email-zh.png)

![同一邮箱示例把 POSITION 移到 44/44（Result 光标在末尾）：NFA 已无活动状态，正则输入框不再画洋红进度线，轨道图也不画活动节点；Result 编辑框里的黄色匹配高亮仍保留](docs/screenshot-email-end-zh.png)

![邮箱示例的多路径状态（START 9 / POSITION 31）：拖动 POSITION 圆钮后 Result 光标跟随到 `.com` 之后，结果匹配；正则输入框在第二字符类、点号、第三字符类与末尾同时画四条洋红线，轨道图对应三个活动节点与洋红接受圆环](docs/screenshot-email-multi-zh.png)

### 三种正则风味

| 风味 | 引擎 | 支持的标志 |
| --- | --- | --- |
| JavaScript | [`regress`](https://crates.io/crates/regress) 0.12（ECMAScript 语法） | `i` 忽略大小写、`m` 多行锚点、`s` 点匹配换行 |
| Python | [`fancy-regex`](https://crates.io/crates/fancy-regex) 0.22（Rust 回溯引擎） | `i`、`m`、`s`、`x`（忽略空白与注释） |
| PCRE | 同上 | `i`、`m`、`s`、`x` |

> **范围说明**：JavaScript 与 Python/PCRE 的匹配分别由 `regress` 与 `fancy-regex` 完成，不嵌入 CPython 或 PCRE2 运行时。常见语法、环视、反向引用均可用；递归、条件组、`\K` 等少数方言专属结构能在图中作为 `construct` 显示，但引擎可能报“不支持”。源码片段同样以起点锚定方式生成（JavaScript sticky、Python `pattern.match(text, start)`、PHP `\G`）。

### 离线资料与工作流

- **示例库 / Pattern Library**：18 个带中英文说明与可匹配测试串的示例，可按分类筛选或用中英文关键词搜索（中文界面搜 `日期` 或英文 `date` 都能找到 ISO date），点击即加载。全部示例像官网一样以 `START 0 / POSITION 0` 打开；测试串可能在前缀后才出现匹配，此时初看是“不匹配”，把露出的 `START` 拖到匹配起点即可看到 `匹配`。
- **速查表 / Cheatsheet**：六类语法速查（字符/组、量词、简写、锚点、环视与修饰、标志），释义随界面语言切换，标志列表随当前风味显示。
- **代码片段 / Code Snippet**：按当前风味、标志与黑三角起点位置生成可粘贴代码；注释和“无匹配”提示随界面语言切换，复制后 Toast 提示。
- **Share**：把标题、描述、正则、风味、标志和测试串编码成自包含的 `rustgex://open?d=…` 链接；可从命令行恢复。起点不入链接，打开后归 0。
- **Save / Open**：读写 `.rustgex` JSON 文档；另有 SVG 导出。
- **自动保存**：会话保存到 `%APPDATA%\rustgex\session.json`，下次启动恢复上次编辑的正则、测试串、标题与语言；两个手柄的位置不恢复（下次启动归 0）。首次启动为 START 0 的 ISO date 示例，需要把 `START` 移到日期开头才显示 `匹配`。
- **编辑详情**：点击标题打开弹层，修改标题和说明（中文界面下显示本地化标签与默认值）。

![Pattern Library](docs/screenshot-library.png)

![中文示例库](docs/screenshot-library-zh.png)

![Code Snippet](docs/screenshot-code.png)

![中文代码片段](docs/screenshot-code-zh.png)

## 构建与运行

环境：Windows 10/11，Rust 工具链支持 edition 2024（已在 `rustc 1.100.1` / `cargo 1.100.1` 上实测）。仓库带 `Cargo.lock`，首次构建会编译 GPUI 依赖。

```powershell
# 开发版（首次构建约数分钟）
cargo build -p rustgex-app
.\target\debug\rustgex.exe

# 发布版
cargo build --release -p rustgex-app
.\target\release\rustgex.exe
```

也可以 `cargo run -p rustgex-app`。Windows 发布构建隐藏控制台窗口。

### 打开文件或分享链接

不需要终端也可以还原别人发来的链接：

1. 点击顶部 **打开链接 / Open link**（快捷键 `Ctrl + Shift + O`）。
2. 粘贴 `rustgex://open?d=…` 链接（整条 `rustgex --open "…"` 命令、带引号的链接或整段聊天文本也能识别），按 Enter 或点 **打开**。
3. 如果链接已经在剪贴板里，直接点 **粘贴并打开 / Paste & open**。

链接只在本地解码，不会联网；非法或为空的内容会在对话框内提示，不会替换当前正则。命令行方式继续可用：

```powershell
.\target\release\rustgex.exe --open .\examples\iso-date.rustgex

# 分享链接用引号包住
.\target\release\rustgex.exe --open "rustgex://open?d=..."
```

`--open`（或 `-o`）接受 `.rustgex` / JSON 文件、`rustgex://open?d=…` 链接，或仅含该链接的文本文件。没有 `--open` 时恢复上次自动保存的会话（两个手柄仍归 0）。

### `.rustgex` 文档格式

```json
{
  "version": 1,
  "title": "ISO date",
  "description": "Named groups for year, month and day.",
  "pattern": "(?<year>\\d{4})-(?<month>\\d{2})-(?<day>\\d{2})",
  "test": "release 2026-12-23 stable",
  "flavor": "javascript",
  "flags": { "ignore_case": false, "multiline": false, "dotall": false, "ignore_whitespace": false },
  "language": "chinese",
  "sample_id": "date"
}
```

`language` 与 `sample_id` 是可选的扩展字段，旧文档没有它们也能打开。`language` 取 `"english"` 或 `"chinese"`；通过 `--open` 打开显式带语言的文档时采用文档语言，否则沿用上次会话保存的语言偏好。`sample_id` 只记录文档来自哪个内置示例：当正则与风味仍与该示例一致时，切换界面语言会同步更新示例标题与说明；手动编辑正则或保存“编辑详情”后会清除它，自定义文案不会被覆盖。未带 `sample_id` 的旧示例文档会按正则、风味和标题/说明自动识别。

旧版本文档可能带有 `"start_at"` 字段（Unicode 标量下标，不是字节偏移）；现在仍能兼容读取，但会被忽略，重新保存时会省略该字段。新文档不包含起点位置。

## 快捷键

| 快捷键 | 作用 |
| --- | --- |
| `Ctrl + S` | 另存 `.rustgex` 文档 |
| `Ctrl + O` | 打开 `.rustgex` 文档 |
| `Ctrl + Shift + O` | 打开分享的正则链接 |
| `Ctrl + L` | 打开示例库 / Pattern Library |
| `F1` 或 `Ctrl + Alt + H` | 打开速查表 / Cheatsheet |
| `Ctrl + Shift + C` | 复制代码片段（文本编辑器未占用该组合时） |
| `Esc` | 关闭当前弹层 |
| 拖动已露出的 `START` / 起点圆钮 | 改变匹配起点（影响结果与代码片段），并在 Result 中绘制 `[0, START)` 灰色前缀标记（不移动光标/选区）；`POSITION` 保持原位 |
| 拖动 `POSITION` / 位置（Step）圆钮 | 移动位置读数、洋红色区间与 Result 光标（不影响匹配结果；两钮重合时它盖在 `START` 上） |
| 点击 `图示` / `文本`（`Visual` / `Text`） | 切换轨道图 / AST 文本模式 |

## 与 debuggex.com 的关系与差异

这是对 Debuggex 核心工作流的**独立原生重制**，不是原站代码、图案或后端的打包：

- 保留：蓝色顶栏 + 灰色子栏的 Bootstrap 年代视觉语言、浅绿提示条、灰卡片、琥珀色字面量框与浅紫/蓝助手框、淡色连接线、网页同款的白色双圆钮手柄（`▲ START` / `▲ POSITION`，默认 `POSITION` 在上遮住 `START`）、两钮之间的洋红色区间、预览显示全部全局匹配、匹配从 `START` 位置开始、`Matches / Does not match starting at the black triangle slider` 的交互语义。
- 因离线桌面形态调整：顶栏的 Pricing / Blog / Tutorial / Login 换成可用的 Library / Cheatsheet / Code Snippet / Shortcuts / About，并在右侧增加 `EN | 中文` 语言开关；原站账号、付费计划、远程 Embed 和云端 Library 不在范围内。图谱与示例库均由本项目独立实现。
- 改进：中英文完整界面与本地化示例/速查表/图示标签、示例库内置中英文搜索与分类、原生编辑体验、缩放/平移、彩色匹配预览、导出 SVG、文档保存与分享链接、会话自动恢复。
- 图谱是面向可视化的独立轨道布局，**不是**逐像素或逐路径复刻原站 D3 引擎的内部 NFA 布局；极复杂表达式可能比原站更高，可在视口中滚动或用 `−` 缩小。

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
    src/theme.rs           取自 Debuggex 视觉语言的配色
```

`gpui-kit` 是唯一直接声明的 UI 框架依赖，统一提供 GPUI、GPUI Base、GPUI Component、Lucide 图标资源；没有另外直接依赖 `gpui` 或 `gpui-component`。`embed-resource` 只是构建期依赖，用于把 `assets/icon.ico` 写入 Windows 可执行文件。`resvg` 只用于把图模型生成的 SVG 转成 GPUI 的位图源。

## 测试与验证

```powershell
cargo test -p rustgex-core -p rustgex-app
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
cargo build --release -p rustgex-app
```

覆盖点：39 个核心测试（解析器、命名组/捕获计数、布局/SVG、中文图示标签与 AST 大纲、匹配起点语义、JavaScript/Python/PCRE 三种风味的全局匹配与 Unicode 字符索引、零宽匹配、`hel{2}o`/`hello` 在起点不匹配时仍保留全局预览、标志与回溯引用、英文与中文代码片段、18 个示例的 `start_at` 全部为 0 且整串至少有一个非空匹配并能在该位置锚定命中、18 个示例双语元数据完整性、48 条速查表中文释义完整性、语言 serde 小写序列化、步进 NFA 的字面量/`{2}` 重复/分组/交替/字符类进度位置与相对 START 偏移、活动原子集合与接受态、多条活动 NFA 路径同时标记、轨道图活动原子竖线/接受态圆环以及注释不占用原子序号的对齐、字符类成员去括号展开与 `2+ times`/`至少 2 次` 等显式量词位于回环下方的排版）+ 12 个应用测试（`doc` 8 个：分享链接回环、从整条 `rustgex --open` 命令/引号/聊天文本中提取链接、语言/示例字段保留、旧文档缺字段兼容、文件名 slug、匹配位置字段清理，以及“起点不写入会话/分享链接”“旧 start_at 可读但不再写回”等；`app` 4 个：示例识别在中英文间保持、默认标题/说明哨兵双向本地化、示例库中英文与分类搜索、双柄滑块指针位置映射与边界夹取）。

已在 Windows 原生窗口中进行人工烟测（debug 与 release 两个构建）：启动、实时编辑正则（含无匹配与非法括号错误）、加载 Library / 快捷示例、Python `i` 标志、双圆钮滑块、图示↔文本切换、速查表（含 `Ctrl + Alt + H`）、`Ctrl + L` 打开示例库、代码片段复制到真实剪贴板、分享链接生成、关于、编辑详情保存标题、`Ctrl + S` 打开原生保存对话框、`--open examples\repeated-word.rustgex` 载入示例、页面滚动与图视口滚动。双圆钮对照烟测（Python，`hel{2}o` 配 `hello`）：把手动保存了 `start_at: 2` 的旧会话放入 `%APPDATA%\rustgex\session.json` 后启动，读数仍为 `START 0 / POSITION 0`，结果 `匹配`；把可见的 `POSITION` 拖到 1 后读数变为 `起点 0 / 位置 1`，两钮分离并出现洋红色区间，结果**仍是 `匹配`**；再拖露出的 `START` 到 1 后变为 `起点 1 / 位置 1`，`START` 被 `POSITION` 盖住，结果变为 `不匹配`，预览仍高亮 `hello`，同时会话文件里已不再包含 `start_at`。在 `START 1 / POSITION 1` 时用 Library 加载“电子邮箱地址”，两个读数保持 `起点 1 / 位置 1` 且只按新测试串长度夹取（结果按新正则从 1 开始判定为不匹配，预览仍显示全局匹配）；关闭并重启后两个手柄都回到 `0 / 0`。Result 光标联动烟测：在 release 的 `hel{2}o` / `hello` 中点击 Result 取得焦点后按 `Home`、`→`、`→` 把光标移到 `he` 后，滑钮读数变为 `起点 0 / 位置 2`，两钮间洋红色区间为 0–2，预览仍高亮全部 `hello`，正则输入框中的洋红色进度条停在 `l`，同时轨道图中 `l` 方框的入口边界（左侧内边距）出现洋红色竖线。另从 `Home` 只按一次 `→` 到 `位置 1 / 5` 时，竖线落在共享 `he` 方框内 `h` 与 `e` 之间（与官网截图一致，不再压在 `e` 字形上）；继续按 `→` 到 `位置 4 / 5` 时竖线移到 `o` 方框入口，到 `位置 5 / 5` 时节点竖线消失、右侧终点圆变成洋红填充加黑色描边的圆环；点击编辑框末尾时读数先到 `位置 5 / 5`，方向键按 `←` 后又回到 `位置 4 / 5`。在 debug 中同样移到位置 2 后按 `Ctrl+L` 加载“电子邮箱地址”，读数保持 `位置 2 / 44`（`START 0 / 44`）、光标重置到新测试串第 2 个字符、进度条停在开头字符类，证明程序化 `setValue`/加载示例不会把 POSITION 拉回 0。干净的 release 首次启动展示 ISO date 示例，`START 0 / POSITION 0`、结果不匹配，正则进度条停在开头 `(`，预览已高亮后面的日期与三个捕获组，把 `START` 移到 8 即显示匹配。另用 `(\w+)` 配 `one two three` 验证三处全局匹配全部高亮。双语烟测重点：从顶栏点击 `中文` 后主界面、窗口标题、图示标签（捕获组、词边界、任选其一、重复次数等）、结果行、高亮图例、示例库、速查表、代码片段、关于页均立即切换；加载“连续重复的单词”后标题为本地化文案；关闭并重启后仍为中文且示例标题保持中文；再点 `EN` 后标题恢复为 `Repeated word` 且图示标签恢复英文。应用图标烟测：`ExtractAssociatedIcon` 从 debug 与 release 的可执行文件均提取到 32×32 图标，原生窗口截图标题栏显示蓝底金色轨道、`.*` token 与洋红终点圆的新图标。邮箱对照烟测（JavaScript，`[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}`，测试串 `Contact: hello.rust@example.com for support.`）：release 在 POSITION 0 时结果为不匹配，Result 文本框已直接黄色高亮 `hello.rust@example.com`，字符类展开为 `a - z A - Z 0 - 9 . _ % + -`，前两个 `+` 回环没有数量文案，`{2,}` 在回环下方显示“至少 2 次”，正则输入框进度线停在开头字符类；点击 Result 末尾按 `End` 后 `起点 0 / 位置 44`，NFA 无活动状态时正则输入框与轨道图都不再显示洋红标记，黄色高亮保持不变；debug 与 release 对照一致。文件对话框回归（修复点击“导出 SVG”闪退）：根因是同步 `rfd::FileDialog` 在 GPUI 鼠标事件回调内阻塞并泵消息，35 ms 的 Result 光标轮询这时再次 `this.update` 整个 App，触发 `RefCell already borrowed` panic。导出 SVG、保存文档、打开文档三处都改为 `rfd::AsyncFileDialog` + `cx.spawn_in`，对话框在工作线程运行，选中路径后再回主线程写文件并显示提示。debug 实测导出对话框保持打开时进程存活，成功写出 14,023 字节 SVG（以 `<svg` 开头、`</svg>` 结尾、无 `NaN`），保存 `exports\regex.rustgex`（442 字节）并重新打开均正常；release 实测导出对话框打开、成功写出同字节数有效 SVG，全程 `stderr` 为空、无 panic。官方录屏对照（25.5 秒）：把 `POSITION` 圆钮从末尾拖到 `.com` 之后时，官网 Result 光标跟随圆钮，正则输入框同时出现第二字符类、点号、第三字符类与末尾四条洋红线，轨道图对应三个活动节点和洋红接受圆环；debug 用同一邮箱示例设 `START=9 / POSITION=31` 实测，结果 `匹配`，光标位于 `.com` 之后，正则输入框显示四条洋红线，轨道图显示三个活动节点与接受圆环，与录屏一致；`hel{2}o`/`hello` 等单路径的单线行为仍保持。START 前缀标记对照（新参考图 + 官网 Ace 源码）：官网的 `ds-marker` 是编辑器文本标记而不是选区，不移动光标；本应用改用 `TextDecoration` 在 Result 中为 `[0, START)` 绘制灰色底纹（与真实选区同色 `#D7D7D7`），拖动 `START` 不再改变光标/选区或 `POSITION`。debug 邮箱示例拖出 `START 5 / POSITION 31` 后结果 `不匹配`、前缀灰底正确；随后修改 Result 文本，字符数由 44 变为 45，`POSITION` 按编辑器光标更新（程序化替换回到 0，正常键入时落在输入点），前缀标记与滑轨随新文本刷新；滑轨未覆盖段为深灰，START–POSITION 为洋红。分享链接应用内打开烟测（新增）：debug 工具栏「打开链接」弹出「打开分享链接」对话框并自动聚焦输入框；粘贴 `Share Link Test` 的 `rustgex://open?d=…` 链接后点「打开」，标题“Share Link Test”、说明、正则 `hel{2}o`、测试串 `hello`、匹配结果与 `0/5` 滑轨全部正确还原，弹层自动关闭；输入 `not a link` 时输入框红边并显示“无法打开链接：Not a rustgex share link”，当前文档保持不变。分享弹层的新说明文字（推荐对方用「打开链接」/`Ctrl+Shift+O`，无需终端）在 820px 弹层内完整显示；链接解析单测覆盖旧式 `rustgex --open "…"` 命令、尖括号、中文引号、聊天文本与 `https://rustgex.local/open?d=…` 别名，应用测试数变为 12（总计 51）。应用品牌改名烟测：debug 启动后窗口标题为“Rustgex — 可视化正则测试器”，顶栏品牌与关于页底部品牌均为 Rustgex；关于页对原版 Debuggex 的历史介绍、版权署名与 README 中的对比说明保持不变。结束验证时窗口已关闭，测试会话已清理，并保留用户当时的 `HTTP 网址` 示例会话。

## 第三方与致谢

- [Debuggex](https://www.debuggex.com/)：原始在线可视化正则测试器的交互与视觉灵感；原站及其素材版权归原作者所有，本项目不包含或再分发其代码。
- [gpui-kit](https://gpui-kit.com) / [longbridge/gpui-kit](https://github.com/longbridge/gpui-kit)（Apache-2.0）：GPUI 套件与组件。
- [resvg / usvg](https://github.com/linebender/resvg)：SVG 渲染（MPL-2.0）。
- [regress](https://github.com/jneckles/regress)（MIT）：ECMAScript 正则引擎。
- [fancy-regex](https://github.com/fancy-regex/fancy-regex)（MIT）：支持回溯、环视和反向引用的 Rust 正则引擎。
- [rfd](https://github.com/PolyMeilex/rfd)（MIT）：原生文件对话框。
