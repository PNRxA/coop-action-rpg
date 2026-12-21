#!/usr/bin/env python3
"""Tests for measure.py: the seam / silence detectors on synthetic signals, and every shipped
audio file inside its category's targets (python3 -m unittest tools/audiogen/test_measure.py;
needs ffmpeg)."""
import os, shutil, subprocess, sys, tempfile, unittest

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import measure as M  # noqa: E402


def write_wav(path, x):
    raw = np.ascontiguousarray(x, np.float32).tobytes()
    subprocess.run(["ffmpeg", "-y", "-v", "error", "-f", "f32le", "-ar", str(M.SR), "-ac", "1",
                    "-i", "-", "-c:a", "pcm_s16le", path], input=raw, check=True)


@unittest.skipUnless(shutil.which("ffmpeg"), "needs ffmpeg")
class Detectors(unittest.TestCase):
    def test_seam_of_a_clean_and_a_broken_loop(self):
        t = np.arange(M.SR) / M.SR
        clean = 0.5 * np.sin(2 * np.pi * 100 * t)            # whole periods: seamless
        broken = clean * np.linspace(0.05, 1.0, M.SR) + np.linspace(-0.4, 0.4, M.SR)
        self.assertLess(M.seam(clean)[0], 0.05)
        j, d = M.seam(broken)
        self.assertTrue(j > M.SEAM_JUMP_MAX or d > M.SEAM_DB_MAX)

    def test_seam_dip_of_a_quiet_intro_and_a_loop_start_past_it(self):
        # 20 s of steady "music" with a 1.5 s fade-in: looping back to the top dips the
        # level under the game's crossfade; looping back to 2 s does not.
        n = 20 * M.SR
        t = np.arange(n) / M.SR
        x = (0.4 * np.sin(2 * np.pi * 220 * t) * (1 + 0.1 * np.sin(2 * np.pi * 2 * t))).astype(np.float32)
        x[:int(1.5 * M.SR)] *= np.linspace(0.0, 1.0, int(1.5 * M.SR))
        end = 18.0
        base = M.dip_baseline(x, end)
        self.assertGreater(M.seam_dip(x, end, 0.0) - base, M.SEAM_DIP_DB_MAX)
        self.assertLess(M.seam_dip(x, end, 2.0) - base, 1.0)

    def test_every_looping_track_is_checked_for_dips(self):
        # Every music track is measured at its manifest loop points (start and end).
        ends, starts = M.music_loop_ends(), M.music_loop_starts()
        self.assertTrue(ends)
        for name, end in ends.items():
            self.assertIsNotNone(end, name)
            self.assertLess(starts.get(name, 0.0), end - 10.0, name)

    def test_fix_trims_silence_and_crossfades(self):
        d = tempfile.mkdtemp()
        try:
            os.makedirs(os.path.join(d, "sfx", "ui"))
            os.makedirs(os.path.join(d, "sfx", "player"))
            t = np.arange(M.SR // 2) / M.SR
            one = np.concatenate([np.zeros(M.SR // 10), 0.9 * np.sin(2 * np.pi * 440 * t)])
            p1 = os.path.join(d, "sfx", "ui", "blip.wav")
            write_wav(p1, one)
            loop = 0.9 * np.sin(2 * np.pi * 220.5 * np.arange(2 * M.SR) / M.SR) * np.linspace(1, 0.05, 2 * M.SR)
            p2 = os.path.join(d, "sfx", "player", "hum_loop.wav")
            write_wav(p2, loop)
            old = M.AUDIO
            M.AUDIO = d
            try:
                r1, r2 = M.measure(p1), M.measure(p2)
                self.assertGreater(r1["lead_silence"], 0.09)
                self.assertTrue(r2["outliers"])
                M.fix(p1, r1)
                M.fix(p2, r2)
                self.assertLess(M.measure(p1)["lead_silence"], 0.01)
                r2 = M.measure(p2)
                self.assertLess(r2["seam_db"], M.SEAM_DB_MAX)
            finally:
                M.AUDIO = old
        finally:
            shutil.rmtree(d)


@unittest.skipUnless(shutil.which("ffmpeg"), "needs ffmpeg")
class Shipped(unittest.TestCase):
    def test_every_file_is_inside_its_targets(self):
        bad = []
        for p in M.files([]):
            r = M.measure(p)
            if r["outliers"] and r["file"] not in M.ACCEPTED:
                bad.append(f"{r['file']}: {'; '.join(r['outliers'])}")
        self.assertEqual(bad, [], "\n" + "\n".join(bad))


if __name__ == "__main__":
    unittest.main()
