"""Ultimate Smart Tube : un lecteur multimédia par TV, état en direct depuis Ultimate Agent Tube."""
from __future__ import annotations

import asyncio
import logging

import aiohttp
from homeassistant.config_entries import ConfigEntry
from homeassistant.const import CONF_HOST, CONF_API_KEY, Platform
from homeassistant.core import HomeAssistant, callback
from homeassistant.helpers.aiohttp_client import async_get_clientsession

from .const import DOMAIN

_LOG = logging.getLogger(__name__)
PLATFORMS = [Platform.MEDIA_PLAYER]


class Hub:
    """Attente longue sur /v1/ha/tvs : chaque réponse est l'état de toutes les TV."""

    def __init__(self, hass: HomeAssistant, url: str, key: str) -> None:
        self.hass, self.url, self.key = hass, url.rstrip("/"), key
        self.session = async_get_clientsession(hass)
        self.tvs: dict[str, dict] = {}
        self.ok = False
        self.listeners: list = []
        self.task: asyncio.Task | None = None

    async def fetch(self, v: int = 0) -> dict:
        async with self.session.get(f"{self.url}/v1/ha/tvs", params={"key": self.key, "v": str(v)}, timeout=aiohttp.ClientTimeout(total=40)) as r:
            if r.status != 200:
                raise aiohttp.ClientResponseError(r.request_info, (), status=r.status, message=(await r.text()).strip())
            return await r.json(content_type=None)

    async def cmd(self, tv: str, do: str, arg: str = "") -> None:
        async with self.session.get(f"{self.url}/v1/ha/cmd", params={"key": self.key, "tv": tv, "do": do, "arg": arg}, timeout=aiohttp.ClientTimeout(total=10)) as r:
            if r.status != 200:
                _LOG.warning("commande %s refusée : %s", do, (await r.text()).strip())

    async def browse(self, tv: str, what: str, q: str = "") -> list[dict]:
        async with self.session.get(f"{self.url}/v1/ha/browse", params={"key": self.key, "tv": tv, "what": what, "q": q}, timeout=aiohttp.ClientTimeout(total=30)) as r:
            if r.status != 200:
                raise ValueError((await r.text()).strip())
            return (await r.json(content_type=None)).get("items", [])

    @callback
    def publish(self) -> None:
        for f in list(self.listeners):
            f()

    async def loop(self) -> None:
        v = 0
        while True:
            try:
                d = await self.fetch(v)
                v = d.get("v", 0)
                self.tvs = {t["id"]: t for t in d.get("tvs", [])}
                self.ok = True
                self.publish()
            except asyncio.CancelledError:
                raise
            except Exception as e:  # serveur redémarré, réseau…
                if self.ok:
                    _LOG.warning("Ultimate Agent Tube injoignable : %s", e)
                self.ok, v = False, 0
                self.publish()
                await asyncio.sleep(5)


async def async_setup_entry(hass: HomeAssistant, entry: ConfigEntry) -> bool:
    hub = Hub(hass, entry.data[CONF_HOST], entry.data[CONF_API_KEY])
    d = await hub.fetch(0)
    hub.tvs = {t["id"]: t for t in d.get("tvs", [])}
    hub.ok = True
    hass.data.setdefault(DOMAIN, {})[entry.entry_id] = hub
    await hass.config_entries.async_forward_entry_setups(entry, PLATFORMS)
    hub.task = entry.async_create_background_task(hass, hub.loop(), "ultimate_smart_tube_poll")
    return True


async def async_unload_entry(hass: HomeAssistant, entry: ConfigEntry) -> bool:
    hub: Hub = hass.data[DOMAIN].pop(entry.entry_id)
    if hub.task:
        hub.task.cancel()
    return await hass.config_entries.async_unload_platforms(entry, PLATFORMS)
