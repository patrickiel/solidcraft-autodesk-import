#!/usr/bin/env python3
"""The hook that makes "Model choice" of CLAUDE.md hold (`.claude/settings.json`: before every
call of the Agent tool): a task agent started with no `model` is refused, with what to name.

An agent with no model named runs on its session's model, whatever the task. A fork runs on its
parent's model whatever is named, and the agent types that only read are short: both pass. The
call goes through when this script fails; it helps the rule, it is no guard."""
import json, sys

PASS = {'fork', 'Explore', 'Plan', 'claude-code-guide', 'web-fetch', 'statusline-setup'}
SAY = ('Name this agent\'s model (CLAUDE.md "Model choice"): "fable" for decoding a new record family from bytes '
       'or for a rule that spans sketch, feature and stored solid, one such agent at a time; "opus" for every other '
       'task. When Fable is at its limit, start the task again with "opus" in the same turn.')


def refused(call):
    """What the hook answers to a tool call: the words that refuse it, '' when it goes on."""
    asked = call.get('tool_input') or {}
    if call.get('tool_name') not in ('Agent', 'Task') or asked.get('model') or asked.get('subagent_type') in PASS:
        return ''
    return SAY


def main():
    try:
        say = refused(json.load(sys.stdin))
    except Exception:
        return 0
    if say: print(say, file=sys.stderr)
    return 2 if say else 0                   # 2: the call is refused and the agent reads stderr


if __name__ == '__main__':
    sys.exit(main())
