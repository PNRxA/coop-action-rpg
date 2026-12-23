#!/usr/bin/env python3
"""Tests for measure.py: the seam / silence / pitch detectors on synthetic signals, every shipped
audio file inside its category's targets, the playable instruments and their tunes (python3 -m unittest tools/audiogen/test_measure.py;
needs ffmpeg)."""
import os, shutil, subprocess, sys, tempfile, unittest

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import instruments as I  # noqa: E402
import measure as M  # noqa: E402
import render_tune as T  # noqa: E402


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


class PitchEstimator(unittest.TestCase):
    """The estimator on signals of known pitch, off the tempered notes on purpose."""

    def t(self, dur=1.1):
        return np.arange(int(dur * M.SR)) / M.SR

    def close(self, x, f, harmonics=5):
        self.assertLess(abs(M.cents(M.pitch(x, harmonics), f)), 1.0, f"{f} Hz")

    def test_harmonic_tones(self):
        t = self.t()
        for f in (130.0, 131.7, 263.3, 444.4, 1055.0, 2101.0, 2210.0):
            x = sum(np.sin(2 * np.pi * f * h * t + h) / h for h in range(1, 9) if f * h < 20000)
            self.close(x, f)

    def test_weak_fundamental_keeps_its_octave(self):
        t = self.t()
        self.close(sum(a * np.sin(2 * np.pi * 147.3 * h * t) for h, a in ((1, 0.2), (2, 1), (3, 0.8), (4, 0.5))), 147.3)

    def test_decaying_stiff_string(self):
        t = self.t()
        x = sum(np.sin(2 * np.pi * 197.1 * h * np.sqrt((1 + 5e-5 * h * h) / (1 + 5e-5)) * t) / h
                * np.exp(-2.5 * h * t) for h in range(1, 12))
        self.close(x, 197.1, 3)

    def test_vibrato_and_noise(self):
        f, n = 329.0, self.t(1.0)
        phase = 2 * np.pi * f * n - f * 0.0064 / 6 * np.cos(2 * np.pi * 6 * n)
        x = np.sin(phase) + 0.3 * np.sin(2 * phase)
        self.close(x + 0.03 * np.random.RandomState(1).standard_normal(len(x)), f)

    def test_inharmonic_bar_reads_the_lowest_mode(self):
        t = self.t()
        x = sum(a * np.sin(2 * np.pi * 311.0 * r * t) * np.exp(-3 * r * t)
                for r, a in ((1, 1), (2.756, 0.6), (3.98, 1.5)))
        self.close(x, 311.0, 1)

    def test_a_mistuned_note_is_seen(self):
        t = self.t()
        f = 220.0 * 2 ** (7 / 1200)
        self.assertAlmostEqual(M.cents(M.pitch(np.sin(2 * np.pi * f * t) + 0.5 * np.sin(4 * np.pi * f * t)), 220.0), 7.0, delta=0.5)

    def test_note_loudness_of_a_full_scale_sine(self):
        # BS.1770: 0 dBFS at 997 Hz in one channel reads -3.01 LUFS.
        self.assertAlmostEqual(M.note_loudness(np.sin(2 * np.pi * 997 * self.t())), -3.01, delta=0.05)

    def test_start_times(self):
        t = self.t(0.5)
        late = np.sin(2 * np.pi * 300 * t) * np.clip((t - 0.02) / 0.1, 0, 1)
        first, half = M.start_times(late, "hold")
        self.assertGreater(first, 0.02)
        self.assertAlmostEqual(half, 0.07, delta=0.01)


class Instruments(unittest.TestCase):
    def test_shipped_samples(self):
        # Tuning (each and between instruments), start, loop, loudness, peak, manifest, ranges.
        rows, bad = M.check_instruments()
        self.assertEqual(bad, [], "\n" + "\n".join(bad))
        man = M.load_instruments()
        self.assertEqual({k: (v["kind"], v["base"]) for k, v in man.items()},
                         {k: v[:2] for k, v in I.INSTRUMENTS.items()})
        self.assertEqual([s["midi"] for s in man["drum"]["samples"]], list(range(7)))
        size = sum(os.path.getsize(M.res_path(s["path"])) for v in man.values() for s in v["samples"])
        self.assertLess(size, 9e6)

    def test_a_loop_one_sample_short_is_caught(self):
        d = tempfile.mkdtemp()
        try:
            x, (a, b) = M.read_wav(os.path.join(M.INSTRUMENT_DIR, "fiddle", "fiddle_48.wav"))
            p = os.path.join(d, "x.wav")
            for end, clean in ((b, True), (b - 1, False), (b - 40, False)):
                with open(p, "wb") as f:
                    f.write(I.wav_bytes(np.round(x * 32768).astype("<i2"), (a, end), 48))
                self.assertEqual(not M.measure_note("fiddle", "hold", 48, p)["problems"], clean, end)
        finally:
            shutil.rmtree(d)

    def test_files_are_what_the_script_renders(self):
        # A few of each kind; `instruments.py --check` does them all.
        for name, key in (("lute", 60), ("whistle", 72), ("fiddle", 48), ("bars", 96), ("bellows", 84),
                          ("drum", 5), ("metronome", 0)):
            state = I.compare(os.path.join(I.OUT, name, f"{name}_{key}.wav"), I.render(name, key))
            self.assertIn(state, ("same", "rounding"), f"{name}_{key}")


class Tunes(unittest.TestCase):
    def test_every_tune_is_playable_and_works_as_a_round(self):
        tunes = T.load_tunes()
        self.assertEqual(len(tunes), 8)
        for t in tunes.values():
            self.assertEqual(T.tune_problems(t), [], t["id"])

    def test_the_round_check_hears_a_clash(self):
        # C for a bar, then D: a second against itself one bar later.
        r = T.round_report({"bars": 2, "notes": [[0, 4, 5], [4, 4, 6]]})
        self.assertEqual((r["strong"], r["weak"]), (2, 2))


if __name__ == "__main__":
    unittest.main()
