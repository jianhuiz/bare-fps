# bare-fps

[English](README.md) | **简体中文**

一个极简的 Windows FPS 悬浮窗，纯 Rust + Win32 API。

- 只显示裸 FPS 数字：没有 `FPS:` label、没有 `[min max]`
- Kestrel 风格：黑色圆角面板 + Cascadia Mono 白字，同一行显示 FPS 和 CPU/GPU 利用率（如 `60 / 23% / 67%`，利用率可关）
- 使用 Windows ETW present 事件计数，不注入游戏
- 不需要 PawnIO 或任何内核驱动
- 不需要 .NET，不联网，无服务、无自启动
- 正常系统字体，字体/字号/字重/颜色/分隔符/面板/位置/透明度可配置
- 适合无边框窗口游戏；Moonlight 桌面捕获时可随画面一起串流
- 托盘菜单、Ctrl+Alt+F 显示/隐藏、Ctrl+Alt+Q 退出

## 计数方式

监听三类 ETW present 事件：

- Microsoft-Windows-DXGI `Present_Start`（DX10/11/12）
- Microsoft-Windows-D3D9 `Present`（DX9）
- Microsoft-Windows-DxgKrnl present history/info（Vulkan/OpenGL fallback）

每个前台进程只选一个计数来源，避免 DXGI 与 DxgKrnl 重复计数。present 事件按 swapchain 分组，只数最活跃的那条，所以带独立界面/视频 swapchain 的游戏不会读数偏高。FPS 按最近约 1 秒的 present 时间戳计算。没有新帧超过约 1.5 秒时显示 `-`。

ETW 实时 present 事件在默认 Windows 配置下需要管理员权限，所以程序启动时会请求 UAC 提权。

## 配置

首次运行会在 exe 旁生成 `bare-fps.ini`。修改后从托盘菜单选 **Reload config**，不用重启。

```ini
[悬浮窗]
show_cpu=true                  ; 在 FPS 后显示 CPU 利用率
show_gpu=true                  ; 在 CPU 后显示 GPU 利用率
separator=/                    ; 数值之间的分隔符，如 /、|、·（留空 = 只有一个空格）
show_dash=true                 ; 没有新帧时显示 "-"（false = 隐藏）
only_borderless_fullscreen=false ; 只在无边框全屏窗口上显示
update_interval_ms=250         ; 显示数值最快多久变一次，毫秒

font_family=Cascadia Mono      ; 任意已安装字体，推荐等宽字体
font_size=20                   ; 字号，像素
font_weight=700                ; 100-900（400 常规，600 半粗，700 粗体）
color=#FFFFFF                  ; 文字颜色，#RRGGBB
text_alpha=190                 ; 文字不透明度 0-255（越小越暗）

panel_color=#000000            ; 面板背景颜色，#RRGGBB
panel_alpha=140                ; 面板不透明度 0-255（越小越透明）
panel_radius=10                ; 面板圆角半径，像素
panel_padding_x=12             ; 文字左右的面板内边距，像素
panel_padding_y=8              ; 文字上下的面板内边距，像素
opacity=255                    ; 整个 悬浮窗 不透明度 0-255（文字和面板）

corner=top-right               ; 左上 / 右上 / 左下 / 右下
offset_x=10                    ; 距屏幕角的距离，像素
offset_y=8                     ; 距屏幕角的距离，像素
```

- `corner`: `top-left` / `top-right` / `bottom-left` / `bottom-right`
- `update_interval_ms`: 显示数字最快多久变一次，默认 250，避免临界值闪烁
- 悬浮窗 放在前台窗口所在显示器上，适合 Sunshine/Moonlight 虚拟屏
- `only_borderless_fullscreen=true` 时，只在前台窗口铺满显示器时显示

## 构建

在 Windows 上安装 Rust stable 后：

```powershell
cargo build --release
```

产物：`target\release\bare-fps.exe`

也可以交叉编译：

```powershell
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

## 已知限制

- 独占全屏下 topmost 窗口 悬浮窗 看不见；请用无边框窗口。
- 前台窗口 PID 与实际渲染子进程 PID 不一致的游戏可能显示 `-`。
- Vulkan/OpenGL 走 DxgKrnl fallback，个别游戏可能与 PresentMon 口径不同，需要实测。
- exe 未签名，SmartScreen 可能提示未知发布者。

## 卸载

托盘菜单退出后删除 exe 和 `bare-fps.ini` 即可。没有驱动、服务或注册表残留。
