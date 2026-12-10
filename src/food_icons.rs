//! Glyphs for foods, from their tags: a tag gets the glyph its words suggest ("pastries" → croissant, "picard" →
//! snowflake), and a food shows the glyph of its first tag that has one, else the plain food glyph (fork and knife).
//! Generated from Lucide (lucide-static 1.88.0), except bread from Tabler Icons (3.55.0), like `sport_icons`.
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

pub struct FoodIcon {
    pub key: &'static str,
    pub label: &'static str,
    /// The inside of a 24 × 24 line drawing.
    pub svg: &'static str,
    /// Parts of a tag that call for it, English and French.
    words: &'static [&'static str],
}

/// In matching order: the first kind a tag names wins.
pub const ICONS: &[FoodIcon] = &[
    FoodIcon { key: "frozen", label: "Frozen", svg: r#"<path d="m10 20-1.25-2.5L6 18"/><path d="M10 4 8.75 6.5 6 6"/><path d="m14 20 1.25-2.5L18 18"/><path d="m14 4 1.25 2.5L18 6"/><path d="m17 21-3-6h-4"/><path d="m17 3-3 6 1.5 3"/><path d="M2 12h6.5L10 9"/><path d="m20 10-1.5 2 1.5 2"/><path d="M22 12h-6.5L14 15"/><path d="m4 10 1.5 2L4 14"/><path d="m7 21 3-6-1.5-3"/><path d="m7 3 3 6h4"/>"#, words: &["frozen", "surgel", "congel", "picard", "freezer"] },
    FoodIcon { key: "pastry", label: "Pastries", svg: r#"<path d="M10.2 18H4.774a1.5 1.5 0 0 1-1.352-.97 11 11 0 0 1 .132-6.487"/><path d="M18 10.2V4.774a1.5 1.5 0 0 0-.97-1.352 11 11 0 0 0-6.486.132"/><path d="M18 5a4 3 0 0 1 4 3 2 2 0 0 1-2 2 10 10 0 0 0-5.139 1.42"/><path d="M5 18a3 4 0 0 0 3 4 2 2 0 0 0 2-2 10 10 0 0 1 1.42-5.14"/><path d="M8.709 2.554a10 10 0 0 0-6.155 6.155 1.5 1.5 0 0 0 .676 1.626l9.807 5.42a2 2 0 0 0 2.718-2.718l-5.42-9.807a1.5 1.5 0 0 0-1.626-.676"/>"#, words: &["pastr", "pâtiss", "patiss", "viennois", "croissant", "brioche"] },
    FoodIcon { key: "cake", label: "Cakes, desserts", svg: r#"<path d="M16 13H3"/><path d="M16 17H3"/><path d="m7.2 7.9-3.388 2.5A2 2 0 0 0 3 12.01V20a1 1 0 0 0 1 1h16a1 1 0 0 0 1-1v-8.654c0-2-2.44-6.026-6.44-8.026a1 1 0 0 0-1.082.057L10.4 5.6"/><circle cx="9" cy="7" r="2"/>"#, words: &["cake", "gâteau", "gateau", "dessert", "tart", "entremet"] },
    FoodIcon { key: "cookie", label: "Biscuits, cookies", svg: r#"<path d="M11 17h.01"/><path d="M11.496 2c.324-.016.558.292.529.615a4 4 0 0 0 4.235 4.368.713.713 0 0 1 .758.757 4 4 0 0 0 4.366 4.237c.323-.03.63.204.614.527a10 10 0 0 1-2.915 6.566A1 1 0 1 1 4.93 4.918 10 10 0 0 1 11.496 2"/><path d="M12 12h.01"/><path d="M16 16h.01"/><path d="M16 3h.01"/><path d="M21 4h.01"/><path d="M21 8h.01"/><path d="M7 14h.01"/><path d="M9 8h.01"/>"#, words: &["biscuit", "cookie", "sablé", "bredele"] },
    FoodIcon { key: "bread", label: "Bread", svg: r#"<path d="M18 4a3 3 0 0 1 2 5.235v8.765a2 2 0 0 1 -2 2h-12a2 2 0 0 1 -2 -2v-8.764a3 3 0 0 1 1.824 -5.231h12.176v-.005"/>"#, words: &["bread", "pain", "baguette", "toast"] },
    FoodIcon { key: "breakfast", label: "Breakfast", svg: r#"<circle cx="11.5" cy="12.5" r="3.5"/><path d="M3 8c0-3.5 2.5-6 6.5-6 5 0 4.83 3 7.5 5s5 2 5 6c0 4.5-2.5 6.5-7 6.5-2.5 0-2.5 2.5-6 2.5s-7-2-7-5.5c0-3 1.5-3 1.5-5C3.5 10 3 9 3 8"/>"#, words: &["breakfast", "petit déj", "petit dej", "brunch"] },
    FoodIcon { key: "protein", label: "Proteins, pulses", svg: r#"<path d="M10.165 6.598C9.954 7.478 9.64 8.36 9 9s-1.521.954-2.402 1.165A6 6 0 0 0 8 22c7.732 0 14-6.268 14-14a6 6 0 0 0-11.835-1.402"/><path d="M5.341 10.62a4 4 0 1 0 5.279-5.28"/>"#, words: &["protein", "protéin", "pulse", "lentil", "lentille", "légumineuse", "legumineuse", "bean", "haricot", "chickpea", "pois chiche", "tofu", "seitan", "soja", "soy"] },
    FoodIcon { key: "plant", label: "Plant-based", svg: r#"<path d="M11 20a10 10 0 0 0 10-10 25.9 25.9 0 0 0-1.04-7.281 1 1 0 0 0-1.755-.325C15.833 5.5 13 5.5 9.8 6.1A7 7 0 0 0 11 20"/><path d="M2 21a5 5 0 0 1 2.911-4.544C7.613 15.212 8.351 15.24 11 13"/>"#, words: &["vegan", "végé", "végétal", "vegetal", "plant based", "plant$"] },
    FoodIcon { key: "veg", label: "Vegetables", svg: r#"<path d="M15 16a1 1 0 0 0-7-7q-4 4-5.987 12.385a.5.5 0 0 0 .602.602Q11 20 15 16l-3-3"/><path d="M15 9q4 4 7 0-3-4-7 0 4-4 0-7-4 3 0 7"/><path d="m8 15-2.58-2.58"/>"#, words: &["veg", "légume", "salad", "crudit"] },
    FoodIcon { key: "fruit", label: "Fruit", svg: r#"<path d="M12 6.528V3a1 1 0 0 1 1-1"/><path d="M18.237 21A15 15 0 0 0 22 11a6 6 0 0 0-10-4.472A6 6 0 0 0 2 11a15.1 15.1 0 0 0 3.763 10 3 3 0 0 0 3.648.648 5.5 5.5 0 0 1 5.178 0A3 3 0 0 0 18.237 21"/>"#, words: &["fruit", "compote"] },
    FoodIcon { key: "soup", label: "Soups", svg: r#"<path d="M11.248 3c.273.1.808.53.747 1.36-.05.83-.938 1.2-.989 2.02-.06.78.333 1.24.727 1.62"/><path d="M16.252 3c.268.1.794.53.745 1.36-.06.83-.923 1.2-.993 2.02-.05.78.338 1.24.725 1.62"/><path d="M19.5 12 22 6"/><path d="M4 12a1 1 0 0 0-.99 1.133A9 9 0 0 0 12 21a9 9 0 0 0 8.99-7.867A1 1 0 0 0 20 12z"/><path d="M6.252 3c.268.1.794.53.745 1.36-.06.83-.923 1.2-.993 2.02-.05.78.338 1.24.735 1.62"/><path d="M7 21h10"/>"#, words: &["soup", "soupe", "potage", "velouté", "veloute"] },
    FoodIcon { key: "meal", label: "Meals", svg: r#"<path d="M2 12h20"/><path d="M20 12v8a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2v-8"/><path d="m4 8 16-4"/><path d="m8.86 6.78-.45-1.81a2 2 0 0 1 1.45-2.43l1.94-.48a2 2 0 0 1 2.43 1.46l.45 1.8"/>"#, words: &["meal", "repas", "plat", "dish", "cooked", "cuisin", "maison", "homemade", "lunch", "dinner", "déjeuner", "dîner", "diner"] },
    FoodIcon { key: "dairy", label: "Dairy", svg: r#"<path d="M8 2h8"/><path d="M9 2v2.789a4 4 0 0 1-.672 2.219l-.656.984A4 4 0 0 0 7 10.212V20a2 2 0 0 0 2 2h6a2 2 0 0 0 2-2v-9.789a4 4 0 0 0-.672-2.219l-.656-.984A4 4 0 0 1 15 4.788V2"/><path d="M7 15a6.47 6.47 0 0 1 5 0 6.47 6.47 0 0 0 5 0"/>"#, words: &["dairy", "laiti", "lait$", "milk", "yogurt", "yoghurt", "yaourt", "skyr"] },
    FoodIcon { key: "cheese", label: "Cheese", svg: r#"<path d="M14 11a3 3 0 0 1-6 0 5 5 0 0 1 6 0"/><path d="M14.292 2.436a1.55 1.55 0 0 1 1.463-.088l.278.13A10.33 10.33 0 0 1 22 11v8a2 2 0 0 1-2 2h-1.75a.28.28 0 0 1-.265-.25 2 2 0 0 0-3.97 0 .28.28 0 0 1-.265.25H4a2 2 0 0 1-2-2v-.75a.28.28 0 0 1 .25-.265 2 2 0 0 0-.046-3.975.21.21 0 0 1-.204-.214v-2.678a2 2 0 0 1 .952-1.703l6.062-3.732a.3.3 0 0 1 .27-.002A2.5 2.5 0 0 0 13 3.5l-.002-.104a.3.3 0 0 1 .122-.24z"/><path d="M22 11h-8"/><path d="M8 11H2"/>"#, words: &["cheese", "fromage"] },
    FoodIcon { key: "egg", label: "Eggs", svg: r#"<path d="M12 2C8 2 4 8 4 14a8 8 0 0 0 16 0c0-6-4-12-8-12"/>"#, words: &["egg", "œuf", "oeuf"] },
    FoodIcon { key: "snack", label: "Snacks", svg: r#"<path d="M18 8a2 2 0 0 0 0-4 2 2 0 0 0-4 0 2 2 0 0 0-4 0 2 2 0 0 0-4 0 2 2 0 0 0 0 4"/><path d="M10 22 9 8"/><path d="m14 22 1-14"/><path d="M20 8c.5 0 .9.4.8 1l-2.6 12c-.1.5-.7 1-1.2 1H7c-.6 0-1.1-.4-1.2-1L3.2 9c-.1-.6.3-1 .8-1Z"/>"#, words: &["snack", "encas", "en cas", "chips", "crisps", "grignot"] },
    FoodIcon { key: "sweet", label: "Sweets", svg: r#"<path d="M10 7v10.9"/><path d="M14 6.1V17"/><path d="M16 7V3a1 1 0 0 1 1.707-.707 2.5 2.5 0 0 0 2.152.717 1 1 0 0 1 1.131 1.131 2.5 2.5 0 0 0 .717 2.152A1 1 0 0 1 21 8h-4"/><path d="M16.536 7.465a5 5 0 0 0-7.072 0l-2 2a5 5 0 0 0 0 7.07 5 5 0 0 0 7.072 0l2-2a5 5 0 0 0 0-7.07"/><path d="M8 17v4a1 1 0 0 1-1.707.707 2.5 2.5 0 0 0-2.152-.717 1 1 0 0 1-1.131-1.131 2.5 2.5 0 0 0-.717-2.152A1 1 0 0 1 3 16h4"/>"#, words: &["sweet", "sucr", "candy", "bonbon", "chocolat", "confiserie"] },
    FoodIcon { key: "ice-cream", label: "Ice cream", svg: r#"<path d="m7 11 4.08 10.35a1 1 0 0 0 1.84 0L17 11"/><path d="M17 7A5 5 0 0 0 7 7"/><path d="M17 7a2 2 0 0 1 0 4H7a2 2 0 0 1 0-4"/>"#, words: &["ice cream", "glace", "sorbet"] },
    FoodIcon { key: "nut", label: "Nuts, seeds", svg: r#"<path d="M16.847 5.847 20 9a7.23 7.23 0 0 1 1.551 7.516C21.241 17.352 21 17.932 21 19v1a1 1 0 0 1-1 1h-1c-1.069 0-1.648.242-2.485.552A7.2 7.2 0 0 1 9.002 20l-3.155-3.153"/><path d="M18.21 5.43c-1.71.69-5.07 1.07-6.71 1.07.46 1.38.91 2.74.61 4.88a.88.88 0 0 1-.73.74c-1.78.28-3.54-.17-4.88-.62 0 1.64-.38 5-1.07 6.71-.21.52-.82.55-1.17.12A10 10 0 0 1 18.33 4.26c.43.35.4.97-.12 1.17"/><path d="M4.93 4.93 3 3a.7.7 0 0 1 0-1"/>"#, words: &["nut", "noix", "seed", "graine", "oléagin", "oleagin", "amande", "almond"] },
    FoodIcon { key: "cereal", label: "Cereals, pasta, rice", svg: r#"<path d="M2 22 16 8"/><path d="M3.47 12.53 5 11l1.53 1.53a3.5 3.5 0 0 1 0 4.94L5 19l-1.53-1.53a3.5 3.5 0 0 1 0-4.94"/><path d="M7.47 8.53 9 7l1.53 1.53a3.5 3.5 0 0 1 0 4.94L9 15l-1.53-1.53a3.5 3.5 0 0 1 0-4.94"/><path d="M11.47 4.53 13 3l1.53 1.53a3.5 3.5 0 0 1 0 4.94L13 11l-1.53-1.53a3.5 3.5 0 0 1 0-4.94"/><path d="M20 2h2v2a4 4 0 0 1-4 4h-2V6a4 4 0 0 1 4-4"/><path d="M11.47 17.47 13 19l-1.53 1.53a3.5 3.5 0 0 1-4.94 0L5 19l1.53-1.53a3.5 3.5 0 0 1 4.94 0"/><path d="M15.47 13.47 17 15l-1.53 1.53a3.5 3.5 0 0 1-4.94 0L9 15l1.53-1.53a3.5 3.5 0 0 1 4.94 0"/><path d="M19.47 9.47 21 11l-1.53 1.53a3.5 3.5 0 0 1-4.94 0L13 11l1.53-1.53a3.5 3.5 0 0 1 4.94 0"/>"#, words: &["cereal", "céréal", "grain", "pasta", "pâtes", "pates", "rice", "riz", "flour", "farine", "muesli", "porridge", "oat", "avoine"] },
    FoodIcon { key: "pizza", label: "Pizza", svg: r#"<path d="m12 14-1 1"/><path d="m13.75 18.25-1.25 1.42"/><path d="M17.775 5.654a15.68 15.68 0 0 0-12.121 12.12"/><path d="M18.8 9.3a1 1 0 0 0 2.1 7.7"/><path d="M21.964 20.732a1 1 0 0 1-1.232 1.232l-18-5a1 1 0 0 1-.695-1.232A19.68 19.68 0 0 1 15.732 2.037a1 1 0 0 1 1.232.695z"/>"#, words: &["pizza", "quiche"] },
    FoodIcon { key: "sandwich", label: "Sandwiches", svg: r#"<path d="m2.37 11.223 8.372-6.777a2 2 0 0 1 2.516 0l8.371 6.777"/><path d="M21 15a1 1 0 0 1 1 1v2a1 1 0 0 1-1 1h-5.25"/><path d="M3 15a1 1 0 0 0-1 1v2a1 1 0 0 0 1 1h9"/><path d="m6.67 15 6.13 4.6a2 2 0 0 0 2.8-.4l3.15-4.2"/><rect width="20" height="4" x="2" y="11" rx="1"/>"#, words: &["sandwich", "burger", "wrap", "panini"] },
    FoodIcon { key: "coffee", label: "Coffee, tea", svg: r#"<path d="M10 2v2"/><path d="M14 2v2"/><path d="M16 8a1 1 0 0 1 1 1v8a4 4 0 0 1-4 4H7a4 4 0 0 1-4-4V9a1 1 0 0 1 1-1h14a4 4 0 1 1 0 8h-1"/><path d="M6 2v2"/>"#, words: &["coffee", "café", "cafe", "tea", "thé$", "tisane"] },
    FoodIcon { key: "drink", label: "Drinks", svg: r#"<path d="m6 8 1.75 12.28a2 2 0 0 0 2 1.72h4.54a2 2 0 0 0 2-1.72L18 8"/><path d="M5 8h14"/><path d="M7 15a6.47 6.47 0 0 1 5 0 6.47 6.47 0 0 0 5 0"/><path d="m12 8 1-6h2"/>"#, words: &["drink", "boisson", "juice", "jus", "soda", "smoothie"] },
    FoodIcon { key: "alcohol", label: "Wine, beer", svg: r#"<path d="M8 22h8"/><path d="M7 10h10"/><path d="M12 15v7"/><path d="M12 15a5 5 0 0 0 5-5c0-2-.5-4-2-8H9c-1.5 4-2 6-2 8a5 5 0 0 0 5 5"/>"#, words: &["wine", "vin$", "vins$", "beer", "bière", "biere", "alcohol", "alcool", "apéro", "apero"] },
    FoodIcon { key: "supplement", label: "Supplements", svg: r#"<path d="m10.5 20.5 10-10a4.95 4.95 0 1 0-7-7l-10 10a4.95 4.95 0 1 0 7 7"/><path d="m8.5 8.5 7 7"/>"#, words: &["supplement", "complément", "complement", "vitamin", "pill"] },
];

/// A food without a tag that has a glyph, a tag that is gone, a one-off entry or a deleted food.
pub const DEFAULT: FoodIcon = FoodIcon { key: "food", label: "Food", svg: r#"<path d="M3 2v7c0 1.1.9 2 2 2h4a2 2 0 0 0 2-2V2"/><path d="M7 2v20"/><path d="M21 15V2a5 5 0 0 0-5 5v6c0 1.1.9 2 2 2zm0 0v7"/>"#, words: &[] };

/// A tag as words separated by single spaces, lowercase, without punctuation: "Fruits & veg" → "fruits veg",
/// "petit-déjeuner" → "petit déjeuner".
fn words_of(tag: &str) -> String {
    tag.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

/// The glyph a tag's words call for: a keyword matches the start of a word ("pastr" → "pastries"), or the whole
/// word when it ends with `$` ("lait$" is milk, not "laitue"); a keyword of two words matches them in a row.
pub fn for_tag(tag: &str) -> Option<&'static FoodIcon> {
    let t = format!(" {} ", words_of(tag));
    ICONS.iter().find(|i| {
        i.words.iter().any(|w| match w.strip_suffix('$') {
            Some(whole) => t.contains(&format!(" {whole} ")),
            None => t.contains(&format!(" {w}")),
        })
    })
}

/// A food's glyph: the one of its first tag that has a glyph, else the plain food glyph.
pub fn for_tags(tags: &[String]) -> &'static FoodIcon {
    tags.iter().find_map(|t| for_tag(t)).unwrap_or(&DEFAULT)
}

/// The glyph as an inline SVG drawn in the text colour.
pub fn svg(icon: &FoodIcon) -> String {
    format!(
        r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">{}</svg>"#,
        icon.svg
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(tag: &str) -> &'static str {
        for_tag(tag).map(|i| i.key).unwrap_or("")
    }

    #[test]
    fn tags_get_the_glyph_their_words_call_for() {
        let tags = ["pastries", "cakes & desserts", "biscuits & cookies", "bread & condiments", "proteins", "meals", "snacks", "fruits & veg", "picard"];
        assert_eq!(tags.map(key), ["pastry", "cake", "cookie", "bread", "protein", "meal", "snack", "veg", "frozen"]);
        let more = ["Petit-déjeuner", "breakfast", "home cooked", "fruits", "Légumes", "Fromage de chèvre", "goat cheese", "laitue", "Produits laitiers", "vinaigrette", "Vin", "Thé", "steaks végétaux", "vegan"];
        assert_eq!(more.map(key), ["breakfast", "breakfast", "meal", "fruit", "veg", "cheese", "cheese", "", "dairy", "", "alcohol", "coffee", "plant", "plant"]);
        assert_eq!(key("knitting"), "");
    }

    #[test]
    fn a_food_shows_its_first_tag_with_a_glyph() {
        let t = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(for_tags(&t(&["proteins", "snacks"])).key, "protein");
        assert_eq!(for_tags(&t(&["mine", "snacks"])).key, "snack", "a tag without a glyph is skipped");
        assert_eq!(for_tags(&t(&["mine"])).key, "food");
        assert_eq!(for_tags(&[]).key, "food");
        assert!(svg(for_tags(&[])).starts_with("<svg"));
        let mut keys: Vec<&str> = ICONS.iter().map(|i| i.key).chain([DEFAULT.key]).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), ICONS.len() + 1);
    }
}
