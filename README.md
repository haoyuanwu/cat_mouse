# 爪爪跟班 · Mewstep

一只跟着现有鼠标走的桌面猫咪。可选蓝猫、狸花、布偶和奶牛猫。主程序使用 Rust，在 Windows 创建原生透明窗口，在 macOS 创建 AppKit 面板。运行桌面猫和设置主页都不需要浏览器。

![蓝猫、狸花、布偶和奶牛猫](assets/cats.png)

[Windows 安装版](https://github.com/haoyuanwu/cat_mouse/releases/download/v0.1.3/Mewstep-Setup.exe) · [Windows 免安装版](https://github.com/haoyuanwu/cat_mouse/releases/download/v0.1.3/Mewstep.exe) · [macOS 安装包](https://github.com/haoyuanwu/cat_mouse/releases/download/v0.1.3/Mewstep-mac.dmg) · [设计和实现](docs/design.md)

## 安装与设置

- macOS 12 及以上版本支持 Apple 芯片和 Intel。打开 [Mewstep-mac.dmg](https://github.com/haoyuanwu/cat_mouse/releases/download/v0.1.3/Mewstep-mac.dmg)，将 Mewstep 拖入「应用程序」，再从「应用程序」启动。也可下载 [ZIP 版](https://github.com/haoyuanwu/cat_mouse/releases/download/v0.1.3/Mewstep-mac.zip)。升级时先从菜单栏退出旧版，替换应用后会保留已有设置。当前构建未使用 Apple Developer ID 签名，未经过公证，系统可能阻止直接打开。
- Windows x64 用户可运行 [Mewstep-Setup.exe](https://github.com/haoyuanwu/cat_mouse/releases/download/v0.1.3/Mewstep-Setup.exe)，按向导为当前用户安装。安装后可从开始菜单启动，也可以选装桌面快捷方式。想直接运行可下载 [Mewstep.exe 免安装版](https://github.com/haoyuanwu/cat_mouse/releases/download/v0.1.3/Mewstep.exe)。两种版本共用设置。升级或卸载前请先从托盘退出旧版。两个文件均未进行代码签名，Windows 可能提示未知发布者。
- Windows 上左键点任务栏托盘的猫咪，或再次打开程序，进入设置。右键点托盘猫咪可打开快捷菜单。托盘图标暂时不可用时，程序会自动重试。也可以再次打开程序，在设置页底部用「快捷菜单」切换功能或退出。
- 普通启动会显示设置主页。在命令后加 `--background` 可以仅启动桌面猫。关闭设置不会退出主程序。需要退出时，使用托盘或菜单栏的「退出爪爪跟班」。
- 「外观与声音」可换猫、调大小、不透明度、音量和毛线球光标。不透明度可在 10% 到 100% 之间连续调整。点击左侧的猫咪预览可以看到一次拍地。
- 切换「猫咪大小」时，桌面毛球和已开启的毛线球光标会同步缩放。「小」档保留原来的尺寸。毛球靠近屏幕边缘时，放大后会自动向内挪，滚动方向和旋转进度都会保留。
- 设置主页左下方和托盘菜单里的「丢个毛线球」控制同一只桌面毛球。开关自动保存，默认关闭。再次启动时会按上次的开关状态显示。
- 「跟随与动作」可调整跟随速度、休息间隔、贴近指针、鼠标响应、猛摇眩晕、减少动态效果和全屏自动隐藏。改动自动保存。选择「恢复默认」会恢复默认偏好。
- 「全屏时自动隐藏」默认开启。浏览器进入全屏、视频全屏播放、游戏切换到独占或无边框全屏时，猫咪、毛线球和光标装饰会收起，音效暂停。退出全屏或将鼠标移到普通桌面后，猫咪从当前指针位置恢复跟随。普通窗口最大化时仍显示猫咪。手动暂停的猫咪会保持暂停。
- 如需查看单帧，使用「动作图鉴与导出」。这是单独的离线查看器，可显示骨架、换方向、变速和导出 PNG。关闭它不影响桌面跟随。

## 鼠标操作

| 操作 | 猫咪动作 |
| --- | --- |
| 慢移、加速、掉头 | 跟随移动，按实际位移换步，头、身体和尾巴依次转向 |
| 左键单击 | 按下抬爪，短按松开后在点击位置拍地一次 |
| 左键长按 | 约 250 毫秒后保持伸爪，松开收爪 |
| 按住左键拖动 | 移动约 4 个逻辑像素后，猫在图标上方随拖动方向转身，前爪伸出，后腿跟步。停下时保持朝向，放下时不补拍 |
| 右键、中键 | 右爪拍地、双爪拍地 |
| 滚轮上下或触控板横向滚动 | 普通滚轮每格 90°，连续 4 格转一圈。松手后小猫会沿原方向逐渐减速，慢滚约 0.3 秒、快滚最多 1 秒，随后平滑起身。反向滚动立即换向，移动鼠标时小猫会边滚边跟随 |
| 小幅慢摇 | 呼噜并转圈 |
| 快速往返大幅甩动 | 连续猛摇两三次触发转晕摔倒，各方向均可，冷却 10 秒。拖动过程中不触发 |
| 停下，再轻移或快速移走 | 转身、坐下、趴下、睡觉。轻移伸懒腰，快速移走直接跟上 |
| 「丢个毛线球」 | 开启时在桌面放下一只静止的毛球。再次点击开关或右击毛球即可收起 |
| 左键单击毛球 | 点左侧向右滚，点右侧向左滚。滚动时从后方拍可加速，迎面拍会弹回，侧面拍会偏转 |
| 在毛球前方拍地 | 看准时机点击滚动路线。猫爪落下时碰到毛球，也能把它拍回去 |
| 按住毛球 | 截停滚动中的毛球。停住后松手，毛球留在原处 |
| 拖动毛球 | 猫咪跟着拖动方向转身、伸爪和迈步。快速松手把球甩出去，碰到屏幕边缘会反弹，随后逐渐减速 |

猫咪窗口始终允许点击穿透。拖动反馈依据左键和鼠标轨迹触发，选中文字、拖动窗口时也可能出现。程序不读取、修改或代替系统移动桌面文件。

鼠标经过毛球时，它会留在原地。多屏使用时，毛球留在放置它的显示器内，按住可将它拖到另一块屏幕。本次运行中，收起再打开毛球会恢复上次放置的位置。「响应点击、拖动和滚轮」控制猫咪的动作，关闭后仍能操作毛球。

猫和毛球交错时，球可以从猫身后滚过，也可以挡住离你更远的腿。拖动毛球或文件时，程序会临时提高猫咪窗口的显示层级，松手后恢复平常的前后关系。

Windows 的毛线球选项会将普通箭头临时换为球心可点击的毛线球。文本、链接和缩放指针保留原样。暂停、隐藏和退出会还原普通箭头。macOS 在现有指针旁显示毛线球。毛线球光标与可抛掷玩具是两项独立功能。

偏好保存在 Windows 的 `%LOCALAPPDATA%\Mewstep\settings.ini` 或 macOS 的 `~/Library/Application Support/Mewstep/settings.ini`。两套桌面程序都在本机处理鼠标输入。

## 从源码构建

需要稳定版 Rust 和 Python 3。离线图鉴通过 `wasm32-unknown-unknown` 编译并嵌入桌面程序。

### Windows

安装 Visual Studio C++ 构建工具和 Windows SDK，在项目根目录的 PowerShell 运行

```powershell
rustup target add wasm32-unknown-unknown
.\tools\build_windows.ps1
```

需要同时打包 Windows x64 安装版和免安装版时，安装 [Inno Setup 7](https://jrsoftware.org/isinfo.php)，再运行下面的命令。

```powershell
.\tools\build_windows.ps1 -Installer
```

此命令会静态链接 C 运行库，输出 `dist/Mewstep-Setup.exe` 和 `dist/Mewstep.exe`。安装向导采用[当前用户安装模式](https://jrsoftware.org/inno-setup/documentation/topic_setup_privilegesrequired.htm)，支持简体中文和英文。

使用 `-Launch` 可以更新并启动本目录的桌面版。如果免安装版正在运行且未指定该参数，脚本会保留正在使用的文件，并显示新程序的路径。安装包始终使用本次构建的程序。

### macOS

安装 Xcode 命令行工具，在项目根目录运行

```sh
rustup target add wasm32-unknown-unknown aarch64-apple-darwin x86_64-apple-darwin
sh tools/build_macos.sh
```

脚本生成通用应用和 ZIP。若要同时生成拖拽安装的 DMG，使用 Python 3.11 或更高版本，在独立构建环境安装打包工具并运行校验。

```sh
python3 -m venv target/dmg-env
target/dmg-env/bin/python -m pip install dmgbuild==2.0.0
PATH="$PWD/target/dmg-env/bin:$PATH" sh tools/build_macos.sh --verify --dmg
```

安装包输出到 `dist/Mewstep-mac.dmg`。校验会以只读方式挂载镜像，检查「应用程序」链接和双架构应用签名。正式对外发布前应完成发布签名、公证，并确认现有骨骼曲线和资源的授权范围。
