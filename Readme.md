# Dockman

**Dockman** is an interactive, dependency-aware control plane for Docker Compose–based homelabs and servers.

It discovers all your Docker Compose services, understands **real runtime dependencies**, and lets you **safely manage containers** through an interactive terminal UI—without memorizing commands or breaking your stack.

> Think of Dockman as *“docker compose, but with brains and guardrails.”*

---

## Why Dockman exists

Docker Compose is good at *starting containers*, but weak at:

- understanding **runtime dependency health**
- showing **global system status**
- preventing **unsafe stops**
- managing **multiple compose files as one system**
- offering a **discoverable, interactive UX**

Dockman fills these gaps.

---

## Key features

### 🔍 Automatic service discovery
- Finds services across **multiple compose files**
- Supports `include:`-based setups
- Groups services by directory (logical stacks)

### 🧠 Dependency-aware
- Builds a **hard dependency graph** from `depends_on`
- Propagates failures correctly
- Prevents unsafe operations by default

### 📊 Rich status view
For every service, Dockman shows:
- **State** (running / stopped / error)
- **Published ports** (normalized, deduplicated)
- **Actual image in use**
- Dependency-aware errors

Example:
SERVICE STATE PORTS IMAGE

bentopdf running 3000->8080/tcp bentopdf/bentopdf:latest
immich_server stopped - ghcr.io/immich-app/immich-server:v2.4.1
yamtrack error 8000/tcp ghcr.io/fuzzygrim/yamtrack

### 🖱️ Interactive by default
Running `dockman` opens an interactive selector:
- Select **all**, **groups**, or **individual services**
- Groups preselect children, but remain editable
- No flags to remember

### 🛡️ Safe lifecycle management
Supported actions:
- `status`
- `up`
- `down`
- `restart`
- `pull`
- `cleanup` (unused images)

Every destructive action:
- shows a **plan preview**
- warns about dependents
- requires confirmation

### 🧹 Safe image cleanup
- Removes **unused images only**
- Uses Docker’s own garbage collection
- Never deletes images used by containers

---

## What Dockman does *not* do (by design)

- ❌ It does **not** invent dependencies  
  (only `depends_on` is trusted)

- ❌ It does **not** treat “integration” as dependency  
  (e.g. Jellyfin ≠ Radarr dependency)

- ❌ It does **not** auto-fix or auto-restart services

- ❌ It does **not** delete images aggressively

Dockman favors **correctness and safety** over automation magic.

---

## How it works (architecture)

High-level flow:
Compose files
↓
Service discovery
↓
Dependency graph (hard deps only)
↓
Docker runtime inspection
↓
Status computation
↓
Interactive selection
↓
Plan preview
↓
Execution (docker compose)

### Dependency model

Dockman distinguishes between:

| Concept | Meaning |
|------|--------|
| **Hard dependency** | Service cannot function without another (`depends_on`) |
| **Soft integration** | Service works better with another (ignored for logic) |
| **Group** | Human organization only |

Only **hard dependencies** affect status and safety checks.

---

## Usage

### Start Dockman (default interactive mode)

```bash
dockman

You will see a selector like:

[ ] all

[ ] immich_app
    [ ] database
    [ ] immich_server
    [ ] redis

[ ] media_server
    [ ] jellyfin
    [ ] qbittorrent
    [ ] sonarr

Select with SPACE, confirm with ENTER.

Actions

After selection, choose an action:

status – show live system state

up – start services (with dependency expansion)

down – stop services (with safety checks)

restart – controlled stop → start

pull – pull images for selected services

cleanup – remove unused Docker images

Plan preview (example)

Before execution, Dockman always shows a plan:

Plan: UP

▶ start   redis
▶ start   database
▶ start   immich_server
⏭ skip    immich-machine-learning (already running)

Proceed? (y/N)


Nothing runs without confirmation.

Image cleanup

Dockman never deletes images blindly.

Cleanup:

removes dangling and unused images only

never removes images used by containers

is always explicit and confirmed

Equivalent to:

docker image prune

Platform support

✅ Linux (Docker Engine)

✅ macOS (Docker Desktop)

✅ Multiple compose files

✅ Mixed IPv4 / IPv6 environments

Ports and images are read from live Docker state, not YAML guesses.

Build & install
Build from source (Linux)
cargo build --release

Build on macOS for Linux (cross-compile)
cargo install cross
cross build --release --target x86_64-unknown-linux-gnu


Copy the binary:

scp target/x86_64-unknown-linux-gnu/release/dockman server:/usr/local/bin/


Note: A binary built on macOS cannot run on Linux unless cross-compiled.
The final binary does not require Rust to be installed on the server.

Safety philosophy

Dockman follows three hard rules:

Never surprise the user

Never destroy data implicitly

Never guess dependencies

If Dockman is unsure, it refuses and explains why.

Roadmap (optional ideas)

Healthcheck-aware degraded state

dockman tree (dependency visualization)

status --json

Disk usage view

TUI dashboard

License

MIT

Final note

Dockman is not a wrapper script.
It’s a control plane for real systems.

If docker compose is a wrench,
Dockman is the toolbox—with warning labels.
