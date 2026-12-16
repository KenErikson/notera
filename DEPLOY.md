# Single-host Docker Compose evaluation

Use a private evaluation host with Docker Compose v2 and persistent disk. The app binds only to the Compose network. Caddy terminates HTTPS. The app runs as UID 10001, applies pending SQLite migrations on startup and stores the database and originals in the same named volume. Run one app instance.

## Verify locally

Run `bash tests/compose.sh` from the repository root with Docker Compose v2, Bash, curl, tar and OpenSSL. It builds the release image, starts a disposable project on loopback ports 19082 and 19445, verifies HTTPS against the test Caddy CA, uploads a PDF, backs up the app volume, restores into a new volume and compares the download with the original. It removes the test containers and volumes on exit.

## Start

Use a fresh deployment directory with a stable Compose project name. Set these variables in the host's secret store or an untracked, owner-readable .env file. Keep the same key across restarts and restores.

- `APP_KEY` is a new key generated with `printf 'base64:'; openssl rand -base64 32`.
- `NOTERA_DOMAIN` is the bare hostname, with no scheme or path. For automatic public certificates point its DNS to the host and make ports 80 and 443 reachable by Caddy.

For a loopback-only evaluation use `NOTERA_DOMAIN=localhost`, `HTTP_BIND=127.0.0.1:8080` and `HTTPS_BIND=127.0.0.1:8443`. Visit https://localhost:8443 directly. Caddy uses a local certificate authority for localhost.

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
