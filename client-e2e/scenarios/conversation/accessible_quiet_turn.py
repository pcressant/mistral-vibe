"""Accessible mode never writes the spinner line of a running turn, however long it lasts."""

from __future__ import annotations

from e2e.app_server.events import bash_completed, bash_started, turn_started, user_msg
from e2e.app_server.scenario import Timeline, advance

env = {"VIBE_ACCESSIBLE": "1"}
screen_contains = ("You: run the tests", "Tool: ", "Tool done: ")
screen_excludes = ("Generating", "Running command", "to interrupt")

timeline: Timeline = [
    "run the tests\r",
    turn_started(),
    user_msg("run the tests"),
    bash_started("make test", "bash-1"),
    bash_completed("bash-1", "make test", "ok"),
    {"release": 3},
    # Past the pause a changed status waits for, then past the old 30 s repeat.
    advance(11_000),
    {"release": 1},
    advance(31_000),
    {"release": 1},
    advance(31_000),
]
