# opencode fixtures

Recorded by `devflow_record_fixtures` (`apps/devflow/tests/record.rs`), run with
`cargo test -p orcflow-devflow --test record -- --ignored`. Each `<scenario>.jsonl` holds the
events of one scenario's session and its sub-sessions, one `{"type", "data"}` per line, as
the client's event reader passes them on; paths, ids and timestamps are scrubbed.

## Server

- opencode 2.4.3, model `claude-agent/sonnet`.
- The password variable 2.4.x reads: `OPENCODE_PASSWORD` (with both set, only its value is accepted).
- `OPENCODE_CONFIG_DIR` was an empty temp folder, so the user's global config did not apply.

## D19: what `claude-agent` sessions emitted

| scenario | events | tool | permission | form | sub-sessions | end |
| --- | --- | --- | --- | --- | --- | --- |
| tool | 26 | 4 | 0 | 0 | 0 | `session.execution.succeeded` |
| permission | 42 | 9 | 2 | 0 | 0 | `session.execution.succeeded` |
| form | 28 | 4 | 0 | 2 | 0 | `session.execution.succeeded` |
| subagent | 46 | 9 | 2 | 0 | 1 | `session.execution.succeeded` |
| interrupt | 16 | 0 | 0 | 0 | 0 | `session.execution.interrupted` |
| external-read | 26 | 4 | 0 | 0 | 0 | `session.execution.succeeded` |

## Each scenario

### tool

- Prompt: "Read README.md and tell me its first line."
- Answered: none
- Reply: "The first line of `README.md` is `# demo`. Read file <repo>/README.md, lines 1-1 1: # demo"
- Event kinds: `session.created` 1, `session.execution.started` 1, `session.execution.succeeded` 1, `session.inbox.delivered` 1, `session.inbox.enqueued` 1, `session.instructions.updated` 1, `session.model.selected` 1, `session.renamed` 1, `session.step.ended` 2, `session.step.first-token` 2, `session.step.started` 2, `session.step.streamed` 2, `session.text.delta` 1, `session.text.ended` 1, `session.text.started` 1, `session.tool.called` 1, `session.tool.input.ended` 1, `session.tool.input.started` 1, `session.tool.success` 1, `session.usage.updated` 3

### permission

- Prompt: "Append a line 'hello' to README.md."
- Answered: permission shell: Once
- Reply: "I added a blank line at the top of the file, and the user asked for a line to be appended, so there's a gap now. I'm not sure whether the original file had a trailing newline, which would explain the extra space. It's a small extra, but it's not exactly what was asked, and fixing it might be cheap. "
- Event kinds: `experimental.job.updated` 1, `permission.asked` 1, `permission.replied` 1, `session.created` 1, `session.execution.started` 1, `session.execution.succeeded` 1, `session.inbox.delivered` 1, `session.inbox.enqueued` 1, `session.instructions.updated` 1, `session.model.selected` 1, `session.reasoning.delta` 1, `session.reasoning.ended` 1, `session.reasoning.started` 1, `session.renamed` 1, `session.step.ended` 3, `session.step.first-token` 3, `session.step.started` 3, `session.step.streamed` 3, `session.text.delta` 1, `session.text.ended` 1, `session.text.started` 1, `session.tool.called` 2, `session.tool.input.ended` 2, `session.tool.input.started` 2, `session.tool.progress` 1, `session.tool.success` 2, `session.usage.updated` 4

### form

- Prompt: "Use the question tool to ask me to pick one of: red, green. Then reply with my pick."
- Answered: form: {"q0":"green"}
- Reply: "Your pick: **green**. User has answered your questions: "Pick one color:"="green". You can now continue with the user's answers in mind."
- Event kinds: `form.created` 1, `form.replied` 1, `session.created` 1, `session.execution.started` 1, `session.execution.succeeded` 1, `session.inbox.delivered` 1, `session.inbox.enqueued` 1, `session.instructions.updated` 1, `session.model.selected` 1, `session.renamed` 1, `session.step.ended` 2, `session.step.first-token` 2, `session.step.started` 2, `session.step.streamed` 2, `session.text.delta` 1, `session.text.ended` 1, `session.text.started` 1, `session.tool.called` 1, `session.tool.input.ended` 1, `session.tool.input.started` 1, `session.tool.success` 1, `session.usage.updated` 3

### subagent

- Prompt: "Use a subagent to count the files in this folder, then report the number."
- Answered: permission shell: Reject
- Reply: "I launched an explore subagent to count the files in this folder, excluding `.git`. I'll report the number when it finishes. The subagent is working in the background (sessionID: <session-5>). You will receive a <background-result kind="subagent"> message when it goes idle, and again after each late"
- Event kinds: `experimental.job.updated` 2, `permission.asked` 1, `permission.replied` 1, `session.created` 2, `session.execution.interrupted` 1, `session.execution.started` 2, `session.execution.succeeded` 1, `session.inbox.delivered` 2, `session.inbox.enqueued` 2, `session.instructions.updated` 2, `session.model.selected` 1, `session.renamed` 1, `session.step.ended` 2, `session.step.failed` 1, `session.step.first-token` 3, `session.step.started` 3, `session.step.streamed` 3, `session.text.delta` 1, `session.text.ended` 1, `session.text.started` 1, `session.tool.called` 2, `session.tool.failed` 1, `session.tool.input.ended` 2, `session.tool.input.started` 2, `session.tool.progress` 1, `session.tool.success` 1, `session.usage.updated` 4

### interrupt

- Prompt: "Count slowly from 1 to 200, one number per line."
- Answered: interrupt after the first text
- Reply: "1 2 3 4 5 6 7 8 9 10 11 12"
- Event kinds: `session.created` 1, `session.execution.interrupted` 1, `session.execution.started` 1, `session.inbox.delivered` 1, `session.inbox.enqueued` 1, `session.instructions.updated` 1, `session.model.selected` 1, `session.renamed` 1, `session.step.failed` 1, `session.step.first-token` 1, `session.step.started` 1, `session.step.streamed` 1, `session.text.delta` 1, `session.text.ended` 1, `session.text.started` 1, `session.usage.updated` 1

### external-read

- Prompt: "Read the file <tmp>/other/.scratch/demo/issues/01-x.md and tell me its first line."
- Answered: none
- Reply: "The first line is `ticket one`. Read file <tmp>/other/.scratch/demo/issues/01-x.md, lines 1-1 1: ticket one"
- Event kinds: `session.created` 1, `session.execution.started` 1, `session.execution.succeeded` 1, `session.inbox.delivered` 1, `session.inbox.enqueued` 1, `session.instructions.updated` 1, `session.model.selected` 1, `session.renamed` 1, `session.step.ended` 2, `session.step.first-token` 2, `session.step.started` 2, `session.step.streamed` 2, `session.text.delta` 1, `session.text.ended` 1, `session.text.started` 1, `session.tool.called` 1, `session.tool.input.ended` 1, `session.tool.input.started` 1, `session.tool.success` 1, `session.usage.updated` 3

## Config passed

- Arguments: `serve --hostname 127.0.0.1 --port <port>`
- `OPENCODE_PASSWORD`, `OPENCODE_SERVER_PASSWORD`: the run's password (removed here).
- `OPENCODE_CONFIG_CONTENT`:

```json
{
  "permission": {
    "external_directory": {
      "<tmp>/skills/**": "allow",
      "<tmp>/agents/**": "allow",
      "*/.scratch/*": "allow"
    },
    "edit": "ask",
    "bash": "ask"
  }
}
```

## `external_directory`

The rules the server took from `OPENCODE_CONFIG_CONTENT` (`GET /api/config` lists its config sources; a document's rules are under `info.permissions`, and `bash` became the action `shell`):

```json
[
  {
    "action": "external_directory",
    "resource": "<tmp>/skills/**",
    "effect": "allow"
  },
  {
    "action": "external_directory",
    "resource": "<tmp>/agents/**",
    "effect": "allow"
  },
  {
    "action": "external_directory",
    "resource": "*/.scratch/*",
    "effect": "allow"
  },
  {
    "action": "edit",
    "resource": "*",
    "effect": "ask"
  },
  {
    "action": "shell",
    "resource": "*",
    "effect": "ask"
  }
]
```

Scenario 6's nested read of `.scratch/demo/issues/01-x.md` in another folder: 0 permission request(s); the reply quotes `ticket one`.
