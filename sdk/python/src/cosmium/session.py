from __future__ import annotations

from dataclasses import dataclass, field
from typing import TYPE_CHECKING, Any, Dict

if TYPE_CHECKING:
    from .client import Client


@dataclass
class Session:
    id: str
    profile: str
    cdp_url: str
    is_proxied: bool
    created_at: int
    expires_at: int
    _client: "Client" = field(repr=False, compare=False)

    @classmethod
    def from_json(cls, client: "Client", data: Dict[str, Any]) -> "Session":
        return cls(
            id=data["id"],
            profile=data["profile"],
            cdp_url=data["cdp_url"],
            is_proxied=data["is_proxied"],
            created_at=data["created_at"],
            expires_at=data["expires_at"],
            _client=client,
        )

    def close(self) -> None:
        self._client.close_session(self.id)

    def connect_playwright(self, playwright: Any) -> Any:
        return playwright.chromium.connect_over_cdp(self.cdp_url)

    async def connect_playwright_async(self, playwright: Any) -> Any:
        return await playwright.chromium.connect_over_cdp(self.cdp_url)

    def __enter__(self) -> "Session":
        return self

    def __exit__(self, *exc: Any) -> None:
        self.close()
