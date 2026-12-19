# Winc Glass 更新日志

## 0.3.799 · 2026-12-20

### 更新内容

- 首个仅支持 Windows 的 Winc Glass 版本，基于上游 Winc 0.3.798。
- 新增透明玻璃主题，支持 Windows 系统背景材质。
- 应用内更新改用签名 JSON 清单，可选择 GitHub 或 CNB 更新源，并支持自动测速选择更快的来源。
- 移除 macOS、Linux 与 WSL 支持，继续支持 SSH 远程主机。
- 重新设计文件图标，去除底部黑色条带；`.gitignore` 和 `Cargo.lock` 现在使用文本文件图标。
- 更新日志改为从本仓库读取，并同步一份到 CNB 更新仓库。
