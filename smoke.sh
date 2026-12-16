#!/usr/bin/env bash
# Run after cargo build, from the repository root. Uses only disposable data.
set -euo pipefail
target=${CARGO_TARGET_DIR:-"$PWD/target"}
binary="$target/debug/notera"
fixture="$PWD/fixtures/rehearsal.musicxml"
unset APP_KEY
export APP_ENV=local APP_DEBUG=true DB_CONNECTION=sqlite SESSION_DRIVER=database
export DATABASE_URL="sqlite://storage/app/database.sqlite?mode=rwc"
APP_BASE_PATH="$(mktemp -d "$target/smoke.XXXXXXXX")"
export APP_BASE_PATH
export SERVER_HOST=127.0.0.1 SERVER_PORT=18047
export APP_URL="http://$SERVER_HOST:$SERVER_PORT"
cp -r resources .env.example "$APP_BASE_PATH/"
cd "$APP_BASE_PATH"
echo "Trial data and logs in $PWD"
mkdir -p storage/app public
"$binary" key:generate
"$binary" migrate
password=$(openssl rand -hex 18)
NOTERA_EMAIL=musician@example.com NOTERA_PASSWORD="$password" "$binary" db:seed

stop() {
    kill "$server" 2>/dev/null || true
    wait "$server" || true
}
start() {
    "$binary" >>server.log 2>&1 &
    server=$!
    trap stop EXIT
    for attempt in {1..50}; do
        kill -0 "$server" || { cat server.log; exit 1; }
        if curl -fs "$APP_URL/login" >login; then return; fi
        sleep 0.1
    done
    cat server.log
    exit 1
}
request() {
    curl -fsS -b cookies -c cookies "$APP_URL$1" "${@:2}"
}
token() {
    sed -n 's/.*name="_token" value="\([^"]*\)".*/\1/p' "$1" | head -1
}

start
echo 'reload-marker' >>resources/views/base.html
request /login >login
grep -q reload-marker login
test "$(curl -s -D rejected -o /dev/null -w '%{http_code}' -b cookies -d 'email=guest' "$APP_URL/login")" = 403
grep -qi "x-csrf-error: token-mismatch" rejected
request /login -d "_token=$(token login)&email=musician@example.com&password=$password"
request / >library
grep -q 'My scores' library
request /pieces -d "_token=$(token library)&title=Etude&collection=Winter"
request / >library
request /pieces/1/scores -F "_token=$(token library)" -F "score=@$fixture"
request / >library
grep -q 'rehearsal.musicxml' library
stop
tar -cf backup.tar storage
mv storage original
tar -xf backup.tar
start
request '/?q=winter' >library
grep -q Etude library
request /scores/1 >download
cmp "$fixture" download
python3 - <<'PY'
import sqlite3, hashlib
with sqlite3.connect("storage/app/database.sqlite") as db:
    assert db.execute("SELECT checksum FROM scores").fetchone()[0] == hashlib.sha256(open("download","rb").read()).hexdigest()
    db.execute("UPDATE sessions SET last_activity = 0")
PY
test "$(request /scores/1 -o /dev/null -w '%{http_code}')" = 302
echo 'Verified CSRF, login, restored metadata and bytes, SHA-256 and session expiry.'
