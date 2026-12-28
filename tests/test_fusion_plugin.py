"""A Fusion design through the installed plugin, end to end: `tools/check_fusion.py --plugin`
on two small designs, one as its exact solids, one as its history. Skipped without solidcraft-cli
or the built plugin (out/autodesk-import.zip, or the file PLUGIN_ZIP names); the second needs the
corpus too (never committed)."""
import contextlib, glob, io, os, shutil, sys, tempfile, unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, 'tools'))
import check_fusion

ZIP = os.environ.get('PLUGIN_ZIP') or os.path.join(ROOT, 'out', 'autodesk-import.zip')
# one body in a component placed once, a pattern of features in its history
DESIGN = (glob.glob(os.path.join(check_fusion.FILES, '**', 'Lego.f3d'), recursive=True) + [None])[0]
# one final body with a chamfer, and a stored body used up in a join (issue 18)
PLANT_PLATFORM = os.path.join(ROOT, 'tests', 'fixtures', 'fusion', 'Plant Platform.f3d')


@unittest.skipUnless(shutil.which('solidcraft-cli') and os.path.exists(ZIP),
                     'needs solidcraft-cli and the built plugin (tools/package-plugin.sh)')
class ThroughThePlugin(unittest.TestCase):
    def through(self, design, out):
        """The row of `design` as it is opened and what the plugin gives for it."""
        with contextlib.redirect_stdout(io.StringIO()):
            rows = check_fusion.main([design, '--plugin', '--plugin-zip', ZIP, '--out', out, '--jobs', '2'])
        self.assertEqual(len(rows), 1)
        opened = rows[0]['opened']
        plugin = opened['plugin']
        self.assertEqual((opened['result'], plugin['result'], plugin['differences']), ('DESIGN EXACT', 'PLUGIN EXACT', []))
        self.assertFalse(plugin['unchecked'])
        return plugin

    def test_plant_platform_keeps_its_chamfer_history(self):
        with tempfile.TemporaryDirectory() as out:
            plugin = self.through(PLANT_PLATFORM, out)
            self.assertEqual(plugin['bodies']['in_design'], 1)
            self.assertEqual(plugin['bodies']['by_history'], 1)
            self.assertEqual(plugin['history']['outcome'], 'history')
            self.assertEqual(plugin['history']['chamfers'], 1)
            self.assertEqual(plugin['history']['used_up'], 1)
            # SolidCraft confirmed the bodies inside the plugin, in one staged design
            self.assertEqual((plugin['check']['outcome'], plugin['check']['designs_staged']), ('bodies confirmed', 1))
            self.assertGreater(plugin['memory_mib'], 0)
            # the plugins folder is the run's own
            self.assertTrue(os.path.isdir(os.path.join(out, 'plugins')))
            with open(os.path.join(out, 'check-fusion.md'), encoding='utf-8') as f:
                self.assertIn('Fusion files through the plugin: 1 files: 1 PLUGIN EXACT', f.read())

    @unittest.skipUnless(DESIGN, 'needs corpus/fusion/files')
    def test_a_design_opens_as_its_history_checked_in_the_plugin(self):
        with tempfile.TemporaryDirectory() as out:
            plugin = self.through(DESIGN, out)
            self.assertEqual(plugin['bodies'], {'reported': 1, 'in_design': 1, 'expected': 1, 'equal': 1, 'not_compared': 0, 'by_history': 1})
            self.assertEqual(plugin['history']['outcome'], 'history')


if __name__ == '__main__':
    unittest.main()
