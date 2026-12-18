//! How a component came in, as one of five colours: the import option `status_colors` of
//! every system (docs/inventor/MAPPING.md "Colours by import result"). A system says which
//! status a component has; the colours, their order and the legend are here.

use serde_json::Value;

use crate::System;

/// How a component came in, from the best to the worst for a user who wants the history.
/// Where a component meets several, the worst one is its status ([`Status::max`]).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Status {
    /// The feature history, editable, checked against the solid stored in the file.
    History,
    /// The exact stored solid, and the file has no history of it to give.
    NoHistory,
    /// The exact stored solid, while a history exists and is not taken (a feature not
    /// read, or not rebuilt exactly).
    NotTaken,
    /// Not checked against the stored solid.
    Unchecked,
    /// Solid bodies left out, or a history kept although it differs.
    Lost,
}

impl Status {
    /// From the best to the worst.
    pub const ALL: [Status; 5] = [
        Status::History,
        Status::NoHistory,
        Status::NotTaken,
        Status::Unchecked,
        Status::Lost,
    ];

    /// The colour: the Okabe-Ito palette (told apart with the common colour blindnesses).
    pub fn color(self) -> [u8; 3] {
        match self {
            Status::History => [0, 158, 115],
            Status::NoHistory => [0, 114, 178],
            Status::NotTaken => [230, 159, 0],
            Status::Unchecked => [240, 228, 66],
            Status::Lost => [213, 94, 0],
        }
    }

    /// The appearance's name, as the app lists it.
    pub fn name(self, system: System) -> String {
        let what = match self {
            Status::History => "history checked",
            Status::NoHistory => "exact solid, no history in the file",
            Status::NotTaken => "exact solid, history not taken",
            Status::Unchecked => "not checked",
            Status::Lost => "bodies left out or history differs",
        };
        format!("{} import: {what}", system.name())
    }

    /// The colour and what it means, for the legend.
    pub fn words(self) -> &'static str {
        match self {
            Status::History => "green: editable feature history, checked against the solid stored in the file",
            Status::NoHistory => "blue: the exact stored solid, of which the file holds no feature history",
            Status::NotTaken => "orange: the exact stored solid, its feature history not taken (a feature not read, or not rebuilt exactly)",
            Status::Unchecked => "yellow: not checked against the stored solid",
            Status::Lost => "red: solid bodies left out, or a feature history kept although it differs from the stored solid",
        }
    }
}

/// `looks` with one status for each component, in the order they first come: the worst of
/// those given for it.
pub fn worst(looks: &[(u64, Status)]) -> Vec<(u64, Status)> {
    let mut out: Vec<(u64, Status)> = Vec::new();
    for &(id, status) in looks {
        match out.iter_mut().find(|(o, _)| *o == id) {
            Some(o) => o.1 = o.1.max(status),
            None => out.push((id, status)),
        }
    }
    out
}

/// `looks` written into `document` as the appearances of those components (the worst
/// status of each). An appearance the document holds for such a component is replaced: the
/// option is a view of the import's result.
pub fn apply(document: &mut Value, looks: &[(u64, Status)], system: System) {
    let looks = worst(looks);
    let names: Vec<String> = looks.iter().map(|(_, s)| s.name(system)).collect();
    let looks: Vec<(u64, [u8; 3], &str)> = looks.iter().zip(&names).map(|(&(id, s), n)| (id, s.color(), n.as_str())).collect();
    crate::design::color_components(document, &looks);
}

/// The legend's words: the colours in use first (`count`: with how many components have
/// each), then the others; `of`: whose appearance the colour is. None when nothing is
/// coloured.
pub fn legend(looks: &[(u64, Status)], of: &str, count: bool) -> Option<String> {
    let looks = worst(looks);
    let used: Vec<String> = Status::ALL
        .iter()
        .filter_map(|&s| {
            let n = looks.iter().filter(|(_, l)| *l == s).count();
            (n > 0).then(|| if count { format!("{} ({n})", s.words()) } else { s.words().to_string() })
        })
        .collect();
    if used.is_empty() {
        return None;
    }
    let others: Vec<&str> = Status::ALL.iter().filter(|s| !looks.iter().any(|(_, l)| l == *s)).map(|s| s.words()).collect();
    let mut message = format!("Coloured by the import result, as the appearance of {of}: {}.", used.join("; "));
    if !others.is_empty() {
        message.push_str(&format!(" The colours of the other results: {}.", others.join("; ")));
    }
    message.push_str(" Where a component meets several, the worst one shows. Change or remove them with Appearance like any other");
    Some(message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn five_colours_and_the_worse_one_wins() {
        let colors: Vec<[u8; 3]> = Status::ALL.iter().map(|s| s.color()).collect();
        assert_eq!(colors, [[0x00, 0x9e, 0x73], [0x00, 0x72, 0xb2], [0xe6, 0x9f, 0x00], [0xf0, 0xe4, 0x42], [0xd5, 0x5e, 0x00]]);
        // red over yellow over orange over blue over green
        assert!(Status::Lost > Status::Unchecked && Status::Unchecked > Status::NotTaken);
        assert!(Status::NotTaken > Status::NoHistory && Status::NoHistory > Status::History);
        let looks = [(4, Status::History), (5, Status::NoHistory), (4, Status::Lost), (5, Status::History), (6, Status::Unchecked), (6, Status::NotTaken)];
        assert_eq!(worst(&looks), [(4, Status::Lost), (5, Status::NoHistory), (6, Status::Unchecked)]);
    }

    #[test]
    fn a_component_gets_its_status_as_its_appearance_in_place_of_the_one_it_has() {
        let mut d = json!({ "components": [{ "id": 4 }, { "id": 5 }], "appearances": { "components": { "5": { "color": [1, 2, 3], "name": "mine", "opacity": 1.0 } } } });
        apply(&mut d, &[(4, Status::History), (5, Status::NoHistory), (4, Status::NotTaken)], System::Fusion);
        assert_eq!(
            d["appearances"]["components"]["4"],
            json!({ "color": [230, 159, 0], "name": "Fusion import: exact solid, history not taken", "opacity": 1.0 })
        );
        assert_eq!(d["appearances"]["components"]["5"], json!({ "color": [0, 114, 178], "name": "Fusion import: exact solid, no history in the file", "opacity": 1.0 }));
        let mut plain = json!({ "features": [] });
        apply(&mut plain, &[], System::Inventor);
        assert!(plain.get("appearances").is_none());
        assert_eq!(Status::History.name(System::Inventor), "Inventor import: history checked");
    }

    #[test]
    fn the_legend_names_the_colours_in_use_first_with_their_counts() {
        let looks = [(1, Status::History), (2, Status::NoHistory), (3, Status::NoHistory), (3, Status::History)];
        let told = legend(&looks, "each component", true).unwrap();
        assert!(told.starts_with("Coloured by the import result, as the appearance of each component: green: editable feature history, checked against the solid stored in the file (1); blue: the exact stored solid, of which the file holds no feature history (2). The colours of the other results: orange: "), "{told}");
        assert!(told.contains("; yellow: not checked against the stored solid; red: solid bodies left out"), "{told}");
        let one = legend(&[(1, Status::Lost)], "the part's component", false).unwrap();
        assert!(one.contains("the part's component: red: solid bodies left out, or a feature history kept although it differs from the stored solid. The colours"), "{one}");
        assert_eq!(legend(&[], "x", true), None);
    }
}
