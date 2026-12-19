# Winc Glass 更新日志

## 0.3.800 · 2026-12-20

### 更新内容

- 文件类型图标扩展至 29 种，新增 Java、C#、Kotlin、PHP、Ruby、Swift、Lua、Dart、SQL、HTML、LaTeX 与 PDF 图标。
- 更新源新增自动测速选择（自动），并保留 GitHub/CNB 手动切换；更新日志改为从本仓库读取并同步一份到 CNB 更新仓库。
- 修复 Windows 窗口内弹出菜单，包括「关于」页更新源下拉选择。
- 合并上游 Winc 至 PR #2249 的更新：支持 `.winc/icon.*` 项目图标、状态栏可搜索语言选择器、删除重复行/空行命令、Git/AI 代理开关与 Windows 默认应用设置入口。
- 拖入文件到 Markdown 编辑器时插入链接；改进命令行打开文件与最近打开记录。
- 修复 Windows Git 可执行位保留、终端滚轮上报、标签栏双击新建文件、多仓库日志固定项、Vim 块选与正则边界、预览图片缩放与 Mermaid、远程 TypeScript 服务器、LSP 语义标记及格式化工具探测等问题。

## 0.3.799 · 2026-12-20

### 更新内容

- 首个仅支持 Windows 的 Winc Glass 版本，基于上游 Winc 0.3.798。
- 新增透明玻璃主题，支持 Windows 系统背景材质。
- 应用内更新改用签名 JSON 清单，可选择 GitHub 或 CNB 更新源，并支持自动测速选择更快的来源。
- 移除 macOS、Linux 与 WSL 支持，继续支持 SSH 远程主机。
- 重新设计文件图标，去除底部黑色条带；`.gitignore` 和 `Cargo.lock` 现在使用文本文件图标。
- 更新日志改为从本仓库读取，并同步一份到 CNB 更新仓库。
