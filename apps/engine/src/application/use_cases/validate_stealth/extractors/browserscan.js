await new Promise((resolve) => {
  let tries = 0;
  const poll = () => {
    tries++;
    const text = document.body ? document.body.innerText : '';
    const lines = text.split('\n').map((l) => l.trim()).filter(Boolean);
    const at = lines.indexOf('Test Results:');
    const overall = at >= 0 ? lines[at + 1] : null;
    const start = lines.indexOf('WebDriver');
    const checks = {};
    if (start >= 0) {
      for (let i = start; i + 1 < lines.length && Object.keys(checks).length < 40; i += 2) {
        if (lines[i].length > 40 || lines[i + 1].length > 20) {
          break;
        }
        checks[lines[i]] = lines[i + 1];
      }
    }
    const flagged = Object.entries(checks).filter(([, v]) => v !== 'Normal').map(([k, v]) => k + ': ' + v);
    if ((overall && Object.keys(checks).length >= 10) || tries > 40) {
      resolve(JSON.stringify({ overall, checks: Object.keys(checks).length, flagged }));
    } else {
      setTimeout(poll, 500);
    }
  };
  poll();
})
