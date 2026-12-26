# Security Policy

## Supported Versions

Only the latest release on `main` receives security fixes.

| Version | Supported |
| --- | --- |
| `0.1.x` | Yes |

## Reporting a Vulnerability

Because Cenrust can launch executables, execute shell commands (`> <cmd>`), elevate processes via UAC (`runas`), and inspect/terminate local TCP listener PIDs, please report security issues **privately** rather than opening a public issue.

1. Go to the repository's **Security** tab on GitHub and click **Report a vulnerability** (GitHub Private Vulnerability Reporting):
   https://github.com/Dsp023/cenrust/security/advisories/new
2. Include:
   - Affected Cenrust version / commit hash
   - Windows version and build
   - Minimal steps to reproduce and potential impact

Please avoid publicly disclosing unpatched vulnerabilities until a fix has been released.

## Security Notes

- Cenrust does **not** include telemetry or send search queries over the network unless you explicitly invoke web search (`? <query>` or a custom `!bang`).
- Elevation (`Run as Administrator`, `Restart as Administrator`, `Open Terminal (Admin)`) always goes through standard Windows UAC prompts (`ShellExecuteW` with `"runas"`).
- Configuration is stored locally under `%APPDATA%\cenrust\`.
