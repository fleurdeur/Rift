// Bundled Spicetify theme palettes. These are installed to the app data
// directory on first run and then loaded from disk like user themes.
pub const BUNDLED: &[(&str, &str)] = &[
    ("Blossom/color.ini", include_str!("../themes/Blossom/color.ini")),
    ("BurntSienna/color.ini", include_str!("../themes/BurntSienna/color.ini")),
    ("Default/color.ini", include_str!("../themes/Default/color.ini")),
    ("Dreary/color.ini", include_str!("../themes/Dreary/color.ini")),
    ("Dribbblish/color.ini", include_str!("../themes/Dribbblish/color.ini")),
    ("Flow/color.ini", include_str!("../themes/Flow/color.ini")),
    ("Matte/color.ini", include_str!("../themes/Matte/color.ini")),
    ("Nightlight/color.ini", include_str!("../themes/Nightlight/color.ini")),
    ("Onepunch/color.ini", include_str!("../themes/Onepunch/color.ini")),
    ("SharkBlue/color.ini", include_str!("../themes/SharkBlue/color.ini")),
    ("Sleek/color.ini", include_str!("../themes/Sleek/color.ini")),
    ("StarryNight/color.ini", include_str!("../themes/StarryNight/color.ini")),
    ("text/color.ini", include_str!("../themes/text/color.ini")),
    ("Turntable/color.ini", include_str!("../themes/Turntable/color.ini")),
    ("Ziro/color.ini", include_str!("../themes/Ziro/color.ini")),
];
