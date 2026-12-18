//! Each component coloured by how it came in: the import option `status_colors`
//! (docs/fusion/MAPPING.md "Colours by import result"). Off by default. The colour is the
//! component's appearance (`autodesk_core::design::color_components`), shared by every
//! occurrence of it; the colours, their order and the legend's words are every system's
//! (`autodesk_core::status`).

use serde_json::{json, Value};

pub use autodesk_core::status::Status;
use autodesk_core::{status, System};

/// The status of each component of `components` (id, bodies written, bodies left out:
/// `import::Imported::components`), the worst of what holds for it. `checked`: SolidCraft
/// confirmed the bodies written; `history`: the report's `history`
/// (`selfcheck::Historied::report`), whose `components` say of each what became of its
/// history.
pub fn looks(components: &[(u64, usize, usize)], checked: bool, history: &Value) -> Vec<(u64, Status)> {
    let decided = history["components"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    components
        .iter()
        .map(|&(id, _, short)| {
            let mut status = match decided.iter().find(|d| d["component"] == id) {
                Some(d) => match d["outcome"].as_str() {
                    // the history, checked; kept on request although it differs, or
                    // although it was not checked
                    Some("history") if d["reason"].is_null() && d["checked"] == true => Status::History,
                    Some("history") if d["checked"] == true => Status::Lost,
                    Some("history") => Status::Unchecked,
                    // base features only, or a design that stores no history
                    Some("base") | Some(crate::selfcheck::NONE) => Status::NoHistory,
                    _ => Status::NotTaken,
                },
                // a history that was not read
                None => Status::NotTaken,
            };
            if !checked {
                status = status.max(Status::Unchecked);
            }
            if short > 0 {
                status = status.max(Status::Lost);
            }
            (id, status)
        })
        .collect()
}

/// `looks` written into `document` as the components' appearances.
pub fn apply(document: &mut Value, looks: &[(u64, Status)]) {
    status::apply(document, looks, System::Fusion);
}

/// The report's item that gives the legend: the colours in use with how many components
/// have each, then the others.
pub fn item(looks: &[(u64, Status)]) -> Value {
    let message = status::legend(looks, "each component", true).unwrap_or_else(|| {
        "The option to colour components by the import result is on, but no component has a solid to colour".to_string()
    });
    json!({ "severity": "info", "title": "Colours by import result", "subject": "components",
            "message": message, "code": "status-colors" })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn history() -> Value {
        json!({ "components": [
            { "component": 1, "outcome": "history", "checked": true },
            { "component": 2, "outcome": "base", "checked": false },
            { "component": 3, "outcome": "no-history", "checked": false },
            { "component": 4, "outcome": "solids", "checked": true, "reason": "history-differs" },
            { "component": 5, "outcome": "solids", "checked": false, "reason": "feature-kind" },
            { "component": 6, "outcome": "history", "checked": true, "reason": "history-differs" },
            { "component": 7, "outcome": "history", "checked": false, "reason": "history-not-checked" },
            { "component": 8, "outcome": "history", "checked": true },
            { "component": 9, "outcome": "base", "checked": false },
        ] })
    }

    #[test]
    fn every_colour_and_the_worse_one_where_a_component_meets_several() {
        let components = [(1, 1, 0), (2, 2, 0), (3, 1, 0), (4, 1, 0), (5, 1, 0), (6, 1, 0), (7, 1, 0), (8, 1, 1), (9, 0, 2), (10, 1, 0)];
        let got: Vec<Status> = looks(&components, true, &history()).iter().map(|l| l.1).collect();
        assert_eq!(
            got,
            [
                Status::History,   // history checked
                Status::NoHistory, // base features only
                Status::NoHistory, // a design without a timeline
                Status::NotTaken,  // history differs: exact solids
                Status::NotTaken,  // a feature not read
                Status::Lost,      // kept on request although it differs
                Status::Unchecked, // kept on request, not checked
                Status::Lost,      // history checked, a body left out
                Status::Lost,      // no history, bodies left out
                Status::NotTaken,  // its history was not read
            ]
        );
        // solids SolidCraft did not confirm: yellow, but for what is red
        let got: Vec<Status> = looks(&components, false, &history()).iter().map(|l| l.1).collect();
        assert_eq!(got[..5], [Status::Unchecked; 5]);
        assert_eq!(got[7..], [Status::Lost, Status::Lost, Status::Unchecked]);
        let mut d = json!({ "components": [] });
        apply(&mut d, &looks(&components, true, &history()));
        assert_eq!(
            d["appearances"]["components"]["2"],
            json!({ "color": [0, 114, 178], "name": "Fusion import: exact solid, no history in the file", "opacity": 1.0 })
        );
        assert_eq!(d["appearances"]["components"]["8"]["color"], json!([213, 94, 0]));
    }

    #[test]
    fn the_legend_names_the_colours_in_use_with_their_counts_first() {
        let told = item(&[(1, Status::History), (2, Status::NoHistory), (3, Status::Lost), (4, Status::Lost)]);
        assert_eq!((told["code"].as_str(), told["severity"].as_str()), (Some("status-colors"), Some("info")));
        let message = told["message"].as_str().unwrap();
        assert!(message.contains("of each component: green: editable feature history, checked against the solid stored in the file (1); blue: the exact stored solid, of which the file holds no feature history (1); red: solid bodies left out, or a feature history kept although it differs from the stored solid (2). The colours of the other results: orange"), "{message}");
        assert!(item(&[])["message"].as_str().unwrap().contains("no component has a solid"));
    }
}
