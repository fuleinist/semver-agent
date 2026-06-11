# semver-agent

Semantic version control: entity-level diffs, blame, and impact analysis on top of git. Know exactly which functions changed and which tests will break — built for AI coding agents.

## Quick Start

```bash
# Build
cargo build --release

# Initialize the database
./target/release/semver-agent init

# Index current HEAD
./target/release/semver-agent scan

# Check status
./target/release/semver-agent status

# Blame a function
./target/release/semver-agent blame --file src/main.rs --name main

# Impact analysis
./target/release/semver-agent impact --file src/main.rs --name main

# Test impact
./target/release/semver-agent test-impact HEAD
```

## Commands

| Command | Description |
|---------|-------------|
| `init` | Initialize `.semver-agent.db` |
| `scan` | Index current HEAD (extract all entities) |
| `diff <from> <to>` | Entity-level diff between commits |
| `blame --file <path> --name <entity>` | Show commit history for an entity |
| `impact --file <path> --name <entity>` | Show impact/dependents of an entity |
| `test-impact --commit <hash>` | Show affected tests for a commit |
| `status` | Show index status |

## Supported Languages

- Rust
- Go
- TypeScript/JavaScript
- Python

## Architecture

- **Parser**: tree-sitter for AST extraction
- **Git**: libgit2 for commit traversal
- **Storage**: SQLite for entity index
- **CLI**: clap for argument parsing

## Output

JSON by default, human-readable with `--verbose`:
```bash
semver-agent --verbose status
```

## Database

`.semver-agent.db` stores indexed entities per commit. Not tracked by git (in `.gitignore`).