"""tools/process.py against a folder made here in the shape of Claude Code's own: who works now,
and the numbers of each week."""
import contextlib, datetime, io, itertools, json, os, sys, tempfile, unittest

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'tools'))
import process

MAIN = '/work/proj'                         # the checkout the made-up sessions work in
NUMBER = itertools.count(1)
day = lambda d, h=0, m=0, s=0: datetime.datetime(2026, 12, d, h, m, s)


def stamp(at):
    """A moment of this machine's time as a transcript writes it."""
    return at.astimezone(datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%S.000Z')


def call(at, text='', tool=None, asked=None, model='claude-opus-5-6', ident=None):
    """An answer of the model: its text, a tool it calls."""
    content = [{'type': 'text', 'text': text}] * bool(text) + [{'type': 'tool_use', 'id': 'toolu_%d' % next(NUMBER), 'name': tool, 'input': asked or {}}] * bool(tool)
    return {'type': 'assistant', 'timestamp': stamp(at), 'message': {'id': ident or 'msg_%d' % next(NUMBER), 'model': model, 'content': content,
                                                                     'stop_reason': 'tool_use' if tool else 'end_turn'}}


def typed(at, text, **more):
    """What somebody wrote into a session: the owner, unless `more` says otherwise."""
    return dict({'type': 'user', 'timestamp': stamp(at), 'origin': {'kind': 'human'}, 'message': {'role': 'user', 'content': text}}, **more)


def result(at):
    return {'type': 'user', 'timestamp': stamp(at), 'message': {'role': 'user', 'content': [{'type': 'tool_result', 'tool_use_id': 'toolu_0', 'content': 'ok'}]}}


def refused(at, asked):
    """What the program answers to a call that a hook or the owner refused."""
    return {'type': 'user', 'timestamp': stamp(at), 'toolDenialKind': 'permission-rule', 'message': {'role': 'user', 'content': [
        {'type': 'tool_result', 'tool_use_id': asked['message']['content'][-1]['id'], 'is_error': True, 'content': 'PreToolUse:Agent hook error: Name this agent\'s model'}]}}


def put(path, entries, meta=None):
    """A transcript, with lines between its entries that are none; an agent's with what is kept about it."""
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, 'w', encoding='utf-8') as f:
        for entry in entries:
            f.write(json.dumps(entry, separators=(',', ':')) + '\n{"type":"queue-operation","timestamp":"2026-12-30T00:00:00.000Z"}\nhalf a line "type":"user"\n')
    if meta is not None:
        with open(path[:-6] + '.meta.json', 'w', encoding='utf-8') as f:
            json.dump(meta, f)


class Home(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.home = self.tmp.name
        self.projects = os.path.join(self.home, 'projects')

    def session(self, pid, **said):
        os.makedirs(os.path.join(self.home, 'sessions'), exist_ok=True)
        with open(os.path.join(self.home, 'sessions', '%s.json' % pid), 'w', encoding='utf-8') as f:
            json.dump(dict({'pid': pid, 'kind': 'interactive'}, **said), f)


class Entries(Home):
    def test_folders_of_this_project_only(self):
        for name in ('-work-proj', '-work-proj--claude-worktrees-holes', '-work-proj-two', '-work-pro', '-other'):
            put(os.path.join(self.projects, name, 'one.jsonl'), [call(day(8, 10), 'x')])
        put(os.path.join(self.projects, '-work-proj', 'one', 'subagents', 'agent-a.jsonl'), [call(day(8, 10), 'x')], {})
        put(os.path.join(self.projects, '-work-proj', 'one', 'tool-results', 'kept.jsonl'), [])
        open(os.path.join(self.projects, '-work-proj', 'memory.md'), 'w').close()
        self.assertEqual([os.path.basename(f) for f in process.folders(self.home, MAIN)], ['-work-proj', '-work-proj--claude-worktrees-holes'])
        self.assertEqual([(os.path.relpath(p, self.projects), agent) for p, agent in process.transcripts(self.home, MAIN)],
                         [('-work-proj/one/subagents/agent-a.jsonl', True), ('-work-proj/one.jsonl', False), ('-work-proj--claude-worktrees-holes/one.jsonl', False)])
        self.assertEqual(process.folders(os.path.join(self.home, 'none'), MAIN), [])
        self.assertEqual(process.transcripts(os.path.join(self.home, 'none'), MAIN), [])

    def test_who_spoke(self):
        at = day(8, 10)
        old = typed(at, 'from a version that named no origin'); del old['origin']
        for entry, kind in ((call(at, 'x'), 'call'), (call(at, 'You have hit your limit', model='<synthetic>'), 'notice'), (result(at), 'result'),
                            (typed(at, 'add holes'), 'owner'), (old, 'owner'), (typed(at, [{'type': 'text', 'text': 'with a picture'}]), 'owner'),
                            (typed(at, 'a task ended', origin={'kind': 'task-notification'}), 'event'), (typed(at, 'from a session', origin={'kind': 'peer'}), 'event'),
                            (typed(at, '<command-name>/effort</command-name>'), None), (typed(at, '[Request interrupted by user for tool use]'), None),
                            (typed(at, 'a summary', isCompactSummary=True), None), (typed(at, 'a reminder', isMeta=True), None),
                            (typed(at, 'an agent\'s task', isSidechain=True), None), (typed(at, '  '), None)):
            self.assertEqual(process.who(entry), kind, entry)
        self.assertEqual(process.when(typed(at, 'x')), at)
        self.assertEqual(process.words(call(at, ' two\n  lines ')), 'two lines')

    def test_lines_that_say_nothing(self):
        said = json.dumps(typed(day(8, 10), 'x'))
        self.assertEqual(process.spoken(said.encode())['message']['content'], 'x')                         # written with spaces
        self.assertEqual(process.spoken(json.dumps(call(day(8, 10), 'x'), separators=(',', ':')).encode())['type'], 'assistant')
        for line in (b'', b'not json', b'half a line "type":"user"', b'{"type":"queue-operation"}', b'{"type":"user"}', b'{"type":"user","message":"x"}',
                     b'[{"type":"user"}]', b'{"type":"system","text":"\\"type\\":\\"user\\""}'):
            self.assertIsNone(process.spoken(line), line)
        self.assertIsNone(process.when({'timestamp': 'yesterday'}))
        self.assertIsNone(process.when({}))


class AtWork(Home):
    """A session that waits for its two agents, one idle in a worktree, and what is not this
    project's, not open or over."""
    NOW = day(16, 12)

    def setUp(self):
        super().setUp()
        ms = lambda at: at.timestamp() * 1000
        self.session(11, sessionId='s-one', cwd=MAIN, status='busy', statusUpdatedAt=ms(day(16, 10)), name='the loop')
        self.session(12, sessionId='s-two', cwd=MAIN + '/.claude/worktrees/holes', status='idle', statusUpdatedAt=ms(day(16, 9)), name='a side task')
        self.session(13, sessionId='s-other', cwd=MAIN + '-two', status='busy', name='another project')
        self.session(14, sessionId='s-gone', cwd=MAIN, status='busy', name='its program ended')
        self.session('15', sessionId='s-odd')                                                              # no folder named
        for name, text in (('bad.json', 'not json'), ('11.key', 'never read')):
            with open(os.path.join(self.home, 'sessions', name), 'w') as f: f.write(text)
        one = os.path.join(self.projects, '-work-proj', 's-one')
        put(one + '.jsonl', [typed(day(16, 10), 'go'), call(day(16, 10, 0, 5), 'Starting an agent for holes.', 'Agent', {'description': 'Add holes'}), result(day(16, 10, 0, 9)),
                             call(day(16, 11, 58), 'The agent **works**;\nI wait.')])
        put(os.path.join(self.projects, '-work-proj--claude-worktrees-holes', 's-two.jsonl'), [typed(day(16, 8, 59), 'and?'), call(day(16, 9), 'Done.', model='claude-fable-5-2')])
        agent = lambda name, folder=one: os.path.join(folder, 'subagents', 'agent-%s.jsonl' % name)
        task = lambda at: typed(at, 'the task', isSidechain=True)
        put(agent('a'), [task(day(16, 10, 0, 6)), call(day(16, 10, 0, 20), 'Reading.', 'Bash'), result(day(16, 11, 58, 30))],
            {'agentType': 'general-purpose', 'description': 'Add holes', 'model': 'claude-opus-5-6', 'modelNotNamed': True})
        put(agent('b'), [task(day(16, 9)), call(day(16, 9, 1), '', 'Bash', model='claude-fable-5-2'), result(day(16, 11, 30))],
            {'agentType': 'general-purpose', 'description': 'Decode cones', 'model': 'claude-fable-5-2'})
        put(agent('c'), [task(day(16, 8)), call(day(16, 8, 30), 'The report.', 'SubagentHandback'), result(day(16, 8, 30, 1))], {'agentType': 'general-purpose', 'description': 'handed back'})
        put(agent('d'), [task(day(16, 7)), call(day(16, 7, 20), 'What I found.')], {'agentType': 'Explore', 'description': 'a reader that ended'})
        put(agent('e'), [task(day(16, 6)), call(day(16, 6, 2), 'ok', 'SubagentHandback')], {'agentType': 'general-purpose', 'description': 'too short for a task'})
        put(agent('f', os.path.join(self.projects, '-work-proj', 's-gone')), [task(day(16, 11)), result(day(16, 11, 50))], {'description': 'of a session that is closed'})
        put(agent('g'), [task(day(15, 20)), result(day(15, 23, 30))], {'description': 'silent since yesterday'})
        put(agent('h'), [task(day(16, 11, 40)), call(day(16, 11, 59), 'Searching.', 'Grep', model='claude-haiku-5-5')])      # nothing kept about it
        self.alive = lambda pid: pid != 14

    def work(self):
        return process.at_work(self.NOW, self.home, MAIN, self.alive)

    def test_sessions(self):
        one, two = self.work()['sessions']
        self.assertEqual((one['id'], one['name'], one['state'], one['since']), ('s-one', 'the loop', 'busy', day(16, 10)))
        self.assertEqual((one['model'], one['ended'], one['at'], one['said'], one['said_at'], one['notice']),
                         ('claude-opus-5-6', True, day(16, 11, 58), 'The agent **works**; I wait.', day(16, 11, 58), ''))
        self.assertEqual((two['id'], two['state'], two['model'], two['ended'], two['said']), ('s-two', 'idle', 'claude-fable-5-2', True, 'Done.'))

    def test_a_turn_that_goes_on_and_a_limit(self):
        path = os.path.join(self.projects, '-work-proj', 's-one.jsonl')
        with open(path, 'a') as f:
            f.write(json.dumps(typed(day(16, 11, 59), 'and the fillets?'), separators=(',', ':')) + '\n')
        one = self.work()['sessions'][0]
        self.assertEqual((one['ended'], one['at'], one['said']), (False, day(16, 11, 59), 'The agent **works**; I wait.'))
        with open(path, 'a') as f:
            f.write(json.dumps(call(day(16, 11, 59, 30), 'You\'ve hit your limit', model='<synthetic>'), separators=(',', ':')) + '\n')
        one = self.work()['sessions'][0]
        self.assertEqual((one['ended'], one['notice'], one['model'], one['said']), (True, 'You\'ve hit your limit', 'claude-opus-5-6', 'The agent **works**; I wait.'))

    def test_agents(self):
        work = self.work()
        self.assertEqual([(a['task'], a['model'], a['named'], a['began'], a['at'], a['silent']) for a in work['agents']],
                         [('an agent', 'claude-haiku-5-5', True, day(16, 11, 40), day(16, 11, 59), False),
                          ('Add holes', 'claude-opus-5-6', False, day(16, 10, 0, 6), day(16, 11, 58, 30), False),
                          ('Decode cones', 'claude-fable-5-2', True, day(16, 9), day(16, 11, 30), True)])
        self.assertEqual(work['lately'], [1801.0])
        self.assertEqual(work['last'], day(16, 11, 59))

    def test_without_the_list_of_sessions(self):
        for name in os.listdir(os.path.join(self.home, 'sessions')):
            os.remove(os.path.join(self.home, 'sessions', name))
        self.assertEqual(self.work()['sessions'], [])
        self.assertEqual(self.work()['agents'], [])                 # no session is open: none of them has an agent at work
        os.rmdir(os.path.join(self.home, 'sessions'))
        work = self.work()
        self.assertIsNone(work['sessions'])
        self.assertEqual([a['task'] for a in work['agents']], ['an agent', 'of a session that is closed', 'Add holes', 'Decode cones'])

    def test_nothing_to_read(self):
        self.assertEqual(process.at_work(self.NOW, os.path.join(self.home, 'none'), MAIN), {})
        self.assertEqual(process.at_work(self.NOW, self.home, '/work/unknown'), {})
        self.assertEqual(process.open_sessions(os.path.join(self.home, 'none'), MAIN), None)
        self.assertEqual([s['id'] for s in process.open_sessions(self.home, MAIN, lambda pid: True)], ['s-one', 's-two', 's-gone'])


class Weeks(Home):
    """Two weeks: a stop at a limit, one the owner ended, one that crosses the week's end, and the
    time up to now."""
    NOW = day(16, 12)                           # a Wednesday

    def setUp(self):
        super().setUp()
        one = os.path.join(self.projects, '-work-proj', 's-one')
        unnamed = call(day(8, 10, 2), '', 'Agent', {'description': 'Decode planes'}, model='claude-fable-5-2', ident='msg_two')
        put(one + '.jsonl', [
            typed(day(8, 10), 'add holes'),
            call(day(8, 10, 0, 10), 'An agent for it.', 'Agent', {'subagent_type': 'general-purpose', 'model': 'opus', 'description': 'Add holes'}),
            result(day(8, 10, 1)),
            call(day(8, 10, 2), '', 'Agent', {'description': 'Decode cones'}, model='claude-fable-5-2', ident='msg_two'),
            call(day(8, 10, 2), '', 'Agent', {'subagent_type': 'Explore', 'description': 'where are the cones'}, model='claude-fable-5-2', ident='msg_two'),
            unnamed, refused(day(8, 10, 2, 1), unnamed),
            call(day(8, 10, 30), 'Both work.'),
            call(day(8, 10, 30, 30), 'You\'ve hit your Fable limit', model='<synthetic>'),
            typed(day(9, 10, 30), 'continue'),
            call(day(9, 10, 30, 5), 'Going on.'),
            call(day(9, 11), '', 'Bash'),
            typed(day(9, 11, 0, 20), '[Request interrupted by user]'),
            typed(day(9, 11, 1), 'Whats the   progress?'),
            call(day(9, 11, 1, 10), 'Holes are in; one question is open.'),
            typed(day(10, 9), '<local-command-stdout>ok</local-command-stdout>'),
            typed(day(10, 9, 1), 'take the second'),
            call(day(10, 9, 1, 10), '', 'Bash'),
            call(day(10, 9, 20), 'Done.'),
            typed(day(15, 9), 'a task ended', origin={'kind': 'task-notification'}),
            call(day(15, 9, 0, 10), '', 'Bash'),
            call(day(15, 9, 30), 'Done.', model='claude-fable-5-2')])
        put(os.path.join(one, 'subagents', 'agent-a.jsonl'), [typed(day(8, 10, 0, 11), 'the task', isSidechain=True), call(day(8, 10, 5), '', 'Bash'), result(day(8, 10, 6)),
                                                             typed(day(8, 10, 19), 'from the session', origin={'kind': 'peer'}), call(day(8, 10, 20), 'The report.', 'SubagentHandback')], {})

    def test_the_numbers(self):
        first, second = process.weeks(self.NOW, self.home, MAIN)
        self.assertEqual((first['week'], second['week']), (datetime.date(2026, 12, 7), datetime.date(2026, 12, 14)))
        near = lambda got, want: self.assertAlmostEqual(got, want, places=2)
        near(first['clock'], 133.997)               # from the first call to the week's end
        near(first['work'], (29 * 60 + 50 + 31 * 60 + 5 + 18 * 60 + 50) / 3600)
        near(first['limit'], 24 + 5 / 3600)         # the limit's stop: the owner's word ended it, the limit began it
        near(first['owner_ended'][0], 22.0)
        self.assertEqual(first['owner_ended'][1], day(9, 11, 1, 10))
        self.assertEqual((first['agents'], first['named']), (2, 1))                                        # the reader is not counted, nor the call that was refused
        self.assertEqual((first['messages'], first['status'], first['go_on'], first['days']), (4, 1, 1, 3))
        self.assertEqual((first['calls'], first['fable']), (10, 1))                                        # an answer in two entries is one call
        near(second['clock'], 60.0)
        near(second['work'], (29 * 60 + 50) / 3600)
        self.assertEqual((second['limit'], second['owner_ended'], second['agents'], second['messages'], second['days']), (0, None, 0, 0, 0))
        self.assertEqual((second['calls'], second['fable']), (2, 1))

    def test_the_weeks_asked_for(self):
        self.assertEqual([r['week'] for r in process.weeks(self.NOW, self.home, MAIN, count=1)], [datetime.date(2026, 12, 14)])
        self.assertEqual(process.weeks(self.NOW, self.home, '/work/unknown'), [])
        later = process.weeks(day(30, 12), self.home, MAIN, count=1)[0]
        self.assertEqual((later['week'], later['work'], later['calls']), (datetime.date(2026, 12, 28), 0, 0))

    def test_command(self):
        home, main = process.HOME, process.MAIN
        self.addCleanup(setattr, process, 'HOME', home); self.addCleanup(setattr, process, 'MAIN', main)
        process.HOME, process.MAIN = self.home, '/work/unknown'
        with contextlib.redirect_stdout(io.StringIO()) as said:
            self.assertEqual(process.main([]), 1)
        self.assertIn('no transcripts of this project', said.getvalue())
        process.MAIN = MAIN
        now = datetime.datetime.now().replace(microsecond=0)
        put(os.path.join(self.projects, '-work-proj', 's-now.jsonl'), [typed(now, 'how far is it'), call(now, 'Half way.', model='claude-fable-5-2')])
        with contextlib.redirect_stdout(io.StringIO()) as said:
            self.assertEqual(process.main(['--weeks', '1']), 0)
        head, row = said.getvalue().splitlines()
        self.assertEqual(head.split()[:3], ['week', 'of', 'clock'])
        self.assertEqual(row.split()[0], str(now.date() - datetime.timedelta(days=now.weekday())))
        self.assertTrue(row.rstrip().endswith('1 (1, 0)              1        100 %'), row)


if __name__ == '__main__':
    unittest.main()
