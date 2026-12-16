# Single-host Docker Compose evaluation

Use a private evaluation host with Docker Compose v2 and persistent disk. In tunnel mode Cloudflare terminates HTTPS. Compose serves HTTP on port 8000 and keeps secure session cookies for the public site. The app runs as UID 10001, applies pending SQLite migrations on startup and stores the database and originals in the same named volume. Run one app instance.

## Verify locally

Run `bash tests/compose.sh` from the repository root with Docker Compose v2, Bash, curl, tar and OpenSSL. It builds the release image, starts a disposable project on loopback port 19082, checks the HTTP origin, uploads a PDF, backs up the app volume, restores into a new volume and compares the download with the original. It removes the test containers and volumes on exit.

## Start

Use a fresh deployment directory with a stable Compose project name. Set these variables in the host's secret store or an untracked, owner-readable .env file. Keep the same key across restarts and restores.

- `APP_KEY` is a new key generated with `printf 'base64:'; openssl rand -base64 32`.
- `NOTERA_DOMAIN` is the bare hostname, with no scheme or path.
- `HTTP_BIND` defaults to `0.0.0.0:8000` on all IPv4 interfaces. Set it to `127.0.0.1:8000` for host-only access.

### Direct LAN testing

Set `NOTERA_LAN_URL=http://192.168.10.110:8000` in .env, substituting the exact address you open in your browser. Run `docker compose up -d`. Laravel uses that host for request validation and permits HTTP session cookies. Only use this on a trusted LAN because credentials and cookies travel in plaintext.

### Cloudflare Tunnel

Remove `NOTERA_LAN_URL` from .env and run `docker compose up -d` to restore hostname validation for `NOTERA_DOMAIN` and HTTPS-only cookies. The two modes are mutually exclusive.

Configure a [Cloudflare Tunnel HTTP service](https://developers.cloudflare.com/cloudflare-one/networks/connectors/cloudflare-tunnel/routing-to-tunnel/protocols/) for the public hostname. Use the Docker host's HTTP address as the service URL, for example `http://192.168.10.110:8000`. Preserve the public Host header. Test from the connector with `curl -fsS -H 'Host: notera.erikson.fi' http://192.168.10.110:8000/login`, substituting your own hostname and address.

The LAN hop carries plaintext. Use a trusted network and restrict the published port to the connector. Browse through the public HTTPS hostname. Remove any private DNS override pointing browsers directly at the Docker host. Shell exports override .env.

```bash
docker compose config --quiet
docker compose up -d --build
docker compose logs app
```

After the app reports successful startup, provision one account per command. Use an email address and a unique password. The seeder only creates users. Repeating an email fails.

```bash
read -rp 'Email: ' NOTERA_EMAIL
read -rsp 'Password: ' NOTERA_PASSWORD
export NOTERA_EMAIL NOTERA_PASSWORD
docker compose exec -T -e NOTERA_EMAIL -e NOTERA_PASSWORD app notera db:seed --force
unset NOTERA_EMAIL NOTERA_PASSWORD
```

## Backup and restore

Keep the application key separately. Back up before upgrading. The archive includes private originals, hashes, account records and sessions. Protect it like the live database. These commands use the app volume while the server is stopped. Use a new archive filename each time.

```bash
umask 077
docker compose stop app
docker compose run --rm --no-deps -T app tar -C /app/storage -cf - . > library.tar
tar -tf library.tar
docker compose start app
```

Restore a trusted archive into a **fresh** Compose project with the original key, same app version and a new empty volume. Keep the previous deployment stopped while using the same domain and ports.

```bash
docker compose build app
docker compose run --rm --no-deps -T app tar -C /app/storage -xf - < library.tar
docker compose up -d
```

Sign in, find a known collection and compare downloaded originals against their pre-backup hashes. Retain the previous copy until verification succeeds. The app retains files indefinitely in this initial version. Stopping containers leaves volumes in place. Removing volumes destroys library data. Decide on a deletion policy, backup expiry and recovery procedures before onboarding external users.
