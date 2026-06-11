# semver-agent — SPEC.md

## 1. Concept & Vision

semver-agent is an entity-aware version control tool that understands code as structure, not text. Built on tree-sitter AST parsing, it tracks functions, classes, and interfaces across git history, enabling intelligent impact analysis that text-based diffs cannot provide. It speaks fluent git but thinks in ASTs.

The core promise: "Tell me which functions changed and which tests will break — without running anything."

## 2. Design Language

- **Aesthetic**: CLI tool with structured output (JSON by default, human-readable with `--verbose`). Think `git` meets `jq`.
- **Color**: ANSI color output for diffs (green=added, red=removed, yellow=modified)
- **Output formats**: JSON (default), YAML, human-readable
- **Error handling**: Structured errors with exit codes; no panics in production

## 3. Core Features

### 3.1 Entity Extraction
- Parse source files using tree-sitter (initially: Rust, Go, TypeScript/JavaScript, Python)
- Extract: functions, structs/classes, interfaces, enums
- Store entity metadata in SQLite: name, type, file path, line range, signature

### 3.2 Entity-Level Diff
- Compare two commits and emit entity-level changes (not line diffs)
- Output: list of added/removed/modified entities with change type
- Group changes by file, then by entity

### 3.3 Blame
- For any function/entity, show its commit history with author, date, change summary
- `semver-agent blame --function add --file src/math.rs` → commit chain for that function

### 3.4 Impact Analysis
- Given a changed entity, report which other entities depend on it (import/use relationships)
- Warn about "cascade risk": many downstream dependents = high change risk
- Basic static analysis: cross-file references via import/use statements

### 3.5 Test Impact (MVP)
- Given changed entities, flag which test files exercise them
- Heuristic: test files that import/reference the changed module
- Output: ranked list of affected tests by proximity

## 4. CLI Interface

```
semver-agent --help
semver-agent init                      # Initialize .semver-agent.db in repo
semver-agent scan                     # Scan and index current HEAD
semver-agent diff <commitA> <commitB> # Entity-level diff between commits
semver-agent blame <entity>            # Show history for an entity
semver-agent impact <entity>           # Show impact/dependents of a change
semver-agent test-impact <commit>      # Which tests affected by commit
semver-agent status                    # Show indexed state
```

## 5. Technical Approach

### Stack
- **Language**: Rust (stable)
- **AST parsing**: tree-sitter (via tree-sitter-cli for grammar injection)
- **Git operations**: git2 (Rust libgit2 bindings)
- **Storage**: SQLite via rusqlite
- **CLI**: clap

### Architecture
```
src/
  main.rs           # CLI entry, clap parsing
  commands/
    init.rs         # Initialize DB schema
    scan.rs         # Index current repo state
    diff.rs         # Entity diff between commits
    blame.rs        # Entity history
    impact.rs       # Dependency analysis
    test_impact.rs  # Test file impact
  core/
    parser.rs       # tree-sitter wrapper
    entities.rs     # Entity struct definitions
    db.rs           # SQLite operations
    git_repo.rs     # git2 wrapper
    impact.rs       # Static analysis for dependencies
  index/
    scanner.rs      # Traverse repo, extract entities
    differ.rs       # Compare entity sets between commits
```

### Database Schema
```sql
CREATE TABLE entities (
  id TEXT PRIMARY KEY,       -- sha256(file_path + entity_name + start_line)
  repo_path TEXT NOT NULL,
  commit_hash TEXT NOT NULL,
  entity_type TEXT NOT NULL,  -- function, struct, enum, interface
  entity_name TEXT NOT NULL,
  file_path TEXT NOT NULL,
  start_line INTEGER NOT NULL,
  end_line INTEGER NOT NULL,
  signature TEXT,            -- function signature / struct fields
  language TEXT NOT NULL
);
CREATE INDEX idx_commit ON entities(commit_hash);
CREATE INDEX idx_file ON entities(file_path);
CREATE INDEX idx_name ON entities(entity_name);
```

### Dependencies (Cargo.toml)
- tree-sitter = "0.22"
- git2 = "0.19"
- rusqlite = { version = "0.32", features = ["bundled"] }
- clap = { version = "4.5", features = ["derive"] }
- sha2 = "0.10"
- serde = { version = "1.0", features = ["derive"] }
- serde_json = "1.0"

## 6. Milestones

### M1: Scaffold + Basic Scan
- Project structure, Cargo.toml deps
- tree-sitter setup for 4 languages (Rust, Go, TS, Python)
- Entity struct, SQLite schema
- `semver-agent init` + `semver-agent scan` on current HEAD

### M2: Entity Diff
- `semver-agent diff <commitA> <commitB>`
- Show added/removed/modified entities

### M3: Blame
- `semver-agent blame <entity>` — entity commit history

### M4: Impact Analysis
- `semver-agent impact <entity>` — cross-file dependencies

### M5: Test Impact
- `semver-agent test-impact <commit>` — affected test files

## 7. Acceptance Criteria

- [ ] `semver-agent init` creates `.semver-agent.db` with correct schema
- [ ] `semver-agent scan` indexes a Rust/Go/TS/Python repo and stores entities
- [ ] `semver-agent diff HEAD~1 HEAD` shows entity-level changes (not line diffs)
- [ ] `semver-agent blame --file src/foo.rs --name Bar` shows that function's history
- [ ] `semver-agent impact --file src/foo.rs --name Bar` shows dependents
- [ ] All commands return structured JSON; `--verbose` gives human-readable output
- [ ] Builds with `cargo build --release`
- [ ] Unit tests for parser, db, and differ modules