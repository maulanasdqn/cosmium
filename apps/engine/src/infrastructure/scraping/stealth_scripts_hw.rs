use super::stealth::StealthConfig;

impl StealthConfig {
    pub fn battery_script(&self) -> String {
        let ct = if self.battery_charging_time.is_infinite() {
            "Infinity".to_owned()
        } else {
            format!("{}", self.battery_charging_time)
        };
        let dt = if self.battery_discharging_time.is_infinite() {
            "Infinity".to_owned()
        } else {
            format!("{}", self.battery_discharging_time)
        };
        format!(
            r"(() => {{
  if (!navigator.getBattery) return;
  const pf = window.__cosmiumPf;
  const asFn = (fn) => {{ if (pf) pf.add(fn); return fn; }};
  const bm = {{
    charging: {ch},
    chargingTime: {ct},
    dischargingTime: {dt},
    level: {lv},
    addEventListener: asFn(function addEventListener() {{}}),
    removeEventListener: asFn(function removeEventListener() {{}}),
    dispatchEvent: asFn(function dispatchEvent() {{ return true; }}),
  }};
  for (const k of ['onchargingchange','onchargingtimechange','ondischargingtimechange','onlevelchange'])
    bm[k] = null;
  Object.setPrototypeOf(bm, BatteryManager.prototype);
  navigator.getBattery = asFn(function getBattery() {{ return Promise.resolve(bm); }});
}})();",
            ch = if self.battery_charging {
                "true"
            } else {
                "false"
            },
            ct = ct,
            dt = dt,
            lv = self.battery_level,
        )
    }

    pub fn orientation_script(&self) -> String {
        let landscape = self.screen_width > self.screen_height;
        let orient_type = if landscape {
            "landscape-primary"
        } else {
            "portrait-primary"
        };
        format!(
            r"(() => {{
  const so = screen.orientation;
  if (!so) return;
  const proto = Object.getPrototypeOf(so);
  const d = (k, v) => Object.defineProperty(proto, k, {{ get: () => v, configurable: true, enumerable: true }});
  d('type', '{orient_type}');
  d('angle', 0);
}})();",
        )
    }
}

#[cfg(test)]
#[path = "stealth_scripts_hw_tests.rs"]
mod tests;
