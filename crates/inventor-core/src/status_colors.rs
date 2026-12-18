//! Each imported part coloured by how it came in: the import option `status_colors`
//! (docs/inventor/MAPPING.md "Colours by import result"). Off by default. The colour is an appearance
//! of the part's component (`appearances.components`, keyed by the component's id: SolidCraft
//! saves a component's appearance so, WORKING-NOTES), shared by every placement of it. The
//! colours, their order and the legend's words are every system's (`autodesk_core::status`).

use serde_json::Value;

pub use autodesk_core::status::Status;
use autodesk_core::{status, System};

use crate::model::Loss;

/// `looks` written into `document` as the appearances of those components (the worst
/// status of each). An appearance the document holds for such a component (the part's
/// Inventor appearance) is replaced: the option is a view of the import's result.
pub fn apply(document: &mut Value, looks: &[(u64, Status)]) {
    status::apply(document, looks, System::Inventor);
}

/// The report's item that gives the legend: the colours in use first (`count`: with how many
/// components have each, for an assembly), then the others.
pub fn item(looks: &[(u64, Status)], subject: &str, count: bool) -> Loss {
    let of = if count { "each part's component" } else { "the part's component" };
    let message = status::legend(looks, of, count).unwrap_or_else(|| {
        "The option to colour parts by the import result is on, but no part has a body to colour".to_string()
    });
    Loss {
        severity: "info",
        subject: subject.to_string(),
        message,
        code: "status-colors",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_legend_is_an_item_of_the_report_with_counts_for_an_assembly() {
        let looks = [(1, Status::History), (2, Status::NotTaken), (3, Status::NotTaken)];
        let told = item(&looks, "top", true);
        assert_eq!((told.code, told.severity, told.subject.as_str()), ("status-colors", "info", "top"));
        assert!(told.message.contains("each part's component: green: editable feature history, checked against the solid stored in the file (1); orange: the exact stored solid, its feature history not taken (a feature not read, or not rebuilt exactly) (2). The colours of the other results: blue"), "{}", told.message);
        let one = item(&looks[..1], "p", false);
        assert!(one.message.contains("the part's component: green: editable feature history, checked against the solid stored in the file. The colours"), "{}", one.message);
        assert!(item(&[], "p", false).message.contains("no part has a body"));
    }
}
