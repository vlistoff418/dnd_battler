use encounter_forge_combat_engine::{
    CombatCommand, CombatEvent, CombatSnapshot, CommandEnvelope, CommandOutcome, DecisionContext,
    DiceProvider, EncounterState, EventIdFactory, ExecuteError, NoAutoDice, PendingResolution,
    RejectionCode, ResolutionState, ScenePhase, execute_with_dice, movement, preview_attack,
};
use encounter_forge_domain::{DecisionId, EncounterId, EventSequence};
use encounter_forge_spatial as spatial;
use sha2::{Digest, Sha256};

use super::dice_policy::RollPolicy;
use super::policy::required_permission;
use super::query::{legal_actions, movement_options, unsupported_targets, weapon_targets};
use super::{
    ActionAvailability, ActionCommandKind, ActionOptions, ActionQuery, CombatCommandPort,
    CombatReadPort, CombatRepository, CommandReceipt, CommitBatch, ControllerPolicy, CoverEstimate,
    CoverQuery, CoverReason, CoverStatus, MovementOptions, MovementPreview, MovementPreviewQuery,
    MovementPreviewStep, MovementQuery, Permission, QueryError, QueryReasonCode, ReachableCell,
    TargetOptions, TargetQuery, TransportError, TransportErrorCode,
};

/// One synchronous authoritative writer per repository/scene. Infrastructure
/// errors are separated from ordinary command rejection.
pub struct CombatGateway<R, P, I> {
    repository: R,
    policy: P,
    event_ids: I,
    dice: Box<dyn DiceProvider + Send>,
    roll_policy: RollPolicy,
}

impl<R, P, I> CombatGateway<R, P, I> {
    pub fn new(repository: R, policy: P, event_ids: I) -> Self {
        Self {
            repository,
            policy,
            event_ids,
            dice: Box::<NoAutoDice>::default(),
            roll_policy: RollPolicy::default(),
        }
    }

    pub fn with_dice_provider<D>(mut self, dice: D) -> Self
    where
        D: DiceProvider + Send + 'static,
    {
        self.dice = Box::new(dice);
        self
    }

    pub fn with_roll_policy(mut self, roll_policy: RollPolicy) -> Self {
        self.roll_policy = roll_policy;
        self
    }

    pub fn repository(&self) -> &R {
        &self.repository
    }

    pub fn repository_mut(&mut self) -> &mut R {
        &mut self.repository
    }

    pub fn into_repository(self) -> R {
        self.repository
    }
}

impl<R, P, I> CombatGateway<R, P, I>
where
    R: CombatRepository,
    P: ControllerPolicy,
    I: EventIdFactory,
{
    fn rejected(
        code: RejectionCode,
        details: &'static str,
        state: &EncounterState,
    ) -> Result<CommandOutcome, TransportError> {
        Ok(CommandOutcome::Rejected {
            code,
            details: details.to_owned(),
            current_revision: state.revision(),
        })
    }

    fn payload_hash(command: &CommandEnvelope) -> Result<String, TransportError> {
        // command_id is the idempotency key; expected_revision is intentionally
        // excluded so a retry after refreshing its read model remains a retry.
        let canonical = (
            command.contract_version,
            &command.encounter_id,
            &command.actor,
            &command.source,
            &command.correlation_id,
            &command.payload,
        );
        let bytes = serde_json::to_vec(&canonical).map_err(|_| {
            TransportError::new(
                TransportErrorCode::InvalidState,
                "The command could not be canonically serialized.",
            )
        })?;
        Ok(hex::encode(Sha256::digest(bytes)))
    }

    fn load_command_context(
        &self,
        command: &CommandEnvelope,
    ) -> Result<super::CommandContext, TransportError> {
        self.repository
            .load_command_context(&command.encounter_id, &command.command_id)
            .map_err(|_| TransportError::storage())?
            .ok_or_else(|| {
                TransportError::new(
                    TransportErrorCode::EncounterNotFound,
                    "The encounter was not found.",
                )
            })
    }

    fn query_state(&self, encounter: &EncounterId) -> Result<EncounterState, QueryError> {
        self.repository
            .load_state(encounter)
            .map_err(|_| QueryError::Storage)?
            .ok_or(QueryError::EncounterNotFound)
    }

    fn check_query_revision(
        state: &EncounterState,
        expected: encounter_forge_domain::Revision,
    ) -> Result<(), QueryError> {
        if state.revision() == expected {
            Ok(())
        } else {
            Err(QueryError::RevisionConflict {
                current_revision: state.revision(),
            })
        }
    }

    fn action_permission(command: ActionCommandKind) -> Permission {
        match command {
            ActionCommandKind::AddParticipant
            | ActionCommandKind::SetMap
            | ActionCommandKind::PlaceParticipant
            | ActionCommandKind::BeginInitiativeSetup
            | ActionCommandKind::SetSurprised
            | ActionCommandKind::RequestInitiativeRoll
            | ActionCommandKind::StartEncounter
            | ActionCommandKind::Pause
            | ActionCommandKind::Resume
            | ActionCommandKind::Finish => Permission::ManageEncounter,
            ActionCommandKind::ResolveDecision
            | ActionCommandKind::RequestRoll
            | ActionCommandKind::SubmitRoll
            | ActionCommandKind::Move
            | ActionCommandKind::Dash
            | ActionCommandKind::Attack
            | ActionCommandKind::EndTurn
            | ActionCommandKind::SpendReaction => Permission::ControlParticipant,
            ActionCommandKind::ApplyRuling => Permission::ApplyRuling,
        }
    }

    /// Shared guard for movement read queries: the actor must be the active
    /// participant during an unencumbered active turn.
    fn movement_actor<'a>(
        state: &'a EncounterState,
        actor: &encounter_forge_domain::ParticipantId,
    ) -> Result<&'a encounter_forge_domain::EncounterParticipant, QueryReasonCode> {
        if !matches!(
            state.phase(),
            ScenePhase::Active {
                resolution: ResolutionState::AwaitCommand
            }
        ) {
            return Err(QueryReasonCode::InvalidPhase);
        }
        let Some(turn) = state.active_turn() else {
            return Err(QueryReasonCode::NotActiveParticipant);
        };
        if &turn.participant != actor {
            return Err(QueryReasonCode::NotActiveParticipant);
        }
        state
            .participant(actor)
            .ok_or(QueryReasonCode::NotActiveParticipant)
    }
}

impl<R, P, I> CombatCommandPort for CombatGateway<R, P, I>
where
    R: CombatRepository,
    P: ControllerPolicy,
    I: EventIdFactory,
{
    fn submit(&mut self, command: CommandEnvelope) -> Result<CommandOutcome, TransportError> {
        let record = self.load_command_context(&command)?;
        let current_revision = record.state.revision();
        let payload_hash = Self::payload_hash(&command)?;

        if let Some(receipt) = &record.receipt {
            if receipt.payload_hash == payload_hash {
                return Ok(receipt.outcome());
            }
            return Self::rejected(
                RejectionCode::CommandIdConflict,
                "command ID was already used with a different payload",
                &record.state,
            );
        }

        if command.expected_revision != current_revision {
            return Self::rejected(
                RejectionCode::RevisionConflict,
                "expected revision is stale; refresh the read model before retrying",
                &record.state,
            );
        }

        if self
            .policy
            .authorize(&command.source, required_permission(&command.payload))
            .is_err()
        {
            return Self::rejected(
                RejectionCode::Unauthorized,
                "controller does not have the required permission",
                &record.state,
            );
        }

        if let CombatCommand::SubmitRoll { submission } = &command.payload
            && let Some(request) = record
                .state
                .current_pending()
                .and_then(|pending| pending.roll_request.as_ref())
            && !self.roll_policy.allows(request, submission)
        {
            return Self::rejected(
                RejectionCode::RollPolicyDenied,
                "roll submission mode is not allowed by the configured roll policy",
                &record.state,
            );
        }

        let execution = match execute_with_dice(
            &record.state,
            &command,
            &mut self.event_ids,
            self.dice.as_mut(),
        ) {
            Ok(execution) => execution,
            Err(ExecuteError::Rejected(rejection)) => {
                return Self::rejected(rejection.code, rejection.details, &record.state);
            }
            Err(ExecuteError::EventId(_)) => {
                return Err(TransportError::new(
                    TransportErrorCode::EventIdGeneration,
                    "An event ID could not be generated.",
                ));
            }
            Err(ExecuteError::State(_)) => {
                return Err(TransportError::new(
                    TransportErrorCode::InvalidState,
                    "The command produced an invalid state transition.",
                ));
            }
        };

        let receipt = CommandReceipt {
            command_id: command.command_id.clone(),
            payload_hash,
            revision: execution.state.revision(),
            events: execution.events.clone(),
            pending: execution.state.pending().to_vec(),
        };
        let outcome = receipt.outcome();
        self.repository
            .commit(CommitBatch {
                expected_revision: current_revision,
                state: execution.state,
                events: execution.events,
                receipt,
            })
            .map_err(|_| TransportError::storage())?;
        Ok(outcome)
    }
}

impl<R, P, I> CombatReadPort for CombatGateway<R, P, I>
where
    R: CombatRepository,
    P: ControllerPolicy,
    I: EventIdFactory,
{
    fn snapshot(&self, encounter: &EncounterId) -> Result<CombatSnapshot, QueryError> {
        self.query_state(encounter)?
            .read_model()
            .map_err(|_| QueryError::InvalidState)
    }

    fn events(&self, encounter: &EncounterId) -> Result<Vec<CombatEvent>, QueryError> {
        self.events_after(encounter, EventSequence::ZERO)
    }

    fn events_after(
        &self,
        encounter: &EncounterId,
        after: EventSequence,
    ) -> Result<Vec<CombatEvent>, QueryError> {
        self.repository
            .load_events_after(encounter, after)
            .map_err(|_| QueryError::Storage)?
            .ok_or(QueryError::EncounterNotFound)
    }

    fn decision_context(
        &self,
        encounter: &EncounterId,
        id: &DecisionId,
    ) -> Result<DecisionContext, QueryError> {
        self.query_state(encounter)?
            .decision_context(id)
            .ok_or(QueryError::DecisionNotFound)
    }

    fn preview_attack(&self, command: &CommandEnvelope) -> Result<PendingResolution, QueryError> {
        let state = self.query_state(&command.encounter_id)?;
        Self::check_query_revision(&state, command.expected_revision)?;
        self.policy
            .authorize(&command.source, Permission::ControlParticipant)
            .map_err(|_| QueryError::Unauthorized)?;
        preview_attack(&state, command).map_err(|rejection| match rejection.code {
            RejectionCode::UnknownActor => QueryError::UnknownActor,
            _ => QueryError::InvalidState,
        })
    }

    fn legal_actions(&self, query: &ActionQuery) -> Result<ActionOptions, QueryError> {
        let state = self.query_state(&query.encounter_id)?;
        Self::check_query_revision(&state, query.expected_revision)?;
        let known = [
            Permission::ManageEncounter,
            Permission::ControlParticipant,
            Permission::ApplyRuling,
        ]
        .into_iter()
        .any(|permission| self.policy.authorize(&query.source, permission).is_ok());
        if !known {
            return Err(QueryError::Unauthorized);
        }
        let mut options = legal_actions(&state, query);
        options.actions.retain(|option| {
            self.policy
                .authorize(&query.source, Self::action_permission(option.command))
                .is_ok()
        });
        Ok(options)
    }

    fn reachable_cells(&self, query: &MovementQuery) -> Result<MovementOptions, QueryError> {
        let state = self.query_state(&query.encounter_id)?;
        Self::check_query_revision(&state, query.expected_revision)?;
        let state = &state;
        if state.participant(&query.actor).is_none() {
            return Err(QueryError::UnknownActor);
        }
        let Some(map) = state.map() else {
            return Ok(movement_options(
                state,
                ActionAvailability::Unavailable,
                vec![QueryReasonCode::MapNotSet],
                Vec::new(),
            ));
        };
        let participant = match Self::movement_actor(state, &query.actor) {
            Ok(participant) => participant,
            Err(reason) => {
                return Ok(movement_options(
                    state,
                    ActionAvailability::Unavailable,
                    vec![reason],
                    Vec::new(),
                ));
            }
        };
        let Some(start) = participant.position else {
            return Ok(movement_options(
                state,
                ActionAvailability::Unavailable,
                vec![QueryReasonCode::MovementBlocked],
                Vec::new(),
            ));
        };
        let Some(mover) = movement::mover_profile(state, &query.actor) else {
            return Err(QueryError::InvalidState);
        };
        let occupancy = movement::occupancy_for(state, &query.actor);
        let budget = participant.economy.movement_feet_remaining;
        let cells = spatial::reachable_cells(map, &occupancy, &mover, start, budget)
            .into_iter()
            .map(|(position, cost_feet)| ReachableCell {
                position,
                cost_feet,
            })
            .collect();
        Ok(movement_options(
            state,
            ActionAvailability::Available,
            Vec::new(),
            cells,
        ))
    }

    fn preview_move(&self, query: &MovementPreviewQuery) -> Result<MovementPreview, QueryError> {
        let state = self.query_state(&query.encounter_id)?;
        Self::check_query_revision(&state, query.expected_revision)?;
        let state = &state;
        let Some(participant) = state.participant(&query.actor) else {
            return Err(QueryError::UnknownActor);
        };
        let budget_feet = participant.economy.movement_feet_remaining;
        let preview = |status, reason_codes, steps, total_cost_feet| MovementPreview {
            revision: state.revision(),
            status,
            reason_codes,
            steps,
            total_cost_feet,
            budget_feet,
        };
        if state.map().is_none() {
            return Ok(preview(
                ActionAvailability::Unavailable,
                vec![QueryReasonCode::MapNotSet],
                Vec::new(),
                0,
            ));
        }
        if let Err(reason) = Self::movement_actor(state, &query.actor) {
            return Ok(preview(
                ActionAvailability::Unavailable,
                vec![reason],
                Vec::new(),
                0,
            ));
        }
        match movement::check_move(state, &query.actor, query.mode, &query.path) {
            Ok(legality) => Ok(preview(
                ActionAvailability::Available,
                Vec::new(),
                legality
                    .path
                    .steps
                    .iter()
                    .map(|step| MovementPreviewStep {
                        from: step.from,
                        to: step.to,
                        cost_feet: step.cost_ft,
                        difficult: step.difficult,
                    })
                    .collect(),
                legality.path.total_ft,
            )),
            Err(error) => {
                let (status, reason) = match error {
                    movement::MoveLegalityError::MapNotSet => {
                        (ActionAvailability::Unavailable, QueryReasonCode::MapNotSet)
                    }
                    movement::MoveLegalityError::UnsupportedMode => (
                        ActionAvailability::RequiresRuling,
                        QueryReasonCode::UnsupportedRule,
                    ),
                    movement::MoveLegalityError::ExceedsBudget { .. } => (
                        ActionAvailability::Unavailable,
                        QueryReasonCode::InsufficientMovement,
                    ),
                    movement::MoveLegalityError::UnknownParticipant
                    | movement::MoveLegalityError::MissingPosition
                    | movement::MoveLegalityError::PathTooLong
                    | movement::MoveLegalityError::InvalidMover
                    | movement::MoveLegalityError::Path(_) => (
                        ActionAvailability::Unavailable,
                        QueryReasonCode::MovementBlocked,
                    ),
                };
                Ok(preview(status, vec![reason], Vec::new(), 0))
            }
        }
    }

    fn estimate_cover(&self, query: &CoverQuery) -> Result<CoverEstimate, QueryError> {
        let state = self.query_state(&query.encounter_id)?;
        Self::check_query_revision(&state, query.expected_revision)?;
        let state = &state;
        let attacker = state
            .participant(&query.attacker)
            .ok_or(QueryError::UnknownActor)?;
        let target = state
            .participant(&query.target)
            .ok_or(QueryError::UnknownActor)?;
        let estimate = |status, reason_codes| CoverEstimate {
            revision: state.revision(),
            status,
            degree: None,
            reason_codes,
        };
        let Some(map) = state.map() else {
            return Ok(estimate(CoverStatus::Unknown, vec![CoverReason::NoMapData]));
        };
        let (Some(attacker_position), Some(target_position)) = (attacker.position, target.position)
        else {
            return Ok(estimate(
                CoverStatus::Unknown,
                vec![CoverReason::MissingPosition],
            ));
        };
        if map.grid.validate().is_err() {
            return Ok(estimate(CoverStatus::Unknown, vec![CoverReason::NoMapData]));
        }
        if !map.grid.contains_footprint(
            attacker_position,
            attacker.footprint.width_cells,
            attacker.footprint.height_cells,
        ) || !map.grid.contains_footprint(
            target_position,
            target.footprint.width_cells,
            target.footprint.height_cells,
        ) {
            return Ok(estimate(
                CoverStatus::Unknown,
                vec![CoverReason::MissingPosition],
            ));
        }
        let cell_size_ft = map.grid.cell_size_ft;
        let from = spatial::footprint_center(attacker_position, attacker.footprint, cell_size_ft);
        let to = spatial::footprint_center(target_position, target.footprint, cell_size_ft);
        match spatial::ray_obstruction(map, from, to) {
            Some(spatial::RayObstruction::InvalidInput) => Ok(estimate(
                CoverStatus::Unknown,
                vec![CoverReason::MissingPosition],
            )),
            Some(_) => Ok(estimate(
                CoverStatus::Unknown,
                vec![CoverReason::RayCrossesObstruction],
            )),
            None => Ok(estimate(CoverStatus::NoObstructionDetected, Vec::new())),
        }
    }

    fn valid_targets(&self, query: &TargetQuery) -> Result<TargetOptions, QueryError> {
        let state = self.query_state(&query.encounter_id)?;
        Self::check_query_revision(&state, query.expected_revision)?;
        if state.participant(&query.actor).is_none() {
            return Err(QueryError::UnknownActor);
        }
        Ok(weapon_targets(&state, &query.actor, &query.action)
            .unwrap_or_else(|| unsupported_targets(&state)))
    }
}
