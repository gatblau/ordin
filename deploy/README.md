# Running a team server in containers

> **Deprecated: the team server is to be removed.** Teams now share through a Git repository, with no server. The ordin desktop app you download does not offer **Connect to a server**; you need a desktop app built from this repository with the team server switched on. See [the team server](../docs/team-server.md).

A [team server](../docs/team-server.md) holds what a team shares: its workspaces, its remembered facts and its architecture register. This folder has two ways to run one:

- **Docker Compose**, to try it on one computer. Start here.
- **A Helm chart**, to run it on a Kubernetes cluster.

Both use the same container image. No ready-made image is published, so you build it from this repository.

## Try it on one computer

You need Docker with Compose. Run these from the top folder of the repository.

**1. Start the server.**

```sh
docker compose -f deploy/compose/compose.yaml up -d --build --wait
```

The first run takes several minutes because it compiles the server. Later runs are quicker. It also creates the database, a certificate and a first team called Demo.

**2. Get a pairing line.** This is a one-time code that lets one computer join the team.

```sh
docker compose -f deploy/compose/compose.yaml exec team-server ordin-team invite
```

**3. Join from Ordin.** Open **Settings › Servers › Connect to a server** and paste the line that starts with `ordin-pair:`.

A pairing line works once and lasts 10 minutes. Run step 2 again for each computer.

The person who joins becomes an owner of the team. To give them a different role, put `member` or `reader` after `invite`.

### Everyday commands

Put `docker compose -f deploy/compose/compose.yaml` in front of each one.

| To do this | Add this |
|---|---|
| See the teams and who is in them | `exec team-server ordin-team setup team list` |
| Read the server's log | `logs -f team-server` |
| Stop the server and keep its data | `down` |
| Update it after getting newer source code | `up -d --build --wait` |
| **Delete everything**, including the team's data and any backups inside the server | `down --volumes` |

### Letting other computers join

At first, only the computer running the server can reach it. To open it to your network, start it with that computer's own network address in place of `192.168.1.20`:

```sh
ORDIN_PUBLIC_HOST=192.168.1.20 ORDIN_BIND=0.0.0.0 \
  docker compose -f deploy/compose/compose.yaml up -d --build --wait
```

### Settings

Set these the same way, in front of the `up` command. Use the same values every time you run `up`; any you leave out go back to the default.

| Setting | Default | What it does |
|---|---|---|
| `ORDIN_PUBLIC_HOST` | `127.0.0.1` | The address other computers use, written into the pairing line |
| `ORDIN_BIND` | `127.0.0.1` | Who can reach the server: `127.0.0.1` is this computer only, `0.0.0.0` is the whole network |
| `ORDIN_PORT` | `8443` | The port the server uses on this computer |
| `ORDIN_TEAM_NAME` | `Demo` | The name of the first team. Changing it later adds a second team; it does not rename the first |
| `ORDIN_DEMO_DB_PASSWORD` | `ordin-demo` | The database password. Choose it before the first start, because the database keeps the first one. Use only letters and digits |
| `ORDIN_LOG_LEVEL` | `info` | How much the log says: `error`, `warn`, `info` or `debug` |

### Backing up and restoring

Make a backup while the server runs, then copy it to a folder in your home folder:

```sh
docker compose -f deploy/compose/compose.yaml exec team-server ordin-team setup backup
docker compose -f deploy/compose/compose.yaml cp team-server:/var/lib/ordin/data/team-backups/. ~/ordin-team-backups
```

Each backup is two files with the same name, one ending in `.dump` and one in `.files.tar`. Keep them together. They hold everything the team shares, so store them somewhere private.

Restoring **replaces everything the team has now** with what is in the backup. Stop the server, restore, then start it again. Use the file name that the backup command printed:

```sh
docker compose -f deploy/compose/compose.yaml stop team-server
docker compose -f deploy/compose/compose.yaml run --rm team-server setup restore /var/lib/ordin/data/team-backups/NAME.dump
docker compose -f deploy/compose/compose.yaml up -d --wait
```

These steps restore a backup that is still inside the server.

## Run it on Kubernetes

You need `kubectl`, Helm, and an image registry that your cluster can read.

**1. Build the image and upload it.** Replace `REGISTRY` with your registry's address.

```sh
docker build -f deploy/container/Containerfile.team -t REGISTRY/ordin-team-server:dev .
docker push REGISTRY/ordin-team-server:dev
```

**2. Install it.** Replace `ADDRESS` with the address people's computers will use to reach the server.

```sh
helm install ordin deploy/helm/ordin-team-server \
  --namespace ordin-team --create-namespace \
  --set image.repository=REGISTRY/ordin-team-server \
  --set service.type=LoadBalancer \
  --set publicHost=ADDRESS
```

If you only learn the address after installing, add it then:

```sh
helm upgrade ordin deploy/helm/ordin-team-server \
  --namespace ordin-team --reuse-values --set publicHost=ADDRESS
```

**3. Get a pairing line**, then paste it into Ordin as above.

```sh
kubectl -n ordin-team exec deployment/ordin-ordin-team-server -- ordin-team invite
```

All the other settings are explained in [`values.yaml`](helm/ordin-team-server/values.yaml).

### Before you rely on it

- **Bring your own database.** The PostgreSQL that comes with the chart has no backups and no second copy, so it is only for trying things out. To use your own, set `postgresql.enabled=false` and put its address in `databaseUrl`.
- **Keep the Secret safe.** The chart stores the server's keys in a Kubernetes Secret. If you lose it, every computer has to pair again and any sign-ins saved on the server cannot be read.
- **Expect a short break when you upgrade.** Only one copy of the server can run at a time.
- **Restoring a backup has no ready-made step yet.** You can make one with `ordin-team setup backup`, but a restore needs the server stopped, and the chart has no way to do that for you.
- **Uninstalling does not delete the data.** `helm uninstall` leaves the Secret and the stored data behind. Delete them yourself if you no longer want them.

### If computers cannot connect

- **You used `kubectl port-forward`.** It does not work with this server. Use a `LoadBalancer` or `NodePort` service.
- **Something in front of the server handles the encryption.** A proxy or load balancer must pass the encrypted traffic (TLS) straight through, because Ordin recognises the server by its own certificate.
- **The server does not start, and says "Only a loopback or private address can be used".** The cluster gives its pods addresses the server does not accept. They must start with `10.`, `192.168.`, `172.16.` to `172.31.`, or be private IPv6 addresses (`fc00::/7`). Some clusters use `100.64.` addresses, which are refused.

## What is in this folder

| Path | What it is |
|---|---|
| `compose/compose.yaml` | The Docker Compose setup |
| `container/Containerfile.team` | How the image is built |
| `container/ordin-team.sh` | What the container runs: it sets the server up the first time, then starts it |
| `helm/ordin-team-server/` | The Kubernetes chart |
| `helm/ordin-server/` | Empty for now; kept for the chart of a different server, the hosted agent |
