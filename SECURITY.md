# Security

## Reporting a vulnerability

Please don't open a public issue. Report it privately through
[GitHub's private vulnerability reporting](https://github.com/webbegg/orcflow-app/security/advisories/new),
with what you found, how to reproduce it, and what it lets an attacker do. You'll get a reply as
soon as possible, and credit in the fix if you want it.

## What matters most

Orcflow is pre-1.0 and only the latest `main` gets fixes. These are the boundaries we care
about most:

- **Plugins.** Each plugin runs in its own sandboxed JavaScript VM and reaches the app only
  through its frozen `ctx`. Plugins installed in `<config>/plugins` run only after the user
  approves their exact code, and again after it changes; built-in plugins and those passed
  with `--plugin-dir` are trusted. A plugin's time in its VM is capped. A way out of the sandbox, around approval, or
  past a plugin's permissions (such as `windows`) is a vulnerability.
- **Plugin folders.** Only script, manifest and locale files are read, never through a symlink.
- **Links.** `<id>://` links (`<id>-dev://` in debug builds) may open a window or run a command
  from the app's tray menu, and nothing else, since any web page can open one.
- **Devflow.** It starts a local `opencode serve` with a fresh random password each run, bound to
  `127.0.0.1`.
