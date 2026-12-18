//! Small DSP helpers: interpolation, test signals, cross-correlation.

/// 4-point, 3rd-order Hermite interpolation between `x0` and `x1` at fraction `t` (0..1).
#[inline]
pub fn hermite(xm1: f32, x0: f32, x1: f32, x2: f32, t: f32) -> f32 {
    let c0 = x0;
    let c1 = 0.5 * (x1 - xm1);
    let c2 = xm1 - 2.5 * x0 + 2.0 * x1 - 0.5 * x2;
    let c3 = 0.5 * (x2 - xm1) + 1.5 * (x0 - x1);
    ((c3 * t + c2) * t + c1) * t + c0
}

/// Exponential sine sweep with short fades — a sharp, easy-to-find correlation peak.
pub fn chirp(rate: u32, seconds: f32, f0: f32, f1: f32, amp: f32) -> Vec<f32> {
    let n = (rate as f32 * seconds) as usize;
    let k = (f1 / f0).ln();
    let fade = (rate as f32 * 0.005) as usize;
    (0..n)
        .map(|i| {
            let t = i as f32 / rate as f32;
            let phase = 2.0 * std::f32::consts::PI * f0 * seconds / k * ((t / seconds * k).exp() - 1.0);
            let env = if i < fade {
                i as f32 / fade as f32
            } else if i + fade > n {
                (n - i) as f32 / fade as f32
            } else {
                1.0
            };
            amp * env * phase.sin()
        })
        .collect()
}

/// Short beep used by the "Identify" button.
pub fn beep(rate: u32, seconds: f32, freq: f32, amp: f32) -> Vec<f32> {
    let n = (rate as f32 * seconds) as usize;
    let fade = (rate as f32 * 0.02) as usize;
    (0..n)
        .map(|i| {
            let env = (i.min(n - i) as f32 / fade as f32).min(1.0);
            amp * env * (2.0 * std::f32::consts::PI * freq * i as f32 / rate as f32).sin()
        })
        .collect()
}

/// |cross-correlation| of `signal` against `template` for every lag where the template fits.
pub fn xcorr_abs(signal: &[f32], template: &[f32]) -> Vec<f32> {
    if signal.len() < template.len() {
        return Vec::new();
    }
    (0..=signal.len() - template.len())
        .map(|lag| {
            signal[lag..lag + template.len()]
                .iter()
                .zip(template)
                .map(|(a, b)| a * b)
                .sum::<f32>()
                .abs()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hermite_hits_endpoints() {
        assert_eq!(hermite(0.0, 1.0, 2.0, 3.0, 0.0), 1.0);
        assert!((hermite(0.0, 1.0, 2.0, 3.0, 1.0) - 2.0).abs() < 1e-6);
        assert!((hermite(0.0, 1.0, 2.0, 3.0, 0.5) - 1.5).abs() < 1e-6);
    }

    #[test]
    fn xcorr_finds_embedded_chirp() {
        let rate = 16_000;
        let c = chirp(rate, 0.1, 300.0, 6000.0, 0.5);
        let mut sig = vec![0.0f32; 20_000];
        for (i, v) in c.iter().enumerate() {
            sig[7_321 + i] += v;
        }
        let x = xcorr_abs(&sig, &c);
        let peak = x.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap().0;
        assert_eq!(peak, 7_321);
    }
}
