# AGENTS.md

Guidance for contributors and coding agents working on ProxyJail.

## Commit messages

Use the format:

```text
<type>(<scope>): <description>
```

- Keep the description lowercase, concise, and imperative; no trailing period.
- Use one of these types:
  - `add` — new feature, file, or document
  - `update` — change or improve existing behavior/content
  - `fix` — bug fix
  - `chore` — maintenance, formatting, tooling, or configuration
- Use a short lowercase scope naming the affected area or crate, such as
  `cli`, `runtime`, `core`, `ebpf`, `readme`, `docs`, `ci`, `release`,
  `build`, `license`, or `workspace`.
- Keep the subject line self-contained; add a body only when extra context is
  needed.

Examples:

- `update(runtime): use ephemeral port instead of hardcoded 10000`
- `fix(readme): mermaid syntax error`
- `add(ci): add CI workflow and dependabot`
- `chore(workspace): format code and fix clippy warnings`
