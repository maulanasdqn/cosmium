await new Promise((resolve) => {
  let tries = 0;
  const after = (lines, label) => {
    const i = lines.indexOf(label);
    return i > 0 ? lines[i - 1] : null;
  };
  const poll = () => {
    tries++;
    const text = document.body ? document.body.innerText : '';
    const m = text.match(/Your Browser Fingerprint is (\w+)/);
    const lines = text.split('\n').map((l) => l.trim()).filter(Boolean);
    const fingerprint = after(lines, 'Fingerprint');
    const pending = [fingerprint, after(lines, 'Location'), after(lines, 'Proxy')]
      .some((v) => !v || v.startsWith('Collecting'));
    const settled = m && m[1].toLowerCase() !== 'scanning' && !pending;
    if (m && (settled || tries > 100)) {
      resolve(JSON.stringify({
        verdict: m[1].toLowerCase(),
        location: after(lines, 'Location'),
        proxy: after(lines, 'Proxy'),
        fingerprint,
        bot: after(lines, 'Bot check'),
      }));
    } else if (tries > 110) {
      resolve('TIMEOUT:' + text.substring(0, 500));
    } else {
      setTimeout(poll, 500);
    }
  };
  poll();
})
