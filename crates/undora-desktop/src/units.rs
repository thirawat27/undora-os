//! Turns one unit into another in the search, such as `5 km in mi` or `2 ไร่`.

use crate::find::{number, plain_numbers};

/// What can be compared. A unit has the factor to the first one of its kind.
#[derive(Clone, Copy, Eq, PartialEq)]
enum Kind {
    Length,
    Area,
    Weight,
    Volume,
    Speed,
    Data,
    Heat,
}

struct Unit {
    /// The first name is the one that is shown.
    names: &'static [&'static str],
    kind: Kind,
    factor: f64,
    /// What it becomes if the person asks for no unit.
    other: &'static str,
}

const fn unit(names: &'static [&'static str], kind: Kind, factor: f64, other: &'static str) -> Unit {
    Unit { names, kind, factor, other }
}

const UNITS: [Unit; 38] = [
    unit(&["mm", "มม.", "มม", "มิลลิเมตร"], Kind::Length, 0.001, "in"),
    unit(&["cm", "ซม.", "ซม", "เซนติเมตร"], Kind::Length, 0.01, "in"),
    unit(&["m", "เมตร"], Kind::Length, 1.0, "ft"),
    unit(&["km", "กม.", "กม", "กิโลเมตร"], Kind::Length, 1000.0, "mi"),
    unit(&["in", "inch", "inches", "\"", "นิ้ว"], Kind::Length, 0.0254, "cm"),
    unit(&["ft", "foot", "feet", "ฟุต"], Kind::Length, 0.3048, "m"),
    unit(&["yd", "yard", "yards", "หลา"], Kind::Length, 0.9144, "m"),
    unit(&["mi", "mile", "miles", "ไมล์"], Kind::Length, 1609.344, "km"),
    unit(&["วา", "wa"], Kind::Length, 2.0, "m"),
    unit(&["m²", "m2", "sqm", "ตร.ม.", "ตรม", "ตารางเมตร"], Kind::Area, 1.0, "ft²"),
    unit(&["km²", "km2", "ตร.กม.", "ตารางกิโลเมตร"], Kind::Area, 1e6, "ไร่"),
    unit(&["ft²", "ft2", "sqft", "ตารางฟุต"], Kind::Area, 0.092_903_04, "m²"),
    unit(&["ha", "hectare", "hectares", "เฮกตาร์"], Kind::Area, 10_000.0, "ไร่"),
    unit(&["acre", "acres", "เอเคอร์"], Kind::Area, 4_046.856_422_4, "ha"),
    unit(&["ไร่", "rai"], Kind::Area, 1600.0, "m²"),
    unit(&["งาน", "ngan"], Kind::Area, 400.0, "m²"),
    unit(&["ตร.ว.", "ตรว", "ตารางวา"], Kind::Area, 4.0, "m²"),
    unit(&["mg", "มก.", "มก", "มิลลิกรัม"], Kind::Weight, 1e-6, "g"),
    unit(&["g", "กรัม"], Kind::Weight, 0.001, "oz"),
    unit(&["kg", "กก.", "กก", "กิโลกรัม", "กิโล"], Kind::Weight, 1.0, "lb"),
    unit(&["t", "ton", "tons", "ตัน"], Kind::Weight, 1000.0, "lb"),
    unit(&["lb", "lbs", "pound", "pounds", "ปอนด์"], Kind::Weight, 0.453_592_37, "kg"),
    unit(&["oz", "ounce", "ounces", "ออนซ์"], Kind::Weight, 0.028_349_523_125, "g"),
    unit(&["ml", "มล.", "มล", "มิลลิลิตร"], Kind::Volume, 0.001, "floz"),
    unit(&["l", "liter", "litre", "liters", "litres", "ลิตร"], Kind::Volume, 1.0, "gal"),
    unit(&["gal", "gallon", "gallons", "แกลลอน"], Kind::Volume, 3.785_411_784, "l"),
    unit(&["floz", "fl.oz"], Kind::Volume, 0.029_573_529_562_5, "ml"),
    unit(&["cup", "cups", "ถ้วย"], Kind::Volume, 0.236_588_236_5, "ml"),
    unit(&["km/h", "kmh", "kph", "กม./ชม."], Kind::Speed, 1.0, "mph"),
    unit(&["mph", "ไมล์/ชม."], Kind::Speed, 1.609_344, "km/h"),
    unit(&["m/s", "เมตร/วินาที"], Kind::Speed, 3.6, "km/h"),
    unit(&["knot", "knots", "kn", "นอต"], Kind::Speed, 1.852, "km/h"),
    unit(&["kb"], Kind::Data, 1e-3, "mb"),
    unit(&["mb"], Kind::Data, 1.0, "gb"),
    unit(&["gb"], Kind::Data, 1e3, "gib"),
    unit(&["gib"], Kind::Data, 1_073.741_824, "gb"),
    unit(&["°c", "c", "celsius", "องศา", "องศาเซลเซียส"], Kind::Heat, 0.0, "°f"),
    unit(&["°f", "f", "fahrenheit", "ฟาเรนไฮต์"], Kind::Heat, 0.0, "°c"),
];

fn find(name: &str) -> Option<&'static Unit> {
    UNITS.iter().find(|unit| unit.names.contains(&name))
}

/// The answer, if this asks for one. The text is in small letters, and `comma` is for
/// `plain_numbers`.
pub fn convert(text: &str, comma: bool) -> Option<String> {
    let text = text.trim();
    let end =
        text.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ',' | '-'))).filter(|end| *end > 0)?;
    let value: f64 = plain_numbers(&text[..end], comma)?.parse().ok()?;
    let rest = text[end..].trim();
    let (from, to) = match find(rest) {
        Some(from) => (from, find(from.other)?),
        None => {
            // The last way is without a word between them: `100 lb kg`.
            let between = [" in ", " to ", " = ", "=", " เป็น ", "เป็น", " "];
            between.iter().find_map(|word| {
                let (from, to) = rest.split_once(word)?;
                Some((find(from.trim())?, find(to.trim())?))
            })?
        }
    };
    if from.kind != to.kind || from.names[0] == to.names[0] {
        return None;
    }
    let result = match (from.kind, from.names[0]) {
        (Kind::Heat, "°c") => value * 9.0 / 5.0 + 32.0,
        (Kind::Heat, _) => (value - 32.0) * 5.0 / 9.0,
        _ => value * from.factor / to.factor,
    };
    // More digits than anybody measures with would only be in the way.
    let places = 5 - (result.abs().max(1e-9).log10().floor() as i32).clamp(-6, 5);
    let unit = 10_f64.powi(places);
    Some(format!("{} {}", number((result * unit).round() / unit), shown(to.names[0])))
}

/// Degrees and bytes are written with large letters.
fn shown(name: &str) -> String {
    match name {
        "°c" | "°f" | "kb" | "mb" | "gb" => name.to_uppercase(),
        "gib" => "GiB".to_string(),
        _ => name.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_become_others() {
        let all = [
            ("5 km in mi", "3.10686 mi"),
            ("5km", "3.10686 mi"),
            ("100 lb kg", "45.3592 kg"),
            ("30 c", "86 °F"),
            ("-40 f to c", "-40 °C"),
            ("2 ไร่", "3200 m²"),
            ("1 ไร่ เป็น งาน", "4 งาน"),
            ("50 ตารางวาเป็นตารางเมตร", "200 m²"),
            ("6 ฟุต", "1.8288 m"),
            ("1,000 mb to gb", "1 GB"),
            ("0 kg", "0 lb"),
        ];
        for (text, answer) in all {
            assert_eq!(convert(text, false).as_deref(), Some(answer), "{text}");
        }
    }

    #[test]
    fn a_comma_can_begin_the_smaller_part_of_a_number() {
        assert_eq!(convert("1,5 km in m", false).as_deref(), Some("1500 m"));
        assert_eq!(convert("-1,5 km in m", true).as_deref(), Some("-1500 m"));
        assert_eq!(convert("1,250 km in m", true).as_deref(), Some("1250 m"));
    }

    #[test]
    fn other_words_ask_for_nothing() {
        for text in ["", "5", "km", "5 km in kg", "5 km in km", "7zip", "5 apples", "- km", "1.2.3 km"] {
            assert_eq!(convert(text, false), None, "{text}");
        }
    }

    #[test]
    fn every_unit_has_another_of_its_kind() {
        for unit in &UNITS {
            assert!(find(unit.other).is_some_and(|other| other.kind == unit.kind), "{}", unit.names[0]);
        }
    }
}
