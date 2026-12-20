# 在 Linux 上使用 Manta {#linux}

Manta 也能在 Linux 上运行（针对 Linux Mint 22 和 Ubuntu 24.04、X11、64 位 Intel/AMD 构建并验证）。本章说明如何在 Linux 上启动它，以及它与 Mac 版的不同之处。其他各章仍然适用；其中提到 Mac 按键或 Mac 术语的地方，可参考[按键对照表](#tasten-linux)。

> [!NOTE]
> Linux 版是独立的移植版本，并非出自 Manta 的作者。请不要把它的问题报告给原项目。

## 安装与启动 {#installieren-linux}

Linux 版 Manta 只有一个文件，即 **AppImage**。

1. 把 `Manta-…-x86_64.AppImage` 放到属于你的文件夹中，例如 `~/Applications`。
2. 让文件可执行：右键 → **属性** → **权限** → 允许作为程序执行文件，或在终端中运行 `chmod +x Manta-*.AppImage`。
3. 双击它。

Manta 接受文件夹和文件作为参数：`./Manta-….AppImage ~/Documents` 会打开该文件夹；文件则在其所在文件夹中显示。

除了桌面环境本来就有的东西（X11、OpenGL、一种字体），Manta 不需要别的。部分功能会在系统中存在相应程序时使用它们，见 [Manta 使用的系统组件](#voraussetzungen-linux)。

## 符号样式：标准或 Apple {#symbolstil}

在 Linux 上，Manta 用按键名称显示快捷键（**Ctrl+Shift+P**），并使用通用术语（“文件管理器”“此电脑”“密码存储”）。这就是符号样式**标准**。

如果想要和 Mac 上一样，可切换到 **Apple**：这时会显示 ⌘ ⇧ ⌥ ⌃ 以及“访达”“钥匙串”等术语。

- **设置** → **符号样式**，或
- 命令面板 → **符号样式：标准** / **符号样式：Apple**。

切换立即生效，重启后仍然保留。它只改变显示：在 Linux 上，两种样式下快捷键本身都使用 **Ctrl**。

## 按键 {#tasten-linux}

本手册用 Mac 的符号书写快捷键。在 Linux 上：

| 手册中 | Linux 上 |
|---|---|
| ⌘ | Ctrl |
| ⌃ | Ctrl |
| ⇧ | Shift |
| ⌥ | Alt |
| ⇧⌘P（命令面板） | Ctrl+Shift+P |
| ⌃⌘T（添加到个人收藏） | Ctrl+Alt+B |

在 Linux 上，⌘ 和 ⌃ 是同一个键。因此“添加到个人收藏”有自己的快捷键，否则它会挡住“新建标签页”。

## 实现方式不同的功能 {#anders}

| Mac 上 | Linux 上 |
|---|---|
| 访达的废纸篓 | 桌面环境的回收站（与 Nemo 或 Nautilus 中的相同）。新增：**放回原处**把项目送回原来的位置。如果原位置已被占用，它会留在回收站里。 |
| 钥匙串 | 桌面环境的密码存储（GNOME Keyring、KWallet、KeePassXC）。如果没有运行任何密码存储，Manta 每次连接都会询问密码，并且不保存。 |
| 快速查看 | Manta 自带的快速预览。对于 PDF、视频和文稿，它显示第一页或一帧画面；要翻页或播放，按 Return 键用默认程序打开。 |
| `/Volumes` 下的宗卷 | **设备**下显示已挂载的磁盘、数据分区和网络共享，可移动介质可以**推出**。 |
| **打开方式** | 桌面环境为该文件类型登记的程序。 |
| 通过 `/Volumes` 的 SMB | 通过 GVfs 的 SMB，与桌面文件管理器相同。Manta 也会使用那里已挂载的共享。 |
| 聚焦（“这台 Mac”） | **此电脑**查询 `locate` 数据库：只按名称搜索，数据最多滞后一天。没有 `locate` 时，Manta 搜索个人文件夹。 |
| macOS 的插件沙盒 | bubblewrap（`bwrap`）。没有它时，插件不在沙盒中运行，设置里会说明。 |
| 拖到其他程序 | 在 X11 下可用：拷贝，按住 Shift 则移动。 |
| OneDrive、Dropbox、Google Drive | Manta 显示电脑上已配置的同步程序的文件夹（Dropbox、`onedrive`、Nextcloud、由桌面环境挂载的 Google Drive）。 |
| 系统负载 | CPU 和内存；没有 GPU 负载。 |

## Linux 上没有的功能 {#fehlt}

这些功能依赖 macOS，在 Linux 上已隐藏：

- 访达标签、iCloud 云盘和 Box
- 简介窗口中的**已锁定**、**不可见**和聚焦注释
- 单个云文件的同步状态（“仅在云端”）和立即下载
- 图像工具插件（快速操作可用 ImageMagick 缩小和转换图片）
- 报告问题和提出建议（这些表单属于原项目）
- macOS 的文件图标

## 更新 {#updates-linux}

在 Linux 上，Manta 同样从 manta-filemanager.com 获取更新：它会下载新的 AppImage，检查其大小、校验和与签名，并替换启动它的那个文件。这只有在 Manta 以 AppImage 方式运行并且对所在文件夹有写权限时才可行。绝不会下载 Mac 版的更新。

如果你自己构建 Manta，可以在 `~/.config/Manta/update-feed.json` 中填写自己的更新源；它会取代内置的更新源：

```json
{
  "feed_url": "https://example.org/manta-linux/update.json",
  "public_key": "…"
}
```

如何搭建这样的更新源，见源代码中的 `docs/updates.md`。

## Manta 使用的系统组件 {#voraussetzungen-linux}

缺少下列某个程序时，只是旁边对应的功能不可用；Manta 会说明缺少什么。

| 程序 | 用途 |
|---|---|
| `gio`、`gvfs-backends`、`gvfs-fuse` | SMB 共享、推出、插件使用回收站 |
| Secret Service（如 `gnome-keyring`） | 保存密码 |
| `pdftoppm`（poppler-utils）、`ffmpegthumbnailer` | PDF 和视频的缩略图 |
| `bwrap`（bubblewrap） | 插件沙盒 |
| `locate`（plocate） | **此电脑**搜索 |
| `docker`、`kubectl` | 边栏中的容器和 Pod |
| ImageMagick、`zip`、`unzip`、`xclip` | 自带的快速操作 |

Linux Mint 上大多已经安装。
