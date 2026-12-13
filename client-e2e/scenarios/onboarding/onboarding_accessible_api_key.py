"""Accessible mode reads the `--setup` wizard as text: welcome, theme, auth choice and the masked key field."""

from __future__ import annotations

from e2e.app_server.scenario import Timeline, take_snapshot

client_args = ("--setup",)
env = {"VIBE_ACCESSIBLE": "1"}
request_methods = {"setup/status"}

timeline: Timeline = [
    "\r",  # welcome -> theme
    "\x1b[B",  # the next theme
    "\r",  # theme -> auth method
    "\x1b[B",  # Use an API key
    "\r",  # -> API key screen
    "abc",  # the field says the masked value
    "\x1b[D",  # the cursor moves inside it
    take_snapshot(),
]
