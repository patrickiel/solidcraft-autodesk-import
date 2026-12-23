"""tools/agent_model.py: the hook that refuses a task agent started with no model named."""
import json, os, subprocess, sys, unittest
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, 'tools'))
import agent_model

HOOK = os.path.join(ROOT, 'tools', 'agent_model.py')


def call(tool='Agent', **asked):
    return {'hook_event_name': 'PreToolUse', 'tool_name': tool, 'tool_input': {'description': 'a task', 'prompt': 'do it', **asked}}


def hook(stdin):
    """The script as the session runs it: (exit status, stderr)."""
    got = subprocess.run([sys.executable, HOOK], input=stdin, capture_output=True, text=True, timeout=30)
    return got.returncode, got.stderr


class AgentModel(unittest.TestCase):
    def test_a_task_agent_without_a_model_is_refused(self):
        for asked in ({}, {'subagent_type': 'general-purpose'}, {'subagent_type': 'claude', 'isolation': 'worktree'}, {'model': ''}):
            self.assertEqual(agent_model.refused(call(**asked)), agent_model.SAY, asked)
        self.assertEqual(agent_model.refused(call('Task')), agent_model.SAY)      # the tool's older name
        status, said = hook(json.dumps(call(subagent_type='general-purpose')))
        self.assertEqual(status, 2)
        for word in ('"fable"', '"opus"', 'CLAUDE.md'):
            self.assertIn(word, said)

    def test_a_named_model_a_fork_and_the_readers_pass(self):
        for asked in ({'model': 'opus'}, {'model': 'fable', 'subagent_type': 'general-purpose'}, {'subagent_type': 'fork'},
                      *({'subagent_type': t} for t in sorted(agent_model.PASS))):
            self.assertEqual(agent_model.refused(call(**asked)), '', asked)
        self.assertEqual(hook(json.dumps(call(model='opus'))), (0, ''))

    def test_other_tools_and_a_broken_call_go_through(self):
        self.assertEqual(agent_model.refused(call('Bash')), '')
        self.assertEqual(agent_model.refused({'tool_name': 'Agent'}), agent_model.SAY)
        for stdin in ('', 'not json', '[]', '{"tool_name": "Agent", "tool_input": 5}'):
            self.assertEqual(hook(stdin), (0, ''), stdin)

    def test_the_settings_start_it_and_the_rule_names_it(self):
        def text(*path):
            with open(os.path.join(ROOT, *path), encoding='utf-8') as f:
                return f.read()
        settings = json.loads(text('.claude', 'settings.json'))
        self.assertEqual((settings['model'], settings['effortLevel']), ('claude-opus-5-6', 'medium'))
        before = [h['command'] for entry in settings['hooks']['PreToolUse'] if 'Agent' in entry['matcher'].split('|') for h in entry['hooks']]
        # its status and its words must reach the session: nothing after it, stderr not thrown away
        self.assertTrue(any(c.endswith('python3 "$f"') and 'tools/agent_model.py' in c for c in before), before)
        self.assertIn('the hook `tools/agent_model.py` refuses a task agent without one', ' '.join(text('CLAUDE.md').split()))


if __name__ == '__main__':
    unittest.main()
