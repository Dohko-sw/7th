# present-probe

Standalone D3D12 program (not a workspace member) that counts how many
`IDXGISwapChain::Present` calls reach DXGI for each one an application
makes. Two counting layers go into the method table every swap chain
shares: the first from a throwaway composition chain made before any
window chain (where the VItals mod hooks), the second after the window
chain is made (where the engine hooks). Whatever the driver hooks in
between shows up as a difference between the two counts and as the module
name of the entries each layer replaced.

```powershell
cargo run --release --manifest-path tools/rd/present-probe/Cargo.toml
```

Flags: `--borderless` (popup window over the primary monitor, three-buffer
flip chain with a waitable object, as the engine presents), `--no-wait`
(that chain without the waitable object), `--reflex` (NvAPI low latency +
boost with per-frame markers), `--drs` (lists the driver profile this
executable's name falls under and reads the flip-metering setting, then
exits). Copy the binary under another name (for instance the game's) to
see what the driver's per-executable profile adds. Findings are in
`docs/rd-v1.md`, lot V.
