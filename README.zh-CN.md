# bare-fps

[English](README.md) | **简体中文**

一个极简的 Windows FPS 悬浮窗，纯 Rust + Win32 API。

<img src="assets/screenshot.png" alt="bare-fps 悬浮窗，默认显示" width="160" height="99"> <img src="assets/screenshot-graph.png" alt="bare-fps 悬浮窗，折线图、GPU/CPU/显存、温度与降频原因" width="445" height="99">

- 黑色圆角面板 + Cascadia Mono 白字，同一行显示 FPS、最低 FPS 和 GPU/CPU 利用率（如 `60 ↓45 / 55% / 9%`，均可关）
- 最低 FPS 是最近一秒最慢单帧（默认显示）；同一行还可显示显存占用，FPS 数字低于可配置阈值时变黄/变红
- 可选显示 GPU 核心/热点/显存温度和降频原因（`show_gpu_temp` 等，默认全关），通过显卡驱动自带的库读取（NVAPI/NVML、AMD ADL、Intel IGCL），不需要额外驱动或依赖
- FPS 折线图与文字等高，可在文字下方（两行）或右侧（一行，`graph_layout`）：最近 90 秒、每秒一个点，最低值低于 FPS 一半时标红（`show_graph`）
- 使用 Windows ETW present 事件计数，不注入游戏
- 不需要 PawnIO 或任何内核驱动
- 不需要 .NET，不联网；一个 exe 同时是悬浮窗和它的 ETW 服务
- 正常系统字体，字体/字号/字重/颜色/分隔符/面板/位置/透明度可配置
- 适合无边框窗口游戏；Moonlight 桌面捕获时可随画面一起串流
- 托盘菜单（Start at logon 和 Install service）、Ctrl+Alt+F 显示/隐藏、Ctrl+Alt+Q 退出

## 验证发布包

发布 zip 由 GitHub Actions 从打了 tag 的源码构建，并带有签名的构建来源证明（build provenance attestation）。验证下载的 zip 确实来自本仓库的工作流：

```
gh attestation verify bare-fps-vX.Y.Z.zip --repo jianhuiz/bare-fps
```

## 计数方式

监听三类 ETW present 事件：

- Microsoft-Windows-DXGI `Present_Start`（DX10/11/12）
- Microsoft-Windows-D3D9 `Present`（DX9）
- Microsoft-Windows-DxgKrnl present history/info（Vulkan/OpenGL fallback）

每个前台进程只选一个计数来源，避免 DXGI 与 DxgKrnl 重复计数。present 事件按 swapchain 分组，只数最活跃的那条，所以带独立界面/视频 swapchain 的游戏不会读数偏高。FPS 按最近约 1 秒的 present 时间戳计算。没有新帧超过约 1.5 秒时显示 `-`。

ETW 实时 present 事件在默认 Windows 配置下需要管理员权限，所以由一个小型 Windows 服务读取（同一个 exe 以 `--service` 运行，身份为 LocalSystem），再通过命名管道把 FPS 传给普通权限的悬浮窗。在托盘菜单里点 **Install service** 安装一次即可（弹一次 UAC）；安装时会把 exe 复制到 `Program Files\Bare FPS`，普通用户无法替换服务运行的二进制文件。没装服务时，悬浮窗会自己以管理员身份重启并直接读 ETW（弹一次 UAC；拒绝则 FPS 显示 `-`）。

## 配置

首次运行会在 exe 旁生成 `bare-fps.ini`。修改后从托盘菜单选 **Reload config**，不用重启。

```ini
[悬浮窗]
show_gpu=false                  ; 在 FPS 后显示 GPU 利用率
show_cpu=false                  ; 在 GPU 后显示 CPU 利用率
show_min=true                  ; 在 FPS 后显示最低 FPS（最近一秒最慢单帧），如 60 ↓45
show_vram=false                ; 在 FPS 后显示显存占用（GB，核显显示共享内存占用）
show_gpu_temp=false            ; 在 GPU 利用率后显示 GPU 核心温度（°C）
show_hotspot_temp=false        ; 显示 GPU 热点温度（°C，Intel 和 RTX 50 没有）
show_memory_temp=false         ; 显示 GPU 显存（结温）温度（°C）
show_throttle=false            ; 被限制时显示降频原因（Thrm/Pwr/Hw/VRel），没被限制时不显示
show_graph=false                ; 显示 FPS 折线图（最近 90 秒，每秒一个点），与文字等高
graph_layout=below             ; below = 文字下方第二行，right = 文字右侧同一行
graph_width=180                ; graph_layout=right 时折线图宽度，像素
fps_warn=50                    ; FPS 低于此值变 warn_color（0 = 关闭）
fps_bad=30                     ; FPS 低于此值变 bad_color（0 = 关闭）
warn_color=#FFD60A             ; 低于 fps_warn 时的 FPS 颜色
bad_color=#FF453A              ; 低于 fps_bad 时的 FPS 颜色
throttle_color=                ; 降频原因的颜色（留空 = warn_color）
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
- 温度和降频原因显示在 GPU 利用率之后、CPU 之前（如 `60 ↓45 / 6.2G / 55% / 62° ↑71° 84° / Thrm / 9%`（↑ 表示热点））；显卡或驱动不提供的读数显示 `--°`
- `show_throttle` 只在被限制时显示简短原因（`Thrm` 温度、`Pwr` 功耗、`Hw` 硬件/电流、`VRel` 电压/可靠性），没被限制或空闲时什么都不显示
- 各家覆盖：NVIDIA 核心/热点/显存/降频原因（RTX 50 通过 NVAPI 拿不到热点）；AMD 用 ADL PMLog，需要 Vega 或更新（老卡显示 `--°`）；Intel 核心/显存/降频原因，没有热点温度。多显卡时用第一个能报温度的（顺序 NVIDIA、AMD、Intel）

## 开机自启动

用托盘菜单里的 **Start at logon**。它会添加当前用户的启动项，就是**设置 > 应用 > 启动**里列出的那一项，在那里也能开关。安装服务时会自动打开 Start at logon。悬浮窗以普通权限启动，服务已经在运行，所以登录时不弹 UAC。关掉开关即删除启动项；**Remove service** 会卸载服务并关掉自启动。移动 exe 后再点一次 Start at logon 即可更新启动项路径，重新安装服务可更新其安装副本。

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
- 服务的管道会向已登录的本地用户返回任意 PID 的 FPS，不接受其他命令。
- GPU 温度取第一个能报温度的显卡；多显卡系统上可能不是正在渲染游戏的那张。

## 卸载

先在托盘菜单里点 **Remove service**，它会同时删除安装副本和启动项。再从托盘菜单退出，删除 exe 和 `bare-fps.ini` 即可。没有驱动或注册表残留。
