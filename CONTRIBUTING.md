# 参与开发

在 Apple 芯片 Mac 上按 [构建说明](README.md#构建) 配置环境。从 `main` 创建分支，每次提交聚焦一个改动。提交前在仓库根目录运行以下命令。

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
APP_OUT="$(mktemp -d)" ./scripts/package.sh
```

## 测试与数据保护

- Rust 测试位于 `src/tests.rs` 和各模块内。调整匹配规则时，同时覆盖目标文件、同名文件、共享组件和符号链接。
- 手动测试只用可丢弃的应用和数据。检查取消、部分失败、卸载后复查、撤销与同名冲突。真实废纸篓测试需在本地单独运行，详见 README。
- 更新依赖时同步检查 `Cargo.lock` 和 [第三方声明](docs/ThirdPartyNotices.txt)。
- 提交前用 `git diff --cached --stat` 核对范围。安装包可作为 GitHub Release 附件单独分发。请勿上传本机日志、操作记录、签名材料或未脱敏的截图。
