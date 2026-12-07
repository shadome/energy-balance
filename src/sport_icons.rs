//! Icons for activities, chosen in the activity's form (or guessed from its name for a new one) and shown
//! beside its name. All from Lucide (lucide-static 1.88.0), except yoga from Tabler Icons (3.55.0).
//!
//! Lucide:
//!
//! ISC License
//!
//! Copyright (c) 2026 Lucide Icons and Contributors
//!
//! Permission to use, copy, modify, and/or distribute this software for any
//! purpose with or without fee is hereby granted, provided that the above
//! copyright notice and this permission notice appear in all copies.
//!
//! THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
//! WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
//! MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR
//! ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
//! WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
//! ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
//! OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.
//!
//! Tabler Icons:
//!
//! MIT License
//!
//! Copyright (c) 2020-2026 Paweł Kuna
//!
//! Permission is hereby granted, free of charge, to any person obtaining a copy
//! of this software and associated documentation files (the "Software"), to deal
//! in the Software without restriction, including without limitation the rights
//! to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
//! copies of the Software, and to permit persons to whom the Software is
//! furnished to do so, subject to the following conditions:
//!
//! The above copyright notice and this permission notice shall be included in all
//! copies or substantial portions of the Software.
//!
//! THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
//! IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
//! FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
//! AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
//! LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
//! OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
//! SOFTWARE.

pub struct SportIcon {
    /// As kept in `activities.icon`.
    pub key: &'static str,
    pub label: &'static str,
    /// The inside of a 24 × 24 line drawing.
    pub svg: &'static str,
    /// Parts of an activity name that call for it, English and French.
    words: &'static [&'static str],
}

/// In the order the form offers them; a name is matched against them in this order too (table tennis before tennis).
pub const ICONS: &[SportIcon] = &[
    SportIcon { key: "bike", label: "Cycling", svg: r#"<path d="M12 17.5v-2.672a2 2 0 0 0-.586-1.414l-2.006-2.006a.5.5 0 0 1 .053-.754l3.116-2.337a.5.5 0 0 1 .716.123l1.113 1.67a2 2 0 0 0 1.664.89H17"/><circle cx="16" cy="5" r="1" fill="currentColor"/><circle cx="18.5" cy="17.5" r="3.5"/><circle cx="5.5" cy="17.5" r="3.5"/>"#, words: &["cycl", "bike", "vélo", "velo", "vtt", "spinning"] },
    SportIcon { key: "dumbbell", label: "Strength", svg: r#"<path d="M17.596 12.768a2 2 0 1 0 2.829-2.829l-1.768-1.767a2 2 0 0 0 2.828-2.829l-2.828-2.828a2 2 0 0 0-2.829 2.828l-1.767-1.768a2 2 0 1 0-2.829 2.829z"/><path d="m2.5 21.5 1.4-1.4"/><path d="m20.1 3.9 1.4-1.4"/><path d="M5.343 21.485a2 2 0 1 0 2.829-2.828l1.767 1.768a2 2 0 1 0 2.829-2.829l-6.364-6.364a2 2 0 1 0-2.829 2.829l1.768 1.767a2 2 0 0 0-2.828 2.829z"/><path d="m9.6 14.4 4.8-4.8"/>"#, words: &["strength", "weight", "muscu", "gym", "crossfit", "lifting", "renfo", "fitness"] },
    SportIcon { key: "badminton", label: "Badminton", svg: r#"<path d="m12 18-6-6-2.796 2.796a1 1 0 0 0 6 6z"/><path d="m19 10 2.316.772a1 1 0 0 1 .684.949v2.535a1 1 0 0 1-.713.958L12 18"/><path d="m3.204 14.796 6 6"/><path d="m6 12 2.786-9.287A1 1 0 0 1 9.744 2h2.535a1 1 0 0 1 .949.684L14 5"/><path d="m8 14 6-9h4a1 1 0 0 1 1 1v4l-9 6"/>"#, words: &["badminton"] },
    SportIcon { key: "table-tennis", label: "Table tennis", svg: r#"<path d="M20.925 15.271A9 9 0 0 0 6.636 4.636L4.775 6.497a6 6 0 0 0 0 8.486l.267.267a.5.5 0 0 1 0 .707l-2.416 2.416a1 1 0 1 0 3.001 3l2.42-2.422a.5.5 0 0 1 .708 0l.267.267a6 6 0 0 0 6.03 1.487"/><path d="M3.79 7.79 14 18"/><circle cx="18" cy="18" r="4"/>"#, words: &["table tennis", "tennis de table", "ping"] },
    SportIcon { key: "tennis", label: "Tennis, squash, padel", svg: r#"<circle cx="12" cy="12" r="10"/><path d="M2 12A10 10 0 0 0 12 2"/><path d="M22 12a10 10 0 0 0-10 10"/>"#, words: &["tennis", "squash", "padel"] },
    SportIcon { key: "run", label: "Running", svg: r#"<path d="M14 21v-3.599a2 2 0 0 0-.857-1.64l-1.886-1.314a2 2 0 0 1-.74-2.317L12 8"/><path d="M19 11h-2.173a1 1 0 0 1-.835-.45L14.904 8.9a2 2 0 0 0-1.67-.9H9.597a2 2 0 0 0-1.485.66L6 11"/><path d="M4 19h2.354a2 2 0 0 0 1.725-.988l.58-.988"/><circle cx="13" cy="4" r="1" fill="currentColor"/>"#, words: &["run", "jog", "footing", "course", "sprint", "trail"] },
    SportIcon { key: "walk", label: "Walking", svg: r#"<path d="m17 21-1.774-4.119a2 2 0 0 0-.694-.85l-2.275-1.584a2 2 0 0 1-.74-2.317L13 8"/><path d="m6 21 2.429-1.62a2 2 0 0 0 .788-1.031l.442-1.325"/><path d="m7 12 1.16-2.32a2 2 0 0 1 1.046-.962l1.436-.575A2 2 0 0 1 11.385 8h2.174a2 2 0 0 1 1.897 1.367l.282.847a2 2 0 0 0 1.003 1.156L18 12"/><circle cx="14" cy="4" r="1" fill="currentColor"/>"#, words: &["walk", "march", "promenade"] },
    SportIcon { key: "hike", label: "Hiking", svg: r#"<path d="m15 21-1.774-4.119a2 2 0 0 0-.694-.85l-2.275-1.584a2 2 0 0 1-.74-2.317L11 8"/><path d="M19 21v-9"/><path d="m4 21 2.429-1.62a2 2 0 0 0 .788-1.031l.442-1.325"/><path d="m5 12 1.16-2.32a2 2 0 0 1 1.046-.962l1.436-.575A2 2 0 0 1 9.385 8h2.379a2 2 0 0 1 1.789 1.106l1.036 2.071a2 2 0 0 0 1.303 1.046L19 13"/><circle cx="12" cy="4" r="1" fill="currentColor"/>"#, words: &["hik", "randonn", "trek"] },
    SportIcon { key: "swim", label: "Swimming", svg: r#"<path d="m11 10-4 5"/><path d="M2 15q2.5 2 5 0t5 0 5 0 5 0"/><path d="M2 20q2.5 2 5 0t5 0 5 0 5 0"/><path d="M6 4s.17 4.706 5 6c.978.262 2.092.617 2.745 1C16.315 12.507 17 15 17 15"/><circle cx="14.914" cy="6.414" r="1" fill="currentColor"/>"#, words: &["swim", "natation", "nage", "piscine"] },
    SportIcon { key: "yoga", label: "Yoga, stretching", svg: r#"<path d="M4 20h4l1.5 -3"/><path d="M17 20l-1 -5h-5l1 -7"/><path d="M4 10l4 -1l4 -1l4 1.5l4 1.5"/><path d="M10.007 5a2 2 0 1 0 4 0a2 2 0 1 0 -4 0"/>"#, words: &["yoga", "pilates", "stretch", "étirement", "etirement"] },
    SportIcon { key: "football", label: "Football", svg: r#"<path d="m12 7.055-4.703 3.417-2.905-.944"/><path d="m15.651 21.312 1.051-2.84-1.795-2.471 1.797-5.53L12 7.056V4"/><path d="m16.702 18.472 3.026-.122"/><path d="m16.704 10.472 2.905-.944.819-2.915"/><path d="m19.609 9.528 2.376 1.877"/><path d="m3.573 6.612.819 2.916-2.376 1.877"/><path d="M7.297 10.472 9.094 16h5.813"/><path d="m8.35 21.312-1.052-2.84-3.026-.122"/><path d="m9.094 16-1.796 2.472"/><path d="M9.48 2.32 12 4l2.52-1.68"/><circle cx="12" cy="12" r="10"/>"#, words: &["football", "soccer", "foot"] },
    SportIcon { key: "basketball", label: "Basketball", svg: r#"<path d="M19 4.9 5 19.1"/><path d="M2 12A10 10 0 0 0 12 2"/><path d="M22 12a10 10 0 0 0-10 10"/><path d="m5 4.9 14 14.2"/><circle cx="12" cy="12" r="10"/>"#, words: &["basket"] },
    SportIcon { key: "volleyball", label: "Volleyball", svg: r#"<path d="M11 7a16 16 20 0 1 10.98 4.362"/><path d="M12 12a13 13 0 0 1-8.66 5"/><path d="M16.83 13.634a16 16 0 0 1-9.267 7.328"/><path d="M20.66 17A13 13 0 0 0 12 12a13 13 0 0 1 0-10"/><path d="M8.17 15.366a16 16 0 0 1-1.713-11.69"/><circle cx="12" cy="12" r="10"/>"#, words: &["volley"] },
    SportIcon { key: "boxing", label: "Boxing, martial arts", svg: r#"<path d="M12 17h3"/><path d="M5 7a2 2 0 0 0-2 2v2.5a5.5 5.5 0 0 0 4.1 5.32c.501.132.9.554.9 1.072V20a2 2 0 0 0 2 2h7a2 2 0 0 0 2-2v-2a1 1 0 0 1 .293-.707C20.293 16.293 21 14 21 12V7a5 5 0 0 0-5-5h-4a5 5 0 0 0-5 5z"/><path d="M7 7v4"/>"#, words: &["box", "martial", "karat", "judo", "kick"] },
    SportIcon { key: "kayak", label: "Kayak, rowing", svg: r#"<path d="M18 17a1 1 0 0 0-1 1v1a2 2 0 1 0 2-2z"/><path d="M20.97 3.61a.45.45 0 0 0-.58-.58C10.2 6.6 6.6 10.2 3.03 20.39a.45.45 0 0 0 .58.58C13.8 17.4 17.4 13.8 20.97 3.61"/><path d="m6.707 6.707 10.586 10.586"/><path d="M7 5a2 2 0 1 0-2 2h1a1 1 0 0 0 1-1z"/>"#, words: &["kayak", "canoe", "canoë", "rowing", "aviron", "paddle", "rameur"] },
    SportIcon { key: "ski", label: "Skiing", svg: r#"<path d="m8 3 4 8 5-5 5 15H2z"/><path d="M4.14 15.08q3.93-2.355 7.86.42c2.74 1.94 5.49 2 8.23.19"/>"#, words: &["ski", "snowboard"] },
    SportIcon { key: "skate", label: "Skating", svg: r#"<path d="M12 3 6.45 4.585A2 2 0 0 0 5 6.51V16a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2 3 3 0 0 0-1.8-2.8L12 11l-3 1"/><path d="M12 2v9"/><path d="M12 7 9 8"/><path d="M16 18v4"/><path d="M3 22h14c2.1 0 3.9-1.1 5-2.7"/><path d="M8 18v4"/>"#, words: &["skat", "patin", "roller"] },
    SportIcon { key: "golf", label: "Golf", svg: r#"<circle cx="12" cy="12" r="10"/><path d="M10 16h.01"/><path d="M13 13h.01"/><path d="M14 17h.01"/><path d="M16 10h.01"/><path d="M17 14h.01"/>"#, words: &["golf"] },
    SportIcon { key: "cardio", label: "Cardio, dance", svg: r#"<path d="M2 9.5a5.5 5.5 0 0 1 9.591-3.676.56.56 0 0 0 .818 0A5.49 5.49 0 0 1 22 9.5c0 2.29-1.5 4-3 5.5l-5.492 5.313a2 2 0 0 1-3 .019L5 15c-1.5-1.5-3-3.2-3-5.5"/><path d="M3.22 13H9.5l.5-1 2 4.5 2-7 1.5 3.5h5.27"/>"#, words: &["cardio", "hiit", "elliptic", "treadmill", "danc", "danse", "zumba", "aerobic"] },
    SportIcon { key: "other", label: "Other", svg: r#"<path d="M22 12h-2.48a2 2 0 0 0-1.93 1.46l-2.35 8.36a.25.25 0 0 1-.48 0L9.24 2.18a.25.25 0 0 0-.48 0l-2.35 8.36A2 2 0 0 1 4.49 12H2"/>"#, words: &[] },
];

pub fn find(key: &str) -> Option<&'static SportIcon> {
    ICONS.iter().find(|i| i.key == key)
}

/// The icon a new activity's name suggests: "Vélo" → bike. Empty when none does.
pub fn guess(name: &str) -> &'static str {
    let n = name.to_lowercase();
    ICONS.iter().find(|i| i.words.iter().any(|w| n.contains(w))).map(|i| i.key).unwrap_or("")
}

/// The icon as an inline SVG drawn in the text colour, or nothing for an unknown key.
pub fn svg(key: &str) -> String {
    find(key)
        .map(|i| format!(r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">{}</svg>"#, i.svg))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guesses_from_the_name() {
        let g: Vec<&str> = ["Cycling", "Vélo", "Strength training", "Badminton", "Tennis de table", "Tennis", "Running", "Footing", "Walking", "Randonnée", "Swimming", "Yoga", "Foot", "Knitting"].iter().map(|n| guess(n)).collect();
        assert_eq!(g, ["bike", "bike", "dumbbell", "badminton", "table-tennis", "tennis", "run", "run", "walk", "hike", "swim", "yoga", "football", ""]);
        assert!(svg("bike").starts_with("<svg") && svg("nope").is_empty());
        let mut keys: Vec<&str> = ICONS.iter().map(|i| i.key).collect();
        keys.dedup();
        assert_eq!(keys.len(), ICONS.len());
    }
}
