# MTDash

Self-hosted, read-only RouterOS 7 and home network monitoring. Rust, SQLite and Svelte. **Early preview** · [По-русски](docs/ru.md)

![MTDash demo](docs/demo.png)

## Try it

Run `docker compose up --build -d` with recent Docker Compose or build locally with Node 26 and current stable Rust.

```sh
(cd ui && npm ci && npm run build)
cargo run --release
```

Open http://127.0.0.1:8787. Without MT_CONFIG the UI generates synthetic data and sends no probes. Release builds embed ui/dist. Rebuild Rust after changing the UI.

## Monitor your own network

1. Create a dedicated [RouterOS REST](https://manual.mikrotik.com/docs/developer-guides/rest-api/) user with only read and rest-api policies. Restrict its source address to the collector. Enable www-ssl with a trusted certificate matching the router hostname. Keep management services private.
2. Run the following in the project directory.

```sh
mkdir -p config
cp targets.example.json config/targets.json
cp .env.example .env
chmod 600 .env
openssl rand -hex 32
```

3. Put the generated secret into MT_KEY in .env. Set ROUTER_PASSWORD. For a private CA, place its public PEM in config/router.pem and enable MT_CA. Optional BOT_TOKEN and CHAT_ID enable Telegram messages. These are plaintext server secrets. Keep them out of source control and restrict host access.
4. Edit config/targets.json. Give every target a unique stable name. Add routers with separate password_env names, actual WAN interfaces and matching environment variables. Remove unused examples. TCP requires host:port. DNS uses the system resolver. HTTPS measures time to response headers. Router latency includes REST processing. All probes originate on the MTDash host.
5. Run `docker compose up -d --build --force-recreate`. Enter MT_KEY in the browser. Native builds read exported environment variables directly, so adjust /config paths accordingly. For LAN access use an HTTPS reverse proxy. Never expose the HTTP listener publicly.

## Behavior and limits

Three failed samples open an incident and two successful ones close it. Click an event to inspect the surrounding hour. The graph shows historical averages with historical headline averages in incident mode. Select a row in the incident comparison to switch targets without losing the time window. The network diagram represents probe paths from MTDash, not physical cabling. Success percentage counts recorded attempts only. Downtime during collector restarts is unknown. Raw samples are kept for 30 days, closed incidents for 365 days. The UI lists the last 200 events. Removed targets may retain their last snapshot. SQLite contains LAN identifiers. Protect the volume. Telegram retries queued messages after reconnecting.

## RouterOS container (experimental)

Build for your CPU using e.g. `docker buildx build --platform linux/arm64 -t mtdash --output type=docker,dest=/tmp/mtdash.tar .`. Follow the [container guide](https://manual.mikrotik.com/docs/containers/) for device mode, package, isolated VETH, routing and image import. Mount external storage at /data writable by UID 10001 and config at /config. Supply the same environment variables through container settings. Restrict TCP 8787 to a trusted TLS proxy. Increase seconds per target to 30 or more to reduce writes. Hardware support and image compatibility have not been verified. A separate server can observe router reboots.

MIT. Independent project, unaffiliated with MikroTik.

### Setup wizard

Open **Setup** in demo mode to create a fresh targets.json locally, including multiple routers and optional TCP, DNS and HTTPS targets. Review validates the form only. The wizard never requests passwords or writes server files. Back up your existing configuration before replacing it and follow the on-screen Compose instructions. Check Network after restart for connection diagnostics.

Run `cargo build --locked && python3 tests/router.py` after building the UI to test a local HTTPS RouterOS fixture with Python 3 and OpenSSL.

### Live traffic map

![Demo traffic map](docs/traffic.png)

Select **Traffic**. Enable **IPv4 connections** per router in Setup or set `"flows": true` and restart. Opt-in polling reads the RouterOS IPv4 connection table every ten seconds. Monitor router load. Snapshots stay in memory and are visible to authenticated dashboard users. The table shows up to 100 active groups. The diagram shows eight leading endpoint pairs. Select either endpoint to filter, or compare original and reply rates. The largest increase compares consecutive complete snapshots.

These are connection endpoints, not traceroute hops or verified website identities. Demo service names are synthetic. Short-lived or untracked connections may be absent.
