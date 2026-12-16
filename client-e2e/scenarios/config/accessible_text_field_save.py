"""Accessible mode: a `/config` text field retyped blind is saved by Enter."""

from __future__ import annotations

from e2e.app_server.scenario import Timeline

env = {"VIBE_ACCESSIBLE": "1"}
request_methods = {"config/write"}

timeline: Timeline = [
    "/config\r",
    "/default_agent",
    "\r",
    "\x15",
    "smart-approve",
    "\r",
]
