use super::stealth::StealthConfig;

impl StealthConfig {
    pub fn media_devices_script(&self) -> String {
        let devices = &self.media_devices_json;
        format!(
            r"(() => {{
  const data = {devices};
  if (!navigator.mediaDevices) return;
  const pf = window.__cosmiumPf;
  const asFn = (fn) => {{ if (pf) pf.add(fn); return fn; }};
  const devs = data.map(d => {{
    const md = Object.create(MediaDeviceInfo.prototype);
    Object.defineProperties(md, {{
      kind:     {{ get: () => d.kind,     enumerable: true }},
      label:    {{ get: () => d.label,    enumerable: true }},
      deviceId: {{ get: () => d.deviceId, enumerable: true }},
      groupId:  {{ get: () => d.groupId,  enumerable: true }},
    }});
    md.toJSON = asFn(function toJSON() {{
      return {{ kind: d.kind, label: d.label, deviceId: d.deviceId, groupId: d.groupId }};
    }});
    return md;
  }});
  navigator.mediaDevices.enumerateDevices = asFn(function enumerateDevices() {{
    return Promise.resolve(devs.slice());
  }});
}})();",
        )
    }

    #[expect(
        clippy::unused_self,
        reason = "consistent API surface with other stealth scripts"
    )]
    pub fn notification_script(&self) -> String {
        String::from(
            r"(() => {
  if (typeof Notification === 'undefined') return;
  const pf = window.__cosmiumPf;
  const asFn = (fn) => { if (pf) pf.add(fn); return fn; };
  Notification.requestPermission = asFn(function requestPermission(cb) {
    const p = Notification.permission || 'default';
    if (typeof cb === 'function') cb(p);
    return Promise.resolve(p);
  });
})();",
        )
    }

    pub fn inner_dimensions_script(&self) -> String {
        format!(
            r"(() => {{
  const aw = {aw};
  const ah = {ah};
  if (window.innerWidth === 0)
    Object.defineProperty(window, 'innerWidth', {{ get: () => aw, configurable: true }});
  if (window.innerHeight === 0)
    Object.defineProperty(window, 'innerHeight', {{ get: () => ah - 85, configurable: true }});
}})();",
            aw = self.avail_width,
            ah = self.avail_height,
        )
    }
}

#[cfg(test)]
#[path = "stealth_scripts_dev_tests.rs"]
mod tests;
