# @psudevteam/cosmium (Node)

A Node client for a Cosmium server (`cosmium serve`). It needs Node 18 or later and has no dependencies. Playwright and Puppeteer are optional.

```bash
npm install @psudevteam/cosmium
```

The client reads `COSMIUM_URL` (default `http://localhost:3000`) and `COSMIUM_API_KEY` (default `dev-key`).

## Scrape a page

```js
import { Client } from '@psudevteam/cosmium';

const client = new Client();
const result = await client.scrape('https://example.com', 'win11_rtx3060_en-us', {
  proxy: 'socks5://user:pass@host:1080',
  proxyPolicy: 'block',
  wait_ms: 1500,
  extract: ['h1'],
});
console.log(result.http_status, result.blocked, result.extracted);
```

Other options go to `POST /api/v1/scrape` as they are, for example `screenshot`, `include_html` or `retries`.

## Drive a browser with Playwright

```js
import { chromium } from 'playwright-core';
import { Client } from '@psudevteam/cosmium';

const client = new Client();
const session = await client.openSession('win11_rtx3060_en-us', { proxy: 'http://user:pass@host:3128' });
try {
  const browser = await session.connectPlaywright(chromium);
  const page = await browser.contexts()[0].newPage();
  await page.goto('https://example.com');
  console.log(await page.title());
} finally {
  await session.close();
}
```

With Puppeteer, use `await session.connectPuppeteer(puppeteer)`. On Node 20.4 or later you can also write `await using session = await client.openSession(...)`.

Cosmium sets up every new page with the profile, also pages that Playwright or Puppeteer opens.

## Errors

A server error throws `CosmiumError` with `status` and `serverMessage`. For example, `429` means that the server has its maximum number of open sessions.

## Test

```bash
npm test
```
