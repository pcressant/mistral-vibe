"""Accessible mode follows the selection inside the `/config` editor, not the settings list under it."""

from __future__ import annotations

from e2e.app_server.scenario import Timeline

env = {"VIBE_ACCESSIBLE": "1"}
screen_contains = (
    "Copy on select\nValue ↑↓/jk choose",
    "Defaults On in effect\nSelected: Off",
)
screen_rows = {36: "Selected: Off"}

timeline: Timeline = [
    "/config\r",
    "/autocopy",
    "\r",  # the boolean's choices, read from the editor's top
    "\x1b[B",
]
