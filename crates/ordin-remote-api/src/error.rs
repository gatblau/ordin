//! The Remote API's error type and the codes the registry gives this crate (RemoteApi.md *Error
//! Table*; prefixes `DESK_` and `RAPI_`, plus the `SVC_` codes it answers for the Service API).

use ordin_types::CodedError;

/// Every code the registry gives this crate.
pub const ALL_CODES: &[&str] = &[
    "DESK_ADDRESS_LOCKED",
    "DESK_CODE_EXPIRED",
    "DESK_CODE_INVALID",
    "DESK_KEY_STORED",
    "DESK_NAME_INVALID",
    "DESK_PAIRING_STOPPED",
    "DESK_TOO_MANY",
    "DESK_UNKNOWN",
    "RAPI_ADDRESS_NOT_PRIVATE",
    "RAPI_BIND_FAILED",
    "RAPI_DATASTORE",
    "RAPI_LISTENING_FORBIDDEN",
    "RAPI_PORT_INVALID",
    "RAPI_SECRET_STORE",
    "RAPI_TLS_MATERIAL_INVALID",
    "SVC_RATE_LIMITED",
    "SVC_RESUME_TOO_OLD",
    "SVC_UNAUTHENTICATED",
];

// spec: ordin-desktop/components/RemoteApi#RAPI_ADDRESS_NOT_PRIVATE
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RemoteApiError {
    #[error("listening address is not private")]
    AddressNotPrivate,
    #[error("port outside 1025-65535")]
    PortInvalid,
    #[error("the organisation profile forbids listening")]
    ListeningForbidden,
    #[error("secret store")]
    SecretStore,
    #[error("certificate or key unreadable")]
    TlsMaterialInvalid,
    #[error("cannot bind")]
    BindFailed,
    #[error("too many paired desktops")]
    TooManyDesktops,
    #[error("unknown pairing")]
    UnknownPairing,
    #[error("datastore")]
    Datastore,
}

impl CodedError for RemoteApiError {
    fn code(&self) -> &'static str {
        match self {
            RemoteApiError::AddressNotPrivate => "RAPI_ADDRESS_NOT_PRIVATE",
            RemoteApiError::PortInvalid => "RAPI_PORT_INVALID",
            RemoteApiError::ListeningForbidden => "RAPI_LISTENING_FORBIDDEN",
            RemoteApiError::SecretStore => "RAPI_SECRET_STORE",
            RemoteApiError::TlsMaterialInvalid => "RAPI_TLS_MATERIAL_INVALID",
            RemoteApiError::BindFailed => "RAPI_BIND_FAILED",
            RemoteApiError::TooManyDesktops => "DESK_TOO_MANY",
            RemoteApiError::UnknownPairing => "DESK_UNKNOWN",
            RemoteApiError::Datastore => "RAPI_DATASTORE",
        }
    }

    fn retryable(&self) -> bool {
        matches!(
            self,
            RemoteApiError::SecretStore | RemoteApiError::BindFailed | RemoteApiError::Datastore
        )
    }
}

impl From<sqlx::Error> for RemoteApiError {
    fn from(error: sqlx::Error) -> Self {
        // Never the statement or its values.
        tracing::warn!(
            target: "ordin::remote_api",
            kind = %error.as_database_error().and_then(|e| e.code()).unwrap_or_default(),
            "rapi.datastore_failed"
        );
        RemoteApiError::Datastore
    }
}
