//! The program's one error type and its exit statuses (OrdinServer.md *Exit statuses* and
//! *Error Table*).

/// Exit status of a named error: printed `error[<CODE>]: <message>`.
pub const EXIT_NAMED: u8 = 1;
/// Exit status of an unexpected failure that is no named error.
pub const EXIT_UNEXPECTED: u8 = 70;
/// Exit status of a second `SIGINT` during the stop (interrupted from the keyboard).
pub const EXIT_INTERRUPTED: u8 = 130;
/// Exit status of a second `SIGTERM` during the stop (128 + 15).
pub const EXIT_TERMINATED: u8 = 143;

pub const SERVER_ENV_INVALID: &str = "SERVER_ENV_INVALID";
pub const SERVER_DATA_ROOT_UNWRITABLE: &str = "SERVER_DATA_ROOT_UNWRITABLE";
pub const SERVER_ALREADY_RUNNING: &str = "SERVER_ALREADY_RUNNING";
pub const SERVER_NOT_SET_UP: &str = "SERVER_NOT_SET_UP";
pub const SERVER_PROFILE_MISMATCH: &str = "SERVER_PROFILE_MISMATCH";
pub const SERVER_START_FAILED: &str = "SERVER_START_FAILED";
pub const SERVER_NOT_RUNNING: &str = "SERVER_NOT_RUNNING";
pub const SERVER_HEALTH_TIMEOUT: &str = "SERVER_HEALTH_TIMEOUT";
pub const SERVER_CONTROL_REFUSED: &str = "SERVER_CONTROL_REFUSED";
#[cfg(feature = "team-profile")]
pub const SERVER_WATCHDOG_SEND_FAILED: &str = "SERVER_WATCHDOG_SEND_FAILED";
#[cfg(feature = "team-profile")]
pub const TSRV_DATABASE_NOT_SET: &str = "TSRV_DATABASE_NOT_SET";
#[cfg(feature = "team-profile")]
pub const SERVER_PROFILE_IMMUTABLE: &str = "SERVER_PROFILE_IMMUTABLE";
#[cfg(feature = "team-profile")]
pub const SERVER_LISTEN_ADDRESS_REFUSED: &str = "SERVER_LISTEN_ADDRESS_REFUSED";
#[cfg(feature = "team-profile")]
pub const SERVER_PORT_INVALID: &str = "SERVER_PORT_INVALID";
#[cfg(feature = "team-profile")]
pub const SERVER_LISTENING_FORBIDDEN: &str = "SERVER_LISTENING_FORBIDDEN";
#[cfg(feature = "team-profile")]
pub const SERVER_LISTENING_NOT_SET: &str = "SERVER_LISTENING_NOT_SET";
#[cfg(feature = "team-profile")]
pub const SERVER_PAIRING_NAME_AMBIGUOUS: &str = "SERVER_PAIRING_NAME_AMBIGUOUS";
pub const SERVER_SHUTDOWN_STEP_TIMEOUT: &str = "SERVER_SHUTDOWN_STEP_TIMEOUT";
/// A profile or function whose composition is not in this build: the Service API's code for a group
/// this build does not answer (ErrorHandling.md, ADR-114).
// spec: ordin-desktop/components/OrdinServer#SRV-WR-1
pub const SVC_NOT_IN_THIS_VERSION: &str = "SVC_NOT_IN_THIS_VERSION";

#[derive(Debug, thiserror::Error)]
#[error("{code}: {message}")]
pub struct ServerError {
    pub code: &'static str,
    pub message: String,
    pub exit: u8,
}

impl ServerError {
    /// A named error: exit 1, `error[<CODE>]: <message>`.
    pub fn named(code: &'static str, message: impl Into<String>) -> ServerError {
        ServerError {
            code,
            message: message.into(),
            exit: EXIT_NAMED,
        }
    }

    /// A failure that is no named error: exit 70.
    pub fn unexpected(message: impl Into<String>) -> ServerError {
        ServerError {
            code: "",
            message: message.into(),
            exit: EXIT_UNEXPECTED,
        }
    }

    pub fn not_set_up() -> ServerError {
        ServerError::named(SERVER_NOT_SET_UP, "Run ordin-server setup first.")
    }

    /// `SERVER_START_FAILED` naming the module and its own code.
    pub fn start_failed(module: &str, module_code: &str) -> ServerError {
        ServerError::named(
            SERVER_START_FAILED,
            format!("{module} could not start ({module_code})."),
        )
    }

    /// The profile is not in this build (SRV-WR-1).
    pub fn profile_not_built(profile: &str) -> ServerError {
        ServerError::named(
            SVC_NOT_IN_THIS_VERSION,
            format!("The {profile} profile is not in this build of ordin-server."),
        )
    }

    /// The team profile with no PostgreSQL database.
    // spec: ordin-desktop/components/TeamServer#TSRV_DATABASE_NOT_SET
    #[cfg(feature = "team-profile")]
    pub fn team_database_not_set() -> ServerError {
        ServerError::named(
            TSRV_DATABASE_NOT_SET,
            "The team's store isn't set up yet. Set ORDIN_TEAM_DATABASE_URL and start again.",
        )
    }

    /// The line printed on standard error.
    pub fn line(&self) -> String {
        if self.code.is_empty() {
            format!("error: {}", self.message)
        } else {
            format!("error[{}]: {}", self.code, self.message)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_error_prints_code_and_exits_1() {
        let e = ServerError::named(SERVER_NOT_SET_UP, "Run ordin-server setup first.");
        assert_eq!(e.exit, 1);
        assert_eq!(
            e.line(),
            "error[SERVER_NOT_SET_UP]: Run ordin-server setup first."
        );
    }

    #[test]
    fn unexpected_failure_exits_70_without_a_code() {
        let e = ServerError::unexpected("the runtime could not start");
        assert_eq!(e.exit, 70);
        assert_eq!(e.line(), "error: the runtime could not start");
    }

    #[test]
    fn start_failed_names_the_module_and_its_code() {
        let e = ServerError::start_failed("ordin-journal", "JRNL_UNAVAILABLE");
        assert_eq!(
            e.line(),
            "error[SERVER_START_FAILED]: ordin-journal could not start (JRNL_UNAVAILABLE)."
        );
    }

    #[test]
    fn second_signal_statuses() {
        assert_eq!(EXIT_INTERRUPTED, 130);
        assert_eq!(EXIT_TERMINATED, 143);
    }
}
