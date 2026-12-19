#!/usr/bin/env bash
# Run after cargo build, from the repository root. Uses only disposable data.
set -euo pipefail
target=${CARGO_TARGET_DIR:-"$PWD/target"}
binary="$target/debug/notera"
fixture="$PWD/fixtures/rehearsal.musicxml"
pdf="$PWD/fixtures/rehearsal.pdf"
unset APP_KEY NOTERA_DEV_LOGIN_EMAIL NOTERA_LOGIN_EMAIL NOTERA_LOGIN_NETWORKS
repo="$PWD"
export APP_ENV=local APP_DEBUG=true DB_CONNECTION=sqlite SESSION_DRIVER=database
export DATABASE_URL="sqlite://storage/app/database.sqlite?mode=rwc"
APP_BASE_PATH="$(mktemp -d "$target/smoke.XXXXXXXX")"
export APP_BASE_PATH
export SERVER_HOST=127.0.0.1 SERVER_PORT=18047
export APP_URL="http://$SERVER_HOST:$SERVER_PORT"
cp -r resources .env.example "$APP_BASE_PATH/"
cd "$APP_BASE_PATH"
echo "Trial data and logs in $PWD"
mkdir -p storage/app
if [[ ${NOTERA_TEST_OMR:-0} == 1 ]]; then
    mkdir engines
    export PATH="$PWD/engines:$PATH" OMR_FIXTURE="$PWD/recognized-fixture.musicxml"
    sed '0,/<\/attributes>/s|</attributes>|</attributes><sound tempo="84"/>|' "$fixture" >"$OMR_FIXTURE"
    cat >engines/audiveris <<'SH'
#!/bin/sh
sleep 1
if test -f "$OMR_FIXTURE.audiveris"; then
    cp "$OMR_FIXTURE.audiveris" input.xml
else
    echo '<score-partwise/>' >input.xml
fi
SH
    cat >engines/homr <<'SH'
#!/bin/sh
test -s "$2" && cp "$OMR_FIXTURE" input.musicxml
SH
    chmod +x engines/audiveris engines/homr
fi
if [[ ${NOTERA_BROWSER_TEST:-0} == 1 ]]; then
    ln -s "$repo/public" public
else
    mkdir -p public
fi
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
deployed=$(grep -o 'data-seconds="[0-9]*"' login)
stop
start
grep -qF "$deployed" login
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
request /pieces/1/scores -D headers -F "_token=$(token library)" -F "score=@$pdf"
grep -qi 'location: /scores/1?recognizing=1' headers
if [[ ${NOTERA_TEST_OMR:-0} == 1 ]]; then
    test "$(request /scores/1/files/2/recognition)" = pending
    request "/scores/1/files/2" >reader
    grep -q 'id="recognition"' reader
    for attempt in {1..50}; do
        [[ $(request /scores/1/files/2/recognition) == pending ]] || break
        sleep .1
    done
    test "$(request /scores/1/files/2/recognition)" = 3
fi
request "/scores/1/files/1" >reader
request /scores/1/files/1/revisions -d "_token=$(token reader)&operation=transpose&parent=0&interval=2"
request /scores/1/files/1/revisions -d "_token=$(token reader)&operation=select&parent=0"
request /scores/1/files/1/revisions -d "_token=$(token reader)&operation=pitch&parent=0&note=0&interval=1"
request /scores/1/files/1/position -d "_token=$(token reader)&revision=2&page=1&note=4"
stop
tar -cf backup.tar storage
mv storage original
tar -xf backup.tar
start
request '/?q=winter' >library
# The changed template becomes part of the next deployment.
updated=$(grep -o 'data-seconds="[0-9]*"' library)
test "$updated" != "$deployed"
grep -q Etude library
request /scores/1/files/1/download >download
cmp "$fixture" download
request /scores/1 >reader
grep -q 'data-source="/scores/1/files/1/revisions/2"' reader
grep -q 'data-page="1" data-note="4"' reader
request /scores/1/files/1/revisions/1 >transpose.musicxml
request /scores/1/files/1/revisions/2 >pitch.musicxml
grep -q '<fifths>2</fifths>' transpose.musicxml
grep -q '<step>C</step><alter>1</alter>' pitch.musicxml
grep -q '/scores/1/files/2/preview' library
request /scores/1/files/2/preview -D headers >preview
grep -qi '^content-type: application/pdf' headers
grep -qi '^content-disposition: inline' headers
cmp "$pdf" preview
if [[ ${NOTERA_TEST_OMR:-0} == 1 ]]; then
    grep -q 'rehearsal (homr).musicxml' library
    request /scores/1/files/3/download >recognized.musicxml
    cmp "$OMR_FIXTURE" recognized.musicxml
    grep -q 'Rerun recognition for rehearsal.pdf' library
    endpoint=/scores/1/files/2/recognition
    rerun() {
        request "$endpoint" -d "_token=$(token library)" -D retry-headers >/dev/null
        sed -n 's|^location: /scores/1/files/2?recognizing=1&run=\([a-f0-9]*\).*|\1|ip' retry-headers
    }
    wait_for_result() {
        for attempt in {1..60}; do
            result=$(request "$endpoint?run=$1")
            if [[ $result != pending ]]; then test "$result" = "$2"; return; fi
            sleep .1
        done
        return 1
    }
    sed -i 's/tempo="84"/tempo="96"/' "$OMR_FIXTURE"
    # Audiveris has the title but undercounts the first bar. homr has the rhythm.
    sed -e 's/Flute/Combined study/' -e '0,/<duration>2/s//<duration>1/' \
        -e '0,/<type>quarter/s//<type>eighth/' "$OMR_FIXTURE" >"$OMR_FIXTURE.audiveris"
    run=$(rerun)
    test "${#run}" = 32
    test "$(rerun)" = "$run"
    wait_for_result "$run" 4
    test "$(request "$endpoint")" = 4
    request /scores/1/files/4/download >rerun.musicxml
    python3 - <<'PYTEST'
import xml.etree.ElementTree as ET
score = ET.parse("rerun.musicxml")
assert score.findtext(".//part-name") == "Combined study"
assert score.findtext(".//note/duration") == "2"
assert score.findtext(".//note/type") == "quarter"
PYTEST
    request / >combined-library
    grep -q 'rehearsal (Audiveris + homr).musicxml' combined-library
    mv "$OMR_FIXTURE.audiveris" saved-audiveris
    mv "$OMR_FIXTURE" saved-fixture
    failed=$(rerun)
    test "$failed" != "$run"
    wait_for_result "$failed" unavailable
    mv saved-fixture "$OMR_FIXTURE"
    test "$(request "$endpoint")" = 4
    request /scores/1/files/3/download >earlier.musicxml
    cmp recognized.musicxml earlier.musicxml
    cp recognized.musicxml "$OMR_FIXTURE"
    request /scores/1/files/2/download >original.pdf
    cmp "$pdf" original.pdf
fi
if [[ ${NOTERA_BROWSER_TEST:-0} == 1 ]]; then
    TEST_PASSWORD="$password" node "$repo/tests/reader.mjs"
fi
python3 - <<'PY'
import sqlite3, hashlib
with sqlite3.connect("storage/app/database.sqlite") as db:
    assert db.execute("SELECT checksum FROM scores WHERE id = 1").fetchone()[0] == hashlib.sha256(open("download","rb").read()).hexdigest()
    db.execute("UPDATE sessions SET last_activity = 0")
PY
test "$(request /scores/1/files/1/download -o /dev/null -w '%{http_code}')" = 302
echo 'Verified CSRF, login, restored branches, metadata and bytes, SHA-256 and session expiry.'
