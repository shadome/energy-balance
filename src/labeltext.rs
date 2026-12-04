//! Reads a nutrition table from text the phone copied out of a photo (Google Lens on Android, Live Text
//! on iPhone): the values per 100 g or 100 ml, in French, English, German, Italian, Spanish or Dutch.
//! The copy may run row by row ("Glucides 60 g") or column by column (all the names, then all the
//! numbers); both are handled. Values per portion, %RI and "of which" rows are skipped.

/// What was found. `per` follows `model::NUTR_KEYS`: kcal, protein, fibre.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub per: [Option<f64>; 3],
    /// The table is per 100 ml.
    pub ml: bool,
    /// The size of one portion in g or ml, when printed.
    pub portion: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Key {
    Energy,
    Nutr(usize),
    /// A row whose number is not wanted (salt, sugars, saturates…): it still takes its number.
    Other,
}

const ENERGY: [&str; 7] = ["énergie", "energie", "energy", "valeur énergétique", "brennwert", "energia", "energía"];
/// Rows by name: the index in `per`, or None for a row the app does not keep (fat, carbohydrate), which
/// still takes its number so the values of a table copied column by column stay in line.
const WORDS: [(Option<usize>, &[&str]); 4] = [
    (None, &["matières grasses", "matieres grasses", "lipides", "graisses", "fat", "fett", "grassi", "grasas", "vetten"]),
    (None, &["glucides", "carbohydrate", "kohlenhydrate", "carboidrati", "hidratos de carbono", "koolhydraten", "glucide"]),
    (Some(2), &["fibres", "fibre", "fiber", "ballaststoffe", "fibra", "vezels"]),
    (Some(1), &["protéines", "proteines", "protein", "eiweiß", "eiweiss", "proteine", "proteínas", "eiwitten"]),
];
/// Sub-rows and rows we skip. Checked before the nutrients: "acides gras saturés" is not "fat".
const OTHER: [&str; 24] = [
    "dont", "of which", "davon", "di cui", "de las cuales", "waarvan", "satur", "sucre", "sugar", "zucker", "zuccheri",
    "azúcares", "suikers", "sel", "salt", "salz", "sale", "sal ", "zout", "sodium", "polyol", "amidon", "starch", "acides gras",
];

fn key_of(line: &str) -> Option<(Key, usize)> {
    let t = line.trim_start_matches(|c: char| !c.is_alphanumeric());
    for w in OTHER {
        if t.starts_with(w) {
            return Some((Key::Other, w.len()));
        }
    }
    for w in ENERGY {
        if let Some(i) = line.find(w) {
            return Some((Key::Energy, i + w.len()));
        }
    }
    for (k, words) in WORDS {
        for w in words {
            if let Some(i) = line.find(w) {
                return Some((k.map_or(Key::Other, Key::Nutr), i + w.len()));
            }
        }
    }
    for w in ["salt", "sel ", "sel\t", "salz", "sodium"] {
        if line.contains(w) {
            return Some((Key::Other, 0));
        }
    }
    None
}

/// The numbers of a line with what follows each one: (value, rest of the line after it).
fn numbers(s: &str) -> Vec<(f64, &str)> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() {
            let start = i;
            while i < b.len() && (b[i].is_ascii_digit() || ((b[i] == b'.' || b[i] == b',') && i + 1 < b.len() && b[i + 1].is_ascii_digit())) {
                i += 1;
            }
            // "1 046 kJ": a space before exactly three digits joins the groups.
            let mut txt = s[start..i].replace(',', ".");
            while i + 4 <= b.len() && b[i] == b' ' && b[i + 1..i + 4].iter().all(u8::is_ascii_digit) && b.get(i + 4).map_or(true, |c| !c.is_ascii_digit()) && !txt.contains('.') && txt.len() <= 3 {
                txt.push_str(&s[i + 1..i + 4]);
                i += 4;
            }
            if let Ok(v) = txt.parse::<f64>() {
                out.push((v, &s[i..]));
            }
        } else {
            i += 1;
        }
    }
    out
}

fn unit_after(rest: &str) -> &str {
    let r = rest.trim_start();
    for u in ["kcal", "kj", "mg", "µg", "ml", "g", "%"] {
        if r.starts_with(u) {
            return u;
        }
    }
    ""
}

/// kcal in an energy line: the number written before "kcal", or the second of "kJ/kcal 1046/250", or kJ ÷ 4.184.
fn energy(line: &str) -> Option<(f64, bool)> {
    let n = numbers(line);
    if let Some((v, _)) = n.iter().find(|(_, r)| unit_after(r) == "kcal") {
        return Some((*v, true));
    }
    let (kj, kcal) = (line.find("kj"), line.find("kcal"));
    if let (Some(a), Some(b)) = (kj, kcal) {
        if n.len() >= 2 && a < b {
            return Some((n[1].0, true));
        }
    }
    if let Some((v, _)) = n.iter().find(|(_, r)| unit_after(r) == "kj") {
        return Some(((v / 4.184 * 10.0).round() / 10.0, false));
    }
    if kcal.is_some() {
        return n.first().map(|(v, _)| (*v, true));
    }
    None
}

/// True when the line holds only numbers, units and signs: a value cell of a table copied column by column.
fn only_numbers(line: &str) -> bool {
    let mut t = line.to_string();
    for w in ["kcal", "kj", "mg", "µg", "ml", "traces", "trace", "g", "<", ">", "%", "/", "|", "(", ")", "~", "-", "*", ",", "."] {
        t = t.replace(w, " ");
    }
    t.chars().all(|c| c.is_ascii_digit() || c.is_whitespace()) && line.chars().any(|c| c.is_ascii_digit() || line.contains("trace"))
}

/// The value of a nutrient in what follows its name: the first number, or 0 for "traces".
fn first_value(rest: &str) -> Option<f64> {
    let cut = OTHER.iter().filter_map(|w| rest.find(w)).min().unwrap_or(rest.len());
    let rest = &rest[..cut];
    let n = numbers(rest);
    match n.first() {
        Some((v, _)) => Some(*v),
        None if rest.contains("trace") => Some(0.0),
        None => None,
    }
}

pub fn parse(text: &str) -> Found {
    let text = text.to_lowercase().replace(['\u{a0}', '\u{202f}', '\t'], " ");
    let mut f = Found::default();
    let has = |s: &str| text.contains(s);
    f.ml = (has("100 ml") || has("100ml")) && !(has("100 g") || has("100g"));
    let mut kcal_sure = false;
    let mut queue: std::collections::VecDeque<Key> = Default::default();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        // A portion size: "par portion (30 g)", "per serving of 25 g", "1 biscuit = 12,5 g".
        // Or a header naming the other column: "Pour 100 ml | par verre (250 ml)".
        let header = ["100 g", "100g", "100 ml", "100ml"].iter().any(|w| line.contains(w)) && key_of(line).is_none();
        // "par galette (7,5 g)", "per bar (25 g)", "pro Riegel (25 g)": a "per" word outside a nutrient row.
        let words = ["portion", "serving", "part ", "porzione", "porción", "biscuit", "tranche", "slice", "verre", "glass", "bol ", "bowl"];
        let per = ["par ", "per ", "pro ", "por ", "je "].iter().any(|w| line.starts_with(w) || line.contains(&format!(" {w}")));
        if f.portion.is_none() && key_of(line).is_none() && (header || per || words.iter().any(|w| line.contains(w))) {
            f.portion = numbers(line)
                .iter()
                .find(|(v, r)| *v != 100.0 && *v > 0.0 && matches!(unit_after(r), "g" | "ml"))
                .map(|(v, _)| *v);
        }
        let is_energy_cell = only_numbers(line) && (line.contains("kcal") || line.contains("kj"));
        match key_of(line) {
            Some((Key::Energy, _)) | None if line.contains("kcal") || line.contains("kj") => {
                if let Some((v, sure)) = energy(line) {
                    if f.per[0].is_none() || (sure && !kcal_sure) {
                        f.per[0] = Some(v);
                        kcal_sure = sure;
                    }
                    if queue.front() == Some(&Key::Energy) && (sure || is_energy_cell) {
                        queue.pop_front();
                    }
                } else if key_of(line).is_some() {
                    queue.push_back(Key::Energy);
                }
            }
            Some((Key::Energy, _)) => queue.push_back(Key::Energy),
            Some((Key::Nutr(k), at)) => match first_value(&line[at..]) {
                Some(v) if f.per[k].is_none() => f.per[k] = Some(v),
                Some(_) => {}
                None => queue.push_back(Key::Nutr(k)),
            },
            Some((Key::Other, _)) => {
                if numbers(line).is_empty() && !line.contains("trace") {
                    queue.push_back(Key::Other);
                }
            }
            None if only_numbers(line) => {
                // Column by column: this number belongs to the oldest name still waiting. An energy name
                // waits for a kJ/kcal cell, so a plain number then is a header such as "100 g".
                match queue.front() {
                    Some(Key::Energy) | None => {}
                    Some(_) => {
                        if let Some(Key::Nutr(i)) = queue.pop_front() {
                            if f.per[i].is_none() {
                                f.per[i] = first_value(line);
                            }
                        }
                    }
                }
            }
            None => {}
        }
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vals(f: &Found) -> [Option<f64>; 3] {
        f.per
    }

    #[test]
    fn french_rows() {
        let t = "Valeurs nutritionnelles moyennes Pour 100 g Par portion (30 g) %AR*
Énergie 1 046 kJ / 250 kcal 314 kJ / 75 kcal 4%
Matières grasses 12 g 3,6 g 17%
dont acides gras saturés 1,5 g 0,5 g 8%
Glucides 30,5 g 9,2 g 12%
dont sucres 21 g 6,3 g 23%
Fibres alimentaires 2,5 g 0,8 g
Protéines 5 g 1,5 g 3%
Sel 0,4 g 0,12 g 2%";
        let f = parse(t);
        assert_eq!(vals(&f), [Some(250.0), Some(5.0), Some(2.5)]);
        assert_eq!(f.portion, Some(30.0));
        assert!(!f.ml);
    }

    #[test]
    fn english_kj_only_and_traces() {
        let t = "Nutrition per 100ml\nEnergy 180kJ\nFat traces\nof which saturates 0g\nCarbohydrate 10.4g\nof which sugars 10.4g\nProtein 0.7g\nSalt 0g";
        let f = parse(t);
        assert_eq!(vals(&f), [Some(43.0), Some(0.7), None]);
        assert!(f.ml);
    }

    #[test]
    fn column_by_column() {
        // Google Lens often copies a table one column at a time.
        let t = "Valeurs nutritionnelles\npour 100 g\nÉnergie\nMatières grasses\ndont acides gras saturés\nGlucides\ndont sucres\nFibres\nProtéines\nSel\n1046 kJ\n250 kcal\n12 g\n1,5 g\n30,5 g\n21 g\n2,5 g\n5 g\n0,4 g";
        let f = parse(t);
        assert_eq!(vals(&f), [Some(250.0), Some(5.0), Some(2.5)], "fat and carbs still take their numbers");
        assert_eq!(parse("pour 100 g\npar galette (7,5 g)\nénergie 381 kcal").portion, Some(7.5));
        assert_eq!(parse("Per 100g Per bar (25g)\nEnergy 450kcal").portion, Some(25.0));
    }

    #[test]
    fn merged_and_odd_lines() {
        let t = "Energie (kJ/kcal) 1569/375\nLipides 15 g dont saturés 9 g\nGlucides <0,5 g\nProtéines 26g\n1 tranche = 20 g";
        let f = parse(t);
        assert_eq!(vals(&f), [Some(375.0), Some(26.0), None]);
        assert_eq!(f.portion, Some(20.0));
        assert_eq!(parse("nothing useful here"), Found::default());
    }
}
