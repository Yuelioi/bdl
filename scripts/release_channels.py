"""BDL stable download routes shared by verification and the workstation publisher."""

GITHUB = "https://github.com/"
MIRRORS = {"GH-Proxy": "https://gh-proxy.com/"}
CHANNELS = {"GitHub": GITHUB, **{name: base + GITHUB for name, base in MIRRORS.items()}}


def public_sources(official):
    if not official.startswith(GITHUB + "Yuelioi/bdl/releases/download/"):
        raise ValueError("Expected an official BDL release asset")
    return {("github", official)} | {("external_link", base + official) for base in MIRRORS.values()}
