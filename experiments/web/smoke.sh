#!/usr/bin/env bash
# Run after cargo build, from experiments/web. Uses only disposable data.
set -euo pipefail
binary="$PWD/target/debug/notera-web-trial"
fixture="$PWD/../../fixtures/rehearsal.musicxml"
unset APP_KEY
export APP_ENV=local APP_DEBUG=true DB_CONNECTION=sqlite SESSION_DRIVER=database
export DATABASE_URL="sqlite://storage/app/database.sqlite?mode=rwc"
APP_BASE_PATH="$(mktemp -d "$PWD/target/smoke.XXXXXXXX")"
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
NOTERA_TRIAL_PASSWORD="$password" "$binary" db:seed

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
echo 'reload-marker' >>resources/views/login.html
request /login >login
grep -q reload-marker login
test "$(curl -s -D rejected -o /dev/null -w '%{http_code}' -b cookies -d 'email=guest' "$APP_URL/login")" = 403
grep -qi "x-csrf-error: token-mismatch" rejected
request /login -d "_token=$(token login)&email=musician@example.com&password=$password"
request / >library
grep -q 'My scores' library
request /scores -F "_token=$(token library)" -F "score=@$fixture"
request / >library
grep -q 'Download score 1' library
stop
start
request /scores/1 >download
cmp "$fixture" download
echo 'Verified template reload, CSRF, login, upload and byte-identical download after restart.'
