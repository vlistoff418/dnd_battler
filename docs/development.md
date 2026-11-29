# S0 development and native reproduction guide

This guide describes the **implemented S0 compatibility spike**, not a production game engine. It does not claim G2, AT-33, AT-34, performance acceptance, a release installer, or secondary-OS support. ADR-001 was ACCEPTED on 2026-11-29; formal Q3 completion remains pending.

## 1. Verified inventory and pinned direct versions

Run commands from the repository root on Windows. Use `pnpm.cmd`, `npm.cmd`, and `opencode.cmd`; do not change PowerShell ExecutionPolicy.

Observed host inventory:

- Windows 11 Pro `10.0.26300`, build `26300`, x64 (**OPERATOR_PROVIDED**).
- AMD Ryzen 5 7500F, 6 physical / 12 logical cores, 31.61 GB RAM (**OPERATOR_PROVIDED**).
- NVIDIA GeForce RTX 4060 Ti, driver `32.0.16.1088` (**OPERATOR_PROVIDED**). This is a discrete GPU, not the integrated-GPU reference proposed by product spec §15.1.
- WebView2 executable was found at a path containing version `158.0.4370.33`; this is path-derived presence evidence only, not native compatibility evidence.
- MSVC `14.44.35207` and Windows SDK `10.0.26100.0` locations were observed.
- OpenCode CLI `v2.2.5` was observed directly.

Pinned toolchain and direct dependencies:

| Component | Exact version / policy | Source |
|---|---|---|
| Rust / Cargo | `1.100.0`, stable `x86_64-pc-windows-msvc`, edition 2024 | `rust-toolchain.toml`, root `Cargo.toml`, crate manifests |
| Node.js | engines exactly `24.18.1` | root `package.json` |
| pnpm | `11.23.0` | root `package.json`, `pnpm-lock.yaml` |
| serde / serde_json | `1.0.229` / `1.0.154` | `crates/application/Cargo.toml`, `Cargo.lock` |
| ts-rs / schemars | `12.0.1` / `1.2.3` | `crates/application/Cargo.toml`, `Cargo.lock` |
| rusqlite | `0.43.0`, default features off, `bundled` | `crates/persistence-sqlite/Cargo.toml`, `Cargo.lock` |
| Bundled SQLite | `3.54.1` at runtime; `libsqlite3-sys 0.40.0` locked | SQLite integration log, `Cargo.lock` |
| tempfile | `3.27.0`, test-only | `crates/persistence-sqlite/Cargo.toml` |
| Tauri / tauri-build | `2.12.7` / `2.7.6` | `apps/desktop/src-tauri/Cargo.toml`, `Cargo.lock` |
| React / React DOM | `19.3.1` / `19.3.1` | `apps/desktop/package.json`, `pnpm-lock.yaml` |
| PixiJS | `8.23.0` | same |
| Tauri JS API / CLI | `2.12.5` / `2.12.6` | same |
| Vite / TypeScript / Vitest | `8.4.0` / `5.9.3` / `5.1.2` | same |
| `@vitejs/plugin-react` | `6.3.0` | same |
| ESLint / typescript-eslint | `10.15.0` / `8.74.0` | same |
| eslint-plugin-react-hooks / globals | `7.1.1` / `17.14.0` | same |
| `@types/node` | `24.19.4` (major 24 approved; test/build only) | desktop manifest and lockfile |
| `@types/react` / `@types/react-dom` | `19.3.3` / `19.3.0` | same |

`Cargo.lock` and `pnpm-lock.yaml` are authoritative for transitive resolutions. No nightly, Git, prerelease, Specta, Tauri plugin, Zustand, Radix, Tailwind, Zod, Playwright, or benchmark dependency is part of this S0 implementation.

Read-only inventory commands:

```powershell
rustc --version --verbose
cargo --version
rustup show active-toolchain
node --version
pnpm.cmd --version
opencode.cmd --version
Get-CimInstance Win32_OperatingSystem | Select-Object Caption,Version,BuildNumber,OSArchitecture
Get-CimInstance Win32_Processor | Select-Object Name,NumberOfCores,NumberOfLogicalProcessors
Get-CimInstance Win32_VideoController | Select-Object Name,DriverVersion,Status
Get-CimInstance Win32_ComputerSystem | Select-Object TotalPhysicalMemory
```

Do not install or update system tools without explicit operator approval.

## 2. Install, contracts, and local gates

Install exactly the locked frontend graph:

```powershell
pnpm.cmd install --frozen-lockfile
```

The Rust-owned S0 contract exporter writes five TypeScript files, three JSON Schemas, three fixtures, and one manifest (12 files total). Check drift without modifying files:

```powershell
cargo run -p encounter-forge-application --bin export-s0-contracts --locked -- --check
```

Regeneration is allowed only when the Rust contract intentionally changes; review every generated diff:

```powershell
cargo run -p encounter-forge-application --bin export-s0-contracts --locked
```

Current local gate commands are:

```powershell
# Static starter-kit check only; not an application test or build.
node scripts/check-bootstrap.mjs

# Headless formatting, tests, lint, contracts, and real SQLite integration.
cargo fmt --all -- --check
cargo test -p encounter-forge-application -p encounter-forge-persistence-sqlite --locked
cargo clippy -p encounter-forge-application -p encounter-forge-persistence-sqlite --all-targets --locked -- -D warnings
cargo run -p encounter-forge-application --bin export-s0-contracts --locked -- --check
cargo test -p encounter-forge-persistence-sqlite --test s0_sqlite --locked -- --nocapture

# Frontend scripts that actually exist in apps/desktop/package.json.
pnpm.cmd --filter @encounter-forge/desktop lint
pnpm.cmd --filter @encounter-forge/desktop typecheck
pnpm.cmd --filter @encounter-forge/desktop test
pnpm.cmd --filter @encounter-forge/desktop build

# Full workspace and native build.
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --locked
pnpm.cmd --filter @encounter-forge/desktop exec tauri build --no-bundle
```

The native build produces:

```text
target/release/encounter-forge-desktop.exe
```

`tauri build --no-bundle` is not an installer, signing, or distribution check. `apps/desktop/src-tauri/icons/icon.ico` is a 32×32 placeholder required by the actual `tauri-build` Windows resource step; it is not final product artwork.

The ts-rs `deny_unknown_fields` generation warning is expected and documented in ADR-001. It must not be hidden: Serde rejection and JSON Schema `additionalProperties: false` are tested instead.

For optional development mode, the real command is:

```powershell
pnpm.cmd --filter @encounter-forge/desktop exec tauri dev
```

This starts a long-running Vite/Tauri process tree. For evidence collection, use the background/PID/deadline discipline below and clean up that exact tree. A Vite/browser session is supplemental only and is never native Q3 evidence.

## 3. Disposable S0 data and process model

The desktop composition root derives the OS app-data directory through Tauri for identifier `com.encounterforge.s0` and uses the fixed file name `s0-spike.sqlite`. No database path or SQL text crosses IPC. The file is outside the repository and contains only disposable `s0_` schema-v1 spike data.

Do not store valuable or production data in this database. There is no production event journal, receipt/snapshot model, backup, replay, undo/redo, production migration, crash-after-ACK proof, or multi-process singleton lock. The `Mutex<Option<S0Service<...>>>` serializes the single in-process S0 writer; SQLite work runs through `tauri::async_runtime::spawn_blocking`, off the GUI event loop.

Normal application shutdown closes the process and its SQLite/WebView resources. Save/close/relaunch/load is the supported S0 reopen check; copying a live WAL database is not.

## 4. Mandatory native Q3 handoff (including phone/ZeroTier operation)

**Current status: native functional checks passed on 2026-11-29; formal Q3 evidence collection remains pending.**

OpenCode may be controlled remotely by phone/ZeroTier. If the person controlling OpenCode cannot see and operate the actual Windows window, **STOP at Q3** and give this section to an operator at the Windows 11 host. Do not substitute browser, Vite, Vitest, or Playwright evidence. Do not publish or claim VERIFIED from a partial handoff.

### 4.1 Evidence paths and background launch

Use the already-built release executable. Perform both launches within an explicit 15-minute deadline per launch. Run the following block in PowerShell at the repository root; keep this terminal and its variables available. Use `$session = "first"` initially and `$session = "relaunch"` for the second launch.

```powershell
$session = "first"  # Change to "relaunch" for the second launch.
$root = (Resolve-Path ".").Path
$exe = Join-Path $root "target\release\encounter-forge-desktop.exe"
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) {
  throw "Missing release executable: $exe"
}

$evidenceDir = Join-Path $root "target\s0-evidence\native"
$logDir = Join-Path $root "target\s0-evidence\logs\native"
New-Item -ItemType Directory -Force -Path $evidenceDir,$logDir | Out-Null

$stdoutPath = Join-Path $logDir "$session.stdout.log"
$stderrPath = Join-Path $logDir "$session.stderr.log"
$sessionRecordPath = Join-Path $logDir "$session-process.json"
$treeRecordPath = Join-Path $logDir "$session-process-tree.json"
$startedAt = Get-Date
$deadlineUtc = $startedAt.ToUniversalTime().AddMinutes(15)

$nativeProcess = Start-Process `
  -FilePath $exe `
  -WorkingDirectory $root `
  -RedirectStandardOutput $stdoutPath `
  -RedirectStandardError $stderrPath `
  -PassThru
$nativePid = $nativeProcess.Id
Start-Sleep -Seconds 2
$nativeProcess.Refresh()
if ($nativeProcess.HasExited) {
  throw "Native process $nativePid exited before smoke; inspect $stderrPath"
}

[ordered]@{
  session = $session
  executable = $exe
  executableSha256 = (Get-FileHash -Algorithm SHA256 -LiteralPath $exe).Hash
  pid = $nativePid
  startedAtUtc = $startedAt.ToUniversalTime().ToString("o")
  deadlineUtc = $deadlineUtc.ToString("o")
  stdout = $stdoutPath
  stderr = $stderrPath
} | ConvertTo-Json | Set-Content -LiteralPath $sessionRecordPath -Encoding utf8

"NATIVE_PID=$nativePid"
"NATIVE_DEADLINE_UTC=$($deadlineUtc.ToString('o'))"
"STDOUT=$stdoutPath"
"STDERR=$stderrPath"
```

If the process exits immediately, record the failure and logs; do not relaunch endlessly. At the deadline, finish no new checks and close the window normally. If it is unresponsive, use only the last-resort cleanup in §4.6.

### 4.2 Record the exact process tree

Run this after launch and again immediately before normal close. It records process identity and creation time so cleanup cannot confuse a reused PID with another process.

```powershell
function Get-S0NativeTree {
  param([int]$RootPid)
  $all = @(Get-CimInstance Win32_Process)
  $byParent = @{}
  foreach ($item in $all) {
    $key = [string]$item.ParentProcessId
    if (-not $byParent.ContainsKey($key)) { $byParent[$key] = @() }
    $byParent[$key] += $item
  }
  function Add-S0Node([int]$Id, [int]$Depth) {
    $item = $all | Where-Object { $_.ProcessId -eq $Id } | Select-Object -First 1
    if ($null -eq $item) { return }
    [pscustomobject]@{
      processId = [int]$item.ProcessId
      parentProcessId = [int]$item.ParentProcessId
      name = [string]$item.Name
      creationDateUtc = $item.CreationDate.ToUniversalTime().ToString("o")
      depth = $Depth
    }
    if ($byParent.ContainsKey([string]$Id)) {
      foreach ($child in $byParent[[string]$Id]) {
        Add-S0Node -Id ([int]$child.ProcessId) -Depth ($Depth + 1)
      }
    }
  }
  Add-S0Node -Id $RootPid -Depth 0
}

$tree = @(Get-S0NativeTree -RootPid $nativePid)
$tree | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath $treeRecordPath -Encoding utf8
$tree | Format-Table processId,parentProcessId,name,creationDateUtc
```

### 4.3 First-launch native checks

All interactions below occur in the real Tauri window.

1. Confirm the badge says **Native Tauri WebView**, not the browser warning.
2. Click **Run native IPC smoke** (Russian: **Запустить нативный IPC smoke**). Wait for completion. Save the report only after the map checks below.
3. The machine-readable report must have `environment: "native-tauri"`, `smoke.native: true`, `smoke.status: "passed"`, and every implemented check `status: "passed"`:
   - `unicode-tagged-roundtrip`
   - `malformed-raw-rejected`
   - `unsupported-version-rejected`
   - `oversized-payload-rejected`
   - `oversized-raw-rejected`
   - `missing-load-rejected`
   - `undeclared-command-rejected`
   - `shell-api-unavailable`
   - `sql-api-unavailable`
   - `remote-fetch-rejected`
4. `remote-fetch-rejected` must return `REJECTED_BY_CSP`. Rejection must be accompanied by an enforced `connect-src` security policy violation.
5. In the save form, use a new ID such as `s0-manual-reopen-🧭-v1`, text `Пламя 🔥 / 日本語 / reopen`, and safe integer `2000000000`. Click **Save to SQLite**. Record the exact values and the visible post-COMMIT success status. Do not reuse the fixed smoke ID for this manual check.
6. Confirm `map` is non-null and records `backend: "WebGL"`, `contextVersion` 1 or 2, `contextLost: false`, `gridColumns: 100`, `gridRows: 100`, `tokenCount: 100`, and a positive `maxTextureSize`. Record WebGL version, vendor, renderer, their sources, and every `unavailableFields` entry exactly; never fill unavailable values by assumption.
7. Exercise the map and confirm the displayed diagnostics change appropriately:
   - drag to pan and use the wheel or zoom buttons to zoom;
   - use **Reset camera**;
   - resize the window to at least two sizes and check window, viewport, canvas-pixel, and DPR fields;
   - record the actual `windowDevicePixelRatio` and renderer `devicePixelRatio`. On a preconfigured mixed-DPI host, move between monitors with different scaling or otherwise perform an operator-approved DPR change, then restore the setting. If no DPR transition was exercised, mark that subcheck NOT_VERIFIED rather than claiming full DPR coverage;
   - click **Recreate and destroy renderer**. Confirm `mountId` increases, one live map returns, `contextLost` is false, and pan/zoom still work.
8. Switch RU/EN with the language selector. Use Tab/Shift+Tab and Enter/Space to reach and operate the form, smoke, and map buttons. Verify visible focus and readable RU/EN status/error text. Focus the canvas and use arrows, `+`/`-`, and `0`; verify these keys do not fire while typing in the text fields. After remount, verify canvas focus and keyboard operation return. These are spike checks, not full product accessibility acceptance.
9. In **Machine-readable report**, select only the complete JSON object (from its opening `{` through its closing `}`) and copy it. From the same PowerShell session, save and parse it:

```powershell
$reportPath = Join-Path $evidenceDir "$session-smoke.json"
Get-Clipboard -Raw | Set-Content -LiteralPath $reportPath -Encoding utf8
$report = Get-Content -Raw -LiteralPath $reportPath | ConvertFrom-Json
if ($report.environment -ne "native-tauri" -or $null -eq $report.smoke -or $null -eq $report.map) {
  throw "Incomplete or non-native report: $reportPath"
}
```

10. Capture a native-window screenshot as `target/s0-evidence/native/first-window.png`. If the report is off-screen, also capture `first-report.png`. Screenshots must come from the native window, not a browser.

### 4.4 Close, relaunch, and load the same ID

1. Record the process tree again using §4.2, then close the window normally with Alt+F4 or the window Close button. Do not kill it for the reopen test.
2. From PowerShell, wait up to 20 seconds and inspect the recorded tree:

```powershell
$nativeProcess.WaitForExit(20000) | Out-Null
$nativeProcess.Refresh()
"NATIVE_PROCESS_EXITED=$($nativeProcess.HasExited)"

$recordedTree = @(Get-Content -Raw -LiteralPath $treeRecordPath | ConvertFrom-Json)
$remainingRecorded = @(
  foreach ($entry in $recordedTree) {
    $current = Get-CimInstance Win32_Process -Filter "ProcessId = $($entry.processId)" -ErrorAction SilentlyContinue
    if ($null -ne $current -and
        $current.CreationDate.ToUniversalTime().ToString("o") -eq $entry.creationDateUtc) {
      $current
    }
  }
)
if ($remainingRecorded.Count -eq 0) {
  "NO_RECORDED_NATIVE_PROCESSES_REMAIN"
} else {
  $remainingRecorded | Select-Object ProcessId,ParentProcessId,Name,CreationDate
}
```

If the root or any recorded descendant remains, follow §4.6 and mark clean close/reopen NOT_VERIFIED or FAIL as observed. Do not start the relaunch until the recorded tree is gone.
3. Rerun §4.1 with `$session = "relaunch"`; use new logs and a new 15-minute deadline. Record the new process tree.
4. Enter the exact same manual request ID and click **Load by ID**. Verify all three fields exactly match the saved Unicode text and `2000000000`, and the visible typed-load success status appears.
5. Run the native IPC smoke again. The existing fixed smoke row may produce `LOADED_EXISTING`; this is valid only when all assertions still pass.
6. Repeat the essential WebGL diagnostics and remount check after relaunch. Save `relaunch-smoke.json`, `relaunch-window.png`, and, if needed, `relaunch-report.png` using the commands above.
7. Record a concise factual checklist in `target/s0-evidence/native/manual-q3.md`: exact request ID/payload, save result, close/relaunch/load result, pan/zoom/resize/DPR/remount observations, RU/EN keyboard/focus results, screenshots, failures, and any unperformed checks.
8. Record the final process tree, close the second window normally, and verify process/log cleanup as above. Return both sets of stdout/stderr and process metadata even if the GUI logs are empty.

### 4.5 Environment and evidence to return to the orchestrator

Capture the actual Q3 host and artifact identity without exposing unrelated personal data:

```powershell
$environmentTextPath = Join-Path $evidenceDir "environment.txt"
Get-CimInstance Win32_OperatingSystem |
  Select-Object Caption,Version,BuildNumber,OSArchitecture |
  Format-List | Out-String | Set-Content -LiteralPath $environmentTextPath -Encoding utf8
Get-CimInstance Win32_Processor |
  Select-Object Name,NumberOfCores,NumberOfLogicalProcessors |
  Format-List | Out-String | Add-Content -LiteralPath $environmentTextPath -Encoding utf8
Get-CimInstance Win32_VideoController |
  Select-Object Name,DriverVersion,Status |
  Format-List | Out-String | Add-Content -LiteralPath $environmentTextPath -Encoding utf8
Get-CimInstance Win32_ComputerSystem |
  Select-Object TotalPhysicalMemory |
  Format-List | Out-String | Add-Content -LiteralPath $environmentTextPath -Encoding utf8
Get-Item "${env:ProgramFiles(x86)}\Microsoft\EdgeWebView\Application\*\msedgewebview2.exe" -ErrorAction SilentlyContinue |
  Select-Object FullName,@{Name="FileVersion";Expression={$_.VersionInfo.FileVersion}} |
  Format-List | Out-String | Add-Content -LiteralPath $environmentTextPath -Encoding utf8
Get-FileHash -Algorithm SHA256 -LiteralPath $exe |
  Format-List | Out-String | Add-Content -LiteralPath $environmentTextPath -Encoding utf8
```

A Q3 PASS handoff requires: both native JSON reports, native screenshots, `manual-q3.md`, `environment.txt`, both launch records and process-tree records, stdout/stderr logs, exact executable hash, successful same-ID reopen evidence, and no remaining process from either recorded tree. The orchestrator/QA must inspect these artifacts; the operator does not assign the final task verdict.

If any required check was not executed or evidence is missing/illegible, return **NOT_VERIFIED** with the exact gap. If an implemented check ran and failed, return **FAIL** with its code and artifacts. Never convert either outcome into PASS and never fill missing GPU fields from inventory alone.

### 4.6 Last-resort cleanup of only the recorded tree

First try a normal window close. Use forced cleanup only after the deadline or an unresponsive process. Do **not** use `Stop-Process -Name`, `taskkill /IM`, or broad WebView/Tauri kills.

If the recorded root is still the same process, terminate its tree:

```powershell
$rootRecord = Get-Content -Raw -LiteralPath $sessionRecordPath | ConvertFrom-Json
$recordedTree = @(Get-Content -Raw -LiteralPath $treeRecordPath | ConvertFrom-Json)
$rootIdentity = $recordedTree | Where-Object { $_.processId -eq $rootRecord.pid } | Select-Object -First 1
$currentRoot = Get-CimInstance Win32_Process -Filter "ProcessId = $($rootRecord.pid)" -ErrorAction SilentlyContinue
if ($null -ne $currentRoot -and $null -ne $rootIdentity -and
    $currentRoot.ExecutablePath -eq $rootRecord.executable -and
    $currentRoot.CreationDate.ToUniversalTime().ToString("o") -eq $rootIdentity.creationDateUtc) {
  & taskkill.exe /PID $rootRecord.pid /T /F
}
```

Then inspect only identities captured in the pre-close tree. Stop a remaining PID only if its creation time still exactly matches the record:

```powershell
$remaining = @()
foreach ($entry in ($recordedTree | Sort-Object depth -Descending)) {
  $current = Get-CimInstance Win32_Process -Filter "ProcessId = $($entry.processId)" -ErrorAction SilentlyContinue
  if ($null -ne $current -and
      $current.CreationDate.ToUniversalTime().ToString("o") -eq $entry.creationDateUtc) {
    $remaining += $current
    Stop-Process -Id $entry.processId -Force -ErrorAction Stop
  }
}
$remaining | Select-Object ProcessId,ParentProcessId,Name,CreationDate
```

Finally rerun the identity check without `Stop-Process` and require no output for the recorded tree. If an unexpected Tauri/WebView process is not in the recorded tree, do not kill it broadly; report its PID, parent PID, name, and creation time to the operator for separate identification. No orphaned process from the S0 launches may be left behind.

## 5. Performance boundary

No native frame, IPC, SQLite-latency, or memory baseline has been recorded. The current on-screen S0 report contains smoke and WebGL diagnostics, **not** raw frame intervals, IPC timings, commit/reopen timings, or process/WebView memory. Do not invent these values or claim that the existing UI already measures them.

Only after G1–G3 pass, lightweight observations may use the release executable and its 100×100/100-token scene with a short scripted pan/zoom sequence. Record host, power mode, storage, Windows/WebView2 builds, resolution/DPR, executable hash, main-process and WebView memory separately, and raw measurement methodology. Any missing instrumentation or new benchmark harness requires a separate approved scoped change; it is not a D4 documentation task and must not delay Q3.

The observed 6-core/31.61-GB/discrete-RTX host differs from §15.1's proposed 4-core/16-GB/integrated-GPU reference. No S0 result can establish AT-34 or the full §15.1 budgets (including 100 active effects and a 4096×4096 map). Vite reports an approximately **636.11 kB** main chunk (190.42 kB gzip) and a >500 kB warning; this is a build observation, not runtime performance acceptance or failure.
