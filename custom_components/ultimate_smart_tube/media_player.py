from __future__ import annotations

import time

from homeassistant.components.media_player import MediaPlayerEntity, MediaPlayerEntityFeature as F, MediaPlayerState, MediaType
from homeassistant.config_entries import ConfigEntry
from homeassistant.core import HomeAssistant, callback
from homeassistant.helpers.device_registry import DeviceInfo
from homeassistant.helpers.entity_platform import AddEntitiesCallback
from homeassistant.util import dt as dt_util

from .const import DOMAIN

STATES = {"playing": MediaPlayerState.PLAYING, "paused": MediaPlayerState.PAUSED, "buffering": MediaPlayerState.BUFFERING, "idle": MediaPlayerState.IDLE, "off": MediaPlayerState.OFF}


async def async_setup_entry(hass: HomeAssistant, entry: ConfigEntry, add: AddEntitiesCallback) -> None:
    hub = hass.data[DOMAIN][entry.entry_id]
    known: set[str] = set()

    @callback
    def new_tvs() -> None:
        fresh = [Tv(hub, i) for i in hub.tvs if i not in known]
        known.update(t.tv for t in fresh)
        if fresh:
            add(fresh)

    new_tvs()
    hub.listeners.append(new_tvs)
    entry.async_on_unload(lambda: hub.listeners.remove(new_tvs))


class Tv(MediaPlayerEntity):
    _attr_has_entity_name = True
    _attr_name = None
    _attr_should_poll = False
    _attr_media_content_type = MediaType.VIDEO
    _attr_supported_features = F.PLAY | F.PAUSE | F.STOP | F.NEXT_TRACK | F.PREVIOUS_TRACK | F.SEEK | F.VOLUME_SET | F.VOLUME_STEP | F.PLAY_MEDIA

    def __init__(self, hub, tv: str) -> None:
        self.hub, self.tv = hub, tv
        d = hub.tvs[tv]
        self._attr_unique_id = f"ust_{tv}"
        self._attr_device_info = DeviceInfo(identifiers={(DOMAIN, tv)}, name=d.get("name") or "TV", manufacturer="Ultimate Smart Tube", model="Android TV")
        self._sig = None

    async def async_added_to_hass(self) -> None:
        self.hub.listeners.append(self._changed)

    async def async_will_remove_from_hass(self) -> None:
        self.hub.listeners.remove(self._changed)

    @callback
    def _changed(self) -> None:
        self.async_write_ha_state()

    @property
    def d(self) -> dict:
        return self.hub.tvs.get(self.tv, {})

    @property
    def available(self) -> bool:
        return self.hub.ok and self.tv in self.hub.tvs

    @property
    def state(self):
        return STATES.get(self.d.get("state"), MediaPlayerState.IDLE)

    @property
    def media_content_id(self):
        return self.d.get("video") or None

    @property
    def media_title(self):
        return self.d.get("title") or self.d.get("video") or None

    @property
    def media_image_url(self):
        v = self.d.get("video")
        return f"https://i.ytimg.com/vi/{v}/hqdefault.jpg" if v else None

    @property
    def media_image_remotely_accessible(self) -> bool:
        return True

    @property
    def media_duration(self):
        return self.d.get("duration") or None

    @property
    def media_position(self):
        return self.d.get("position") if self.d.get("video") else None

    @property
    def media_position_updated_at(self):
        # même instant tant que la position suit son cours : Home Assistant l'avance lui-même
        sig = (self.d.get("video"), self.d.get("position"), self.d.get("state"))
        if sig != self._sig:
            self._sig, self._at = sig, dt_util.utcnow()
        return self._at

    @property
    def volume_level(self):
        v = self.d.get("volume")
        return v / 100 if isinstance(v, (int, float)) else None

    @property
    def extra_state_attributes(self):
        return {"account": self.d.get("account"), "subtitles": self.d.get("cc") or None}

    async def async_media_play(self) -> None:
        await self.hub.cmd(self.tv, "play")

    async def async_media_pause(self) -> None:
        await self.hub.cmd(self.tv, "pause")

    async def async_media_stop(self) -> None:
        await self.hub.cmd(self.tv, "stop")

    async def async_media_next_track(self) -> None:
        await self.hub.cmd(self.tv, "next")

    async def async_media_previous_track(self) -> None:
        await self.hub.cmd(self.tv, "prev")

    async def async_media_seek(self, position: float) -> None:
        await self.hub.cmd(self.tv, "seek", f"{position:.1f}")

    async def async_set_volume_level(self, volume: float) -> None:
        await self.hub.cmd(self.tv, "vol", str(round(volume * 100)))

    async def async_play_media(self, media_type, media_id: str, **kw) -> None:
        # identifiant YouTube ou lien (youtu.be/…, watch?v=…)
        import re
        m = re.search(r"(?:v=|youtu\.be/|shorts/|^)([A-Za-z0-9_-]{11})(?:$|[&?#/])", media_id.strip() + "#")
        if m:
            await self.hub.cmd(self.tv, "open", m.group(1))
