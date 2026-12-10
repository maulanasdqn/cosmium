const DEFAULT_URL = 'http://localhost:3000';
const DEFAULT_TIMEOUT_MS = 120000;

export class CosmiumError extends Error {
  constructor(status, message) {
    super(`cosmium server returned ${status}: ${message}`);
    this.name = 'CosmiumError';
    this.status = status;
    this.serverMessage = message;
  }
}

function buildProxyGuard(proxyPolicy, requireProxy) {
  if (proxyPolicy === undefined && !requireProxy) {
    return undefined;
  }
  return { policy: proxyPolicy ?? 'warn', is_proxy_required: Boolean(requireProxy) };
}

export class Session {
  constructor(client, data) {
    this.client = client;
    this.id = data.id;
    this.profile = data.profile;
    this.cdpUrl = data.cdp_url;
    this.isProxied = data.is_proxied;
    this.createdAt = data.created_at;
    this.expiresAt = data.expires_at;
  }

  close() {
    return this.client.closeSession(this.id);
  }

  connectPlaywright(chromium) {
    return chromium.connectOverCDP(this.cdpUrl);
  }

  connectPuppeteer(puppeteer) {
    return puppeteer.connect({ browserWSEndpoint: this.cdpUrl });
  }

  async [Symbol.asyncDispose]() {
    await this.close();
  }
}

export class Client {
  constructor(options = {}) {
    const env = typeof process === 'undefined' ? {} : process.env;
    this.baseUrl = (options.baseUrl ?? env.COSMIUM_URL ?? DEFAULT_URL).replace(/\/+$/, '');
    this.apiKey = options.apiKey ?? env.COSMIUM_API_KEY ?? 'dev-key';
    this.timeoutMs = options.timeoutMs ?? DEFAULT_TIMEOUT_MS;
  }

  async request(method, path, body) {
    const res = await fetch(`${this.baseUrl}/api${path}`, {
      method,
      headers: { 'x-api-key': this.apiKey, 'content-type': 'application/json' },
      body: body === undefined ? undefined : JSON.stringify(body),
      signal: AbortSignal.timeout(this.timeoutMs),
    });
    const text = await res.text();
    let data = null;
    try {
      data = text ? JSON.parse(text) : null;
    } catch {
      data = null;
    }
    if (!res.ok) {
      throw new CosmiumError(res.status, data?.error ?? text);
    }
    return data;
  }

  health() {
    return this.request('GET', '/health');
  }

  async profiles() {
    return (await this.request('GET', '/v1/profiles')).profiles;
  }

  scrape(url, profile, options = {}) {
    const { proxyPolicy, requireProxy, ...rest } = options;
    const body = { url, profile, ...rest };
    const guard = buildProxyGuard(proxyPolicy, requireProxy);
    if (guard) {
      body.proxy_guard = guard;
    }
    return this.request('POST', '/v1/scrape', body);
  }

  async openSession(profile, options = {}) {
    const body = {
      profile,
      headful: Boolean(options.headful),
      geo_sync: Boolean(options.geoSync),
    };
    if (options.proxy !== undefined) {
      body.proxy = options.proxy;
    }
    const guard = buildProxyGuard(options.proxyPolicy, options.requireProxy);
    if (guard) {
      body.proxy_guard = guard;
    }
    return new Session(this, await this.request('POST', '/v1/sessions', body));
  }

  async sessions() {
    const data = await this.request('GET', '/v1/sessions');
    return data.sessions.map((s) => new Session(this, s));
  }

  async closeSession(id) {
    await this.request('DELETE', `/v1/sessions/${encodeURIComponent(id)}`);
  }
}
