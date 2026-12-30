# Output leases

A client can create a headless output through the native control socket. This lets a capture session own an output without changing the compositor config.
The TTY backend supports headless outputs. Nested sessions reject them.

The compositor checks for name collisions when it creates the output. The connection owns that output instance. If the config removes the output and reuses its name, closing the connection must leave the replacement in place.
If the render loop reuses a surface slot, the old output's timer must not complete a frame on the new output.

The client sends one line: `lease-output NAME WIDTH HEIGHT REFRESH_MHZ`. It waits for `ok` before using the output. End the line with a newline and keep both directions of the connection open. EOF, extra data, or a socket error ends the lease.

Use 1 to 64 ASCII letters, digits, or hyphens for the name. Use 1 to 16,384 pixels per dimension and 1,000 to 1,000,000 mHz for refresh.

The CLI owns the lease while it waits for an interrupt or for a command to exit. It sets `SHOJIWM_OUTPUT` in the command's environment. If the compositor disconnects, the CLI stops the command because the output no longer exists.
To release the output, the CLI closes the write direction and waits up to two seconds for EOF. The server queues removal before it closes the connection, so a client that receives EOF can reuse the name.

The TypeScript config can set the refresh rate when it creates or resizes a headless output. Creation defaults to 60,000 mHz. Resizing without a refresh rate keeps the current rate.

The control socket accepts up to 16 concurrent output leases.
