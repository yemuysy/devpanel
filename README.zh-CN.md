# DevPanel 开发面板

简体中文 · [English](README.md) · MIT

DevPanel 是一款中英文开发工作台。通过侧栏在“项目”和“环境”之间切换，管理 Git 仓库、开发主机、端口、服务和容器。两页按需加载，共用语言和更新设置。

<!-- gallery -->

[下载成品](https://github.com/yemuysy/devpanel/releases/latest) · [全部版本](https://github.com/yemuysy/devpanel/releases)

[![CI](https://github.com/yemuysy/devpanel/actions/workflows/check.yml/badge.svg)](https://github.com/yemuysy/devpanel/actions) [![Release](https://img.shields.io/github/v/release/yemuysy/devpanel)](https://github.com/yemuysy/devpanel/releases) [![MIT](https://img.shields.io/badge/license-MIT-25805f)](LICENSE)

![查看本机端口及进程](docs/screenshots/zh-CN/overview.png)

桌面界面使用示例数据。

## 检查 Ubuntu 的 Docker 容器

![检查 Ubuntu 的 Docker 容器](docs/screenshots/zh-CN/detail.png)

<!-- /gallery -->

## 项目

![查看 Git 改动和 GitHub 构建](docs/screenshots/zh-CN/projects.png)

在“项目”中添加可信 Git 仓库，查看分支、改动和最近提交，打开编辑器或终端。点击“查看本机环境”或“查看 Ubuntu 环境”切换到对应主机。返回项目时保留筛选词和选中项。只有主动查询构建和发布时才会通过 curl 向 GitHub 发送公开仓库名称。Git 可能执行仓库配置的过滤器。

“项目”已接替 [ProjectHub](https://github.com/yemuysy/projecthub)。首次打开时，若本地应用数据目录中尚无 DevPanel/projects.json，DevPanel 会从 ProjectHub/settings.json 复制已有列表。原配置保留。从列表移除项目会保留实际仓库。

DevPanel 0.3.6 会先列出已保存的项目，再逐项显示分支和改动数。当前项目显示改动总数、前 100 条记录和最近 7 次提交。总数采用 Git 的默认统计方式，未跟踪目录可能合并为一条。改动列表会标明已修改、未跟踪、暂存区和工作区的变化，并说明合并冲突的原因。“未跟踪”表示 Git 尚未跟踪该文件或目录。重命名和复制显示新旧两个路径，只计一条。文件名中的中文、空格和箭头会保留。单条记录的预览上限为 16 KiB，截断位置显示省略号。点击“停止读取”取消待完成的 Git 检查，之后可点“刷新”重试。切页或隐藏窗口会取消正在读取的状态，返回后继续未完成的读取。

Windows 用户请先启动 Ubuntu，再打开“项目 → 导入 WSL”。填写 Linux 绝对路径，或粘贴资源管理器中的 Ubuntu 共享路径。按回车或点击“导入”后扫描所选目录本身及下方四层。自动扫描会跳过下层名为 `target` 的目录，避免把构建产生的临时仓库导入列表。想导入其中的仓库时，请直接选择该目录或具体仓库。请只导入可信的 Git 项目。软件保留已有项目并跳过重复路径。勾选“设为默认导入目录”可在扫描成功后记住路径。没有已保存的路径时默认勾选，单次导入可取消勾选。导入和刷新前会查询运行中的发行版。如果 Ubuntu 已停止，请先启动再刷新。若查询超时、权限不足或 WSL 不可用，项目页会提示原因并跳过命令。排除问题后按 **Ctrl+R** 重试。环境页查询失败后刷新，同名发行版重新出现时会保持选中。若发行版在检查通过后、执行命令前停止，仍可能被重新启动。

![选择 Ubuntu 项目目录](docs/screenshots/zh-CN/import-wsl.png)

Ctrl + Shift + P 切换到项目，Ctrl + Shift + E 切换到环境，Ctrl + F 搜索，Ctrl + R 刷新。macOS 使用 Command 替代 Ctrl。重启后保留语言和上次打开的页面。


可选每 30 秒刷新可见主机，筛选、错误或打开对话框时暂停，切换主机时关闭。支持逐项确认启停本地 Docker 套接字上的容器、部分 Windows 和 systemd 数据库及 Web 服务，包含已运行的 WSL。SSH 仍为只读，不提权。识别到 5432 端口的 PostgreSQL 进程时，可调用 pg_isready 检查所选主机的回环地址是否接受连接，不执行 SQL。端口监听本身不能证明就绪。

## 设置

![语言、默认导入目录和更新](docs/screenshots/zh-CN/settings.png)

Windows 和 Linux 可从侧栏底部的“设置…”或 Ctrl + 逗号进入。macOS 使用应用菜单“DevPanel → 设置…”或 ⌘ + 逗号。语言可选择跟随系统、简体中文和 English。Windows 还可以设置默认 Ubuntu 导入目录，修改时不会扫描目录或启动 Ubuntu。按回车或离开输入框即可保存，清空后导入时不再预填。

升级会保留原有语言和目录。按 Esc 或点“完成”会等候当前路径检查。路径无效时留在设置中，可直接修改。如果保存失败，请检查本地存储权限与剩余空间，选择“重试保存”。也可以选择“放弃未保存的更改”返回原任务，已经保存的偏好会保留。输入法选词期间的回车不会触发保存或导入。

关窗后停止检查，不注册登录启动或后台服务。

## 开始使用

在 Windows 上完整解压便携包。若包含 WebView2Loader.dll，请与 DevPanel.exe 放在同一目录。需要 Microsoft Edge WebView2 运行时，Windows 程序未签名。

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
node --check ui/projects.js
node --check ui/settings.js
node tests/messages.cjs
node --test tests/settings-close.cjs
cargo build --locked --release
~~~

运行 target/release 下的 DevPanel。Windows GNU 交叉构建时还需带上同目录的 WebView2Loader.dll。交叉构建不能替代实机验证。集成测试会读取本机状态，Windows 还会检查已运行的 Ubuntu，不连接远程主机。请在测试机上验证远程操作。

## 版本、下载与恢复

打开“设置… → 版本与更新”，按需访问 GitHub 稳定版。Windows x64 便携版可以启动版本管理窗口。确认路径，完成任务并退出应用，输入 YES 后才更换主程序。下载包使用 GitHub 发布附件提供的 SHA-256 核验。摘要检查不等于代码签名。若第三方依赖变化，请单独解压完整包。

上次的可执行文件会保留在 Versions 目录。可在版本窗口选择回退。如果程序无法启动，先退出所有实例，把当前主程序另存，再将 Versions 下所需的文件复制回应用目录并恢复原文件名。此回退仅覆盖主程序，不迁移或恢复用户数据。首次安装没有旧版本。

主分支运行打包检查。推送与源码版本匹配的 vX.Y.Z 标签，所有必需平台测试、构建成功后自动发布正式附件。Windows 程序未签名，macOS 使用临时签名且未经公证。
