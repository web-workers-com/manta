# 在 Windows 上使用 Manta {#windows}

Manta 也有 Windows 版：适用于 64 位 Intel/AMD 处理器（x64）电脑上的 Windows 10 和 Windows 11。本章说明如何在 Windows 上安装 Manta，以及它与 Mac 版的不同之处。其他各章仍然适用；其中提到 Mac 按键或 Mac 术语的地方，可参考[按键对照表](#tasten-windows)。

> [!NOTE]
> Windows 版是第一个版本。它目前还缺少的功能列在 [Windows 上没有的功能](#fehlt-windows)中。

## 安装与启动 {#installieren-windows}

Windows 版 Manta 以安装程序的形式提供：`Manta-<版本>-x64-setup.exe`。

1. 双击安装程序。
2. 安装程序没有代码签名。因此 Windows SmartScreen 可能会提示“Windows 已保护你的电脑”。点按**更多信息**，然后点按**仍要运行**。
3. 按安装程序的提示操作。它只为你的用户账户安装 Manta（安装到 `%LOCALAPPDATA%\Programs\Manta`），因此不会要求管理员权限。只有勾选相应选项时，它才会在桌面上创建快捷方式。
4. 从“开始”菜单启动 Manta，或者在最后一页保留启动 Manta 的勾选。

安装程序提供英语、德语、西班牙语、法语、意大利语和俄语。Manta 本身支持全部七种语言（[设置](16-einstellungen.md#sprache)）。

要移除 Manta，请使用 Windows 设置中的已安装应用列表（条目“Manta”）。`%APPDATA%\Manta` 中的设置会保留。

> [!IMPORTANT]
> 只有用安装程序安装的 Manta 才能自行更新（[更新](#updates-windows)）。拷贝出来的程序文件夹不行。

## 符号样式：标准或 Apple {#symbolstil-windows}

在 Windows 上，Manta 用按键名称显示快捷键（**Ctrl+Shift+P**），并使用通用术语（“文件管理器”“此电脑”“密码存储”）。这就是符号样式**标准**。

如果想要和 Mac 上一样，可切换到 **Apple**：这时会显示 ⌘ ⇧ ⌥ ⌃ 以及“访达”“钥匙串”等术语。

- **设置** → **符号样式**，或
- 命令面板 → **符号样式：标准** / **符号样式：Apple**。

切换立即生效，重启后仍然保留。它只改变显示：在 Windows 上，两种样式下快捷键本身都使用 **Ctrl**。

## 按键 {#tasten-windows}

Mac 的符号在 Windows 上对应以下按键：

| Mac 上 | Windows 上 |
|---|---|
| ⌘ | Ctrl |
| ⌃ | Ctrl |
| ⇧ | Shift |
| ⌥ | Alt |
| ⇧⌘P（命令面板） | Ctrl+Shift+P |
| ⌃⌘T（**将文件夹添加到个人收藏**） | Ctrl+Alt+B |

在 Windows 上，⌘ 和 ⌃ 是同一个键。因此**将文件夹添加到个人收藏**有自己的快捷键，否则它会挡住**新建标签页**。

在 Windows 上，Manta 没有菜单栏。本手册中写在菜单里的命令（例如**帮助** → **报告问题…**或 **Manta** → **检查更新…**），都可以在命令面板（**Ctrl+Shift+P**）中找到。

## 路径 {#pfade-windows}

在面板中，Manta 在所有系统上都用正斜杠书写路径：`C:\Users\anna` 在那里显示为 `/C:/Users/anna`。最顶层的 `/` 列出这台电脑的驱动器。

**前往路径…**接受两种写法，因此也可以输入文件资源管理器和终端所用的 `C:\Users\anna`。

## 实现方式不同的功能 {#anders-windows}

| Mac 上 | Windows 上 |
|---|---|
| 访达的废纸篓 | Windows 的回收站，与文件资源管理器中的相同：Manta 放进去的项目可以在那里还原，反过来也一样。在 Manta 的**废纸篓**中，**放回原处**把项目送回原来的位置；如果原位置已被占用，项目会留在回收站里，不会替换任何东西。边栏中的**废纸篓**显示系统驱动器的回收站；其他驱动器的回收站在文件资源管理器中清空。网络驱动器没有回收站：在那里 Manta 会提议改为删除，与服务器上一样。 |
| 钥匙串 | Windows 的凭据管理器。Manta 的条目可在控制面板的“Windows 凭据”下看到。 |
| 快速查看 | Manta 的内建预览：显示文本文件和图像。对于其他文件（PDF、视频），它会说明这是什么文件；按 Return 键用默认程序打开。见[内建预览](06-schnellansicht.md#integrierte-vorschau)。 |
| 缩略图和文件图标 | 来自 Windows，与文件资源管理器中的相同。如果电脑上安装了能为相应类型向 Windows 提供缩略图的程序，PDF、视频和文稿就会有缩略图。 |
| `/Volumes` 下的宗卷 | **设备**下列出每个驱动器及其盘符，名称与文件资源管理器中的相同，例如 `数据 (D:)`；网络驱动器也在其中。U 盘、存储卡和光盘可以**推出**；对于网络驱动器，同一个按钮会断开它的连接。只要还有程序打开着驱动器上的文件，Windows 就会拒绝推出。 |
| **打开方式** | 文件资源管理器自己的“打开方式”为该文件提供的程序，包括来自 Microsoft Store 的应用。 |
| 通过 `/Volumes` 的 SMB | 在 Windows 上，Manta 还不能自己连接 SMB 共享。请在文件资源管理器中把共享映射为网络驱动器；它随后会出现在**设备**下。 |
| 聚焦（“这台 Mac”） | **此电脑**查询 Windows 搜索的索引，也就是“开始”菜单和文件资源管理器搜索时使用的索引：只搜索名称，不搜索内容。如果无法查询索引（服务已关闭），Manta 搜索个人文件夹。 |
| 标签 | 标签随文件一起存储，内容与 Mac 上相同，保存在 NTFS 的一个命名数据流中。不支持这种数据流的驱动器（FAT、exFAT）无法保留标签。边栏显示 Manta 在文件上见到过的标签。在**此电脑**中搜索标签时，Manta 会遍历个人文件夹。见[标签](05-dateien.md#tags)。 |
| 拷贝和粘贴文件（⌘C、⌘X、⌘V） | Manta 与文件资源管理器共用剪贴板：在 Manta 中拷贝或剪切的内容可以在文件资源管理器中粘贴，反过来也一样。 |
| 拖到其他程序 | 适用于本地文件和文件夹：拖到文件资源管理器、桌面或邮件窗口。是拷贝还是移动由目标决定，与从文件资源管理器拖移时一样：同一驱动器上为移动，拖到另一个驱动器为拷贝；Ctrl 和 Shift 可以改变这一点。 |
| iCloud Drive、Google Drive、OneDrive、Dropbox | 在**云端**下，Manta 显示电脑上已配置的同步程序的文件夹：OneDrive（个人版和企业版）、Dropbox、桌面版 Google Drive（名称为“Google Drive”的那个驱动器）、Windows 版 iCloud（用户文件夹中的 `iCloudDrive` 文件夹）、Box Drive（同一位置的 `Box` 文件夹）以及 Nextcloud。 |
| 使用登录 Shell 的终端 | PowerShell：如果安装了 PowerShell 7（`pwsh`）就使用它，否则使用每个 Windows 都自带的 Windows PowerShell。 |
| 使用 `/bin/sh` 的快速操作 | 快速操作通过 Windows PowerShell 运行。自带的操作使用 Windows 自带的功能；你在 `actions.json` 中自己写的命令要按 PowerShell 的写法来写。见[快速操作](14-plugins.md#schnellaktionen)。 |
| macOS 的插件沙盒 | 利用 Windows 的机制实现的另一套保护；见 [Windows 上的插件沙盒](#sandbox-windows)。 |
| macOS 中**以管理员身份打开**的密码对话框 | Windows 的用户帐户控制会询问是否允许 Manta 对设备进行更改。使用没有管理员权限的帐户时，它会要求输入管理员的凭据。见[以管理员身份打开](04-navigation.md#administrator)。 |
| 系统负载 | CPU 和内存；没有 GPU 负载。 |
| `~/Library/Logs/Manta` 中的日志和崩溃报告 | `%LOCALAPPDATA%\Manta\logs` |
| `~/Library/Application Support/Manta` 中的设置 | `%APPDATA%\Manta` |

## Windows 上的插件沙盒 {#sandbox-windows}

在 Windows 上，外部插件同样受限运行，但方式与 Mac 和 Linux 上不同（见[安全性](15-eigene-plugins.md#sicherheit)）：

- **始终：**插件在自己的作业（job）中运行。Manta 结束时它也随之结束，并且它接触不到剪贴板、桌面和其他程序的窗口。
- **没有更改文件的权限时：**插件以低完整性级别运行。这时 Windows 会拒绝它对你的文件和设置的任何写入；它只能写入自己的数据文件夹。
- **没有运行其他程序的权限时：**作业只允许一个进程；插件无法启动其他程序。

> [!WARNING]
> 有两件事 Windows 无法阻止插件去做：即使没有读取文件的权限，插件也能读取你能读取的所有文件；即使没有使用网络的权限，它也能访问网络。设置和插件的日志会说明这一点。在 Windows 上更要注意：只安装你信任的插件。

用 Node 和 Python 写的插件以及命令提示符脚本都这样运行。Windows PowerShell 既不能以低完整性级别启动，也不能在只允许一个进程的情况下启动：用它编写的插件必须声明 `write_files` 和 `run_programs` 权限。

## Windows 上没有的功能 {#fehlt-windows}

这些功能依赖 macOS，或者尚未为 Windows 实现：

- Apple 的快速查看，以及随之而来的“空格键打开什么”的设置；内建预览不能翻阅 PDF，也不能播放视频
- 在 Manta 中连接 SMB 共享，也不能通过 `\\server\share` 这样的 UNC 路径连接
- 单个云文件的同步状态（标记、“仅在云端”）、**立即下载**和**移除下载**
- 简介窗口中的**已锁定**、**隐藏**和聚焦注释
- **图像工具**插件（自带的快速操作可以缩小和转换图片）
- **默认文件管理器**设置以及启动时的相关询问
- 系统负载中的 GPU 负载
- **文件夹大小**插件中的磁盘占用大小，以及硬链接只计一次
- 外置硬盘的**推出**
- 在使用 PowerShell 的终端中：显示文件操作（[终端中的文件操作](11-terminal.md#dateiaktionen)），以及面板位于其他位置时保留 Shell
- 把服务器上的文件从窗口拖到其他程序
- 菜单栏
- 安装程序的代码签名（因此会出现 SmartScreen 的提示）

## 更新 {#updates-windows}

在 Windows 上，Manta 同样从 manta-filemanager.com 获取更新，使用 Windows 专用的版本列表。如何得知有更新以及如何安装，见[更新](17-updates.md)一章。安装时，Manta 会下载新的安装程序，并检查其大小、校验和与签名。然后 Manta 退出；安装程序在不显示窗口的情况下运行，替换安装文件夹中的文件，并重新启动 Manta。它不会要求管理员权限。之后，下载的安装程序会被删除。

如果安装程序失败，仍然安装着的那个 Manta 会重新启动。绝不会安装其他系统的更新。

这只适用于用安装程序安装的 Manta。拷贝出来的程序文件夹或你自己构建的 Manta 不会自行更新：这时请从网站下载安装程序。

## Manta 使用的系统组件 {#system-windows}

| Windows 组件或程序 | 用途 |
|---|---|
| Windows PowerShell（Windows 自带） | 终端、快速操作、**此电脑**搜索、安装更新 |
| Windows 搜索（索引服务） | **此电脑**搜索 |
| 凭据管理器 | 保存密码 |
| 用户帐户控制 | **以管理员身份打开** |
| 回收站 | **移到废纸篓**、**放回原处**、**清倒废纸篓…** |
| Windows 外壳（与文件资源管理器相同） | 缩略图、文件图标、**打开方式**、拖到其他程序 |
| `docker`、`kubectl` | 边栏中的容器和 Pod |
