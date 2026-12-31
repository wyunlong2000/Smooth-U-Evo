# Smooth-U-Evo 更新日志

## 1.4.1

### 窗口切换

- Alt+Tab 切换器中的鼠标悬停不再移动选择框，选择框只跟随键盘操作（Tab、Shift+Tab、方向键和数字键）；悬停的窗口卡片会显示淡高亮，点击任意卡片直接打开该窗口。

### 下载与更新

Windows 11 x64 用户可下载 Smooth-U-Evo-x64.zip 解压运行，或直接下载 Smooth-U-Evo.exe。手动更新时请先退出程序，再替换可执行文件；现有设置和个人数据保留在 %LOCALAPPDATA%\Smooth-U-Evo。

感谢 Walifun/Smooth-U、basarersek/smooth 和原项目 fursonek/smooth 的贡献者。项目整体采用 GPL-3.0-only，motion、shapes、compose 保留 MIT 或 Apache-2.0 许可。

## 1.4.0

### 托盘与提醒

- 托盘区末尾新增后台运行入口，可展开全部后台图标并切换固定显示项；Win+B 与溢出数量会打开同一面板，面板打开期间提醒继续闪烁。
- 托盘图标会保存可见图像和所属程序信息；启动后从本地快照或 Windows 通知区域历史恢复仍有效的固定图标，并继续为 Electron 程序漏注册的图标做有限次重新注册。
- 有新通知或需要关注的程序会让对应托盘图标独立闪烁，不再显示黄色背景和右上角红点；对应程序打开到前台后停止闪烁，空白动画帧不会覆盖图标。

### 输入法与状态栏

- 输入法状态标识跟随 Win+Space 切换，读取当前窗口的活跃 TSF 配置；微软拼音显示「拼」，微软五笔显示「五」，第三方输入法显示名称的首个字母或字符，例如豆包输入法显示「豆」、搜狗输入法显示「搜」。
- 完整悬浮栏的天气项先显示设置的地点，再显示天气图标和温度；运行中应用的底部指示点加宽、加高并提高对比度，更容易辨认。

### 界面与交互

- 悬浮栏的所有栏区，包括应用区，在鼠标悬停时上移，离开后回落。
- 悬浮栏阴影设置统一应用到整条底板、展开面板、菜单、提示和拖动预览等悬浮表面。
- 拖动设置滑块时只刷新相关设置区域，并合并后续重绘、样式重建和配置写入；文本测量和 DirectWrite 文本布局使用缓存，减少重复计算。

### 下载与更新

Windows 11 x64 用户可下载 Smooth-U-Evo-x64.zip 解压运行，或直接下载 Smooth-U-Evo.exe。手动更新时请先退出程序，再替换可执行文件；现有设置和个人数据保留在 %LOCALAPPDATA%\Smooth-U-Evo。

感谢 Walifun/Smooth-U、basarersek/smooth 和原项目 fursonek/smooth 的贡献者。项目整体采用 GPL-3.0-only，motion、shapes、compose 保留 MIT 或 Apache-2.0 许可。

## 1.3.0

### 首页日历与农历

- 首页日历在日期格下方显示第一条日程标题，其余事件以圆点表示；月份标题旁新增事件标题显示开关，月/周展开箭头会随当前状态切换方向。
- 节假日订阅中的补班标题在日期格和日程列表中显示为「调休」，避免长标题挤压日期格。
- 开启事件标题显示时，中文界面会在没有日程、节假日或二十四节气的日期格下方显示农历日期；存在这些内容时优先显示它们。
- 月视图按最多六周保持面板高度一致；少于六周时，把多余高度分配给上方列表，屏幕高度不足时优先压缩列表，日历底部保持可见。
- 首页滚轮按鼠标位置生效：位于列表区域时滚动列表，位于日历区域时按月/周视图翻页，位于音乐播放器、计时器、标题等其他区域时不产生效果。

### 快捷设置与面板

- 快捷设置中的亮度和音量滑块直接显示百分比，移除数值外侧的背景胶囊；文字跨过滑块填充边界时自动切换对比色。
- 点击底栏中不属于当前面板的区域会关闭已打开的面板；点击面板内部、打开菜单、居中窗口或悬停面板时保持原有行为。

### 下载与更新

Windows 11 x64 用户可下载 Smooth-U-Evo-x64.zip 解压运行，或直接下载 Smooth-U-Evo.exe。手动更新时请先退出程序，再替换可执行文件；现有设置和个人数据保留在 %LOCALAPPDATA%\Smooth-U-Evo。

感谢 Walifun/Smooth-U、basarersek/smooth 和原项目 fursonek/smooth 的贡献者。项目整体采用 GPL-3.0-only，motion、shapes、compose 保留 MIT 或 Apache-2.0 许可。

## 1.2.0

### 窗口切换与托盘

- 窗口切换器按最近使用顺序排列应用，同一轮 Alt+Tab 中列表保持稳定；切换历史会移除已关闭的窗口，并处理窗口句柄复用和所属对话框。
- 修复 Electron 程序先于 Smooth-U-Evo 启动时，后续托盘图标更新被忽略的问题。程序会有限次请求缺失图标重新注册，并在托盘中显示应用名称。

### 下载与更新

Windows 11 x64 用户可下载 Smooth-U-Evo-x64.zip 解压运行，或直接下载 Smooth-U-Evo.exe。手动更新时请先退出程序，再替换可执行文件；现有设置和个人数据保留在 %LOCALAPPDATA%\Smooth-U-Evo。

感谢 Walifun/Smooth-U、basarersek/smooth 和原项目 fursonek/smooth 的贡献者。项目整体采用 GPL-3.0-only，motion、shapes、compose 保留 MIT 或 Apache-2.0 许可。

## 1.1.0

### 日期与输入法

- 在「设置 → 常规 → 日期格式」增加年/月/日选项，按 YYYY/MM/DD 显示日期，例如 2026/12/29。
- 修复前台程序繁忙时，时钟旁的「中」「英」输入模式标识反复消失和出现的问题。
- 修复日期与时间的文字基线未对齐的问题。

### 悬浮栏

- 修复整条底板中的胶囊上下不居中问题，屏幕顶部和底部布局均保持上下等距。

### 下载与更新

Windows 11 x64 用户可下载 Smooth-U-Evo-x64.zip 解压运行，或直接下载 Smooth-U-Evo.exe。手动更新时请先退出程序，再替换可执行文件；1.0.0 的设置和个人数据保留在 %LOCALAPPDATA%\Smooth-U-Evo。

感谢 Walifun/Smooth-U、basarersek/smooth 和原项目 fursonek/smooth 的贡献者。项目整体采用 GPL-3.0-only，motion、shapes、compose 保留 MIT 或 Apache-2.0 许可。

## 1.0.0

Smooth-U-Evo 首个版本，基于 Smooth U 0.6.1 继续开发。项目名称、程序显示名、数据目录、安装位置、快捷方式和更新渠道均改为 **Smooth-U-Evo**。

### 界面与交互

- 图标放大新增样式选项：默认只有鼠标指向的图标放大，也可选择让附近图标一起放大。
- 新增「整条底板」选项：开启后，当有窗口最大化时用整条底板填满底部预留空间，胶囊只保留外圈；显示桌面或只有小窗口时不显示底板。
- 修复鼠标移到整条底板的空白区域时，胶囊错误触发悬停抬升的问题；空白区域仍可右键打开栏菜单。
- 「设置 → 关于」移除原作者的赞助按钮，改为打开本项目 GitHub 仓库的链接。

### 托盘与提醒

- 有新通知或需要关注的程序会在托盘图标上显示提醒标记，先闪烁一段时间后保持常亮；点击托盘图标或切换到该程序后标记消失，30 分钟后自动过期。

### 下载与更新

Windows 11 x64 用户可下载 **Smooth-U-Evo-x64.zip** 解压运行，或直接下载 **Smooth-U-Evo.exe**。手动更新时请先退出 Smooth-U-Evo，再替换原程序。

旧版 Smooth U 的数据位于 `%LOCALAPPDATA%\Smooth U`，新版改为 `%LOCALAPPDATA%\Smooth-U-Evo`。如需沿用旧设置，请先退出旧版，将旧目录中需要的配置文件复制到新目录。程序内更新改为从本仓库的 Releases 获取。

感谢 [basarersek/smooth](https://github.com/basarersek/smooth) 和原项目 [fursonek/smooth](https://github.com/fursonek/smooth) 的贡献者。

## 0.6.1

### 音乐与音量

- 点击音乐胶囊展开两排控制区，可切歌、播放或暂停，并按播放器能力切换播放模式和调节应用音量。移除时间进度条，减少刷新。收起时仍只显示封面、曲目信息和音频可视条。
- 当网易云音乐桌面版未提供 Windows 媒体会话时，Smooth U 会尝试使用客户端的播放控件。快捷设置中的音量混合器支持单独静音应用。

### 外观与交互

- 新增液态玻璃，可调节模糊、边缘折射、色散和拉伸。优先使用硬件绘制与系统实时合成，复用玻璃图层。开启时会提示可能出现的卡顿。
- 玻璃背景分辨率提供 33.3%、25%、20% 和 16.7% 四档，默认 25%。降低比例不影响文字和图标的清晰度。
- 改善部分 Windows 11 设备上的玻璃显示。实时模糊不可用时使用模糊壁纸，着色过强时可一键重置。图标放大可独立于系统动画开关使用。
- 恢复四格开始图标，增加日期格式选项。平滑滚动可按应用设置速度、惯性、加速和方向。

### 通知与设备

- 点击 Chrome 稳定版的网页通知时，将原始点击信息交还 Chrome，由网站决定打开的页面。激活失败时保留通知。
- 新增无线外设电量环、充电状态和低电量提醒，实际读数取决于设备和驱动。
- 在「设置 → 关于」增加爱发电、Ko-fi 和赞助名单入口。

### 下载与更新

Windows 11 x64 用户可下载 **Smooth-U-x64.zip** 解压运行，或直接下载 **Smooth-U.exe**。手动更新时请先退出 Smooth U，再替换原程序。已有配置会保留。

感谢 [basarersek/smooth](https://github.com/basarersek/smooth)、[ShouHe158/Smooth-U](https://github.com/ShouHe158/Smooth-U) 和原项目 [fursonek/smooth](https://github.com/fursonek/smooth) 的贡献者。

## 0.6.0

### 0.6.0 同版本修复

修复「显示桌面」水平位置在 50% 时跳到最右侧的问题。手动设置的 50% 会在重启后保留。按钮在末尾默认靠右时，滑块显示 100%。已安装早期 0.6.0 的用户请退出程序后重新下载并替换同名文件。

### 本版更新

同步 [Smooth v0.6.0](https://github.com/fursonek/smooth/releases/tag/v0.6.0)，保留 Smooth U 的设置、开始菜单、精简状态栏和高优先自启。

### 桌面与快捷键

- 界面支持 16 种语言。设置中的语言选择和时钟旁的输入法切换各自独立。日程和计时器也能识别已安装键盘对应的语言。
- 在「设置 → 快捷键」决定全屏游戏中的 Win 和 Alt+Tab 行为。单按 Win 打开 Smooth U 后，点菜单外、按 Esc 或再按 Win 可返回原窗口。窗口切换器新增最小化窗口预览。
- Win+N 打开通知，Win+Ctrl+V 打开分应用音量，Ctrl+Esc 打开开始菜单。设置窗口可在操作其他应用时保持打开。
- 圆形「显示桌面」按钮排在最后且空间足够时靠右侧屏幕边缘摆放。自定义位置优先。再次点击仅恢复本次收起的窗口。
- 修复原生开始菜单重复弹出、资源管理器重启后托盘图标丢失、托盘菜单越界与双击、最大化窗口避让、中文输入法预编辑和窗口预览刷新问题。

### 主面板、音乐与隐私

- 点击主面板中的歌曲封面或标题可打开播放器。保留网易云本地封面匹配、可选联网查询和圆形封面，频谱只跟随当前播放器，并改善低音量下的响应。
- 支持个人日程倒计时、Wi-Fi 重新扫描和从 Claude 桌面应用读取额度。改进网络连接、亮度、电池状态、日历解析、应用搜索和动态壁纸兼容性。
- 剪贴板可一键清除未保留内容，也可逐条复制、保留或删除。来自通知的验证码默认不再写入磁盘，升级时清理旧的未固定验证码。

旧版简体中文设置自动兼容。升级前请备份数据，退出旧版后再替换程序。更多用法见[中文指南](https://github.com/Walifun/Smooth-U/blob/v0.6.0/docs/zh-CN.md)。

## 0.5.3

### 0.5.3 同版本修复

修复了点击「显示桌面」无反应的问题。再次点击只恢复本次收起的窗口，原本已最小化的应用保持原样。已安装早期 0.5.3 的用户请重新下载并覆盖安装。

### 桌面与托盘

- 新增圆形「显示桌面」按钮，点击显示桌面，再点一次恢复窗口。沿用旧布局的用户可在「设置 → 悬浮栏」中添加。
- 修复 QQ 等应用的托盘右键菜单超出屏幕底部的问题，按点击所在屏幕的工作区调整位置。
- 启用 Win 键接管后，全屏游戏中单按 Win 仍由 Smooth U 处理，保留 Win+Tab、Alt+Tab 等系统快捷键。部分独占全屏游戏的表现仍待验证。

### 音乐胶囊

- 封面改为圆形，优先使用系统媒体会话提供的图片，并支持按歌名和歌手读取网易云音乐本地缓存。找不到匹配封面时保留应用图标。
- 「设置 → 主面板 → 联网获取专辑封面」默认关闭。开启后，本地缺少封面时会将歌名和歌手发送给 MusicBrainz，并通过 Cover Art Archive 获取图片。
- 音频可视条跟随当前播放器进程。无法确定音频来源时保持静止，共用音频进程的多个浏览器标签页无法单独区分。

**已知问题**　Win+Tab 任务视图底部仍可能保留系统任务栏的空位。

**更新方法**　退出旧版，解压 `Smooth-U-x64.zip`，用其中的 `Smooth U.exe` 替换原目录中的同名文件。设置沿用旧版。程序未签名，源码按 GPL-3.0 发布。

## 0.5.2

### 胶囊支持桌面音乐播放器

- 在没有 Windows 媒体信息时，结合本机音频会话和播放器窗口标题识别歌名、歌手及播放状态。新增网易云音乐、QQ 音乐、酷狗、酷我、Spotify 和 foobar2000 的常见标题格式。
- 桌面音乐播放时优先显示。多个来源并存时，可展开胶囊，点击音乐卡片右上角的切换按钮。
- 播放器提供 Windows 媒体会话时，继续使用原生封面、进度和控制功能。仅能读取窗口标题时显示应用图标和「打开」按钮，可回到播放器操作。

网易云音乐 Windows 3.1.46 已验证曲目信息读取。其他客户端的版本、标题格式及音频输出模式会影响识别。音频会话状态仅作为播放状态的近似判断。所有识别均在本机完成。

退出旧版后解压 Smooth-U-x64.zip，替换原目录中的 Smooth U.exe。设置沿用旧版。程序未签名，源码按 GPL-3.0 发布。

## 0.5.1

### 同步 [Smooth v0.5.0](https://github.com/fursonek/smooth/releases/tag/v0.5.0)

- 在快捷设置中固定托盘图标，展开音量旁的箭头即可分别调节各应用音量。播放器窗口预览支持上一首、播放或暂停、下一首。
- 在「设置 → 悬浮栏」选择各屏幕显示哪些应用、浮动面板、16–32 像素的应用图标和中键关闭应用。中键关闭默认关闭，开启后会关闭该应用的所有窗口。
- 支持磁盘活动率、跟随 Windows 强调色和 HDR 屏幕亮度调节。
- 改进跨盘索引搜索、应用列表刷新、通知跳转、游戏识别、设置滚动位置、托盘图标清晰度和 Windows 10 的兼容处理。
- 修复任务栏进度导致的应用崩溃、托盘菜单遮挡、浏览器多配置、无边框窗口、屏幕覆盖层、Alt+Tab、多屏切换和亮度目标问题。修复日历时区、工作日和持续时间解析、计时器小数、截图重复动画与取色预览问题。

### Smooth U 兼容改动

新增选项已翻译为简体中文。保留居中开始菜单、拖动收纳、栏目折叠、输入法、精简状态栏、悬浮栏位置与阴影、隐藏延迟和高优先自启。启用浮动面板后，从精简栏打开的时钟和快捷设置跟随精简栏位置。

### 升级

请退出旧版后解压 Smooth-U-x64.zip，使用其中的 Smooth U.exe 替换同名程序。原有 Smooth U 设置会继续使用。单文件 Smooth-U.exe 与压缩包内的程序相同，均未签名。感谢 fursonek 和所有上游贡献者，完整列表见[上游发布说明](https://github.com/fursonek/smooth/releases/tag/v0.5.0)。源码按 GPL-3.0 发布。

## 0.5.0

### Smooth U 首个公开版本

基于 fursonek/smooth 0.4.0（bb7839b）独立维护，适用于 Windows 11 x64。解压 Smooth-U-x64.zip 后运行 Smooth U.exe，或直接下载 Smooth-U.exe。两个文件中的程序相同，均未签名。请先退出旧版，避免同时接管任务栏。

### 新增与改进

- 新增简体中文界面、中文日期、计时和日程输入。
- 开始菜单从应用栏展开，保留窗口按钮。固定应用支持拖动排序、文件夹、栏目折叠和最多五行预览。回收站右键菜单可调用系统清空确认。
- 时钟栏支持切换键盘布局和部分输入法模式。时钟面板从状态栏展开。
- 悬浮栏支持调整顺序、水平位置、阴影和隐藏延迟。隐藏时可显示独立的精简状态栏，附近屏幕边缘设有防误触区。
- 统一常规栏高度和设置卡片高亮，新增高优先登录自启。

### 升级提示

Smooth U 使用单独的数据目录和更新渠道。迁移前请先关闭旧版自启，备份设置并退出旧版。详见[中文使用指南](https://github.com/Walifun/Smooth-U/blob/v0.5.0/docs/zh-CN.md)。本版本依据 [GPL-3.0](https://github.com/Walifun/Smooth-U/blob/v0.5.0/LICENSE) 发布，可下载下方 Source code 获取对应源码。

## Upstream Smooth 0.5.0

### New

- Icons of programs in the background can be pinned to the bar. Choose "Pin icons" in quick settings, or go to Settings → Bar → Tray
  icons.
- With a bar on every screen, each can show only the apps that have a window there. It is "Open apps" under Settings → Bar.
- Panels can float beside the bar, so nothing on it moves when they open. Turn on "Floating panels" under Settings → Bar.
- The preview of a player has buttons for previous, pause and next, and they reach that player and no other.
- The volume of each app is one click away: the arrow next to the volume in quick settings.
- The size of the app icons on the bar can be chosen, from 16 to 32 pixels.
- A middle click can close an app instead of opening a new window. There is a switch for it under Settings → Bar.
- The disk island can show how busy the disk is instead of the free space.
- The accent can be the one of Windows. That also follows programs with moving wallpapers when they set it.
- The brightness of a screen that shows HDR can be changed.

### Better

- Search finds files on all disks when Windows is set to index them.
- New programs show up in Start within seconds, and uninstalled ones leave it.
- A click on a notification opens what it is about when the program says where that is.
- The bar steps aside for more games, not only those from Steam.
- Another tab or another page of the settings changes only what is new, and the rest no longer blinks. Changing a colour or a size no
  longer takes you back to the top of the page.
- Icons in the notification area are sharp.
- A picture of the wallpaper stands in for the glass on Windows 10, and the icons there are no longer empty boxes. Smooth is still made
  for Windows 11.

### Fixed

- SourceTree and other programs that show their progress on the taskbar no longer crash at their start.
- Menus of icons in the background stay open, and the bar no longer covers their last entries.
- Pinned profiles of Chrome and Brave have their own icon, open, and keep their windows to themselves.
- The bar comes back over maximized windows that draw their own title bar.
- Programs that dim the screen or draw on it no longer make the bar go away.
- Alt+Tab goes to the previous window even when the pointer lies over another one.
- Turning off the bar on other screens no longer crashes Smooth when the settings are open on one of them.
- A laptop beside a bigger screen has its brightness back, and a screen that cannot be dimmed no longer dims another one.
- Events made in other time zones show at the right time. Events on weekdays stay away from the weekend, and those that give their length
  have one.
- "timer 1.5h" runs for an hour and a half, not for fifteen hours.
- A screenshot flies into the pill once, not twice.
- The preview of a colour stays in sight while you pick it.

Most of this was made by people who joined in since the last version. Thank you @yanexx01, @W4L0KI, @marotherwise, @ardakrt, @till-tus,
@AetherLapse, @usopp-sama, @VitorAf0nso, @desmonub, @juminai, @MihCWats, @samu-el, @Kukzze, @yrCodem, @uqruu8, @arex6240,
@Jnyananjan, @dlndaii, @n3vzery, @electr0x0 and everyone who wrote down what went wrong!

## 0.4.1

### Fixed

- Maximized windows end where the bar begins. The space for the bar was not kept before, so it covered their edge.
- Pinned programs like Steam and Proton VPN have their icon back, and open with a click.
- Icons of programs in the background stay in the list. Some of them, Proton VPN for one, were gone after a moment.
- Windows of programs that run as administrator come back when you click them on the bar.
- Pins keep the order they have on the Windows taskbar, also when some of the programs are open already.
- Smooth no longer closes right after its start on some versions of Windows when there are a few notifications.
- The bar no longer waits for the Windows taskbar to answer. That could make it hang, most of all on older versions of Windows 11.
- Events that repeat every month show all their dates, and "the second Tuesday" or "the last working day" are understood.

### Better

- Win+B goes to the icons of programs in the background. The arrow keys move between them, and Shift+F10 or the menu key opens their
  menu.

Most of this comes from people who found the cause or sent the fix. Thank you @sakazux, @sh-ayu, @pyrosensei, @pabloescobar-reborn,
@sivasaiboggu and @MortezaFp!

## 0.4.0

### New

- Win+V opens what you copied: texts, links, colours, files, and pictures large enough to see. Type to search, and Enter puts it
  right where you were typing. What you need often can be kept for good.
- A screenshot flies into the pill and waits there for a few seconds. Drag it into a chat or a folder, or point at it for a closer
  look and draw on it. It goes away by itself and stays in the list. If you would rather not see it, there is a switch under
  *Settings → Notifications*.
- Everything in the list can be dragged out into any program.

### Better

- The bar no longer comes out over a game or a video in full screen when the pointer gets to the edge of the screen.

## 0.3.1

### Better

- A program started from Start, from search or from the bar has the keyboard at once. Before, you often had to click into it first,
  most of all with browsers.

## 0.3.0

### New

- The menu of an app in Start and in search opens the location of its file, and uninstalls it after a question. Apps from the Store
  also have a way to their settings there.
- The menu of an app on the bar opens the location of its file too.

### Better

- Menus over a panel are frosted, so that the text under them no longer shines through.

## 0.2.0

The first version to download, and the first that can replace itself with the next one.

### New

- Smooth looks for new versions. The pill says when there is one, a click shows what is new, and one more click brings it. If the
  new version does not start, the old one takes its place again.
- Windows can be moved by dragging their preview out of the bar, also to another screen.
- The agents of T3 Code can speak up in the pill when they need an answer. It is off until you switch it on under Notifications.
- Apps found by searching can be pinned to Start.

### Better

- Alt+Tab lays windows out wider than tall, so two or three of them are next to each other.
- A bar that hides comes back faster, and spreads out from where the pointer is.
- AI limits take less room: small rings on the bar, everything else after a click.
