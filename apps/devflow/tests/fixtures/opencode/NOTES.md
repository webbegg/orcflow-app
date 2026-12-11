# opencode fixtures

Recorded by `devflow_record_fixtures` (`apps/devflow/tests/record.rs`), run with
`cargo test -p sleipnir-devflow --test record -- --ignored`. Each `<scenario>.jsonl` holds the
events of one scenario's session and its sub-sessions, one `{"type", "data"}` per line, as
the client's event reader passes them on; paths, ids and timestamps are scrubbed.

## Server

- opencode 2.4.3, model `claude-agent/sonnet`.
- The password variable 2.4.x reads: `OPENCODE_PASSWORD` (with both set, only its value is accepted).
- `OPENCODE_CONFIG_DIR` was an empty temp folder, so the user's global config did not apply.

## D19: what `claude-agent` sessions emitted

| scenario | events | tool | permission | form | sub-sessions | end |
| --- | --- | --- | --- | --- | --- | --- |
| failed | 7 | 0 | 0 | 0 | 0 | `session.execution.failed` |
| tool | 26 | 4 | 0 | 0 | 0 | `session.execution.succeeded` |
| permission | 43 | 10 | 4 | 0 | 0 | `session.execution.succeeded` |
| form | 28 | 4 | 0 | 2 | 0 | `session.execution.succeeded` |
| subagent | 69 | 10 | 2 | 0 | 1 | `session.execution.succeeded` |
| interrupt | 16 | 0 | 0 | 0 | 0 | `session.execution.interrupted` |
| external-read | 26 | 4 | 0 | 0 | 0 | `session.execution.succeeded` |

## Run ends (S5)

- `failed.jsonl`: a prompt on the model `claude-agent/devflow-no-such-model` made the run fail.
- `subagent`: a subagent job ended `completed`; the parent ran again (it reported back) after it.
- `routes.json` holds what the server answered to the reads devflow makes after a reconnect, each once, while the thing it lists was pending.

## Each scenario

### failed

- Prompt: "Say hi."
- Answered: none
- Reply: ""
- Event kinds: `session.created` 1, `session.execution.failed` 1, `session.execution.started` 1, `session.inbox.delivered` 1, `session.inbox.enqueued` 1, `session.instructions.updated` 1, `session.model.selected` 1

### tool

- Prompt: "Read README.md and tell me its first line."
- Answered: none
- Reply: "The first line of `README.md` is `# demo`. Read file <repo>/README.md, lines 1-1 1: # demo"
- Event kinds: `session.created` 1, `session.execution.started` 1, `session.execution.succeeded` 1, `session.inbox.delivered` 1, `session.inbox.enqueued` 1, `session.instructions.updated` 1, `session.model.selected` 1, `session.renamed` 1, `session.step.ended` 2, `session.step.first-token` 2, `session.step.started` 2, `session.step.streamed` 2, `session.text.delta` 1, `session.text.ended` 1, `session.text.started` 1, `session.tool.called` 1, `session.tool.input.ended` 1, `session.tool.input.started` 1, `session.tool.success` 1, `session.usage.updated` 3

### permission

- Prompt: "Append a line 'hello' to README.md."
- Answered: permission shell: Once; permission shell: Once
- Reply: "I appended `hello` as a new line at the end of `README.md`. The file now contains `# demo` followed by `hello`.  Risk: none # demo hello  0000000    #       d   e   m   o  \n                                     0000007"
- Event kinds: `experimental.job.updated` 2, `permission.asked` 2, `permission.replied` 2, `session.created` 1, `session.execution.started` 1, `session.execution.succeeded` 1, `session.inbox.delivered` 1, `session.inbox.enqueued` 1, `session.instructions.updated` 1, `session.model.selected` 1, `session.renamed` 1, `session.step.ended` 3, `session.step.first-token` 3, `session.step.started` 3, `session.step.streamed` 3, `session.text.delta` 1, `session.text.ended` 1, `session.text.started` 1, `session.tool.called` 2, `session.tool.input.ended` 2, `session.tool.input.started` 2, `session.tool.progress` 2, `session.tool.success` 2, `session.usage.updated` 4

### form

- Prompt: "Use the question tool to ask me to pick one of: red, green. Then reply with my pick."
- Answered: form: {"q0":"green"}
- Reply: "Your pick: **green**. User has answered your questions: "Pick one:"="green". You can now continue with the user's answers in mind."
- Event kinds: `form.created` 1, `form.replied` 1, `session.created` 1, `session.execution.started` 1, `session.execution.succeeded` 1, `session.inbox.delivered` 1, `session.inbox.enqueued` 1, `session.instructions.updated` 1, `session.model.selected` 1, `session.renamed` 1, `session.step.ended` 2, `session.step.first-token` 2, `session.step.started` 2, `session.step.streamed` 2, `session.text.delta` 1, `session.text.ended` 1, `session.text.started` 1, `session.tool.called` 1, `session.tool.input.ended` 1, `session.tool.input.started` 1, `session.tool.success` 1, `session.usage.updated` 3

### subagent

- Prompt: "Use a subagent to count the files in this folder, then report the number."
- Answered: permission shell: Once
- Reply: "The folder has **1** file, not counting `.git`. The subagent found it with `find` and `wc -l`. That's probably `README.md`, the one modified file in the git status, but the subagent didn't give the name. I launched a subagent to count the files, excluding `.git`. I'll report the number when it finis"
- Event kinds: `experimental.job.updated` 3, `permission.asked` 1, `permission.replied` 1, `session.created` 2, `session.execution.started` 3, `session.execution.succeeded` 3, `session.inbox.delivered` 3, `session.inbox.enqueued` 3, `session.instructions.updated` 2, `session.model.selected` 1, `session.renamed` 1, `session.step.ended` 5, `session.step.first-token` 5, `session.step.started` 5, `session.step.streamed` 5, `session.text.delta` 4, `session.text.ended` 3, `session.text.started` 3, `session.tool.called` 2, `session.tool.input.ended` 2, `session.tool.input.started` 2, `session.tool.progress` 2, `session.tool.success` 2, `session.usage.updated` 6

### interrupt

- Prompt: "Count slowly from 1 to 200, one number per line."
- Answered: interrupt after the first text
- Reply: "1 2 3 4"
- Event kinds: `session.created` 1, `session.execution.interrupted` 1, `session.execution.started` 1, `session.inbox.delivered` 1, `session.inbox.enqueued` 1, `session.instructions.updated` 1, `session.model.selected` 1, `session.renamed` 1, `session.step.failed` 1, `session.step.first-token` 1, `session.step.started` 1, `session.step.streamed` 1, `session.text.delta` 1, `session.text.ended` 1, `session.text.started` 1, `session.usage.updated` 1

### external-read

- Prompt: "Read the file <tmp>/other/.scratch/demo/issues/01-x.md and tell me its first line."
- Answered: none
- Reply: "The first line is: `ticket one` Read file <tmp>/other/.scratch/demo/issues/01-x.md, lines 1-1 1: ticket one"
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
