use std::collections::{BTreeMap, BTreeSet};

use encounter_forge_combat_engine::{
    CombatEvent, CombatSnapshot, CommandEnvelope, CommandOutcome, DecisionContext, EncounterState,
    PendingResolution,
};
use encounter_forge_domain::{CommandId, DecisionId, EncounterId, Revision};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    ActionOptions, ActionQuery, CoverEstimate, CoverQuery, MovementOptions, MovementPreview,
    MovementPreviewQuery, MovementQuery, TargetOptions, TargetQuery,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CommandReceipt {
    pub command_id: CommandId,
    pub payload_hash: String,
    pub revision: Revision,
    pub events: Vec<CombatEvent>,
    pub pending: Vec<PendingResolution>,
}

impl CommandReceipt {
    pub fn outcome(&self) -> CommandOutcome {
        CommandOutcome::Accepted {
            revision: self.revision,
            events: self.events.clone(),
            pending: self.pending.clone(),
        }
    }
}

/// Lightweight list entry for reopening a stored encounter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "EncounterSummary.ts")]
pub struct EncounterSummary {
    pub encounter_id: EncounterId,
    pub revision: Revision,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncounterRecord {
    pub state: EncounterState,
    pub events: Vec<CombatEvent>,
    pub receipts: BTreeMap<CommandId, CommandReceipt>,
}

impl EncounterRecord {
    pub fn new(state: EncounterState) -> Self {
        Self {
            state,
            events: Vec::new(),
            receipts: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitBatch {
    pub expected_revision: Revision,
    pub state: EncounterState,
    pub events: Vec<CombatEvent>,
    pub receipt: CommandReceipt,
}

/// Port-level commit invariants shared by every repository implementation:
/// the batch must extend the loaded record by exactly one revision with a
/// continuous, non-empty event sequence and a matching receipt. Repositories
/// validate before persisting so a rejected batch never reaches storage.
pub fn validate_commit(current: &EncounterRecord, batch: &CommitBatch) -> Result<(), &'static str> {
    if current.state.revision() != batch.expected_revision {
        return Err("stale repository revision");
    }
    if current.receipts.contains_key(&batch.receipt.command_id) {
        return Err("duplicate command receipt");
    }
    let committed_revision = batch
        .expected_revision
        .checked_next()
        .map_err(|_| "revision overflow")?;
    if batch.state.revision() != committed_revision
        || batch.receipt.revision != committed_revision
        || batch.events.is_empty()
    {
        return Err("inconsistent commit revision or empty event batch");
    }
    let mut event_ids = current
        .events
        .iter()
        .map(|event| event.metadata.event_id.clone())
        .collect::<BTreeSet<_>>();
    let mut sequence = current.state.last_sequence();
    for event in &batch.events {
        sequence = sequence
            .checked_next()
            .map_err(|_| "event sequence overflow")?;
        if event.metadata.sequence != sequence
            || event.metadata.revision != committed_revision
            || event.metadata.command_id != batch.receipt.command_id
            || !event_ids.insert(event.metadata.event_id.clone())
        {
            return Err("invalid or duplicate event in commit batch");
        }
    }
    if batch.receipt.events != batch.events || batch.receipt.pending != batch.state.pending() {
        return Err("receipt does not match the committed batch");
    }
    Ok(())
}

/// Atomic port: one successful call persists the event batch, receipt, and new
/// projection. No success ACK may be returned when this method fails.
pub trait CombatRepository {
    type Error;

    /// Persist a brand-new record (revision zero, no events or receipts).
    /// Implementations must reject an already existing encounter ID.
    fn create(&mut self, record: EncounterRecord) -> Result<(), Self::Error>;

    fn load(&self, encounter: &EncounterId) -> Result<Option<EncounterRecord>, Self::Error>;
    fn commit(&mut self, batch: CommitBatch) -> Result<(), Self::Error>;
}

pub trait CombatReadPort {
    fn snapshot(&self, encounter: &EncounterId) -> Result<CombatSnapshot, QueryError>;

    /// Committed event journal in sequence order; backs the combat log and
    /// is required after a reopen because subscriptions can miss events.
    fn events(&self, encounter: &EncounterId) -> Result<Vec<CombatEvent>, QueryError>;

    fn decision_context(
        &self,
        encounter: &EncounterId,
        id: &DecisionId,
    ) -> Result<DecisionContext, QueryError>;

    fn legal_actions(&self, query: &ActionQuery) -> Result<ActionOptions, QueryError>;

    fn reachable_cells(&self, query: &MovementQuery) -> Result<MovementOptions, QueryError>;

    fn preview_move(&self, query: &MovementPreviewQuery) -> Result<MovementPreview, QueryError>;

    fn estimate_cover(&self, query: &CoverQuery) -> Result<CoverEstimate, QueryError>;

    fn valid_targets(&self, query: &TargetQuery) -> Result<TargetOptions, QueryError>;
}

pub trait CombatCommandPort {
    fn submit(&mut self, command: CommandEnvelope) -> Result<CommandOutcome, TransportError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[ts(export_to = "TransportErrorCode.ts")]
pub enum TransportErrorCode {
    EncounterNotFound,
    Storage,
    EventIdGeneration,
    InvalidState,
    ConcurrentModification,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "TransportError.ts")]
pub struct TransportError {
    pub code: TransportErrorCode,
    pub message: String,
}

impl TransportError {
    pub fn new(code: TransportErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn storage() -> Self {
        Self::new(
            TransportErrorCode::Storage,
            "The encounter repository could not complete the operation.",
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(
    tag = "code",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export_to = "QueryError.ts")]
pub enum QueryError {
    EncounterNotFound,
    DecisionNotFound,
    RevisionConflict { current_revision: Revision },
    UnknownActor,
    Unauthorized,
    Storage,
    InvalidState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InMemoryCombatRepository {
    records: BTreeMap<EncounterId, EncounterRecord>,
}

impl InMemoryCombatRepository {
    pub fn new(records: impl IntoIterator<Item = EncounterRecord>) -> Result<Self, &'static str> {
        let mut repository = Self {
            records: BTreeMap::new(),
        };
        for record in records {
            let id = record.state.id().clone();
            if repository.records.insert(id, record).is_some() {
                return Err("duplicate encounter ID");
            }
        }
        Ok(repository)
    }

    pub fn record(&self, encounter: &EncounterId) -> Option<&EncounterRecord> {
        self.records.get(encounter)
    }
}

impl CombatRepository for InMemoryCombatRepository {
    type Error = &'static str;

    fn create(&mut self, record: EncounterRecord) -> Result<(), Self::Error> {
        let id = record.state.id().clone();
        if self.records.insert(id, record).is_some() {
            return Err("duplicate encounter ID");
        }
        Ok(())
    }

    fn load(&self, encounter: &EncounterId) -> Result<Option<EncounterRecord>, Self::Error> {
        Ok(self.records.get(encounter).cloned())
    }

    fn commit(&mut self, batch: CommitBatch) -> Result<(), Self::Error> {
        let id = batch.state.id().clone();
        let current = self.records.get(&id).ok_or("encounter does not exist")?;
        validate_commit(current, &batch)?;
        let mut next = current.clone();
        next.state = batch.state;
        next.events.extend(batch.events);
        next.receipts
            .insert(batch.receipt.command_id.clone(), batch.receipt);
        self.records.insert(id, next);
        Ok(())
    }
}
