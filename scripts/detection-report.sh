#!/usr/bin/env bash

set -euo pipefail
source "$(dirname "$0")/_lib.sh"

if [[ $# -lt 2 ]]; then
  log_error "usage: $0 BROWSER_BINARY OUT_DIR [PROFILE ...]"
  exit 1
fi

BIN="$1"
OUT="$2"
shift 2

read -r -a cosmium_cli <<< "${COSMIUM_CLI:-cosmium}"
read -r -a host_flags <<< "${DETECTION_FLAGS:-}"
host_label="${HOST_LABEL:-$(uname -sm)}"

profiles=("$@")
if [[ ${#profiles[@]} -eq 0 ]]; then
  for f in "${COSMIUM_ROOT}"/profiles/*.json; do
    name="$(basename "${f}" .json)"
    [[ "${name}" == "schema" ]] || profiles+=("${name}")
  done
fi

flag_args=()
for f in ${host_flags[@]+"${host_flags[@]}"}; do
  flag_args+=(--flag "${f}")
done
headful=()
if [[ -n "${DISPLAY:-}" ]]; then
  headful=(--headful)
fi

mkdir -p "${OUT}"
completed=0
for p in "${profiles[@]}"; do
  log_info "Running detection sites with ${p}"
  if "${cosmium_cli[@]}" test stealth --profile "${p}" --binary "${BIN}" --json \
    ${headful[@]+"${headful[@]}"} ${flag_args[@]+"${flag_args[@]}"} > "${OUT}/${p}.json" 2> "${OUT}/${p}.log"; then
    completed=$((completed + 1))
  else
    log_warn "The run with ${p} failed. Last lines of ${OUT}/${p}.log:"
    tail -n 5 "${OUT}/${p}.log" >&2 || true
  fi
done

browser_version="$("${BIN}" --version 2>/dev/null || echo unknown)"
python3 - "${OUT}" "${browser_version}" "${host_label}" "${profiles[@]}" <<'PY'
import json, sys, datetime, pathlib
out, version, host, profiles = pathlib.Path(sys.argv[1]), sys.argv[2], sys.argv[3], sys.argv[4:]
icons = {"Pass": "pass", "Warn": "warn", "Fail": "FAIL"}
rows, details, targets = [], [], []
for p in profiles:
    try:
        results = json.loads((out / f"{p}.json").read_text())
    except (OSError, ValueError):
        results = []
    by_target = {r["target"]: r for r in results}
    for t in by_target:
        if t not in targets:
            targets.append(t)
    rows.append((p, by_target))
    for r in results:
        details.append(f"| {p} | {r['target']} | {icons.get(r['verdict'], r['verdict'])} | {r['detail'].replace('|', '/')} |")
lines = [
    "# Detection report",
    "",
    f"- Date: {datetime.date.today().isoformat()}",
    f"- Browser: {version}",
    f"- Host: {host}",
    "",
    "| Profile | " + " | ".join(targets) + " |",
    "|---|" + "---|" * len(targets),
]
for p, by_target in rows:
    cells = [icons.get(by_target[t]["verdict"], "?") if t in by_target else "no result" for t in targets]
    lines.append(f"| {p} | " + " | ".join(cells) + " |")
lines += ["", "| Profile | Site | Result | Detail |", "|---|---|---|---|", *details, ""]
(out / "report.md").write_text("\n".join(lines))
print("\n".join(lines))
PY
log_ok "Wrote ${OUT}/report.md"
if [[ ${completed} -eq 0 ]]; then
  log_error "No profile run completed. Check COSMIUM_CLI and the logs in ${OUT}."
  exit 1
fi
