# ShojiWM intent

ShojiWM keeps the compositor core independent of the language that implements window management policy.
The default runtime embeds TypeScript. Other runtimes use the same interface without linking V8 into the core.

The fork's [integration branch](../../FORK.md) combines pending upstream changes.
Each fix has a separate branch so upstream can review and merge it independently.

## Pointer drags

- **The first drop target belongs to the new pointer grab.** The motion that starts a file
  drag can already cross the source window. ShojiWM can know the target while Smithay's new
  grab has never received it. Send the current hit to that grab once, before the client can
  release the button. Keep the usual focus change filter for later surface commits.
- **A destroyed Wayland data source cancels the drag.** The client can destroy the source on
  Escape while the button is still down. End the grab before Smithay interprets the release
  as a drop. A drag without a Wayland data source still follows its normal grab rules.

## File Index
