//! Why the register's own rules refuse a value, a filter or a report parameter.
//!
//! The codes belong to the Register Service (`RGS_`, ErrorHandling.md EH-RG-1). The Register Runtime
//! gives the same reason inside its own answer, so both read it from here.

/// One refusal; `at` names the field or parameter where the error table asks for it.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("{}", self.code())]
pub enum RegisterRefusal {
    FilterFieldUnknown { at: String },
    FilterOperator { at: String },
    UnknownType,
    UnknownField { at: String },
    FieldKind { at: String },
    RelationNotAllowed,
    CoreFieldValue { at: String },
    CoreFieldNotForType { at: String },
    DateRange,
    ReportParam { at: String },
    Validity,
    RelationCardinality,
    ParentNotAllowed,
    ParentLoop,
    NotFound,
    PlanningReference { at: String },
    PlanningOutcome { at: String },
    PlanningDuplicate,
    PlanningLimit,
    StageDate,
    StageLoop,
    TargetAgreed,
    // spec: ordin-desktop/cross-cutting/ErrorHandling#EH-RG-5
    PrincipleIncomplete { at: String },
    PrincipleAgreed { at: String },
    AssessmentNote,
    WaitsLoop,
}

impl RegisterRefusal {
    pub fn code(&self) -> &'static str {
        match self {
            RegisterRefusal::FilterFieldUnknown { .. } => "RGS_FILTER_FIELD_UNKNOWN",
            RegisterRefusal::FilterOperator { .. } => "RGS_FILTER_OPERATOR",
            RegisterRefusal::UnknownType => "RGS_UNKNOWN_TYPE",
            RegisterRefusal::UnknownField { .. } => "RGS_UNKNOWN_FIELD",
            RegisterRefusal::FieldKind { .. } => "RGS_FIELD_KIND",
            RegisterRefusal::RelationNotAllowed => "RGS_RELATION_NOT_ALLOWED",
            RegisterRefusal::CoreFieldValue { .. } => "RGS_CORE_FIELD_VALUE",
            RegisterRefusal::CoreFieldNotForType { .. } => "RGS_CORE_FIELD_NOT_FOR_TYPE",
            RegisterRefusal::DateRange => "RGS_DATE_RANGE",
            RegisterRefusal::ReportParam { .. } => "RGS_REPORT_PARAM",
            RegisterRefusal::Validity => "RGS_VALIDITY",
            RegisterRefusal::RelationCardinality => "RGS_RELATION_CARDINALITY",
            RegisterRefusal::ParentNotAllowed => "RGS_PARENT_NOT_ALLOWED",
            RegisterRefusal::ParentLoop => "RGS_PARENT_LOOP",
            RegisterRefusal::NotFound => "RGS_NOT_FOUND",
            RegisterRefusal::PlanningReference { .. } => "RGS_PLANNING_REFERENCE",
            RegisterRefusal::PlanningOutcome { .. } => "RGS_PLANNING_OUTCOME",
            RegisterRefusal::PlanningDuplicate => "RGS_PLANNING_DUPLICATE",
            RegisterRefusal::PlanningLimit => "RGS_PLANNING_LIMIT",
            RegisterRefusal::StageDate => "RGS_STAGE_DATE",
            RegisterRefusal::StageLoop => "RGS_STAGE_LOOP",
            RegisterRefusal::TargetAgreed => "RGS_TARGET_AGREED",
            RegisterRefusal::PrincipleIncomplete { .. } => "RGS_PRINCIPLE_INCOMPLETE",
            RegisterRefusal::PrincipleAgreed { .. } => "RGS_PRINCIPLE_AGREED",
            RegisterRefusal::AssessmentNote => "RGS_ASSESSMENT_NOTE",
            RegisterRefusal::WaitsLoop => "RGS_WAITS_LOOP",
        }
    }

    pub(crate) fn core_value(at: &str) -> RegisterRefusal {
        RegisterRefusal::CoreFieldValue { at: at.to_owned() }
    }
    pub(crate) fn not_for_type(at: &str) -> RegisterRefusal {
        RegisterRefusal::CoreFieldNotForType { at: at.to_owned() }
    }
    pub(crate) fn param(at: &str) -> RegisterRefusal {
        RegisterRefusal::ReportParam { at: at.to_owned() }
    }
}

impl From<super::RelationRefusal> for RegisterRefusal {
    fn from(refusal: super::RelationRefusal) -> Self {
        match refusal {
            super::RelationRefusal::NotAllowed => RegisterRefusal::RelationNotAllowed,
            super::RelationRefusal::Cardinality => RegisterRefusal::RelationCardinality,
        }
    }
}
