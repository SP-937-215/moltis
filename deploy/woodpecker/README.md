# Woodpecker → GHCR → NAS (Moltis fork)

CI: **https://ci.tailf1f2aa.ts.net** (NAS MicroVM, Tailscale-only).
`ci.qod.name` is the retired Pangolin name. Do not use it.

## Repo settings

Enabled on https://ci.tailf1f2aa.ts.net as **SP-937-215/moltis**:

- Trusted volumes (the pipeline mounts the Podman socket and the GHCR config)
- Timeout 120 minutes
- Events: **push** + **manual**

GHCR auth is the guest file `/root/.docker/config.json`. The guest has no
`docker` CLI. Do not replace that file with `podman login`. If it is ever
missing, recreate it from the `docker:27-cli` image. Optional fallback:
Woodpecker secrets `GHCR_USERNAME` / `GHCR_TOKEN` (`write:packages`).

## Pipeline

Root [`.woodpecker.yml`](../../.woodpecker.yml) runs on:

- push to `fix/aud-2026-001-remediation` or `main`
- manual runs

It builds the repo `Dockerfile` as `linux/amd64` and pushes:

| Tag | Meaning |
|-----|---------|
| `ghcr.io/sp-937-215/moltis:fork` | pointer the NAS pulls |
| `ghcr.io/sp-937-215/moltis:<branch>` | branch tip |
| `ghcr.io/sp-937-215/moltis:<sha12>` | immutable build |

The step image is `docker:27-cli` with `/var/run/docker.sock` mounted. On the
guest that socket is Podman's. There is no `docker` CLI on the guest itself.

## NAS

The running container is Podman `moltis` (`hosts/nas/nixos/containers.nix` in
`~/Infra`). Pull `:fork`, then `sudo systemctl restart podman-moltis`.
