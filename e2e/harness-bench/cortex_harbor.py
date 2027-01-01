"""Harbor installed-agent adapters for the harness benchmark (change `harness-bench`, R13.1).

    CortexDesktop  Cortex's code agent: the app binary run headless in the task's container,
                   `cortex -p --code <task folder> --unattended-container`, from the bundle that
                   `bundle.sh` makes (the binary with its own libraries and loader).
    MeteredOppi    the leaderboard's top open harness, Pi + Oppi, from the Oppi repo's own Harbor
                   adapter, unchanged except that its endpoint carries the trial's meter tag.
    MeteredPi      plain Pi from the same lockfile, the same way.

Every harness talks to `meter.py` on the host, at <base-url>/t/<trial>/v1, so tokens are counted
by the same proxy for all of them, and the reasoning effort and spending cap are the same.

Written for Harbor 0.29 (`BaseInstalledAgent`: install / run / populate_context_post_run).
Run through `run.sh`, which sets the flags; by hand:

    PYTHONPATH=e2e/harness-bench harbor run -e podman -p <tasks> -i fix-git \
      --agent-import-path cortex_harbor:CortexDesktop -m openai/zai-glm-5-3-flash \
      --base-url http://host.containers.internal:18787/v1 --api-key-name METER_KEY \
      --api-format openai_chat_completions --ak bundle=$HOME/.cache/cortex-agents/harness-bench/bundle
"""

from __future__ import annotations

import json
import os
import shlex
import tomllib
import uuid
from pathlib import Path
from typing import Any, override

from pydantic import Field

from harbor.agents.agent_auth_resolution import ModelConnectionSpec, ProviderAccess
from harbor.agents.capabilities import AgentCapabilities
from harbor.agents.installed.base import BaseInstalledAgent, with_prompt_template
from harbor.agents.options import InstalledAgentOptions
from harbor.environments.base import BaseEnvironment
from harbor.models.agent.context import AgentContext
from harbor.models.model_api_format import ModelApiFormat

REMOTE = "/installed-agent/cortex"
DEFAULT_BUNDLE = Path.home() / ".cache/cortex-agents/harness-bench/bundle"


APP_ID = "io.github.morgadoo.cortex-desktop"


def tagged(base_url: str, tag: str, token: str = "") -> str:
    """`http://h:p/v1` -> `http://h:p/t/<tag>/v1`, the meter's per-trial address, with this run's
    `token` in it (`<tag>~<token>`) for a harness that sends no key over plain HTTP."""
    tag = f"{tag}~{token}" if token else tag
    base = base_url.rstrip("/")
    root = base[: -len("/v1")] if base.endswith("/v1") else base
    return f"{root}/t/{tag}/v1"


class CortexOptions(InstalledAgentOptions):
    bundle: str = Field(default=str(DEFAULT_BUNDLE), description="Folder bundle.sh made.")
    max_turns: int = Field(default=200, description="Model calls before the answer.")
    prices: str = Field(default="0.15,0.03,0.50", description="USD per 1M in,cached,out.")
    without: str = Field(
        default="", description="Supports left out, to measure one: plain-view,done-check,test-gate,fold."
    )
    fold_at: str = Field(
        default="", description="Percent of the context at which the run is told it can fold its steps."
    )
    review: str = Field(
        default="", description="Any value: the changes are read against the task before the end."
    )
    time_limit: str = Field(
        default="",
        description="The run's time: seconds, or `task` for the task's own agent time limit.",
    )


class CortexDesktop(BaseInstalledAgent):
    """Cortex Desktop's code agent, headless in the task's own container."""

    capabilities = AgentCapabilities(base_url=True)
    MODEL_CONNECTION = ModelConnectionSpec(
        agent_provider_access=ProviderAccess(
            api_key_candidate_names=["OPENAI_API_KEY"],
            base_url_candidate_names=["OPENAI_BASE_URL"],
        ),
        supported_api_formats=[ModelApiFormat.OPENAI_CHAT_COMPLETIONS],
        api_key_destination_names={"default": "OPENAI_API_KEY"},
        base_url_destination_names={"default": "OPENAI_BASE_URL"},
    )
    options_model = CortexOptions
    options: CortexOptions

    @staticmethod
    @override
    def name() -> str:
        # Harbor already has an unrelated `cortex-code`.
        return "cortex-desktop"

    @override
    def get_version_command(self) -> str | None:
        return f"cat {REMOTE}/VERSION 2>/dev/null || echo dev"

    @override
    async def install(self, environment: BaseEnvironment) -> None:
        await environment.upload_dir(Path(self.options.bundle), REMOTE)
        await self.exec_as_root(environment, command=f"chmod -R a+rX {REMOTE}")

    def trial(self) -> str:
        # logs_dir is <jobs>/<job>/<trial>/agent on the host.
        return Path(self.logs_dir).parent.name or uuid.uuid4().hex[:12]

    def time_limit(self) -> int | None:
        """The seconds the run is told it has: the option's number, or with `task` what Harbor
        will allow this trial (the task's `[agent] timeout_sec` times the trial's multipliers),
        less a minute for starting and for writing the report."""
        wanted = self.options.time_limit
        if not wanted:
            return None
        if wanted != "task":
            return int(wanted)
        try:
            trial = json.loads((Path(self.logs_dir).parent / "config.json").read_text())
            task = tomllib.loads((Path(trial["task"]["path"]) / "task.toml").read_text())
            seconds = float(task["agent"]["timeout_sec"])
            agent = trial.get("agent") or {}
            if agent.get("override_timeout_sec"):
                seconds = float(agent["override_timeout_sec"])
            if agent.get("max_timeout_sec"):
                seconds = min(seconds, float(agent["max_timeout_sec"]))
            multiplier = trial.get("agent_timeout_multiplier") or trial.get("timeout_multiplier") or 1.0
            return max(60, int(seconds * float(multiplier)) - 60)
        except (OSError, KeyError, ValueError, TypeError):
            return None

    @override
    @with_prompt_template
    async def run(
        self, instruction: str, environment: BaseEnvironment, context: AgentContext
    ) -> None:
        access = self.model_connection
        env = dict(access.env)
        _, model_id = self._parse_model_name(self.model_name or "")
        base = env.pop("OPENAI_BASE_URL", None) or access.execution_base_url or ""
        key = env.pop("OPENAI_API_KEY", None) or "placeholder"
        # Cortex reaches an OpenAI-compatible server by Chat Completions through its
        # `llamacpp` provider; the gateway's Responses API mishandles this model's reasoning. The
        # address is in its settings: it takes none from the environment.
        server = {"enabled": True, "baseUrl": tagged(base, self.trial(), key), "customModels": [model_id]}
        env.update(
            {
                "CORTEX_PROVIDERS": json.dumps({"providers": {"llamacpp": server}}),
                "XDG_CONFIG_HOME": "/tmp/cortex-config",
                "CORTEX_TASK": instruction,
            }
        )
        logs = self.environment_logs_dir
        limit = self.time_limit()
        command = (
            f'mkdir -p {logs} "$XDG_CONFIG_HOME/{APP_ID}/chat" && printf "%s" "$CORTEX_TASK" > /tmp/cortex-task.md && '
            f"""printf '{{"formatVersion":1,"formats":{{}}}}' > "$XDG_CONFIG_HOME/{APP_ID}/data-format.json" && """
            f'printf "%s" "$CORTEX_PROVIDERS" > "$XDG_CONFIG_HOME/{APP_ID}/chat/providers.json" && '
            f'{REMOTE}/cortex -p --code "$(pwd)" --task-file /tmp/cortex-task.md '
            f"--unattended-container --model {shlex.quote('llamacpp/' + model_id)} "
            f"--max-turns {self.options.max_turns} --prices {shlex.quote(self.options.prices)} "
            + (f"--without {shlex.quote(self.options.without)} " if self.options.without else "")
            + (f"--time-limit {limit} " if limit else "")
            + (f"--fold-at {int(self.options.fold_at)} " if self.options.fold_at else "")
            + ("--review " if self.options.review else "")
            +
            f"--output-dir {logs} > {logs}/answer.txt 2> {logs}/stderr.txt; "
            "echo exit=$? >> " + f"{logs}/stderr.txt"
        )
        await self.exec_as_agent(environment, command=command, env=env)

    @override
    def populate_context_post_run(self, context: AgentContext) -> None:
        report = Path(self.logs_dir) / "report.json"
        if not report.exists():
            return
        r = json.loads(report.read_text())
        context.n_input_tokens = r.get("input_tokens")
        context.n_cache_tokens = r.get("cached_tokens")
        context.n_output_tokens = r.get("output_tokens")
        context.cost_usd = r.get("priced_cost")
        context.metadata = {
            k: r.get(k)
            for k in (
                "ending",
                "message",
                "model_calls",
                "tool_calls",
                "failed_tool_calls",
                "stuck_nudges",
                "stuck_stopped",
                "seconds",
            )
        }


def _metered(cls: Any) -> Any:
    """A Pi-based adapter whose custom endpoint carries the trial's meter tag."""

    class Metered(cls):  # type: ignore[misc, valid-type]
        def _build_custom_models_json(self, access: Any, model_id: str) -> Any:
            models = super()._build_custom_models_json(access, model_id)
            tag = Path(self.logs_dir).parent.name
            for provider in (models or {}).get("providers", {}).values():
                if provider.get("baseUrl"):
                    provider["baseUrl"] = tagged(provider["baseUrl"], tag)
            return models

    Metered.__name__ = f"Metered{cls.__name__}"
    return Metered


if os.environ.get("HB_REFERENCE", "1") == "1":
    try:  # the Oppi clone is on PYTHONPATH only for reference runs
        from oppi_harbor.agent import Oppi, PiLocked

        MeteredOppi = _metered(Oppi)
        MeteredPi = _metered(PiLocked)
    except ImportError:
        pass
