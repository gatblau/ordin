//! The Register Service's errors (RegisterService.md *Error Table*; ErrorHandling.md EH-RG-1).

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
    "RGS_STORE",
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
    ConflictsUnresolved {
        conflicts: Vec<ordin_types::RegisterItemId>,
    },
    #[error("resolve does not name every conflicting field")]
    ResolveIncomplete,
    #[error("no connected team")]
    NotConnected,
    #[error("role on the team is reader")]
    RoleRefused,
    #[error("the agent's level does not allow the action")]
    Permission,
    #[error("register store failed")]
    Store,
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
            RegisterError::Store => "RGS_STORE",
        }
    }

    /// The status of the error table.
    pub fn status(&self) -> u16 {
        match self {
            RegisterError::NotFound => 404,
            RegisterError::VersionStale
            | RegisterError::StateTransition
            | RegisterError::ConflictsUnresolved { .. }
            | RegisterError::NotConnected => 409,
            RegisterError::RoleRefused | RegisterError::Permission => 403,
            RegisterError::Store => 500,
            _ => 400,
        }
    }

    pub fn retryable(&self) -> bool {
        matches!(self, RegisterError::Store)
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
            | RegisterError::ReportParam { at } => Some(at),
            _ => None,
        }
    }

    pub(crate) fn core_value(at: &str) -> RegisterError {
        RegisterError::CoreFieldValue { at: at.to_owned() }
    }
    pub(crate) fn not_for_type(at: &str) -> RegisterError {
        RegisterError::CoreFieldNotForType { at: at.to_owned() }
    }
    pub(crate) fn param(at: &str) -> RegisterError {
        RegisterError::ReportParam { at: at.to_owned() }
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

impl ordin_types::CodedError for RegisterError {
    fn code(&self) -> &'static str {
        RegisterError::code(self)
    }
    fn retryable(&self) -> bool {
        RegisterError::retryable(self)
    }
}
