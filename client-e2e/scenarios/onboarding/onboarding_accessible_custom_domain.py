"""Accessible mode says which custom-domain field is edited, with its example, as Tab moves between them."""

from __future__ import annotations

from e2e.app_server.scenario import Timeline, take_snapshot

client_args = ("--setup",)
env = {"VIBE_ACCESSIBLE": "1"}
request_methods = {"setup/status"}

timeline: Timeline = [
    "\r",  # welcome -> theme
    "\r",  # theme -> auth method
    "\r",  # Launch browser -> sign-in target
    "\x1b[B\r",  # Other -> custom domain
    "my.example",
    "\t",  # the API base field
    take_snapshot(),
]
