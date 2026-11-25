# Architecture — navigation summary (proposed, not implemented)
Source: product spec §12–14, §18.2. The original takes precedence.

```mermaid
flowchart TD
 UI[React / Pixi view] --> IPC[Tauri IPC]
 IPC --> APP[Application gateway]
 APP --> ENG[Combat engine]
 ENG --> API[Rules API]
 ENG --> DOM[Domain / spatial]
 APP --> PORT[Repository / dice / clock ports]
 SQLITE[SQLite adapter] --> PORT
 RULES[Rules 2014] --> API
 RULES --> DOM
 APP --> VIEW[Read projections]
 VIEW --> IPC
```
- Rust stable edition 2024; Cargo workspace. Tauri 2, React 19 + TS strict, Vite 8, PixiJS 8, pnpm. WebGL baseline; WebGPU optional only after spike. Zustand for view state, Radix/Tailwind 4, SQLite rusqlite bundled WAL, serde/schema/IPC generator from S0.
- Domain/spatial no OS I/O, RNG, UI or SQLite. rules-5e2014 owns edition-specific mechanics, no dependency on application. Engine owns generic resolution; app owns command gateway, controller permissions and adapter coordination. UI only submits intentions and renders read models. Crate granularity may be simplified at S0/S1 without violating logical boundaries.
- Versioned command envelope: command ID, encounter ID, expected revision, actor, source, correlation, payload. Reject stale or illegal without mutation; same ID/payload idempotent; different payload conflict. Persist event batch/receipt/projection before ACK.
- PendingResolution serializable typed phase + handler version + stack. Decisions and rolls persisted. Replay applies events, not new rules/RNG. Undo/redo branches and canonical hash (§13–14).
- Immutable revisioned content definitions versus independent scene instances; version rules/IR/DTO/DB separately. Static data packs only. Unknown rules require ruling; UI cannot falsely claim fully automated.
- Security: narrow Tauri capabilities, CSP, no remote navigation/shell/SQL from WebView. Offline runtime and local asset storage. Single authoritative writer per scene. No autonomous combat AI, HTTP server or network sync now.
- S0 must measure compatibility and prove IPC/schema/SQLite/GPU before pinning exact versions. See docs/open-decisions.md and ADR-001 draft.
