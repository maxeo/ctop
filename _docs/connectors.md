# Connectors

`ctop` comes with the below native connectors, enabled via the `--connector` option.

Default connector behavior can be changed by setting the relevant environment variables.

## Docker

Default connector, configurable via standard [Docker commandline variables](https://docs.docker.com/engine/reference/commandline/cli/#environment-variables)

#### Options

Var | Description
--- | ---
DOCKER_HOST | Daemon socket to connect to (default: `unix://var/run/docker.sock`)
CONTAINER_HOST | Used when `DOCKER_HOST` is not set and there is no local Docker socket

Without `DOCKER_HOST`, on Linux the connector tries in order: `/var/run/docker.sock`, the rootless Docker socket `$XDG_RUNTIME_DIR/docker.sock`, `CONTAINER_HOST`, then the Podman sockets (see below). A host with only Podman therefore works without options.

## Podman

Podman through its Docker-compatible API (`podman.socket`), rootless or rootful. Enable the socket with `systemctl --user enable --now podman.socket` (rootless) or `sudo systemctl enable --now podman.socket` (rootful).

#### Options

Var | Description
--- | ---
CONTAINER_HOST | API socket, `unix://` or `tcp://` (`ssh://` is not supported)
DOCKER_HOST | Used when `CONTAINER_HOST` is not set

Without either, the connector tries `$XDG_RUNTIME_DIR/podman/podman.sock`, `/run/user/<uid>/podman/podman.sock` and `/run/podman/podman.sock` (root tries the last one first).

Podman's API reports in `system_cpu_usage` the CPU time the host spent busy rather than its capacity, so for Podman the CPU share is computed from the time between two stats samples. Samples come every 5 seconds.

## RunC

Using this connector requires full privileges to the local runC root dir of container state (default: `/run/runc`)

#### Options

Var | Description
--- | ---
RUNC_ROOT | path to runc root for container state (default: `/run/runc`)
RUNC_SYSTEMD_CGROUP | if set, enable systemd cgroups
