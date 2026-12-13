"""Accessible mode reads the wizard a plain launch opens without a key, then the session it starts."""

from __future__ import annotations

from e2e.app_server.scenario import Timeline, take_snapshot

env = {"VIBE_ACCESSIBLE": "1"}
handshake = {
    "session/start": {
        "error": {
            "code": "unauthorized",
            "message": "Authentication is required for provider: mistral",
            "data": {"provider": "mistral", "env_key": "MISTRAL_API_KEY"},
        }
    }
}
request_methods = {
    "session/start",
    "setup/status",
    "setup/store-credential",
    "setup/submit-choices",
}

timeline: Timeline = [
    "\r",  # welcome -> theme
    "\r",  # theme -> auth method
    "\x1b[B\r",  # Use an API key
    "test-key-123",
    "\r",  # submit: the retried handshake reaches Ready and the prompt
    take_snapshot(),
]
