"""What the sound tools share: reading and writing clips, measuring them, and the pieces a
sound is built from (cuts, fades, filters, pitch, saturation, a small room). Mono floats at
44.1 kHz throughout; stereo only where a bed is made."""

import subprocess
from pathlib import Path

import numpy as np
from scipy import signal

RATE = 44_100


def load(path, stereo=False, start=0.0, length=None):
    """A clip as floats at RATE: `(n,)`, or `(n, 2)` in stereo; all of it, or `length`
    seconds from `start`."""
    cut = ["-ss", str(start)] * (start > 0) + ["-t", str(length)] * (length is not None)
    raw = subprocess.run(["ffmpeg", "-v", "error", *cut, "-i", str(path), "-f", "f32le", "-ac", "2" if stereo else "1", "-ar", str(RATE), "-"],
                         capture_output=True, check=True).stdout
    sound = np.frombuffer(raw, dtype=np.float32).astype(np.float64)
    return sound.reshape(-1, 2) if stereo else sound


def save(path, sound, quality=5):
    """Writes Ogg Vorbis (`quality` 0 to 10; 5 is about 80 kbit/s in mono)."""
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    channels = 1 if sound.ndim == 1 else sound.shape[1]
    # Bit-exact, untagged and with a fixed stream number, so the same recipe writes the same file.
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ac", str(channels), "-ar", str(RATE), "-i", "-", "-map_metadata", "-1",
                    "-fflags", "+bitexact", "-flags:a", "+bitexact", "-serial_offset", "1", "-c:a", "libvorbis", "-q:a", str(quality), str(path)],
                   input=np.clip(sound, -1, 1).astype(np.float32).tobytes(), check=True)


def db(x):
    return 20 * np.log10(np.maximum(x, 1e-9))


def gain(decibels):
    return 10 ** (decibels / 20)


def seconds(t):
    return max(int(round(t * RATE)), 0)


# -- Measuring ---------------------------------------------------------------------------


def loudest(sound, window=0.05):
    """RMS of the loudest `window` seconds: how the game's tests measure a clip."""
    power = sound**2 if sound.ndim == 1 else (sound**2).mean(axis=1)
    n = min(seconds(window), len(power))
    if n == 0:
        return 0.0
    total = np.concatenate([[0.0], np.cumsum(power)])
    return float(np.sqrt(max((total[n:] - total[:-n]).max() / n, 0.0)))


def k_weighted(sound):
    """The sound as the ear weighs it (ITU-R BS.1770's two filters, at 44.1 kHz)."""
    shelf = signal.lfilter([1.53084, -2.65097, 1.16907], [1.0, -1.66364, 0.71260], sound, axis=0)
    return signal.lfilter([1.0, -2.0, 1.0], [1.0, -1.98912, 0.98914], shelf, axis=0)


def lufs(sound):
    """Momentary loudness at its loudest, LUFS over 400 ms (all of a shorter clip, padded)."""
    weighted = k_weighted(np.concatenate([sound, np.zeros((max(seconds(0.4) - len(sound), 0),) + sound.shape[1:])]))
    return float(-0.691 + 20 * np.log10(max(loudest(weighted, 0.4), 1e-9)))


def centroid(sound):
    """Where its weight sits in pitch, Hz."""
    spectrum = np.abs(np.fft.rfft(sound)) ** 2
    pitch = np.fft.rfftfreq(len(sound), 1 / RATE)
    return float((spectrum * pitch).sum() / max(spectrum.sum(), 1e-12))


def bands(sound):
    """Its energy in dB under the whole: sub (<120), body (120-500), middle (500-2k),
    presence (2k-6k), air (>6k)."""
    spectrum = np.abs(np.fft.rfft(sound)) ** 2
    pitch = np.fft.rfftfreq(len(sound), 1 / RATE)
    whole = max(spectrum.sum(), 1e-12)
    return [float(10 * np.log10(max(spectrum[(pitch >= lo) & (pitch < hi)].sum() / whole, 1e-9))) for lo, hi in ((0, 120), (120, 500), (500, 2000), (2000, 6000), (6000, 30000))]


def envelope(sound, window=0.002):
    n = max(seconds(window), 1)
    power = np.convolve(sound**2, np.ones(n) / n, mode="same")
    return np.sqrt(np.maximum(power, 0))


def attack_ms(sound):
    """Milliseconds from a tenth of its peak to its peak."""
    level = envelope(sound, 0.001)
    top = int(level.argmax())
    start = np.nonzero(level[: top + 1] < level[top] * 0.1)[0]
    return (top - (start[-1] if len(start) else 0)) / RATE * 1000


def hits(sound, apart=0.12, over=9.0, least=0.03):
    """Where separate hits start (samples), by jumps of `over` dB in the envelope, at least
    `apart` seconds from one another and `least` of the loudest."""
    level = envelope(sound, 0.004)[:: seconds(0.002)]
    if len(level) < 8:
        return [0]
    before = signal.lfilter(np.ones(10) / 10, 1, level)
    before = np.concatenate([np.full(5, before[0]), before[:-5]])
    jump = db(level + 1e-5) - db(before + 1e-5)
    found, last = [], -(10**9)
    for i in np.nonzero((jump > over) & (level > least * level.max()))[0]:
        if (i - last) * 0.002 > apart:
            found.append(max(int(i) * seconds(0.002) - seconds(0.006), 0))
        last = i
    return found or [0]


# -- Shaping -----------------------------------------------------------------------------


def fade(sound, start=0.001, end=0.02):
    sound = sound.copy()
    a, b = min(seconds(start), len(sound)), min(seconds(end), len(sound))
    shape = (slice(None),) + (None,) * (sound.ndim - 1)
    if a:
        sound[:a] *= np.linspace(0, 1, a)[shape]
    if b:
        sound[-b:] *= (np.linspace(1, 0, b) ** 2)[shape]
    return sound


def highpass(sound, hz, order=2):
    return signal.sosfilt(signal.butter(order, hz, "high", fs=RATE, output="sos"), sound, axis=0)


def lowpass(sound, hz, order=2):
    return signal.sosfilt(signal.butter(order, min(hz, RATE * 0.47), "low", fs=RATE, output="sos"), sound, axis=0)


def bandpass(sound, low, high, order=2):
    return highpass(lowpass(sound, high, order), low, order)


def bell(sound, hz, decibels, q=1.0):
    """Lifts or cuts round `hz` (an RBJ peaking filter)."""
    a, w = 10 ** (decibels / 40), 2 * np.pi * hz / RATE
    alpha, c = np.sin(w) / (2 * q), np.cos(w)
    b0, b1, b2, a0, a1, a2 = 1 + alpha * a, -2 * c, 1 - alpha * a, 1 + alpha / a, -2 * c, 1 - alpha / a
    return signal.lfilter([b0 / a0, b1 / a0, b2 / a0], [1, a1 / a0, a2 / a0], sound, axis=0)


def pitched(sound, ratio):
    """Played `ratio` times as fast (and as high)."""
    if abs(ratio - 1) < 1e-3:
        return sound
    n = max(int(len(sound) / ratio), 8)
    if ratio > 1:
        sound = lowpass(sound, 20_000 / ratio)
    at = np.arange(n) * ratio
    if sound.ndim == 2:
        return np.stack([np.interp(at, np.arange(len(sound)), sound[:, c]) for c in range(2)], axis=1)
    return np.interp(at, np.arange(len(sound)), sound)


def stretched(sound, factor):
    """`factor` times as long at the same pitch."""
    if abs(factor - 1) < 1e-2:
        return sound
    out = subprocess.run(["ffmpeg", "-v", "error", "-f", "f32le", "-ac", "1", "-ar", str(RATE), "-i", "-", "-af", f"rubberband=tempo={1 / factor}:transients=crisp",
                          "-f", "f32le", "-"], input=sound.astype(np.float32).tobytes(), capture_output=True, check=True).stdout
    return np.frombuffer(out, dtype=np.float32).astype(np.float64)


def decay(sound, after, over):
    """Lets it ring as it is for `after` seconds, then dies away 60 dB over `over`."""
    t = np.maximum(np.arange(len(sound)) / RATE - after, 0)
    return sound * 10 ** (-3 * t / max(over, 1e-3))


def drive(sound, amount):
    """Saturated: louder for its peak, and glued into one sound."""
    if amount <= 0:
        return sound
    peak = np.abs(sound).max() + 1e-9
    k = 1 + amount
    return np.tanh(sound / peak * k) / np.tanh(k) * peak


def quietened(sound, floor_seconds=0.15, strength=1.0):
    """Hiss taken away: each band turned down by how little it stands over the recording's
    quietest `floor_seconds` (a plain spectral gate, gentle enough not to warble)."""
    if len(sound) < 4096 or strength <= 0:
        return sound
    _, _, spec = signal.stft(sound, RATE, nperseg=1024, noverlap=768)
    level = np.abs(spec)
    frames = max(int(floor_seconds * RATE / 256), 3)
    order = np.argsort(level.sum(axis=0))[:frames]
    noise = level[:, order].mean(axis=1, keepdims=True) * 1.6
    keep = np.clip(1 - strength * (noise / np.maximum(level, 1e-9)) ** 1.5, 0.05, 1)
    keep = signal.lfilter(np.ones(3) / 3, 1, keep, axis=0)
    _, out = signal.istft(spec * keep, RATE, nperseg=1024, noverlap=768)
    return out[: len(sound)]


def room(sound, wet=0.15, size=0.25, bright=4500, seed=1):
    """A short, dark room round it (noise dying away over `size` seconds)."""
    rng = np.random.default_rng(seed)
    n = seconds(size)
    tail = rng.standard_normal(n) * 10 ** (-3 * np.arange(n) / n)
    tail[: seconds(0.004)] = 0
    tail = lowpass(tail, bright)
    tail /= np.sqrt((tail**2).sum())
    out = np.concatenate([sound, np.zeros(n)])
    return out + wet * signal.fftconvolve(out, tail)[: len(out)]


def balance(sound, target, most=9.0, share=0.85):
    """Evened out towards `target`: the dB under the whole its sub, body, middle, presence and
    air should lie at (see `bands`), none moved by more than `most`. What a recording lacks
    altogether is not made up."""
    now = bands(sound)
    n = len(sound) + seconds(0.25)
    spectrum = np.fft.rfft(sound, n)
    pitch = np.maximum(np.fft.rfftfreq(n, 1 / RATE), 1.0)
    centres = np.log2([75, 245, 1000, 3460, 9800])
    moves = np.clip((np.array(target) - np.array(now)) * share, -most, most)
    moves = np.where(np.array(now) < -45, np.minimum(moves, 0), moves)
    return np.fft.irfft(spectrum * gain(np.interp(np.log2(pitch), centres, moves)), n)[: len(sound)]


def level_to(sound, rms, peak=0.82):
    """Brought to `rms` over its loudest 50 ms, its peaks rounded off under `peak`. A click
    that would be bent much to be so loud is let be softer instead (by up to 2 dB): its edge is
    what is heard of it."""
    sound = sound / max(loudest(sound), 1e-9)
    rms = min(rms, max(1.6 * peak / max(np.abs(sound).max(), 1e-9), 0.78 * rms))
    sound = sound * rms
    for _ in range(6):
        if np.abs(sound).max() <= peak:
            break
        over = np.abs(sound) > peak * 0.6
        knee = peak * 0.6
        sound = np.where(over, np.sign(sound) * (knee + (peak - knee) * np.tanh((np.abs(sound) - knee) / (peak - knee))), sound)
        sound = sound * rms / max(loudest(sound), 1e-9)
    top = np.abs(sound).max()
    return sound if top <= peak else sound * peak / top
