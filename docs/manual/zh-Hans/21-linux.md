# 在 Linux 上使用 Manta {#linux}

Manta 也有 Linux 版：它是一个 AppImage，适用于 64 位 Intel/AMD 处理器（x86_64）、glibc 2.36 或更高版本的电脑，针对 Linux Mint 22 和 Ubuntu 24.04（X11）构建并验证。本章说明如何在 Linux 上启动 Manta，以及它与 Mac 版的不同之处。其他各章仍然适用；其中提到 Mac 按键或 Mac 术语的地方，可参考[按键对照表](#tasten-linux)。

## 安装与启动 {#installieren-linux}

有两种方式：从 Manta 的软件源安装**软件包**，新版本会随系统更新一起提供；或使用 **AppImage**，即一个可自行更新的单独文件。

### 以软件包安装 {#paket-linux}

Debian 12 或更高版本、Ubuntu 24.04 或更高版本、Linux Mint 22 或更高版本：

```sh
sudo wget -O /etc/apt/sources.list.d/manta-filemanager.sources https://manta-filemanager.com/packages/manta-filemanager.sources
sudo apt update
sudo apt install manta-filemanager
```

Fedora：

```sh
sudo curl -fsSLo /etc/yum.repos.d/manta-filemanager.repo https://manta-filemanager.com/packages/manta-filemanager.repo
sudo dnf install manta-filemanager
```

openSUSE Tumbleweed：

```sh
sudo zypper addrepo https://manta-filemanager.com/packages/manta-filemanager.repo
sudo zypper install manta-filemanager
```

之后 Manta 会出现在应用程序菜单中。在终端中命令为 `manta-filemanager`，可将文件夹和文件作为参数。软件源带有签名，系统会在每次安装和更新时检查签名。openSUSE 首次会询问是否信任该密钥。

### 使用 AppImage {#appimage-linux}

AppImage 是一个单独的文件。不需要安装任何东西。

1. 把 `Manta-<版本>-x86_64.AppImage` 放到属于你的文件夹中，例如 `~/Applications`。
2. 让文件可执行：在文件管理器中通过文件的属性（权限）设置，或在终端中运行 `chmod +x Manta-*.AppImage`。
3. 双击它。

Manta 接受文件夹和文件作为参数：`./Manta-<版本>-x86_64.AppImage ~/Documents` 会打开该文件夹；文件则在其所在文件夹中显示。

AppImage 不附带任何库：Manta 与其他桌面程序一样，从系统载入 X11、xkbcommon 和 OpenGL。在 glibc 低于 2.36 的系统（例如 Ubuntu 22.04）上它无法运行。部分功能会在系统中存在相应程序时使用它们，见 [Manta 使用的系统组件](#voraussetzungen-linux)。

> [!IMPORTANT]
> 请把 AppImage 放在你有写权限的文件夹中。只有这样 Manta 才能自行更新（[更新](#updates-linux)）。

## 符号样式：标准或 Apple {#symbolstil}

在 Linux 上，Manta 用按键名称显示快捷键（**Ctrl+Shift+P**），并使用通用术语（“文件管理器”“此电脑”“密码存储”）。这就是符号样式**标准**。

如果想要和 Mac 上一样，可切换到 **Apple**：这时会显示 ⌘ ⇧ ⌥ ⌃ 以及“访达”“钥匙串”等术语。

- **设置** → **符号样式**，或
- 命令面板 → **符号样式：标准** / **符号样式：Apple**。

切换立即生效，重启后仍然保留。它只改变显示：在 Linux 上，两种样式下快捷键本身都使用 **Ctrl**。

## 按键 {#tasten-linux}

Mac 的符号在 Linux 上对应以下按键：

| Mac 上 | Linux 上 |
|---|---|
| ⌘ | Ctrl |
| ⌃ | Ctrl |
| ⇧ | Shift |
| ⌥ | Alt |
| ⇧⌘P（命令面板） | Ctrl+Shift+P |
| ⌃⌘T（**将文件夹添加到个人收藏**） | Ctrl+Alt+B |

在 Linux 上，⌘ 和 ⌃ 是同一个键。因此**将文件夹添加到个人收藏**有自己的快捷键，否则它会挡住**新建标签页**。

在 Linux 上，Manta 没有菜单栏。本手册中写在菜单里的命令（例如**帮助** → **报告问题…**或 **Manta** → **检查更新…**），都可以在命令面板（**Ctrl+Shift+P**）中找到。

## 实现方式不同的功能 {#anders}

| Mac 上 | Linux 上 |
|---|---|
| 访达的废纸篓 | 桌面环境的回收站，与 Nemo、Nautilus、Dolphin 或 Thunar 中的相同：Manta 放进去的项目可以在那里恢复，反过来也一样。在回收站中，**放回原处**把项目送回原来的位置；如果原位置已被占用，项目会留在回收站里，不会替换任何东西。边栏显示个人文件夹的回收站；其他磁盘的回收站由桌面环境的文件管理器清空。 |
| 钥匙串 | 通过 Secret Service 使用桌面环境的密码存储（例如 GNOME Keyring 或 KWallet）。如果没有运行任何密码存储，Manta 不保存任何内容，每次连接都会询问密码。 |
| 快速查看 | Manta 的内建预览。对于本地的 PDF、视频和文稿，它显示桌面环境的缩略图生成器生成的图片（第一页或一帧画面），前提是有这样的生成器。它不能翻页，也不能播放；需要时按 Return 键用默认程序打开。 |
| `/Volumes` 下的宗卷 | **设备**下列出网络共享、挂载在 `/media`、`/run/media` 和 `/mnt` 下的所有内容，以及其他分区。可移动介质可以**推出**。 |
| **打开方式** | 桌面环境为该文件类型登记的程序（桌面项，通过 `gio` 查询）。 |
| 通过 `/Volumes` 的 SMB | 通过 GVfs（`gio mount`）的 SMB，与桌面环境的文件管理器相同。那里已经挂载的共享，Manta 直接使用；由 Manta 挂载的共享，在断开连接时会再次卸载。 |
| 聚焦（“这台 Mac”） | **此电脑**查询 `locate` 数据库（plocate 或 mlocate）：只搜索名称，不搜索内容，而且数据只和该数据库一样新。没有 `locate` 时，Manta 搜索个人文件夹。 |
| 标签 | 标签随文件一起存储，使用与 Mac 上相同的扩展属性（在 Linux 上位于 `user.` 命名空间）。不支持扩展属性的文件系统（FAT、exFAT）无法保留标签。边栏显示 Manta 在文件上见到过的标签。在**此电脑**中搜索标签时，Manta 会遍历个人文件夹。见[标签](05-dateien.md#tags)。 |
| 拷贝和粘贴文件（⌘C、⌘V） | 在 Manta 和其他程序之间，文件以文本形式传递：Manta 把文件路径放到剪贴板上；指向现有文件的文本（路径或 `file://` 地址）会作为这些文件粘贴。 |
| 拖到其他程序 | 在 X11 下可用，适用于本地文件和文件夹：拷贝，按住 Shift 则移动。在 Wayland 会话中，拖移只能在 Manta 的窗口内进行。 |
| macOS 的插件沙盒 | bubblewrap（`bwrap`）。没有它或它无法工作时，插件不在沙盒中运行，设置里会说明。 |
| macOS 中**以管理员身份打开**的密码对话框 | polkit：桌面会在它自己的对话框中询问密码（`pkexec`）。没有安装 polkit 时，Manta 会说明。见[以管理员身份打开](04-navigation.md#administrator)。 |
| iCloud Drive、Google Drive、OneDrive、Dropbox | 在**云端**下，Manta 显示电脑上已配置的同步程序的文件夹：Dropbox（官方客户端）、OneDrive（开源客户端 `onedrive`）、Nextcloud，以及桌面环境通过在线账户挂载的 Google Drive。 |
| 系统负载 | CPU 和内存；没有 GPU 负载。 |
| `~/Library/Logs/Manta` 中的日志和崩溃报告 | `~/.local/share/Manta/logs` |
| `~/Library/Application Support/Manta` 中的设置 | `~/.config/Manta` |

## Linux 上没有的功能 {#fehlt}

这些功能依赖 macOS，或者尚未为 Linux 实现：

- iCloud Drive和 Box（Box 没有 Linux 客户端）
- 单个云文件的同步状态（标记、“仅在云端”）、**立即下载**和**移除下载**
- Apple 的快速查看，以及随之而来的“空格键打开什么”的设置；内建预览不能翻阅 PDF，也不能播放视频
- 简介窗口中的**已锁定**、**隐藏**和聚焦注释
- **图像工具**插件（自带的快速操作可用 ImageMagick 缩小和转换图片）
- 系统的文件图标：文件显示 Manta 自己的图标
- **默认文件管理器**设置以及启动时的相关询问
- 系统负载中的 GPU 负载
- 使用文件管理器自有格式的文件剪贴板（目前文件路径以文本形式传递）
- 把服务器上的文件从窗口拖到其他程序
- 菜单栏

## 更新 {#updates-linux}

如果你以[软件包](#paket-linux)形式安装了 Manta，新版本会随系统更新一起提供，Manta 不会自行查找。本节其余内容适用于 AppImage。

在 Linux 上，Manta 同样从 manta-filemanager.com 获取更新，使用 Linux 专用的版本列表。如何得知有更新以及如何安装，见[更新](17-updates.md)一章。安装时，Manta 会下载新的 AppImage，检查其大小、校验和与签名，并替换启动它的那个文件。旧文件会被移到回收站（做不到时则删除）。然后 Manta 重新启动。

这只有在 Manta 以 AppImage 方式运行并且对该文件所在的文件夹有写权限时才可行；Manta 不会为此询问密码。如果 AppImage 位于只读文件夹中，请把它放到属于你的文件夹（例如 `~/Applications`）并从那里启动。绝不会安装其他系统的更新。

如果你自己构建 Manta，可以在 `~/.config/Manta/update-feed.json` 中填写自己的更新源及其公钥；它会取代内置的更新源：

```json
{
  "feed_url": "https://example.org/manta-linux/update.json",
  "public_key": "…"
}
```

如何搭建这样的更新源，见源代码中的 `docs/updates.md`。

## Manta 使用的系统组件 {#voraussetzungen-linux}

缺少下列某个程序时，只是旁边对应的功能不可用。

| 程序 | 用途 |
|---|---|
| `gio` 以及带 SMB 和 FUSE 部分的 GVfs（`gvfs-backends`、`gvfs-fuse`） | SMB 共享、**打开方式**、插件使用回收站，以及更新后把旧的 AppImage 移到回收站 |
| `udisksctl`（UDisks），否则使用 `gio` 或 `umount` | 推出 |
| Secret Service（如 `gnome-keyring`） | 保存密码 |
| 桌面环境的缩略图生成器，否则使用 `pdftoppm`（poppler-utils）和 `ffmpegthumbnailer` | PDF 和视频的缩略图与内建预览 |
| `bwrap`（bubblewrap） | 插件沙盒 |
| `pkexec`（polkit）和桌面的密码对话框（polkit 代理） | **以管理员身份打开** |
| `locate`（plocate 或 mlocate） | **此电脑**搜索 |
| `docker`、`kubectl` | 边栏中的容器和 Pod |
| ImageMagick、`zip`、`unzip`、`xclip`（Wayland 下为 `wl-copy`） | 自带的快速操作 |
