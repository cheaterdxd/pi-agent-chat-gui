# Security policy

PI GUI is an alpha control surface for a separately installed agent. It is not an operating-system sandbox, and its read-only test mode is not a security boundary. Review PI's tool permissions and project resources before connecting to data you do not trust.

## Reporting a vulnerability

Please do not publish credentials, private prompts, PI session files, GUI workspace files, or an exploitable vulnerability in a public issue. If private vulnerability reporting is enabled for this repository, use **Security → Report a vulnerability**. Otherwise, contact the repository maintainer through a private channel before disclosure.

Include the affected version or commit, the operating system, a concise impact description, and a minimal reproduction that uses synthetic data. Redact authentication tokens, provider responses, file paths, session IDs, and personal information. Do not attach real workspace or PI transcript files.

## Data handling

GUI drafts and backups are plaintext. PI retains ownership of its authentication, configuration, and conversation files. Import adds references; deleting a GUI reference does not delete PI files. See the [README's data and safety notes](README.md#data-ownership-and-safety).
