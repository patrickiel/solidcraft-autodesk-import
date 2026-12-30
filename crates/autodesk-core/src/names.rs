//! The names SolidCraft takes for a parameter.

/// Names SolidCraft's expressions keep for themselves and refuse as a parameter name
/// (0.68.0; case-sensitive). `tests/test_names.py` asks SolidCraft whether the list is whole.
pub const RESERVED_NAMES: &[&str] = &[
    "pi", "PI", // constants
    "abs", "acos", "acosh", "asin", "asinh", "atan", "atan2", "atanh", "ceil", "cos", "cosh",
    "eq", "exp", "floor", "ge", "gt", "hypot", "if", "le", "ln", "log", "log10", "lt", "max",
    "min", "mod", "ne", "pow", "round", "sign", "sin", "sinh", "sqrt", "tan", "tanh",
    "trunc", // functions
    "cm", "deg", "ft", "g", "in", "inch", "kg", "km", "lb", "m", "mil", "ml", "mm", "nm", "rad",
    "um", "yd", // units
];
