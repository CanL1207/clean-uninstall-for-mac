# clean uninstall for mac

Apple 芯片专用 · macOS 13.0 及以上 · 1.0.1

使用 Rust、AppKit 和 WKWebView 构建的 macOS 卸载工具。可在移入废纸篓前核对关联文件，卸载后复查残留，也支持在本次会话内撤销。

[构建](#构建) · [参与开发](CONTRIBUTING.md) · [验证范围](docs/reference.md) · [第三方声明](docs/ThirdPartyNotices.txt)

## 安装和使用

如果下载的是源码，请先按下方说明构建。如果已有安装包，打开同名磁盘映像，将应用拖到「应用程序」。也可以直接打开本地构建的 .app。运行时只使用系统框架，不需要安装 Rust、Node.js 或其他运行库。构建使用本地 ad hoc 签名，未使用 Developer ID 和 Apple 公证。通过网络传输后，macOS 可能会要求额外验证来源。

1. 在左侧搜索名称、应用标识，或按 ⌘O 选择一个 .app 文件。也可以把 .app 拖入窗口。绿色圆点表示应用正在运行。请先保存工作并正常退出。
2. 核对应用路径，点开右侧分组查看每个文件、大小和匹配依据。文件旁边的箭头可在访达中显示该项目。「推荐选择」会恢复初始勾选。「全选关联项」包含需要核实的项目，请先展开核对。
3. 点「卸载应用…」，系统弹窗会显示目标和数量。回车默认取消，明确选择「移入废纸篓」才执行。工具先移动应用本体，失败时保留关联文件。移动成功后重新检查磁盘，只处理清单中已选、仍可确认归属且身份未变的项目。
4. 在完成页检查操作结果。剩余文件可以继续复查。再次清理时需要手动勾选。停止操作会保留已完成的移动，可在记录中放回。
5. 在本次会话内，可以从完成页或「卸载记录」撤销。若同名文件已存在、原目录已改变或废纸篓不可访问，工具不会覆盖文件。退出后请在访达的废纸篓中按原路径手动放回。清空废纸篓后无法撤销。

「查找残留」适用于过去手动移除的软件。优先输入完整应用标识。仅有应用名时，只搜索当前用户的常用位置。对不确定的项目，请保留原文件。

## 扫描与边界

默认枚举 /Applications 及 ~/Applications，向下查找最多四层子目录，跳过系统组件、应用内子包、链接和本工具。可以通过 ⌘O 添加其他位置的应用。

扫描使用 Info.plist、可执行文件名、本地化名称、内嵌组件、应用组、启动项指向和可用的安装收据。覆盖用户及系统资源库的应用支持目录、偏好设置、缓存、日志、HTTP 存储、WebKit、保存状态、容器、应用组、启动项、特权辅助工具、部分插件和用户临时目录。只读查询安装收据，不修改收据数据库。工具不以管理员身份运行。需要额外权限时，受限的应用或系统文件可能由 macOS 自身提示授权。失败结果会列明。

预选以精确标识为依据。仅名称相同、可能包含个人数据、系统级、共享和附属工具项目默认不选。扫描范围内发现其他安装副本、共享组或冲突归属时，阻止勾选相应文件。请在卸载前备份重要的本地项目和账号资料。

显示的是文件逻辑大小的估计，硬链接、压缩、克隆和快照会影响可回收容量。工具不会清空废纸篓、强杀进程、遍历用户文档或其他账户，也不清理钥匙串、云端备份、受保护系统目录和驱动注册状态。存放在自定义目录、无权限读取、名称不明、正在运行的后台服务重新生成的文件可能保留。完全磁盘访问权限不是解除系统保护的方式。驱动、系统扩展、安全套件和厂商安装的常驻服务请使用官方卸载程序。

历史记录保存在 ~/Library/Application Support/app.cleanuninstall.mac/history.json，最多 40 条。清空记录不清空废纸篓。应用不含遥测、广告、远程页面或更新程序。

## 构建

使用 Apple 芯片 Mac、Xcode Command Line Tools 和 Rust 稳定版。项目使用 Rust 2024，最低 Rust 1.88，本次验证使用 1.100.1。依赖由 Cargo.lock 锁定。

```sh
cargo fmt --all -- --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
./scripts/package.sh
```

产物位于 dist/clean uninstall for mac.app。再次构建请指定一个空目录，例如 APP_OUT=dist-next ./scripts/package.sh。脚本只构建 aarch64-apple-darwin，校验签名和 arm64 架构，不会覆盖已有应用包。

在有访达废纸篓的本地会话中可以额外运行以下集成测试。它只会移动自己创建的临时应用和临时偏好文件，验证完成后放回并清理测试目录。

```sh
cargo test --locked -- --ignored --exact tests::native_trash_and_put_back
```

## 仓库结构

```text
.
├── .github/          GitHub Actions、问题反馈和拉取请求模板
├── assets/           应用图标和 Info.plist
├── docs/             设计参考、测试范围与第三方声明
├── scripts/          macOS 打包脚本
├── src/              Rust 源码与测试
├── ui/               内嵌 HTML、CSS 和 JavaScript
├── Cargo.toml        项目配置
├── Cargo.lock        依赖版本
├── CONTRIBUTING.md   开发与测试指南
└── README.md         安装和使用说明
```

本地的 `target/`、`dist/`、`outputs/` 和 `.local/` 均由 Git 忽略。克隆仓库后可直接从根目录构建。推送到 main 或提交拉取请求时，GitHub Actions 会在 Apple 芯片环境中检查格式、运行 Clippy 和默认测试，并打包验证应用。

### 主要模块

- src/catalog.rs 负责应用识别、路径检查和占用统计。
- src/scan.rs 和 src/receipts.rs 负责残留匹配、共享组件保护和安装收据判断。
- src/operation.rs 负责卸载后复查、逐项处理、记录和撤销。
- src/mac.rs 封装 macOS 原生接口。src/shell.rs 和 src/controller.rs 用 Rust 管理 AppKit 窗口、菜单和后台线程。
- ui 目录是内嵌的中文界面，由系统 WKWebView 显示。窗口只发送选择编号，文件操作和校验在 Rust 端完成。
- assets 包含极简应用图标及 Info.plist。docs/icon-prompt.txt 记录最终图标提示词，图形通过用户授权的本机 imagegen CLI 生成，用作蓝白双色图标底稿，已适配 macOS 多尺寸图标。第三方 Rust 依赖声明见 docs/ThirdPartyNotices.txt。
- docs/reference.md 记录 Windows 参考程序的静态观察和平台差异。
