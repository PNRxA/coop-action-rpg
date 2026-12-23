# Hosting the relay server

The relay (`coop-server`) is a single small binary with no state on disk: it groups players
into worlds by world code and forwards their traffic (see [ARCHITECTURE.md](ARCHITECTURE.md)).
One server can hold any number of worlds. Players need its address; there are no accounts.

| Setting | Flag | Environment | Default |
| --- | --- | --- | --- |
| Bind address | `--bind` | `COOP_BIND` | `0.0.0.0` (all IPv4; use `::` for IPv4 + IPv6) |
| Port (TCP) | `--port` / `-p` | `COOP_PORT` | `7777` |
| Log level | | `RUST_LOG` | `info` (`debug` for per-connection detail) |

- **Health check:** `GET http://HOST:PORT/health` answers `200` with `ok` and the number of
  connected players. Any other plain HTTP request (a browser) gets a short `426` text saying
  what the port is for. `coop-server --healthcheck` runs that check against the local server
  and exits 0/1 (used by the Docker image, which has no shell or curl).
- **Shutdown:** Ctrl+C or SIGTERM (`docker stop`, systemd) stops accepting, closes every open
  connection with a WebSocket close frame (players see "server closed the connection" and keep
  playing solo) and exits within ~5 s.
- **Traffic:** while in a zone each player sends its state 20 times a second and the zone's
  authority sends enemy snapshots 15 times a second; the server forwards them to the others in
  the zone, at full rate only between players near each other (far or idle players less often,
  far enemies not at all) and bundled into one message per flush. About 4-10 KB/s per player
  for parties of 2-8, ~22 KB/s in a 30-player crowd in one zone ([COOP.md](COOP.md#scale)).
  `--plain-relay` (`COOP_PLAIN_RELAY`) turns that off for comparisons.
- **Security:** the server trusts clients (it is a relay, not a referee) and has no passwords:
  anyone who knows the address and a world code can join that world. Use an unusual world code
  if you share a public server.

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
Without compose: `docker build -t coop-server . && docker run -d --restart unless-stopped -p 7777:7777 coop-server`.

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
Environment=RUST_LOG=info

[Install]
WantedBy=multi-user.target
```

`sudo systemctl enable --now coop-server`, logs with `journalctl -u coop-server -f`.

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

Offers change; check the provider's current terms. The relay needs a long-lived **WebSocket /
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

## Limits

The relay protects itself from broken or hostile clients: at most `--max-connections`
(`COOP_MAX_CONNECTIONS`, default 1024) connections at once (more are closed immediately), WebSocket
messages up to 256 KiB, a client that sends more than 64 undecodable messages or falls more than
8192 messages / 8 MiB behind on reliable traffic is disconnected, and a connection must say
hello within 10 s. Measured with `cargo run --release -p coop-server --example soak` on a shared
4-core machine: 100 clients (25 worlds of 4) used about 18% of one core and 8 MiB; 400 clients
(50 worlds of 8) about 50% of one core and 16 MiB.
