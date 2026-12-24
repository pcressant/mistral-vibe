"""Accessible mode says a turn retrying after a failure, and nothing else of its spinner line."""

from __future__ import annotations

import json

from e2e.app_server.config import FIXTURE_PATH
from e2e.app_server.events import SESSION_ID, TURN_ID, turn_started, user_msg
from e2e.app_server.scenario import AppServerEvent, Timeline, advance

env = {"VIBE_ACCESSIBLE": "1"}
screen_contains = ("Status: Retrying…",)
screen_excludes = ("Generating",)


def _retrying() -> AppServerEvent:
    state = json.loads(FIXTURE_PATH.read_text())["handshake"]["session/start"]["state"]
    state["history"] = None
    state["retrying"] = {
        "turnId": TURN_ID,
        "category": "rate_limited",
        "detail": "Rate limited",
    }
    return {
        "method": "session/snapshot",
        "params": {"sessionId": SESSION_ID, "state": state},
    }


timeline: Timeline = [
    "retry me\r",
    turn_started(),
    user_msg("retry me"),
    _retrying(),
    {"release": 3},
    # A status waits 10 s after the last one, here `Initializing`.
    advance(11_000),
    {"release": 1},
]
