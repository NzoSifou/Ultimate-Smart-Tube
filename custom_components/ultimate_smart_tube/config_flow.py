from __future__ import annotations

import aiohttp
import voluptuous as vol
from homeassistant import config_entries
from homeassistant.const import CONF_API_KEY, CONF_HOST
from homeassistant.helpers.aiohttp_client import async_get_clientsession

from .const import DOMAIN

SCHEMA = vol.Schema({vol.Required(CONF_HOST, default="http://192.168.1.124:47820"): str, vol.Required(CONF_API_KEY): str})


class Flow(config_entries.ConfigFlow, domain=DOMAIN):
    VERSION = 1

    async def async_step_user(self, user_input=None):
        errors = {}
        if user_input is not None:
            url = user_input[CONF_HOST].strip().rstrip("/")
            if not url.startswith("http"):
                url = "http://" + url
            try:
                s = async_get_clientsession(self.hass)
                async with s.get(f"{url}/v1/ha/tvs", params={"key": user_input[CONF_API_KEY].strip(), "v": "-1"}, timeout=aiohttp.ClientTimeout(total=10)) as r:
                    if r.status != 200:
                        errors["base"] = "invalid_auth"
            except Exception:
                errors["base"] = "cannot_connect"
            if not errors:
                await self.async_set_unique_id(url)
                self._abort_if_unique_id_configured()
                return self.async_create_entry(title="Ultimate Smart Tube", data={CONF_HOST: url, CONF_API_KEY: user_input[CONF_API_KEY].strip()})
        return self.async_show_form(step_id="user", data_schema=SCHEMA, errors=errors)
