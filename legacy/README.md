# DevPanel 开发面板

Windows x64 桌面工具，用于检查 Ubuntu、Portainer、Vaultwarden 和 Restic 仓库。采用 C#、WPF 和 .NET Framework 4.8，无第三方依赖。退出即关闭，不创建后台服务或启动项。

## 构建

在 Windows 上安装或启用 .NET Framework 4.8 和 WSL 2。打开项目目录，在 PowerShell 中运行以下命令首次创建本地配置。已有配置时跳过复制。

```powershell
Copy-Item -LiteralPath .\LocalSettings.example.cs -Destination .\LocalSettings.cs
```

编辑 `LocalSettings.cs`，将 `ip` 改为本机提供局域网服务的 IPv4 地址，`repos` 改为 Restic 仓库的上级目录，`backup` 改为备份管理器的可执行文件路径。保存后运行以下命令。

```powershell
.\Build.ps1
.\DevPanel.exe
```

本地配置已加入 Git 忽略清单。构建时会把这三项常量编入程序，更改后需要重新编译。缺少本地配置时使用示例值，局域网检查和备份入口可能不可用。无需管理员权限。生成的可执行文件未签名。

## 使用

- 打开面板和刷新状态不会唤醒 Ubuntu。点击启动终端会进入 Ubuntu 的 `/root/workspace`，约五秒后自动刷新一次。使用期间请保持终端开启。关闭面板不会终止 WSL 或容器。
- Portainer 只检查本机 9443 端口是否监听。容器健康状况请在管理页面确认。
- Ubuntu 运行时，面板通过 HTTPS 请求 localhost 的 18443 端口和本机局域网地址的 8443 端口，路径均为 `/alive`。只有 HTTP 200 且响应能解析为时间才视为正常。请求不带凭据，不使用代理，不跟随重定向。只有本机持有指定 IP 时才检查局域网入口。其他设备的连通性需单独验证。
- 点击检查目录才读取备份目录。仅统计一级子目录中的 Restic 配置和快照文件，不解密、删除或恢复数据。完整性需用备份工具另行校验。
- 服务说明按钮指向 Windows 桌面的 `Docker 服务说明.md`。面板不会更改网络配置。

## 测试

```powershell
.\Check.ps1
.\Test.exe
```

测试会在当前目录的 `work` 下生成模拟仓库，验证发行版识别、按钮状态及快照文件判断。另有两项只读检查会查询本机 WSL 状态和配置的仓库目录。测试不会启动 Ubuntu 或连接密码库。
