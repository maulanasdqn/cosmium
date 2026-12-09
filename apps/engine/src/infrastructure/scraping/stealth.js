(() => {
  const nts = Function.prototype.toString;
  const pf = new Set();
  Object.defineProperty(window, '__cosmiumPf', { value: pf, configurable: true, enumerable: false });
  const h = {
    apply(target, thisArg, args) {
      if (pf.has(thisArg)) return 'function ' + (thisArg.name || '') + '() { [native code] }';
      return nts.call(thisArg);
    }
  };
  Function.prototype.toString = new Proxy(nts, h);
  pf.add(Function.prototype.toString);

  const asFn = (fn) => { pf.add(fn); return fn; };
  const def = (obj, key, value) => {
    const fn = function() { return value; };
    Object.defineProperty(fn, 'name', { value: 'get ' + key, configurable: true });
    pf.add(fn);
    Object.defineProperty(obj, key, { get: fn, configurable: true, enumerable: true });
  };
  Object.defineProperty(window, '__cosmiumDef', { value: def, configurable: true, enumerable: false });

  const STACK_NOISE = ['cdc_', '__webdriver', 'chromiumoxide', 'puppeteer', '__playwright', 'selenium'];
  const origCapture = Error.captureStackTrace;
  if (origCapture) {
    Error.captureStackTrace = asFn(function(target, ctor) {
      origCapture.call(this, target, ctor);
      if (target.stack) target.stack = target.stack.split('\n').filter(l => !STACK_NOISE.some(n => l.includes(n))).join('\n');
    });
  }
  const origStack = Object.getOwnPropertyDescriptor(Error.prototype, 'stack');
  if (origStack) {
    const stackGet = function() {
      const val = origStack.get ? origStack.get.call(this) : origStack.value;
      if (typeof val !== 'string') return val;
      return val.split('\n').filter(l => !STACK_NOISE.some(n => l.includes(n))).join('\n');
    };
    Object.defineProperty(stackGet, 'name', { value: 'get stack', configurable: true });
    pf.add(stackGet);
    const stackSet = function(v) { if (origStack.set) origStack.set.call(this, v); };
    Object.defineProperty(stackSet, 'name', { value: 'set stack', configurable: true });
    pf.add(stackSet);
    Object.defineProperty(Error.prototype, 'stack', {
      get: stackGet, set: stackSet, configurable: true,
    });
  }
  try { delete Error.prepareStackTrace; } catch (_) {}

  const AUTOMATION_VARS = [
    'callPhantom', '_phantom', '__phantomas', 'domAutomation', 'domAutomationController',
    '__selenium_evaluate', '__fxdriver_evaluate', '__driver_evaluate',
    '__webdriver_evaluate', '__selenium_unwrapped', '__fxdriver_unwrapped',
    '__driver_unwrapped', '__webdriver_unwrapped', '__puppeteer_evaluation_script__',
  ];
  for (const v of AUTOMATION_VARS) { try { if (v in window) delete window[v]; } catch (_) {} }
  try {
    for (const key of Object.getOwnPropertyNames(window)) {
      if (key.startsWith('cdc_') || key.startsWith('$cdc_') || key.startsWith('$chrome_')) {
        try { delete window[key]; } catch (_) {}
      }
    }
  } catch (_) {}

  const NavProto = Object.getPrototypeOf(navigator);
  try { if ('webdriver' in NavProto) delete NavProto.webdriver; } catch (_) {}
  def(NavProto, 'webdriver', false);

  if (!window.chrome) window.chrome = {};
  if (!window.chrome.runtime) {
    window.chrome.runtime = {
      connect: asFn(function(){}), sendMessage: asFn(function(){}), id: undefined,
      PlatformOs: { MAC:'mac', WIN:'win', ANDROID:'android', CROS:'cros', LINUX:'linux', OPENBSD:'openbsd' },
      PlatformArch: { ARM:'arm', X86_32:'x86-32', X86_64:'x86-64', MIPS:'mips', MIPS64:'mips64' },
      PlatformNaclArch: { ARM:'arm', X86_32:'x86-32', X86_64:'x86-64', MIPS:'mips', MIPS64:'mips64' },
      RequestUpdateCheckStatus: { THROTTLED:'throttled', NO_UPDATE:'no_update', UPDATE_AVAILABLE:'update_available' },
      OnInstalledReason: { INSTALL:'install', UPDATE:'update', CHROME_UPDATE:'chrome_update', SHARED_MODULE_UPDATE:'shared_module_update' },
      OnRestartRequiredReason: { APP_UPDATE:'app_update', OS_UPDATE:'os_update', PERIODIC:'periodic' },
    };
  }
  if (!window.chrome.app) {
    window.chrome.app = {
      isInstalled: false,
      InstallState: { DISABLED:'disabled', INSTALLED:'installed', NOT_INSTALLED:'not_installed' },
      RunningState: { CANNOT_RUN:'cannot_run', READY_TO_RUN:'ready_to_run', RUNNING:'running' },
      getDetails: asFn(function(){ return null; }),
      getIsInstalled: asFn(function(){ return false; }),
      installState: asFn(function(cb){ if(cb) cb('not_installed'); }),
      runningState: asFn(function(){ return 'cannot_run'; }),
    };
  }
  if (!window.chrome.csi) {
    window.chrome.csi = asFn(function() {
      return { onloadT: 0, startE: Date.now(), pageT: performance.now(), tran: 15 };
    });
  }
  if (!window.chrome.loadTimes) {
    window.chrome.loadTimes = asFn(function() {
      const now = Date.now() / 1000;
      return {
        commitLoadTime: now, connectionInfo: 'h2', finishDocumentLoadTime: 0,
        finishLoadTime: 0, firstPaintAfterLoadTime: 0, firstPaintTime: 0,
        navigationType: 'Other', npnNegotiatedProtocol: 'h2',
        requestTime: now - 0.16, startLoadTime: now - 0.16,
        wasAlternateProtocolAvailable: false, wasFetchedViaSpdy: true, wasNpnNegotiated: true,
      };
    });
  }

  if (navigator.plugins.length === 0) {
    const fp = {
      0: { type:'application/pdf', suffixes:'pdf', description:'Portable Document Format' },
      name:'PDF Viewer', description:'Portable Document Format', filename:'internal-pdf-viewer', length:1,
    };
    Object.setPrototypeOf(fp, Plugin.prototype);
    Object.setPrototypeOf(fp[0], MimeType.prototype);
    const fps = { 0:fp, length:1, item:asFn(function(i){return this[i]||null}), namedItem:asFn(function(n){return this[0]&&this[0].name===n?this[0]:null}), refresh:asFn(function(){}) };
    Object.setPrototypeOf(fps, PluginArray.prototype);
    def(NavProto, 'plugins', fps);
    const fmt = { 0:fp[0], length:1, item:asFn(function(i){return this[i]||null}), namedItem:asFn(function(n){return this[0]&&this[0].type===n?this[0]:null}) };
    Object.setPrototypeOf(fmt, MimeTypeArray.prototype);
    def(NavProto, 'mimeTypes', fmt);
  }

  const origQuery = window.Permissions && Permissions.prototype.query;
  if (origQuery) {
    const promptPerms = new Set([
      'geolocation','camera','microphone','midi','background-sync',
      'ambient-light-sensor','accelerometer','gyroscope','magnetometer',
      'clipboard-read','clipboard-write','screen-wake-lock',
      'storage-access','window-management','local-fonts',
    ]);
    Permissions.prototype.query = asFn(function(p) {
      if (p.name === 'notifications')
        return Promise.resolve({ state: Notification.permission || 'default', onchange: null });
      if (promptPerms.has(p.name))
        return Promise.resolve({ state: 'prompt', onchange: null });
      return origQuery.call(this, p);
    });
  }

  if (window.outerWidth === 0) {
    const owFn = function() { return window.innerWidth; };
    Object.defineProperty(owFn, 'name', { value: 'get outerWidth', configurable: true });
    pf.add(owFn);
    Object.defineProperty(window, 'outerWidth', { get: owFn, configurable: true, enumerable: true });
  }
  if (window.outerHeight === 0) {
    const ohFn = function() { return window.innerHeight + 85; };
    Object.defineProperty(ohFn, 'name', { value: 'get outerHeight', configurable: true });
    pf.add(ohFn);
    Object.defineProperty(window, 'outerHeight', { get: ohFn, configurable: true, enumerable: true });
  }

  Document.prototype.hasFocus = asFn(function(){ return true; });
  def(Document.prototype, 'visibilityState', 'visible');
  def(Document.prototype, 'hidden', false);
  if (navigator.pdfViewerEnabled === undefined) def(NavProto, 'pdfViewerEnabled', true);
  try { if (Notification.permission === 'denied') def(Notification, 'permission', 'default'); } catch {}

  try {
    const origSrcDesc = Object.getOwnPropertyDescriptor(HTMLIFrameElement.prototype, 'contentWindow');
    if (origSrcDesc && origSrcDesc.get) {
      const origGet = origSrcDesc.get;
      const syncNav = ['webdriver','hardwareConcurrency','deviceMemory','languages','language','platform','pdfViewerEnabled','maxTouchPoints'];
      const syncScr = ['width','height','availWidth','availHeight','availLeft','availTop','colorDepth','pixelDepth','isExtended'];
      const syncConn = ['effectiveType','type','downlink','rtt','saveData'];
      const ifrSynced = new WeakSet();
      Object.defineProperty(HTMLIFrameElement.prototype, 'contentWindow', {
        get: asFn(function() {
          const w = origGet.call(this);
          if (w && !ifrSynced.has(w)) {
            ifrSynced.add(w);
            try {
              if (!w.chrome) w.chrome = window.chrome;
              const nv = Object.getPrototypeOf(w.navigator);
              if (nv) for (const p of syncNav) try { def(nv, p, navigator[p]); } catch(_) {}
              const sp = w.screen && Object.getPrototypeOf(w.screen);
              if (sp) for (const p of syncScr) try { def(sp, p, screen[p]); } catch(_) {}
              if (w.navigator.connection && navigator.connection) {
                const cp = Object.getPrototypeOf(w.navigator.connection);
                if (cp) for (const p of syncConn) try { def(cp, p, navigator.connection[p]); } catch(_) {}
              }
              try { def(w, 'devicePixelRatio', window.devicePixelRatio); } catch(_) {}
            } catch (_) {}
          }
          return w;
        }),
        configurable: true, enumerable: true,
      });
    }
  } catch (_) {}
})();
