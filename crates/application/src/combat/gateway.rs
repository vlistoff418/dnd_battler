use encounter_forge_combat_engine::{
    CombatCommand, CombatSnapshot, CommandEnvelope, CommandOutcome, DecisionContext, DiceProvider,
    EncounterState, EventIdFactory, ExecuteError, NoAutoDice, RejectionCode, execute_with_dice,
};
use encounter_forge_domain::{DecisionId, EncounterId};
use sha2::{Digest, Sha256};

use super::dice_policy::RollPolicy;
use super::policy::required_permission;
use super::query::{legal_actions, unsupported_movement, unsupported_targets};
use super::{
    ActionCommandKind, ActionOptions, ActionQuery, CombatCommandPort, CombatReadPort,
    CombatRepository, CommandReceipt, CommitBatch, ControllerPolicy, MovementOptions,
    MovementQuery, Permission, QueryError, TargetOptions, TargetQuery, TransportError,
    TransportErrorCode,
};

/// One synchronous authoritative writer per repository/scene. Infrastructure
/// errors are separated from ordinary command rejection.
pub struct CombatGateway<R, P, I> {
    repository: R,
    policy: P,
    event_ids: I,
    dice: Box<dyn DiceProvider>,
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
        D: DiceProvider + 'static,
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

    fn load_record(
        &self,
        encounter: &EncounterId,
    ) -> Result<super::EncounterRecord, TransportError> {
        self.repository
            .load(encounter)
            .map_err(|_| TransportError::storage())?
            .ok_or_else(|| {
                TransportError::new(
                    TransportErrorCode::EncounterNotFound,
                    "The encounter was not found.",
                )
            })
    }

    fn query_record(&self, encounter: &EncounterId) -> Result<super::EncounterRecord, QueryError> {
        self.repository
            .load(encounter)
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
            | ActionCommandKind::EndTurn
            | ActionCommandKind::SpendReaction => Permission::ControlParticipant,
            ActionCommandKind::ApplyRuling => Permission::ApplyRuling,
        }
    }
}

impl<R, P, I> CombatCommandPort for CombatGateway<R, P, I>
where
    R: CombatRepository,
    P: ControllerPolicy,
    I: EventIdFactory,
{
    fn submit(&mut self, command: CommandEnvelope) -> Result<CommandOutcome, TransportError> {
        let record = self.load_record(&command.encounter_id)?;
        let current_revision = record.state.revision();
        let payload_hash = Self::payload_hash(&command)?;

        if let Some(receipt) = record.receipts.get(&command.command_id) {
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
        self.query_record(encounter)?
            .state
            .read_model()
            .map_err(|_| QueryError::InvalidState)
    }

    fn decision_context(
        &self,
        encounter: &EncounterId,
        id: &DecisionId,
    ) -> Result<DecisionContext, QueryError> {
        let record = self.query_record(encounter)?;
        record
            .state
            .decision_context(id)
            .ok_or(QueryError::DecisionNotFound)
    }

    fn legal_actions(&self, query: &ActionQuery) -> Result<ActionOptions, QueryError> {
        let record = self.query_record(&query.encounter_id)?;
        Self::check_query_revision(&record.state, query.expected_revision)?;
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
        let mut options = legal_actions(&record.state, query);
        options.actions.retain(|option| {
            self.policy
                .authorize(&query.source, Self::action_permission(option.command))
                .is_ok()
        });
        Ok(options)
    }

    fn reachable_cells(&self, query: &MovementQuery) -> Result<MovementOptions, QueryError> {
        let record = self.query_record(&query.encounter_id)?;
        Self::check_query_revision(&record.state, query.expected_revision)?;
        if record.state.participant(&query.actor).is_none() {
            return Err(QueryError::UnknownActor);
        }
        Ok(unsupported_movement(&record.state))
    }

    fn valid_targets(&self, query: &TargetQuery) -> Result<TargetOptions, QueryError> {
        let record = self.query_record(&query.encounter_id)?;
        Self::check_query_revision(&record.state, query.expected_revision)?;
        if record.state.participant(&query.actor).is_none() {
            return Err(QueryError::UnknownActor);
        }
        Ok(unsupported_targets(&record.state))
    }
}
