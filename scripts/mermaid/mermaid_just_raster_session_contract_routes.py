from __future__ import annotations

from dataclasses import dataclass


@dataclass(frozen=True)
class RasterProducerRoute:
    recipe: str
    producer: str
    command_prefix: tuple[str, ...]
    config_env: str
    sha_env: str
    config_flag: str
    sha_flag: str
    required_arguments: tuple[tuple[str, str], ...]


CONFIG_ENV = "MERMAID_RASTER_SESSION_CONFIG"
SHA_ENV = "MERMAID_RASTER_SESSION_CONFIG_SHA"
CONFIG_FLAG = "--raster-session-config"
SHA_FLAG = "--raster-session-config-sha"
SHA = "0123456789abcdef" * 4

STRICT_REFERENCE_ROUTE = RasterProducerRoute(
    "mermaid-reference-strict",
    "scripts/mermaid/produce_raster_process_evidence.py",
    ("python3",),
    CONFIG_ENV,
    SHA_ENV,
    "--config",
    "--config-sha256",
    (("--role", "official"),),
)
ROUTES = (
    STRICT_REFERENCE_ROUTE,
    *(
        RasterProducerRoute(
            recipe,
            "scripts/mermaid/rasterize-svg-dir.ts",
            ("bun", "run"),
            CONFIG_ENV,
            SHA_ENV,
            CONFIG_FLAG,
            SHA_FLAG,
            (
                ("--reference-mode", "strictVendorOriginal"),
                ("--reference-scope", "formal"),
            ),
        )
        for recipe in (
            "mermaid-compare",
            "mermaid-compare-prebuilt",
            "mermaid-capture-prebuilt",
        )
    ),
)

COMPARISON_ROUTES = tuple(
    RasterProducerRoute(
        recipe,
        "scripts/mermaid/reference-compare.ts",
        ("bun", "run"),
        "MERMAID_RASTER_BINDING_CONFIG",
        "MERMAID_RASTER_BINDING_CONFIG_SHA",
        "--raster-binding-config",
        "--raster-binding-config-sha",
        (
            ("--reference-mode", "strictVendorOriginal"),
            ("--reference-scope", "formal"),
        ),
    )
    for recipe in ("mermaid-compare", "mermaid-compare-prebuilt", "mermaid-score-strict")
)
