await new Promise((resolve) => {
  let tries = 0;
  const poll = () => {
    tries++;
    const cells = [...document.querySelectorAll('td.result, td.passed, td.failed, td.warn')];
    const named = (cls) => cells
      .filter((td) => td.classList.contains(cls))
      .map((td) => (td.id || td.previousElementSibling?.innerText || '?').replace(/-result$/, '').trim());
    const passed = named('passed');
    const failed = named('failed');
    const warn = named('warn');
    if (passed.length + failed.length >= 20 || tries > 40) {
      resolve(JSON.stringify({ passed: passed.length, failed, warn }));
    } else {
      setTimeout(poll, 500);
    }
  };
  poll();
})
