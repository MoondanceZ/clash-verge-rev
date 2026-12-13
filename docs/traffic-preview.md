# Windows traffic preview

This target uses the normal Clash Verge Tauri client, the `traffic-preview` Cargo feature and a separate application identifier. It needs the Edge WebView2 runtime. The collector runs in the Rust process, including when the window is hidden or destroyed. No additional collector executable or dashboard listener is required.

When the production core is already running, the preview reads its connection snapshots over the current Windows user's local named pipe. The preview skips launching a competing core. The production client retains control over profiles, rules, nodes and system settings. The preview does not forward management actions to the production core. When launched without a production core it can use the upstream development sidecar subject to upstream ownership checks, with a separate configuration and a default mixed port of 17897. The preview does not register URL handlers, manage system proxy, enable TUN or set autostart.

## Build

Use the versions in `.tool-versions`, the MSVC toolchain and the Windows SDK. From the repository root, install the locked dependencies and prepare the standard sidecars and resources as described in CONTRIBUTING.md. The following PowerShell commands keep preview assets separate from the production build.

```powershell
pnpm install --frozen-lockfile
pnpm run prebuild
pnpm run typecheck
pnpm exec vite build --outDir ../target/traffic-web
$env:TAURI_CONFIG = Get-Content src-tauri/tauri.traffic-preview.conf.json -Raw
cargo build --locked -p clash-verge --bin clash-verge --features traffic-preview --profile fast-release
```

Keep the resulting executable, both core executables and the resources directory together. Rename only the UI executable to `ClashVergeTraffic.exe` in a separate directory. Never deploy it into the production installation.

## Measurement

The data directory is `%APPDATA%\io.github.clash-verge-rev.traffic-preview\traffic`. Each UTC+8 calendar day stores per-executable upload and download bytes for direct and proxied connections. Status holds aggregate activity and the available dates. Address rankings are stored by application, route and destination hostname or IP in the same daily file. The collector does not store URLs, request paths, query strings, subscription details or per-connection logs. Records from before address collection stay in application totals only. The normal Verge client has its own configuration and logging facilities.

The first sample after a gap sets a baseline. Following samples count observed byte deltas and attribute them to the sample day. The per-process lookup prefers Mihomo metadata, then a Windows socket lookup. Direct means traffic routed DIRECT inside Mihomo. Traffic outside Mihomo is invisible. Rejected flows are excluded. The collector reconciles upload and download totals against Mihomo counters. Bytes without an observed route, including those from short-lived connections, appear as unclassified in the combined total. Gaps between sessions are excluded. No node multiplier is applied.
