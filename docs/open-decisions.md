# Open decisions — confirm during S0 or relevant task

| ID | Decision | Current basis / status |
|---|---|---|
| D-01 | Exact target OS versions, Windows test device and distribution/signing | Windows 11 x64 primary; macOS Apple Silicon/Linux x64 secondary; exact matrix OPEN (§1.5, §18.2) |
| D-02 | Actual Rust/Node/pnpm/Tauri versions, IPC generator | Stable stack proposed by §12.1; pin after compatibility spike; OPEN |
| D-03 | GPU backend/texture limits/performance baseline | WebGL baseline, optional WebGPU; measure on native WebView; OPEN |
| D-04 | SQLite schema, snapshot interval, durability and crash checks | §14 proposals; benchmark FULL/WAL; OPEN |
| D-05 | P0 catalog membership and P1 coverage/budget | §5.6 minimum and §9.7 starting spells; exact approved pack and provenance OPEN |
| D-06 | Rule interpretation edge cases (Magic Missile, invisible, AoE, simultaneous effects) | explicit assisted/ruling, verify 2014 sources and ADR before automation; OPEN |
| D-07 | Design system and UX visuals beyond spec | RU/EN, accessibility per spec; visual direction OPEN |
| D-08 | CI provider, OS runners, signing and release licensing | GitHub Actions or equivalent, no remote configured; OPEN |
| D-09 | OpenCode installed version/model ID | V2 profile chosen for this kit; local smoke and Kimi selection required; OPEN |
| D-10 | Development task grouping and approval cadence | Starter backlog and one-writer workflow proposed by this kit, not a product requirement |

Do not treat open items as approved by this table. Record operator choices with date, source, impact and accepted ADR/task plan. Nonblocking spikes may gather evidence before a decision; no invented rules.
