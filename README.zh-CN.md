# DevPanel 开发面板

简体中文 · [English](README.md) · MIT

这是 Rust + Tauri 2 开发的双语桌面预览版。从侧栏选择主机，查看 TCP 监听端口、进程、服务和 Docker 容器。点击列标题排序，搜索框筛选当前列表。界面跟随系统切换明暗外观，侧栏底部可切换语言并记住选择。

<!-- gallery -->

[下载成品](https://github.com/yemuysy/devpanel/releases/latest) · [全部版本](https://github.com/yemuysy/devpanel/releases)

[![CI](https://github.com/yemuysy/devpanel/actions/workflows/check.yml/badge.svg)](https://github.com/yemuysy/devpanel/actions) [![Release](https://img.shields.io/github/v/release/yemuysy/devpanel)](https://github.com/yemuysy/devpanel/releases) [![MIT](https://img.shields.io/badge/license-MIT-25805f)](LICENSE)

![查看本机端口及进程](docs/screenshots/zh-CN/overview.png)

桌面界面使用示例数据。

## 检查 Ubuntu 的 Docker 容器

![检查 Ubuntu 的 Docker 容器](docs/screenshots/zh-CN/detail.png)

<!-- /gallery -->

可选每 30 秒刷新可见主机，筛选、错误或打开对话框时暂停，切换主机时关闭。支持逐项确认启停本地 Docker 套接字上的容器、部分 Windows 和 systemd 数据库及 Web 服务，包含已运行的 WSL。SSH 仍为只读，不提权。识别到 5432 端口的 PostgreSQL 进程时，可调用 pg_isready 检查所选主机的回环地址是否接受连接，不执行 SQL。端口监听本身不能证明就绪。

## 开始使用

在 Windows 上完整解压便携包，保持 DevPanel.exe 和 WebView2Loader.dll 位于同一目录。需要 Microsoft Edge WebView2 运行时。预览版未签名，主要用于只读检查主机状态。

- **Windows** 通过系统 PowerShell 读取监听端口、进程名和服务。选择 WSL 发行版查看其内部状态。刷新时跳过已停止的发行版。点击打开终端才主动启动目标，进入工作目录或用户主目录。
- **Linux** 使用 ss 和 systemd。**macOS** 使用 lsof 和 launchctl，查看当前用户可见的记录。权限不足可能隐藏部分进程名或条目。
- **Docker** 使用主机已配置的 CLI 上下文。工具缺失、引擎不可用和空列表分别显示。端口监听不代表服务健康。
- **远程 Linux 和 Mac** 使用系统 OpenSSH。请先在常用 SSH 客户端核对主机指纹并配好密钥登录，再添加可信的别名或 user@host。非标准端口和 IPv6 使用 SSH 配置别名。软件通过 sh 发送固定的只读检查脚本，无密码输入框，远端需要有可用命令。地址和语言保存在本地 WebView 配置中。移除只会忘记保存的地址，不修改 SSH 配置。

在 Windows 和 Linux 使用 Ctrl，在 macOS 使用 Command。配合 F 搜索、R 刷新、B 折叠侧栏、数字 1 至 3 切换列表。关闭面板不会终止服务。本版不自动更改服务、不写数据库、不进行后台监控。

## 编译和测试

安装稳定版 Rust 和对应系统的 [Tauri 构建依赖](https://v2.tauri.app/start/prerequisites/)。界面无需安装前端依赖，只有语言检查使用 Node.js。

~~~sh
cargo test --locked --no-default-features
node --check ui/app.js
node tests/messages.cjs
cargo build --locked --release
~~~

运行 target/release 下的 DevPanel。Windows GNU 交叉构建时还需带上同目录的 WebView2Loader.dll。交叉构建不能替代实机验证。集成测试会读取本机状态，Windows 还会检查已运行的 Ubuntu，不连接远程主机。请在测试机上验证远程操作。

## 版本、下载与恢复

点击侧栏的“版本与更新”，按需访问 GitHub 稳定版。Windows x64 便携版可以启动版本管理窗口。确认路径，完成任务并退出应用，输入 YES 后才更换主程序。下载包使用 GitHub 发布附件提供的 SHA-256 核验。摘要检查不等于代码签名。若第三方依赖变化，请单独解压完整包。

上次的可执行文件会保留在 Versions 目录。可在版本窗口选择回退。如果程序无法启动，先退出所有实例，把当前主程序另存，再将 Versions 下所需的文件复制回应用目录并恢复原文件名。此回退仅覆盖主程序，不迁移或恢复用户数据。首次安装没有旧版本。

主分支运行打包检查。推送与源码版本匹配的 vX.Y.Z 标签，所有必需平台测试、构建成功后自动发布正式附件。Windows 程序未签名，macOS 使用临时签名且未经公证。
