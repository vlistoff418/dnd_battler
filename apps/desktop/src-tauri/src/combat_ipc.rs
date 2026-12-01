//! Combat IPC surface (S2-003): the UI sends intentions and queries through
//! this versioned boundary; the Rust gateway revalidates every command and
//! persists facts before any success ACK reaches the frontend.

use std::{
    fmt::Write as _,
    path::PathBuf,
    sync::{Arc, Mutex},
};

use encounter_forge_application::combat::{
    ActionOptions, ActionQuery, CombatCommandPort, CombatGateway, CombatReadPort, CombatRepository,
    CoverEstimate, CoverQuery, EncounterRecord, EncounterSummary, MovementOptions, MovementPreview,
    MovementPreviewQuery, MovementQuery, QueryError, StaticControllerPolicy, TargetOptions,
    TargetQuery, TransportError,
};
use encounter_forge_application::demo;
use encounter_forge_combat_engine::{
    CombatEvent, CombatSnapshot, CommandEnvelope, CommandOutcome, DiceProvider, EncounterState,
    EventIdFactory, PendingResolution, RollRequest, RollResolutionError,
};
use encounter_forge_domain::{
    ControllerId, CreatureDefinition, DefinitionId, EncounterId, EncounterParticipant, EventId,
    EventSequence, MapDefinition, ruleset_5e_2014,
};
use encounter_forge_persistence_sqlite::CombatSqliteRepository;
use tauri::State;

const COMBAT_DATABASE_FILE_NAME: &str = "combat.sqlite";
const LOCAL_OPERATOR_CONTROLLER: &str = "local-operator";

/// OS-backed dice for auto rolls; manual faces stay on the recorded path and
/// never touch this provider. Rejection sampling keeps faces unbiased.
pub struct OsDiceProvider;

impl DiceProvider for OsDiceProvider {
    fn roll(&mut self, request: &RollRequest) -> Result<Vec<Vec<u16>>, RollResolutionError> {
        request
            .groups
            .iter()
            .map(|group| {
                (0..group.count)
                    .map(|_| random_face(group.sides))
                    .collect::<Result<Vec<_>, _>>()
            })
            .collect()
    }
}

fn random_face(sides: u16) -> Result<u16, RollResolutionError> {
    if sides < 2 {
        return Err(RollResolutionError::InvalidRequest);
    }
    let sides = u64::from(sides);
    let buckets = (1u64 << 32) - ((1u64 << 32) % sides);
    loop {
        let mut buffer = [0_u8; 4];
        getrandom::fill(&mut buffer).map_err(|_| RollResolutionError::DiceProvider)?;
        let value = u64::from(u32::from_le_bytes(buffer));
        if value < buckets {
            return u16::try_from(value % sides + 1).map_err(|_| RollResolutionError::DiceProvider);
        }
    }
}

/// Cryptographically random, unique event IDs; persistence restarts cannot
/// reuse them, unlike sequential test IDs.
pub struct RandomEventIds;

impl EventIdFactory for RandomEventIds {
    type Error = getrandom::Error;

    fn next_event_id(
        &mut self,
        _encounter: &EncounterId,
        _sequence: EventSequence,
    ) -> Result<EventId, Self::Error> {
        let mut bytes = [0_u8; 16];
        getrandom::fill(&mut bytes)?;
        let mut value = String::with_capacity(3 + 32);
        value.push_str("ev-");
        for byte in bytes {
            write!(value, "{byte:02x}").expect("writing to a string cannot fail");
        }
        // Hex characters are always a valid ID, so validation cannot fail.
        Ok(EventId::new(value).expect("a hex event ID is valid"))
    }
}

type DesktopGateway = CombatGateway<CombatSqliteRepository, StaticControllerPolicy, RandomEventIds>;

struct CombatStateInner {
    database_path: PathBuf,
    gateway: Mutex<Option<DesktopGateway>>,
}

/// Session handle shared with Tauri: one gateway over the durable store,
/// guarded by a mutex so commits stay serialized and off the GUI thread.
#[derive(Clone)]
pub struct CombatState {
    inner: Arc<CombatStateInner>,
}

fn invalid_input(message: &str) -> TransportError {
    TransportError::new(
        encounter_forge_application::combat::TransportErrorCode::InvalidState,
        message,
    )
}

impl CombatState {
    pub fn new(app_data_dir: PathBuf) -> Self {
        Self {
            inner: Arc::new(CombatStateInner {
                database_path: app_data_dir.join(COMBAT_DATABASE_FILE_NAME),
                gateway: Mutex::new(None),
            }),
        }
    }

    fn with_gateway<T>(
        &self,
        operation: impl FnOnce(&mut DesktopGateway) -> Result<T, TransportError>,
    ) -> Result<T, TransportError> {
        let mut gateway_guard = self
            .inner
            .gateway
            .lock()
            .map_err(|_| TransportError::storage())?;

        if gateway_guard.is_none() {
            let parent = self
                .inner
                .database_path
                .parent()
                .ok_or_else(TransportError::storage)?;
            std::fs::create_dir_all(parent).map_err(|_| TransportError::storage())?;
            let repository = CombatSqliteRepository::open(&self.inner.database_path)
                .map_err(|_| TransportError::storage())?;
            let controller = ControllerId::new(LOCAL_OPERATOR_CONTROLLER)
                .map_err(|_| TransportError::storage())?;
            let policy = StaticControllerPolicy::single_human(controller);
            let gateway = CombatGateway::new(repository, policy, RandomEventIds)
                .with_dice_provider(OsDiceProvider);
            *gateway_guard = Some(gateway);
        }

        let gateway = gateway_guard.as_mut().ok_or_else(TransportError::storage)?;
        operation(gateway)
    }

    /// Create a new encounter with the demo definitions pinned to it.
    pub fn create_encounter(&self, encounter_id: &str) -> Result<EncounterSummary, TransportError> {
        self.create_encounter_with_dice_test(encounter_id, false)
    }

    pub fn create_encounter_with_dice_test(
        &self,
        encounter_id: &str,
        include_dice_test: bool,
    ) -> Result<EncounterSummary, TransportError> {
        let encounter_id =
            EncounterId::new(encounter_id).map_err(|_| invalid_input("Invalid encounter ID."))?;
        let ruleset = ruleset_5e_2014().map_err(|_| TransportError::storage())?;
        let mut state = EncounterState::new(encounter_id.clone(), ruleset)
            .with_definition(demo::demo_hero())
            .map_err(|_| TransportError::storage())?
            .with_definition(demo::demo_goblin())
            .map_err(|_| TransportError::storage())?;
        if include_dice_test {
            state = state
                .with_definition(demo::demo_multi_dice_hero())
                .map_err(|_| TransportError::storage())?;
        }
        let summary = EncounterSummary {
            encounter_id,
            revision: state.revision(),
        };
        self.with_gateway(|gateway| {
            gateway
                .repository_mut()
                .create(EncounterRecord::new(state))
                .map_err(|_| TransportError::storage())?;
            Ok(summary)
        })
    }

    pub fn list_encounters(&self) -> Result<Vec<EncounterSummary>, TransportError> {
        self.with_gateway(|gateway| {
            gateway
                .repository()
                .list_encounters()
                .map_err(|_| TransportError::storage())
        })
    }

    pub fn snapshot(&self, encounter: &EncounterId) -> Result<CombatSnapshot, QueryError> {
        self.with_gateway(|gateway| Ok(gateway.snapshot(encounter)))
            .map_err(|_| QueryError::InvalidState)?
    }

    pub fn events(&self, encounter: &EncounterId) -> Result<Vec<CombatEvent>, QueryError> {
        self.events_after(encounter, EventSequence::ZERO)
    }

    pub fn events_after(
        &self,
        encounter: &EncounterId,
        after: EventSequence,
    ) -> Result<Vec<CombatEvent>, QueryError> {
        self.with_gateway(|gateway| Ok(gateway.events_after(encounter, after)))
            .map_err(|_| QueryError::InvalidState)?
    }

    pub fn legal_actions(&self, query: &ActionQuery) -> Result<ActionOptions, QueryError> {
        self.with_gateway(|gateway| Ok(gateway.legal_actions(query)))
            .map_err(|_| QueryError::InvalidState)?
    }

    pub fn reachable_cells(&self, query: &MovementQuery) -> Result<MovementOptions, QueryError> {
        self.with_gateway(|gateway| Ok(gateway.reachable_cells(query)))
            .map_err(|_| QueryError::InvalidState)?
    }

    pub fn preview_move(
        &self,
        query: &MovementPreviewQuery,
    ) -> Result<MovementPreview, QueryError> {
        self.with_gateway(|gateway| Ok(gateway.preview_move(query)))
            .map_err(|_| QueryError::InvalidState)?
    }

    pub fn estimate_cover(&self, query: &CoverQuery) -> Result<CoverEstimate, QueryError> {
        self.with_gateway(|gateway| Ok(gateway.estimate_cover(query)))
            .map_err(|_| QueryError::InvalidState)?
    }

    pub fn valid_targets(&self, query: &TargetQuery) -> Result<TargetOptions, QueryError> {
        self.with_gateway(|gateway| Ok(gateway.valid_targets(query)))
            .map_err(|_| QueryError::InvalidState)?
    }

    pub fn preview_attack(
        &self,
        command: &CommandEnvelope,
    ) -> Result<PendingResolution, QueryError> {
        self.with_gateway(|gateway| Ok(gateway.preview_attack(command)))
            .map_err(|_| QueryError::InvalidState)?
    }

    pub fn submit(&self, command: CommandEnvelope) -> Result<CommandOutcome, TransportError> {
        self.with_gateway(|gateway| gateway.submit(command))
    }
}

fn invalid_encounter_id() -> QueryError {
    QueryError::InvalidState
}

#[tauri::command]
pub async fn combat_definitions() -> Vec<CreatureDefinition> {
    demo::demo_definitions()
}

#[tauri::command]
pub async fn combat_demo_map() -> MapDefinition {
    demo::demo_map()
}

/// Build an unplaced participant DTO from a demo definition. This is a pure
/// query: the participant only enters the encounter through the versioned
/// `AddParticipant` command, which the gateway revalidates.
#[tauri::command]
pub async fn combat_demo_participant(
    definition_id: DefinitionId,
    participant_id: String,
    faction: String,
) -> Result<EncounterParticipant, TransportError> {
    let definition = demo::demo_definitions()
        .into_iter()
        .find(|definition| definition.id == definition_id)
        .ok_or_else(|| invalid_input("Unknown demo definition."))?;
    encounter_forge_domain::FactionId::new(&faction)
        .map_err(|_| invalid_input("Invalid faction ID."))?;
    encounter_forge_domain::ParticipantId::new(&participant_id)
        .map_err(|_| invalid_input("Invalid participant ID."))?;
    Ok(demo::demo_participant(
        &participant_id,
        &definition,
        &faction,
    ))
}

#[tauri::command]
pub async fn combat_create_encounter(
    state: State<'_, CombatState>,
    encounter_id: String,
    include_dice_test: Option<bool>,
) -> Result<EncounterSummary, TransportError> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        state.create_encounter_with_dice_test(&encounter_id, include_dice_test.unwrap_or(false))
    })
    .await
    .map_err(|_| TransportError::storage())?
}

#[tauri::command]
pub async fn combat_list_encounters(
    state: State<'_, CombatState>,
) -> Result<Vec<EncounterSummary>, TransportError> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.list_encounters())
        .await
        .map_err(|_| TransportError::storage())?
}

#[tauri::command]
pub async fn combat_snapshot(
    state: State<'_, CombatState>,
    encounter_id: EncounterId,
) -> Result<CombatSnapshot, QueryError> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.snapshot(&encounter_id))
        .await
        .map_err(|_| invalid_encounter_id())?
}

#[tauri::command]
pub async fn combat_events(
    state: State<'_, CombatState>,
    encounter_id: EncounterId,
    after_sequence: Option<EventSequence>,
) -> Result<Vec<CombatEvent>, QueryError> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        state.events_after(&encounter_id, after_sequence.unwrap_or(EventSequence::ZERO))
    })
    .await
    .map_err(|_| invalid_encounter_id())?
}

#[tauri::command]
pub async fn combat_legal_actions(
    state: State<'_, CombatState>,
    query: ActionQuery,
) -> Result<ActionOptions, QueryError> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.legal_actions(&query))
        .await
        .map_err(|_| invalid_encounter_id())?
}

#[tauri::command]
pub async fn combat_reachable_cells(
    state: State<'_, CombatState>,
    query: MovementQuery,
) -> Result<MovementOptions, QueryError> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.reachable_cells(&query))
        .await
        .map_err(|_| invalid_encounter_id())?
}

#[tauri::command]
pub async fn combat_preview_move(
    state: State<'_, CombatState>,
    query: MovementPreviewQuery,
) -> Result<MovementPreview, QueryError> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.preview_move(&query))
        .await
        .map_err(|_| invalid_encounter_id())?
}

#[tauri::command]
pub async fn combat_estimate_cover(
    state: State<'_, CombatState>,
    query: CoverQuery,
) -> Result<CoverEstimate, QueryError> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.estimate_cover(&query))
        .await
        .map_err(|_| invalid_encounter_id())?
}

#[tauri::command]
pub async fn combat_valid_targets(
    state: State<'_, CombatState>,
    query: TargetQuery,
) -> Result<TargetOptions, QueryError> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.valid_targets(&query))
        .await
        .map_err(|_| invalid_encounter_id())?
}

#[tauri::command]
pub async fn combat_preview_attack(
    state: State<'_, CombatState>,
    command: CommandEnvelope,
) -> Result<PendingResolution, QueryError> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.preview_attack(&command))
        .await
        .map_err(|_| invalid_encounter_id())?
}

#[tauri::command]
pub async fn combat_submit(
    state: State<'_, CombatState>,
    command: CommandEnvelope,
) -> Result<CommandOutcome, TransportError> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.submit(command))
        .await
        .map_err(|_| TransportError::storage())?
}
