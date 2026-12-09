use super::stealth::StealthConfig;

impl StealthConfig {
    pub fn performance_script(&self) -> String {
        let seed = self.noise_seed;
        let paint_offset = 80 + (seed % 120);
        let content_paint_offset = paint_offset + 20 + ((seed >> 8) % 80);
        format!(
            r"(() => {{
  const pf = window.__cosmiumPf;
  const asFn = (fn) => {{ if (pf) pf.add(fn); return fn; }};
  const origGetByType = performance.getEntriesByType.bind(performance);
  const origGetByName = performance.getEntriesByName.bind(performance);
  const fpOff = {paint_offset};
  const fcpOff = {content_paint_offset};
  const synth = [
    {{ name:'first-paint', entryType:'paint', startTime:fpOff, duration:0 }},
    {{ name:'first-contentful-paint', entryType:'paint', startTime:fcpOff, duration:0 }},
  ];
  for (const e of synth) Object.setPrototypeOf(e, PerformancePaintTiming.prototype);
  performance.getEntriesByType = asFn(function getEntriesByType(t) {{
    const r = origGetByType(t);
    if (t === 'paint' && r.length === 0) return synth.slice();
    return r;
  }});
  performance.getEntriesByName = asFn(function getEntriesByName(n, t) {{
    const r = origGetByName(n, t);
    if (r.length === 0 && (n === 'first-paint' || n === 'first-contentful-paint'))
      return synth.filter(e => e.name === n);
    return r;
  }});
}})();",
        )
    }

    pub fn connection_script(&self) -> String {
        format!(
            r"(() => {{
  const etype = {etype};
  const dl = {dl};
  const rtt = {rtt};
  const save = {save};
  const proto = navigator.connection
    ? Object.getPrototypeOf(navigator.connection)
    : null;
  if (!proto) return;
  const d = (k, v) => Object.defineProperty(proto, k, {{ get: () => v, configurable: true, enumerable: true }});
  d('effectiveType', etype);
  d('type', 'wifi');
  d('downlink', dl);
  d('rtt', rtt);
  d('saveData', save);
}})();",
            etype = serde_json::to_string(&self.connection_effective_type)
                .unwrap_or_else(|_| "\"4g\"".into()),
            dl = self.connection_downlink,
            rtt = self.connection_rtt,
            save = if self.connection_save_data {
                "true"
            } else {
                "false"
            },
        )
    }

    pub fn storage_script(&self) -> String {
        format!(
            r"(() => {{
  const quota = {quota};
  const usage = {usage};
  if (!navigator.storage || !navigator.storage.estimate) return;
  const pf = window.__cosmiumPf;
  const asFn = (fn) => {{ if (pf) pf.add(fn); return fn; }};
  navigator.storage.estimate = asFn(function estimate() {{
    return Promise.resolve({{ quota, usage, usageDetails: {{}} }});
  }});
}})();",
            quota = self.storage_quota,
            usage = self.storage_usage,
        )
    }

    #[expect(
        clippy::unused_self,
        reason = "consistent API surface with other stealth scripts"
    )]
    pub fn webrtc_script(&self) -> String {
        String::from(
            r"(() => {
  const Orig = window.RTCPeerConnection || window.webkitRTCPeerConnection;
  if (!Orig) return;
  const pf = window.__cosmiumPf;
  const asFn = (fn) => { if (pf) pf.add(fn); return fn; };
  const priv4 = /^(10\.|172\.(1[6-9]|2\d|3[01])\.|192\.168\.|127\.)/;
  const priv6 = /^(::1|fc|fd|fe80)/i;
  const isPriv = (ip) => priv4.test(ip) || priv6.test(ip);
  const filterSDP = (sdp) => {
    if (!sdp) return sdp;
    return sdp.split('\r\n').filter(l => {
      if (!l.startsWith('a=candidate:')) return true;
      const p = l.split(' '); return p.length < 5 || !isPriv(p[4]);
    }).join('\r\n');
  };
  const origSLD = Orig.prototype.setLocalDescription;
  Orig.prototype.setLocalDescription = asFn(function setLocalDescription(desc) {
    if (desc && desc.sdp) desc = { type: desc.type, sdp: filterSDP(desc.sdp) };
    return origSLD.call(this, desc);
  });
  const origCO = Orig.prototype.createOffer;
  Orig.prototype.createOffer = asFn(function createOffer() {
    return origCO.apply(this, arguments).then(d => {
      if (d && d.sdp) d.sdp = filterSDP(d.sdp); return d;
    });
  });
  const origCA = Orig.prototype.createAnswer;
  Orig.prototype.createAnswer = asFn(function createAnswer() {
    return origCA.apply(this, arguments).then(d => {
      if (d && d.sdp) d.sdp = filterSDP(d.sdp); return d;
    });
  });
  const oicDesc = Object.getOwnPropertyDescriptor(Orig.prototype, 'onicecandidate');
  if (oicDesc && oicDesc.set) {
    const origSet = oicDesc.set;
    Object.defineProperty(Orig.prototype, 'onicecandidate', {
      get: oicDesc.get,
      set: function(fn) {
        origSet.call(this, typeof fn !== 'function' ? fn : function(ev) {
          if (ev.candidate) {
            const p = (ev.candidate.candidate || '').split(' ');
            if (p.length >= 5 && isPriv(p[4])) return;
          }
          fn.call(this, ev);
        });
      },
      configurable: true,
    });
  }
})();",
        )
    }

    pub fn touch_script(&self) -> String {
        if self.max_touch_points == 0 {
            return String::from(
                r"(() => {
  try { delete window.ontouchstart; } catch (_) {}
  try {
    Object.defineProperty(window, 'ontouchstart', {
      get: () => undefined, set: () => {}, configurable: true,
    });
  } catch (_) {}
})();",
            );
        }
        format!(
            r"(() => {{
  const tp = {tp};
  if (!('ontouchstart' in window))
    Object.defineProperty(window, 'ontouchstart', {{ value: null, configurable: true }});
  const nv = Object.getPrototypeOf(navigator);
  Object.defineProperty(nv, 'maxTouchPoints', {{ get: () => tp, configurable: true, enumerable: true }});
}})();",
            tp = self.max_touch_points,
        )
    }
}

#[cfg(test)]
#[path = "stealth_scripts_env_tests.rs"]
mod tests;
