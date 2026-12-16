"""Accessible mode reads a `/config` text field as the edit line: the search, the editor, then the retyped draft."""

from __future__ import annotations

from e2e.app_server.scenario import Timeline

env = {"VIBE_ACCESSIBLE": "1"}
screen_contains = (
    "/ default_agent",
    "Default agent\nAgent profile to use when no",
    "Defaults | accept-edits\nsmart-approve",
)
screen_rows = {39: "smart-approve"}

timeline: Timeline = [
    "/config\r",
    "/default_agent",  # the search row is read as it changes
    "\r",  # the editor opens and is read from its top
    "\x15",  # Ctrl+U empties the draft
    "smart-approve",
]
