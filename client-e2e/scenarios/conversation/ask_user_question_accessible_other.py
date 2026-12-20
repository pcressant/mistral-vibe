"""Accessible mode edits the free-text answer on a dedicated line below the choices."""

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
# The first typed character opens the answer line below the choices; the selected
# option is announced once as the caret leaves it, then the line holds the answer alone.
screen_contains = ("Selected: 3.", "SQLite")
screen_excludes = ("3. SQLite",)
# The terminal cursor sits right after the typed answer, where Orca follows it.
screen_cursor = (13, 6)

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
    # Two downs park the cursor on the free-text row; typing opens the answer line.
    _DOWN,
    _DOWN,
    "SQLite",
]
