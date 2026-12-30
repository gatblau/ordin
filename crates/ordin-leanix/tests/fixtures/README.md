# LeanIX fixtures

Replies recorded on 2026-12-18 by `tools/leanix-probe` against a live LeanIX
workspace, on the person's own browser sign-in, read requests only (plan 45
Phase 1). The probe scrubbed every reply on the person's machine. These files
keep each reply's **structure** (keys, nesting, value types, status codes)
exactly as received. Every name, title, description, id, email, count, version and setting is invented; only LeanIX's own vocabulary (types, enum values, error wording) is kept.

| File | Request | Status |
|---|---|---|
| `graphql-tenant-check.json` | `allFactSheets(first: 1) { totalCount }` | 200 |
| `graphql-all-fact-sheets.json` | `allFactSheets(first: 3)` with `totalCount pageInfo edges{node}` | 200 |
| `graphql-fact-sheets-filtered.json` | LeanixAdapter.md §4.3 `FactSheets`, `facetFilters` on `BusinessCapability`, `operator: "OR"` | 200 |
| `graphql-fact-sheet-with-parent.json` | LeanixAdapter.md Example `FactSheet`; `lifecycle` is `null` as received | 200 |
| `graphql-fact-sheet-missing.json` | `FactSheet` for an unknown id: `data.factSheet` null plus `errors` | 200 |
| `graphql-refused-update.json` | `updateFactSheet` with an unknown argument (rejected by validation, never executed): `errors` and no `data` key | 200 |
| `graphql-refused-create.json` | `createFactSheet` with a string `type` and an unknown argument: two validation errors, no `data` key | 200 |
| `graphql-check-only-update.json` | `updateFactSheet(..., validateOnly: true)` replacing one description, on an item at `rev` 5: answers as if applied, with the next `rev`; reading the item afterwards showed `rev` and description unchanged | 200 |
| `graphql-introspection-*.json` | One `__type` / `__schema` per request (LeanIX refuses several `__type` in one request) | 200 |
| `rest-data-model.json` | `GET /services/pathfinder/v1/models/dataModel`, cut to four Fact Sheet types and two relations | 200 |
| `rest-bookmarks-reporting.json` | `GET /services/pathfinder/v1/bookmarks?bookmarkType=REPORTING`, three of 42 | 200 |
| `rest-bookmark-one.json` | `GET /services/pathfinder/v1/bookmarks/{id}` | 200 |
| `rest-bookmark-missing.json` | `GET /services/pathfinder/v1/bookmarks/{unknown id}`; the message text is invented (63 chars received) | 404 |
| `rest-bookmark-post-malformed.json` | `POST /services/pathfinder/v1/bookmarks` with the body `{` | 500 |

Written by hand from LXA-BR-1 and LXA-BR-2, not recorded, with invented content:
`graphql-bulk-page.json` (`BulkPage`) and `graphql-bulk-relation.json` (`BulkRelation`).

Not recorded: a request without sign-in answers 401 with an empty body. No
token-exchange reply exists (the sign-in is a browser pass, not an API token).
No applied mutation reply exists; a check-only reply has the same shape (see above).
