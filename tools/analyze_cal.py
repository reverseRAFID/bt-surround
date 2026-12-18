"""Inspect calibration recordings written by BT_CAL_DEBUG (raw little-endian f32 mono)."""
import sys, glob, os
import numpy as np

RATE = 48000
CHIRP_S, F0, F1 = 0.15, 300.0, 6000.0


def chirp(rate):
    n = int(rate * CHIRP_S)
    t = np.arange(n) / rate
    k = np.log(F1 / F0)
    ph = 2 * np.pi * F0 * CHIRP_S / k * (np.exp(t / CHIRP_S * k) - 1)
    return np.sin(ph).astype(np.float32)


tpl = chirp(RATE)
for path in sorted(glob.glob(os.path.join(sys.argv[1], "cal_round*.f32"))):
    x = np.fromfile(path, dtype="<f4")
    print(f"\n== {os.path.basename(path)}: {len(x)/RATE:.2f} s, peak |x| {np.abs(x).max():.3f}, rms {np.sqrt(np.mean(x**2)):.4f}")
    win = RATE // 20  # 50 ms
    env = np.sqrt(np.convolve(x**2, np.ones(win) / win, mode="valid"))[::win]
    print("  50ms RMS envelope (x1000):", " ".join(f"{v*1000:.0f}" for v in env))
    n = len(x) + len(tpl)
    c = np.abs(np.fft.irfft(np.fft.rfft(x, n) * np.conj(np.fft.rfft(tpl, n)), n)[: len(x) - len(tpl)])
    floor = np.median(c)
    # top peaks at least 100 ms apart
    order = np.argsort(c)[::-1]
    peaks = []
    for i in order:
        if all(abs(i - p) > RATE // 10 for p in peaks):
            peaks.append(i)
        if len(peaks) == 6:
            break
    print("  top xcorr peaks:", ", ".join(f"{p*1000/RATE:.0f} ms ({c[p]/floor:.0f}x)" for p in peaks))
