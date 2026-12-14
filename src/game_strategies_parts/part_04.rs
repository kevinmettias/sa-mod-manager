/// How San Andreas readmes rule `ModLoader` out: English, then the readme
/// language packs (Portuguese, Spanish, Russian, Polish). Matched against the
/// readme lowercased in full, so a Cyrillic phrase matches its capitals too.
const SA_MODLOADER_VETO_PHRASES: [&str; 22] = [
    "not compatible with modloader",
    "not compatible with mod loader",
    "not compatible with mod-loader",
    "do not use modloader",
    "don't use modloader",
    "não é compatível com o modloader",
    "não é compatível com modloader",
    "incompatível com o modloader",
    "não use o modloader",
    "não use modloader",
    "nao use modloader",
    "no es compatible con modloader",
    "no es compatible con el modloader",
    "incompatible con modloader",
    "no uses modloader",
    "no use modloader",
    "no usar modloader",
    "не совместим с modloader",
    "несовместим с modloader",
    "не используйте modloader",
    "nie jest kompatybilny z modloaderem",
    "nie używaj modloadera",
];

/// How San Andreas readmes name the method without `ModLoader`, in English and
/// the readme language packs.
const SA_MODLOADER_FREE_PHRASES: [&str; 11] = [
    "without modloader",
    "without mod loader",
    "sem modloader",
    "sem mod loader",
    "sin modloader",
    "sin mod loader",
    "bez modloadera",
    "bez modloader",
    "без modloader",
    "без mod loader",
    "без модлоадер",
];

/// How San Andreas readmes name `ModLoader`, lowercased.
const SA_MODLOADER_NAMES: [&str; 4] = ["modloader", "mod loader", "mod-loader", "модлоадер"];
