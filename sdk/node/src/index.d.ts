export type ProxyPolicy = 'off' | 'warn' | 'block';

export interface ClientOptions {
  baseUrl?: string;
  apiKey?: string;
  timeoutMs?: number;
}

export interface ProxyOptions {
  proxy?: string;
  proxyPolicy?: ProxyPolicy;
  requireProxy?: boolean;
}

export interface ScrapeOptions extends ProxyOptions {
  wait_ms?: number;
  screenshot?: boolean;
  headful?: boolean;
  extract?: string[];
  script?: string;
  include_html?: boolean;
  wait_for_api?: string;
  retries?: number;
  geo_sync?: boolean;
  block_media?: boolean;
  [key: string]: unknown;
}

export interface ScrapeResult {
  url: string;
  final_url: string;
  http_status: number;
  html_length: number;
  html?: string;
  user_agent: string;
  cookies_count: number;
  blocked: boolean;
  extracted: unknown;
  screenshot_base64?: string;
  proxy_used?: string;
  elapsed_ms: number;
  attempts: number;
}

export interface OpenSessionOptions extends ProxyOptions {
  headful?: boolean;
  geoSync?: boolean;
}

export class CosmiumError extends Error {
  status: number;
  serverMessage: string;
}

export class Session {
  id: string;
  profile: string;
  cdpUrl: string;
  isProxied: boolean;
  createdAt: number;
  expiresAt: number;
  close(): Promise<void>;
  connectPlaywright<B>(chromium: { connectOverCDP(url: string): Promise<B> }): Promise<B>;
  connectPuppeteer<B>(puppeteer: { connect(options: { browserWSEndpoint: string }): Promise<B> }): Promise<B>;
  [Symbol.asyncDispose](): Promise<void>;
}

export class Client {
  constructor(options?: ClientOptions);
  baseUrl: string;
  apiKey: string;
  timeoutMs: number;
  health(): Promise<unknown>;
  profiles(): Promise<string[]>;
  scrape(url: string, profile: string, options?: ScrapeOptions): Promise<ScrapeResult>;
  openSession(profile: string, options?: OpenSessionOptions): Promise<Session>;
  sessions(): Promise<Session[]>;
  closeSession(id: string): Promise<void>;
}
