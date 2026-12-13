@AGENTS.md

# Claude Code

Only what is specific to Claude Code or Claude models goes here; everything
else belongs in AGENTS.md.

- **Searches that need many files read** (how do the screens do Y) go to the
  read-only `Explore` subagent on Sonnet (`model: "sonnet"`), not a
  `general-purpose` one, so its file dumps stay out of your context. A search
  that a few `rg` calls answer (where is X used), do yourself.
- **`/verify` is Verso's simulator and Kindle skill.** Claude Code's step of
  running `/verify` before every commit doesn't apply here: use it only for
  what AGENTS.md's Tests section sends to the simulator or the device. Other
  commits need only the checks AGENTS.md lists.
