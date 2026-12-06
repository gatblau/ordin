//! OH-OUT-3: `delegate`'s `kind`, still accepted so running sessions keep working, and ignored
//! (OH-SUB-8). Where a task's files go is OH-SUB-1 to OH-SUB-5 (`crate::subject`).

/// OH-OUT-3: the eight kinds, in the order the `delegate` enum lists them.
pub(crate) const OUTPUT_KINDS: [&str; 8] = [
    "designs",
    "specs",
    "plans",
    "reports",
    "summaries",
    "minutes",
    "drafts",
    "other",
];

/// OH-OUT-3: the refusal of a `kind` outside the eight.
pub(crate) const KIND_INVALID: &str =
    "kind must be one of designs, specs, plans, reports, summaries, minutes, drafts, other.";

/// The schema of `delegate`'s `kind`: one of the eight (OH-OUT-3).
// spec: ordin-desktop/components/OrdinHost#OH-OUT-3
// spec: ordin-desktop/components/OrdinHost#OH-SUB-8
pub(crate) fn kind_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({ "type": "string", "enum": OUTPUT_KINDS })
}
