# Smooth-U-Evo for Windows 11

See the [changelog](../CHANGELOG.md) for release notes.

## Appearance and tray

Icon magnification can grow only the icon under the pointer, or neighbouring icons too. The Full-width dock appears while a window is maximised and keeps its islands vertically centred at either screen edge. Its empty space opens the bar menu on a right click. The weather item in the full status bar shows the configured town before the weather glyph and temperature, and running-app indicators are wider and easier to see. The About page links to this project's GitHub repository.

All bar islands, including the Apps island, rise while hovered and settle after the pointer leaves. Programs with new notifications or attention make their tray icon blink independently until the program is opened to the foreground; blank animation frames do not hide the icon.

The chevron at the end of the tray island opens a floating panel of every background icon, with a Pin icons view for choosing which stay on the bar. Win+B and the overflow count open the same panel, and alerts keep blinking while it is shown. Tray icons use saved snapshots and Windows notification-area history to restore still-valid pinned entries. When an Electron app registers its tray icon before Smooth-U-Evo starts, the program requests the missing icon again a limited number of times and keeps its tray entry visible. Alt+Tab orders app windows by recent use and keeps that order stable while Alt is held. The switcher selection follows only the keyboard; hovering a tile lights it up without moving the selection, and clicking any tile opens that window.

Clicking the bar outside an open panel closes it, while clicks inside the panel, menus, centered windows and hover panels keep their existing behaviour.

## Music and appearance

Click the music pill to open the player. The expanded view contains previous, play or pause, next, supported playback modes and per-player volume. NetEase Cloud Music can use its desktop playback controls when Windows has no media session. Open the player to seek within a track. An ambiguous audio session disables the volume slider. Open the mixer to mute individual apps.

Choose Liquid under Appearance to reveal Glass resolution. The default 25% scales the backdrop only. Select 33.3% for the original detail or 20% and 16.7% to reduce rendering work. Choose per-app wheel behavior under Scrolling. Add Device charge under Bar and enable low battery warnings in Notifications. Connected devices must expose battery data. These features build on [basarersek/smooth](https://github.com/basarersek/smooth) and Smooth U.

Brightness and volume sliders in Quick settings show the percentage directly on the track and switch text colour across the fill edge, with no separate background badge.

Shadow offsets and opacity apply to the full and compact bar, the full-width dock, expanded panels, menus, tips and dragged previews. Settings sliders refresh their local view while dragging and combine expensive repaint, style rebuild and save work. Text measurement and DirectWrite text layouts are cached by text and style.

## Date and keyboard

Under Settings → General → Date, choose the weekday, DD/MM/YY, MM/DD/YY or YYYY/MM/DD format. The date and time share a text baseline. Click the language badge beside the clock to select a keyboard, or the input mode to toggle it when supported. The active TSF profile is read for every refresh, so Win+Space changes update the badge. Microsoft Pinyin uses 拼, Microsoft Wubi uses 五, and third-party input methods use the first letter or character of their name, such as 豆 for Doubao or 搜 for Sogou. The last valid mode stays visible while the foreground app is briefly busy; a sustained failure clears it.

## Home calendar and wheel

In month view each date shows the first event title below its number, with dots for extra events. The text button beside the month heading toggles titles, and the month chevron follows the expanded state. Make-up workdays from holiday feeds are shown as "调休" in the date cell and agenda list.

When event titles are enabled, the Chinese interface shows the lunar date under dates without an event, holiday or solar term; those labels take precedence over the lunar date. Month view reserves six week rows so the panel height stays fixed. Unused rows expand the list above, and the list compresses first on short screens so the calendar footer remains visible.

The wheel scrolls the list while the pointer is over it and changes the month or week while over the calendar. It has no effect over the player, timer, heading or other home areas.

## Desktop music

When Windows media metadata is missing, Smooth-U-Evo can match local audio sessions with track titles in NetEase Cloud Music, QQ Music, KuGou, Kuwo, Spotify and foobar2000. Recognition depends on title format. Playback state is estimated from audio activity. Use Open to return to the player. Native sessions retain their own artwork and controls. Use the source button in the expanded pill to switch players.

## Bar controls

Includes [Smooth 0.5.0](https://github.com/fursonek/smooth/releases/tag/v0.5.0). Pin tray icons in Quick settings or open the volume arrow to mix apps. Under Settings → Bar, choose per-screen apps, floating panels, icon size and optional middle-click closing. The latter closes all windows of the selected app. Start remains centered, and floating Quick settings and Clock follow the compact bar.

[Download](https://github.com/wyunlong2000/Smooth-U-Evo/releases/latest) · [中文](../README.md) · [Build instructions](../CONTRIBUTING.md)

Smooth-U-Evo is based on Smooth U, an independent fork of [Smooth](https://github.com/fursonek/smooth/tree/bb7839b2af36fa1b388bcac12f394ab8915d536e) by Walifun, and is maintained by wyunlong.

![Smooth-U-Evo bar](images/u-bar.png)

## Getting started

Extract **Smooth-U-Evo-x64.zip** and run **Smooth-U-Evo.exe** on Windows 11 x64. Quit any older copy first. Use the setup screens to choose which taskbar and shortcuts to use. Launch the program again to open settings. Right-click the clock to quit. If the taskbar stays hidden after a crash, run `& '.\Smooth-U-Evo.exe' --restore` in PowerShell from the extracted folder.

## Changes from Smooth 0.4.0

- Start expands from the apps bar and leaves window buttons accessible. Reorder pins by dragging between icons, or drop onto an icon to create a folder. Collapse sections independently. With only pins expanded, up to 30 slots fit before scrolling on sufficiently tall screens.
- Right-click the Windows Recycle Bin in Start to empty it with the system confirmation dialog.
- Drag bar components in settings, tune their horizontal positions and adjust shadow offsets and opacity. The compact status bar has independent placement and display options. Its nearby screen edge ignores accidental reveals.
- Set the auto-hide delay from 0 to 3000 ms. Choose a keyboard layout beside the clock.
- Choose standard startup or fast sign-in. Fast mode uses a current-user scheduled task and temporarily raises process priority while starting.

## Data and updates

Settings live in `%LOCALAPPDATA%\Smooth-U-Evo` (Smooth U used `%LOCALAPPDATA%\Smooth U`). To migrate, disable startup in the old copy, quit both, back up both folders and copy only the old `config.toml` from `%LOCALAPPDATA%\Smooth U` into the new folder. Then set startup in Smooth-U-Evo. Keep private data out of bug reports.

Updates use this fork's releases. Disable checks in Settings → About. Binaries are unsigned. The complete source is available from the matching release tag under [GPL-3.0-only](../LICENSE). Original component licenses remain in their respective directories.
