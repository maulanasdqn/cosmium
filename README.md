# cosmium

A patched Chromium variant + Rust orchestration layer for stealth scraping inside containers.

Cosmium exists to solve one specific problem: a Chromium binary that does **not** fingerprint as a containerized environment. Generic stealth tooling (patchright, undetected-chromedriver) handles automation-API tells like `navigator.webdriver` but cannot fix the *hardware-absence* tells that betray Docker — SwiftShader WebGL strings, empty `mediaDevices`, leaked Linux Client Hints under a Windows UA, Docker bridge IPs in WebRTC candidates, UTC timezone, missing fonts.

This repo ships:

1. **A patch series** (`patches/*.patch`) against a pinned Chromium tag — surgical C++ edits that expose `--cosmium-*` command-line switches for every spoofable surface.
2. **A Rust workspace** (`apps/cli`, `apps/engine`, `.config`) that loads JSON fingerprint profiles, validates coherence, maps profile fields to Chromium switches, and launches the patched binary.
3. **An LLM-assisted profile authoring loop** via OpenRouter — generate, repair, and mutate coherent profiles from a persona description.
4. **Build + runtime Docker images** — reproducible Chromium build env (`docker/Dockerfile.build`) and GPU/CPU runtime images.

Cosmium ships a single binary that any CDP-capable client (chromiumoxide, puppeteer, playwright) can drive — point it at the built `chrome` executable like you would any other Chromium-based browser.

---

## Architecture

The Rust workspace follows a clean-architecture layout (domain → application → infrastructure → presentation, dependencies pointing only inward):

```
cosmium/
├── Cargo.toml                       workspace
├── rust-toolchain.toml              1.91 / edition 2024
├── VERSION                          pinned Chromium tag (158.0.8127.37)
│
├── .config/                         env + logger bootstrap shared by all binaries
│   └── src/{env.rs, logger.rs, lib.rs}
│
├── apps/
│   ├── cli/                         binary — wires logger and engine::cli::run()
│   │   └── src/main.rs
│   └── engine/                      library — domain / application / infrastructure / presentation
│       └── src/
│           ├── domain/
│           │   ├── profile/         Profile entity + value objects + ProfileRepository port
│           │   │   ├── identity.rs, locale.rs, hardware.rs, gpu.rs, screen.rs,
│           │   │   ├── audio.rs, media_devices.rs, voices.rs, fonts.rs,
│           │   │   ├── webrtc.rs, canvas_noise.rs, profile.rs, repository.rs
│           │   │   └── validation/  cross-field coherence rules + tests
│           │   ├── runtime/         BrowserRuntime port + profile_to_flags()
│           │   └── llm/             LlmClient port + ChatRequest/ChatResponse
│           ├── application/use_cases/
│           │   ├── validate_profile.rs
│           │   ├── list_profiles.rs
│           │   ├── run_browser.rs
│           │   ├── generate_profile.rs   LLM
│           │   ├── repair_profile.rs     LLM
│           │   └── mutate_profile.rs     LLM
│           ├── infrastructure/
│           │   ├── profile/         FsJsonProfileRepository
│           │   ├── runtime/         TokioProcessRuntime
│           │   └── llm/             OpenRouterClient
│           └── presentation/cli/    clap parser + command handlers
│
├── patches/                         Chromium C++ patches, applied in `series` order
│   ├── series                       44 patches (0001–0044)
│   ├── 0001-strip-navigator-webdriver.patch … 0044-move-canvas-noise-along-edge-coverage.patch
│   └── design/                      early design notes
│
├── profiles/                        coherent fingerprint specifications (JSON)
│   ├── schema.json                  authoritative profile shape
│   ├── win11_rtx3060_en-us.json, win11_rtx4070_ja-jp.json, win11_gtx1660_en-gb.json,
│   ├── win11_rx6700_de-de.json, win10_intel_uhd_en-us.json,
│   └── macos_m2_en-us.json, macos_m3_pro_en-us.json, linux_rx580_en-us.json
│
├── scripts/                         build orchestration
│   ├── build-linux.sh, build-mac.sh, build-windows.sh   tarball build in one script
│   ├── 00-prereqs.sh … 05-package.sh                   numbered pipeline
│   ├── reset.sh, make-patch.sh, test-fingerprint.sh, _lib.sh
│
└── docker/
    ├── Dockerfile.build             Debian build env with depot_tools + Chromium deps
    ├── Dockerfile.runtime.gpu       nvidia-docker runtime
    ├── Dockerfile.runtime.cpu       SwiftShader runtime
    ├── entrypoint.sh
    └── docker-compose.yml
```

---

## Patches

44 patches against Chromium `158.0.8127.37` (see `VERSION` and `patches/series`). Each patch header names the target files, the switches it reads, and the probe that tests it.

| # | Switch | Surface |
|---|---|---|
| 0001 | _(always on)_ | `navigator.webdriver` is `false` |
| 0002 | `--cosmium-webgl-vendor`, `--cosmium-webgl-renderer` | `UNMASKED_VENDOR_WEBGL` / `UNMASKED_RENDERER_WEBGL`; hides SwiftShader |
| 0003 | `--cosmium-ua-platform` | `navigator.userAgentData.platform` |
| 0004 | `--cosmium-platform` | `navigator.platform` |
| 0005 | `--cosmium-languages` | `navigator.languages` |
| 0006 | `--cosmium-hardware-concurrency` | `navigator.hardwareConcurrency` |
| 0007 | `--cosmium-device-memory` | `navigator.deviceMemory` |
| 0008 | `--cosmium-color-depth` | `screen.colorDepth` / `pixelDepth` |
| 0009 | `--cosmium-max-touch-points` | `navigator.maxTouchPoints` |
| 0010 | `--cosmium-audio-base-latency`, `--cosmium-audio-output-latency` | `AudioContext.baseLatency` / `outputLatency` |
| 0011 | _(always on)_ | `Sec-CH-UA` brand list with the Google Chrome brand |
| 0012 | _(always on)_ | PDF plugin names with Chrome branding |
| 0013 | _(always on)_ | No `AutomationControlled` Blink feature under automation |
| 0014 | _(always on)_ | No automation infobars |
| 0015 | _(always on)_ | WebRTC IP handling defaults to `default_public_interface_only` |
| 0016 | `--cosmium-timezone` | Default time zone for `Intl` and `Date` |
| 0017 | _(always on)_ | No `HeadlessChrome` in the User-Agent |
| 0018 | _(always on)_ | Fewer CDP detection signals |
| 0019 | `--cosmium-canvas-seed` | Deterministic canvas readback noise |
| 0020 | `--cosmium-canvas-seed` | Deterministic `AudioBuffer` noise |
| 0021 | `--cosmium-chrome-version` | Chrome version in the User-Agent and the client hints |
| 0022 | `--cosmium-battery-*` | Battery Status API |
| 0023 | _(infrastructure)_ | Forwards the `--cosmium-*` switches to the renderer process |
| 0024 | `--cosmium-platform` | `navigator.platform` above the UA-reduction branches |
| 0025 | `--cosmium-ua-platform` | `userAgentData` platform at the source, so `getHighEntropyValues()` agrees |
| 0026 | _(build fix)_ | Allows unsafe buffers in the noise patches |
| 0027 | `--cosmium-timezone` | Keeps the time zone after a monitor update |
| 0028 | `--cosmium-screen-*`, `--cosmium-avail-*` | `screen.width/height/availWidth/availHeight/availLeft/availTop` |
| 0029 | `--cosmium-audio-sample-rate`, `--cosmium-audio-max-channels` | `AudioContext.sampleRate`, `destination.maxChannelCount` |
| 0030 | `--cosmium-pointer` | `pointer` / `hover` media queries |
| 0031 | `--cosmium-voices` | `speechSynthesis.getVoices()` |
| 0032 | `--cosmium-webgl-limits`, `--cosmium-webgl-exclude-extensions` | WebGL limits and extension list |
| 0033 | `--cosmium-tls-*` | TLS ClientHello: ciphers, curves, sigalgs, ALPN, versions, GREASE |
| 0034 | `--cosmium-webgpu-vendor`, `-architecture`, `-subgroup-sizes` | `GPUAdapter.info` |
| 0035 | `--cosmium-fonts` | Installed font list |
| 0036 | `--cosmium-media-devices` | `enumerateDevices()` without media permission |
| 0037 | `--cosmium-ua-platform`, `--cosmium-ua-platform-version`, `--cosmium-ua-arch`, `--cosmium-ua-bitness` | `Sec-CH-UA-Platform` header and the high-entropy client hints |
| 0038 | `--cosmium-webgpu-limits`, `-exclude-features`, `-extra-features` | WebGPU adapter on a host without a GPU, with the profile limits and features |
| 0039 | none | WebGPU canvas on a host without a GPU: the canvas texture is made, and the device is not destroyed |
| 0040 | `--cosmium-webgpu-canvas-format` | `navigator.gpu.getPreferredCanvasFormat()` (`bgra8unorm` on Windows and macOS) |
| 0041 | `--cosmium-canvas-seed` | Canvas noise leaves fully transparent pixels at `0,0,0,0`, like stock Chrome |
| 0042 | none | A WebGPU canvas in the document reads back its last frame with `drawImage()` on a CPU adapter |
| 0043 | `--cosmium-canvas-seed` | Canvas noise changes only anti-aliased edge pixels, by 1 on one channel. Solid fills, pure colors and translucent pixels stay exact, and a pixel reads the same through each rectangle |
| 0044 | `--cosmium-canvas-seed` | Canvas noise moves an edge pixel one step toward one of its two edge neighbors, so gray text stays gray and colored text keeps its color line. The hash uses the pixel and its 4 neighbors, not the position, so the same drawing gets the same noise at each position |

The engine sends every switch from the profile. Run `cosmium profile flags <profile>` to see the exact list, or read `apps/engine/src/domain/runtime/flags/switches.rs`.

Open work is tracked in the [GitHub issues](https://github.com/maulanasdqn/cosmium/issues).

---

## Profiles

A profile is a coherent JSON document driving every spoofed surface. Coherence is enforced by `domain/profile/validation/` — cross-field rules JSON Schema cannot express:

- UA major Chrome version must equal `client_hints.brands` Chrome entry version
- `navigator.platform` must match `Sec-CH-UA-Platform` (Win32↔Windows, MacIntel↔macOS, Linux x86_64↔Linux)
- `locale.languages[0]` must be the prefix of `locale.accept_language`
- `locale.timezone` must be a real IANA zone
- `gpu.renderer` must NOT contain `SwiftShader` or `0x0000C0DE`
- `hardware.hardware_concurrency` must be even (real CPUs)
- `hardware.device_memory_gb` must be one of `[0.25, 0.5, 1, 2, 4, 8]` (Chrome's bucketing)
- `screen.color_depth` must equal `screen.pixel_depth`
- `media_devices` must contain at least one audioinput/audiooutput/videoinput
- `canvas_noise.seed` must be exactly 32 hex characters

Schema: [`profiles/schema.json`](profiles/schema.json). Examples: `profiles/win11_rtx3060_en-us.json`, `profiles/macos_m2_en-us.json`.

---

## CLI

```
cosmium profile validate <name|path>           # schema + coherence check
cosmium profile validate <name|path> \         # also check the proxy exit IP against the profile
                         --proxy <url>
cosmium profile show <name|path>               # parsed JSON dump
cosmium profile flags <name|path>              # Chromium switches for the profile, one per line
cosmium profile list                           # enumerate profiles in COSMIUM_PROFILES_DIR
cosmium mcp [--binary PATH]                    # MCP server on stdio for AI agents
cosmium profile generate --persona "..." \     # LLM: persona → coherent profile
                         --name <slug> \
                         (--save | --output PATH)
cosmium profile repair <path>                  # LLM: fix coherence diagnostics
                       [--output PATH]
cosmium profile mutate <path> \                # LLM: produce N coherent variants
                       --count N \
                       [--hint "..."] \
                       (--save | --output-dir DIR)
cosmium run --profile <name|path> \            # launch patched chrome with mapped flags
            [--binary PATH] \
            [--flag <chrome-flag> ...] \
            [URL ...]
cosmium build [--from <phase>] [--only <phase>] # full Chromium build pipeline
              [--jobs N] [--install-build-deps]
              [--tag VERSION]
cosmium test fingerprint --profile <name|path>  # probe binary against profile, pass/fail report
                         [--binary PATH]
```

### Proxies

`cosmium scrape page --proxy <url>` (and `proxy` in the HTTP API) accepts these URL schemes:

| Scheme | Authentication | DNS |
|---|---|---|
| `http://[user:pass@]host:port` | Basic, sent by Cosmium | resolved by the proxy |
| `socks5://[user:pass@]host:port` | user and password (RFC 1929), sent by Cosmium | resolved by the proxy |
| `socks5h://...` | same as `socks5://` | resolved by the proxy |
| `wireguard:///path/to/peer.conf` | the keys in the WireGuard config file | resolved by the `DNS` server in the config, through the tunnel |

Chrome connects to a local forwarder on `127.0.0.1`, and the forwarder adds the authentication and connects to the upstream proxy. Chrome cannot send a SOCKS5 password by itself, so the forwarder is necessary for authenticated SOCKS5. The forwarder sends host names to the SOCKS5 proxy and does not resolve them on the host, so DNS does not show the host location. Encode special characters in the user name or password with `%`, for example `%40` for `@`.

For `wireguard://`, the forwarder runs a WireGuard tunnel in the Cosmium process (boringtun and smoltcp, through `wgproxyrs`). It does not need root, and it does not make a network interface or change the routes of the host. Use a standard `wg-quick` config file with `[Interface]` (`PrivateKey`, `Address`, `DNS`) and one or more `[Peer]` sections. The config must have a `DNS` server, so that DNS goes through the tunnel and does not leak. If the handshake does not complete in 10 s, the launch stops. Cosmium never sends the traffic directly. Encode a space in the path with `%20`.

```sh
cosmium scrape page https://example.com --profile win11_rtx3060_en-us --proxy wireguard:///etc/wireguard/de-fra.conf --geo-sync
```

### Proxy check before launch

Before a scrape starts a browser with a proxy, Cosmium gets the exit IP, the country, the timezone and the latency through that proxy. It compares them with the profile:

- A profile timezone with a different UTC offset than the exit IP timezone is a blocking mismatch. Set `locale.timezone` to the exit timezone, or use `--geo-sync`.
- A first language whose region is not the exit country (for example `en-US` on an Indonesian IP) is a warning only.

`--proxy-policy` on `cosmium scrape page` sets what happens:

| Policy | Mismatch | Proxy does not answer |
|---|---|---|
| `off` | no check | no check |
| `warn` (default) | log a warning | log a warning |
| `block` | stop the launch on a blocking mismatch | stop the launch |

Add `--require-proxy` to stop a scrape that has no proxy. In the HTTP API, send `"proxy_guard": {"policy": "block", "is_proxy_required": true}`.

Check a profile and a proxy together before you use them:

```bash
cosmium profile validate win11_rtx3060_en-us --proxy http://user:pass@host:port
```

### Browser sessions (Playwright, Puppeteer, Selenium)

`cosmium serve` can start a browser with a profile and give you its CDP endpoint, so your own automation code drives it:

```bash
curl -X POST localhost:3000/api/v1/sessions -H 'x-api-key: dev-key' \
  -H 'content-type: application/json' \
  -d '{"profile": "win11_rtx3060_en-us", "proxy": "socks5://user:pass@host:1080"}'
# {"id":"38a4cc03abc72c8e","cdp_url":"ws://127.0.0.1:58823/devtools/browser/...", ...}
```

```python
browser = playwright.chromium.connect_over_cdp(session["cdp_url"])
page = browser.contexts[0].new_page()
```

| Route | Purpose |
|---|---|
| `POST /api/v1/sessions` | start a browser. Body: `profile`, and optional `proxy`, `headful`, `geo_sync`, `proxy_guard` |
| `GET /api/v1/sessions` | list the open sessions |
| `GET /api/v1/sessions/{id}` | get one session |
| `DELETE /api/v1/sessions/{id}` | close the browser and delete its data dir |

- Cosmium watches the browser and sets up every new page, also pages that your client opens: the UA and client-hint override, the local-network block and the focus emulation. On a browser without the Cosmium patches, it also adds the JS stealth layer. It does this right after the page opens, so do not navigate in the first few milliseconds of a new page.
- `cdp_url` is on `127.0.0.1` of the server host. In Docker, run your client in the same container or network namespace.
- Each session has its own data dir, so two sessions with the same profile do not share cookies.
- `COSMIUM_MAX_SESSIONS` (default 4) limits open sessions; one more gives `429`. A session closes `COSMIUM_SESSION_TTL_SECS` (default 1800) after it opens, and all sessions close when the server stops.

The Python SDK (`sdk/python`), the Node SDK (`sdk/node`) and the Rust client (`sdk/rust`) wrap these routes and the scrape API. Each SDK README has examples.

```bash
pip install cosmium
npm install @psudevteam/cosmium
cargo add cosmium-client
```

The `publish sdk` workflow publishes the three SDKs for each release tag. PyPI uses trusted publishing from the `pypi` environment. npm uses the `NPM_TOKEN` secret, and crates.io uses the `CARGO_REGISTRY_TOKEN` secret.

### Scrape capacity and memory

`POST /api/v1/scrape` has a gate. The gate keeps parallel scrapes in one server below the memory limit of the container.

- `COSMIUM_MAX_SCRAPES` (default 4) is the maximum number of scrapes that run at one time. A request above it waits in a queue.
- `COSMIUM_SCRAPE_QUEUE_SECS` (default 30) is the maximum queue time. After this time, the server returns `503` with `Retry-After: 5`.
- `COSMIUM_MAX_MEMORY_PERCENT` (default 85) refuses a new scrape with `503` when the container uses this much of its memory limit. The server reads the cgroup (v2 or v1) and does not count the inactive file cache. `0` turns the check off. If the container has no memory limit, the check does nothing.
- The memory check runs only before a scrape starts. A scrape that already runs can still use more memory.

When you get `503`, retry later or send the request to another server.

Set `"block_media": true` in the scrape request to block pictures, videos and fonts. Use it when the page script needs only the text or the JSON answers. The CLI flag is `--block-media`.

One long page uses much memory. A Meta Ad Library page with a scroll script of 55 s (about 216 ads) used about 1.15 to 1.4 GiB at its peak in one container, without `block_media`. Use these values as a start, and measure your own pages:

| Container memory limit | `COSMIUM_MAX_SCRAPES` for long scroll scripts |
|---|---|
| 2 GiB | 1 |
| 3 GiB | 1 |
| 4 GiB | 2 |

Short page loads without a scroll script use much less memory, so a higher value is safe for them. The effect of `block_media` on this memory is not measured yet.

### MCP server for AI agents

`cosmium mcp` is an MCP server on stdio. An AI agent (Claude Code, Claude Desktop, Cursor, Codex) can use it to open stealth browsers and drive them.

```json
{
  "mcpServers": {
    "cosmium": {
      "command": "cosmium",
      "args": ["mcp"],
      "env": { "COSMIUM_BINARY": "/opt/cosmium/chrome", "COSMIUM_PROFILES_DIR": "/opt/cosmium/profiles" }
    }
  }
}
```

With Claude Code: `claude mcp add cosmium -- cosmium mcp`.

| Tool | Purpose |
|---|---|
| `list_profiles` | list the profiles |
| `open_browser` | start a browser with a profile and an optional proxy; returns a session id |
| `list_browsers`, `close_browser` | list or close sessions |
| `navigate` | open a URL; returns the final URL and the title |
| `get_text` | the visible text of the page |
| `screenshot` | a JPEG of the viewport |
| `click` | move the mouse along a human-like path to a CSS selector and click |
| `type_text` | click an input, then type with human-like key timing |
| `evaluate` | run a JavaScript expression and return its JSON value |

The server logs to stderr. It uses the same session limits as `cosmium serve` (`--max-sessions`, default 4, and `--session-ttl-secs`, default 3600), and it closes all browsers when the client closes stdin.

### LLM-assisted profile authoring (OpenRouter)

```bash
export OPENROUTER_API_KEY=sk-or-v1-...
# Optional:
# export OPENROUTER_MODEL=anthropic/claude-sonnet-4.6
# export OPENROUTER_BASE_URL=https://openrouter.ai/api/v1

# Generate from a persona
cosmium profile generate \
  --persona "Windows 11 gaming PC, RTX 4070, 16-core CPU, 32GB RAM, en-US, Central time" \
  --name win11_rtx4070_en-us \
  --save

# Produce 5 coherent variants for IP rotation
cosmium profile mutate profiles/win11_rtx3060_en-us.json --count 5 --save

# Vary along specific dimensions
cosmium profile mutate profiles/win11_rtx3060_en-us.json \
  --count 8 \
  --hint "vary primarily by locale and timezone, keep Windows + RTX-class GPU" \
  --save

# Fix a profile that fails coherence
cosmium profile repair profiles/some-broken.json
```

How it stays trustworthy:

- **Prompts embed ground truth.** `generate_profile.rs` includes `profiles/schema.json` and `profiles/win11_rtx3060_en-us.json` via `include_str!` — the LLM sees the exact schema and a known-good reference.
- **`response_format: json_object`.** OpenRouter forces strict JSON output for compatible models.
- **Generated profiles are validated.** Every output runs through the coherence validator before saving. Diagnostics are printed; warnings are advisory, errors block.
- **`repair` closes the loop.** Pass any failing profile + diagnostics back to the LLM; re-validate the result.
- **LLM is optional.** Validate, show, list, run all work without an API key. Only generate/repair/mutate require one.

---

## Prebuilt browser

Each release attaches the patched browser for Linux x86_64 as `cosmium-browser-linux-x86_64.tar.gz`, with a `.sha256` file. The prerelease `chromium-<tag>` keeps the newest build for that Chromium tag.

To attach the newest build to a release, run the `copy browser` workflow with the release tag. It copies the tarball from the prerelease, checks the sha256, and starts the detection report:

```sh
gh workflow run copy-browser.yml -f tag=v0.7.4
```

```bash
curl -LO https://github.com/maulanasdqn/cosmium/releases/latest/download/cosmium-browser-linux-x86_64.tar.gz
tar xzf cosmium-browser-linux-x86_64.tar.gz
./cosmium-158.0.8127.37/chrome --version
```

The archive has `cosmium.json` with the applied patch list. `patches_not_applied` must be empty.

---

## Build pipeline

### One script (tarball)

`scripts/build-linux.sh` fetches the `chromium-browser-official` tarball, runs the gclient hooks, applies the patches, and builds `chrome`. `scripts/05-package.sh` then makes the archives in `dist/`.

```bash
./scripts/build-linux.sh --jobs 32
./scripts/05-package.sh
```

A slim image needs the build tools and the runtime libraries that host tools such as `v8_context_snapshot_generator` load. If a library is missing, `build-linux.sh` stops before the compile and prints the `apt-get install` command. A full build on a 32-vCPU cloud machine takes about 1.5–2.5 hours with `symbol_level = 0`.

### Docker pipeline

Prerequisites: Linux build host (Docker on Windows works via WSL2 backend), 100GB+ disk, 16GB+ RAM, ~6h on a fast machine.

```bash
# Build the build container once (~5 min, 2 GB image)
docker build -f docker/Dockerfile.build -t cosmium-build:latest .

# Then run the full pipeline (~6h first time, minutes incremental)
docker compose -f docker/docker-compose.yml run --rm build \
  cargo run --release -p cosmium-cli -- build --install-build-deps

# Or run a single phase for iteration
docker compose -f docker/docker-compose.yml run --rm build \
  cargo run --release -p cosmium-cli -- build --only apply

# The legacy shell scripts (scripts/00-05.sh) still work and produce the same output —
# the Rust subcommand orchestrates the same git/gclient/gn/autoninja invocations.
```

Output: `dist/cosmium-<tag>-linux-x86_64.tar.gz` and the alias `dist/cosmium-browser-linux-x86_64.tar.gz`, each with a `.sha256` file. The archive holds the `chrome` binary, ICU, locales, ANGLE, SwiftShader, the license notices and `cosmium.json`.

The compose file persists the Chromium source tree, build outputs, and depot_tools in named Docker volumes — losing them costs ~30min refetch + several hours rebuild.

To rebase onto a newer Chromium tag: bump `VERSION`, run `./scripts/reset.sh`, then re-checkout / re-apply / re-build.

---

## Runtime

The runtime images take the `.tar.gz` archive from `scripts/05-package.sh` or from a release.

```bash
# Build the runtime image consuming the tarball
docker build -f docker/Dockerfile.runtime.gpu \
  --build-arg COSMIUM_TARBALL=dist/cosmium-browser-linux-x86_64.tar.gz \
  -t cosmium:gpu .

# Launch via the cosmium CLI
COSMIUM_BINARY=/opt/cosmium/chrome \
cosmium run --profile win11_rtx3060_en-us https://browserleaks.com/javascript

# Or directly
docker run --rm --gpus all --cap-add SYS_ADMIN \
  -v $PWD/profiles:/profiles:ro \
  -e COSMIUM_PROFILE_NAME=win11_rtx3060_en-us \
  cosmium:gpu https://browserleaks.com/javascript
```

### Fingerprint testing

Two tests check a built binary against a profile:

```bash
# Through the engine, with CDP and the stealth script
cosmium test fingerprint \
  --profile win11_rtx3060_en-us \
  --binary out/cosmium/chrome

# The raw binary with the profile switches only (no CDP, no stealth script)
./scripts/test-fingerprint.sh out/cosmium/chrome profiles/win11_rtx3060_en-us.json
```

`test-fingerprint.sh` gets the switches from `cosmium profile flags`, so it launches the binary with the same switches as the engine. It uses the `cosmium` CLI on `PATH`, then `cargo run`, or the command in `COSMIUM_CLI`. The probe page is served from a local HTTP server, so the script can also check request headers such as `Sec-CH-UA-Platform`. Set `PROBE_TIMEOUT_S` (default 60) on a slow host.

The probes cover navigator values, client hints and their request header, WebGL, WebGPU, screen, time zone, audio, voices and media devices. Each expected value comes from the profile, so a failure names the patch that is broken.

### Detection sites

`cosmium test stealth` opens public detection sites with a profile and grades each one:

| Site | Pass when |
|---|---|
| CreepJS | headless 0% and stealth 0% (warn at like-headless 50% or more) |
| Pixelscan | "Your Browser Fingerprint is consistent" |
| BrowserLeaks JavaScript | more than 5 properties read |
| bot.sannysoft.com | no failed row and at least 20 passed rows |
| BrowserScan bot detection | the result is "Normal" and every check is "Normal" |

Add `--flag <switch>` (repeatable) for host switches, for example the SwiftShader switches on a host without a GPU, and `--bot-check-url <url>` for one more site.

`scripts/detection-report.sh BROWSER OUT_DIR [PROFILE ...]` runs every profile (or the ones you name) and writes `OUT_DIR/report.md` plus the raw JSON for each profile. It reads `COSMIUM_CLI`, `DETECTION_FLAGS` (host switches) and `HOST_LABEL`. It runs headful when `DISPLAY` is set.

The `detection report` workflow runs the script on a GitHub runner without a GPU, under Xvfb, after each release. It attaches `detection-report-linux-nogpu.md` to the release. When the browser tarball is uploaded after the release, run the workflow by hand with the tag.

**Latest results** (2026-12-11, release `v0.7.3`, Chromium `158.0.8127.37` with patches 0001–0043, a GitHub runner without a GPU, SwiftShader, headful under Xvfb, no proxy):

| Profile | CreepJS | Pixelscan | BrowserLeaks | Sannysoft | BrowserScan |
|---|---|---|---|---|---|
| linux_rx580_en-us | warn | FAIL | pass | pass | pass |
| macos_m2_en-us | pass | warn | pass | pass | pass |
| macos_m3_pro_en-us | pass | warn | pass | pass | pass |
| win10_intel_uhd_en-us | pass | FAIL | pass | pass | pass |
| win11_gtx1660_en-gb | pass | FAIL | pass | pass | pass |
| win11_rtx3060_en-us | pass | FAIL | pass | pass | pass |
| win11_rtx4070_ja-jp | pass | FAIL | pass | pass | pass |
| win11_rx6700_de-de | pass | FAIL | pass | pass | pass |

Each release has the full report in `detection-report-linux-nogpu.md`.

- CreepJS: headless 0% and stealth 0% for every profile. Like-headless is 38%, and 50% for the Linux profile, which gives the warning.
- Pixelscan: "inconsistent". The canvas check passes since patch 0043. "Masking detected" comes from the fonts check, because the runner does not have the Windows and macOS fonts of the profiles. "Timezone spoofed" comes from the exit IP, because the runner has no proxy. Run on a host with the profile fonts, with a proxy in the profile region and `--geo-sync`, to remove both. Pixelscan also says "No automated behavior detected". The macOS profiles get "warn", because the page did not give a result in time.
- Sannysoft: 31 rows pass and none fail.
- BrowserScan: "Normal" for all 15 checks.

### Profile → flags mapping

`profile_to_flags()` maps a profile to the Chromium switches (tests in `apps/engine/src/domain/runtime/flags/`). Print the list for one profile:

```bash
cosmium profile flags win11_rtx3060_en-us
```

An excerpt:

```
--user-agent=Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/158.0.0.0 Safari/537.36
--lang=en-US
--accept-lang=en-US,en
--cosmium-platform=Win32
--cosmium-ua-platform=Windows
--cosmium-ua-platform-version=15.0.0
--cosmium-hardware-concurrency=12
--cosmium-webgl-vendor=Google Inc. (NVIDIA)
--cosmium-webgpu-vendor=nvidia
--cosmium-timezone=America/Chicago
--cosmium-chrome-version=158.0.8127.37
--disable-blink-features=AutomationControlled
```

---

## Environment

| Variable | Default | Purpose |
|---|---|---|
| `COSMIUM_ROOT` | `$PWD` | repo root used to resolve other paths |
| `COSMIUM_PROFILES_DIR` | `$COSMIUM_ROOT/profiles` | where `FsJsonProfileRepository` reads |
| `COSMIUM_PATCHES_DIR` | `$COSMIUM_ROOT/patches` | (reserved) |
| `COSMIUM_BUILD_OUT` | `$COSMIUM_ROOT/out/cosmium` | gn out directory |
| `COSMIUM_BINARY` | `$COSMIUM_BUILD_OUT/chrome` | path the `run` subcommand launches |
| `COSMIUM_LOG` | `info,cosmium=debug,engine=debug` | tracing filter |
| `OPENROUTER_API_KEY` | _(unset)_ | required only for generate/repair/mutate |
| `OPENROUTER_BASE_URL` | `https://openrouter.ai/api/v1` | |
| `OPENROUTER_MODEL` | `anthropic/claude-sonnet-4.6` | any OpenRouter model with JSON mode |
| `OPENROUTER_REFERER` | _(unset)_ | optional `HTTP-Referer` header |
| `OPENROUTER_TITLE` | _(unset)_ | optional `X-Title` header |
| `COSMIUM_MAX_SESSIONS` | `4` | `serve`: most browser sessions open at one time |
| `COSMIUM_SESSION_TTL_SECS` | `1800` | `serve`: a browser session closes this many seconds after it opens |
| `COSMIUM_MAX_SCRAPES` | `4` | `serve`: most scrapes that run at one time |
| `COSMIUM_SCRAPE_QUEUE_SECS` | `30` | `serve`: most seconds a scrape waits for a free slot before `503` |
| `COSMIUM_MAX_MEMORY_PERCENT` | `85` | `serve`: refuse a new scrape with `503` above this percent of the memory limit; `0` turns it off |

A `.env` at repo root is auto-loaded.

---

## Embedding in your own Rust project

The engine crate exposes a clean port-and-adapter API. Add it as a path or git dependency:

```toml
[dependencies]
cosmium-engine = { git = "https://github.com/maulanasdqn/cosmium", package = "cosmium-engine" }
```

Then map a profile to launch flags from your own code:

```rust
use cosmium_engine::domain::runtime::profile_to_flags;
use cosmium_engine::infrastructure::profile::FsJsonProfileRepository;

let repo = FsJsonProfileRepository::new("./profiles");
let profile = repo.load(std::path::Path::new("win11_rtx3060_en-us")).await?;
let flags = profile_to_flags(&profile);
// hand `flags` to chromiumoxide / fantoccini / your own CDP client
```

---

## What this repo does NOT solve

- **Datacenter ASN detection.** Anti-bot vendors score IP type (datacenter vs residential vs mobile) at the network layer. No browser patch fixes this — run cosmium behind a residential or mobile proxy.
- **Behavioral analysis.** Mouse curves, scroll rhythm, dwell time, click entropy. These belong in your automation layer, not in the browser binary.
- **Captcha solving.** Out of scope. Plug a captcha solver into your own automation layer.
- **GPU speed on a host without a GPU.** On such a host, the WebGPU adapter is SwiftShader, which runs on the CPU. The adapter info, the limits and the features follow the profile, but a compute pass is much slower than on a discrete GPU, and a page can time it (the `webgpu_compute_ms` probe prints the time). A render to a WebGPU canvas works in `--headless=new` (patch 0039). On a CPU adapter, `drawImage()` of a WebGPU canvas in the document reads its last frame (patch 0042). If a target site uses WebGPU, run Cosmium on a host with a GPU.

---

## Status

- The 44 patches apply to Chromium `158.0.8127.37` and compile. Release v0.7.4 ships the Linux x86_64 browser.
- `scripts/test-fingerprint.sh` passes on the v0.7.4 browser with the `win11_rtx3060_en-us` profile on a host without a GPU.
- `cargo test --workspace` passes, and `cargo clippy --workspace --all-targets -- -D warnings` is clean.
- Code style: no comments, max 200 lines per `.rs` file (enforced by CI).

---

## Crates

Available on [crates.io](https://crates.io):

| Crate | |
|-------|-|
| [`cosmium-cli`](https://crates.io/crates/cosmium-cli) | [![crates.io](https://img.shields.io/crates/v/cosmium-cli)](https://crates.io/crates/cosmium-cli) |
| [`cosmium-engine`](https://crates.io/crates/cosmium-engine) | [![crates.io](https://img.shields.io/crates/v/cosmium-engine)](https://crates.io/crates/cosmium-engine) |
| [`cosmium-config`](https://crates.io/crates/cosmium-config) | [![crates.io](https://img.shields.io/crates/v/cosmium-config)](https://crates.io/crates/cosmium-config) |

```sh
cargo install cosmium-cli
```

## Acceptable use

Use Cosmium only in compliance with applicable law and with the terms of
service and `robots.txt` of the sites you access. Do not use it for
unauthorized access, fraud, account abuse, credential testing, spam, or attacks
on any service. The full terms are at
[ACCEPTABLE-USE.md](ACCEPTABLE-USE.md).

## License

Cosmium's own code, patches, and docs are MIT licensed (see `LICENSE`).

The prebuilt browser is a modified Chromium build. The MIT License does not
cover Chromium or its third-party components: each archive ships
`LICENSE.chromium`, `THIRD_PARTY_LICENSES.txt`, and a `NOTICE` describing the
codec, trademark, and warranty terms. See
[LEGAL.md](LEGAL.md).

Chrome, Windows, NVIDIA, Apple, and other names that appear in profiles are
trademarks of their respective owners and are used only as technical
fingerprint values. Cosmium is not affiliated with any of them.
