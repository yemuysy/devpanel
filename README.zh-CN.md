# DevPanel 开发面板

简体中文 · [English](README.md) · MIT

这是 Rust + Tauri 2 开发的双语桌面预览版。从侧栏选择主机，查看 TCP 监听端口、进程、服务和 Docker 容器。点击列标题排序，搜索框筛选当前列表。界面跟随系统切换明暗外观，侧栏底部可切换语言并记住选择。

## 开始使用

在 Windows 上完整解压便携包，保持 DevPanel.exe 和 WebView2Loader.dll 位于同一目录。需要 Microsoft Edge WebView2 运行时。预览版未签名，可与原有 Windows 版共存。[旧版 WPF 源码](legacy/)仍保留。密码库健康检查和备份入口尚未迁移。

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
