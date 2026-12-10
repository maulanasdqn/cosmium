import json
import threading
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from cosmium import Client, CosmiumError

SESSION = {
    "id": "38a4cc03abc72c8e",
    "profile": "win11_rtx3060_en-us",
    "cdp_url": "ws://127.0.0.1:9222/devtools/browser/x",
    "is_proxied": True,
    "created_at": 1,
    "expires_at": 1801,
}


class Stub(BaseHTTPRequestHandler):
    calls = []

    def _reply(self, status, body):
        raw = json.dumps(body).encode()
        self.send_response(status)
        self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)

    def _record(self):
        n = int(self.headers.get("content-length") or 0)
        body = json.loads(self.rfile.read(n)) if n else None
        Stub.calls.append((self.command, self.path, self.headers.get("x-api-key"), body))

    def do_GET(self):
        self._record()
        if self.path == "/api/v1/sessions":
            self._reply(200, {"sessions": [SESSION]})
        elif self.path == "/api/v1/profiles":
            self._reply(200, {"profiles": ["a", "b"]})
        else:
            self._reply(404, {"error": "not found"})

    def do_POST(self):
        self._record()
        if self.path == "/api/v1/sessions":
            self._reply(200, SESSION)
        elif self.path == "/api/v1/scrape":
            self._reply(429, {"error": "4 browser sessions are open, which is the limit"})
        else:
            self._reply(404, {"error": "not found"})

    def do_DELETE(self):
        self._record()
        self._reply(200, {"deleted": self.path.rsplit("/", 1)[-1]})

    def log_message(self, *args):
        pass


class ClientTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.server = ThreadingHTTPServer(("127.0.0.1", 0), Stub)
        threading.Thread(target=cls.server.serve_forever, daemon=True).start()
        cls.client = Client(f"http://127.0.0.1:{cls.server.server_port}", api_key="k")

    @classmethod
    def tearDownClass(cls):
        cls.server.shutdown()

    def setUp(self):
        Stub.calls.clear()

    def test_open_session_sends_proxy_guard_and_key(self):
        session = self.client.open_session(
            "win11_rtx3060_en-us", proxy="socks5://u:p@h:1080", proxy_policy="block"
        )
        self.assertEqual(session.cdp_url, SESSION["cdp_url"])
        method, path, key, body = Stub.calls[0]
        self.assertEqual((method, path, key), ("POST", "/api/v1/sessions", "k"))
        self.assertEqual(body["proxy"], "socks5://u:p@h:1080")
        self.assertEqual(body["proxy_guard"], {"policy": "block", "is_proxy_required": False})

    def test_session_context_manager_closes(self):
        with self.client.open_session("win11_rtx3060_en-us") as session:
            self.assertNotIn("proxy_guard", Stub.calls[0][3])
        self.assertEqual(Stub.calls[-1][:2], ("DELETE", f"/api/v1/sessions/{session.id}"))

    def test_lists_sessions_and_profiles(self):
        self.assertEqual([s.id for s in self.client.sessions()], [SESSION["id"]])
        self.assertEqual(self.client.profiles(), ["a", "b"])

    def test_server_error_becomes_cosmium_error(self):
        with self.assertRaises(CosmiumError) as ctx:
            self.client.scrape("https://example.com", "win11_rtx3060_en-us", wait_ms=500)
        self.assertEqual(ctx.exception.status, 429)
        self.assertIn("limit", ctx.exception.message)
        self.assertEqual(Stub.calls[0][3]["wait_ms"], 500)


if __name__ == "__main__":
    unittest.main()
