# The public speed and footprint figures from one set of ferroterm-bench
# records (jq -n: every input file is one record, named by input_filename).
# $target selects the output: "readme" (the README's markdown table), "book"
# (the same with absolute links), or "site" (the figures the website draws, as
# JSON). Units fit the value: seconds, milliseconds, or microseconds; GB, MB,
# or KB.
def duration(ms):
  if ms == null then "n/a"
  elif ms >= 1000 then ((ms / 10 | round) / 100 | tostring) + " s"
  elif ms >= 1 then ((ms * 100 | round) / 100 | tostring) + " ms"
  else ((ms * 1000 | round) | tostring) + " µs"
  end;
def bytes(b):
  if b == null then "n/a"
  elif b >= 1000000000 then ((b / 10000000 | round) / 100 | tostring) + " GB"
  elif b >= 1000000 then ((b / 1000000) | round | tostring) + " MB"
  else ((b / 1000) | round | tostring) + " KB"
  end;
def count(n): (n // 0) | tostring | [match("\\d{1,3}(?=(\\d{3})*$)"; "g").string] | join(",");
def op(r; name): (r.latency[] | select(.[0] == name) | .[1]) // null;
def p50(r; name): (op(r; name)) as $o | if $o == null then "n/a" else duration($o.p50_ms) end;
def build(r): if r.ingest == null then "n/a" else duration(r.ingest.seconds * 1000) end;
def build_rss(r): if r.ingest == null then "n/a" else bytes(r.ingest.peak_rss_bytes) end;
# A SNOMED CT version is its edition URI; the release date after "/version/" is
# what a reader wants in a column.
def release(v): if v == null then "n/a" elif (v | contains("/version/")) then (v | split("/version/")[1]) else v end;
def same(key): (map(key) | unique | length) == 1;
def record_url(r): "https://github.com/FerroHEALTH/FerroTERM/blob/main/" + r.record;

def conditions($first):
  "Warm p50 over " + ($first.latency[0][1].warm_requests | tostring)
  + " HTTP round trips on one machine"
  + (if $first.machine.container then ", inside a Docker container" else "" end)
  + " (" + $first.machine.cpu + ", " + bytes($first.machine.memory_bytes) + ", "
  + $first.machine.os + "/" + $first.machine.arch + "), FerroTERM " + $first.ferroterm_version
  + " serving FHIR " + ($first.fhir | ascii_upcase) + ", taken " + ($first.taken_at | .[0:10]) + ".";

def readme($rows; $first; link):
  [
    "| Code system | Release | Concepts | Build | Peak build memory | Index on disk | Resident | `$lookup` | `$validate-code` | `$subsumes` | `$expand` (small) | `$expand` (large) | Search | Snowstorm |",
    "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|"
  ]
  + ($rows | map(
      "| [" + .system + "](" + link + ")"
      + " | " + release(.system_version)
      + " | " + count(.concepts)
      + " | " + build(.)
      + " | " + build_rss(.)
      + " | " + bytes(.artifact_bytes)
      + " | " + bytes(.rss_warm_bytes)
      + " | " + p50(.; "lookup")
      + " | " + p50(.; "validate-code")
      + " | " + p50(.; "subsumes")
      + " | " + p50(.; "expand-small")
      + " | " + p50(.; "expand-large")
      + " | " + p50(.; "search")
      + " | " + (.comparison // "not run")
      + " |"))
  + [
    "",
    conditions($first) + " The records are under `bench/records/`; the [benchmarks page](https://ferroterm.eu/benchmarks.html) has the method, the cold and tail latencies, and how to reproduce a record."
  ];

# The figures as the website draws them (website/site/measured.json): the
# conditions once, then per system its footprint and, per operation, the cold
# request and the warm tail. null is what no record holds.
def text(v): if v == "n/a" then null else v end;
def site($rows; $first):
  {
    conditions: conditions($first),
    warm_requests: $first.latency[0][1].warm_requests,
    machine: {
      cpu: $first.machine.cpu,
      memory: (($first.machine.memory_bytes / 1000000000 | round | tostring) + " GB"),
      container: $first.machine.container
    },
    version: $first.ferroterm_version,
    fhir: ($first.fhir | ascii_upcase),
    taken: $first.taken_at[0:10],
    systems: ($rows | map({
      name: .system,
      record: .record,
      release: text(release(.system_version)),
      concepts: count(.concepts),
      build: text(build(.)),
      build_memory: text(build_rss(.)),
      disk: bytes(.artifact_bytes),
      ready: duration(.ready_seconds * 1000),
      memory_open: bytes(.rss_open_bytes),
      memory_warm: bytes(.rss_warm_bytes),
      latency: (.latency | map({key: .[0], value: (.[1] | if . == null then null else {
        cold: duration(.cold_ms), p50: duration(.p50_ms), p95: duration(.p95_ms), p99: duration(.p99_ms)
      } end)}) | from_entries),
      comparison: .comparison
    }))
  };

[inputs | . + {record: input_filename}] |
if (same(.machine) and same(.ferroterm_version) and same(.fhir)) | not then
  error("the records come from more than one machine, FerroTERM version, or FHIR version")
else
  (group_by(.system) | map(max_by(.taken_at)) | sort_by(.system)) as $rows |
  ($rows[0]) as $first |
  (if $target == "readme" then readme($rows; $first; .record)
   elif $target == "book" then readme($rows; $first; record_url(.))
   elif $target == "site" then [site($rows; $first)]
   else error("unknown target " + $target) end) | .[]
end
