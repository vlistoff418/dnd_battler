use std::collections::{BTreeMap, BTreeSet};

use encounter_forge_combat_engine::{
    CombatEvent, CombatSnapshot, CommandEnvelope, CommandOutcome, DecisionContext, EncounterState,
    PendingResolution, reduce,
};
use encounter_forge_domain::{CommandId, DecisionId, EncounterId, EventSequence, Revision};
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

/// Projection and single idempotency receipt needed by a command, without
/// cloning or decoding its entire encounter history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandContext {
    pub state: EncounterState,
    pub receipt: Option<CommandReceipt>,
}

/// Shared batch validation, independent of how the repository checks unique
/// historical event IDs and command receipts.
pub fn validate_commit_facts(
    current: &EncounterState,
    batch: &CommitBatch,
) -> Result<(), &'static str> {
    if current.id() != batch.state.id() || current.revision() != batch.expected_revision {
        return Err("stale repository revision or wrong encounter");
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
    let mut event_ids = BTreeSet::new();
    let mut sequence = current.last_sequence();
    let mut replayed = current.clone();
    for event in &batch.events {
        sequence = sequence
            .checked_next()
            .map_err(|_| "event sequence overflow")?;
        if event.metadata.sequence != sequence
            || event.metadata.revision != committed_revision
            || event.metadata.command_id != batch.receipt.command_id
            || !event_ids.insert(&event.metadata.event_id)
        {
            return Err("invalid or duplicate event in commit batch");
        }
        reduce(&mut replayed, event.clone()).map_err(|_| "invalid event in commit batch")?;
    }
    if replayed != batch.state
        || batch.receipt.events != batch.events
        || batch.receipt.pending != batch.state.pending()
    {
        return Err("projection or receipt does not match the committed batch");
    }
    Ok(())
}

/// Full-record adapter used by repositories that already hold their history.
pub fn validate_commit(current: &EncounterRecord, batch: &CommitBatch) -> Result<(), &'static str> {
    validate_commit_facts(&current.state, batch)?;
    if current.receipts.contains_key(&batch.receipt.command_id) {
        return Err("duplicate command receipt");
    }
    let event_ids = current
        .events
        .iter()
        .map(|event| &event.metadata.event_id)
        .collect::<BTreeSet<_>>();
    if batch
        .events
        .iter()
        .any(|event| event_ids.contains(&event.metadata.event_id))
    {
        return Err("duplicate historical event ID");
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

    fn load_state(&self, encounter: &EncounterId) -> Result<Option<EncounterState>, Self::Error> {
        Ok(self.load(encounter)?.map(|record| record.state))
    }

    fn load_command_context(
        &self,
        encounter: &EncounterId,
        command: &CommandId,
    ) -> Result<Option<CommandContext>, Self::Error> {
        Ok(self.load(encounter)?.map(|record| CommandContext {
            state: record.state,
            receipt: record.receipts.get(command).cloned(),
        }))
    }

    fn load_events_after(
        &self,
        encounter: &EncounterId,
        after: EventSequence,
    ) -> Result<Option<Vec<CombatEvent>>, Self::Error> {
        Ok(self.load(encounter)?.map(|record| {
            record
                .events
                .into_iter()
                .filter(|event| event.metadata.sequence > after)
                .collect()
        }))
    }

    fn commit(&mut self, batch: CommitBatch) -> Result<(), Self::Error>;
}

pub trait CombatReadPort {
    fn snapshot(&self, encounter: &EncounterId) -> Result<CombatSnapshot, QueryError>;

    /// Committed event journal in sequence order; backs the combat log and
    /// is required after a reopen because subscriptions can miss events.
    fn events(&self, encounter: &EncounterId) -> Result<Vec<CombatEvent>, QueryError>;

    fn events_after(
        &self,
        encounter: &EncounterId,
        after: EventSequence,
    ) -> Result<Vec<CombatEvent>, QueryError> {
        Ok(self
            .events(encounter)?
            .into_iter()
            .filter(|event| event.metadata.sequence > after)
            .collect())
    }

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

    /// The attack envelope is planned only; no facts or costs are committed.
    fn preview_attack(&self, command: &CommandEnvelope) -> Result<PendingResolution, QueryError>;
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
        if self.records.contains_key(&id) {
            return Err("duplicate encounter ID");
        }
        if record.state.revision() != Revision::ZERO
            || record.state.last_sequence() != EventSequence::ZERO
            || !record.events.is_empty()
            || !record.receipts.is_empty()
        {
            return Err("a new encounter must not carry facts");
        }
        self.records.insert(id, record);
        Ok(())
    }

    fn load(&self, encounter: &EncounterId) -> Result<Option<EncounterRecord>, Self::Error> {
        Ok(self.records.get(encounter).cloned())
    }

    fn load_state(&self, encounter: &EncounterId) -> Result<Option<EncounterState>, Self::Error> {
        Ok(self
            .records
            .get(encounter)
            .map(|record| record.state.clone()))
    }

    fn load_command_context(
        &self,
        encounter: &EncounterId,
        command: &CommandId,
    ) -> Result<Option<CommandContext>, Self::Error> {
        Ok(self.records.get(encounter).map(|record| CommandContext {
            state: record.state.clone(),
            receipt: record.receipts.get(command).cloned(),
        }))
    }

    fn load_events_after(
        &self,
        encounter: &EncounterId,
        after: EventSequence,
    ) -> Result<Option<Vec<CombatEvent>>, Self::Error> {
        Ok(self.records.get(encounter).map(|record| {
            record
                .events
                .iter()
                .filter(|event| event.metadata.sequence > after)
                .cloned()
                .collect()
        }))
    }

    fn commit(&mut self, batch: CommitBatch) -> Result<(), Self::Error> {
        let id = batch.state.id().clone();
        let current = self
            .records
            .get_mut(&id)
            .ok_or("encounter does not exist")?;
        validate_commit(current, &batch)?;
        current.state = batch.state;
        current.events.extend(batch.events);
        current
            .receipts
            .insert(batch.receipt.command_id.clone(), batch.receipt);
        Ok(())
    }
}
