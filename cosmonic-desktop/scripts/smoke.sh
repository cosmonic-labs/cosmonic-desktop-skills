#!/usr/bin/env bash
# Token-cheap smoke test for a deployed Cosmonic Desktop workload.
# Usage: H=http://<name>.localhost.cosmonic.sh:8200 ./smoke.sh
# Add per-app assertions in the marked section. Exits non-zero if any check fails.
set -euo pipefail
H="${H:?set H to the app base URL, e.g. http://my-app.localhost.cosmonic.sh:8200}"
pass=0; fail=0

check() { # check "<desc>" "<expected-substr>" <curl-args...>
  local desc="$1" want="$2"; shift 2
  local got; got="$(curl -s "$@" || true)"
  if [[ "$got" == *"$want"* ]]; then echo "ok   $desc"; ((pass++))
  else echo "FAIL $desc (wanted '$want')"; ((fail++)); fi
}

code() { # code "<desc>" <expected> "<url>"
  local desc="$1" want="$2" url="$3"
  local got; got="$(curl -s -o /dev/null -w '%{http_code}' "$url" || true)"
  if [[ "$got" == "$want" ]]; then echo "ok   $desc ($got)"; ((pass++))
  else echo "FAIL $desc (got $got want $want)"; ((fail++)); fi
}

code "home 200"        200 "$H/"
code "unknown 404"     404 "$H/nope"
# ---- add per-app assertions here, e.g.: ----
# check "echo returns msg" '"message":"hi"' "$H/api/echo?msg=hi"

echo "---- $pass passed, $fail failed ----"
[[ "$fail" -eq 0 ]]
