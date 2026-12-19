#!/usr/bin/env bash
# Run from the repo root. Only disposable projects and loopback ports are used.
set -euo pipefail
umask 077
work=$(mktemp -d)
export NOTERA_DOMAIN=localhost HTTP_BIND=127.0.0.1:19082
export APP_KEY="base64:$(openssl rand -base64 32)"
export COMPOSE_PROJECT_NAME="notera-check-${work##*.}"
COMPOSE_PROJECT_NAME=${COMPOSE_PROJECT_NAME,,}
base=http://127.0.0.1:19082
export NOTERA_LAN_URL="$base"
fixture=fixtures/rehearsal.pdf
cleanup() {
    docker compose down -v
    rm -f "$work"/{login,library,backup.tar,cookies,download}
    rmdir "$work"
}
trap cleanup EXIT
start() {
    docker compose up -d --no-build
    for attempt in {1..60}; do
        if curl -fs "$base/login" >/dev/null; then return; fi
        sleep 1
    done
    docker compose logs
    exit 1
}
request() {
    curl -fsS -b "$work/cookies" -c "$work/cookies" "$base$1" "${@:2}"
}
token() {
    sed -n 's/.*name="_token" value="\([^"]*\)".*/\1/p' "$work/$1" | head -1
}

docker compose build app
start
export NOTERA_EMAIL=test@example.com NOTERA_PASSWORD="$(openssl rand -hex 18)"
docker compose exec -T -e NOTERA_EMAIL -e NOTERA_PASSWORD app notera db:seed --force
test "$(curl -s -o /dev/null -w '%{redirect_url}' "$base/")" = "$base/login"
test "$(curl -s -o /dev/null -w '%{http_code}' -H "Host: unrelated.invalid" "$base/")" = 400
request /login >"$work/login"
request /login -d "_token=$(token login)&email=$NOTERA_EMAIL&password=$NOTERA_PASSWORD"
request / >"$work/library"
request /pieces -d "_token=$(token library)&title=Etude&collection=Winter"
request / >"$work/library"
request /pieces/1/scores -F "_token=$(token library)" -F "score=@$fixture"
docker compose stop app
docker compose run --rm --no-deps -T app tar -C /app/storage -cf - . >"$work/backup.tar"
tar -tf "$work/backup.tar" | grep 'database.sqlite'
docker compose down -v
docker compose run --rm --no-deps -T app tar -C /app/storage -xf - <"$work/backup.tar"
start
request '/?q=winter' >"$work/library"
grep -q Etude "$work/library"
request /scores/1/files/1/download >"$work/download"
cmp "$fixture" "$work/download"
echo "HTTP origin and Compose volume restore passed."
