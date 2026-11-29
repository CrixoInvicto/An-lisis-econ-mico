use unicode_normalization::UnicodeNormalization;

/// Normaliza texto para comparar: minúsculas, sin tildes y con espacios simples.
pub fn normalize(s: &str) -> String {
    let no_accents: String = s.nfd().filter(|c| !('\u{0300}'..='\u{036f}').contains(c)).collect();
    no_accents.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Formatea céntimos como "1.234,56 €" (formato español).
pub fn format_eur(cents: i64) -> String {
    let neg = cents < 0;
    let abs = cents.unsigned_abs();
    let euros = abs / 100;
    let dec = abs % 100;
    let digits = euros.to_string();
    let mut grouped = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push('.');
        }
        grouped.push(ch);
    }
    format!("{}{},{:02} €", if neg { "-" } else { "" }, grouped, dec)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normaliza_tildes_y_espacios() {
        assert_eq!(normalize("  Categoría   Vehículo "), "categoria vehiculo");
        assert_eq!(normalize("FISIO"), "fisio");
    }

    #[test]
    fn formatea_euros() {
        assert_eq!(format_eur(123456), "1.234,56 €");
        assert_eq!(format_eur(-5), "-0,05 €");
        assert_eq!(format_eur(100000000), "1.000.000,00 €");
    }
}
