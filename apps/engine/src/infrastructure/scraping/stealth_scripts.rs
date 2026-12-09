use super::stealth::StealthConfig;

impl StealthConfig {
    pub fn navigator_overrides_script(&self) -> String {
        format!(
            r"(() => {{
  const langs = {langs};
  const hc = {hc};
  const dm = {dm};
  const np = Object.getPrototypeOf(navigator);
  const def = window.__cosmiumDef;
  def(np, 'languages', Object.freeze(langs));
  def(np, 'language', langs[0]);
  def(np, 'hardwareConcurrency', hc);
  def(np, 'deviceMemory', dm);
}})();",
            langs = self.languages_json,
            hc = self.hardware_concurrency,
            dm = self.device_memory,
        )
    }

    pub fn screen_script(&self) -> String {
        format!(
            r"(() => {{
  const sp = Object.getPrototypeOf(screen); const W = window;
  const def = window.__cosmiumDef;
  def(sp, 'width', {w}); def(sp, 'height', {h});
  def(sp, 'availWidth', {aw}); def(sp, 'availHeight', {ah});
  def(sp, 'availLeft', {al}); def(sp, 'availTop', {at});
  def(sp, 'colorDepth', {cd}); def(sp, 'pixelDepth', {cd});
  def(sp, 'isExtended', false);
  def(W, 'devicePixelRatio', {dpr});
  const pf = window.__cosmiumPf;
  const origMM = W.matchMedia.bind(W);
  const mmW = (m, v) => {{ Object.defineProperty(m, 'matches', {{ get: () => v, configurable: true }}); return m; }};
  const mmFn = function matchMedia(q) {{
    const r = origMM(q);
    const dw = /\(device-width:\s*(\d+)px\)/.exec(q);
    const dh = /\(device-height:\s*(\d+)px\)/.exec(q);
    if (dw && parseInt(dw[1]) !== {w}) return mmW(r, false);
    if (dh && parseInt(dh[1]) !== {h}) return mmW(r, false);
    if (dw && parseInt(dw[1]) === {w}) return mmW(r, true);
    if (dh && parseInt(dh[1]) === {h}) return mmW(r, true);
    const mmO = [[/prefers-color-scheme:\s*light/,1],[/prefers-color-scheme:\s*dark/,0],[/prefers-reduced-motion:\s*no-preference/,1],[/prefers-reduced-motion:\s*reduce/,0],[/prefers-contrast:\s*no-preference/,1],[/prefers-contrast:\s*(more|less|custom)/,0],[/forced-colors:\s*none/,1],[/forced-colors:\s*active/,0],[/color-gamut:\s*srgb/,1],[/color-gamut:\s*p3/,0],[/dynamic-range:\s*standard/,1],[/dynamic-range:\s*high/,0],[/inverted-colors:\s*none/,1],[/inverted-colors:\s*inverted/,0]];
    for (const [re,v] of mmO) if (re.test(q)) return mmW(r, !!v);
    return r;
  }};
  if (pf) pf.add(mmFn);
  W.matchMedia = mmFn;
}})();",
            w = self.screen_width,
            h = self.screen_height,
            aw = self.avail_width,
            ah = self.avail_height,
            al = self.avail_left,
            at = self.avail_top,
            cd = self.color_depth,
            dpr = self.device_pixel_ratio,
        )
    }

    pub fn client_rects_script(&self) -> String {
        format!(
            r"(() => {{
  const seed = {seed};
  const pf = window.__cosmiumPf;
  const asFn = (fn) => {{ if (pf) pf.add(fn); return fn; }};
  function hash(a, b, c, d) {{
    let h = seed ^ (a * 374761393 + b * 668265263 + c * 1274126177 + d * 1150885431) | 0;
    h = Math.imul(h ^ (h >>> 13), 1274126177);
    h = h ^ (h >>> 16);
    return ((h & 0xfff) - 2048) / 204800;
  }}
  const origBCR = Element.prototype.getBoundingClientRect;
  Element.prototype.getBoundingClientRect = asFn(function getBoundingClientRect() {{
    const r = origBCR.call(this);
    const n = hash(r.x|0, r.y|0, r.width|0, r.height|0);
    return new DOMRect(r.x + n, r.y + n, r.width + n, r.height + n);
  }});
  const origGCR = Element.prototype.getClientRects;
  Element.prototype.getClientRects = asFn(function getClientRects() {{
    const rects = origGCR.call(this);
    const out = [];
    for (let i = 0; i < rects.length; i++) {{
      const r = rects[i];
      const n = hash(r.x|0, r.y|0, r.width|0, i);
      out.push(new DOMRect(r.x + n, r.y + n, r.width + n, r.height + n));
    }}
    return out;
  }});
}})();",
            seed = self.noise_seed,
        )
    }

    pub fn intl_script(&self) -> String {
        let q = |s: &str| serde_json::to_string(s).unwrap_or_default();
        format!(
            r"(() => {{
  const loc = {locale}; const tz = {tz};
  const ipf = window.__cosmiumPf;
  const wrap = (Ctor, injectTz) => {{
    const Orig = Ctor; const nm = Ctor.name;
    const fn = function(...args) {{
      if (args.length === 0 || args[0] === undefined) args[0] = loc;
      if (injectTz && tz) {{
        const opts = args[1] && typeof args[1] === 'object' ? args[1] : {{}};
        if (!opts.timeZone) {{ opts.timeZone = tz; args[1] = opts; }}
      }}
      return new Orig(...args);
    }};
    Object.defineProperty(fn, 'name', {{ value: nm, configurable: true }});
    if (ipf) ipf.add(fn);
    return fn;
  }};
  Intl.DateTimeFormat = wrap(Intl.DateTimeFormat, true);
  Intl.NumberFormat = wrap(Intl.NumberFormat, false);
  if (Intl.ListFormat) Intl.ListFormat = wrap(Intl.ListFormat, false);
  if (Intl.RelativeTimeFormat) Intl.RelativeTimeFormat = wrap(Intl.RelativeTimeFormat, false);
  if (Intl.DisplayNames) Intl.DisplayNames = wrap(Intl.DisplayNames, false);
  if (Intl.PluralRules) Intl.PluralRules = wrap(Intl.PluralRules, false);
}})();",
            locale = q(&self.locale),
            tz = q(&self.timezone),
        )
    }

    pub fn browser_state_script(&self) -> String {
        format!(
            r"(() => {{
  const HL = {hl};
  const origDesc = Object.getOwnPropertyDescriptor(History.prototype, 'length');
  const hlFn = function() {{ const real = origDesc.get.call(this); return real < HL ? HL : real; }};
  Object.defineProperty(hlFn, 'name', {{ value: 'get length', configurable: true }});
  const hpf = window.__cosmiumPf; if (hpf) hpf.add(hlFn);
  Object.defineProperty(History.prototype, 'length', {{ get: hlFn, configurable: true }});
  const exts = {exts};
  const dlCount = {dl};
  if (window.chrome) {{
    if (!chrome.downloads) chrome.downloads = {{}};
    const fakeItems = Array.from({{ length: dlCount }}, (_, i) => ({{
      id: i + 1, url: 'https://example.com/file' + (i + 1) + '.pdf',
      filename: 'file' + (i + 1) + '.pdf', state: 'complete',
      totalBytes: 102400 + i * 51200, bytesReceived: 102400 + i * 51200,
      exists: true, canResume: false, paused: false, danger: 'safe',
      mime: 'application/pdf', startTime: new Date(Date.now() - (i + 1) * 86400000).toISOString(),
    }}));
    chrome.downloads.search = function(q, cb) {{
      if (typeof cb === 'function') cb(fakeItems);
      return Promise.resolve(fakeItems);
    }};
    chrome.downloads.getFileIcon = function(id, opts, cb) {{
      const fn = cb || opts;
      if (typeof fn === 'function') fn('data:image/png;base64,iVBOR');
      return Promise.resolve('data:image/png;base64,iVBOR');
    }};
    if (!chrome.management) chrome.management = {{}};
    chrome.management.getAll = function(cb) {{
      if (typeof cb === 'function') cb(exts);
      return Promise.resolve(exts);
    }};
    chrome.management.getSelf = function(cb) {{
      const self = {{ id: 'cosmium', name: 'Chrome', type: 'extension',
        enabled: true, version: '1.0', mayDisable: false }};
      if (typeof cb === 'function') cb(self);
      return Promise.resolve(self);
    }};
  }}
  const _pf = window.__cosmiumPf;
  if (_pf) {{
    if (chrome.downloads) {{
      _pf.add(chrome.downloads.search);
      _pf.add(chrome.downloads.getFileIcon);
    }}
    if (chrome.management) {{
      _pf.add(chrome.management.getAll);
      _pf.add(chrome.management.getSelf);
    }}
  }}
}})();",
            hl = self.history_length,
            dl = self.download_count,
            exts = self.extensions_json,
        )
    }
}

#[cfg(test)]
#[path = "stealth_scripts_tests.rs"]
mod tests;
