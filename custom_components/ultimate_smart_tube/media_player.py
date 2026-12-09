from __future__ import annotations

import re
from datetime import datetime, timezone

from homeassistant.components.media_player import (
    BrowseMedia,
    MediaClass,
    MediaPlayerEnqueue,
    MediaPlayerEntity,
    MediaPlayerEntityFeature as F,
    MediaPlayerState,
    MediaType,
    RepeatMode,
    SearchMedia,
    SearchMediaQuery,
)
from homeassistant.config_entries import ConfigEntry
from homeassistant.core import HomeAssistant, callback
from homeassistant.exceptions import HomeAssistantError
from homeassistant.helpers.device_registry import DeviceInfo
from homeassistant.helpers.entity_platform import AddEntitiesCallback
from homeassistant.util import dt as dt_util

from .const import DOMAIN

STATES = {"playing": MediaPlayerState.PLAYING, "paused": MediaPlayerState.PAUSED, "buffering": MediaPlayerState.BUFFERING, "idle": MediaPlayerState.IDLE, "off": MediaPlayerState.OFF}
LISTS = {"home": "Accueil", "subs": "Abonnements"}
ID = re.compile(r"(?:v=|youtu\.be/|shorts/|live/|^)([A-Za-z0-9_-]{11})(?:$|[&?#/])")


def thumb(v: str) -> str:
    return f"https://i.ytimg.com/vi/{v}/hqdefault.jpg"


def video_node(x: dict) -> BrowseMedia:
    t = x.get("title") or x["id"]
    if x.get("channel"):
        t = f"{t} · {x['channel']}"
    return BrowseMedia(media_class=MediaClass.VIDEO, media_content_id=x["id"], media_content_type=MediaType.VIDEO, title=t, can_play=True, can_expand=False, thumbnail=thumb(x["id"]))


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
    _attr_app_name = "YouTube"
    _attr_supported_features = (
        F.PLAY | F.PAUSE | F.STOP | F.NEXT_TRACK | F.PREVIOUS_TRACK | F.SEEK | F.VOLUME_SET | F.VOLUME_STEP | F.VOLUME_MUTE
        | F.PLAY_MEDIA | F.MEDIA_ENQUEUE | F.REPEAT_SET | F.BROWSE_MEDIA | F.SEARCH_MEDIA
    )

    def __init__(self, hub, tv: str) -> None:
        self.hub, self.tv = hub, tv
        d = hub.tvs[tv]
        self._attr_unique_id = f"ust_{tv}"
        self._attr_device_info = DeviceInfo(identifiers={(DOMAIN, tv)}, name=d.get("name") or "TV", manufacturer="Ultimate Smart Tube", model="Android TV")
        self._sig = None
        self._at = None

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
    def i(self) -> dict:
        return self.d.get("info") or {}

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
        return self.i.get("title") or self.d.get("video") or None

    @property
    def media_artist(self):
        return self.i.get("channel")

    @property
    def media_channel(self):
        return self.i.get("channel")

    @property
    def media_image_url(self):
        v = self.d.get("video")
        return thumb(v) if v else None

    @property
    def media_image_remotely_accessible(self) -> bool:
        return True

    @property
    def media_duration(self):
        return (self.d.get("duration") or None) if not self.i.get("live") else None

    @property
    def media_position(self):
        return self.d.get("position") if self.d.get("video") and not self.i.get("live") else None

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
    def is_volume_muted(self):
        return bool(self.d.get("muted"))

    @property
    def repeat(self):
        return RepeatMode.ONE if self.d.get("loop") else RepeatMode.OFF

    @property
    def extra_state_attributes(self):
        i, v = self.i, self.d.get("video")
        pub = i.get("published")
        return {
            "account": self.d.get("account"),
            "video_id": v or None,
            "url": f"https://youtu.be/{v}" if v else None,
            "channel_handle": i.get("channel_handle") or None,
            "channel_url": f"https://www.youtube.com/channel/{i['channel_id']}" if i.get("channel_id") else None,
            "subscribers": i.get("subscribers"),
            "published": datetime.fromtimestamp(pub, timezone.utc).date().isoformat() if isinstance(pub, int) and pub > 0 else None,
            "views": i.get("views"),
            "likes": i.get("likes"),
            "comments": i.get("comments"),
            "live": i.get("live"),
            "quality": f"{self.d['quality']}p" if self.d.get("quality") else None,
            "subtitles": self.d.get("cc") or None,
        }

    async def _cmd(self, do: str, arg: str = "") -> None:
        await self.hub.cmd(self.tv, do, arg)

    async def async_media_play(self) -> None:
        await self._cmd("play")

    async def async_media_pause(self) -> None:
        await self._cmd("pause")

    async def async_media_stop(self) -> None:
        await self._cmd("stop")

    async def async_media_next_track(self) -> None:
        await self._cmd("next")

    async def async_media_previous_track(self) -> None:
        await self._cmd("prev")

    async def async_media_seek(self, position: float) -> None:
        await self._cmd("seek", f"{position:.1f}")

    async def async_set_volume_level(self, volume: float) -> None:
        await self._cmd("vol", str(round(volume * 100)))

    async def async_volume_up(self) -> None:
        await self._cmd("vol", str(min(100, (self.d.get("volume") or 0) + 5)))

    async def async_volume_down(self) -> None:
        await self._cmd("vol", str(max(0, (self.d.get("volume") or 0) - 5)))

    async def async_mute_volume(self, mute: bool) -> None:
        await self._cmd("mute", "1" if mute else "0")

    async def async_set_repeat(self, repeat: RepeatMode) -> None:
        await self._cmd("loop", "0" if repeat == RepeatMode.OFF else "1")

    async def async_play_media(self, media_type, media_id: str, enqueue: MediaPlayerEnqueue | None = None, **kw) -> None:
        # identifiant YouTube ou lien (youtu.be/…, watch?v=…, shorts/…)
        m = ID.search(media_id.strip() + "#")
        if not m:
            raise HomeAssistantError(f"vidéo YouTube introuvable dans « {media_id} »")
        v = m.group(1)
        if enqueue == MediaPlayerEnqueue.NEXT:
            await self._cmd("qnext", v)
        elif enqueue == MediaPlayerEnqueue.ADD:
            await self._cmd("qadd", v)
        else:
            await self._cmd("open", v)

    async def async_browse_media(self, media_content_type=None, media_content_id=None) -> BrowseMedia:
        if media_content_id in LISTS:
            items = await self.hub.browse(self.tv, media_content_id)
            return BrowseMedia(media_class=MediaClass.DIRECTORY, media_content_id=media_content_id, media_content_type="list", title=LISTS[media_content_id], can_play=False, can_expand=True, children=[video_node(x) for x in items], children_media_class=MediaClass.VIDEO)
        return BrowseMedia(
            media_class=MediaClass.DIRECTORY, media_content_id="", media_content_type="root", title="YouTube", can_play=False, can_expand=True,
            children=[BrowseMedia(media_class=MediaClass.DIRECTORY, media_content_id=k, media_content_type="list", title=t, can_play=False, can_expand=True) for k, t in LISTS.items()],
            children_media_class=MediaClass.DIRECTORY,
        )

    async def async_search_media(self, query: SearchMediaQuery) -> SearchMedia:
        items = await self.hub.browse(self.tv, "search", query.search_query)
        return SearchMedia(result=[video_node(x) for x in items])
