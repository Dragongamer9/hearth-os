"""Hearth apps (pure Rust)'s run job (hearth-apps-rust.yml) ran out of its 70 minutes on every full run from Dec 9
(it reached settings-pers-acc, with ~25 minutes of pictures files still to go; nothing hung). The pictures files now
run in three shards; these checks keep the split whole and its timing notes right (red flag 23).
"""
import pathlib
import re
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
WF = (ROOT / '.github/workflows/hearth-apps-rust.yml').read_text()
SH = (ROOT / '.github/scripts/hearth-apps-rust-test.sh').read_text()
SHOTS = ROOT / '.github/scripts/hearth-apps-rust-shots.d'


class Shards(unittest.TestCase):
    def test_three_shards_one_for_only_runs(self):
        self.assertIn("shard: ${{ fromJSON(inputs.only == '' && '[1, 2, 3]' || '[1]') }}", WF)
        self.assertIn('HEARTH_SHARD: ${{ matrix.shard }}/', WF)
        self.assertIn('[ $(( ${shot_at[$shot_anchor]:-0} % shard_n )) = $((shard_k - 1)) ] || continue', SH)

    def test_shards_pictures_merged_for_the_pictures_jobs(self):
        self.assertIn('actions/upload-artifact/merge@v4', WF)
        self.assertIn('pattern: hearth-apps-rust-shots-*', WF)
        for job in ('pictures', 'pictures-2', 'pictures-3'):
            self.assertRegex(WF, r'  %s:\n    needs: gather\n' % re.escape(job))
        self.assertNotIn('needs.run.outputs', WF)

    def test_measured_and_final_checks_only_in_shard_one(self):
        self.assertIn('if [ -z "$ONLY" ] && [ "$shard_k" = 1 ]; then', SH)
        self.assertIn('[ "$shard_k" = 1 ] || { kill %1 2>/dev/null; exit 0; }', SH)

    def test_no_shots_file_clobbers_the_loop(self):
        # the loop's own names (a file's f and run()'s t0 broke the timing notes: "-1797467774964s")
        for f in SHOTS.glob('*.sh'):
            t = f.read_text()
            for v in ('shot_f', 'shot_i', 'shot_t0', 'shot_name', 'shot_anchor', 'shot_at', 'shard_k', 'shard_n', 'shard_kn'):
                self.assertNotRegex(t, r'(^|[\s;(])%s=' % v, '%s sets %s, the pictures loop\'s own' % (f.name, v))
        self.assertIn('echo "$shot_name $((SECONDS - shot_t0))s" >> /tmp/shots-times', SH)

    def test_inside_base_is_debian(self):
        self.assertIn("os-bases/peppermint/Containerfile", WF.split("  inside-base:")[1].split("\n\n")[0])

    def test_files_that_need_another_stay_with_it(self):
        self.assertIn('settings-zgame-mode|settings-zlabwc) shot_anchor=settings-system', SH)
        self.assertIn('zz-scale) shot_anchor=helper', SH)
        for n in ('settings-system', 'settings-zgame-mode', 'settings-zlabwc', 'helper', 'zz-scale'):
            self.assertTrue((SHOTS / (n + '.sh')).exists(), n)


if __name__ == '__main__':
    unittest.main()
