"""Accessible mode reads the browser sign-in: the target choice, the progress and its completion."""

from __future__ import annotations

from e2e.app_server.scenario import Action, Timeline, take_snapshot

client_args = ("--setup",)
env = {"VIBE_ACCESSIBLE": "1"}
request_methods = {
    "setup/status",
    "setup/oidc-start",
    "setup/oidc-poll",
    "setup/oidc-cancel",
    "setup/store-credential",
    "setup/submit-choices",
}

_AUTHORIZATION_URL = "https://auth.mistral.ai/authorize?state=replay"
handshake = {
    "initialize": {"cliAuthMechanism": "oidc"},
    "setup/status": {"oidcEnabled": True, "allowMistralApiKeySetup": False},
    "setup/oidc-start": {"attemptId": "oidc-replay"},
    "setup/oidc-poll": {
        "status": "completed",
        "authorizationUrl": _AUTHORIZATION_URL,
        "cliAuthMechanism": "oidc",
    },
}
expected_actions = [Action("open_url", _AUTHORIZATION_URL)]

timeline: Timeline = [
    "\r",  # welcome -> theme
    "\r",  # theme -> auth method
    "\r",  # browser -> target
    "\x1b[B",  # Other
    "\x1b[A",  # back to Mistral AI
    "\r",  # Mistral AI -> sign-in complete
    take_snapshot(),
]
