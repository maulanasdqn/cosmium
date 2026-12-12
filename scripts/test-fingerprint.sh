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
  "voices|speechSynthesis returns >0 voices after voiceschanged|String((await new Promise(r => { const n = () => speechSynthesis.getVoices().length; if (n() > 0) { r(n()); return; } speechSynthesis.addEventListener('voiceschanged', () => r(n()), {once: true}); setTimeout(() => r(n()), 2500); })) > 0)|^true$"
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
  "webgpu_astc|adapter.features shows texture-compression-astc only when the profile does|String((await navigator.gpu.requestAdapter()).features.has('texture-compression-astc'))|^\${webgpu_astc_shown}$"
  "webgpu_no_experimental|adapter.features has no chromium-experimental features|String([...(await navigator.gpu.requestAdapter()).features].some(f => f.startsWith('chromium-experimental')))|^false$"
  "webgpu_feature_count|adapter.features size|String((await navigator.gpu.requestAdapter()).features.size)|^[0-9]+$"
  "webgpu_device|requestDevice() accepts the profile limit and an extra feature|(async () => { const a = await navigator.gpu.requestAdapter(); const d = await a.requestDevice({requiredLimits: {maxTextureDimension2D: a.limits.maxTextureDimension2D}, requiredFeatures: [...a.features]}); return d.limits.maxTextureDimension2D + ',' + d.features.size; })()|^\${gpu.webgpu_adapter.limits.maxTextureDimension2D},[0-9]+$"
  "webgpu_limit_error|requestDevice() above the profile limit gives the Dawn error|(async () => { const a = await navigator.gpu.requestAdapter(); try { await a.requestDevice({requiredLimits: {maxBufferSize: a.limits.maxBufferSize * 2}}); return 'resolved'; } catch (e) { return e.name + ': ' + e.message.split(String.fromCharCode(10))[0]; } })()|^OperationError: Failed to execute 'requestDevice' on 'GPUAdapter': Required limit \\([0-9]+\\) is greater than the supported limit \\(\${gpu.webgpu_adapter.limits.maxBufferSize}\\)\\.$"
  "webgpu_features_compile|every shown shader feature compiles|(async () => { const tests = {'shader-f16': 'enable f16; @compute @workgroup_size(1) fn main() { let h: f16 = 1.0h; }', 'dual-source-blending': 'enable dual_source_blending; @fragment fn main() -> @location(0) @blend_src(0) vec4f { return vec4f(1.0); }', 'primitive-index': 'enable primitive_index; @fragment fn main(@builtin(primitive_index) i: u32) -> @location(0) vec4f { return vec4f(f32(i)); }'}; const bad = []; for (const [f, code] of Object.entries(tests)) { const a = await navigator.gpu.requestAdapter(); if (!a.features.has(f)) { continue; } const d = await a.requestDevice({requiredFeatures: [f]}); const info = await d.createShaderModule({code}).getCompilationInfo(); if (info.messages.some(m => m.type === 'error')) { bad.push(f); } d.destroy(); } return bad.length ? 'fails: ' + bad.join(',') : 'ok'; })()|^ok$"
  "webgpu_force_fallback|forceFallbackAdapter returns null|String(await navigator.gpu.requestAdapter({forceFallbackAdapter: true}))|^null$"
  "canvas_transparent|getImageData of a blank canvas stays all zero|(() => { const g = document.createElement('canvas').getContext('2d'); return Array.from(g.getImageData(0, 0, 16, 16).data).some((v) => v !== 0) ? 'noised' : 'clean'; })()|^clean$"
  "canvas_noise_shape|canvas noise keeps solid, pure and translucent pixels, changes edges only and reads the same through each rectangle|(() => { const mk = (w, h) => { const c = document.createElement('canvas'); c.width = w; c.height = h; return c.getContext('2d'); }; const a = mk(64, 64); a.fillStyle = 'rgb(255,0,0)'; a.fillRect(0, 0, 32, 64); const ad = a.getImageData(0, 0, 64, 64).data; let tc = 0; for (let i = 0; i < ad.length; i += 4) { if (ad[i + 3] === 0 && ad[i] + ad[i + 1] + ad[i + 2] > 0) tc++; } const b = mk(64, 64); const img = b.createImageData(64, 64); for (let i = 0; i < img.data.length; i += 4) { img.data[i] = 255; img.data[i + 3] = 1; } b.putImageData(img, 0, 0); const bd = b.getImageData(0, 0, 64, 64).data; let a1 = 0; for (let i = 0; i < bd.length; i += 4) { if ([bd[i], bd[i + 1], bd[i + 2]].some((v) => v !== 0 && v !== 255)) a1++; } const colors = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 0], [255, 0, 255], [0, 255, 255], [1, 1, 1], [254, 254, 254], [0, 0, 0], [51, 51, 51], [102, 102, 102], [153, 153, 153], [204, 204, 204], [255, 255, 255]]; const k = mk(70, 5); colors.forEach((c, i) => { k.fillStyle = 'rgb(' + c.join(',') + ')'; k.fillRect(5 * i, 0, 5 * (i + 1), 5); }); let blocks = 0; colors.forEach((c, i) => { const d = k.getImageData(5 * i, 0, 5, 5).data; for (let j = 0; j < d.length; j += 4) { if (!(d[j] === c[0] && d[j + 1] === c[1] && d[j + 2] === c[2] && d[j + 3] === 255)) blocks++; } }); const f = mk(64, 64); f.fillStyle = 'rgb(128,128,128)'; f.fillRect(0, 0, 64, 64); const fd = f.getImageData(0, 0, 64, 64).data; let fills = 0; for (let i = 0; i < fd.length; i += 4) { if (!(fd[i] === 128 && fd[i + 1] === 128 && fd[i + 2] === 128)) fills++; } const t = mk(240, 100); t.fillStyle = 'rgb(255,255,255)'; t.fillRect(0, 0, 240, 100); t.fillStyle = 'rgb(40,40,40)'; t.font = '24px sans-serif'; t.fillText('Cwm fjordbank glyphs', 4, 30); t.fillText('Cwm fjordbank glyphs', 4, 80); const td = t.getImageData(0, 0, 240, 100).data; const st = mk(200, 3); for (let x = 0; x < 200; x++) { const v = 20 + (x * 37) % 200; st.fillStyle = 'rgb(' + v + ',' + v + ',' + v + ')'; st.fillRect(x, 0, 1, 3); } const sd = st.getImageData(0, 0, 200, 3).data; let moved = 0; for (let i = 0; i < sd.length; i += 4) { if (sd[i] !== 20 + ((i / 4) % 200 * 37) % 200) moved++; } let rect = 0; for (let y = 12; y < 36; y++) { for (let x = 0; x < 240; x += 2) { const p = t.getImageData(x, y, 1, 1).data; const i = (y * 240 + x) * 4; if (!(p[0] === td[i] && p[1] === td[i + 1] && p[2] === td[i + 2] && p[3] === td[i + 3])) rect++; } } return 'tc=' + tc + ' a1=' + a1 + ' blocks=' + blocks + ' fills=' + fills + ' text=' + (moved > 0 ? 'noised' : 'clean') + ' rect=' + rect; })()|^tc=0 a1=0 blocks=0 fills=0 text=noised rect=0$"
  "canvas_text_shape|canvas noise keeps gray text gray, keeps colored text on the line between its two colors and gives the same pixels when the drawing moves|(() => { const draw = (w, x, y, color) => { const c = document.createElement('canvas'); c.width = w; c.height = 50; const g = c.getContext('2d'); g.fillStyle = '#fff'; g.fillRect(0, 0, w, 50); g.fillStyle = color; g.font = '18px sans-serif'; g.textBaseline = 'top'; g.fillText('Cwm fjordbank glyphs vext quiz', x, y); return g.getImageData(0, 0, w, 50).data; }; const k = draw(240, 10, 10, '#000'); let gray = 0; for (let i = 0; i < k.length; i += 4) { if (k[i] !== k[i + 1]) gray++; else if (k[i + 1] !== k[i + 2]) gray++; } const r = draw(240, 10, 10, 'rgb(255,0,0)'); let line = 0; for (let i = 0; i < r.length; i += 4) { if (r[i + 1] !== r[i + 2]) line++; } const a = draw(400, 10, 10, '#000'); const b = draw(400, 21, 10, '#000'); const v = draw(400, 10, 17, '#000'); let shift = 0; for (let y = 0; y < 50; y++) { for (let x = 0; x + 11 < 400; x++) { const i = (y * 400 + x) * 4; const j = (y * 400 + x + 11) * 4; for (let c = 0; c < 4; c++) { if (a[i + c] !== b[j + c]) shift++; } } } for (let y = 0; y + 7 < 50; y++) { for (let x = 0; x < 400; x++) { const i = (y * 400 + x) * 4; const j = ((y + 7) * 400 + x) * 4; for (let c = 0; c < 4; c++) { if (a[i + c] !== v[j + c]) shift++; } } } return 'gray=' + gray + ' line=' + line + ' shift=' + shift; })()|^gray=0 line=0 shift=0$"
  "webgpu_canvas_format|getPreferredCanvasFormat() matches profile|navigator.gpu.getPreferredCanvasFormat()|^\${gpu.webgpu_adapter.canvas_format}$"
  "webgpu_canvas_render|a WebGPU canvas in the document renders red and drawImage reads it back two frames later|(async () => { const d = await (await navigator.gpu.requestAdapter()).requestDevice(); const c = document.createElement('canvas'); c.width = 16; c.height = 16; document.body.appendChild(c); const ctx = c.getContext('webgpu'); ctx.configure({device: d, format: navigator.gpu.getPreferredCanvasFormat(), alphaMode: 'opaque'}); const e = d.createCommandEncoder(); e.beginRenderPass({colorAttachments: [{view: ctx.getCurrentTexture().createView(), loadOp: 'clear', clearValue: [1, 0, 0, 1], storeOp: 'store'}]}).end(); d.queue.submit([e.finish()]); await d.queue.onSubmittedWorkDone(); for (let i = 0; i < 2; i++) { await new Promise((r) => requestAnimationFrame(r)); } const g = document.createElement('canvas').getContext('2d'); g.drawImage(c, 0, 0); return Array.from(g.getImageData(8, 8, 1, 1).data).join(','); })()|^25[0-5],[0-5],[0-5],255$"
  "webgpu_compute_ms|time of a fixed compute pass in ms|(async () => { const d = await (await navigator.gpu.requestAdapter()).requestDevice(); const m = d.createShaderModule({code: '@group(0) @binding(0) var<storage, read_write> o: array<f32>; @compute @workgroup_size(64) fn main(@builtin(global_invocation_id) g: vec3u) { var x = f32(g.x); for (var i = 0u; i < 2000u; i++) { x = floor(fma(x, 1.0001, 0.5)); } o[g.x] = x; }'}); const b = d.createBuffer({size: 65536 * 4, usage: GPUBufferUsage.STORAGE}); const p = d.createComputePipeline({layout: 'auto', compute: {module: m}}); const bg = d.createBindGroup({layout: p.getBindGroupLayout(0), entries: [{binding: 0, resource: {buffer: b}}]}); const run = async () => { const e = d.createCommandEncoder(); const c = e.beginComputePass(); c.setPipeline(p); c.setBindGroup(0, bg); c.dispatchWorkgroups(1024); c.end(); const t = performance.now(); d.queue.submit([e.finish()]); await d.queue.onSubmittedWorkDone(); return performance.now() - t; }; await run(); return String(Math.round(await run())); })()|^[0-9]+$"
)

regex_escape() {
  printf '%s' "$1" | sed 's/[][\\.^$*+?(){}|]/\\&/g'
}

if [[ "$(jq -r '.gpu.webgpu_adapter == null' "${PROFILE}")" == true ]]; then
  kept=()
  for p in "${probes[@]}"; do
    [[ "${p}" == webgpu_* ]] || kept+=("${p}")
  done
  probes=("${kept[@]}" "webgpu_null|requestAdapter() returns null when the profile has no adapter|String(await navigator.gpu.requestAdapter())|^null$")
fi

resolve_mode() {
  local mode="$1"
  local expr="$2"
  local langs_json
  langs_json=$(jq -c '.locale.languages' "${PROFILE}")
  [[ "${mode}" == pattern ]] && langs_json=$(regex_escape "${langs_json}")
  expr="${expr//\$\{identity_languages_json\}/${langs_json}}"
  local astc_shown
  astc_shown=$(jq -r '((.gpu.webgpu_adapter.excluded_features // []) | index("texture-compression-astc")) == null' "${PROFILE}")
  expr="${expr//\$\{webgpu_astc_shown\}/${astc_shown}}"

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

python3 -c 'import sys; p = sys.argv[1]; s = open(p).read(); open(p, "w").write(s.replace("__PROBES__", sys.argv[2], 1))' "${tmp}/probes.html" "${js_probes}"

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

read -r -a cosmium_cli <<< "${COSMIUM_CLI:-}"
if [[ ${#cosmium_cli[@]} -eq 0 ]]; then
  if command -v cosmium >/dev/null; then
    cosmium_cli=(cosmium)
  elif command -v cargo >/dev/null; then
    cosmium_cli=(cargo run -q --manifest-path "${COSMIUM_ROOT}/Cargo.toml" -p cosmium-cli --)
  else
    log_error "The cosmium CLI is missing. Install it from the release (cosmium-linux-x86_64.tar.gz) or set COSMIUM_CLI."
    exit 1
  fi
fi
profile_path="$(cd "$(dirname "${PROFILE}")" && pwd)/$(basename "${PROFILE}")"
mapfile -t cosmium_flags < <("${cosmium_cli[@]}" profile flags "${profile_path}")
if [[ ${#cosmium_flags[@]} -eq 0 ]]; then
  log_error "The cosmium CLI gave no switches for ${PROFILE}. Run: ${cosmium_cli[*]} profile flags ${profile_path}"
  exit 1
fi
log_info "Switches: ${#cosmium_flags[@]} from ${cosmium_cli[*]} profile flags"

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
