//! Axe des valeurs : bornes et graduations rondes.

/// Graduations régulières qui couvrent `min..max`, sur des nombres ronds.
pub(crate) struct Scale {
    pub min: f64,
    pub max: f64,
    pub step: f64,
}

impl Scale {
    /// `target` : nombre d'intervalles voulu, à peu près.
    pub fn new(min: f64, max: f64, target: usize) -> Self {
        let (min, max) = match (min, max) {
            _ if !min.is_finite() || !max.is_finite() || min > max => (0.0, 1.0),
            // Une seule valeur : lui laisser de la place des deux côtés.
            _ if min == max => (min.min(0.0), if max > 0.0 { max } else if max == 0.0 { 1.0 } else { 0.0 }),
            m => m,
        };
        let raw = (max - min) / target.max(1) as f64;
        let power = 10f64.powf(raw.log10().floor());
        let step = [1.0, 2.0, 2.5, 5.0, 10.0].into_iter().map(|m| m * power).find(|s| *s >= raw * 0.999).unwrap_or(raw);
        Self { min: (min / step).floor() * step, max: (max / step).ceil() * step, step }
    }

    pub fn ticks(&self) -> impl Iterator<Item = f64> + '_ {
        let n = ((self.max - self.min) / self.step).round() as i64;
        (0..=n).map(|i| {
            let v = self.min + i as f64 * self.step;
            // « -0 » et les restes de calcul près de zéro.
            if v.abs() < self.step * 1e-9 { 0.0 } else { v }
        })
    }

    /// Place de `v`, de 0 (en bas) à 1.
    pub fn at(&self, v: f64) -> f64 {
        (v - self.min) / (self.max - self.min)
    }
}

/// Nombre lisible : milliers séparés par une espace fine, trois chiffres
/// significatifs au moins, sans zéros inutiles ; « 1.2 M » à partir du million.
pub fn format_number(v: f64) -> String {
    let (v, unit) = match v.abs() {
        a if a >= 1e9 => (v / 1e9, "\u{202f}G"),
        a if a >= 1e6 => (v / 1e6, "\u{202f}M"),
        _ => (v, ""),
    };
    let digits = match v.abs() {
        a if a >= 100.0 || a == 0.0 => 0,
        a if a >= 1.0 => 2,
        a => (2.0 - a.log10().floor()).clamp(2.0, 9.0) as usize,
    };
    let s = format!("{v:.digits$}");
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.') } else { &s };
    let (sign, s) = s.strip_prefix('-').map_or(("", s), |r| ("-", r));
    let (int, dec) = s.split_once('.').map_or((s, None), |(i, d)| (i, Some(d)));
    let mut out = String::from(if int == "0" && dec.is_none() { "" } else { sign });
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            out.push('\u{202f}');
        }
        out.push(c);
    }
    if let Some(d) = dec {
        out.push('.');
        out += d;
    }
    out + unit
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_are_round_and_cover_the_data() {
        for (min, max) in [(0.0, 97.0), (-3.2, 8.1), (0.001, 0.0042), (1e6, 7.3e6), (5.0, 5.0), (0.0, 0.0), (-4.0, -4.0)] {
            let s = Scale::new(min, max, 5);
            assert!(s.min <= min && s.max >= max, "{min} {max}");
            let n = s.ticks().count();
            assert!((2..=8).contains(&n), "{min} {max} : {n}");
        }
        assert_eq!(Scale::new(0.0, 97.0, 5).ticks().collect::<Vec<_>>(), [0.0, 20.0, 40.0, 60.0, 80.0, 100.0]);
        assert_eq!(Scale::new(f64::MAX, f64::MIN, 5).max, 1.0, "aucune donnée");
    }

    #[test]
    fn numbers_are_readable() {
        for (v, s) in [(0.0, "0"), (12.5, "12.5"), (1234567.0, "1.23\u{202f}M"), (12345.0, "12\u{202f}345"), (-1500.0, "-1\u{202f}500"), (0.00123, "0.00123"), (-0.0, "0"), (3.0, "3")] {
            assert_eq!(format_number(v), s);
        }
    }
}
