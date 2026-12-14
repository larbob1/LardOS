# Public-safe repository policy

Owner decision, 2026-12-14: build LardOS for personal use first, but maintain source and documentation suitable for future publication. No special publish mode; repository visibility stays under owner control.

- Commit only intentional source, documentation, synthetic fixtures, examples, and distributable assets. Use placeholders and configurable paths; no personal account details, private repository contents, machine-specific paths, real conversations, approval records, logs, or screenshots containing private information.
- Keep tokens, passwords, API keys, browser profiles/cookies, local databases, models and private project checkouts outside the tracked repository. Use credential storage with access controls. Never send secrets to cloud workers. Owner authorizes automatic sharing of only task-relevant active-project code with permitted providers when needed; screen out secrets, personal data, and unrelated project content; respect applicable provider terms and project confidentiality obligations. Provide sanitized configuration examples, never real credentials.
- Establish ignore rules and an allowlist for generated artifacts; enforce secret and sensitive-data scanning before commits and in eligible free CI. An ignore file does not protect already tracked data.
- Review dependencies, model and asset redistribution rights, license notices and applicable provider terms before redistribution. The license choice remains open.
- Review all branches, tags, Git history, release assets, issues and CI artifacts before any public visibility change; redact sensitive examples and rotate any exposed credentials. Do not rewrite history or change visibility without explicit approval.
- Security controls are enforced by the application, not prompts alone. Public source must not disclose live credentials, private workspace contents, or enable unauthorized provider access. Any release remains separately owner-approved.
- No automated publishing or automatic repository visibility changes. No claim of a completed public-release audit until the full review is actually performed.
