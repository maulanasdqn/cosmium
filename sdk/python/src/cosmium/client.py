from __future__ import annotations

import json
import os
import urllib.error
import urllib.request
from typing import Any, Dict, List, Optional

from .session import Session

DEFAULT_URL = "http://localhost:3000"
DEFAULT_TIMEOUT_S = 120.0


class CosmiumError(Exception):
    def __init__(self, status: int, message: str) -> None:
        super().__init__(f"cosmium server returned {status}: {message}")
        self.status = status
        self.message = message


def _proxy_guard(policy: Optional[str], require_proxy: bool) -> Optional[Dict[str, Any]]:
    if policy is None and not require_proxy:
        return None
    return {"policy": policy or "warn", "is_proxy_required": require_proxy}


class Client:
    def __init__(
        self,
        base_url: Optional[str] = None,
        api_key: Optional[str] = None,
        timeout: float = DEFAULT_TIMEOUT_S,
    ) -> None:
        self.base_url = (base_url or os.environ.get("COSMIUM_URL") or DEFAULT_URL).rstrip("/")
        self.api_key = api_key or os.environ.get("COSMIUM_API_KEY") or "dev-key"
        self.timeout = timeout

    def _request(self, method: str, path: str, body: Optional[Dict[str, Any]] = None) -> Any:
        data = None if body is None else json.dumps(body).encode()
        req = urllib.request.Request(
            f"{self.base_url}/api{path}",
            data=data,
            method=method,
            headers={"x-api-key": self.api_key, "content-type": "application/json"},
        )
        try:
            with urllib.request.urlopen(req, timeout=self.timeout) as resp:
                raw = resp.read()
        except urllib.error.HTTPError as e:
            raw = e.read()
            try:
                message = json.loads(raw).get("error", raw.decode(errors="replace"))
            except ValueError:
                message = raw.decode(errors="replace")
            raise CosmiumError(e.code, message) from None
        return json.loads(raw) if raw else None

    def health(self) -> Any:
        return self._request("GET", "/health")

    def profiles(self) -> List[str]:
        return self._request("GET", "/v1/profiles")["profiles"]

    def scrape(
        self,
        url: str,
        profile: str,
        *,
        proxy: Optional[str] = None,
        proxy_policy: Optional[str] = None,
        require_proxy: bool = False,
        **options: Any,
    ) -> Dict[str, Any]:
        body: Dict[str, Any] = {"url": url, "profile": profile, **options}
        if proxy is not None:
            body["proxy"] = proxy
        guard = _proxy_guard(proxy_policy, require_proxy)
        if guard is not None:
            body["proxy_guard"] = guard
        return self._request("POST", "/v1/scrape", body)

    def open_session(
        self,
        profile: str,
        *,
        proxy: Optional[str] = None,
        headful: bool = False,
        geo_sync: bool = False,
        proxy_policy: Optional[str] = None,
        require_proxy: bool = False,
    ) -> Session:
        body: Dict[str, Any] = {"profile": profile, "headful": headful, "geo_sync": geo_sync}
        if proxy is not None:
            body["proxy"] = proxy
        guard = _proxy_guard(proxy_policy, require_proxy)
        if guard is not None:
            body["proxy_guard"] = guard
        return Session.from_json(self, self._request("POST", "/v1/sessions", body))

    def sessions(self) -> List[Session]:
        return [Session.from_json(self, s) for s in self._request("GET", "/v1/sessions")["sessions"]]

    def close_session(self, session_id: str) -> None:
        self._request("DELETE", f"/v1/sessions/{session_id}")
