//! The kind of a history entry that is not carried over, in words, whatever the user or the
//! language of Inventor called it (docs/inventor/FORMAT.md "The kinds that are not carried
//! over").

use crate::shaft::Form;

/// `Surface`: brings in a surface body.
pub fn is_surface(class: &str) -> bool {
    class == "798f4de3"
}

const PLATE: &str = "sheet metal plate";
const FOLD: &str = "fold";
const BEND_PART: &str = "bend part";
const UNFOLD: &str = "unfold";
const REFOLD: &str = "refold";
const BEND: &str = "sheet metal bend";
const CORNER: &str = "sheet metal corner";

/// By the class of the entry's label (its first four bytes). A kind may have several.
const CLASSES: &[(&str, &str)] = &[
    ("c65f5855", PLATE),
    ("f258f74c", BEND),
    ("7f588068", CORNER),
    ("82df989f", CORNER),
    ("aaf21093", "flat pattern"),
    ("1a406611", UNFOLD),
    ("e9a3cc35", REFOLD),
    ("e8ff374c", FOLD),
    ("852f6bb0", "hem"),
    ("9fc54604", "rip"),
    ("63ce09fa", "contour roll"),
    ("798f4de3", "surface"),
    ("bbc4b180", "quilt"),
    ("0843c7c2", "composite"),
    ("f0a497e5", "extruded surface"),
    ("424542cc", "swept surface"),
    ("808b00af", "lofted surface"),
    ("af008b80", "lofted surface"),
    ("9ef02ca8", "offset surface"),
    ("0b0f6588", "ruled surface"),
    ("cd6c55f1", DERIVED_SURFACE),
    ("790289ff", DERIVED_SURFACE),
    ("8fbf948a", "boundary patch"),
    ("9f738eba", "boundary patch"),
    ("608ba39e", "stitch"),
    ("e653f237", "sculpt"),
    ("ecf48172", "thicken"),
    ("3a37e84c", "trim"),
    ("ad7178f4", "extend"),
    ("da042b7e", "replace face"),
    ("686e16d3", "delete face"),
    ("62b03aab", "move face"),
    ("dea6a68f", "direct edit, move"),
    ("e6da3f26", "direct edit, rotate"),
    ("99316e46", "direct edit, size"),
    ("ff6fcb5b", SCALE),
    ("868bd695", "direct edit, delete"),
    ("7b704ba8", "form"),
    (COIL, "coil"),
    (FACE_DRAFT, "face draft"),
    (SPLIT, "split"),
    ("05daba90", "sweep"),
    ("2f54efe0", "loft"),
    ("8c395e28", "emboss"),
    ("e0d168d9", "rib"),
    ("dc15f7f1", "fillet"),
    ("07939640", "face fillet"),
    ("3325ce83", "full round fillet"),
    ("ec3d9be0", "rule fillet"),
    ("3f7100f9", "chamfer"),
    ("1a7d751f", "hole"),
    ("12963cb8", "shell"),
    ("07bf96d3", BEND_PART),
    ("e99f832b", "move body"),
    ("336723c0", "combine"),
    ("5bb87e87", "pattern of a solid"),
    ("2f96d7b9", "derived solid"),
    ("519157e2", "cavity separation"),
    ("3454590c", "boss"),
    ("ef6fe12a", "lip"),
    ("aeaa5405", "grill"),
    ("ea377238", "snap fit"),
    ("5925d773", SPUR_GEAR),
    ("67896236", SPUR_GEAR),
    ("066ba17b", SPUR_GEAR),
    ("e4e0d41d", SHAFT_KEYWAY),
    ("c3939949", SHAFT_KEYWAY),
    ("716fd7b2", HUB_KEYWAY),
    ("a3da1129", HUB_KEYWAY),
    ("9fe9c133", "hub groove"),
    ("d3ad789a", PULLEY_FLANGE),
    ("0d87bd7b", PROFILE_CUTOUT),
    ("637d1251", BELT_TOOTH),
    ("8f02efd5", SHAFT_FLATS),
    ("f21423b1", SHAFT_GROOVE),
    ("721eaab2", SHAFT_ROUND_GROOVE),
    ("1271f71e", SHAFT_POLYGON),
    ("ffc9b2c7", SHAFT_CONE),
    ("773208fc", SHAFT_SLOT),
    ("0ebe7050", SHAFT_SLOT),
    ("2f9f853c", SHAFT_SLOT),
    ("557fe885", SHAFT_HOLE),
];
const SCALE: &str = "direct edit, scale";
const SPUR_GEAR: &str = "spur gear";
const SHAFT_KEYWAY: &str = "shaft keyway";
const HUB_KEYWAY: &str = "hub keyway";
const PULLEY_FLANGE: &str = "pulley flange";
const PROFILE_CUTOUT: &str = "profile cutout";
const BELT_TOOTH: &str = "belt tooth";
const SHAFT_FLATS: &str = "wrench flats of a shaft";
const SHAFT_GROOVE: &str = "groove of a shaft";
const SHAFT_ROUND_GROOVE: &str = "round groove of a shaft";
const SHAFT_POLYGON: &str = "polygon of a shaft";
const SHAFT_CONE: &str = "cone of a shaft";
const SHAFT_SLOT: &str = "slot of a shaft";
const SHAFT_HOLE: &str = "cross hole of a shaft";
const COIL: &str = "da1419b4";
const FACE_DRAFT: &str = "0009faf4";
const SPLIT: &str = "baa87183";
/// Its steps in the history go with what it was derived from.
pub const DERIVED_SURFACE: &str = "derived surface";
/// The class of a label that holds none (older and converted files).
const NONE: &str = "00000000";

/// By the node type of an entry that is no feature node.
const ENTRIES: &[(&str, &str)] = &[
    ("255d7ed7", "derived part"),
    ("27ecb60f", "derived assembly"),
    ("ec2d4c66", "imported mesh"),
    ("c098d3cf", "iFeature"),
    (crate::nodes::SKETCH_PATTERN, "sketch driven pattern"),
    ("39ddc933", "finishes"),
    ("cadc79f0", "A-side definition"),
    ("220226d5", "sketch blocks"),
    (crate::nodes::CLIENT_FEATURE, "client feature"),
    (crate::nodes::IMPORTED_FILE, "imported file"),
];

/// Where the class is all zeros: the node types of the first properties, for the kinds seen
/// without a class.
const PROPERTIES: &[(&[&str], &str)] = &[
    (
        &[
            "729abe28", "22947391", "8ef06c89", "90874d28", "402a8f9f", "4fb10cb8",
        ],
        COIL,
    ),
    (
        &[
            "ce52df40", "24bcb2f1", "90874d51", "90874d26", "d5daaa83", "d83ef271",
        ],
        FACE_DRAFT,
    ),
    (
        &["b8e19019", "90874d28", "24bcb2f1", "b8e19017", "22947391"],
        SPLIT,
    ),
];

fn look(table: &[(&str, &'static str)], key: &str) -> Option<&'static str> {
    table.iter().find(|(k, _)| *k == key).map(|(_, name)| *name)
}

/// Whether the class is the spur gear generator's.
pub fn is_spur_gear(class: &str) -> bool {
    look(CLASSES, class) == Some(SPUR_GEAR)
}

/// Whether the class is that of the generator of keyways in shafts.
pub fn is_shaft_keyway(class: &str) -> bool {
    look(CLASSES, class) == Some(SHAFT_KEYWAY)
}

/// Whether the class is that of a sheet metal fold.
pub fn is_fold(class: &str) -> bool {
    look(CLASSES, class) == Some(FOLD)
}

/// Is the class of a feature that of a Bend Part, a body bent at a line of a sketch?
pub fn is_bend_part(class: &str) -> bool {
    look(CLASSES, class) == Some(BEND_PART)
}

/// Whether the class is that of a sheet unfolded (true) or folded back (false).
pub fn unfolds(class: &str) -> Option<bool> {
    match look(CLASSES, class) {
        Some(UNFOLD) => Some(true),
        Some(REFOLD) => Some(false),
        _ => None,
    }
}

/// Whether the class is that of a sheet metal plate.
pub fn is_plate(class: &str) -> bool {
    look(CLASSES, class) == Some(PLATE)
}

/// Whether the class is that of the bend or the corner that Inventor lists beside a flange.
pub fn is_bend_or_corner(class: &str) -> bool {
    matches!(look(CLASSES, class), Some(BEND | CORNER))
}

/// Whether the class is that of the direct edit that scales bodies.
pub fn is_scale(class: &str) -> bool {
    look(CLASSES, class) == Some(SCALE)
}

/// Whether the class is that of the generator of keyways in hubs.
pub fn is_hub_keyway(class: &str) -> bool {
    look(CLASSES, class) == Some(HUB_KEYWAY)
}

/// Whether the class is that of `iSBeltToothT`, the tooth of a synchronous belt.
pub fn is_belt_tooth(class: &str) -> bool {
    look(CLASSES, class) == Some(BELT_TOOTH)
}

/// Which cut of the shaft generator the class is, if it is one.
pub fn shaft_cut(class: &str) -> Option<Form> {
    Some(match look(CLASSES, class)? {
        SHAFT_FLATS => Form::Flats,
        SHAFT_GROOVE => Form::Groove,
        SHAFT_ROUND_GROOVE => Form::RoundGroove,
        SHAFT_POLYGON => Form::Polygon,
        SHAFT_CONE => Form::Cone,
        SHAFT_SLOT => Form::Slot,
        SHAFT_HOLE => Form::Hole,
        _ => return None,
    })
}

/// Whether the class is that of `IPS40SeriesCutout`, the round pocket of an add-in for
/// aluminium profiles.
pub fn is_profile_cutout(class: &str) -> bool {
    look(CLASSES, class) == Some(PROFILE_CUTOUT)
}

/// Whether the class is that of the flanges the generator of belt pulleys makes.
pub fn is_pulley_flange(class: &str) -> bool {
    look(CLASSES, class) == Some(PULLEY_FLANGE)
}

/// What the entry is. `class`: that of its label; `node`: its node type; `properties`: the
/// node types of a feature's properties (empty for another entry). A kind that has no name
/// here is told by its class or, without one, by its node type.
pub fn name(class: &str, node: &str, properties: &[&str]) -> String {
    let by_properties = || {
        PROPERTIES
            .iter()
            .find(|(first, _)| properties.starts_with(first))
            .and_then(|(_, class)| look(CLASSES, class))
    };
    if class != NONE && !class.is_empty() {
        if let Some(name) = look(CLASSES, class).or_else(|| look(ENTRIES, node)) {
            return name.into();
        }
        return format!("class {class}");
    }
    look(ENTRIES, node)
        .or_else(by_properties)
        .map_or_else(|| format!("node type {node}"), Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kind_is_named_by_class_then_node_type_then_properties() {
        let feature = crate::nodes::FEATURE;
        assert_eq!(name("da1419b4", feature, &[]), "coil");
        // an iFeature has a class of its own for each definition
        assert_eq!(name("becb6165", "c098d3cf", &[]), "iFeature");
        assert_eq!(name(NONE, "27ecb60f", &[]), "derived assembly");
        let coil = [
            "729abe28", "22947391", "8ef06c89", "90874d28", "402a8f9f", "4fb10cb8", "90874d26",
        ];
        assert_eq!(name(NONE, feature, &coil), "coil");
        assert_eq!(name(NONE, feature, &coil[..3]), "node type 90874d91");
        assert_eq!(name("0d87bd7b", feature, &coil), "profile cutout");
        assert_eq!(name("637d1252", feature, &coil), "class 637d1252");
        assert_eq!(name("637d1251", feature, &coil), "belt tooth");
    }

    #[test]
    fn a_cut_of_the_shaft_generator_has_its_form() {
        assert_eq!(shaft_cut("f21423b1"), Some(Form::Groove));
        assert_eq!(shaft_cut("2f9f853c"), Some(Form::Slot));
        // an undercut is not read
        assert_eq!(shaft_cut("114eb16e"), None);
        assert_eq!(shaft_cut("637d1251"), None);
    }

    #[test]
    fn a_sheet_is_unfolded_or_folded_back() {
        assert_eq!(unfolds("1a406611"), Some(true));
        assert_eq!(unfolds("e9a3cc35"), Some(false));
        assert_eq!(unfolds("e8ff374c"), None);
    }

    #[test]
    fn no_class_stands_twice() {
        let mut seen: Vec<&str> = CLASSES.iter().map(|(class, _)| *class).collect();
        seen.sort_unstable();
        assert!(seen.windows(2).all(|w| w[0] != w[1]));
    }
}
