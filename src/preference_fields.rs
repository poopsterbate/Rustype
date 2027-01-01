//! Scalar order and bounds for the rt_transfer ABI. Pack switches follow this array.
pub const FIELDS: [(&str, i32, i32); 14] = [
    ("Theme", 0, 2),
    ("Accent", -1, 0xffffff),
    ("Scale", 80, 180),
    ("Spacing", 0, 2),
    ("Traditional", 0, 1),
    ("AutoEnglish", 0, 1),
    ("Completions", 0, 1),
    ("Emoji", 0, 1),
    ("SwitchPopup", 0, 1),
    ("IdleSeconds", 0, 60),
    ("SuggestionDelayMs", 0, 1000),
    ("HoverMs", 0, 2000),
    ("TranslateOnPause", 0, 1),
    ("Language", 0, 679),
];
