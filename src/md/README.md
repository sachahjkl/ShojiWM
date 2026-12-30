# ShojiWM intent

ShojiWM keeps the compositor core independent of the language that implements window management policy.
The default runtime embeds TypeScript. Other runtimes use the same interface without linking V8 into the core.

The fork's [integration branch](../../FORK.md) combines pending upstream changes.
Each fix has a separate branch so upstream can review and merge it independently.

## Decoration input

- **A title bar can open a menu on right press.** Find its right-press handler
  separately from hover, active, and middle-press handlers. This keeps hover on
  child controls and still lets the title bar run its right-press handler.
  When a right press runs its handler, consume that button's release too.
- **Resize masks limit decoration handles.** Find the sides of the edge or
  corner first, then apply the mask. A corner with one enabled side keeps
  that resize direction. If no side remains, continue the normal hit test.
  Use the same result for the cursor and the resize grab.

## Pointer drags

- **The first drop target belongs to the new pointer grab.** The motion that starts a file
  drag can already cross the source window. ShojiWM can know the target while Smithay's new
  grab has never received it. Send the current hit to that grab once, before the client can
  release the button. Keep the usual focus change filter for later surface commits.
- **A destroyed Wayland data source cancels the drag.** The client can destroy the source on
  Escape while the button is still down. End the grab before Smithay interprets the release
  as a drop. A drag without a Wayland data source still follows its normal grab rules.
- **A button release can race the target's answer.** The input source can run before the
  Wayland source even when the offer response is already readable. Dispatch ready requests
  once before forwarding a drag release, outside the pointer lock. Never wait for an answer
  or assume consent. Smithay still validates the offer. If dispatch is already in progress,
  do not enter it again.
- **A live drag icon can hide itself.** A commit that removes its buffer must discard the
  cached picture, even if the client destroys the surface before the next frame.
  Destruction alone keeps the last picture so a drop animation can still use it.

## Startup

- **Use the same output for placement and the first buffer.** A client can request a fractional scale before
  it creates a toplevel. Without a known surface or parent output, use the pointer output that guides placement.
  Keyboard focus can still belong to a different screen. Use it only when no output contains the pointer.

- **A Wayland-only session needs no X11 server.** Disable both the satellite and
  built-in XWayland before either can reserve an X11 socket. Disabling only the
  satellite selects the built-in server.

- **The asset worker owns the font database for label rasterization.** The compositor
  queues label measurements, label pixels, and the FPS atlas. It starts with no
  font database. A session without compositor text never opens a font. Keep the
  last complete decoration for a new title while the client geometry stays
  fixed. A new window can also wait for its first title. Limit either wait
  to 80 ms. A resize or window state change advances the frame with the
  available text pixels, even if a title is pending.
  On Linux, use Fontconfig's sorted font list for the requested family and weight.
  Keep the fallback fonts in that list for other scripts and emoji. Fontdb maps
  those files instead of scanning the full inventory. If Fontconfig is unavailable,
  use the platform database on the worker.

## File Index

- [Output leases](output-leases.md): How a control connection owns a headless output.
