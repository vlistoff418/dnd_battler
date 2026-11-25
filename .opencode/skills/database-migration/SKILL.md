---
name: database-migration
description: Design safe SQLite changes and recovery tests
---

# database-migration

Read §14. Version schema, preserve original and backup before migration, use transactions, validate foreign keys, reject invalid import, test crash after ACK and disk errors. Never run destructive migration without approval.

Follow AGENTS.md. Report source references, evidence and remaining limitations.
