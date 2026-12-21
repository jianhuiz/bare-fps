# bare-fps

Minimal Windows FPS overlay in pure Rust: a bare FPS number plus CPU/GPU utilization on one line (`60 / 23% / 67%`), counted from ETW present events. No injection, no kernel driver, no .NET.

一个极简的 Windows FPS overlay，纯 Rust + Win32 API。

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

每个前台进程只选一个计数来源，避免 DXGI 与 DxgKrnl 重复计数。FPS 按最近约 1 秒的 present 时间戳计算。没有新帧超过约 1.5 秒时显示 `-`。

ETW 实时 present 事件在默认 Windows 配置下需要管理员权限，所以程序启动时会请求 UAC 提权。

## 配置

首次运行会在 exe 旁生成 `bare-fps.ini`。修改后从托盘菜单选 **Reload config**，不用重启。

```ini
[overlay]
show_cpu=true                  ; show CPU utilization after the FPS
show_gpu=true                  ; show GPU utilization after the CPU
separator=/                    ; between values, e.g. / or | or · (empty = just a space)
show_dash=true                 ; show "-" when no frames presented (false = hide)
only_borderless_fullscreen=false ; only show over borderless-fullscreen windows
update_interval_ms=250         ; how often the displayed value may change, ms

font_family=Cascadia Mono      ; any installed font, monospace recommended
font_size=20                   ; font size, px
font_weight=700                ; 100-900 (400 regular, 600 semibold, 700 bold)
color=#FFFFFF                  ; text color, #RRGGBB
text_alpha=190                 ; text opacity 0-255 (lower = dimmer)

panel_color=#000000            ; panel background color, #RRGGBB
panel_alpha=140                ; panel opacity 0-255 (lower = more see-through)
panel_radius=10                ; panel corner radius, px
panel_padding_x=12             ; panel padding left/right of text, px
panel_padding_y=8              ; panel padding above/below text, px
opacity=255                    ; whole-overlay opacity 0-255 (text and panel)

corner=top-right               ; top-left / top-right / bottom-left / bottom-right
offset_x=10                    ; distance from corner, px
offset_y=8                     ; distance from corner, px
```

- `corner`: `top-left` / `top-right` / `bottom-left` / `bottom-right`
- `update_interval_ms`: 显示数字最快多久变一次，默认 250，避免临界值闪烁
- overlay 放在前台窗口所在显示器上，适合 Sunshine/Moonlight 虚拟屏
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

- 独占全屏下 topmost 窗口 overlay 看不见；请用无边框窗口。
- 前台窗口 PID 与实际渲染子进程 PID 不一致的游戏可能显示 `-`。
- Vulkan/OpenGL 走 DxgKrnl fallback，个别游戏可能与 PresentMon 口径不同，需要实测。
- 多 swapchain 游戏会合并计数，可能偏高。
- exe 未签名，SmartScreen 可能提示未知发布者。

## 卸载

托盘菜单退出后删除 exe 和 `bare-fps.ini` 即可。没有驱动、服务或注册表残留。
