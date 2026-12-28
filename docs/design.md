# 爪爪跟班的桌面实现

## 参考与取舍

[Cat Cursor 互动页](https://cat-cursor-xi.vercel.app/#play)的核心是让猫追随指针，根据速度切换步态，把点击、滚动、摇动和停顿转成短动作。[动作图鉴](https://cat-cursor-xi.vercel.app/#sheet)可以切方向、看骨架和逐帧观察。桌面项目沿用工作区已有的 `src/poses.rs` 关节曲线，另行绘制四只猫的轮廓、花色、眼睛、耳朵和毛线球。

滚轮的实际位移控制翻滚角度，鼠标控制位置。普通滚轮每格 90°，连续滚动 4 格转一圈。指针静止时猫原地翻滚，移动时跟随指针一起滚。停滚后，猫按最近的滚动速度沿原方向减速，慢滚约 0.3 秒、快滚最多 1 秒，停下后平滑起身。反向输入会清除之前的惯性，从当前角度立即往回滚。

普通滚轮没有抬手事件，前 50 毫秒留给连续输入，这段时间计入上述时长。触控板明确抬手时立即开始减速。macOS 忽略系统生成的惯性增量，避免与猫咪的减速动作叠加。惯性只改变翻滚角度，猫咪的位置始终由指针控制。

拖动时猫在图标上方跟着轨迹转身，停住时保持朝向。左键先抬爪，再按持续时间和位移分出单击、按住、拖动。快速甩动支持各方向并有冷却。实际效果会受系统缩放、指针采样和屏幕边缘限制影响。

## 性能方案

建议使用现在的 Rust 共享动画核心，加上各平台的小型透明窗口。绘制范围跟猫咪大小相关，只有猫咪所在的局部需要更新。Windows 和 macOS 的程序共享关节计算、动作衔接、毛色和设置布局。普通桌面运行不需要启动网页引擎。跨平台打包时额外嵌入离线图鉴，用户主动打开才会调用浏览器。

- Windows 的托盘宿主通过 [Raw Input](https://learn.microsoft.com/en-us/windows/win32/inputdev/about-raw-input) 接收鼠标输入。猫咪使用[分层窗口](https://learn.microsoft.com/en-us/windows/win32/winmsg/window-features#layered-windows)，用 [UpdateLayeredWindow](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-updatelayeredwindow) 提交带预乘透明度的图像。画面相同时仅调整窗口位置。帧计时与系统消息共同唤醒，避免高回报率鼠标令绘制次数失控。
- macOS 使用 [AppKit 事件监听](https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/EventOverview/MonitoringEvents/MonitoringEvents.html)和被动面板。猫咪和光标装饰通过 [ignoresMouseEvents](https://developer.apple.com/documentation/appkit/nswindow/ignoresmouseevents) 穿透点击。只有玩具本身接收拖拽。
- 普通箭头的替换独立于跟随动画。Windows 用 [SetSystemCursor](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setsystemcursor) 只改变普通箭头，并在启用前保留副本。辅助进程等待主程序结束，负责异常退出时的还原。macOS 的[光标隐藏接口](https://developer.apple.com/documentation/coregraphics/cgdisplayhidecursor%28_%3A%29)有前台应用限制，采用指针旁的装饰面板。

## 全屏自动隐藏

「跟随与动作」中的开关默认开启。按鼠标和毛线球所在的显示器判断覆盖范围，忽略小型浮层和播放器控件。屏幕被普通大窗口覆盖时，不再检查它背后的全屏窗口。鼠标移回另一块普通桌面后，猫咪继续跟随，留在全屏画面上的毛线球仍会隐藏。

- Windows 监视前台窗口及其覆盖范围的变化。检查时结合客户区、窗口样式和可见边框，排除桌面、任务栏、最小化及其他虚拟桌面的窗口。[GetWindowRect](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getwindowrect) 可能包含不可见的调整尺寸边框，因此无边框窗口还会查询 DWM 的可见边界。独占 Direct3D 游戏还会参考 [Windows 的全屏通知状态](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/ne-shellapi-query_user_notification_state)，只作用于游戏所在的显示器。
- macOS 综合 [AppKit 的全屏状态](https://developer.apple.com/documentation/appkit/nsapplication/currentsystempresentationoptions)和 [Core Graphics 的屏幕窗口信息](https://developer.apple.com/documentation/coregraphics/cgwindowlistcopywindowinfo%28_%3A_%3A%29)。只读取几何范围、层级、透明度和所属进程，无需截屏。遇到覆盖整屏且位于 Dock 层级的窗口时，核对所属应用的标识符。若为 `com.apple.dock`，继续检查下方的应用。同层的其他全屏窗口仍会触发隐藏。按显示器切换或定时刷新，避免逐帧查询窗口列表。
- 全屏期间暂停猫咪的动画、鼠标监听和音效，恢复系统指针。退出时重新定位到鼠标处，忽略在全屏期间开始并尚未结束的按键。自动隐藏不会改写设置，也不会取消手动暂停。
- Windows 在检查全屏前读取左键状态和待处理的按下事件。从普通桌面开始拖动时，当前屏幕只根据前台应用和独占游戏状态决定是否隐藏猫咪，忽略文件拖动预览。松手后保留约 140 毫秒，让系统撤掉临时图层。跨屏时重新判断目标屏幕，已进入全屏的应用不会因按下左键而唤回猫咪。

## 动作与关节

| 文件 | 职责 |
| --- | --- |
| `src/poses.rs` | 70 个姿态通道、步态周期、关键帧样条、拍地接触时刻、翻滚和趴睡曲线 |
| `src/motion.rs` | 采样、方向、移动、足底着地约束、抬爪与触地、动作切换、眩晕和毛线球运动 |
| `src/art/rig.rs` | 统一的三维关节和 22° 正交投影，关节决定头部、颈部、四肢、脚掌和尾巴的空间位置 |
| `src/art/body.rs`、`head.rs`、`skin.rs` | 分部位的深度遮挡，随身体转动的花色，轮廓和抗锯齿 |
| `src/stage.rs` | 屏幕缩放、边界、指针落点、偏好、托盘命令和图像缓存 |
| `src/platform/settings.rs` | 设置布局、命中范围、猫咪预览、滑块和快捷键 |
| `src/platform/win`、`src/platform/mac` | 原生窗口、平台绘制、系统文字和输入 |

移动速度按猫咪自身的模型单位计算。先把屏幕位移转换到脚掌所在平面，再用行进距离推进步态，走路和跑步共享当前相位。已经落地的脚掌短暂保持在世界坐标的着地点，换步时释放。转身时头部先转，胸背跟随，尾尖稍后赶上。

参考页在一次 1450 × 914 的窗口采样中，横向每秒约 188 像素时仍在走，约 225 像素时已开始跑。桌面版按显示尺寸换算，所以不同大小的猫不会共用一个固定物理像素门槛。

按住和拖动期间，滚轮、排队中的连拍和摇动都不能抢走当前动作。拖动朝向取自指针最近一小段轨迹，映射到脚掌所在平面后连续转身。翻滚开始时记下猫和鼠标的位置，此后按鼠标的实际位移移动猫。滚轮换向只改变转角的推进方向。跨屏时保留动作进度，并根据新屏幕的缩放比例调整猫和指针的间距。

## 桌面毛线球

桌面毛球和光标共用「猫咪大小」的比例。以「小」档的 156 像素画布、23 像素毛球半径为基准，按各自所在显示器的缩放比例换算。绘制、命中检测、猫爪碰撞和边缘反弹共用缩放后的半径。拖动判定距离只跟随输入坐标的缩放比例，切换大小不影响轻点和拖动的区分。

Windows 通过 [GetSystemMetricsForDpi](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getsystemmetricsfordpi) 获取 96 DPI 下的系统光标尺寸。尺寸变化时复用系统箭头的原始备份和恢复进程，重新绘制毛线球并保持点击点位于球心。macOS 的装饰面板按同一比例调整与指针的距离。

设置和托盘菜单共用 `desktop_yarn` 开关。毛球拥有单独的桌面窗口和显示器边界。打开开关时只放置玩具，猫继续跟随鼠标。按下毛球会保留当前速度和抓取点，短按松开时按点击处到球心的方向施加冲量。长按可以截停，拖动时按手势末段的速度抛出。猫沿用拖图标时的转身和后腿步态。

`src/motion/yarn.rs` 在每次更新中把物理步长限制在 1/120 秒以内。它计算毛球接触屏幕边缘的时间，分别处理法向反弹和切向阻力，用剩余时间继续移动。滚动摩擦让毛球最终完全静止。

直接点击保留毛球的切向速度，迎面击中时沿接触面的法向反弹。拍地时，程序按骨架投影得到前爪肉垫的位置，在落爪时段计算移动球面与爪尖的首次接触。每次拍击只施加一次冲量。短按点中毛球后，随后的拍地动作不会重复施力。

`src/art/layers.rs` 用与猫咪骨架相同的相机计算毛球深度。交叠时，绘制程序在球面范围内比较猫各部位与球的深度，只遮掉被挡住的部分。毛球窗口保留完整的点击区域。拖动期间把猫咪窗口提高，松手后恢复正常的遮挡顺序。

`src/art/yarn.rs` 把多层毛线投影到球面，按实际移动方向和距离累计三维旋转。光源和地面阴影固定在屏幕空间，线头滞后于运动方向，碰撞时沿撞击轴短暂压缩。毛球停稳后会复用上一帧。

## 资源预算

活动时目标为每秒 60 帧。静止、睡眠和隐藏时降低刷新频率。每帧只清空上一姿态的深度范围，描边只计算轮廓附近区域。连续姿态直接使用可复用缓冲区，避免每帧复制一张缓存图。可重复的静态帧按画布大小限制缓存数量，图像缓存预算约 12 MiB。进程还需窗口、音频、深度和临时绘制缓冲区。
