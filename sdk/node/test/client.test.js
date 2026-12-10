import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { createServer } from 'node:http';

import { Client, CosmiumError } from '../src/index.js';

const SESSION = {
  id: '38a4cc03abc72c8e',
  profile: 'win11_rtx3060_en-us',
  cdp_url: 'ws://127.0.0.1:9222/devtools/browser/x',
  is_proxied: true,
  created_at: 1,
  expires_at: 1801,
};

const calls = [];
let server;
let client;

function reply(res, status, body) {
  res.writeHead(status, { 'content-type': 'application/json' });
  res.end(JSON.stringify(body));
}

before(async () => {
  server = createServer((req, res) => {
    let raw = '';
    req.on('data', (c) => {
      raw += c;
    });
    req.on('end', () => {
      calls.push({ method: req.method, url: req.url, key: req.headers['x-api-key'], body: raw ? JSON.parse(raw) : null });
      if (req.url === '/api/v1/sessions' && req.method === 'POST') {
        reply(res, 200, SESSION);
      } else if (req.url === '/api/v1/sessions') {
        reply(res, 200, { sessions: [SESSION] });
      } else if (req.method === 'DELETE') {
        reply(res, 200, { deleted: SESSION.id });
      } else if (req.url === '/api/v1/scrape') {
        reply(res, 429, { error: '4 browser sessions are open, which is the limit' });
      } else {
        reply(res, 404, { error: 'not found' });
      }
    });
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  client = new Client({ baseUrl: `http://127.0.0.1:${server.address().port}/`, apiKey: 'k' });
});

after(() => server.close());

test('openSession sends the key, the proxy and the guard', async () => {
  calls.length = 0;
  const session = await client.openSession('win11_rtx3060_en-us', { proxy: 'socks5://u:p@h:1080', proxyPolicy: 'block' });
  assert.equal(session.cdpUrl, SESSION.cdp_url);
  assert.equal(calls[0].key, 'k');
  assert.equal(calls[0].body.proxy, 'socks5://u:p@h:1080');
  assert.deepEqual(calls[0].body.proxy_guard, { policy: 'block', is_proxy_required: false });
  await session.close();
  assert.equal(calls[1].method, 'DELETE');
  assert.equal(calls[1].url, `/api/v1/sessions/${SESSION.id}`);
});

test('sessions returns Session objects', async () => {
  const list = await client.sessions();
  assert.deepEqual(list.map((s) => s.id), [SESSION.id]);
});

test('a server error throws CosmiumError', async () => {
  calls.length = 0;
  await assert.rejects(client.scrape('https://example.com', 'p', { wait_ms: 500 }), (e) => {
    assert.ok(e instanceof CosmiumError);
    assert.equal(e.status, 429);
    assert.match(e.serverMessage, /limit/);
    return true;
  });
  assert.equal(calls[0].body.wait_ms, 500);
  assert.equal(calls[0].body.proxy_guard, undefined);
});
