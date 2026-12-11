/// Cantidad de bytes con formato IEC (KiB, MiB, GiB…).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct ByteSize(pub u64);

impl ByteSize {
    const UNITS: [&'static str; 6] = ["KiB", "MiB", "GiB", "TiB", "PiB", "EiB"];

    /// Un decimal por debajo de 100 y ninguno a partir de ahí: `1,4 GiB`, `340 MiB`, `512 B`.
    pub fn format(self, decimal_separator: char) -> String {
        if self.0 < 1024 {
            return format!("{} B", self.0);
        }
        let mut value = self.0 as f64 / 1024.;
        let mut unit = 0;
        // 1023,5 ya se mostraría como «1024»: pasa a la unidad siguiente.
        while value >= 1023.5 && unit + 1 < Self::UNITS.len() {
            value /= 1024.;
            unit += 1;
        }
        let number = if value < 99.95 {
            format!("{value:.1}").replace('.', &decimal_separator.to_string())
        } else {
            format!("{value:.0}")
        };
        format!("{number} {}", Self::UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_iec_units_with_the_given_separator() {
        for (bytes, expected) in [
            (0, "0 B"),
            (1023, "1023 B"),
            (1024, "1,0 KiB"),
            (1536, "1,5 KiB"),
            (340 << 20, "340 MiB"),
            ((1 << 20) - 1, "1,0 MiB"),
            (1_503_238_554, "1,4 GiB"),
            (u64::MAX, "16,0 EiB"),
        ] {
            assert_eq!(ByteSize(bytes).format(','), expected);
        }
        assert_eq!(ByteSize(1536).format('.'), "1.5 KiB");
    }
}
