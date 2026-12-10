#!/usr/bin/env bash

set -euo pipefail
source "$(dirname "$0")/_lib.sh"

BIN="${1:-${BUILD_OUT}/chrome}"
PROFILE="${2:-${COSMIUM_ROOT}/profiles/win11_rtx3060_en-us.json}"

if [[ ! -x "${BIN}" ]]; then
  log_error "Binary not executable: ${BIN}"
  exit 1
fi
if [[ ! -f "${PROFILE}" ]]; then
  log_error "Profile not found: ${PROFILE}"
  exit 1
fi

log_info "Binary:  ${BIN}"
log_info "Profile: ${PROFILE}"

probes=(
  "webdriver|navigator.webdriver === false|String(navigator.webdriver)|^false$"
  "webdriver_in|'webdriver' in navigator (still true, just value is false)|String('webdriver' in navigator)|^true$"
  "platform|navigator.platform matches profile|navigator.platform|^\${identity.navigator_platform}$"
  "languages|navigator.languages matches profile|JSON.stringify(navigator.languages)|^\${identity_languages_json}$"
  "hwconcurrency|hardwareConcurrency matches profile|String(navigator.hardwareConcurrency)|^\${hardware.hardware_concurrency}$"
  "devicememory|deviceMemory matches profile|String(navigator.deviceMemory)|^\${hardware.device_memory_gb}$"
  "ua_platform|userAgentData.platform matches profile|(await navigator.userAgentData.getHighEntropyValues(['platform'])).platform|^\${identity.client_hints.platform}$"
  "ua_arch|userAgentData.architecture matches profile|(await navigator.userAgentData.getHighEntropyValues(['architecture'])).architecture|^\${identity.client_hints.architecture}$"
  "ua_bitness|userAgentData.bitness matches profile|(await navigator.userAgentData.getHighEntropyValues(['bitness'])).bitness|^\${identity.client_hints.bitness}$"
  "ua_pv|userAgentData.platformVersion matches profile|(await navigator.userAgentData.getHighEntropyValues(['platformVersion'])).platformVersion|^\${identity.client_hints.platform_version}$"
  "ch_platform_header|Sec-CH-UA-Platform request header matches profile|(await (await fetch('/headers')).json())['sec-ch-ua-platform']|^\"\${identity.client_hints.platform}\"$"
  "webgl_vendor|UNMASKED_VENDOR_WEBGL matches profile|(()=>{const c=document.createElement('canvas').getContext('webgl');const e=c.getExtension('WEBGL_debug_renderer_info');return c.getParameter(e.UNMASKED_VENDOR_WEBGL);})()|^\${gpu.vendor}$"
  "webgl_renderer|UNMASKED_RENDERER_WEBGL matches profile|(()=>{const c=document.createElement('canvas').getContext('webgl');const e=c.getExtension('WEBGL_debug_renderer_info');return c.getParameter(e.UNMASKED_RENDERER_WEBGL);})()|^\${gpu.renderer}$"
  "webgl_no_swiftshader|WebGL renderer must NOT contain SwiftShader|(()=>{const c=document.createElement('canvas').getContext('webgl');const e=c.getExtension('WEBGL_debug_renderer_info');return c.getParameter(e.UNMASKED_RENDERER_WEBGL);})()|!SwiftShader"
  "media_devices|enumerateDevices returns >0 entries|(await navigator.mediaDevices.enumerateDevices()).length > 0 ? 'true' : 'false'|^true$"
  "voices|speechSynthesis returns >0 voices|String(speechSynthesis.getVoices().length > 0)|^true$"
  "timezone|Intl timezone matches profile|Intl.DateTimeFormat().resolvedOptions().timeZone|^\${locale.timezone}$"
  "screen_dpr|devicePixelRatio matches profile|String(window.devicePixelRatio)|^\${screen.device_pixel_ratio}$"
  "screen_w|screen.width matches profile|String(screen.width)|^\${screen.width}$"
  "screen_h|screen.height matches profile|String(screen.height)|^\${screen.height}$"
  "screen_avail_w|screen.availWidth matches profile|String(screen.availWidth)|^\${screen.avail_width}$"
  "screen_avail_h|screen.availHeight matches profile|String(screen.availHeight)|^\${screen.avail_height}$"
  "screen_avail_lte|availHeight must not exceed height|String(screen.availHeight <= screen.height)|^true$"
  "color_depth|screen.colorDepth matches profile|String(screen.colorDepth)|^\${screen.color_depth}$"
  "audio_sr|AudioContext sampleRate matches profile|String(new AudioContext().sampleRate)|^\${audio.sample_rate}$"
  "webgpu_adapter|requestAdapter() returns an adapter|String((await navigator.gpu.requestAdapter()) !== null)|^true$"
  "webgpu_fallback|adapter.info.isFallbackAdapter is false|String((await navigator.gpu.requestAdapter()).info.isFallbackAdapter)|^false$"
  "webgpu_vendor|adapter.info.vendor matches profile|(await navigator.gpu.requestAdapter()).info.vendor|^\${gpu.webgpu_adapter.vendor}$"
  "webgpu_tex2d|adapter.limits.maxTextureDimension2D matches profile|String((await navigator.gpu.requestAdapter()).limits.maxTextureDimension2D)|^\${gpu.webgpu_adapter.limits.maxTextureDimension2D}$"
  "webgpu_invocations|adapter.limits.maxComputeInvocationsPerWorkgroup matches profile|String((await navigator.gpu.requestAdapter()).limits.maxComputeInvocationsPerWorkgroup)|^\${gpu.webgpu_adapter.limits.maxComputeInvocationsPerWorkgroup}$"
  "webgpu_no_astc|adapter.features hides texture-compression-astc|String((await navigator.gpu.requestAdapter()).features.has('texture-compression-astc'))|^false$"
  "webgpu_no_experimental|adapter.features has no chromium-experimental features|String([...(await navigator.gpu.requestAdapter()).features].some(f => f.startsWith('chromium-experimental')))|^false$"
  "webgpu_feature_count|adapter.features size|String((await navigator.gpu.requestAdapter()).features.size)|^[0-9]+$"
  "webgpu_device|requestDevice() accepts the profile limit and an extra feature|(async () => { const a = await navigator.gpu.requestAdapter(); const d = await a.requestDevice({requiredLimits: {maxTextureDimension2D: a.limits.maxTextureDimension2D}, requiredFeatures: [...a.features]}); return d.limits.maxTextureDimension2D + ',' + d.features.size; })()|^\${gpu.webgpu_adapter.limits.maxTextureDimension2D},[0-9]+$"
  "webgpu_limit_error|requestDevice() above the profile limit gives the Dawn error|(async () => { const a = await navigator.gpu.requestAdapter(); try { await a.requestDevice({requiredLimits: {maxBufferSize: a.limits.maxBufferSize * 2}}); return 'resolved'; } catch (e) { return e.name + ': ' + e.message.split(String.fromCharCode(10))[0]; } })()|^OperationError: Failed to execute 'requestDevice' on 'GPUAdapter': Required limit \\([0-9]+\\) is greater than the supported limit \\(\${gpu.webgpu_adapter.limits.maxBufferSize}\\)\\.$"
  "webgpu_features_compile|every shown shader feature compiles|(async () => { const tests = {'shader-f16': 'enable f16; @compute @workgroup_size(1) fn main() { let h: f16 = 1.0h; }', 'dual-source-blending': 'enable dual_source_blending; @fragment fn main() -> @location(0) @blend_src(0) vec4f { return vec4f(1.0); }', 'primitive-index': 'enable primitive_index; @fragment fn main(@builtin(primitive_index) i: u32) -> @location(0) vec4f { return vec4f(f32(i)); }'}; const bad = []; for (const [f, code] of Object.entries(tests)) { const a = await navigator.gpu.requestAdapter(); if (!a.features.has(f)) { continue; } const d = await a.requestDevice({requiredFeatures: [f]}); const info = await d.createShaderModule({code}).getCompilationInfo(); if (info.messages.some(m => m.type === 'error')) { bad.push(f); } d.destroy(); } return bad.length ? 'fails: ' + bad.join(',') : 'ok'; })()|^ok$"
  "webgpu_force_fallback|forceFallbackAdapter returns null|String(await navigator.gpu.requestAdapter({forceFallbackAdapter: true}))|^null$"
)

regex_escape() {
  printf '%s' "$1" | sed 's/[][\\.^$*+?(){}|]/\\&/g'
}

resolve_mode() {
  local mode="$1"
  local expr="$2"
  local langs_json
  langs_json=$(jq -c '.locale.languages' "${PROFILE}")
  [[ "${mode}" == pattern ]] && langs_json=$(regex_escape "${langs_json}")
  expr="${expr//\$\{identity_languages_json\}/${langs_json}}"

  while [[ "${expr}" =~ \$\{([A-Za-z0-9_]+(\.[A-Za-z0-9_]+)*)\} ]]; do
    local path="${BASH_REMATCH[1]}"
    local val
    val=$(jq -r ".${path}" "${PROFILE}")
    [[ "${mode}" == pattern ]] && val=$(regex_escape "${val}")
    expr="${expr//\$\{${path}\}/${val}}"
  done
  echo "${expr}"
}

resolve() { resolve_mode literal "$1"; }
resolve_pattern() { resolve_mode pattern "$1"; }

tmp=$(mktemp -d)
trap 'rm -rf "${tmp}"' EXIT

cat > "${tmp}/probes.html" <<'EOF'
<!doctype html>
<html><head><meta charset="utf-8"><title>cosmium probes</title></head>
<body><pre id="out">running…</pre>
<script>
// Probes run sequentially, so one that never settles strands every probe
// after it and the page reports nothing at all. navigator.mediaDevices
// .enumerateDevices() does exactly that under --headless. Race each probe
// against a deadline so a hang is reported as one failed probe instead of
// taking the whole run down.
function withDeadline(p, ms) {
  return Promise.race([
    p,
    new Promise((_, reject) =>
      setTimeout(() => reject(new Error('probe timed out after ' + ms + 'ms')), ms)),
  ]);
}
async function run(probes) {
  const out = [];
  for (const [id, desc, expr] of probes) {
    try {
      const fn = new Function('return (async () => (' + expr + '))()');
      const v = await withDeadline(fn(), 3000);
      out.push(JSON.stringify({id, desc, value: String(v), error: null}));
    } catch (e) {
      out.push(JSON.stringify({id, desc, value: null, error: String(e)}));
    }
  }
  document.getElementById('out').textContent = out.join('\n');
  await fetch('/results', {method: 'POST', body: out.join('\n')});
}
run(__PROBES__);
</script>
</body></html>
EOF

js_probes="["
sep=""
for p in "${probes[@]}"; do
  IFS='|' read -r id desc expr expected <<< "${p}"
  expr_resolved=$(resolve "${expr}")
  js_probes+="${sep}[$(jq -Rn --arg s "${id}" '$s'),$(jq -Rn --arg s "${desc}" '$s'),$(jq -Rn --arg s "${expr_resolved}" '$s')]"
  sep=","
done
js_probes+="]"

sed -i.bak "s|__PROBES__|${js_probes}|" "${tmp}/probes.html"

python3 - "${tmp}" > "${tmp}/port" << 'PYEOF' &
import http.server, json, os, sys

root = sys.argv[1]

class Handler(http.server.SimpleHTTPRequestHandler):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, directory=root, **kwargs)

    def do_GET(self):
        if self.path != '/headers':
            return super().do_GET()
        body = json.dumps({k.lower(): v for k, v in self.headers.items()}).encode()
        self.send_response(200)
        self.send_header('Content-Type', 'application/json')
        self.send_header('Content-Length', str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_POST(self):
        length = int(self.headers.get('Content-Length', 0))
        with open(os.path.join(root, 'results.txt'), 'wb') as out:
            out.write(self.rfile.read(length))
        self.send_response(204)
        self.end_headers()

    def log_message(self, *args):
        pass

server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Handler)
print(server.server_address[1], flush=True)
server.serve_forever()
PYEOF
server_pid=$!
trap 'kill "${server_pid}" 2>/dev/null; rm -rf "${tmp}"' EXIT
for _ in $(seq 50); do
  [[ -s "${tmp}/port" ]] && break
  sleep 0.1
done
[[ -s "${tmp}/port" ]] || { log_error "Probe server did not start. Make sure python3 is installed."; exit 1; }
port=$(cat "${tmp}/port")

mapfile -t cosmium_flags < <(jq -r '
  [
    "--cosmium-platform=\(.identity.navigator_platform)",
    "--cosmium-ua-platform=\(.identity.client_hints.platform)",
    "--cosmium-ua-platform-version=\(.identity.client_hints.platform_version)",
    "--cosmium-ua-arch=\(.identity.client_hints.architecture)",
    "--cosmium-ua-bitness=\(.identity.client_hints.bitness)",
    "--cosmium-languages=\(.locale.languages | join(","))",
    "--cosmium-timezone=\(.locale.timezone)",
    "--cosmium-hardware-concurrency=\(.hardware.hardware_concurrency)",
    "--cosmium-device-memory=\(.hardware.device_memory_gb)",
    "--cosmium-max-touch-points=\(.hardware.max_touch_points)",
    "--cosmium-color-depth=\(.screen.color_depth)",
    "--cosmium-screen-width=\(.screen.width)",
    "--cosmium-screen-height=\(.screen.height)",
    "--cosmium-avail-width=\(.screen.avail_width)",
    "--cosmium-avail-height=\(.screen.avail_height)",
    "--cosmium-avail-left=\(.screen.avail_left)",
    "--cosmium-avail-top=\(.screen.avail_top)",
    "--cosmium-webgl-vendor=\(.gpu.vendor)",
    "--cosmium-webgl-renderer=\(.gpu.renderer)",
    (.gpu.webgpu_adapter // empty |
      "--cosmium-webgpu-vendor=\(.vendor)",
      "--cosmium-webgpu-architecture=\(.architecture)",
      (select(.subgroup_min_size and .subgroup_max_size) |
        "--cosmium-webgpu-subgroup-sizes=\(.subgroup_min_size),\(.subgroup_max_size)"),
      (select((.limits // {}) | length > 0) |
        "--cosmium-webgpu-limits=\(.limits | to_entries | map("\(.key)=\(.value)") | join(","))"),
      (select((.excluded_features // []) | length > 0) |
        "--cosmium-webgpu-exclude-features=\(.excluded_features | join(","))"),
      (select((.extra_features // []) | length > 0) |
        "--cosmium-webgpu-extra-features=\(.extra_features | join(","))"))
  ] | .[]' "${PROFILE}")

"${BIN}" \
  "${cosmium_flags[@]}" \
  --headless=new \
  --disable-gpu-sandbox \
  --no-sandbox \
  --user-data-dir="${tmp}/profile" \
  "http://127.0.0.1:${port}/probes.html" > "${tmp}/chrome.log" 2>&1 &
chrome_pid=$!
trap 'kill "${chrome_pid}" "${server_pid}" 2>/dev/null; rm -rf "${tmp}"' EXIT

timeout_s="${PROBE_TIMEOUT_S:-60}"
for _ in $(seq $((timeout_s * 10))); do
  [[ -s "${tmp}/results.txt" ]] && break
  sleep 0.1
done
kill "${chrome_pid}" 2>/dev/null || true

results=$(grep -oP '\{"id":[^}]+\}' "${tmp}/results.txt" 2>/dev/null || true)
if [[ -z "${results}" ]]; then
  log_error "No probe results in ${timeout_s}s. Set PROBE_TIMEOUT_S for a slower host. Chrome log:"
  tail -20 "${tmp}/chrome.log" >&2
  exit 1
fi

pass=0
fail=0
echo
printf '%-22s %-8s %s\n' "PROBE" "RESULT" "VALUE"
printf '%-22s %-8s %s\n' "----------------------" "--------" "-----"

for p in "${probes[@]}"; do
  IFS='|' read -r id desc expr expected <<< "${p}"
  expected_resolved=$(resolve_pattern "${expected}")
  line=$(echo "${results}" | grep "\"id\":\"${id}\"" || true)
  if [[ -z "${line}" ]]; then
    printf '%-22s %s%-8s%s %s\n' "${id}" "${C_ERR}" "MISSING" "${C_RESET}" ""
    fail=$((fail + 1))
    continue
  fi
  value=$(echo "${line}" | jq -r '.value // ""')
  err=$(echo "${line}" | jq -r '.error // ""')
  negate=""
  if [[ "${expected_resolved}" == '!'* ]]; then
    negate="yes"
    expected_resolved="${expected_resolved#!}"
  fi

  if [[ -n "${err}" ]]; then
    printf '%-22s %s%-8s%s %s\n' "${id}" "${C_ERR}" "ERROR" "${C_RESET}" "${err}"
    fail=$((fail + 1))
  elif [[ -n "${negate}" ]]; then
    if [[ "${value}" =~ ${expected_resolved} ]]; then
      printf '%-22s %s%-8s%s got=%s must-not-match=%s\n' "${id}" "${C_ERR}" "FAIL" "${C_RESET}" "${value}" "${expected_resolved}"
      fail=$((fail + 1))
    else
      printf '%-22s %s%-8s%s %s\n' "${id}" "${C_OK}" "PASS" "${C_RESET}" "${value}"
      pass=$((pass + 1))
    fi
  elif [[ "${value}" =~ ${expected_resolved} ]]; then
    printf '%-22s %s%-8s%s %s\n' "${id}" "${C_OK}" "PASS" "${C_RESET}" "${value}"
    pass=$((pass + 1))
  else
    printf '%-22s %s%-8s%s got=%s expected=%s\n' "${id}" "${C_ERR}" "FAIL" "${C_RESET}" "${value}" "${expected_resolved}"
    fail=$((fail + 1))
  fi
done

echo
log_info "passed=${pass} failed=${fail}"
if [[ ${fail} -gt 0 ]]; then
  exit 1
fi
