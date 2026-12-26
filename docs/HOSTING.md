# Hosting a server

The server (`coop-server`) is a single small binary: it groups players into worlds by world code,
simulates every zone that has players in it (foes, bosses, gates, trials, world events), passes on what
players do ([ARCHITECTURE.md](ARCHITECTURE.md)) and keeps the worlds in a folder on
its disk, so they go on when nobody is online ([WORLD_STORE.md](WORLD_STORE.md)). Players need its
address; there are no accounts.

**The server runs the fights** (network protocol 31). Up to 0.3.0 a player's game did. So everybody updates at
once: the server and every player, or the game says which side has to ([below](#updating-from-030-or-older)).

| Setting | Flag | Environment | Default |
| --- | --- | --- | --- |
| Bind address | `--bind` | `COOP_BIND` | `0.0.0.0` (all IPv4; use `::` for IPv4 + IPv6) |
| Port (TCP) | `--port` / `-p` | `COOP_PORT` | `7777` |
| Worlds' folder | `--data` | `COOP_DATA` | see [Worlds on disk](#worlds-on-disk) |
| Keep nothing | `--no-store` | `COOP_NO_STORE=true` | worlds are kept |
| Most worlds kept | `--max-worlds` | `COOP_MAX_WORLDS` | `1000` (more are played, not kept) |
| Delete unvisited worlds | `--expire-days` | `COOP_EXPIRE_DAYS` | never |
| Most connections | `--max-connections` | `COOP_MAX_CONNECTIONS` | `1024` |
| Limits for visitors | see [Limits](#limits) | | far above what the game needs |
| Developer tools for everybody | `--allow-dev` | `COOP_ALLOW_DEV=true` | off for everybody |
| Log level | | `RUST_LOG` | `info` (`debug` for per-connection detail) |

Built with one more feature, the server can also be joined by a code, without an open port:
[section 5](#5-friends-join-by-a-code).

- **Health check:** `GET http://HOST:PORT/health` answers `200` with `ok` and the number of
  connected players. Any other plain HTTP request (a browser) gets a short `426` text saying
  what the port is for. `coop-server --healthcheck` runs that check against the local server
  and exits 0/1 (used by the Docker image, which has no shell or curl).
- **Shutdown:** Ctrl+C or SIGTERM (`docker stop`, systemd) stops accepting, closes every open
  connection with a WebSocket close frame (players see "server closed the connection" and keep
  playing solo; at most 5 s, also for connections that never said anything), then writes what is
  still open to the disk and exits: normally all of it well within a second. The writing has no
  time limit, since what it gave up would be lost; on a slow disk it says so in the log every
  5 s. After a crash or a power cut at most the last second or two of a fight is missing; items never are.
- **Traffic:** while in a zone each player sends its state 20 times a second; the server passes it on to the
  others in the zone, at full rate only between players near each other (far or idle players less often), and
  sends the foes 15 times a second (far ones not at all), bundled into one message per flush. About 5-13 KB/s to each
  player for parties of 1-8, ~23 KB/s in a 30-player crowd in one zone, and about 5 KB/s from each, packet headers included.
  `--plain-relay` (`COOP_PLAIN_RELAY`) turns the savings off for comparisons.
- **Load:** each zone with players in it costs up to 1% of a core for one or two players, about 3% for eight
  ([numbers](#what-it-costs)). Zones nobody is in cost nothing. They run on two to four threads, one per core. If the
  machine can't keep up, foes get slower than the clock and the log says `zones can't keep up`, at most every 30 s.
- **A zone that breaks** (a bug) breaks alone: it is made again where it was, and if that fails again and again its foes start over. The log has
  `a zone panicked` or `a zone hangs`, and everything needed to find out why: please send it with a report.
- **Developer tools** (spawning enemies, items, god mode, travel...) are off for everybody in every world, its founder too.
  `--allow-dev` turns them on for everybody in all worlds of the server; the log says so at the start. Everybody in the world reads who
  uses them. The server itself refuses commands for a zone's foes; a player's own character is in the hands of their own game.
- **Security:** the server trusts clients with their own character and with what their blows do (it is no referee). Anyone who knows the
  address and a world code can join that world, unless it has a password: whoever makes a world
  sets one by joining as `code#password` the first time. Later they join in the same way, open **World** in the pause
  menu and choose "Set the password you typed" (not for `public`, the world of those who name none). That is the first player with a key to enter it, not the host of the
  server: enter a new world yourself before you give its code away. Players are recognised
  by a private key that never leaves their machine. A world's password does travel: use `wss://`
  (section 3) on the internet if you set one.

## Worlds on disk

Without `--data` the folder is, in this order: systemd's `StateDirectory`; `/data` in the Docker
image; else the user's own data folder:

| | |
| --- | --- |
| Linux | `~/.local/share/coop-server` (or `$XDG_DATA_HOME/coop-server`) |
| Windows | `%LOCALAPPDATA%\coop-server` |
| macOS | `~/Library/Application Support/coop-server` |

The first lines of the log name it. If you named a folder and the server can't write there, it
doesn't start. If the default one doesn't work, it starts all the same, keeps nothing, and logs
`WORLDS ARE NOT KEPT` with the reason. One server at a time per folder: give a second one on the same
machine its own `--data`.

Each world is a folder `worlds/w-<code>/` of plain JSON files (some hundred KB for a group of
friends; at the most what is said under [Limits](#limits)):

- **Back up**: copy the data folder, at any time (every file is always whole). To have all files
  of the same moment, stop the server first. The copy holds private keys: whoever has it can pass for your
  worlds, so keep it to yourself. (On Linux and macOS only the server's own user, or root, can read
  `server.json` and the `core.json` files, unless the folder is on a file system without file modes, such as a
  mounted share: then the log says so.)
- **Restore or move** a world: stop the server, copy its `w-<code>` folder into the other data
  folder's `worlds/`, start. Its code must stay the same: players' keys are made for it, under another
  code nobody would be recognised. The world's key is in the folder, so players' games know it again. A copy
  from before worlds had keys (no `"key"` in its `core.json`) gets its key from the `secret` in the
  `server.json` beside it, and a `server.json` as old as that has none. So put back only the folders in
  `worlds/` and **keep the `server.json` that is there now**. With another secret the games of players who have been
  in the world since take it for another one: what they had on its way there stays stuck, and what the server had
  sent them comes twice. The log warns when a server with worlds has to make a new secret; at the first start
  after the update that is as it should be.
- **Right after updating** from a version without keys, start the server once and make a fresh copy. If the disk is
  lost, only a `server.json` from after the update brings the keys back.
- **Going back** to an older copy also takes back what players put into or took out of the world
  since: something may exist twice or be gone.
- **Delete**: stop the server, delete the folder. Nothing is ever deleted by itself unless you
  set `--expire-days`.
- **Remove a password**: stop the server, set `"password":null` in its `core.json`.

The server keeps the version before the current one (`.prev`) and up to three older ones
(`.1` to `.3`, at least an hour apart) of every file, and uses them by itself if a file can't be
read; the bad one is renamed `.broken-...` and kept. If no version of a world's `core.json` can be read,
that world is played but not kept until you put a good copy there or move the folder away. Files from a
newer server are left alone in the same way, so don't go back to an older version: one from before
worlds had keys doesn't start on a folder that has them.

**When the disk is full** everybody plays on. Players are told that the world isn't saved at the
moment, trades and chests wait, and the server writes everything as soon as there is room.

### Updating from 0.3.0 or older

- The server and all players update together: older and newer games are refused, with a sentence that says who has to update.
- Worlds of 0.2.0 and 0.3.0 load as they are: the fallen, wounds, a rare foe that is out, gates, goods. Make a copy of the folder first, as always.
- Reckon with more load than before ([numbers](#what-it-costs)): a server that was at its limit needs more CPU, a small one won't notice.
- Docker: build the image anew (`docker compose build --pull && docker compose up -d`). The build needs `godot/levels`, `godot/data` and
  `godot/assets` of the repository besides `crates/`: with a `.dockerignore` of your own, let them through.

### Upgrading a server from before worlds were kept

Nothing has to be changed: it starts with its old settings. To keep worlds:

- **Binary run by hand**: nothing to do.
- **docker compose**: take the new `docker-compose.yml` (it adds the volume `worlds`).
- **docker run**: add `-v coop-worlds:/data`. Without it the worlds go when the container is removed.
- **systemd**: add `StateDirectory=coop-server` (below). Without it a `DynamicUser` service has no
  folder and keeps nothing.

## 1. On your own PC (LAN or friends over the internet)

Download `coop-server-<platform>.zip` from the
[GitHub Releases](https://github.com/PNRxA/coop-action-rpg/releases) (or a build workflow run),
unzip, and run it:

```sh
./coop-server                 # Linux/macOS (chmod +x coop-server if needed)
coop-server.exe               # Windows (allow it through the firewall when asked)
./coop-server --port 7777     # flags shown above; --help lists them
```

From source: `cargo run --release -p coop-server -- --port 7777` (or `just server`).

- Same network: others use `ws://<your LAN IP>:7777` (e.g. `ws://192.168.1.20:7777`).
- Over the internet: forward **TCP 7777** on your router to your PC and give friends
  `ws://<your public IP>:7777`. If you cannot forward ports (CGNAT, dorm network), a mesh VPN
  such as Tailscale or ZeroTier works: everyone joins the same network and uses the host's VPN
  IP, e.g. `ws://100.101.102.103:7777`.

### When a friend can't get in

The connect screen says which of these it is; the address and world code stay filled in.

| It says | Look at |
| --- | --- |
| Can't reach the server at ... | The relay is not running, or the port is another one |
| ... did not answer within 10 seconds | A firewall or a missing port forward on your side; a wrong IP address |
| There is no server called ... | A typo in the name, or no internet |
| ... is not a server address | Write `203.0.113.5:7777` or `wss://relay.example.com` |
| Something else than a game server answers | The port belongs to another program (a web server) |
| No secure connection to ... | `wss://` without a TLS proxy: use `ws://`, or see section 3 |
| ... newer / older version | The side it names has to update |

## 2. On a VPS

Any small Linux VPS works (1 vCPU / 512 MB is plenty). Open TCP 7777 in the provider's firewall.

### With Docker

```sh
git clone https://github.com/PNRxA/coop-action-rpg.git && cd coop-action-rpg
docker compose up -d          # builds the image from Dockerfile, restarts on reboot
docker compose logs -f relay
curl http://localhost:7777/health
```

The image is distroless (just the binary, ~40 MB), runs as a non-root user and has a Docker
`HEALTHCHECK`. Configure it with the environment variables above in `docker-compose.yml`.
Without compose: `docker build -t coop-server . && docker run -d --restart unless-stopped -p 7777:7777 -v coop-worlds:/data coop-server`.
The worlds are in the volume `worlds` (`/data`). If you mount a folder of the host instead, it must
belong to the image's user: `sudo chown 65532:65532 /srv/worlds`. Back up a volume with
`docker run --rm -v coop-action-rpg_worlds:/data -v "$PWD":/out alpine tar czf /out/worlds.tgz -C /data .`
(`docker volume ls` shows its exact name).

### Without Docker (systemd)

Copy the Linux binary to `/usr/local/bin/coop-server` (the release build needs glibc 2.35+, e.g.
Ubuntu 22.04 / Debian 12 or newer; on ARM servers build it there with `cargo build --release -p
coop-server`) and create `/etc/systemd/system/coop-server.service`:

```ini
[Unit]
Description=coop-action-rpg relay
After=network-online.target
Wants=network-online.target

[Service]
ExecStart=/usr/local/bin/coop-server --port 7777
Restart=on-failure
DynamicUser=yes
StateDirectory=coop-server
Environment=RUST_LOG=info

[Install]
WantedBy=multi-user.target
```

`sudo systemctl enable --now coop-server`, logs with `journalctl -u coop-server -f`. The worlds
are in `/var/lib/coop-server`.

## 3. Behind a reverse proxy with TLS (`wss://`)

The game accepts `wss://` addresses (TLS via rustls with built-in Mozilla root certificates, so it
works the same on Windows, macOS and Linux). Use this when you have a domain name: players then
enter `wss://relay.example.com` (no port), and the relay itself stays on plain TCP behind the
proxy. The proxy must pass WebSocket upgrades through and use a certificate from a public CA
(e.g. Let's Encrypt); self-signed certificates are rejected by the game.

### Caddy (automatic certificates) — included in docker-compose.yml

Point a DNS `A`/`AAAA` record for your domain at the server, open ports 80 and 443, then:

```sh
echo "COOP_DOMAIN=relay.example.com" > .env
docker compose --profile tls up -d
```

This starts Caddy with [`deploy/Caddyfile`](../deploy/Caddyfile) (`reverse_proxy relay:7777`);
Caddy obtains and renews the certificate itself. You can then remove the `7777:7777` port
mapping so the relay is only reachable through TLS. Check: `curl https://relay.example.com/health`.

A Caddy installed on the host (not in Docker) needs only:

```
relay.example.com {
	reverse_proxy 127.0.0.1:7777
}
```

### nginx

```nginx
server {
    listen 443 ssl;
    server_name relay.example.com;
    ssl_certificate     /etc/letsencrypt/live/relay.example.com/fullchain.pem;
    ssl_certificate_key /etc/letsencrypt/live/relay.example.com/privkey.pem;

    location / {
        proxy_pass http://127.0.0.1:7777;
        proxy_http_version 1.1;
        proxy_set_header Upgrade $http_upgrade;
        proxy_set_header Connection "upgrade";
        proxy_set_header Host $host;
        proxy_read_timeout 1h;   # keep quiet connections (e.g. a player idling in a menu) open
        proxy_send_timeout 1h;
    }
}
```

Run the relay with `--bind 127.0.0.1` when the proxy is on the same machine, so port 7777 is
not exposed directly.

## 4. Free or cheap places to run it

Offers change; check the provider's current terms. The server needs a long-lived **WebSocket /
TCP** service, not a request-per-function platform (no AWS Lambda / Cloudflare Workers).

- **A home PC or a Raspberry Pi** (free): see section 1. On a Pi, build from source
  (`cargo build --release -p coop-server`) or `docker compose up -d` (the image builds natively
  for ARM).
- **Small VPS** (a few USD/EUR a month): Hetzner, OVH, DigitalOcean, Vultr, Linode... Any of
  them; pick a region close to the players.
- **Always-free VM tiers**: Oracle Cloud (Ampere ARM VMs; build on the machine or use Docker),
  Google Cloud `e2-micro` in some US regions. Both need a credit card to sign up.
- **Container platforms** that keep a service running and proxy WebSockets over TLS (e.g. Fly.io,
  Railway, Render): deploy the `Dockerfile`, set `COOP_PORT` to the port the platform routes to,
  and give players the `wss://` URL it assigns. Free plans that sleep when idle will drop
  connected players when they sleep.

## 5. Friends join by a code

With a [Lilypad](https://github.com/PNRxA/lilypad) server the relay gets a short code like `7K3M-QX9D`. Friends
choose *Join with code* and type it: no address, no port to forward, and the way there is encrypted. Joining by
address works as before, beside it.

The downloads and the Docker image can't do this (it would make the program about five times as large). Build it yourself:

```sh
cargo build --release -p coop-server --features lilypad
LILYPAD_SERVER=lily.example.net:5459/KEY target/release/coop-server
```

| Setting | Flag | Environment | Default |
| --- | --- | --- | --- |
| Address of the Lilypad server, `HOST:PORT/KEY` | `--lilypad-server` | `LILYPAD_SERVER` | none: only by address (`off` and empty mean the same) |
| Key file that keeps the code | `--lilypad-identity` | `LILYPAD_IDENTITY` | `lilypad.key` in the worlds' folder |

- **Which server**: the one your friends' games use, or they don't find the code. The part after the slash is that server's
  public key. If the address makes no sense, `coop-server` doesn't start.
- **The code** is in the log: `friends can join with the code ...`. It stays the same after a restart. Friends also need the name of
  the world: a server like this has many, and the game asks for it.
- **The key file** is made at the first start. Back it up (it is in the worlds' folder): without it there is
  a new code. Whoever has it can pass for your server, so keep it to yourself. **Never use one file for two
  servers at once**; if you copy the folder to run a second server, delete `lilypad.key` in the copy. With `--no-store`, or if the
  folder can't be used, there is a new code at every start, unless you name a file.
- **Is it your server?** A friend's game remembers your server's key with the code, and asks before it says anything to another one
  under the same code. If you lost the key file, tell your friends the new code. The first time it can't tell, and a world's password goes to
  whoever answers to the code, so don't use one that opens anything else.
- **Addresses**: friends connect to your machine directly where the networks allow it. So who has the code can learn its internet
  address and those of all its network connections (home network, VPN), and the server learns theirs, unless they tick *Hide my IP address* when they join (that
  hides their own only; a server like this can't hide everyone's, as a player who hosts can). The Lilypad server sees who
  plays when, not what.
- **If the Lilypad server is away**, the relay starts and runs all the same. The log says that nobody new can join by code, and
  again when they can. Friends with a direct connection play on. If the key in the address is not that server's, or the key file can't be used, the log says that
  joining by code is off until the next start.
- **Limits**: `--max-connections` counts everybody. The [limits](#limits) per address count each friend alone. A friend who joins
  anew counts as somebody new, so against somebody who means harm there are the limits for the whole server, and a password for each world.
  There is no list of banned players; to lock everybody out who has the code, stop the server and delete the key file.
- **Docker**: put `--features lilypad` at the end of the `cargo build` line in the `Dockerfile`, build, and set `LILYPAD_SERVER`
  under `environment:` in `docker-compose.yml`. The key file is in the volume, with the worlds.

## Limits

The relay protects itself and its players from broken or hostile clients. The defaults are at least
ten times what the game sends (a test of the server does the sums), so there is normally nothing to
set; `0` turns a rate off.

| Limit | Flag | Environment | Default |
| --- | --- | --- | --- |
| Connections at once; more are closed immediately | `--max-connections` | `COOP_MAX_CONNECTIONS` | 1024 |
| The same from one public address | `--connections-per-address` | `COOP_CONNECTIONS_PER_ADDRESS` | 256 |
| Joins from one public address within a minute | `--joins-per-address` | `COOP_JOINS_PER_ADDRESS` | 300 |
| Events and requests from one connection, a second | `--events-per-sec` | `COOP_EVENTS_PER_SEC` | 5000 |
| The same in KB | `--event-kb-per-sec` | `COOP_EVENT_KB_PER_SEC` | 256 |
| Snapshots of itself from one connection, a second | `--states-per-sec` | `COOP_STATES_PER_SEC` | 500 |
| The same in KB | `--state-kb-per-sec` | `COOP_STATE_KB_PER_SEC` | 1024 |
| New worlds within an hour | `--new-worlds-per-hour` | `COOP_NEW_WORLDS_PER_HOUR` | 360 |
| The same from one public address | `--new-worlds-per-address` | `COOP_NEW_WORLDS_PER_ADDRESS` | 20 |
| Players one world remembers | `--max-known-players` | `COOP_MAX_KNOWN_PLAYERS` | 1024 |
| New players one world remembers within an hour | `--new-players-per-hour` | `COOP_NEW_PLAYERS_PER_HOUR` | 500 |
| Seconds without any sign of life before a player is dropped | `--silence-secs` | `COOP_SILENCE_SECS` | 60 |

- **Too fast**: a connection over a rate is read more slowly, not closed. Four seconds' worth may
  come at once. Every further 32 players in a world allow its connections as much again.
- **Too far behind**: a player whose line can't take what the others do is disconnected when 32768
  messages or 8 MiB wait for them. If others flooded them (more than 1000 messages or 64 KB a second
  each, for all that time), those go instead. If many did it together, each with less, they stay, but what
  the largest of them sent is left out for that player. Nobody goes for what others can make their
  game send (answers to blows and knocks, anything meant for one player): what is over the same rate is left out.
- **Too much for a zone**: of one player at most 1024 blows and the like wait for the zone's next step (there are 60 a second); it settles 400
  blows a second of each, 2000 at once. More are left out. There is always room for everybody else's.
- **New worlds** beyond the limit are refused with a sentence; worlds that exist (also only in memory,
  with `--no-store`) are never affected. The hour's number may come at once and then grows back
  evenly.
- **By address** only visitors from the internet are counted (IPv6 by the /64), not those from this machine, a
  private network or a carrier's or mesh VPN's (100.64.0.0/10), as many players may share those. So a proxy on
  the same machine or beside it needs no setting. If yours, or a CDN, connects from **public** addresses, all your
  players count as one visitor: set the three limits per address to `0`. Headers such as `X-Forwarded-For` are
  not looked at, since anybody can write them.
- **Joins** over the limit wait up to 5 s, then the connection is closed. 300 may come at once.
- **Silence**: the server pings; the game answers from a thread of its own, also while it is minimised or
  loading. A computer that sleeps for longer is dropped and has to reconnect.
- Everything before the welcome (request, hello, proof, password) must be done within 15 s, each
  step within 10 s. WebSocket messages may have 256 KiB; events 8 KiB, or 64 KiB for trades, lodgings
  and tunes (larger ones are not passed on). More than 64 undecodable messages end the connection.
- Out of file descriptors, the server waits (up to a second between tries), says so in the log every
  30 s and accepts again when there are some. Each connection takes one: for more than about a
  thousand raise the system's limit too (`ulimit -n`, `LimitNOFILE=` in systemd).

What a stranger can make it store is limited too ([WORLD_STORE.md](WORLD_STORE.md#files)): `--max-worlds`
worlds, each with at most about 12 MB for players and goods, 4 MB for zones that aren't the game's
own, 20 KB for each of the known players' lodgings and 350 KB for each of the game's 40 zones: some
50 MB, and up to five times as much with the backups, if somebody fills all of it on purpose. World codes become folder names of `a-z 0-9 _ -` only. On
a server open to everybody, a patient stranger can still use up the number of worlds;
`--expire-days`, a higher `--max-worlds` or fewer new worlds an hour help.

## What it costs

Measured with fake players who walk up to foes and strike them, on a shared 4-core machine that also ran the players:

| Players | CPU, of one core | Memory |
| --- | --- | --- |
| 8 zones with 2 players each | 7-9% (1% a zone) | 12 MiB |
| 4 zones with 8 each | 11-12% (3% a zone) | 12 MiB |
| 42 zones with 1 each | 22-25% (0.6% a zone) | 17 MiB |
| 30 in one zone | 11-12% | 11 MiB |
| 100 in 25 worlds of 4 | 31-35% | 16 MiB |

A step of a zone takes 0.02-0.04 ms on average, and 99 of 100 less than 0.1 ms; there is time for 16 ms. A blow is answered after 8 ms on
average, at most about 18 ms, plus the way there and back. A zone takes 0.15-0.5 MiB. Measure yours:

```sh
cargo build --release -p coop-server --bin coop-server --example load --example crowd --example soak
target/release/examples/load target/release/coop-server            # many zones; its own server
target/release/examples/load target/release/coop-server 10 4 60    # 10 zones of 4 for a minute
```

On a running server `RUST_LOG=info,zones=debug` logs every ten seconds how long steps take, `RUST_LOG=info,zone=debug` everything that
happens in the zones (much). `--sim-flags` (`COOP_SIM_FLAGS`) hands the simulation options of the game's own tests, such as
`"--all-elite --enemies=shellgrub"`: for tests only.
