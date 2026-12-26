# 爪爪跟班的桌面实现

## 参考与取舍

[Cat Cursor 互动页](https://cat-cursor-xi.vercel.app/#play)的核心是让猫追随指针，根据速度切换步态，把点击、滚动、摇动和停顿转成短动作。[动作图鉴](https://cat-cursor-xi.vercel.app/#sheet)可以切方向、看骨架和逐帧观察。桌面项目沿用工作区已有的 `src/poses.rs` 关节曲线，另行绘制四只猫的轮廓、花色、眼睛、耳朵和毛线球。

滚轮控制翻滚方向，鼠标控制位置。指针静止时猫原地翻滚，移动时跟随指针一起滚。拖动时猫在图标上方跟着轨迹转身，停住时保持朝向。左键先抬爪，再按持续时间和位移分出单击、按住、拖动。快速甩动支持各方向并有冷却。实际效果会受系统缩放、指针采样和屏幕边缘限制影响。

## 性能方案

建议使用现在的 Rust 共享动画核心，加上各平台的小型透明窗口。绘制范围跟猫咪大小相关，只有猫咪所在的局部需要更新。Windows 和 macOS 的程序共享关节计算、动作衔接、毛色和设置布局。普通桌面运行不需要启动网页引擎。跨平台打包时额外嵌入离线图鉴，用户主动打开才会调用浏览器。

- Windows 的托盘宿主通过 [Raw Input](https://learn.microsoft.com/en-us/windows/win32/inputdev/about-raw-input) 接收鼠标输入。猫咪使用[分层窗口](https://learn.microsoft.com/en-us/windows/win32/winmsg/window-features#layered-windows)，用 [UpdateLayeredWindow](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-updatelayeredwindow) 提交带预乘透明度的图像。画面相同时仅调整窗口位置。帧计时与系统消息共同唤醒，避免高回报率鼠标令绘制次数失控。
- macOS 使用 [AppKit 事件监听](https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/EventOverview/MonitoringEvents/MonitoringEvents.html)和被动面板。猫咪和光标装饰通过 [ignoresMouseEvents](https://developer.apple.com/documentation/appkit/nswindow/ignoresmouseevents) 穿透点击。只有玩具本身接收拖拽。
- 普通箭头的替换独立于跟随动画。Windows 用 [SetSystemCursor](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setsystemcursor) 只改变普通箭头，并在启用前保留副本。辅助进程等待主程序结束，负责异常退出时的还原。macOS 的[光标隐藏接口](https://developer.apple.com/documentation/coregraphics/cgdisplayhidecursor%28_%3A%29)有前台应用限制，采用指针旁的装饰面板。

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

## 资源预算

活动时目标为每秒 60 帧。静止、睡眠和隐藏时降低刷新频率。每帧只清空上一姿态的深度范围，描边只计算轮廓附近区域。连续姿态直接使用可复用缓冲区，避免每帧复制一张缓存图。可重复的静态帧按画布大小限制缓存数量，图像缓存预算约 12 MiB。进程还需窗口、音频、深度和临时绘制缓冲区。
