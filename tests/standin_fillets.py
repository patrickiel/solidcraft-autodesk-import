#!/usr/bin/env python3
"""A stand-in in front of the real `solidcraft-cli` (tests/test_fillet_ways.py): a fillet of
several edges builds, but another body than asked for (its first edge only is rounded). With
STANDIN_ALONE=wrong the second fillet of a set asked edge by edge comes out wrong as well.
STANDIN_CLI is the real program; every `run` is logged to STANDIN_LOG as its script's fillets."""
import json, os, subprocess, sys, tempfile

args = sys.argv[1:]
real = os.environ['STANDIN_CLI']
if not args or args[0] != 'run':
    os.execv(real, [real] + args)
script = json.load(open(args[1], encoding='utf-8'))
fillets = [c['params'] for c in script if c['command'] == 'solid.fillet']
with open(os.environ['STANDIN_LOG'], 'a') as f:
    f.write(json.dumps([p['name'] for p in fillets]) + '\n')
for p in fillets:
    if len(p['edges']) > 1:
        p['edges'] = p['edges'][:1]
    elif p['name'].endswith(' edge 2') and os.environ.get('STANDIN_ALONE') == 'wrong':
        p['radius'] = 1
# beside the script: what it names is relative to it
with tempfile.NamedTemporaryFile('w', suffix='.json', dir=os.path.dirname(os.path.abspath(args[1])), delete=False) as f:
    json.dump(script, f)
try:
    status = subprocess.call([real, 'run', f.name] + args[2:])
finally:
    os.unlink(f.name)
sys.exit(status)
