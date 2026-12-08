# Phase 3 — Component Specifications (`shell-guest`)

> **Status:** Draft
> **derivedFromHld:** ADR-043, ADR-044, ADR-018, ADR-041

A delta onto `docs/spec/sandbox-host/phase-3-components.md`. New guest components G0–G4 are specified in full; daemon components state only their change.

## Contents
- [G0 Guest entry](#g0-guest-entry)
- [G1 Shell interpreter](#g1-shell-interpreter)
- [G2 Toolbox — text, file and archive commands](#g2-toolbox--text-file-and-archive-commands)
- [G3 Toolbox — local git](#g3-toolbox--local-git)
- [G4 Toolbox — curl over the broker](#g4-toolbox--curl-over-the-broker)
- [C1 Config (delta)](#c1-config-delta)
- [C11 IdentityBroker and C3 audit (delta)](#c11-identitybroker-and-c3-audit-delta)
- [C12 SandboxRuntime (delta)](#c12-sandboxruntime-delta)
- [C13 SandboxController (delta)](#c13-sandboxcontroller-delta)
- [C16 MCP front door (delta)](#c16-mcp-front-door-delta)
- [BLD Build and supply chain](#bld-build-and-supply-chain)

---

### G0 Guest entry
**Files:** `shell-guest/src/main.rs`, `shell-guest/src/lib.rs` | **Crate:** `shsandbox-guest` (no dependencies)

- **SG-G0-1** The guest reads all of stdin. The first line must start with `#!shsandbox-header ` and carry the JSON of SG-AS-8; otherwise the guest writes `shsandbox: missing or malformed header` to stderr and exits 70.
- **SG-G0-2** The rest of stdin is the script. The interpreter starts with working directory `/work`, runs the script, flushes stdout and stderr, and exits with the script's status.
- **SG-G0-3** The broker import is declared exactly as the Python guest declares it (`env.broker_call`, nine `i32` parameters, `i32` result). On a native (non-wasm) build, used only by the crate's unit tests, the import is replaced by a stub returning `-1`.

### G1 Shell interpreter
**Files:** `shell-guest/src/{lex,parse,ast,expand,exec,builtins,pattern,regex}.rs`

#### Supported language (SG-G1-1)
- Simple commands with assignments (`A=1 B=2 cmd`), words, single quotes, double quotes, backslash escapes, `$'…'` ANSI-C quotes, comments.
- Lists: `;`, newline, `&&`, `||`, `!` negation, pipelines `|`.
- Redirections on any command: `>`, `>>`, `<`, `2>`, `2>>`, `>&2`, `2>&1`, `1>&2`, `&>`, `&>>`, `n>file`/`n<file` for n in 0–2, here-documents `<<WORD` / `<<-WORD` / `<<'WORD'` (quoted: no expansion), here-strings `<<<word`. `/dev/null` is accepted as a sink and as an empty source.
- Compound commands: `if/elif/else/fi`, `while`, `until`, `for name in words; do … done`, `for name; do … done` (positional parameters), `case word in pattern|pattern) … ;; esac`, brace groups `{ …; }`, subshells `( … )` (a copy of variables, functions and working directory; changes do not leak out), `[[ … ]]`.
- Functions: `name() { … }`, `function name { … }`, `function name() { … }`; positional parameters inside; `local`; `return [n]`.
- Expansions: `$name`, `${name}`, `$1`–`$9`, `${10}`…, `$#`, `$@`, `$*`, `"$@"` (one word per parameter), `$?`, `$$` (always `1`), `$0` (`sh`), `${name:-w}`, `${name-w}`, `${name:=w}`, `${name=w}`, `${name:+w}`, `${name+w}`, `${name:?w}`, `${#name}`, `${name#p}`, `${name##p}`, `${name%p}`, `${name%%p}`, `${name/p/r}`, `${name//p/r}`, `${name:offset}`, `${name:offset:length}`, `${name^^}`, `${name,,}`, command substitution `$(…)` and `` `…` ``, arithmetic `$((…))` (64-bit signed: `+ - * / % ** << >> & | ^ ~ ! < <= > >= == != && || ?: = += -= *= /= %= ++ --`, parentheses, variables by name), tilde `~` (`/work`), field splitting on `IFS`, pathname expansion `*`, `?`, `[…]`, `[!…]` within the working folder (no match → the word stays as written).
- Builtins: `:`, `true`, `false`, `echo` (`-n`, `-e`, `-E`), `printf` (`%s %d %i %u %x %X %o %c %f %e %g %b %%`, width, precision, `-`, `0`, reuse of the format for extra arguments), `cd`, `pwd`, `export`, `unset` (`-v`, `-f`), `set` (`-e`, `-u`, `-x`, `-o pipefail`, `+e`…, `--` to set positional parameters), `shift`, `read` (`-r`, `-p`, `-a` refused), `test` / `[` (`-e -f -d -s -r -w -x -n -z = == != -eq -ne -lt -le -gt -ge ! -a -o ( )`), `local`, `return`, `exit`, `break [n]`, `continue [n]`, `eval`, `source` / `.` (a file under `/work`), `type`, `command` (`-v`), `readonly`, `let`, `declare` / `typeset` (with `-x`, `-r`, `-i`; `-a`/`-A` refused).
- `set -e` follows POSIX exemptions (conditions of `if`/`while`/`until`, operands of `&&`/`||` other than the last, negated pipelines). `set -o pipefail` makes a pipeline's status the last non-zero stage status.
- Each stage of a pipeline runs to completion before the next starts (SG-AS-4).

#### Unsupported features (SG-G1-2)
Each of these ends the run with SG-ERR-1, naming the feature in the text after `unsupported feature: `:
`background jobs (&)`, `arrays`, `process substitution`, `coproc`, `trap`, `exec`, `select`, `arithmetic for loop`, `wait`, `job control`, `extended globbing`, `brace expansion`, `read -a`, `declare -a`, `declare -A`, `redirection to file descriptor N` (N > 2), `here-document without terminator`, `function keyword in subshell`, and any `[[ … ]]` operator not listed in SG-G1-1. The interpreter detects syntax-level features while parsing, so no part of the script runs (exit 2); runtime-only features (`exec`, `trap`, `wait`, `read -a`, `declare -a/-A`, brace expansion inside a word) are detected when reached.

#### Error table (G1)
| ID | Condition | Exit | stderr |
|---|---|---|---|
| SG-ERR-1 | A feature of SG-G1-2 | 2 | `sh: unsupported feature: <feature>` |
| SG-ERR-2 | Syntax error | 2 | `sh: syntax error: <what> (line <n>)` |
| SG-ERR-3 | Command not found (no builtin, function or toolbox command; includes every native program name) | 127 | `sh: <name>: command not found` |
| SG-ERR-4 | More than 200 nested function / `eval` / `source` levels | 2 | `sh: maximum nesting depth exceeded` |
| SG-ERR-5 | `set -u` and an unset variable expanded | 1 (ends the script) | `sh: <name>: unbound variable` |
| SG-ERR-6 | Redirection target cannot be opened | 1 (command not run) | `sh: <path>: <reason>` |
| SG-ERR-7 | Division by zero in arithmetic | 1 | `sh: division by zero` |

#### Acceptance (G1)
```gherkin
Scenario: pipes, variables, loops, functions and command substitution
  Given the script
    """
    greet() { echo "hello $1"; }
    for n in a b c; do greet "$n"; done | sort -r | head -n 2
    count=$(printf '%s\n' x y z | wc -l)
    echo "count=$count"
    """
  Then stdout is "hello c\nhello b\ncount=3\n" and the exit code is 0

Scenario: unsupported feature names itself
  Given the script "sleep 1 &"
  Then the exit code is 2 and stderr contains "unsupported feature: background jobs (&)"

Scenario: native programs cannot start
  Given the script "python3 -c 1"
  Then the exit code is 127 and stderr is "sh: python3: command not found\n"

Scenario: the folder is the only filesystem
  Given a run with files and the script "cat /etc/hosts; cat /work/../etc/hosts; ls /"
  Then each command fails and no host file outside the folder is read
```

### G2 Toolbox — text, file and archive commands
**Files:** `shell-guest/src/tools/{text,files,sed,awk,archive,deflate}.rs`

- **SG-G2-1 Command list.** `cat`, `head`, `tail`, `grep`, `egrep`, `fgrep`, `sed`, `sort`, `uniq`, `cut`, `tr`, `wc`, `awk`, `tar`, `gzip`, `gunzip`, `zcat`, `zip`, `unzip`, `ls`, `mkdir`, `rm`, `rmdir`, `cp`, `mv`, `touch`, `find`, `basename`, `dirname`, `realpath`, `seq`, `tee`, `xargs`, `rev`, `nl`, `paste`, `base64`, `sleep`, `env`, `printenv`, `yes`, `stat` (`-c %s %n %F`), `diff` (unified output only), `git` (G3), `curl` (G4). No other name.
- **SG-G2-2 Options.** Each command supports the options below; any other option is SG-ERR-8.
  - `cat` (`-n`); `head`/`tail` (`-n N`, `-N`, `-c N`, `tail -n +N`); `grep` (`-i -v -c -l -L -n -h -H -o -q -s -r -R -w -x -E -F -G -e PAT -f FILE -A N -B N -C N --include=GLOB`); `sed` (`-n -e -f -E -r -i`; commands `s///` with flags `g p N i I`, `d p q Q n N a i c y = { } !`, addresses `N`, `$`, `/re/`, `N,M`, `addr,+N`); `sort` (`-r -n -u -f -k N[,M] -t C -s`); `uniq` (`-c -d -u -i`); `cut` (`-d -f -c -b -s --complement`); `tr` (`-d -s -c`, ranges, classes `[:alpha:] [:digit:] [:alnum:] [:upper:] [:lower:] [:space:] [:punct:]`); `wc` (`-l -w -c -m`); `awk` (`-F FS`, `-v var=val`, `-f FILE`; patterns, `BEGIN`/`END`, ranges, regex matches, fields, `NR NF FNR FS OFS ORS RS FILENAME`, user functions, associative arrays, `if/while/do/for/for-in/break/continue/next/exit/delete/getline var <file`, `print`/`printf` with `>`/`>>` to files under `/work`, built-ins `length substr index split sub gsub match sprintf tolower toupper int sqrt exp log sin cos atan2 rand srand system` — `system` is refused with SG-ERR-1);
  - `tar` (`-c -x -t -f -z -v -C DIR`, ustar format, regular files and directories only); `gzip`/`gunzip`/`zcat` (`-c -d -k -f -1`…`-9`); `zip` (`-r -q -j`, deflate or stored entries); `unzip` (`-o -q -l -d DIR`, stored and deflate entries);
  - `ls` (`-l -a -1 -R`); `mkdir` (`-p`); `rm` (`-r -f`); `cp` (`-r`); `mv`; `touch`; `find` (paths, `-name -iname -type f|d -maxdepth -mindepth -path`, `-print`); `seq` (`FIRST [INC] LAST`, `-s`, `-w`); `tee` (`-a`); `xargs` (`-n N`, `-I STR`, `-0`; runs a builtin, function or toolbox command, never a native program); `nl`; `paste` (`-d -s`); `base64` (`-d -w N`); `sleep` (seconds, fractional); `stat`; `diff` (`-u`, `-q`).
- **SG-G2-3 Paths.** A relative path is resolved against the working directory; every path is normalised lexically (`.`/`..` removed) before use. The only directory the guest can open is `/work` (ADR-041); any other path fails with the WASI error, reported as `<cmd>: <path>: No such file or directory` or `Permission denied`. Symbolic links are never created.
- **SG-G2-4 Archive safety.** `tar -x` and `unzip` refuse an entry whose name is absolute or contains a `..` segment (SG-ERR-9) and refuse link entries; `gunzip` and `unzip` stop at the ADR-041 folder bound by way of the folder watcher (no separate decompression limit).
- **SG-G2-5 Regular expressions.** `grep -G`, `sed` (default) use POSIX basic syntax; `grep -E`, `sed -E`, `awk`, `[[ =~ ]]` use extended syntax. Supported: literals, `.`, `[…]`/`[^…]` with ranges and the classes of `tr`, `*`, `+`, `?`, `{m,n}`, `|`, groups, back-references `\1`–`\9` (basic and in replacements), `^`, `$`, `\b`, `\w`, `\s`, `\d`. Matching takes the leftmost start; at that start the first match found by greedy backtracking is used (this equals POSIX leftmost-longest except for ambiguous alternations). Each start position has a bound of 1,000,000 steps; exceeding it is SG-ERR-10.

| ID | Condition | Exit | stderr |
|---|---|---|---|
| SG-ERR-8 | Unknown option | 2 | `<cmd>: unsupported option <opt>` |
| SG-ERR-9 | Archive entry escapes the destination or is a link | 2 | `<cmd>: refusing entry <name>` |
| SG-ERR-10 | Regular expression too complex | 2 | `<cmd>: regular expression too complex` |
| SG-ERR-11 | Malformed regular expression | 2 | `<cmd>: invalid regular expression: <pattern>` |
| SG-ERR-12 | File missing | 1 (grep, find, diff: 2) | `<cmd>: <path>: No such file or directory` |

```gherkin
Scenario: text chores over /work
  Given input files "a.csv" = "n,v\nx,3\ny,1\nx,2\n"
  And the script "tail -n +2 a.csv | cut -d, -f1 | sort | uniq -c | awk '{print $2\"=\"$1}' > out.txt"
  Then the change record lists "out.txt" added with content "x=2\ny=1\n"

Scenario: archives round-trip
  Given input files "d/one.txt" and "d/two.txt"
  And the script "tar -czf d.tgz d && rm -r d && tar -xzf d.tgz && zip -qr d.zip d && unzip -l d.zip"
  Then the exit code is 0 and "d.tgz", "d.zip" are added and "d/one.txt" is unchanged

Scenario: an archive cannot write outside the folder
  Given an input "evil.tar" holding the entry "../escape.txt"
  And the script "tar -xf evil.tar"
  Then the exit code is 2 and stderr contains "refusing entry ../escape.txt"
```

### G3 Toolbox — local git
**Files:** `shell-guest/src/tools/git.rs`, `shell-guest/src/sha1.rs`, `shell-guest/src/tools/deflate.rs`

- **SG-G3-1** Subcommands of SG-AS-6 with these options: `init [-b name] [dir]`; `add <paths…>|-A|.`; `rm [--cached] [-r] <paths>`; `commit -m msg [-a] [--allow-empty]`; `status [--short|-s] [--porcelain]`; `log [--oneline] [-n N|-N] [--format=%H|%h|%s|%an|%ae|%ad]` (the `--format` letters may be combined with text); `diff [--cached|--staged] [--stat] [--name-only] [<commit>] [-- <paths>]`; `show [<commit>] [--stat] [--name-only]`; `rev-parse [--short] <rev>` (`HEAD`, a branch, a full or abbreviated id ≥ 4 hex, `rev~N`, `rev^`); `branch [name]`; `checkout <branch>|-b <name>|-- <paths>`; `cat-file (-t|-s|-p) <object>`; `hash-object [-w] <file>`; `config user.name|user.email [value]`; `--version`; global options `-C <dir>` and `-c user.name=…`/`-c user.email=…`.
- **SG-G3-2** Repository discovery walks up from the working directory to `/work`; outside a repository → `fatal: not a git repository` exit 128.
- **SG-G3-3** Objects: loose objects (zlib) read and written; pack files (`objects/pack/*.idx` version 2 and `*.pack` version 2) read, including `OFS_DELTA` and `REF_DELTA`. Index version 2 read and written (no extensions written; read extensions skipped). Refs: loose refs and `packed-refs` read; loose refs written.
- **SG-G3-4** Commit author and committer: `user.name`/`user.email` from the repository `config`, else `sandbox <sandbox@localhost>`; time from the WASI real-time clock when available, else 0, zone `+0000`.
- **SG-G3-5** No network: SG-AS-6's remote subcommands exit 128 with `fatal: remote operations are not available in the sandbox`. Any other unknown subcommand exits 1 with `git: '<sub>' is not a git command available in the sandbox`.

```gherkin
Scenario: a local commit and its log
  Given a run with files "a.txt"
  And the script "git init -q && git add a.txt && git commit -qm first && git log --oneline | wc -l && git status --porcelain"
  Then stdout is "1\n"

Scenario: git cannot reach a remote
  Given the script "git clone https://example.com/x.git"
  Then the exit code is 128 and stderr contains "remote operations are not available in the sandbox"

Scenario: an existing repository with pack files is readable
  Given input files copied from a repository whose objects are packed
  When the script runs "git log --oneline -n 1"
  Then the newest commit subject is printed
```

### G4 Toolbox — curl over the broker
**File:** `shell-guest/src/tools/curl.rs` | Built last (sub-phase 9f); separable.

- **SG-G4-1** `curl [options] URL`. Options: `-X/--request VERB`, `-H/--header 'Name: value'`, `-d/--data`, `--data-raw`, `--data-binary` (`@file` reads a file under `/work`), `--json` (sets `Content-Type`/`Accept` to `application/json` — the content-type part is dropped by the header allowlist, SG-G4-3), `-o/--output FILE`, `-s/--silent`, `-S/--show-error`, `-f/--fail`, `-i/--include` (prints `HTTP <status>` and `Content-Type` before the body), `-w/--write-out` with `%{http_code}` and `%{content_type}`, `-G/--get` with `-d` turning data into the query, `-L` (accepted, never followed — ADR-007), `-k` (refused: SG-ERR-1). Others: SG-ERR-8.
- **SG-G4-2** Capability selection: the URL must be `https://<host>[:443]/<path>` (or `http://127.0.0.1…` only when a granted capability's host is `127.0.0.1`); `<host>` must equal the `host` of exactly one granted REST capability from the header line (SG-AS-8). No match → exit 6 and `curl: (6) host <host> is not a capability granted to this run`. The request then goes through tag 2 with `api` = that capability's name. Verb defaults to `GET`, or `POST` when data is given.
- **SG-G4-3** Request envelope (tag 2 `b`): `{"path": "<path>", "query": [["name","value"],…], "headers": [["Accept","…"],…], "bodyBase64": "…"}` (query pairs percent-decoded by the guest). The guest keeps only `Accept`, `If-Match`, `Prefer` (case-insensitive) and drops every other header, including `Authorization`. The broker re-checks host, canonical path, method, sizes and budgets (SR-6, SR-22); the guest's mapping is a convenience, not a control.
- **SG-G4-4** Response envelope (tag 2 result): `{"untrusted": true, "status": n, "contentType": "…", "truncated": bool, "bodyBase64": "…"}`. curl writes the body to stdout or `-o` file; it exports `CURL_UNTRUSTED=1` and `CURL_CONTENT_TYPE` to the script's variables after each call (the "exact surface" ADR-044 leaves to `/spec`). `-f` with status ≥ 400 → exit 22, no body written.
- **SG-G4-5** A broker refusal (`-1` from the import) → exit 7 and `curl: (7) the broker refused the call (see stderr from the host)`; the host already appends the broker error code to stderr. `dryRun` never reaches the guest (C13 returns the plan before execution), so a dry run plans calls from `requestedCapabilities` as today.

```gherkin
Scenario: curl reaches a granted capability through the broker
  Given a run granted capability "tickets" with host "api.example.com"
  And the script "curl -s https://api.example.com/v1/items"
  Then the broker receives a GET for "/v1/items" with the run's capability handle
  And stdout is the sanitised body

Scenario: curl refuses a host that is not granted
  Given the script "curl -s https://evil.example.net/"
  Then the exit code is 6 and the broker receives no call

Scenario: Authorization never leaves the guest
  Given the script "curl -H 'Authorization: Bearer x' -H 'Accept: text/plain' https://api.example.com/v1"
  Then the request envelope's headers are exactly [["Accept","text/plain"]]
```

---

### C1 Config (delta)
- **SG-C1-1** New field `pub shell_guest_artifact_digest: Option<String>` read with `opt(get, "PYS_SHELL_GUEST_ARTIFACT_DIGEST")`; when present it must be 64 lowercase-hex characters after trimming and lowering, else `CFG_INVALID` naming the variable.

### C11 IdentityBroker and C3 audit (delta)
- **SG-C11-1** `CapabilityMinter` (controller.rs) gains `fn mint_caps_for(&self, principal, run_id, client_label, guest: GuestKind, caps) -> Vec<CapabilityHandle>` with a default body that calls `mint_caps` (so existing implementors compile unchanged and are audited as `python`). `IdentityBroker::mint_caps_for` stores `guest` in the handle's table entry; `IdentityBroker::mint_caps` calls it with `GuestKind::Python`.
- **SG-C11-2** Every `AuditEntry` the broker records carries the entry's `guest_kind`.
- **SG-C11-3** (9f) `BrokerCall` gains `fn call_enveloped_boxed(&self, cap_id, verb, path, params: &Params, headers: &Params, body: &[u8]) -> … Result<UntrustedResponse, BrokerError>` with a default body that calls `call_boxed` ignoring `headers` (existing implementors compile unchanged). `IdentityBroker` implements it through `call_with_headers`, setting the allowlisted headers (`Accept`, `If-Match`, `Prefer`; others dropped again here, defence in depth) before the credential, so a credential header always wins. The OBO exchange path has no header field in its contract; headers are not forwarded there.

| Condition | Code |
|---|---|
| Handle unknown / expired | unchanged (`CAP_UNKNOWN` / `CAP_EXPIRED`) |
| Header not in the allowlist | dropped silently (not an error) |

### C12 SandboxRuntime (delta)
- **SG-C12-1** `SandboxRuntime` is guest-agnostic: one instance per guest artefact, each built with `SandboxRuntime::new(digest, bytes, broker)` (digest check before compile, unchanged).
- **SG-C12-2** (9f) Tag `2` in `env.broker_call`: `a` = verb, `b` = request envelope JSON (SG-G4-3). Malformed JSON or invalid base64 → `-1` and stderr `broker_call <verb> : VAL_ERR`. The shim calls `call_enveloped_boxed`, records a `CallSummary` as tag 0 does, and writes the response envelope JSON (SG-G4-4), truncated to `out_cap`, returning its length.

### C13 SandboxController (delta)
- **SG-C13-1** `SandboxController::with_shell_runtime(self, runtime: Arc<SandboxRuntime>) -> SandboxController` sets the runtime for `GuestKind::Shell`.
- **SG-C13-2** `run` chooses the runtime by `req.guest`. A `Shell` request with no shell runtime → `ControllerError::GuestUnavailable` (`code() = "GUEST_UNAVAILABLE"`) at step 1, before any working folder, consent or sign-in.
- **SG-C13-3** For a shell run, the code given to the runtime is the header line (SG-AS-8) built from the resolved capabilities in request order (`name` = capability id, `host`, `kind`), followed by `req.code`.
- **SG-C13-4** Minting uses `mint_caps_for(…, req.guest, …)`.
- Everything else (consent, dry run, budgets, working folder, redaction, change record) is unchanged and applies to both guests.

| Condition | Code | Status |
|---|---|---|
| `guest: "shell"` and the shell guest is not configured | `GUEST_UNAVAILABLE` | 503 |
| Unknown `guest` value on the wire | `VAL_ERR` (deserialisation) | 400 |

```gherkin
Scenario: a shell run uses the shell guest and the same folder rules
  Given a controller with a shell runtime and a run {guest: "shell", files: [a.txt], code: "wc -l a.txt > n"}
  Then the result's changes list "n" added and the Python runtime is not used

Scenario: shell guest not configured
  Given a controller without a shell runtime
  When a run with guest "shell" arrives
  Then it fails with GUEST_UNAVAILABLE before any consent prompt

Scenario: audit names the guest
  Given a shell run calling a granted capability
  Then the audit entry for that call has guest_kind "shell"
```

### C16 MCP front door (delta)
- **SG-C16-1** `tools/list` returns `python_sandbox` and `shell_sandbox`. `shell_sandbox`'s description: "Run a POSIX shell script (a bash subset with a toolbox of text, archive and local git commands; no native programs) in the sandbox; files in /work." Its input schema equals `python_sandbox`'s with `code` described as "Shell script to execute in the sandbox."
- **SG-C16-2** `tools/call` for `shell_sandbox` sends the same `run` request with `"guest": "shell"`; an unknown tool name → `VAL_ERR: unknown tool (python_sandbox or shell_sandbox)`.

### BLD Build and supply chain
- **SG-BLD-1** Crate `shell-guest/` (`[workspace]` root of its own, `Cargo.lock` committed, no dependencies, `[profile.release] opt-level = "s"`, `strip = true`).
- **SG-BLD-2** `make shell-guest` builds it for `wasm32-wasip1` with the pinned toolchain, `--locked` and the path remapping of OQ-WD-2, copies it to `shell-guest/shsandbox-guest.wasm` and re-pins its line in `CHECKSUMS.txt` (the Python line is kept). `make guest-verify` rebuilds both guests and fails unless each digest equals its pinned line. The remapping uses `$(CARGO_HOME)` when set, else `$(HOME)/.cargo`, so a container build reproduces the same bytes.
- **SG-BLD-3** `make guest-test` runs the shell guest's unit tests on the build machine's native target.
- **SG-BLD-4** The daemon embeds the artefact with `include_bytes!` and verifies it with `SandboxRuntime::new(PYS_SHELL_GUEST_ARTIFACT_DIGEST, …)` at start-up (SG-AS-10). A mismatch fails closed (RFC 01 acceptance 8).
