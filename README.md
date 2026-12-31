# Smooth-U-Evo

**Windows 11 x64 上的悬浮任务栏与开始菜单**　·　[下载最新版](https://github.com/wyunlong2000/Smooth-U-Evo/releases/latest)　·　[中文使用指南](docs/zh-CN.md)　·　[English](docs/en.md)　·　[更新日志](CHANGELOG.md)

![Smooth-U-Evo 的悬浮栏，包含系统监控、时钟、输入法、媒体胶囊和窗口按钮](docs/images/u-bar.png)

Smooth-U-Evo 是基于 [Smooth U](https://github.com/Walifun/Smooth-U) 继续开发的版本，由 [wyunlong](https://github.com/wyunlong2000) 维护。它保留 Smooth U 的窗口切换、媒体控制、日历、便签和计时器、简体中文、可整理的开始菜单，以及隐藏任务栏后仍能看见的精简状态栏，并在此基础上继续改进。

## 1.4.1 更新

Alt+Tab 切换器的选择框只跟随键盘操作；鼠标悬停窗口卡片会显示淡高亮但不移动选择框，点击任意卡片直接打开对应窗口。完整发布说明见[更新日志](CHANGELOG.md#141)。

## 1.4.0 更新

托盘区新增「后台运行」入口，可查看全部后台图标并设置固定项，Win+B 也会打开同一面板；固定托盘图标可从本地快照和 Windows 通知区域历史恢复，消息提醒改为按程序独立闪烁，直到对应程序进入前台。输入法标识支持 Win+Space 和更多第三方输入法，完整栏天气前显示设置地点，运行中应用指示点更清晰；应用区悬停、悬浮表面阴影和设置拖动响应同步优化。完整发布说明见[更新日志](CHANGELOG.md#140)。

## 1.3.0 更新

首页日历新增事件标题显示与农历日期，农历仅在中文界面且当天没有日程、节假日或二十四节气时显示；月视图按最多六周保持高度一致，并把多余空间分配给上方列表。首页滚轮现在仅在列表或日历区域生效。快捷设置的亮度与音量滑块直接显示百分比并移除背景胶囊，点击底栏其他区域可关闭已打开的面板。完整发布说明见[更新日志](CHANGELOG.md#130)。

## 1.2.0 更新

窗口切换器按最近使用顺序排列应用；Electron 程序启动时漏注册的托盘图标可自动恢复。完整发布说明见[更新日志](CHANGELOG.md#120)。

## 1.1.0 更新

新增 `YYYY/MM/DD` 日期格式，修复输入模式标识闪烁、日期与时间基线未对齐，以及整条底板中的胶囊上下不居中问题。完整发布说明见[更新日志](CHANGELOG.md#110)。

## 1.0.0 更新

Smooth-U-Evo 首个版本，基于 Smooth U 0.6.1 继续开发。新增单图标放大样式、整条底板（仅在窗口最大化时显示）和托盘图标提醒；「设置 → 关于」改为打开本项目 GitHub 仓库的链接，并修复底板空白区域误触发胶囊悬停抬升的问题。程序名称、数据目录、安装位置和更新渠道均改为 Smooth-U-Evo，详见[更新日志](CHANGELOG.md#100)。

---

## 旧版 Smooth U 更新记录

以下为原 Smooth U 项目在 0.5.1 至 0.6.1 期间的更新说明，按版本从新到旧排列。

### 0.6.1 更新

音乐胶囊保留封面、曲目信息和音频可视条。点击展开后可切歌、播放或暂停，并按播放器能力调整播放模式和应用音量。新增单应用静音、液态玻璃、日期格式、分应用平滑滚动和无线设备电量。详见[使用指南](docs/zh-CN.md#音乐与音量)。

本次整合参考并移植了 [basarersek/smooth](https://github.com/basarersek/smooth/tree/5be2ab51199d86e924e522f6114b7dad1e5eec05) 的合成、设备、电量、滚动和音量控制，以及 [ShouHe158/Smooth-U](https://github.com/ShouHe158/Smooth-U/tree/65cd61a6c618982cd78de074affc2510461f8c86) 的媒体、音频会话与网易云控制实现。感谢两位作者及各项目贡献者。

### 0.6.0 更新

同步 [Smooth v0.6.0](https://github.com/fursonek/smooth/releases/tag/v0.6.0)。新增 16 种界面语言、多语言日程和计时、最小化窗口预览、剪贴板批量清理和个人日程倒计时。设置可保持打开，Win 和 Alt+Tab 在全屏游戏中也会遵循你的快捷键设置；窗口切换器按最近使用顺序排列应用。

保留 Smooth U 的开始菜单收纳、输入法切换、精简栏、独立定位与高优先自启。圆形桌面按钮支持靠边放置。音乐胶囊继续使用当前播放器的音频，低音量时频谱更灵敏。[查看更新记录](CHANGELOG.md)

### 0.5.2 桌面音乐识别

播放网易云音乐后，胶囊可通过音频会话和窗口标题显示歌名与歌手。也支持 QQ 音乐、酷狗、酷我、Spotify 和 foobar2000 的常见标题格式。展开胶囊可切换来源。仅有标题信息时，点击「打开」回到播放器。详见[中文指南](docs/zh-CN.md)。

### 0.5.1 新功能

同步 [Smooth v0.5.0](https://github.com/fursonek/smooth/releases/tag/v0.5.0)。在快捷设置里固定托盘图标、分应用调音，在窗口预览里控制播放。悬浮栏新增多屏应用筛选、浮动面板、图标大小和中键关闭选项。[查看全部更新](CHANGELOG.md)

![托盘图标固定界面](docs/images/tray-pins.png) ![应用音量混合器](docs/images/mixer.png)

## 下载与运行

1. 在 [Releases](https://github.com/wyunlong2000/Smooth-U-Evo/releases/latest) 下载 **Smooth-U-Evo-x64.zip**，解压到打算长期使用的位置。需要单文件时也可以下载 **Smooth-U-Evo.exe**。
2. 若正在运行原版或旧中文版，请先退出。双击解压目录中的 **Smooth-U-Evo.exe**，按首次设置页面选择是否替代系统任务栏和接管快捷键。
3. 再次启动同一个程序即可打开设置。界面语言可在 **Settings → General → Language → 简体中文** 中切换。

退出时，右键时钟并选择「退出」。如果程序异常结束后 Windows 任务栏仍未恢复，请在程序所在文件夹打开 PowerShell，运行 `& '.\Smooth-U-Evo.exe' --restore`。

## 从原版到 Smooth-U-Evo

### 开始菜单

| 固定区和栏目折叠 | 收纳文件夹 |
| --- | --- |
| ![最近使用已折叠](docs/images/u-start-folded.png) | ![展开后可移出应用或解散文件夹](docs/images/u-start-folder.png) |

- **从应用栏展开**。菜单向屏幕中央弹性展开，窗口按钮保持可见。时钟面板从时钟栏展开。
- **拖动整理**。拖到图标之间可以排序，拖到另一个图标中央可以创建文件夹。解散文件夹会保留里面的应用。
- **按需折叠**。「已固定」「最近使用」「所有应用」分别记住展开状态。只展开固定区时，屏幕空间足够可直接显示 5 行 × 6 个栏位。
- **回收站**。右键系统回收站即可选择「清空回收站」，由 Windows 显示删除确认。

### 悬浮栏与输入法

| 精简状态栏 | 输入法菜单 |
| --- | --- |
| ![精简栏显示时间、电量和输入法等信息](docs/images/u-compact.png) | ![选择 Windows 键盘布局](docs/images/u-menu-language.png) |

| 功能 | 使用方法 |
| --- | --- |
| 调整位置 | 在「设置 → 悬浮栏」中拖动预览卡片排序，再为每个组件调整水平位置。 |
| 精简状态栏 | 隐藏完整栏时，单独保留时间、日期、电量、输入法或网络与音量状态。可独立选择屏幕边缘、水平位置和边距。 |
| 防误触与隐藏延迟 | 精简栏附近的同侧屏幕边缘不触发完整栏。鼠标离开后默认等待 400 毫秒，支持 0 至 3000 毫秒。 |
| 托盘与提醒 | 点击托盘区末尾的箭头查看全部后台图标并设置固定项；Win+B 也可打开。有提醒的图标会独立闪烁，对应程序进入前台后停止。 |
| 窗口切换 | 按住 Alt+Tab 切换窗口，按最近使用顺序排列；鼠标悬停只高亮卡片，点击任意卡片直接打开，选择框只跟随键盘。 |
| 切换输入法 | 状态栏跟随 Win+Space 切换并区分微软拼音、微软五笔和第三方输入法；点击语言标识选择键盘布局，支持的输入法还可切换中英文模式。 |
| 阴影与对齐 | 在「设置 → 外观」中调整阴影的水平、垂直偏移和透明度，并统一应用到整条底板、展开面板和所有悬浮表面。所有栏区悬停时统一上移并回落。 |
| 中文输入 | 搜索「计时 10 分钟」，或在日历中输入「明天下午3点看牙」。 |

### 登录时启动

在 **设置 → 常规 → 随 Windows 启动** 中选择「关闭」「常规」或「高优先」。常规模式使用 Windows 启动项。高优先模式使用当前用户的登录计划任务，不额外设置等待时间，初始化完成后恢复正常进程优先级。实际启动时间取决于系统负载。

![Smooth-U-Evo 常规设置和登录启动选项](docs/images/u-settings-general.png)

## 数据、更新与迁移

- 设置和个人数据保存在 `%LOCALAPPDATA%\Smooth-U-Evo`。旧版 Smooth U 的数据位于 `%LOCALAPPDATA%\Smooth U`，升级时请先关闭旧版自启并退出程序，再把需要的配置文件复制到新目录，详见[迁移步骤](docs/zh-CN.md#从旧版迁移)。
- 自动检查更新使用本仓库的 [Releases](https://github.com/wyunlong2000/Smooth-U-Evo/releases)，可在「设置 → 关于」中关闭。安装更新前程序会核对文件大小、SHA-256 和版本。此版本未进行代码签名。
- 剪贴板历史保存在本机。启用天气、日历订阅和 GitHub 动态等功能时，会向相应服务请求数据。请勿公开个人配置、剪贴板记录或包含私人信息的诊断文件。

## 构建与许可

使用 Windows 11 x64、Rust 1.90 或更新版本和 Visual Studio C++ 构建工具。构建、检查和打包步骤见[开发指南](CONTRIBUTING.md#building)，发布流程见[版本发布](CONTRIBUTING.md#making-a-release)。

[参与开发](CONTRIBUTING.md) · [界面与架构](docs/DESIGN.md) · [原项目说明](https://github.com/fursonek/smooth/tree/bb7839b2af36fa1b388bcac12f394ab8915d536e)

最初基于 Smooth 0.4.0 的 [bb7839b](https://github.com/fursonek/smooth/commit/bb7839b2af36fa1b388bcac12f394ab8915d536e)，现已同步 [Smooth 0.6.0](https://github.com/fursonek/smooth/tree/v0.6.0)，由 Walifun 独立维护。感谢原作者和所有贡献者。Smooth U 是非官方衍生项目，与原作者和 Microsoft 均无隶属关系。

本仓库 [Smooth-U-Evo](https://github.com/wyunlong2000/Smooth-U-Evo) 在 [Walifun/Smooth-U](https://github.com/Walifun/Smooth-U) 的基础上继续开发，现由 [wyunlong](https://github.com/wyunlong2000) 接手维护。感谢原项目 [fursonek/smooth](https://github.com/fursonek/smooth) 的作者 fursonek，以及 [Smooth U](https://github.com/Walifun/Smooth-U) 的维护者 Walifun 和所有贡献者。本仓库自 2026-12-28 起基于 Smooth U 0.6.1 修改，沿用 GNU GPL v3.0。

项目整体沿用 [GNU GPL v3.0](LICENSE)。`motion`、`shapes`、`compose` 保留各自的 MIT 或 Apache-2.0 许可。天气数据来自 [Open-Meteo](https://open-meteo.com/)（CC BY 4.0）。Windows 是 Microsoft 的商标。截图使用程序内置演示数据。
