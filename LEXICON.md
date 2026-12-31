# Lexicon

This file is the project dictionary for STE and STE-C (rule C9.1).
Each word in it has one meaning in the whole project.
The STE checker reads the tables in this file.

Add a row when you use a new domain word.
A word in the "Technical nouns" table or the "Technical verbs" table overrides the words-to-avoid list of the standard.

## Technical nouns

| Word | Meaning |
|---|---|
| profile | A JSON fingerprint configuration that describes a browser identity. |
| stealth | The anti-detection layer that masks automation signals from fingerprinters. |
| scraper | A component that navigates to a URL and extracts content over CDP. |
| probe | A JavaScript expression that checks whether a fingerprint value passes detection. |
| fingerprint | The set of browser properties that identify a unique session. |
| patch | A Chromium source modification applied during the build. |
| switch | A command-line flag passed to the Chromium binary at launch. |
| session | A managed browser instance with injected stealth scripts. Through the session API, a browser that a client drives over CDP. |
| viewport | The visible area of a browser window, defined by width and height. |
| endpoint | A CDP WebSocket address returned after the browser launches. |
| pool | A set of reusable browser instances managed by age and page budget. |
| workflow | An ordered sequence of scraping steps: navigate, click, extract. |
| brand | A user-agent client-hint brand entry with name and version. |
| adapter | A WebGPU adapter descriptor with vendor, architecture, and subgroup limits. |
| retention | The policy that limits how many scrape results the system keeps. |
| intercept | A network request filter that blocks tracking and telemetry domains. |
| warmup | A pre-navigation step that loads a site's home page to build cookies. |
| fontconfig | An XML configuration that maps profile font names to installed system fonts. |
| exit | The public IP address, country and timezone where proxied traffic leaves the proxy. |
| mismatch | A difference between the profile and the exit that a site can detect. |
| guard | The proxy settings that decide if a launch continues after the exit check. |
| upstream | The proxy or tunnel that the local forwarder sends browser traffic to. |
| wireguard | A VPN protocol. Cosmium runs a WireGuard tunnel in its own process and uses it as an upstream. |
| client | An SDK object that sends requests to the HTTP API of a Cosmium server. |
| gate | The limit on parallel scrapes and on memory use that the server checks before a scrape starts. |

## Technical verbs

| Word | Meaning |
|---|---|
| inject | Add JavaScript to a page before it loads, through CDP. |
| spoof | Replace a browser property with a value from the profile. |
| scrape | Load a page and extract its content as text, HTML, or Markdown. |
| intercept | Filter a network request and decide whether to allow or block it. |
| evict | Remove the oldest browser from the pool when it exceeds its limits. |
| override | Replace a native browser API with a stealth implementation. |
| sanitize | Remove automation traces from a stack trace or global scope. |

## Approved abbreviations

| Word | Meaning |
|---|---|
| cdp | Chrome DevTools Protocol. |
| ua | User agent string. |
| hwc | Hardware concurrency (number of logical CPU cores). |
| dpr | Device pixel ratio. |
| bcr | Bounding client rect. |
| pf | Proxy function set for toString registration. |
| fp | Fingerprint. |
| gpu | Graphics processing unit. |
| webgl | Web Graphics Library. |
| webrtc | Web Real-Time Communication. |
| tls | Transport Layer Security. |
| sdp | Session Description Protocol. |
| cli | Command-line interface. |
| env | Environment variables or configuration. |
| tz | IANA timezone identifier. |
| rtt | Round-trip time in milliseconds. |
| ip | Internet Protocol address. |

## Words to avoid

| Word | Use instead |
|---|---|
| handle | Use the specific verb: `intercept`, `filter`, `transform`, or `route`. |
| process | Use `transform`, `parse`, `filter`, or `extract`. |
| data | Use the domain noun: `profile`, `result`, `payload`, or `config`. |
| info | Use `metadata`, `details`, or the specific noun. |
| manager | Use `pool`, `registry`, or the specific noun with its verb. |
| utils | Put the function in the module it belongs to. |
