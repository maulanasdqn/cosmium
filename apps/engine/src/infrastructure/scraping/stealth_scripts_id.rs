use super::stealth::StealthConfig;

impl StealthConfig {
    pub fn timezone_offset_script(&self) -> String {
        let tz = serde_json::to_string(&self.timezone).unwrap_or_default();
        format!(
            r"(() => {{
  const tz = {tz};
  const origGTO = Date.prototype.getTimezoneOffset;
  function offsetFor(date) {{
    try {{
      const fmt = new Intl.DateTimeFormat('en-US', {{
        timeZone: tz, timeZoneName: 'shortOffset',
      }});
      const parts = fmt.formatToParts(date);
      const tzp = parts.find(p => p.type === 'timeZoneName');
      if (!tzp) return origGTO.call(date);
      const m = tzp.value.match(/GMT([+-]?\d+)(?::(\d+))?/);
      if (!m) return origGTO.call(date);
      const h = parseInt(m[1], 10);
      const min = parseInt(m[2] || '0', 10);
      return -(h * 60 + (h < 0 ? -min : min));
    }} catch (_) {{ return origGTO.call(date); }}
  }}
  Date.prototype.getTimezoneOffset = function getTimezoneOffset() {{
    return offsetFor(this);
  }};
  const pf = window.__cosmiumPf;
  if (pf) pf.add(Date.prototype.getTimezoneOffset);
}})();",
        )
    }

    pub fn voices_script(&self) -> String {
        let voices = &self.voices_json;
        format!(
            r"(() => {{
  const data = {voices};
  if (!window.speechSynthesis) return;
  const pf = window.__cosmiumPf;
  const asFn = (fn) => {{ if (pf) pf.add(fn); return fn; }};
  const vlist = data.map(v => {{
    const sv = Object.create(SpeechSynthesisVoice.prototype);
    Object.defineProperties(sv, {{
      name:         {{ get: () => v.name,         enumerable: true }},
      lang:         {{ get: () => v.lang,         enumerable: true }},
      default:      {{ get: () => v.default,      enumerable: true }},
      localService: {{ get: () => v.localService, enumerable: true }},
      voiceURI:     {{ get: () => v.voiceURI,     enumerable: true }},
    }});
    return sv;
  }});
  speechSynthesis.getVoices = asFn(function getVoices() {{ return vlist.slice(); }});
  speechSynthesis.addEventListener('voiceschanged', function() {{}});
}})();",
        )
    }

    pub fn webgpu_script(&self) -> String {
        if self.webgpu_vendor.is_empty() {
            return String::new();
        }
        let gpu_vendor = serde_json::to_string(&self.webgpu_vendor).unwrap_or_default();
        let gpu_arch = serde_json::to_string(&self.webgpu_architecture).unwrap_or_default();
        let gpu_dev = serde_json::to_string(&self.webgpu_device).unwrap_or_default();
        format!(
            r"(() => {{
  if (!navigator.gpu) return;
  const pf = window.__cosmiumPf;
  const asFn = (fn) => {{ if (pf) pf.add(fn); return fn; }};
  const origRA = navigator.gpu.requestAdapter.bind(navigator.gpu);
  navigator.gpu.requestAdapter = asFn(async function requestAdapter(opts) {{
    const adapter = await origRA(opts);
    if (!adapter) return adapter;
    const info = adapter.info || adapter.requestAdapterInfo && await adapter.requestAdapterInfo();
    if (info) {{
      const proto = Object.getPrototypeOf(info);
      const s = (k, val) => Object.defineProperty(proto, k, {{ get: () => val, configurable: true, enumerable: true }});
      s('vendor', {gpu_vendor});
      s('architecture', {gpu_arch});
      s('device', {gpu_dev});
    }}
    return adapter;
  }});
}})();",
        )
    }
}

#[cfg(test)]
#[path = "stealth_scripts_id_tests.rs"]
mod tests;
