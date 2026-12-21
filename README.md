# bare-fps

**English** | [简体中文](README.zh-CN.md)

A minimal Windows FPS overlay in pure Rust + Win32 API.

- Bare FPS number only: no `FPS:` label, no `[min max]`
- Kestrel-style black rounded panel with white Cascadia Mono text; FPS and CPU/GPU utilization on one line (e.g. `60 / 23% / 67%`, utilization can be turned off)
- Counts Windows ETW present events; no game injection
- No PawnIO or any kernel driver
- No .NET, no network, no service, no autostart
- Regular system fonts; font/size/weight/color/separator/panel/position/opacity are configurable
- Made for borderless-window games; with Moonlight desktop capture the overlay streams along with the picture
- Tray menu, Ctrl+Alt+F show/hide, Ctrl+Alt+Q quit

## How it counts

It listens to three kinds of ETW present events:

- Microsoft-Windows-DXGI `Present_Start` (DX10/11/12)
- Microsoft-Windows-D3D9 `Present` (DX9)
- Microsoft-Windows-DxgKrnl present history/info (Vulkan/OpenGL fallback)

Each foreground process uses a single counting source to avoid double-counting DXGI and DxgKrnl. Presents are grouped by swapchain and only the busiest chain counts, so games with a separate UI/video swapchain do not read high. FPS is computed from present timestamps over roughly the last second. If no new frame arrives for about 1.5 seconds it shows `-`.

Real-time ETW present events require administrator rights under the default Windows configuration, so the program requests UAC elevation at startup.

## Configuration

On first run it creates `bare-fps.ini` next to the exe. After editing, pick **Reload config** from the tray menu; no restart needed.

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
- `update_interval_ms`: how often the displayed number may change, default 250, to avoid flicker at threshold values
- The overlay sits on the monitor of the foreground window, which suits Sunshine/Moonlight virtual displays
- With `only_borderless_fullscreen=true`, it only shows while the foreground window fills the monitor

## Building

With Rust stable installed on Windows:

```powershell
cargo build --release
```

Output: `target\release\bare-fps.exe`

Cross-compiling also works:

```powershell
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

## Known limitations

- A topmost-window overlay is invisible in exclusive fullscreen; use borderless windowed mode.
- Games whose foreground window PID differs from the actual rendering child-process PID may show `-`.
- Vulkan/OpenGL go through the DxgKrnl fallback; individual games may differ from PresentMon's numbers and need real-world testing.
- The exe is unsigned; SmartScreen may warn about an unknown publisher.

## Uninstall

Quit from the tray menu and delete the exe and `bare-fps.ini`. No driver, service, or registry leftovers.
