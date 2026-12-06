#!/usr/bin/env bash
# SPDX-FileCopyrightText: Cadasto B.V.
# SPDX-License-Identifier: BUSL-1.1
# Why each failing case of a tx-ecosystem run failed, told by its structure
# alone, so a public log can carry it for a mode whose content is licensed.
#
#   scripts/checks/tx-ecosystem-structure.sh OUT TESTS
#   scripts/checks/tx-ecosystem-structure.sh --self-test
#
# OUT is the --out directory of scripts/checks/tx-ecosystem.sh (report.json,
# expected/, actual/, test.log and the server's log), TESTS the suite's tests/
# directory. For each failing case it prints the HTTP status the case wanted
# and the status of each request the server began and answered while the case
# ran (by the request line's time and latency_ms), the resourceType of
# both answers, the parameters the answer lacks or adds, the OperationOutcome
# issues as severity/code/tx-issue-type, and the element paths that differ,
# with counts where arrays differ in length, and for each parameter name
# whose count differs, its count in both answers.
#
# No value of an answer is printed. WHO's ICD-11 Terms of Use and License
# Agreement counts the codes, URIs, descriptions and terminology as the
# Classifications (1.1) and bars reproducing them in part without their codes
# and URIs (1.2.2 b and c, 1.2.3), so a log line carries none of them: a path
# is built from JSON member names, array positions, and parameter names drawn
# from the fixed list below, which holds only the names the FHIR operation
# definitions and the ecosystem IG define; any other name prints as its
# position. Issue codes print only when they are lower-case code tokens of
# IssueType or tx-issue-type form; HTTP statuses and counts are numbers.
# No specification governs this: our own design.
set -euo pipefail

# The parameter and part names a path may name: the inputs and outputs of the
# R5 OperationDefinitions of $lookup, $validate-code, $expand, $subsumes and
# $translate, their parts, and the ecosystem IG's additions (the `$translate`
# match's `normalized-concept`, comments and `noMap`, and the `error` output).
readonly NAMES='abstract activeOnly additionalUse attribute cause check-system-version classificationCode code codeA codeableConcept codeB codeSystem coding codingA codingB concept conceptMap conceptMapVersion context contextDirection count date default-to-latest-version dependency description designation display displayLanguage element equivalence error exclude-system excludeNested excludeNotForUI excludePostCoordinated filter force-system-version inactive includeDefinition includeDesignations inferSystem issues language lenient-display-validation match message name noMap normalized-code normalized-concept note offset originMap outcome post-coordination-metadata product property relationship result reverse source sourceCode sourceCodeableConcept sourceCoding sourceComment sourceConcept sourceScope status subproperty system system-version systemVersion targetCode targetCodeableConcept targetCoding targetComment targetScope targetSystem tx-resource url use used-codesystem used-supplement used-valueset useSupplement value valueSet valueSetVersion version warning-deprecated warning-draft warning-experimental warning-retired warning-withdrawn x-caused-by-unknown-system x-unknown-system'
# The most lines one case prints, so a long expansion cannot flood the log.
readonly MAX_LINES=30

# The jq program: diff(expected; actual) prints one line per difference.
read -r -d '' PROGRAM << 'JQ' || true
def safe_key: if test("^[A-Za-z][A-Za-z0-9_]{0,63}$") then . else "?" end;
def safe_code: if type == "string" and test("^[a-z][a-z0-9-]{0,40}$") then . else "?" end;
def marker: type == "string" and startswith("$") and endswith("$") and length > 1;
# An element the case may leave out: `$optional$`, or `$only$`, which gates it to
# one FHIR version or mode the report cannot see; an array of nothing else.
def optional: (type == "object" and (has("$optional$") or has("$only$")))
  or (type == "array" and length > 0 and all(.[]; type == "object" and (has("$optional$") or has("$only$"))));
def listed: . as $n | any($names[]; . == $n);
# A property list in canonical order: the suite's runner ignores property order
# (`tests/readme.md` of the suite, "Property order never matters either").
def unordered($p): if ($p | test("(^\\.expansion|\\.contains\\[[0-9]+\\])\\.property$"))
  then sort_by(if type == "object"
    then [(.code // "" | tostring), (with_entries(select(.key | startswith("$") | not)) | tojson)]
    else ["", tojson] end)
  else . end;
def tag($i): if type == "object" and (.name | type) == "string" and (.name | listed)
  then .name else "#\($i)" end;
def diff($e; $a; $p):
  if ($e | marker) then empty
  elif ($e | type) != ($a | type) then
    if $a == null then "missing \($p)" else "kind \($p) expected \($e | type) got \($a | type)" end
  elif ($e | type) == "object" then
    ($e["$optional-properties$"] // []) as $opt
    | (($e | keys[] | select(startswith("$") | not)) as $k
       | if ($a | has($k)) then diff($e[$k]; $a[$k]; "\($p).\($k | safe_key)")
         elif ($e[$k] | optional) or ($opt | index($k)) then empty
         else "missing \($p).\($k | safe_key)" end),
      ($a | keys[] | select(. as $k | $e | has($k) | not) | "extra \($p).\(safe_key)")
  elif ($e | type) == "array" then
    if ($p | test("(parameter|part)$")) then
      # Parameters and parts are matched by name and occurrence.
      ([$e | to_entries[] | {n: (.value.name // null), v: .value, i: .key}]) as $es
      | ([$a | to_entries[] | {n: (.value.name // null), v: .value, i: .key}]) as $as
      | ((($es | group_by(.n)[]) as $group
          | ($group[0].n) as $n
          | ([$as[] | select(.n == $n)]) as $match
          | ($group | to_entries[]) as $g
          | if $g.key < ($match | length) then
              diff($g.value.v; $match[$g.key].v; "\($p)[\($g.value.v | tag($g.value.i))]")
            elif ($g.value.v | optional) then empty
            else "missing \($p)[\($g.value.v | tag($g.value.i))]" end),
         (($as | group_by(.n)[]) as $group
          | ([$es[] | select(.n == $group[0].n)] | length) as $want
          | $group[$want:][] | . as $x | "extra \($p)[\($x.v | tag($x.i))]"))
    else
      ($e | unordered($p)) as $e | ($a | unordered($p)) as $a
      | (if ($e | length) != ($a | length) then "count \($p) expected \($e | length) got \($a | length)" else empty end),
        (range(0; [($e | length), ($a | length)] | min) as $i | diff($e[$i]; $a[$i]; "\($p)[\($i)]"))
    end
  elif $e != $a then "differs \($p)"
  else empty end;
def issues: [.. | objects | select(.resourceType? == "OperationOutcome") | .issue[]?
  | "\(.severity | safe_code)/\(.code | safe_code)/\([.details.coding[]? | select(.system? == "http://hl7.org/fhir/tools/CodeSystem/tx-issue-type") | .code][0] // "none" | safe_code)"]
  | sort | if length == 0 then "none" else join(",") end;
def names: [.parameter[]? | select(optional | not) | .name | select(type == "string" and listed)] | unique;
# How many top-level parameters of a listed name an answer holds, the case's
# optional ones left out: a count line survives the line cap that hides the
# `missing` and `extra` lines of a long answer.
def tally($n): [.parameter[]? | select(optional | not) | select(.name == $n)] | length;
($e[0]) as $e | ($a[0]) as $a
| "resourceType expected \($e.resourceType // "none" | safe_key) got \($a.resourceType // "none" | safe_key)",
  (($e | names) - ($a | names) | .[] | "parameter missing \(.)"),
  (($a | names) - ($e | names) | .[] | "parameter extra \(.)"),
  ((($e | names) + ($a | names) | unique)[] as $n
    | ($e | tally($n)) as $want | ($a | tally($n)) as $got
    | select($want != $got) | "count .parameter[\($n)] expected \($want) got \($got)"),
  "issues expected \($e | issues) got \($a | issues)",
  diff($e; $a; "")
JQ

# structure OUT TESTS: the report itself.
structure() {
  local out=$1 tests=$2 cases line
  cases="$(mktemp)"
  # The cases that failed, each with its response file and the status it wants.
  jq -r '.test[] | select(.action[0].operation.result == "fail") | .name' "$out/report.json" > "$cases.failed"
  jq -r '.suites[] | .name as $s | .tests[]
    | "\($s)/\(.name)\t\(.response // "")\t\(.["http-code"] // "2xx")"' "$tests/test-cases.json" > "$cases.defs"
  # When each case ran, by the runner's clock: group, case, start and end in
  # seconds of the day.
  awk '
    function secs(t,  h) { split(t, h, ":"); return h[1] * 3600 + h[2] * 60 + h[3] }
    / Group / { group = $NF }
    / Testing / { name = $4; sub(/:$/, "", name); start = secs($1) }
    / -- / { name = $4; sub(/:$/, "", name); print group "/" name "\t" start "\t" secs($1) }
    / Server version .* from \$versions/ { print "versions\t" secs($1) "\t" secs($1) }
  ' "$out/test.log" > "$cases.windows"
  # What the server answered, by its clock: when the answer was logged and
  # when the request began (the logged time less latency_ms), in seconds of
  # the day, with the status and the route.
  jq -r 'select(.message? == "request" and .status? != null)
    | (.timestamp | capture("T(?<h>[0-9]+):(?<m>[0-9]+):(?<s>[0-9.]+)")) as $t
    | (($t.h | tonumber) * 3600 + ($t.m | tonumber) * 60 + ($t.s | tonumber)) as $end
    | "\($end)\t\(.status)\t\(.route // "")\t\($end - ((.latency_ms // 0) | tonumber) / 1000)"' \
    "$out/server.log" 2> /dev/null > "$cases.requests" || true
  while IFS= read -r name; do
    local def response want expected actual statuses
    def="$(awk -F'\t' -v n="$name" '$1 == n' "$cases.defs")"
    response="$(cut -f2 <<< "$def")"
    want="$(cut -f3 <<< "$def")"
    [[ "$want" =~ ^[0-9x]{3}$ ]] || want="?"
    statuses="$(awk -F'\t' -v n="$name" '
      FILENAME ~ /windows$/ && $1 == "versions" { tv = $2 }
      FILENAME ~ /windows$/ && $1 == n { from = $2; to = $3 }
      FILENAME ~ /requests$/ { if (sv == "" && $3 ~ /\$versions$/) sv = $1; t[NR] = $1; s[NR] = $2; b[NR] = ($4 == "" ? $1 : $4) }
      END {
        # The two clocks differ by the runner'"'"'s time zone, a whole quarter hour.
        off = (tv != "" && sv != "") ? int((tv - sv) / 900 + (tv >= sv ? 0.5 : -0.5)) * 900 : 0
        # A request is the case'"'"'s when it began after the case started and was
        # answered before the case ended; the runner'"'"'s log truncates to the
        # millisecond, so its end may read up to 1 ms early.
        out = ""
        for (i in t) if (from != "" && b[i] + off >= from && t[i] + off <= to + 0.001 && s[i] ~ /^[0-9][0-9][0-9]$/ && !(s[i] in seen)) { seen[s[i]] = 1; out = out " " s[i] }
        print (out == "" ? " none" : out)
      }' "$cases.windows" "$cases.requests")"
    {
      echo "status expected $want got${statuses}"
      expected="$out/expected/$response"
      [[ -f "$expected" ]] || expected="$tests/$response"
      actual="$out/actual/$response"
      if [[ -z "$response" || ! -f "$expected" ]]; then
        echo "no expected answer recorded"
      elif [[ ! -f "$actual" ]]; then
        echo "no actual answer recorded"
      else
        jq -nr --argjson names "$(jq -cn --arg n "$NAMES" '$n | split(" ")')" \
          --slurpfile e "$expected" --slurpfile a "$actual" "$PROGRAM" 2> /dev/null \
          || echo "an answer is not JSON"
      fi
    } | awk '/^extra / { extra[++n] = $0; next } { print } END { for (i = 1; i <= n; i++) print extra[i] }' \
      | awk -v max="$MAX_LINES" 'NR <= max { print } END { if (NR > max) print NR - max " more differences" }' \
      | while IFS= read -r line; do echo "tx-ecosystem-structure: $name: $line"; done
  done < "$cases.failed"
  rm -f "$cases" "$cases".*
}

# The lines a report may print: fixed words, codes, numbers and paths, never a
# space-separated phrase of the answer. scripts/checks/tx-ecosystem-mode.sh
# admits these and withholds every other line.
readonly LINE='^tx-ecosystem-structure: [A-Za-z0-9._/-]+: (status expected ([0-9x]{3}|\?) got(( [0-9]{3})+| none)|resourceType expected [A-Za-z?]+ got [A-Za-z?]+|parameter (missing|extra) [A-Za-z-]+|issues expected [a-z0-9,/?-]+ got [a-z0-9,/?-]+|(differs|missing|extra) []A-Za-z0-9_.#?[-]*|kind []A-Za-z0-9_.#?[-]* expected [a-z]+ got [a-z]+|count []A-Za-z0-9_.#?[-]* expected [0-9]+ got [0-9]+|no (expected|actual) answer recorded|an answer is not JSON|[0-9]+ more differences)$'

self_test() {
  local work failed=0 report secret
  work="$(mktemp -d)"
  # shellcheck disable=SC2064 # expand $work now
  trap "rm -r -- '$work'" EXIT
  mkdir -p "$work/out/expected/icd-11" "$work/out/actual/icd-11" "$work/tests"
  # Every string a licensed answer could hold is planted with a marker the
  # output must never show: displays, designations, codes, URIs, a property
  # code, a parameter name outside the list, issue text and an extension URL.
  secret=Zqwho
  cat > "$work/tests/test-cases.json" << 'EOF'
{"suites":[{"name":"icd-11","tests":[
 {"name":"lookup-x","operation":"lookup","response":"icd-11/lookup-x-response.json"},
 {"name":"lookup-y","operation":"lookup","http-code":"4xx","response":"icd-11/lookup-y-response.json"},
 {"name":"lookup-z","operation":"lookup","response":"icd-11/lookup-z-response.json"},
 {"name":"translate-w","operation":"translate","response":"icd-11/translate-w-response.json"},
 {"name":"expand-v","operation":"expand","response":"icd-11/expand-v-response.json"}]}]}
EOF
  cat > "$work/out/report.json" << 'EOF'
{"test":[{"name":"icd-11/lookup-x","action":[{"operation":{"result":"fail","message":"Expected Zqwho display"}}]},
 {"name":"icd-11/lookup-y","action":[{"operation":{"result":"fail"}}]},
 {"name":"icd-11/lookup-z","action":[{"operation":{"result":"fail"}}]},
 {"name":"icd-11/translate-w","action":[{"operation":{"result":"fail"}}]},
 {"name":"icd-11/expand-v","action":[{"operation":{"result":"fail"}}]}]}
EOF
  cat > "$work/out/expected/icd-11/lookup-x-response.json" << 'EOF'
{"resourceType":"Parameters","parameter":[
 {"name":"code","valueCode":"Zqwho1A00"},
 {"name":"display","valueString":"Zqwho cholera due to Vibrio"},
 {"name":"system","valueUri":"http://id.who.int/icd/Zqwho/mms"},
 {"name":"designation","part":[{"name":"language","valueCode":"en"},{"name":"value","valueString":"Zqwho designation"}]},
 {"name":"property","part":[{"name":"code","valueCode":"ZqwhoAxis"},{"name":"value","valueString":"Zqwho value"}]},
 {"name":"ZqwhoParam","valueString":"Zqwho"},
 {"name":"version","valueString":"$version$","$optional$":true}]}
EOF
  cat > "$work/out/actual/icd-11/lookup-x-response.json" << 'EOF'
{"resourceType":"Parameters","parameter":[
 {"name":"code","valueCode":"Zqwho1A01"},
 {"name":"display","valueString":"Zqwho cholera"},
 {"name":"designation","part":[{"name":"language","valueCode":"en"},{"name":"value","valueString":"Zqwho other"}]},
 {"name":"designation","part":[{"name":"language","valueCode":"en"},{"name":"value","valueString":"Zqwho second"}]},
 {"name":"property","part":[{"name":"code","valueCode":"ZqwhoOther"}]},
 {"name":"ZqwhoExtra","valueString":"Zqwho"},
 {"name":"issues","resource":{"resourceType":"OperationOutcome","issue":[{"severity":"error","code":"invalid",
  "details":{"text":"Zqwho is not valid","coding":[{"system":"http://hl7.org/fhir/tools/CodeSystem/tx-issue-type","code":"invalid-display"}]},
  "extension":[{"url":"http://id.who.int/Zqwho","valueString":"Zqwho"}]}]}}]}
EOF
  cat > "$work/out/expected/icd-11/lookup-y-response.json" << 'EOF'
{"resourceType":"OperationOutcome","issue":[{"severity":"error","code":"not-found","details":{"text":"Zqwho unknown",
 "coding":[{"system":"http://hl7.org/fhir/tools/CodeSystem/tx-issue-type","code":"not-found"}]}}]}
EOF
  cat > "$work/out/actual/icd-11/lookup-y-response.json" << 'EOF'
{"resourceType":"Parameters","parameter":[{"name":"display","valueString":"Zqwho found"}],
 "Zqwho key with spaces":"Zqwho"}
EOF
  cat > "$work/out/expected/icd-11/translate-w-response.json" << 'EOF'
{"resourceType":"Parameters","parameter":[{"name":"match","part":[
 {"$only$":"version:4","name":"equivalence","valueCode":"equivalent"},
 {"$only$":"version:5","name":"relationship","valueCode":"equivalent"},
 {"name":"normalized-concept","valueCoding":{"system":"http://id.who.int/icd/release/11/mms","code":"Zqwho1A00"}}]}],
 "contained":[{"$optional$":true,"resourceType":"Basic","id":"Zqwho"}]}
EOF
  cat > "$work/out/actual/icd-11/translate-w-response.json" << 'EOF'
{"resourceType":"Parameters","parameter":[{"name":"match","part":[
 {"name":"equivalence","valueCode":"equivalent"}]}]}
EOF
  # The same properties declared and given in another order are no difference;
  # the case fails on its total alone.
  cat > "$work/out/expected/icd-11/expand-v-response.json" << 'EOF'
{"resourceType":"ValueSet","expansion":{"total":2,
 "property":[{"code":"ZqwhoB","uri":"http://id.who.int/Zqwho/b"},{"code":"ZqwhoA","uri":"http://id.who.int/Zqwho/a"}],
 "contains":[{"code":"Zqwho1A00","property":[{"code":"ZqwhoA","valueString":"Zqwho a"},{"code":"ZqwhoB","valueCode":"Zqwho"}]}]}}
EOF
  cat > "$work/out/actual/icd-11/expand-v-response.json" << 'EOF'
{"resourceType":"ValueSet","expansion":{"total":1,
 "property":[{"code":"ZqwhoA","uri":"http://id.who.int/Zqwho/a"},{"code":"ZqwhoB","uri":"http://id.who.int/Zqwho/b"}],
 "contains":[{"code":"Zqwho1A00","property":[{"code":"ZqwhoB","valueCode":"Zqwho"},{"code":"ZqwhoA","valueString":"Zqwho a"}]}]}}
EOF
  printf '%s\n' "10:00:00.000 INFO  Server version 4.3 from \$versions" "10:00:01.000 INFO  Group icd-11" \
    "10:00:01.100 INFO    Testing lookup-x: " "10:00:01.200 INFO     -- lookup-x: Fail (00:00:00.10)" \
    "10:00:01.300 INFO    Testing lookup-y: " "10:00:01.400 INFO     -- lookup-y: Fail (00:00:00.10)" \
    "10:00:01.500 INFO    Testing lookup-z: " "10:00:01.600 INFO     -- lookup-z: Fail (00:00:00.10)" \
    "10:00:01.700 INFO    Testing translate-w: " "10:00:01.800 INFO     -- translate-w: Fail (00:00:00.10)" \
    "10:00:01.900 INFO    Testing expand-v: " "10:00:02.000 INFO     -- expand-v: Fail (00:00:00.10)" > "$work/out/test.log"
  cat > "$work/out/server.log" << 'EOF'
{"timestamp":"2026-12-02T09:00:00.001Z","message":"request","route":"/r4b/$versions","status":200}
{"timestamp":"2026-12-02T09:00:01.150Z","message":"request","route":"/r4b/CodeSystem/$lookup","status":200,"latency_ms":10.0}
{"timestamp":"2026-12-02T09:00:01.205Z","message":"request","route":"/r4b/CodeSystem/$lookup","status":404,"latency_ms":3.0}
{"timestamp":"2026-12-02T09:00:01.290Z","message":"request","route":"/r4b/CodeSystem/$lookup","status":400,"latency_ms":2.0}
{"timestamp":"2026-12-02T09:00:01.350Z","message":"request","route":"/r4b/CodeSystem/$lookup","status":200,"latency_ms":10.0}
{"timestamp":"2026-12-02T09:00:01.520Z","message":"request","route":"/r4b/CodeSystem/$lookup","status":500,"latency_ms":40.0}
{"timestamp":"2026-12-02T09:00:01.8005Z","message":"request","route":"/r4b/ConceptMap/$translate","status":200,"latency_ms":50.0}
EOF
  report="$(structure "$work/out" "$work/tests")"
  check() {
    local line="$1"
    if ! grep -qxF -- "$line" <<< "$report"; then
      echo "  FAIL: no line [$line]" >&2
      failed=1
    fi
  }
  check "tx-ecosystem-structure: icd-11/lookup-x: status expected 2xx got 200"
  check "tx-ecosystem-structure: icd-11/lookup-x: parameter missing system"
  check "tx-ecosystem-structure: icd-11/lookup-x: parameter extra issues"
  check "tx-ecosystem-structure: icd-11/lookup-x: issues expected none got error/invalid/invalid-display"
  check "tx-ecosystem-structure: icd-11/lookup-x: differs .parameter[code].valueCode"
  check "tx-ecosystem-structure: icd-11/lookup-x: differs .parameter[designation].part[value].valueString"
  check "tx-ecosystem-structure: icd-11/lookup-x: missing .parameter[property].part[value]"
  check "tx-ecosystem-structure: icd-11/lookup-x: count .parameter[designation] expected 1 got 2"
  check "tx-ecosystem-structure: icd-11/lookup-x: count .parameter[system] expected 1 got 0"
  check "tx-ecosystem-structure: icd-11/lookup-y: status expected 4xx got 200"
  check "tx-ecosystem-structure: icd-11/lookup-y: resourceType expected OperationOutcome got Parameters"
  check "tx-ecosystem-structure: icd-11/lookup-y: issues expected error/not-found/not-found got none"
  check "tx-ecosystem-structure: icd-11/lookup-y: extra .?"
  check "tx-ecosystem-structure: icd-11/lookup-z: status expected 2xx got none"
  check "tx-ecosystem-structure: icd-11/lookup-z: no expected answer recorded"
  check "tx-ecosystem-structure: icd-11/translate-w: missing .parameter[match].part[normalized-concept]"
  # Each case lists only its own requests: the 404 answered just after
  # lookup-x ended, the 400 answered just before lookup-y began and the 500
  # that began before lookup-z did are no case's, and an answer the runner
  # logs within the same millisecond is still translate-w's.
  check "tx-ecosystem-structure: icd-11/translate-w: status expected 2xx got 200"
  # `$only$` gates a part to a version the report cannot see, and an array of
  # `$optional$` elements may be left out: neither is a difference.
  for quiet in "missing .parameter[match].part[relationship]" "missing .contained"; do
    if grep -qF "translate-w: $quiet" <<< "$report"; then
      echo "  FAIL: [$quiet] is reported" >&2
      failed=1
    fi
  done
  check "tx-ecosystem-structure: icd-11/expand-v: differs .expansion.total"
  if grep -qE "expand-v: (differs|missing|extra|count) .*property" <<< "$report"; then
    echo "  FAIL: a reordered property list is reported" >&2
    failed=1
  fi
  if grep -qiF "$secret" <<< "$report"; then
    echo "  FAIL: a planted WHO string reached the output:" >&2
    grep -iF "$secret" <<< "$report" >&2
    failed=1
  fi
  if grep -qvE "$LINE" <<< "$report"; then
    echo "  FAIL: a line outside the report's own forms:" >&2
    grep -vE "$LINE" <<< "$report" >&2
    failed=1
  fi
  if [[ "$failed" -ne 0 ]]; then
    printf '%s\n' "$report" >&2
    exit 1
  fi
  echo "tx-ecosystem-structure: self-test OK"
}

case "${1:-}" in
  --self-test) self_test ;;
  --line) printf '%s\n' "$LINE" ;;
  *)
    [[ $# -eq 2 ]] || { echo "usage: tx-ecosystem-structure.sh OUT TESTS | --self-test" >&2; exit 2; }
    structure "$1" "$2"
    ;;
esac
