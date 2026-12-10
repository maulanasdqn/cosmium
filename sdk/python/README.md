# cosmium (Python)

A Python client for a Cosmium server (`cosmium serve`). It has no dependencies. Playwright is optional.

```bash
pip install cosmium            # client only
pip install "cosmium[playwright]"
```

The client reads `COSMIUM_URL` (default `http://localhost:3000`) and `COSMIUM_API_KEY` (default `dev-key`).

## Scrape a page

```python
from cosmium import Client

client = Client()
result = client.scrape(
    "https://example.com",
    "win11_rtx3060_en-us",
    proxy="socks5://user:pass@host:1080",
    proxy_policy="block",
    wait_ms=1500,
    extract=["h1"],
)
print(result["http_status"], result["blocked"], result["extracted"])
```

Other keyword arguments go to `POST /api/v1/scrape` as they are, for example `screenshot=True`, `include_html=True` or `retries=2`.

## Drive a browser with Playwright

```python
from playwright.sync_api import sync_playwright
from cosmium import Client

client = Client()
with client.open_session("win11_rtx3060_en-us", proxy="http://user:pass@host:3128") as session:
    with sync_playwright() as p:
        browser = session.connect_playwright(p)
        page = browser.contexts[0].new_page()
        page.goto("https://example.com")
        print(page.title())
```

The session closes when the `with` block ends. Cosmium sets up every new page with the profile, also pages that Playwright opens.

With the async Playwright API, use `await session.connect_playwright_async(p)`.

## Errors

A server error raises `CosmiumError` with `status` and `message`. For example, `429` means that the server has its maximum number of open sessions.

## Test

```bash
PYTHONPATH=src python -m unittest discover -s tests
```
