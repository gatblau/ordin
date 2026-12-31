//! The Register Service's errors (RegisterService.md *Error Table*; ErrorHandling.md EH-RG-1).

use ordin_server_connector::{ConnectorError, ServiceError};
use ordin_types::domain::register::RegisterRefusal;
use ordin_types::{CodedError, RegisterItemId};

/// Every `RGS_` code this crate returns, for the registry check (ErrorHandling.md *Internal Logic* 11).
pub const ALL_CODES: &[&str] = &[
    "RGS_FILTER_FIELD_UNKNOWN",
    "RGS_FILTER_OPERATOR",
    "RGS_UNKNOWN_TYPE",
    "RGS_UNKNOWN_FIELD",
    "RGS_FIELD_KIND",
    "RGS_RELATION_NOT_ALLOWED",
    "RGS_CORE_FIELD_VALUE",
    "RGS_CORE_FIELD_NOT_FOR_TYPE",
    "RGS_DATE_RANGE",
    "RGS_REPORT_PARAM",
    "RGS_VALIDITY",
    "RGS_RELATION_CARDINALITY",
    "RGS_PARENT_NOT_ALLOWED",
    "RGS_PARENT_LOOP",
    "RGS_NOT_FOUND",
    "RGS_VERSION_STALE",
    "RGS_STATE_TRANSITION",
    "RGS_CONFLICTS_UNRESOLVED",
    "RGS_RESOLVE_INCOMPLETE",
    "RGS_NOT_CONNECTED",
    "RGS_ROLE_REFUSED",
    "RGS_PERMISSION",
    "RGS_PLANNING_REFERENCE",
    "RGS_PLANNING_OUTCOME",
    "RGS_PLANNING_DUPLICATE",
    "RGS_PLANNING_LIMIT",
    "RGS_STAGE_DATE",
    "RGS_STAGE_LOOP",
    "RGS_TARGET_AGREED",
    "RGS_PERSON_ONLY",
    "RGS_SERVER_TOO_OLD",
    "RGS_STORE",
    "RGS_WAITS_LOOP",
    "RGS_IMPORT_UNREADABLE",
    "RGS_IMPORT_TOO_NEW",
    "RGS_IMPORT_STALE",
    "RGS_FIELD_IN_USE",
    "RGS_NO_REGISTER",
    "RGS_REGISTER_UNKNOWN",
    "RGS_REGISTER_NAME",
    "RGS_REGISTER_LIMIT",
    "RGS_OTHER_REGISTER",
    "RGS_TEAM_TAKEN",
    "RGS_PRINCIPLE_INCOMPLETE",
    "RGS_PRINCIPLE_AGREED",
    "RGS_ASSESSMENT_NOTE",
    "RGS_PRINCIPLE_EXCEPTION",
    // spec: ordin-desktop/cross-cutting/ErrorHandling#EH-RG-7
    "RGS_SHARED_ADDRESS",
    "RGS_SHARED_SIGN_IN",
    "RGS_SHARED_NO_ACCESS",
    "RGS_SHARED_READ_ONLY",
    "RGS_SHARED_UNREACHABLE",
    "RGS_SHARED_BUSY",
    "RGS_SHARED_REFUSED",
    "RGS_SHARED_UNKNOWN",
    "RGS_SHARED_TOO_NEW",
    "RGS_SHARED_UNREADABLE",
    "RGS_SHARED_GONE",
    "RGS_SHARED_TOO_LARGE",
    "RGS_SHARED_LEFT_OUT",
    "RGS_FOLDER_TAKEN",
    "RGS_FILE_UNREADABLE",
    "RGS_FILE_TOO_LARGE",
    "RGS_FILE_NAME",
];

/// One refusal or failure. `at` names the field or parameter where the error table asks for it.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum RegisterError {
    #[error("filter field unknown at {at}")]
    FilterFieldUnknown { at: String },
    #[error("filter operator does not fit at {at}")]
    FilterOperator { at: String },
    #[error("core type unknown")]
    UnknownType,
    #[error("extra field not declared: {at}")]
    UnknownField { at: String },
    #[error("extra value of the wrong kind: {at}")]
    FieldKind { at: String },
    #[error("relation kind not allowed")]
    RelationNotAllowed,
    #[error("core field value refused: {at}")]
    CoreFieldValue { at: String },
    #[error("core field not for this type: {at}")]
    CoreFieldNotForType { at: String },
    #[error("end before start")]
    DateRange,
    #[error("report parameter refused: {at}")]
    ReportParam { at: String },
    #[error("valid_to before valid_from")]
    Validity,
    #[error("relation breaks a cardinality rule")]
    RelationCardinality,
    #[error("parent not allowed")]
    ParentNotAllowed,
    #[error("parent chain loops")]
    ParentLoop,
    #[error("item not found")]
    NotFound,
    #[error("local base version stale")]
    VersionStale,
    #[error("draft-state transition not allowed")]
    StateTransition,
    #[error("selection holds conflicting items")]
    ConflictsUnresolved { conflicts: Vec<RegisterItemId> },
    #[error("resolve does not name every conflicting field")]
    ResolveIncomplete,
    #[error("no connected team")]
    NotConnected,
    #[error("role on the team is reader")]
    RoleRefused,
    #[error("the agent's level does not allow the action")]
    Permission,
    #[error("names an item it cannot: {at}")]
    PlanningReference { at: String },
    #[error("does not fit the outcome: {at}")]
    PlanningOutcome { at: String },
    #[error("already there")]
    PlanningDuplicate,
    #[error("limit reached")]
    PlanningLimit,
    #[error("stage not before its target")]
    StageDate,
    #[error("stages loop")]
    StageLoop,
    #[error("the target is agreed")]
    TargetAgreed,
    #[error("only a person does this")]
    PersonOnly,
    #[error("the team server is older than planning records")]
    ServerTooOld,
    #[error("initiatives wait for each other")]
    WaitsLoop,
    #[error("not a register file")]
    ImportUnreadable,
    #[error("register file of a newer version")]
    ImportTooNew,
    #[error("the register changed since the preview")]
    ImportStale,
    #[error("extra field in use")]
    FieldInUse,
    #[error("this workspace has no architecture register yet")]
    NoRegister,
    #[error("register unknown to the workspace")]
    RegisterUnknown,
    #[error("register name taken")]
    RegisterName,
    #[error("too many registers")]
    RegisterLimit,
    #[error("the register can only be changed from a workspace that uses it")]
    OtherRegister,
    #[error("the team has another register here")]
    TeamTaken,
    // spec: ordin-desktop/cross-cutting/ErrorHandling#EH-RG-5
    #[error("the principle cannot be agreed without {at}")]
    PrincipleIncomplete { at: String },
    #[error("the principle is agreed: {at}")]
    PrincipleAgreed { at: String },
    #[error("the assessment needs a note")]
    AssessmentNote,
    #[error("the principle takes no exception")]
    PrincipleException,
    // spec: ordin-desktop/cross-cutting/ErrorHandling#EH-RG-7
    #[error("not a folder of a repository that can be used")]
    SharedAddress,
    #[error("the host asks for a sign-in")]
    SharedSignIn,
    #[error("the repository cannot be opened")]
    SharedNoAccess,
    #[error("the repository can only be read")]
    SharedReadOnly,
    #[error("the host cannot be reached")]
    SharedUnreachable,
    #[error("others keep publishing")]
    SharedBusy,
    #[error("the host refuses changes made directly to the branch")]
    SharedRefused,
    #[error("it is not known whether the publish arrived")]
    SharedUnknown,
    #[error("the shared register is of a newer version")]
    SharedTooNew,
    #[error("the shared register cannot be read")]
    SharedUnreadable,
    #[error("the shared register is not there any more")]
    SharedGone,
    #[error("the shared register has too many items")]
    SharedTooLarge,
    /// With the name of the register that has the place.
    #[error("another register on this computer has the place")]
    FolderTaken { name: String },
    #[error("register store failed")]
    Store,
    /// The connector's, the team server's or the Approval Service's own code.
    #[error("{}", .0.code)]
    Server(Box<ServerRefusal>),
}

impl RegisterError {
    pub fn code(&self) -> &'static str {
        match self {
            RegisterError::FilterFieldUnknown { .. } => "RGS_FILTER_FIELD_UNKNOWN",
            RegisterError::FilterOperator { .. } => "RGS_FILTER_OPERATOR",
            RegisterError::UnknownType => "RGS_UNKNOWN_TYPE",
            RegisterError::UnknownField { .. } => "RGS_UNKNOWN_FIELD",
            RegisterError::FieldKind { .. } => "RGS_FIELD_KIND",
            RegisterError::RelationNotAllowed => "RGS_RELATION_NOT_ALLOWED",
            RegisterError::CoreFieldValue { .. } => "RGS_CORE_FIELD_VALUE",
            RegisterError::CoreFieldNotForType { .. } => "RGS_CORE_FIELD_NOT_FOR_TYPE",
            RegisterError::DateRange => "RGS_DATE_RANGE",
            RegisterError::ReportParam { .. } => "RGS_REPORT_PARAM",
            RegisterError::Validity => "RGS_VALIDITY",
            RegisterError::RelationCardinality => "RGS_RELATION_CARDINALITY",
            RegisterError::ParentNotAllowed => "RGS_PARENT_NOT_ALLOWED",
            RegisterError::ParentLoop => "RGS_PARENT_LOOP",
            RegisterError::NotFound => "RGS_NOT_FOUND",
            RegisterError::VersionStale => "RGS_VERSION_STALE",
            RegisterError::StateTransition => "RGS_STATE_TRANSITION",
            RegisterError::ConflictsUnresolved { .. } => "RGS_CONFLICTS_UNRESOLVED",
            RegisterError::ResolveIncomplete => "RGS_RESOLVE_INCOMPLETE",
            RegisterError::NotConnected => "RGS_NOT_CONNECTED",
            RegisterError::RoleRefused => "RGS_ROLE_REFUSED",
            RegisterError::Permission => "RGS_PERMISSION",
            RegisterError::PlanningReference { .. } => "RGS_PLANNING_REFERENCE",
            RegisterError::PlanningOutcome { .. } => "RGS_PLANNING_OUTCOME",
            RegisterError::PlanningDuplicate => "RGS_PLANNING_DUPLICATE",
            RegisterError::PlanningLimit => "RGS_PLANNING_LIMIT",
            RegisterError::StageDate => "RGS_STAGE_DATE",
            RegisterError::StageLoop => "RGS_STAGE_LOOP",
            RegisterError::TargetAgreed => "RGS_TARGET_AGREED",
            RegisterError::PersonOnly => "RGS_PERSON_ONLY",
            RegisterError::ServerTooOld => "RGS_SERVER_TOO_OLD",
            RegisterError::WaitsLoop => "RGS_WAITS_LOOP",
            RegisterError::ImportUnreadable => "RGS_IMPORT_UNREADABLE",
            RegisterError::ImportTooNew => "RGS_IMPORT_TOO_NEW",
            RegisterError::ImportStale => "RGS_IMPORT_STALE",
            RegisterError::FieldInUse => "RGS_FIELD_IN_USE",
            RegisterError::NoRegister => "RGS_NO_REGISTER",
            RegisterError::RegisterUnknown => "RGS_REGISTER_UNKNOWN",
            RegisterError::RegisterName => "RGS_REGISTER_NAME",
            RegisterError::RegisterLimit => "RGS_REGISTER_LIMIT",
            RegisterError::OtherRegister => "RGS_OTHER_REGISTER",
            RegisterError::TeamTaken => "RGS_TEAM_TAKEN",
            RegisterError::PrincipleIncomplete { .. } => "RGS_PRINCIPLE_INCOMPLETE",
            RegisterError::PrincipleAgreed { .. } => "RGS_PRINCIPLE_AGREED",
            RegisterError::AssessmentNote => "RGS_ASSESSMENT_NOTE",
            RegisterError::PrincipleException => "RGS_PRINCIPLE_EXCEPTION",
            RegisterError::SharedAddress => "RGS_SHARED_ADDRESS",
            RegisterError::SharedSignIn => "RGS_SHARED_SIGN_IN",
            RegisterError::SharedNoAccess => "RGS_SHARED_NO_ACCESS",
            RegisterError::SharedReadOnly => "RGS_SHARED_READ_ONLY",
            RegisterError::SharedUnreachable => "RGS_SHARED_UNREACHABLE",
            RegisterError::SharedBusy => "RGS_SHARED_BUSY",
            RegisterError::SharedRefused => "RGS_SHARED_REFUSED",
            RegisterError::SharedUnknown => "RGS_SHARED_UNKNOWN",
            RegisterError::SharedTooNew => "RGS_SHARED_TOO_NEW",
            RegisterError::SharedUnreadable => "RGS_SHARED_UNREADABLE",
            RegisterError::SharedGone => "RGS_SHARED_GONE",
            RegisterError::SharedTooLarge => "RGS_SHARED_TOO_LARGE",
            RegisterError::FolderTaken { .. } => "RGS_FOLDER_TAKEN",
            RegisterError::Store => "RGS_STORE",
            RegisterError::Server(refused) => refused.code,
        }
    }

    /// The status of the error table.
    pub fn status(&self) -> u16 {
        match self {
            RegisterError::NotFound
            | RegisterError::RegisterUnknown
            | RegisterError::SharedGone => 404,
            RegisterError::VersionStale
            | RegisterError::StateTransition
            | RegisterError::ConflictsUnresolved { .. }
            | RegisterError::NotConnected
            | RegisterError::PlanningDuplicate
            | RegisterError::PlanningLimit
            | RegisterError::TargetAgreed
            | RegisterError::ImportStale
            | RegisterError::FieldInUse
            | RegisterError::NoRegister
            | RegisterError::RegisterName
            | RegisterError::RegisterLimit
            | RegisterError::OtherRegister
            | RegisterError::TeamTaken
            | RegisterError::PrincipleAgreed { .. }
            | RegisterError::SharedBusy
            | RegisterError::SharedTooNew
            | RegisterError::FolderTaken { .. }
            | RegisterError::ServerTooOld => 409,
            RegisterError::RoleRefused
            | RegisterError::Permission
            | RegisterError::PersonOnly
            | RegisterError::SharedNoAccess
            | RegisterError::SharedReadOnly
            | RegisterError::SharedRefused => 403,
            RegisterError::SharedSignIn => 401,
            RegisterError::SharedTooLarge => 413,
            RegisterError::SharedUnreadable => 422,
            RegisterError::SharedUnreachable | RegisterError::SharedUnknown => 503,
            RegisterError::Store => 500,
            RegisterError::Server(refused) => ordin_types::error_registry::lookup(refused.code)
                .and_then(|entry| entry.http_status)
                .unwrap_or(502),
            _ => 400,
        }
    }

    pub fn retryable(&self) -> bool {
        match self {
            RegisterError::Store
            | RegisterError::SharedUnreachable
            | RegisterError::SharedBusy
            | RegisterError::SharedUnknown => true,
            RegisterError::Server(refused) => refused.retryable,
            _ => false,
        }
    }

    /// The field or parameter the error names, when it names one.
    pub fn at(&self) -> Option<&str> {
        match self {
            RegisterError::FilterFieldUnknown { at }
            | RegisterError::FilterOperator { at }
            | RegisterError::UnknownField { at }
            | RegisterError::FieldKind { at }
            | RegisterError::CoreFieldValue { at }
            | RegisterError::CoreFieldNotForType { at }
            | RegisterError::ReportParam { at }
            | RegisterError::PlanningReference { at }
            | RegisterError::PlanningOutcome { at }
            | RegisterError::PrincipleIncomplete { at }
            | RegisterError::PrincipleAgreed { at } => Some(at),
            RegisterError::AssessmentNote => Some("note"),
            RegisterError::PrincipleException => Some("principle"),
            _ => None,
        }
    }

    /// A code of another component that the register passes on.
    pub(crate) fn passed(code: &'static str, retryable: bool) -> RegisterError {
        RegisterError::Server(Box::new(ServerRefusal {
            code,
            retryable,
            conflicts: Vec::new(),
            items: Vec::new(),
        }))
    }

    /// A team server's refusal. A code this build does not know is an answer it cannot read.
    pub(crate) fn from_server(error: ServiceError) -> RegisterError {
        let Some(known) = ordin_types::error_registry::lookup(&error.code) else {
            return ConnectorError::BadAnswer.into();
        };
        RegisterError::Server(Box::new(ServerRefusal {
            code: known.code,
            retryable: known.retryable,
            conflicts: error.conflicts.map(|c| *c).unwrap_or_default(),
            items: error
                .items
                .map(|items| items.into_iter().map(|i| (i.id, i.reason)).collect())
                .unwrap_or_default(),
        }))
    }
}

/// What another component refused, with the items it named.
#[derive(Debug, Clone, PartialEq)]
pub struct ServerRefusal {
    /// A `CONN_`, `TSRV_`, `RRT_` or `APP_` code.
    pub code: &'static str,
    pub retryable: bool,
    /// `RRT_STALE_BASE`.
    pub conflicts: Vec<RegisterItemId>,
    /// `RRT_INVALID`, `RRT_RELATION_END_MISSING`: each item and the rule it breaks.
    pub items: Vec<(RegisterItemId, String)>,
}

impl From<ConnectorError> for RegisterError {
    fn from(error: ConnectorError) -> Self {
        RegisterError::passed(error.code(), error.retryable())
    }
}

impl From<RegisterRefusal> for RegisterError {
    fn from(refusal: RegisterRefusal) -> Self {
        match refusal {
            RegisterRefusal::FilterFieldUnknown { at } => RegisterError::FilterFieldUnknown { at },
            RegisterRefusal::FilterOperator { at } => RegisterError::FilterOperator { at },
            RegisterRefusal::UnknownType => RegisterError::UnknownType,
            RegisterRefusal::UnknownField { at } => RegisterError::UnknownField { at },
            RegisterRefusal::FieldKind { at } => RegisterError::FieldKind { at },
            RegisterRefusal::RelationNotAllowed => RegisterError::RelationNotAllowed,
            RegisterRefusal::CoreFieldValue { at } => RegisterError::CoreFieldValue { at },
            RegisterRefusal::CoreFieldNotForType { at } => {
                RegisterError::CoreFieldNotForType { at }
            }
            RegisterRefusal::DateRange => RegisterError::DateRange,
            RegisterRefusal::ReportParam { at } => RegisterError::ReportParam { at },
            RegisterRefusal::Validity => RegisterError::Validity,
            RegisterRefusal::RelationCardinality => RegisterError::RelationCardinality,
            RegisterRefusal::ParentNotAllowed => RegisterError::ParentNotAllowed,
            RegisterRefusal::ParentLoop => RegisterError::ParentLoop,
            RegisterRefusal::NotFound => RegisterError::NotFound,
            RegisterRefusal::PlanningReference { at } => RegisterError::PlanningReference { at },
            RegisterRefusal::PlanningOutcome { at } => RegisterError::PlanningOutcome { at },
            RegisterRefusal::PlanningDuplicate => RegisterError::PlanningDuplicate,
            RegisterRefusal::PlanningLimit => RegisterError::PlanningLimit,
            RegisterRefusal::StageDate => RegisterError::StageDate,
            RegisterRefusal::StageLoop => RegisterError::StageLoop,
            RegisterRefusal::TargetAgreed => RegisterError::TargetAgreed,
            RegisterRefusal::PrincipleIncomplete { at } => {
                RegisterError::PrincipleIncomplete { at }
            }
            RegisterRefusal::PrincipleAgreed { at } => RegisterError::PrincipleAgreed { at },
            RegisterRefusal::AssessmentNote => RegisterError::AssessmentNote,
            RegisterRefusal::WaitsLoop => RegisterError::WaitsLoop,
        }
    }
}

impl From<sqlx::Error> for RegisterError {
    fn from(error: sqlx::Error) -> Self {
        tracing::error!(target: "ordin::register", code = "RGS_STORE", error = %error, "register.store_failed");
        RegisterError::Store
    }
}

impl From<serde_json::Error> for RegisterError {
    fn from(error: serde_json::Error) -> Self {
        tracing::error!(target: "ordin::register", code = "RGS_STORE", error = %error, "register.body_unreadable");
        RegisterError::Store
    }
}

impl CodedError for RegisterError {
    fn code(&self) -> &'static str {
        RegisterError::code(self)
    }
    fn retryable(&self) -> bool {
        RegisterError::retryable(self)
    }
}
