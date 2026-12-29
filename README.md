# bare-fps

**English** | [简体中文](README.zh-CN.md)

A minimal Windows FPS overlay in pure Rust + Win32 API.

<img src="assets/screenshot.png" alt="bare-fps overlay, default" width="160" height="99"> <img src="assets/screenshot-graph.png" alt="bare-fps overlay with graph, GPU/CPU/VRAM, temperatures and throttle reason" width="575" height="99">

- Black rounded panel with white Cascadia Mono text; FPS, min FPS and GPU/CPU utilization on one line (e.g. `60 ↓45 / 55% / 9%`, each can be turned off)
- Min FPS is the slowest frame of the last second (on by default); VRAM usage can also be shown on the same line, and the FPS number turns yellow/red below configurable thresholds
- Optional GPU core/hotspot/memory temperatures and throttle reason (`show_gpu_temp` etc., all off by default), read through the GPU driver's own library (NVAPI/NVML, AMD ADL, Intel IGCL); no extra driver or dependency
- FPS graph as tall as the text, below it or beside it on one line (`graph_layout`): last 90 seconds, one point per second, red tick when the min falls below half the FPS (`show_graph`)
- Counts Windows ETW present events; no game injection
- No PawnIO or any kernel driver
- No .NET, no network; one exe that is both the overlay and its ETW service
- Regular system fonts; font/size/weight/color/separator/panel/position/opacity are configurable
- Made for borderless-window games; with Moonlight desktop capture the overlay streams along with the picture
- Tray menu (Start at logon and Install service), Ctrl+Alt+F show/hide, Ctrl+Alt+Q quit

## Verifying a release

Release zips are built by GitHub Actions from the tagged source and carry a signed build-provenance attestation. To check a downloaded zip really came from this repository's workflow:

```
gh attestation verify bare-fps-vX.Y.Z.zip --repo jianhuiz/bare-fps
```

## How it counts

It listens to three kinds of ETW present events:

- Microsoft-Windows-DXGI `Present_Start` (DX10/11/12)
- Microsoft-Windows-D3D9 `Present` (DX9)
- Microsoft-Windows-DxgKrnl present history/info (Vulkan/OpenGL fallback)

Each foreground process uses a single counting source to avoid double-counting DXGI and DxgKrnl. Presents are grouped by swapchain and only the busiest chain counts, so games with a separate UI/video swapchain do not read high. FPS is computed from present timestamps over roughly the last second. If no new frame arrives for about 1.5 seconds it shows `-`.

Real-time ETW present events require administrator rights under the default Windows configuration, so a small Windows service (the same exe run with `--service`, as LocalSystem) reads them and passes the FPS to the unelevated overlay over a named pipe. Install it once from the tray menu (**Install service**, one UAC prompt); installing copies the exe to `Program Files\Bare FPS` so a standard user cannot replace the binary the service runs. Without the service, the overlay relaunches itself as administrator and reads ETW itself (one UAC prompt; decline it and the FPS shows `-`).

## Configuration

On first run it creates `bare-fps.ini` next to the exe. After editing, pick **Reload config** from the tray menu; no restart needed.

```ini
[overlay]
show_gpu=false                  ; show GPU utilization after the FPS
show_cpu=false                  ; show CPU utilization after the GPU
show_min=true                 ; show min FPS (slowest frame of the last second) after the FPS, e.g. 60 ↓45
show_vram=false                ; show VRAM usage in GB after the FPS (shared memory on integrated GPUs)
show_gpu_temp=false            ; show GPU core temperature in °C after the GPU utilization
show_hotspot_temp=false        ; show GPU hotspot temperature in °C (not on Intel or RTX 50)
show_memory_temp=false         ; show GPU memory (VRAM junction) temperature in °C
show_throttle=false            ; show throttle reason when limited (Thrm/Pwr/Hw/VRel), nothing when not
show_graph=false                ; show the FPS graph (last 90 s, one point per second), as tall as the text
graph_layout=below             ; below = second line under the text, right = same line after the text
graph_width=180                ; graph width in px when graph_layout=right
fps_warn=50                    ; FPS below this turns warn_color (0 = off)
fps_bad=30                     ; FPS below this turns bad_color (0 = off)
warn_color=#FFD60A             ; FPS color below fps_warn
bad_color=#FF453A              ; FPS color below fps_bad
throttle_color=                ; throttle label color (empty = warn_color)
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
- Temperatures and throttle reason appear after GPU utilization, before CPU (e.g. `60 ↓45 / 6.2G / 55% / 62° ↑71° 84° / Thrm / 9%` (↑ marks the hotspot)); a reading the GPU or driver does not expose shows `--°`
- `show_throttle` shows a short reason only while a limit is active (`Thrm` thermal, `Pwr` power, `Hw` hardware/current, `VRel` voltage/reliability) and nothing when unconstrained or idle
- Vendor coverage: NVIDIA core/hotspot/memory/throttle (RTX 50 has no hotspot through NVAPI); AMD via ADL PMLog on Vega and newer (older cards show `--°`); Intel core/memory/throttle, no hotspot exists. With several GPUs the first one that reports a temperature is used (NVIDIA, then AMD, then Intel)

## Starting at logon

Use **Start at logon** in the tray menu. It adds a per-user startup entry, the one listed under **Settings > Apps > Startup**, so you can also switch it there. Installing the service also turns Start at logon on. The overlay starts unelevated and the service is already running, so there is no UAC prompt at logon. Turning the toggle off removes the startup entry; **Remove service** uninstalls the service and turns autostart off. If you move the exe, pick Start at logon again to update the entry path, and reinstall the service to update its installed copy.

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
- The service pipe answers the FPS for any PID to authenticated local users; it accepts no other commands.
- GPU temperatures come from the first GPU that reports one; on multi-GPU systems that may not be the GPU rendering the game.

## Uninstall

Pick **Remove service** in the tray menu first; it also removes the installed copy and the autostart entry. Then quit from the tray menu and delete the exe and `bare-fps.ini`. No driver or registry leftovers.
