# sachahjkl/ShojiWM, branch `integration`

This branch is upstream `main` (bea4dev/ShojiWM) with fixes that wait for review. Each fix
lives on its own branch; this branch only merges them. When a fix is merged upstream, its
branch leaves this list and `integration` is rebuilt on the new `main`.

| Branch | Pull request | What it changes |
| --- | --- | --- |
| `fix/foreign-toplevel-on-first-buffer` | [#241](https://github.com/bea4dev/ShojiWM/pull/241) | A toplevel shows on taskbars from its first buffer, not from its role: a program started hidden has no button. |
| `fix/dmabuf-feedback-unchanged` | [#242](https://github.com/bea4dev/ShojiWM/pull/242) | A surface's dmabuf feedback is sent only when it changes: smithay's `set_feedback` compared the format tables on every frame ([#185](https://github.com/bea4dev/ShojiWM/issues/185)). |
| `fix/resize-no-stretch` | [#243](https://github.com/bea4dev/ShojiWM/pull/243) | A forced slot larger than the client's buffer keeps the buffer at its own size, its edge texels filling the rest: a window that grows faster than its client draws is no longer stretched. |
| `feat/decoration-middle-click` | [#244](https://github.com/bea4dev/ShojiWM/pull/244) | `onMiddleClick` on decoration nodes: a press of the middle button runs it, so a tab can close on a middle click. |
| `feat/decoration-right-click` | not proposed yet | `onRightClick` on decoration nodes lets Paravent open the window menu from its title bar. |
| `feat/resize-edges` | not proposed yet | `resizeHitArea.edges` selects which sides of a window frame can resize. |
| `fix/fifo-hidden-windows` | [#236](https://github.com/bea4dev/ShojiWM/pull/236) | The `wp_fifo_v1` barriers of a window drawn on no output (minimized, hidden) are cleared at each refresh: a client drawing while hidden in FIFO mode froze (Papier after a copy). |
| `fix/foreign-toplevel-on-client-exit` | [#245](https://github.com/bea4dev/ShojiWM/pull/245) | A toplevel's taskbar handles close when its client disconnects, even if `space.refresh()` dropped the dead window first: no ghost button or thumbnail. |
| `feat/cursor-capture-session` | [#246](https://github.com/bea4dev/ShojiWM/pull/246) | Cursor capture sessions (ext-image-copy-capture-v1) are kept and told where the pointer is on their output or window: a screenshot tool takes the screen under the pointer, which Wayland tells no client otherwise. |
| `feat/keyboard-num-lock` | [#239](https://github.com/bea4dev/ShojiWM/pull/239) | `keyboard.numLock` in the global input config: Num Lock on or off when the session starts, or as it was at the end of the last one (`restore`); a keymap change keeps it. |
| `feat/portal-external-picker` | [#238](https://github.com/bea4dev/ShojiWM/pull/238) | The ScreenCast portal runs `SHOJIWM_PORTAL_PICKER`, when it is set, instead of its own picker: the sources go to the command as JSON on its stdin, the chosen id comes back on its stdout. A desktop shows the choice in its own look. |
| `fix/nixos-portal-service-path` | [#248](https://github.com/bea4dev/ShojiWM/pull/248) | The NixOS module uses the packaged `xdg-desktop-portal-shojiwm.service` unit instead of redefining it under `systemd.user.services`, so the portal keeps the session `PATH` instead of NixOS's minimal default. |
| `feat/xdg-toplevel-drag` | [#249](https://github.com/bea4dev/ShojiWM/pull/249) | xdg-toplevel-drag-v1: a client's window follows the pointer with the data of its drag, so a tab pulled out of a window becomes a window under the pointer. |
| `fix/fullscreen-above-top` | [#250](https://github.com/bea4dev/ShojiWM/pull/250) | The bar stays behind a fullscreen window drawn without direct scanout, and behind a borderless X11 window of the output's size. |
| `feat/no-xwayland` | not proposed yet | `--no-xwayland` or `SHOJI_XWAYLAND=off` starts no X11 server: a log-on screen needs none. |
| `fix/effect-input-texture-reuse` | [#253](https://github.com/bea4dev/ShojiWM/pull/253) | An effect input aligned to the padded canvas (a layer's mask) reuses a texture of the pipeline's pool: a new texture per frame made the next cleanup delete one the GPU still used, which the NVIDIA driver waits for with the CPU spinning. |
| `fix/initial-preferred-scale` | [#254](https://github.com/bea4dev/ShojiWM/pull/254) | A window gets the fractional scale of the screen it opens on with its first configure, not the focused window's screen: a window opening on another screen no longer draws its first frames at the wrong scale. |
| `fix/font-loading` | not proposed yet | No font is opened before the compositor draws text, then only those Fontconfig sorts for the label, on the asset worker: the first title no longer scans every system font on the compositor thread. |
| `fix/startup-pointer-scale` | not proposed yet | New windows use the pointer screen's scale for the first frame when keyboard focus is on another screen. |

Merged upstream: #184, #186, #187, #189, #192, #194, #229, #232; `WaylandWindow.foreignToplevelId` replaces
the fork's `toplevelIdentifier`. Fixed upstream in its own way: the keyboard focus change during a
client's destruction (fbb5434), which `fix/focus-during-client-destroy` did. Closed: #191, and
#190 left open for the investigation above.
