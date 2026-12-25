# 与 debuggex.com 的关系与差异

本文说明 Rustgex 与 [Debuggex](https://www.debuggex.com/) 的关系。使用方式见 [功能与使用指南](USAGE.md)。

这是对 Debuggex 核心工作流的**独立原生重制**，不是原站代码、图案或后端的打包：

- **保留**：蓝色顶栏 + 灰色子栏的 Bootstrap 年代视觉语言、浅绿提示条、灰卡片、琥珀色字面量框与浅紫/蓝助手框、淡色连接线、网页同款的白色双圆钮手柄（`▲ START` / `▲ POSITION`，默认 `POSITION` 在上遮住 `START`）、两钮之间的洋红色区间、预览显示全部全局匹配、匹配从 `START` 位置开始、`Matches / Does not match starting at the black triangle slider` 的交互语义。
- **因离线桌面形态调整**：顶栏的 Pricing / Blog / Tutorial / Login 换成可用的 Library / Cheatsheet / Code Snippet / Shortcuts / About，并在右侧增加 `EN | 中文` 语言开关；原站账号、付费计划、远程 Embed 和云端 Library 不在范围内。图谱与示例库均由本项目独立实现。
- **改进**：中英文完整界面与本地化示例/速查表/图示标签、示例库内置中英文搜索与分类、原生编辑体验、缩放/平移、彩色匹配预览、导出 SVG、文档保存与分享链接、会话自动恢复。
- **图谱**：面向可视化的独立轨道布局，**不是**逐像素或逐路径复刻原站 D3 引擎的内部 NFA 布局；极复杂表达式可能比原站更高，可在视口中滚动或用 `−` 缩小。

原站及其素材版权归原作者所有；本项目不包含或再分发其代码。
