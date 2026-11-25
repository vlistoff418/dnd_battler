# ADR-001 — Desktop stack and boundary confirmation
Status: PROPOSED / awaiting S0 evidence
Source: product spec §12.1, §17 S0, §18.2.

Proposed: Rust stable edition 2024, Cargo, Tauri 2, React 19 TS strict, Vite 8 pnpm, PixiJS 8 WebGL baseline, SQLite rusqlite bundled. Native authoritative engine; UI shell only. Alternatives named in original: Electron, egui/Slint. Do not switch without approval.

Open: exact versions, MSRV, IPC generator (Specta/tauri-specta vs ts-rs), capabilities, GPU constraints, actual native test platform. Evidence required: IPC roundtrip + generated contract, SQLite transaction/reopen, map render, build/toolchain proof and initial measurements. Record failures and mitigations; status becomes ACCEPTED only with operator decision and evidence.
