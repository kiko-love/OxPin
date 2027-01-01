# 参与 OxPin

欢迎用中文或英文提交 Issue 和 Pull Request。English reports and pull requests are welcome. Include your OS version and desktop session, display scale, steps to reproduce, and what you verified. Please use synthetic screenshots and read the [security policy](SECURITY.md) before sharing sensitive reports.

## 提交反馈

- 缺陷报告请给出 OxPin 版本或提交号、系统版本、桌面会话（如 GNOME Wayland）、主屏分辨率、缩放比例、复现步骤和预期结果。控件吸附问题请注明目标应用及控件类型。
- 性能问题请区分取图、首帧、吸附和导出，提供测量范围与样本数。详见[测试说明](docs/TESTING.md)。
- 使用虚构内容复现。不要上传聊天、账号、凭据、未处理的日志或完整配置。疑似安全问题请按[安全报告](SECURITY.md)私下处理。

## 本地开发

按 [README](README.md#从源码运行) 配置对应平台的构建环境。下列 PowerShell 命令以 Windows 为例。Rustup 根据仓库配置安装工具链、rustfmt 和 Clippy。建议从最新的 `main` 创建短期分支。先读[架构说明](docs/ARCHITECTURE.md)，再改动对应的模块。

在仓库根目录运行：

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --all-features --locked
cargo build --release --locked -p oxpin
```

常规测试不主动截屏。涉及 UI、DPI 或 OCR 时，请按[测试说明](docs/TESTING.md)单独验证。PR 中说明测过的场景和未验证项。

## 依赖和第三方声明

提交应用的 `Cargo.lock`。修改依赖时检查新增包的来源、维护状态和许可。仓库使用 PowerShell 7、cargo-deny 0.22.3 和 cargo-about 0.9.3。可通过 `cargo install cargo-deny --version 0.22.3 --locked` 和 `cargo install cargo-about --version 0.9.3 --locked` 获取工具。

```powershell
cargo fetch --locked
cargo deny --locked check advisories licenses sources
./scripts/Update-Notices.ps1
./scripts/Update-Notices.ps1 -Check
```

更新 [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt) 时检查变化，特别是随程序打包的资源。仅在审批新依赖后调整 `about.toml` 和 `deny.toml`。默认构建不会运行上传或发布任务。

## 提交变更

每个 PR 聚焦一个问题，写明动机、用户可见变化和验证方式。修复缺陷时尽量附回归测试。加入图标、字体或示例时请注明来源和许可，提交前检查 Git 邮箱与图片元数据。

提交贡献表示你有权按 [AGPL-3.0-or-later](LICENSE) 提供该贡献。请遵守[社区行为准则](CODE_OF_CONDUCT.md)。
