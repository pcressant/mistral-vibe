"""Accessible mode reads the question's free-text row as the edit line, the caret following the typing."""

from __future__ import annotations

from e2e.app_server.events import (
    ask_user_question,
    ask_user_question_added,
    turn_started,
    user_msg,
)
from e2e.app_server.scenario import Timeline

env = {"VIBE_ACCESSIBLE": "1", "VIBE_TYPING_GRACE_PERIOD_MS": "0"}
handshake = {"callback/result": {"accepted": True}}
# The edit line holds the typed answer alone, never mixed with the option prefix.
screen_contains = ("SQLite",)
screen_excludes = ("Selected: 3.", "3. SQLite")
# The terminal cursor sits right after the typed answer, where Orca follows it.
screen_cursor = (12, 6)

_DOWN = "\x1b[B"

_QUESTIONS = [
    {
        "question": "Which database should we use for this project?",
        "options": [
            {"label": "PostgreSQL", "description": "Relational database"},
            {"label": "MongoDB", "description": "Document database"},
        ],
    }
]

timeline: Timeline = [
    "which db\r",
    turn_started(),
    user_msg("which db"),
    ask_user_question_added(_QUESTIONS),
    ask_user_question(_QUESTIONS),
    {"release": 5},
    # Two downs park the cursor on the free-text row, which then takes keys.
    _DOWN,
    _DOWN,
    "SQLite",
]
