# Dockman

**Dockman** is an interactive, dependency-aware control plane for Docker Compose–based homelabs and servers.

It discovers all your Docker Compose services, understands **real runtime dependencies**, and lets you **safely manage containers** through an interactive terminal UI—without memorizing commands or breaking your stack.

> Think of Dockman as *“docker compose, but with brains and guardrails.”*😁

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
- Supports `include:`-based setups. Follow : https://github.com/labmonkey/docker-compose-project-example
- Groups services by directory (logical stacks)

### 🧠 Dependency-aware
- Builds a **hard dependency graph** from `depends_on`
- Propagates failures correctly
- Prevents unsafe operations by default

### 📊 Rich status view
For every service, Dockman shows:
- **State** (running / paused / removed / error)
- **Published ports** (normalized, deduplicated)
- **Actual image in use**
- Dependency-aware errors

Example:

```
SERVICE            STATE     PORTS                 IMAGE
-------------------------------------------------------------------------------------------
bentopdf           running   3000->8080/tcp        bentopdf/bentopdf:latest
immich_server      stopped   -                     ghcr.io/immich-app/immich-server:v2.4.1
yamtrack           error     8000/tcp              ghcr.io/fuzzygrim/yamtrack
redis              running   -                     docker.io/valkey/valkey:8
nginx_proxy_manager running  80/tcp,81/tcp,443/tcp jc21/nginx-proxy-manager:latest
```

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
- `pause `
- `restart`
- `pull`
- `exit`

Every destructive action:
- shows a **plan preview**
- warns about dependents
- requires confirmation

---

## What Dockman does *not* do (by design)

- ❌ It does **not** invent dependencies  
  (only `depends_on` is trusted)

- ❌ It does **not** treat “integration” as dependency  
  (e.g. Jellyfin ≠ Radarr dependency)

- ❌ It does **not** auto-fix or auto-restart services

Dockman favors **correctness and safety** over automation magic.

---

## Usage

### Start Dockman (default interactive mode)

```bash
dockman
```

You will see a selector like:

```
[ ] all

[ ] immich_app
    [ ] database
    [ ] immich_server
    [ ] redis

[ ] media_server
    [ ] jellyfin
    [ ] qbittorrent
    [ ] sonarr
```

Select with SPACE, confirm with ENTER.

Actions

After selection, choose an action:

```
status – show live system state
up – start services (with dependency expansion)
down – stop services (with safety checks)
pause - pause services
restart – controlled stop → start
pull – pull images for selected services
exit - exit
```

Plan preview (example)

Before execution, Dockman always shows a plan:

```
Plan: UP

▶ start   redis
▶ start   database
▶ start   immich_server
⏭ skip    immich-machine-learning (already running)

Proceed? (y/N)
```

Nothing runs without confirmation.

Ports and images are read from live Docker state, not YAML guesses.

## Build & install

### Install Rust
```
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
. "$HOME/.cargo/env"

source ~/.cargo/env
```
```
git clone https://github.com/SamarthJ2004/dockman.git
cd dockman
cargo build --release
```

Copy the executable ./target/release/dockman to the folder having the main docker-compose.yml


## Roadmap (optional ideas)

Healthcheck-aware degraded state

dockman tree (dependency visualization)

status --json

Disk usage view

TUI dashboard

## License
MIT
