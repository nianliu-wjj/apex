//! `no_std` icon geometry and metadata (name, category, keywords), sourced from Lucide.
//!
//! Icons are generated from `lucide-static` (ISC License); see `LICENSE-LUCIDE`.
//! Each icon is a 24x24 stroked path; renderers apply `currentColor` and a 2px stroke.

#![no_std]

extern crate alloc;

use alloc::format;
use alloc::string::String;

mod font;
pub use font::{IconCatalog, IconFont, IconFontLicense, ResolvedIcon};

/// One 24x24 stroked icon with searchable metadata.
#[derive(Debug, Clone, Copy)]
pub struct IconData {
    name: &'static str,
    category: &'static str,
    keywords: &'static str,
    path: &'static str,
}

impl IconData {
    const fn new(
        name: &'static str,
        category: &'static str,
        keywords: &'static str,
        path: &'static str,
    ) -> Self {
        Self {
            name,
            category,
            keywords,
            path,
        }
    }

    /// Kebab-case icon name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        self.name
    }

    /// Coarse browsing category (navigation/files/actions/...).
    #[must_use]
    pub const fn category(self) -> &'static str {
        self.category
    }

    /// `|`-separated search keywords.
    #[must_use]
    pub const fn keywords(self) -> &'static str {
        self.keywords
    }

    /// SVG path commands on a 24x24 viewBox (stroked, not filled).
    #[must_use]
    pub const fn path(self) -> &'static str {
        self.path
    }
}

/// All bundled icons, curated for common UI use then enriched by tags.
pub static ICONS: &[IconData] = &[
    IconData::new(
        "airplay",
        "media",
        "stream|cast|mirroring|screen|monitor|macos|osx",
        "M5 17H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2h-1 m12 15 5 6H7Z",
    ),
    IconData::new(
        "alarm-clock",
        "communication",
        "clock|time|hour|minute|second|timestamp|timer|duration|interval|frequency|schedule|deadline|pending|delayed|watch|history|morning",
        "M4 13A8 8 0 1 0 20 13A8 8 0 1 0 4 13Z M12 9v4l2 2 M5 3 2 6 m22 6-3-3 M6.38 18.7 4 21 M17.64 18.67 20 21",
    ),
    IconData::new(
        "app-window",
        "data",
        "application|app|window|gui|interface|modal|popup|menu bar|pane|executable|instance|integration|software",
        "M4 4H20A2 2 0 0 1 22 6V18A2 2 0 0 1 20 20H4A2 2 0 0 1 2 18V6A2 2 0 0 1 4 4Z M14 4v4 M18 4v4 M2 8h20",
    ),
    IconData::new(
        "armchair",
        "communication",
        "sofa|furniture|leisure|lounge|loveseat|couch",
        "M19 9V6a2 2 0 0 0-2-2H7a2 2 0 0 0-2 2v3 M3 16a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-5a2 2 0 0 0-4 0v1.5a.5.5 0 0 1-.5.5h-9a.5.5 0 0 1-.5-.5V11a2 2 0 0 0-4 0z M5 18v2 M19 18v2",
    ),
    IconData::new(
        "atom",
        "media",
        "atomic|nuclear|physics|particle|element|molecule|electricity|energy|chemistry",
        "M11 12A1 1 0 1 0 13 12A1 1 0 1 0 11 12Z M20.2 20.2c2.04-2.03.02-7.36-4.5-11.9-4.54-4.52-9.87-6.54-11.9-4.5-2.04 2.03-.02 7.36 4.5 11.9 4.54 4.52 9.87 6.54 11.9 4.5 M15.7 15.7c4.52-4.54 6.54-9.87 4.5-11.9-2.03-2.04-7.36-.02-11.9 4.5-4.52 4.54-6.54 9.87-4.5 11.9 2.03 2.04 7.36.02 11.9-4.5",
    ),
    IconData::new(
        "badge-check",
        "communication",
        "seal|emblem|rosette|insignia|sticker|stamp|label|award|achievement|certification|official|status|starburst|scalloped|shape|checkmark|done|completed|finished|successful|confirmed|verified|validated|approved|accepted|correct|valid|ticked|task|todo|selected|okay|ok|enabled|premium|vip|exclusive|pro|guarantee|warranty",
        "M3.85 8.62a4 4 0 0 1 4.78-4.77 4 4 0 0 1 6.74 0 4 4 0 0 1 4.78 4.78 4 4 0 0 1 0 6.74 4 4 0 0 1-4.77 4.78 4 4 0 0 1-6.75 0 4 4 0 0 1-4.78-4.77 4 4 0 0 1 0-6.76 m16 9-5.5 5.5L8 12",
    ),
    IconData::new(
        "banknote",
        "general",
        "currency|money|payment|bill|cash|funds|transaction|finance|salary",
        "M4 6H20A2 2 0 0 1 22 8V16A2 2 0 0 1 20 18H4A2 2 0 0 1 2 16V8A2 2 0 0 1 4 6Z M10 12A2 2 0 1 0 14 12A2 2 0 1 0 10 12Z M6 12h.01M18 12h.01",
    ),
    IconData::new(
        "battery-charging",
        "communication",
        "power|electricity|energy|accumulator|charge",
        "m11 7-3 5h4l-3 5 M14.856 6H16a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-2.935 M22 14v-4 M5.14 18H4a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h2.936",
    ),
    IconData::new(
        "beaker",
        "actions",
        "cup|lab|chemistry|experiment|test",
        "M4.5 3h15 M6 3v16a2 2 0 0 0 2 2h8a2 2 0 0 0 2-2V3 M6 14h12",
    ),
    IconData::new(
        "bed",
        "general",
        "sleep|hotel|furniture",
        "M2 4v16 M2 8h18a2 2 0 0 1 2 2v10 M2 17h20 M6 8v9",
    ),
    IconData::new(
        "bell-ring",
        "communication",
        "alarm|notification|sound|reminder",
        "M10.268 21a2 2 0 0 0 3.464 0 M22 8c0-2.3-.8-4.3-2-6 M3.262 15.326A1 1 0 0 0 4 17h16a1 1 0 0 0 .74-1.673C19.41 13.956 18 12.499 18 8A6 6 0 0 0 6 8c0 4.499-1.411 5.956-2.738 7.326 M4 2C2.8 3.7 2 5.7 2 8",
    ),
    IconData::new(
        "binary",
        "system",
        "digit|number|numeral|numeric|numerical|code|digits|computer|zero|one|boolean",
        "M16 14H16A2 2 0 0 1 18 16V18A2 2 0 0 1 16 20H16A2 2 0 0 1 14 18V16A2 2 0 0 1 16 14Z M8 4H8A2 2 0 0 1 10 6V8A2 2 0 0 1 8 10H8A2 2 0 0 1 6 8V6A2 2 0 0 1 8 4Z M6 20h4 M14 10h4 M6 14h2v6 M14 4h2v6",
    ),
    IconData::new(
        "bomb",
        "communication",
        "fatal|error|crash|blockbuster|mine|explosion|explode|explosive",
        "M2 13A9 9 0 1 0 20 13A9 9 0 1 0 2 13Z M14.35 4.65 16.3 2.7a2.41 2.41 0 0 1 3.4 0l1.6 1.6a2.4 2.4 0 0 1 0 3.4l-1.95 1.95 m22 2-1.5 1.5",
    ),
    IconData::new(
        "bone",
        "communication",
        "health|skeleton|skull|death|pets|dog",
        "M17 10c.7-.7 1.69 0 2.5 0a2.5 2.5 0 1 0 0-5 .5.5 0 0 1-.5-.5 2.5 2.5 0 1 0-5 0c0 .81.7 1.8 0 2.5l-7 7c-.7.7-1.69 0-2.5 0a2.5 2.5 0 0 0 0 5c.28 0 .5.22.5.5a2.5 2.5 0 1 0 5 0c0-.81-.7-1.8 0-2.5Z",
    ),
    IconData::new(
        "bot",
        "communication",
        "robot|ai|chat|assistant|chatbot|automation|machine-learning|ai-assistant|intelligent-assistant|agent",
        "M12 8V4H8 M6 8H18A2 2 0 0 1 20 10V18A2 2 0 0 1 18 20H6A2 2 0 0 1 4 18V10A2 2 0 0 1 6 8Z M2 14h2 M20 14h2 M15 13v2 M9 13v2",
    ),
    IconData::new(
        "braces",
        "data",
        "json|code|token|curly brackets|curly braces|data|{|}",
        "M8 3H7a2 2 0 0 0-2 2v5a2 2 0 0 1-2 2 2 2 0 0 1 2 2v5c0 1.1.9 2 2 2h1 M16 21h1a2 2 0 0 0 2-2v-5c0-1.1.9-2 2-2a2 2 0 0 1-2-2V5a2 2 0 0 0-2-2h-1",
    ),
    IconData::new(
        "brain",
        "weather",
        "medical|mind|mental|intellect|cerebral|consciousness|genius|artificial intelligence|ai|think|thought|insight|intelligent|smart|deep learning|machine learning|computing|skill|skills|expertise",
        "M12 18V5 M15 13a4.17 4.17 0 0 1-3-4 4.17 4.17 0 0 1-3 4 M17.707 6.294A3 3 0 1 0 12 5a3 3 0 1 0-5.707 1.294 M17.996 5.125a4 4 0 0 1 2.526 5.77 M18 18a4 4 0 0 0 2-7.465 M19.967 17.482a4 4 0 1 1-7.967.517 4 4 0 1 1-7.967-.517 M6 18a4 4 0 0 1-2-7.465 M6.004 5.125a4 4 0 0 0-2.526 5.77",
    ),
    IconData::new(
        "brush",
        "navigation",
        "clean|sweep|refactor|remove|draw|paint|color|artist",
        "m11 10 3 3 M6.5 21A3.5 3.5 0 1 0 3 17.5a2.62 2.62 0 0 1-.708 1.792A1 1 0 0 0 3 21z M9.969 17.031 21.378 5.624a1 1 0 0 0-3.002-3.002L6.967 14.031",
    ),
    IconData::new(
        "cake",
        "communication",
        "birthday|birthdate|celebration|party|surprise|gateaux|dessert|fondant|icing sugar|sweet|baking|candles|wish",
        "M20 21v-8a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8 M4 16s.5-1 2-1 2.5 2 4 2 2.5-2 4-2 2.5 2 4 2 2-1 2-1 M2 21h20 M7 8v3 M12 8v3 M17 8v3 M7 4h.01 M12 4h.01 M17 4h.01",
    ),
    IconData::new(
        "calculator",
        "communication",
        "count|calculating machine|budget",
        "M6 2H18A2 2 0 0 1 20 4V20A2 2 0 0 1 18 22H6A2 2 0 0 1 4 20V4A2 2 0 0 1 6 2Z M8 6L16 6 M16 14L16 18 M16 10h.01 M12 10h.01 M8 10h.01 M12 14h.01 M8 14h.01 M12 18h.01 M8 18h.01",
    ),
    IconData::new(
        "cast",
        "media",
        "stream|streaming|screen|display|wireless|broadcast|transmit|media|receiver|remote display|screen sharing|media streaming",
        "M2 8V6a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2h-6 M2 12a9 9 0 0 1 8 8 M2 16a5 5 0 0 1 4 4 M2 20L2.01 20",
    ),
    IconData::new(
        "cat",
        "communication",
        "animal|pet|kitten|feline",
        "M12 5c.67 0 1.35.09 2 .26 1.78-2 5.03-2.84 6.42-2.26 1.4.58-.42 7-.42 7 .57 1.07 1 2.24 1 3.44C21 17.9 16.97 21 12 21s-9-3-9-7.56c0-1.25.5-2.4 1-3.44 0 0-1.89-6.42-.5-7s4.72.23 6.5 2.23A9 9 0 0 1 12 5 M8 14v.5 M16 14v.5 M11.25 16.25h1.5L12 17z",
    ),
    IconData::new(
        "chart-pie",
        "data",
        "diagram|graph|visualization|data|analytics|analysis|statistics|presentation|reporting|data visualisation|visualisation|analyze|kpi|metrics|insights",
        "M21 12c.552 0 1.005-.449.95-.998a10 10 0 0 0-8.953-8.951c-.55-.055-.998.398-.998.95v8a1 1 0 0 0 1 1z M21.21 15.89A10 10 0 1 1 8 2.83",
    ),
    IconData::new(
        "chart-line",
        "data",
        "diagram|graph|visualization|data|analytics|analysis|statistics|presentation|reporting|data visualisation|visualisation|analyze|kpi|metrics|insights",
        "M3 3v16a2 2 0 0 0 2 2h16 m19 9-5 5-4-4-3 3",
    ),
    IconData::new(
        "chef-hat",
        "communication",
        "toque blanche|culinary cap|cooking|baking|culinary|gastronomy|food|kitchen|restaurant|cuisine|catering|meal|dining|gourmet|apron|uniform|menu|toque|cook|baker|cookery|headwear|headgear|cap|kitchen staff|culinary professional|food service|hospitality",
        "M10 11v5 M14 11v5 M6 12.65c0-.457-.316-.844-.727-1.041A4 4 0 0 1 7.52 4.034a1.53 1.53 0 0 0 1.367-.547 4 4 0 0 1 6.225 0 1.53 1.53 0 0 0 1.367.547 4 4 0 0 1 2.248 7.575c-.411.197-.727.584-.727 1.04V19a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2z M6 16h12",
    ),
    IconData::new(
        "cherry",
        "general",
        "fruit|food",
        "M2 17a5 5 0 0 0 10 0c0-2.76-2.5-5-5-3-2.5-2-5 .24-5 3 M12 17a5 5 0 0 0 10 0c0-2.76-2.5-5-5-3-2.5-2-5 .24-5 3 M7 14c3.22-2.91 4.29-8.75 5-12 1.66 2.38 4.94 9 5 12 M22 9c-4.29 0-7.14-2.33-10-7 5.71 0 10 4.67 10 7",
    ),
    IconData::new(
        "circuit-board",
        "general",
        "computing|electricity|electronics",
        "M5 3H19A2 2 0 0 1 21 5V19A2 2 0 0 1 19 21H5A2 2 0 0 1 3 19V5A2 2 0 0 1 5 3Z M11 9h4a2 2 0 0 0 2-2V3 M7 9A2 2 0 1 0 11 9A2 2 0 1 0 7 9Z M7 21v-4a2 2 0 0 1 2-2h4 M13 15A2 2 0 1 0 17 15A2 2 0 1 0 13 15Z",
    ),
    IconData::new(
        "clapperboard",
        "media",
        "movie|film|video|camera|cinema|cut|action|television|tv|show|entertainment",
        "m12.296 3.464 3.02 3.956 M20.2 6 3 11l-.9-2.4c-.3-1.1.3-2.2 1.3-2.5l13.5-4c1.1-.3 2.2.3 2.5 1.3z M3 11h18v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z m6.18 5.276 3.1 3.899",
    ),
    IconData::new(
        "cog",
        "communication",
        "cog|cogwheel|gear|pinion|sprocket|settings|configuration|preferences|options|customization|controls|control panel|edit|tools|computing|fixed|build|construction|parts",
        "M11 10.27 7 3.34 m11 13.73-4 6.93 M12 22v-2 M12 2v2 M14 12h8 m17 20.66-1-1.73 m17 3.34-1 1.73 M2 12h2 m20.66 17-1.73-1 m20.66 7-1.73 1 m3.34 17 1.73-1 m3.34 7 1.73 1 M10 12A2 2 0 1 0 14 12A2 2 0 1 0 10 12Z M4 12A8 8 0 1 0 20 12A8 8 0 1 0 4 12Z",
    ),
    IconData::new(
        "coins",
        "general",
        "digit|number|numeral|numeric|numerical|money|cash|finance|gamble",
        "M13.744 17.736a6 6 0 1 1-7.48-7.48 M15 6h1v4 m6.134 14.768.866-.5 2 3.464 M10 8A6 6 0 1 0 22 8A6 6 0 1 0 10 8Z",
    ),
    IconData::new(
        "component",
        "general",
        "design|element|group|module|part|symbol",
        "M15.536 11.293a1 1 0 0 0 0 1.414l2.376 2.377a1 1 0 0 0 1.414 0l2.377-2.377a1 1 0 0 0 0-1.414l-2.377-2.377a1 1 0 0 0-1.414 0z M2.297 11.293a1 1 0 0 0 0 1.414l2.377 2.377a1 1 0 0 0 1.414 0l2.377-2.377a1 1 0 0 0 0-1.414L6.088 8.916a1 1 0 0 0-1.414 0z M8.916 17.912a1 1 0 0 0 0 1.415l2.377 2.376a1 1 0 0 0 1.414 0l2.377-2.376a1 1 0 0 0 0-1.415l-2.377-2.376a1 1 0 0 0-1.414 0z M8.916 4.674a1 1 0 0 0 0 1.414l2.377 2.376a1 1 0 0 0 1.414 0l2.377-2.376a1 1 0 0 0 0-1.414l-2.377-2.377a1 1 0 0 0-1.414 0z",
    ),
    IconData::new(
        "construction",
        "security",
        "roadwork|maintenance|blockade|barricade",
        "M3 6H21A1 1 0 0 1 22 7V13A1 1 0 0 1 21 14H3A1 1 0 0 1 2 13V7A1 1 0 0 1 3 6Z M17 14v7 M7 14v7 M17 3v3 M7 3v3 M10 14 2.3 6.3 m14 6 7.7 7.7 m8 6 8 8",
    ),
    IconData::new(
        "contact",
        "people",
        "user|person|family|friend|acquaintance|listing|networking",
        "M16 2v2 M7 21v-2a2 2 0 0 1 2-2h6a2 2 0 0 1 2 2v2 M8 2v2 M9 10A3 3 0 1 0 15 10A3 3 0 1 0 9 10Z M5 3H19A2 2 0 0 1 21 5V19A2 2 0 0 1 19 21H5A2 2 0 0 1 3 19V5A2 2 0 0 1 5 3Z",
    ),
    IconData::new(
        "container",
        "system",
        "storage|shipping|freight|supply chain|environment|devops|code|coding",
        "M22 7.7c0-.6-.4-1.2-.8-1.5l-6.3-3.9a1.72 1.72 0 0 0-1.7 0l-10.3 6c-.5.2-.9.8-.9 1.4v6.6c0 .5.4 1.2.8 1.5l6.3 3.9a1.72 1.72 0 0 0 1.7 0l10.3-6c.5-.3.9-1 .9-1.5Z M10 21.9V14L2.1 9.1 m10 14 11.9-6.9 M14 19.8v-8.1 M18 17.5V9.4",
    ),
    IconData::new(
        "contrast",
        "media",
        "display|accessibility",
        "M2 12A10 10 0 1 0 22 12A10 10 0 1 0 2 12Z M12 18a6 6 0 0 0 0-12z",
    ),
    IconData::new(
        "cookie",
        "general",
        "biscuit|snack|dessert|food|sweet|bakery|consent|privacy|legal|tracking|browser|website",
        "M11 17h.01 M11.496 2c.324-.016.558.292.529.615a4 4 0 0 0 4.235 4.368.713.713 0 0 1 .758.757 4 4 0 0 0 4.366 4.237c.323-.03.63.204.614.527a10 10 0 0 1-2.915 6.566A1 1 0 1 1 4.93 4.918 10 10 0 0 1 11.496 2 M12 12h.01 M16 16h.01 M16 3h.01 M21 4h.01 M21 8h.01 M7 14h.01 M9 8h.01",
    ),
    IconData::new(
        "crosshair",
        "general",
        "aim|target",
        "M2 12A10 10 0 1 0 22 12A10 10 0 1 0 2 12Z M22 12L18 12 M6 12L2 12 M12 6L12 2 M12 22L12 18",
    ),
    IconData::new(
        "crown",
        "actions",
        "diadem|tiara|circlet|corona|king|ruler|winner|favorite|favourite|premium|vip|exclusive|pro",
        "M11.562 3.266a.5.5 0 0 1 .876 0L15.39 8.87a1 1 0 0 0 1.516.294L21.183 5.5a.5.5 0 0 1 .798.519l-2.834 10.246a1 1 0 0 1-.956.734H5.81a1 1 0 0 1-.957-.734L2.02 6.02a.5.5 0 0 1 .798-.519l4.276 3.664a1 1 0 0 0 1.516-.294z M5 21h14",
    ),
    IconData::new(
        "diamond",
        "media",
        "square|rectangle|oblique|rhombus|shape|suit|playing|cards",
        "M2.7 10.3a2.41 2.41 0 0 0 0 3.41l7.59 7.59a2.41 2.41 0 0 0 3.41 0l7.59-7.59a2.41 2.41 0 0 0 0-3.41L13.7 2.71a2.41 2.41 0 0 0-3.41 0Z",
    ),
    IconData::new(
        "dna",
        "actions",
        "gene|gmo|helix|heredity|chromosome|nucleic acid",
        "m10 16 1.5 1.5 m14 8-1.5-1.5 M15 2c-1.798 1.998-2.518 3.995-2.807 5.993 m16.5 10.5 1 1 m17 6-2.891-2.891 M2 15c6.667-6 13.333 0 20-6 m20 9 .891.891 M3.109 14.109 4 15 m6.5 12.5 1 1 m7 18 2.891 2.891 M9 22c1.798-1.998 2.518-3.995 2.807-5.993",
    ),
    IconData::new(
        "dog",
        "general",
        "animal|pet|puppy|hound|canine",
        "M11.25 16.25h1.5L12 17z M16 14v.5 M4.42 11.247A13.2 13.2 0 0 0 4 14.556C4 18.728 7.582 21 12 21s8-2.272 8-6.444a11.7 11.7 0 0 0-.493-3.309 M8 14v.5 M8.5 8.5c-.384 1.05-1.083 2.028-2.344 2.5-1.931.722-3.576-.297-3.656-1-.113-.994 1.177-6.53 4-7 1.923-.321 3.651.845 3.651 2.235A7.5 7.5 0 0 1 14 5.277c0-1.39 1.844-2.598 3.767-2.277 2.823.47 4.113 6.006 4 7-.08.703-1.725 1.722-3.656 1-1.261-.472-1.855-1.45-2.239-2.5",
    ),
    IconData::new(
        "door-open",
        "communication",
        "entrance|entry|exit|ingress|egress|gate|gateway|emergency exit|quit",
        "M10 21H2 M10 3H7a2 2 0 0 0-2 2v16 M14 12h.01 M19 21V5a2 2 0 0 0-1.675-1.974l-6.163-1.013A1 1 0 0 0 10 3v18a1 1 0 0 0 1.124.992z M22 21h-3",
    ),
    IconData::new(
        "droplet",
        "communication",
        "water|weather|liquid|fluid|wet|moisture|damp|bead|globule",
        "M12 22a7 7 0 0 0 7-7c0-2-1-3.9-3-5.5s-3.5-4-4-6.5c-.5 2.5-2 4.9-4 6.5S5 13 5 15a7 7 0 0 0 7 7",
    ),
    IconData::new(
        "drum",
        "media",
        "drummer|kit|sticks|instrument|beat|bang|bass|backing track|band|play|performance|concert|march|music|audio|sound|noise|loud",
        "m2 2 8 8 m22 2-8 8 M2 9A10 5 0 1 0 22 9A10 5 0 1 0 2 9Z M7 13.4v7.9 M12 14v8 M17 13.4v7.9 M2 9v8a10 5 0 0 0 20 0V9",
    ),
    IconData::new(
        "dumbbell",
        "communication",
        "barbell|weight|workout|gym",
        "M17.596 12.768a2 2 0 1 0 2.829-2.829l-1.768-1.767a2 2 0 0 0 2.828-2.829l-2.828-2.828a2 2 0 0 0-2.829 2.828l-1.767-1.768a2 2 0 1 0-2.829 2.829z m2.5 21.5 1.4-1.4 m20.1 3.9 1.4-1.4 M5.343 21.485a2 2 0 1 0 2.829-2.828l1.767 1.768a2 2 0 1 0 2.829-2.829l-6.364-6.364a2 2 0 1 0-2.829 2.829l1.768 1.767a2 2 0 0 0-2.828 2.829z m9.6 14.4 4.8-4.8",
    ),
    IconData::new(
        "ear",
        "media",
        "hearing|noise|audio|accessibility",
        "M6 8.5a6.5 6.5 0 1 1 13 0c0 6-6 6-6 10a3.5 3.5 0 1 1-7 0 M15 8.5a2.5 2.5 0 0 0-5 0v1a2 2 0 1 1 0 4",
    ),
    IconData::new(
        "earth",
        "communication",
        "world|browser|language|translate|globe|www|http|https|website",
        "M21.54 15H17a2 2 0 0 0-2 2v4.54 M7 3.34V5a3 3 0 0 0 3 3 2 2 0 0 1 2 2c0 1.1.9 2 2 2a2 2 0 0 0 2-2c0-1.1.9-2 2-2h3.17 M11 21.95V18a2 2 0 0 0-2-2 2 2 0 0 1-2-2v-1a2 2 0 0 0-2-2H2.05 M2 12A10 10 0 1 0 22 12A10 10 0 1 0 2 12Z",
    ),
    IconData::new(
        "egg",
        "communication",
        "bird|chicken|nest|hatch|shell|incubate|soft boiled|hard|breakfast|brunch|morning|easter",
        "M12 2C8 2 4 8 4 14a8 8 0 0 0 16 0c0-6-4-12-8-12",
    ),
    IconData::new(
        "eclipse",
        "media",
        "lunar|solar|crescent moon|sun|earth|day|night|planet|space|mode|dark|light|toggle|switch|color|css|styles|display|accessibility|contrast|brightness|blend|shade",
        "M2 12A10 10 0 1 0 22 12A10 10 0 1 0 2 12Z M12 2a7 7 0 1 0 10 10",
    ),
    IconData::new(
        "eraser",
        "navigation",
        "minus|remove|delete|cancel|erase|subtract|reduce|clear|exclude|-|pencil|drawing|undo|trash",
        "M21 21H8a2 2 0 0 1-1.42-.587l-3.994-3.999a2 2 0 0 1 0-2.828l10-10a2 2 0 0 1 2.829 0l5.999 6a2 2 0 0 1 0 2.828L12.834 21 m5.082 11.09 8.828 8.828",
    ),
    IconData::new(
        "euro",
        "communication",
        "currency|money|cash|banknote|funds|finance|payment|balance|transaction|bill|invoice|receipt|fee|subscription|price|cost|amount|revenue|income|expense|banking|exchange|financial|economy|pricing|prices|monetization",
        "M4 10h12 M4 14h9 M19 6a7.7 7.7 0 0 0-5.2-2A7.9 7.9 0 0 0 6 12c0 4.4 3.5 8 7.8 8 2 0 3.8-.8 5.2-2",
    ),
    IconData::new(
        "expand",
        "actions",
        "expand|unfold|scale|fullscreen|maximize|minimize|contract",
        "m15 15 6 6 m15 9 6-6 M21 16v5h-5 M21 8V3h-5 M3 16v5h5 m3 21 6-6 M3 8V3h5 M9 9 3 3",
    ),
    IconData::new(
        "feather",
        "communication",
        "quill|plume|writing|author|literature|poetry|manuscript|bird|plumage|lightweight|soft",
        "M14.086 18.412A2 2 0 0 1 12.67 19H5v-7.672a2 2 0 0 1 .586-1.414L11.75 3.75a6 6 0 1 1 8.49 8.49z M16 8 2 22 M17.488 15H9",
    ),
    IconData::new(
        "fence",
        "communication",
        "picket|panels|woodwork|diy|materials|suburban|garden|property|territory",
        "M4 3 2 5v15c0 .6.4 1 1 1h2c.6 0 1-.4 1-1V5Z M6 8h4 M6 18h4 m12 3-2 2v15c0 .6.4 1 1 1h2c.6 0 1-.4 1-1V5Z M14 8h4 M14 18h4 m20 3-2 2v15c0 .6.4 1 1 1h2c.6 0 1-.4 1-1V5Z",
    ),
    IconData::new(
        "ferris-wheel",
        "communication",
        "big wheel|daisy wheel|observation|attraction|entertainment|amusement park|theme park|funfair",
        "M10 12A2 2 0 1 0 14 12A2 2 0 1 0 10 12Z M12 2v4 m6.8 15-3.5 2 m20.7 7-3.5 2 M6.8 9 3.3 7 m20.7 17-3.5-2 m9 22 3-8 3 8 M8 22h8 M18 18.7a9 9 0 1 0-12 0",
    ),
    IconData::new(
        "fish",
        "general",
        "dish|restaurant|course|meal|seafood|pet|sea|marine",
        "M6.5 12c.94-3.46 4.94-6 8.5-6s6.06 2.54 7 6c-.94 3.47-3.44 6-7 6s-7.56-2.53-8.5-6 M18 12v.5 M16 17.93a9.77 9.77 0 0 1 0-11.86 M7 10.67C7 8 5.58 5.97 2.73 5.5c-1 1.5-1 5 .23 6.5-1.24 1.5-1.24 5-.23 6.5C5.58 18.03 7 16 7 13.33 M10.46 7.26C10.2 5.88 9.17 4.24 8 3h5.8a2 2 0 0 1 1.98 1.67l.23 1.4 m16.01 17.93-.23 1.4A2 2 0 0 1 13.8 21H9.5a5.96 5.96 0 0 0 1.49-3.98",
    ),
    IconData::new(
        "flashlight",
        "system",
        "torch|light|beam|emergency|safety|tool|bright",
        "M12 13v1 M17 2a1 1 0 0 1 1 1v4a3 3 0 0 1-.6 1.8l-.6.8A4 4 0 0 0 16 12v8a2 2 0 0 1-2 2h-4a2 2 0 0 1-2-2v-8a4 4 0 0 0-.8-2.4l-.6-.8A3 3 0 0 1 6 7V3a1 1 0 0 1 1-1z M6 6h12",
    ),
    IconData::new(
        "flower",
        "communication",
        "sustainability|nature|plant|spring",
        "M9 12A3 3 0 1 0 15 12A3 3 0 1 0 9 12Z M12 16.5A4.5 4.5 0 1 1 7.5 12 4.5 4.5 0 1 1 12 7.5a4.5 4.5 0 1 1 4.5 4.5 4.5 4.5 0 1 1-4.5 4.5 M12 7.5V9 M7.5 12H9 M16.5 12H15 M12 16.5V15 m8 8 1.88 1.88 M14.12 9.88 16 8 m8 16 1.88-1.88 M14.12 14.12 16 16",
    ),
    IconData::new(
        "focus",
        "media",
        "camera|lens|photo|dashed",
        "M9 12A3 3 0 1 0 15 12A3 3 0 1 0 9 12Z M3 7V5a2 2 0 0 1 2-2h2 M17 3h2a2 2 0 0 1 2 2v2 M21 17v2a2 2 0 0 1-2 2h-2 M7 21H5a2 2 0 0 1-2-2v-2",
    ),
    IconData::new(
        "footprints",
        "general",
        "steps|walking|foot|feet|trail|shoe",
        "M4 16v-2.38C4 11.5 2.97 10.5 3 8c.03-2.72 1.49-6 4.5-6C9.37 2 10 3.8 10 5.5c0 3.11-2 5.66-2 8.68V16a2 2 0 1 1-4 0 M20 20v-2.38c0-2.12 1.03-3.12 1-5.62-.03-2.72-1.49-6-4.5-6C14.63 6 14 7.8 14 9.5c0 3.11 2 5.66 2 8.68V20a2 2 0 1 0 4 0 M16 17h4 M4 13h4",
    ),
    IconData::new(
        "frame",
        "system",
        "logo|design|tool",
        "M22 6L2 6 M22 18L2 18 M6 2L6 22 M18 2L18 22",
    ),
    IconData::new(
        "fuel",
        "communication",
        "filling-station|gas|petrol|tank",
        "M14 13h2a2 2 0 0 1 2 2v2a2 2 0 0 0 4 0v-6.998a2 2 0 0 0-.59-1.42L18 5 M14 21V5a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v16 M2 21h13 M3 9h11",
    ),
    IconData::new(
        "gauge",
        "data",
        "dashboard|dial|meter|speed|pressure|measure|level",
        "m12 14 4-4 M3.34 19a10 10 0 1 1 17.32 0",
    ),
    IconData::new(
        "gavel",
        "general",
        "justice|law|court|judgment|legal|hands|penalty|decision|authority|hammer|mallet",
        "m14 13-8.381 8.38a1 1 0 0 1-3.001-3l8.384-8.381 m16 16 6-6 m21.5 10.5-8-8 m8 8 6-6 m8.5 7.5 8 8",
    ),
    IconData::new(
        "gem",
        "actions",
        "diamond|crystal|ruby|jewellery|price|special|present|gift|ring|wedding|proposal|marriage|rubygems|premium|vip|exclusive|pro",
        "M10.5 3 8 9l4 13 4-13-2.5-6 M17 3a2 2 0 0 1 1.6.8l3 4a2 2 0 0 1 .013 2.382l-7.99 10.986a2 2 0 0 1-3.247 0l-7.99-10.986A2 2 0 0 1 2.4 7.8l2.998-3.997A2 2 0 0 1 7 3z M2 9h20",
    ),
    IconData::new(
        "ghost",
        "communication",
        "spirit|haunt|specter|apparition|wraith|shade|phantom|entity|shadow|silhouette|pac-man|spooky|halloween|haunted|invisible|hidden|empty|dead|obsolete|outdated|arcade|classic|retro|costume|sheet",
        "M15 10v1 M7.528 20.472a1.6 1.6 0 0 1 2.277 0l1.057 1.056a1.6 1.6 0 0 0 2.276 0l1.057-1.056a1.6 1.6 0 0 1 2.277 0l1.114 1.114a1.4 1.4 0 0 0 2.414-1V10a8 8 0 0 0-16 0v10.586a1.4 1.4 0 0 0 2.414 1z M9 10v1",
    ),
    IconData::new(
        "glass-water",
        "communication",
        "beverage|drink|glass|water",
        "M5.116 4.104A1 1 0 0 1 6.11 3h11.78a1 1 0 0 1 .994 1.105L17.19 20.21A2 2 0 0 1 15.2 22H8.8a2 2 0 0 1-2-1.79z M6 12a5 5 0 0 1 6 0 5 5 0 0 0 6 0",
    ),
    IconData::new(
        "goal",
        "security",
        "flag|bullseye|result|outcome|objective|okr",
        "M12 13V2l8 4-8 4 M20.561 10.222a9 9 0 1 1-12.55-5.29 M8.002 9.997a5 5 0 1 0 8.9 2.02",
    ),
    IconData::new(
        "grape",
        "general",
        "fruit|wine|food",
        "M22 5V2l-5.89 5.89 M13.6 15.89A3 3 0 1 0 19.6 15.89A3 3 0 1 0 13.6 15.89Z M5.11 7.4A3 3 0 1 0 11.11 7.4A3 3 0 1 0 5.11 7.4Z M9.35 11.65A3 3 0 1 0 15.35 11.65A3 3 0 1 0 9.35 11.65Z M10.91 5.85A3 3 0 1 0 16.91 5.85A3 3 0 1 0 10.91 5.85Z M15.15 10.09A3 3 0 1 0 21.15 10.09A3 3 0 1 0 15.15 10.09Z M3.56 13.2A3 3 0 1 0 9.56 13.2A3 3 0 1 0 3.56 13.2Z M7.8 17.44A3 3 0 1 0 13.8 17.44A3 3 0 1 0 7.8 17.44Z M2 19A3 3 0 1 0 8 19A3 3 0 1 0 2 19Z",
    ),
    IconData::new(
        "grip",
        "navigation",
        "grab|dots|handle|move|drag",
        "M11 5A1 1 0 1 0 13 5A1 1 0 1 0 11 5Z M18 5A1 1 0 1 0 20 5A1 1 0 1 0 18 5Z M4 5A1 1 0 1 0 6 5A1 1 0 1 0 4 5Z M11 12A1 1 0 1 0 13 12A1 1 0 1 0 11 12Z M18 12A1 1 0 1 0 20 12A1 1 0 1 0 18 12Z M4 12A1 1 0 1 0 6 12A1 1 0 1 0 4 12Z M11 19A1 1 0 1 0 13 19A1 1 0 1 0 11 19Z M18 19A1 1 0 1 0 20 19A1 1 0 1 0 18 19Z M4 19A1 1 0 1 0 6 19A1 1 0 1 0 4 19Z",
    ),
    IconData::new(
        "group",
        "communication",
        "cubes|packages|parts|units|collection|cluster|gather|dashed",
        "M3 7V5c0-1.1.9-2 2-2h2 M17 3h2c1.1 0 2 .9 2 2v2 M21 17v2c0 1.1-.9 2-2 2h-2 M7 21H5c-1.1 0-2-.9-2-2v-2 M8 7H13A1 1 0 0 1 14 8V11A1 1 0 0 1 13 12H8A1 1 0 0 1 7 11V8A1 1 0 0 1 8 7Z M11 12H16A1 1 0 0 1 17 13V16A1 1 0 0 1 16 17H11A1 1 0 0 1 10 16V13A1 1 0 0 1 11 12Z",
    ),
    IconData::new(
        "guitar",
        "media",
        "acoustic|instrument|strings|riff|rock|band|country|concert|performance|play|lead|loud|music|audio|sound|noise",
        "m11.9 12.1 4.514-4.514 M20.1 2.3a1 1 0 0 0-1.4 0l-1.114 1.114A2 2 0 0 0 17 4.828v1.344a2 2 0 0 1-.586 1.414A2 2 0 0 1 17.828 7h1.344a2 2 0 0 0 1.414-.586L21.7 5.3a1 1 0 0 0 0-1.4z m6 16 2 2 M8.23 9.85A3 3 0 0 1 11 8a5 5 0 0 1 5 5 3 3 0 0 1-1.85 2.77l-.92.38A2 2 0 0 0 12 18a4 4 0 0 1-4 4 6 6 0 0 1-6-6 4 4 0 0 1 4-4 2 2 0 0 0 1.85-1.23z",
    ),
    IconData::new(
        "hand",
        "navigation",
        "wave|move|mouse|grab|welcome|hello|hi|greeting|goodbye|bye",
        "M18 11V6a2 2 0 0 0-2-2 2 2 0 0 0-2 2 M14 10V4a2 2 0 0 0-2-2 2 2 0 0 0-2 2v2 M10 10.5V6a2 2 0 0 0-2-2 2 2 0 0 0-2 2v8 M18 8a2 2 0 1 1 4 0v6a8 8 0 0 1-8 8h-2c-2.8 0-4.5-.86-5.99-2.34l-3.6-3.6a2 2 0 0 1 2.83-2.82L7 15",
    ),
    IconData::new(
        "hexagon",
        "actions",
        "shape|node.js|logo",
        "M21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16",
    ),
    IconData::new(
        "highlighter",
        "actions",
        "mark|text",
        "m9 11-6 6v3h9l3-3 m22 12-4.6 4.6a2 2 0 0 1-2.8 0l-5.2-5.2a2 2 0 0 1 0-2.8L14 4",
    ),
    IconData::new(
        "hospital",
        "communication",
        "infirmary|sanatorium|healthcare|doctor|hospice|clinic|emergency room|ward|building|medical|vet|sick|patient",
        "M12 7v4 M14 21v-3a2 2 0 0 0-4 0v3 M14 9h-4 M18 11h2a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2v-9a2 2 0 0 1 2-2h2 M18 21V5a2 2 0 0 0-2-2H8a2 2 0 0 0-2 2v16",
    ),
    IconData::new(
        "hotel",
        "general",
        "building|hostel|motel|inn",
        "M10 22v-6.57 M12 11h.01 M12 7h.01 M14 15.43V22 M15 16a5 5 0 0 0-6 0 M16 11h.01 M16 7h.01 M8 11h.01 M8 7h.01 M6 2H18A2 2 0 0 1 20 4V20A2 2 0 0 1 18 22H6A2 2 0 0 1 4 20V4A2 2 0 0 1 6 2Z",
    ),
    IconData::new(
        "hourglass",
        "communication",
        "clock|time|hour|minute|second|timestamp|timer|duration|interval|frequency|schedule|deadline|pending|delayed|watch|history|sandglass",
        "M5 22h14 M5 2h14 M17 22v-4.172a2 2 0 0 0-.586-1.414L12 12l-4.414 4.414A2 2 0 0 0 7 17.828V22 M7 2v4.172a2 2 0 0 0 .586 1.414L12 12l4.414-4.414A2 2 0 0 0 17 6.172V2",
    ),
    IconData::new(
        "import",
        "files",
        "save",
        "M12 3v12 m8 11 4 4 4-4 M8 5H4a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2h-4",
    ),
    IconData::new(
        "infinity",
        "communication",
        "unlimited|forever|loop|math|ci/cd|cicd|devops|pipeline",
        "M6 16c5 0 7-8 12-8a4 4 0 0 1 0 8c-5 0-7-8-12-8a4 4 0 1 0 0 8",
    ),
    IconData::new(
        "joystick",
        "general",
        "game|console|control stick",
        "M21 17a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v2a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2z M6 15v-2 M12 15V9 M9 6A3 3 0 1 0 15 6A3 3 0 1 0 9 6Z",
    ),
    IconData::new(
        "keyboard",
        "security",
        "layout|spell|settings|mouse",
        "M10 8h.01 M12 12h.01 M14 8h.01 M16 12h.01 M18 8h.01 M6 8h.01 M7 16h10 M8 12h.01 M4 4H20A2 2 0 0 1 22 6V18A2 2 0 0 1 20 20H4A2 2 0 0 1 2 18V6A2 2 0 0 1 4 4Z",
    ),
    IconData::new(
        "lamp",
        "general",
        "lighting|household|home|furniture",
        "M12 12v6 M4.077 10.615A1 1 0 0 0 5 12h14a1 1 0 0 0 .923-1.385l-3.077-7.384A2 2 0 0 0 15 2H9a2 2 0 0 0-1.846 1.23Z M8 20a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v1a1 1 0 0 1-1 1H9a1 1 0 0 1-1-1z",
    ),
    IconData::new(
        "landmark",
        "general",
        "bank|building|capitol|finance|money|museum|art gallery|hall|institute|pediment|portico|doric|columns|pillars|classical|architecture|government|institution|monument|site|history|historic|library|temple|ancient|structure|loan|lending",
        "M10 18v-7 M11.119 2.205a2 2 0 0 1 1.762 0l7.84 3.846A.5.5 0 0 1 20.5 7h-17a.5.5 0 0 1-.22-.949z M14 18v-7 M18 18v-7 M3 22h18 M6 18v-7",
    ),
    IconData::new(
        "languages",
        "data",
        "alphabet|character|text|font|typography|translate",
        "m5 8 6 6 m4 14 6-6 2-3 M2 5h12 M7 2h1 m22 22-5-10-5 10 M14 18h6",
    ),
    IconData::new(
        "laptop",
        "general",
        "computer|screen|remote",
        "M18 5a2 2 0 0 1 2 2v8.526a2 2 0 0 0 .212.897l1.068 2.127a1 1 0 0 1-.9 1.45H3.62a1 1 0 0 1-.9-1.45l1.068-2.127A2 2 0 0 0 4 15.526V7a2 2 0 0 1 2-2z M20.054 15.987H3.946",
    ),
    IconData::new(
        "leaf",
        "communication",
        "sustainability|nature|energy|plant|autumn",
        "M11 20a10 10 0 0 0 10-10 25.9 25.9 0 0 0-1.04-7.281 1 1 0 0 0-1.755-.325C15.833 5.5 13 5.5 9.8 6.1A7 7 0 0 0 11 20 M2 21a5 5 0 0 1 2.911-4.544C7.613 15.212 8.351 15.24 11 13",
    ),
    IconData::new(
        "library",
        "files",
        "books|reading|written|authors|stories|fiction|novels|information|knowledge|education|high school|university|college|academy|learning|study|research|collection|vinyl|records|albums|music|package|wiki|knowledge base",
        "m16 6 4 14 M12 6v14 M8 8v12 M4 4v16",
    ),
    IconData::new(
        "life-buoy",
        "files",
        "preserver|life belt|lifesaver|help|rescue|ship|ring|raft|inflatable|wheel|donut|customer service|customer support|helpdesk",
        "M2 12A10 10 0 1 0 22 12A10 10 0 1 0 2 12Z m4.93 4.93 4.24 4.24 m14.83 9.17 4.24-4.24 m14.83 14.83 4.24 4.24 m9.17 14.83-4.24 4.24 M8 12A4 4 0 1 0 16 12A4 4 0 1 0 8 12Z",
    ),
    IconData::new(
        "lightbulb",
        "general",
        "idea|bright|lights|suggest|suggestion",
        "M15 14c.2-1 .7-1.7 1.5-2.5 1-.9 1.5-2.2 1.5-3.5A6 6 0 0 0 6 8c0 1 .2 2.2 1.5 3.5.7.7 1.3 1.5 1.5 2.5 M9 18h6 M10 22h4",
    ),
    IconData::new(
        "loader",
        "general",
        "loading|wait|busy|progress|spinner|spinning|throbber",
        "M12 2v4 m16.2 7.8 2.9-2.9 M18 12h4 m16.2 16.2 2.9 2.9 M12 18v4 m4.9 19.1 2.9-2.9 M2 12h4 m4.9 4.9 2.9 2.9",
    ),
    IconData::new(
        "locate",
        "navigation",
        "map|gps|location|cross",
        "M2 12L5 12 M19 12L22 12 M12 2L12 5 M12 19L12 22 M5 12A7 7 0 1 0 19 12A7 7 0 1 0 5 12Z",
    ),
    IconData::new(
        "luggage",
        "general",
        "baggage|luggage|travel|suitcase",
        "M6 20a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2 M8 18V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v14 M10 20h4 M14 20A2 2 0 1 0 18 20A2 2 0 1 0 14 20Z M6 20A2 2 0 1 0 10 20A2 2 0 1 0 6 20Z",
    ),
    IconData::new(
        "magnet",
        "security",
        "horseshoe|lock|science|snap",
        "m12 15 4 4 M2.352 10.648a1.205 1.205 0 0 0 0 1.704l2.296 2.296a1.205 1.205 0 0 0 1.704 0l6.029-6.029a1 1 0 1 1 3 3l-6.029 6.029a1.205 1.205 0 0 0 0 1.704l2.296 2.296a1.205 1.205 0 0 0 1.704 0l6.365-6.367A1 1 0 0 0 8.716 4.282z m5 8 4 4",
    ),
    IconData::new(
        "martini",
        "communication",
        "cocktail|alcohol|beverage|bar|drink|glass|spirit|party|celebration|mixer",
        "M12 12 4.207 4.207A.707.707 0 0 1 4.707 3h14.586a.707.707 0 0 1 .5 1.207z M12 12v10 M7 22h10",
    ),
    IconData::new(
        "medal",
        "general",
        "prize|sports|winner|trophy|award|achievement",
        "M7.21 15 2.66 7.14a2 2 0 0 1 .13-2.2L4.4 2.8A2 2 0 0 1 6 2h12a2 2 0 0 1 1.6.8l1.6 2.14a2 2 0 0 1 .14 2.2L16.79 15 M11 12 5.12 2.2 m13 12 5.88-9.8 M8 7h8 M7 17A5 5 0 1 0 17 17A5 5 0 1 0 7 17Z M12 18v-2h-.5",
    ),
    IconData::new(
        "megaphone",
        "communication",
        "advertisement|announcement|attention|alert|loudspeaker|megaphone|notification",
        "M11 6a13 13 0 0 0 8.4-2.8A1 1 0 0 1 21 4v12a1 1 0 0 1-1.6.8A13 13 0 0 0 11 14H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2z M6 14a12 12 0 0 0 2.4 7.2 2 2 0 0 0 3.2-2.4A8 8 0 0 1 10 14 M8 6v8",
    ),
    IconData::new(
        "memory-stick",
        "general",
        "ram|random access|technology|computer|chip|circuit|specs|capacity|gigabytes|gb",
        "M12 12v-2 M12 18v-2 M16 12v-2 M16 18v-2 M2 11h1.5 M20 18v-2 M20.5 11H22 M4 18v-2 M8 12v-2 M8 18v-2 M4 6H20A2 2 0 0 1 22 8V14A2 2 0 0 1 20 16H4A2 2 0 0 1 2 14V8A2 2 0 0 1 4 6Z",
    ),
    IconData::new(
        "menu",
        "navigation",
        "bars|navigation|hamburger|options",
        "M4 5h16 M4 12h16 M4 19h16",
    ),
    IconData::new(
        "merge",
        "general",
        "combine|join|unite",
        "m8 6 4-4 4 4 M12 2v10.3a4 4 0 0 1-1.172 2.872L4 22 m20 22-5-5",
    ),
    IconData::new(
        "monitor",
        "media",
        "tv|computer|desktop|screen|display|external display|screen sharing|virtual machine|vm",
        "M4 3H20A2 2 0 0 1 22 5V15A2 2 0 0 1 20 17H4A2 2 0 0 1 2 15V5A2 2 0 0 1 4 3Z M8 21L16 21 M12 17L12 21",
    ),
    IconData::new(
        "mountain",
        "general",
        "climb|hike|rock",
        "m8 3 4 8 5-5 5 15H2z",
    ),
    IconData::new(
        "mouse",
        "general",
        "device|scroll|click",
        "M12 2H12A7 7 0 0 1 19 9V15A7 7 0 0 1 12 22H12A7 7 0 0 1 5 15V9A7 7 0 0 1 12 2Z M12 6v4",
    ),
    IconData::new(
        "navigation",
        "navigation",
        "location|travel",
        "M10.03 15.76a3 3 0 0 0-1.8-1.8l-5.71-2.08a1 1 0 0 1 .1-1.8l17-7a1 1 0 0 1 1.3 1.3l-7 17a1 1 0 0 1-1.86-.04z",
    ),
    IconData::new(
        "network",
        "communication",
        "network|nodes|edges|links|connections|relationships|structure|topology|tree",
        "M17 16H21A1 1 0 0 1 22 17V21A1 1 0 0 1 21 22H17A1 1 0 0 1 16 21V17A1 1 0 0 1 17 16Z M3 16H7A1 1 0 0 1 8 17V21A1 1 0 0 1 7 22H3A1 1 0 0 1 2 21V17A1 1 0 0 1 3 16Z M10 2H14A1 1 0 0 1 15 3V7A1 1 0 0 1 14 8H10A1 1 0 0 1 9 7V3A1 1 0 0 1 10 2Z M5 16v-3a1 1 0 0 1 1-1h12a1 1 0 0 1 1 1v3 M12 12V8",
    ),
    IconData::new(
        "newspaper",
        "data",
        "text|typography|typesetting|formatting|writing|lines|paragraph|news|feed|home|magazine|article|headline",
        "M15 18h-5 M18 14h-8 M4 22h16a2 2 0 0 0 2-2V4a2 2 0 0 0-2-2H8a2 2 0 0 0-2 2v16a2 2 0 0 1-4 0v-9a2 2 0 0 1 2-2h2 M11 6H17A1 1 0 0 1 18 7V9A1 1 0 0 1 17 10H11A1 1 0 0 1 10 9V7A1 1 0 0 1 11 6Z",
    ),
    IconData::new(
        "notebook",
        "files",
        "notepad|notes|stationery|sketchbook|moleskine|closure|strap|band|elastic|organizer|organiser|planner|diary|journal|writing|written|writer|reading|high school|university|college|academy|student|study|homework|research",
        "M2 6h4 M2 10h4 M2 14h4 M2 18h4 M6 2H18A2 2 0 0 1 20 4V20A2 2 0 0 1 18 22H6A2 2 0 0 1 4 20V4A2 2 0 0 1 6 2Z M16 2v20",
    ),
    IconData::new(
        "nut",
        "general",
        "hazelnut|acorn|food|diet",
        "M16.847 5.847 20 9a7.23 7.23 0 0 1 1.551 7.516C21.241 17.352 21 17.932 21 19v1a1 1 0 0 1-1 1h-1c-1.069 0-1.648.242-2.485.552A7.2 7.2 0 0 1 9.002 20l-3.155-3.153 M18.21 5.43c-1.71.69-5.07 1.07-6.71 1.07.46 1.38.91 2.74.61 4.88a.88.88 0 0 1-.73.74c-1.78.28-3.54-.17-4.88-.62 0 1.64-.38 5-1.07 6.71-.21.52-.82.55-1.17.12A10 10 0 0 1 18.33 4.26c.43.35.4.97-.12 1.17 M4.93 4.93 3 3a.7.7 0 0 1 0-1",
    ),
    IconData::new(
        "octagon",
        "general",
        "stop|shape",
        "M2.586 16.726A2 2 0 0 1 2 15.312V8.688a2 2 0 0 1 .586-1.414l4.688-4.688A2 2 0 0 1 8.688 2h6.624a2 2 0 0 1 1.414.586l4.688 4.688A2 2 0 0 1 22 8.688v6.624a2 2 0 0 1-.586 1.414l-4.688 4.688a2 2 0 0 1-1.414.586H8.688a2 2 0 0 1-1.414-.586z",
    ),
    IconData::new(
        "orbit",
        "communication",
        "planet|space|physics|satellites|moons",
        "M20.341 6.484A10 10 0 0 1 10.266 21.85 M3.659 17.516A10 10 0 0 1 13.74 2.152 M9 12A3 3 0 1 0 15 12A3 3 0 1 0 9 12Z M17 5A2 2 0 1 0 21 5A2 2 0 1 0 17 5Z M3 19A2 2 0 1 0 7 19A2 2 0 1 0 3 19Z",
    ),
    IconData::new(
        "paintbrush",
        "communication",
        "brush|paintbrush|design|color|colour|decoration|diy",
        "m14.622 17.897-10.68-2.913 M18.376 2.622a1 1 0 1 1 3.002 3.002L17.36 9.643a.5.5 0 0 0 0 .707l.944.944a2.41 2.41 0 0 1 0 3.408l-.944.944a.5.5 0 0 1-.707 0L8.354 7.348a.5.5 0 0 1 0-.707l.944-.944a2.41 2.41 0 0 1 3.408 0l.944.944a.5.5 0 0 0 .707 0z M9 8c-1.804 2.71-3.97 3.46-6.583 3.948a.507.507 0 0 0-.302.819l7.32 8.883a1 1 0 0 0 1.185.204C12.735 20.405 16 16.792 16 15",
    ),
    IconData::new(
        "paw-print",
        "communication",
        "pets|vets|veterinarian|domesticated|cat|dog|bear",
        "M9 4A2 2 0 1 0 13 4A2 2 0 1 0 9 4Z M16 8A2 2 0 1 0 20 8A2 2 0 1 0 16 8Z M18 16A2 2 0 1 0 22 16A2 2 0 1 0 18 16Z M9 10a5 5 0 0 1 5 5v3.5a3.5 3.5 0 0 1-6.84 1.045q-.64-2.065-2.7-2.705A3.5 3.5 0 0 1 5.5 10Z",
    ),
    IconData::new(
        "pencil",
        "communication",
        "edit|modify|update|revise|amend|create|change|write|writer|writing|pencil|compose|draft|author|annotate|comment|note|draw|sketch|doodle|rename|customize|rubber|stationery|artist",
        "M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z m15 5 4 4",
    ),
    IconData::new(
        "person",
        "people",
        "people|human|body|stick figure|upright|posture|stance|idle|activity|accessibility|passenger",
        "M12 8v6 m15 21-.578-1.734A26.6 26.6 0 0 0 12 14a26.6 26.6 0 0 0-2.422 5.266L9 21 M7 13s2.415-5 5-5 5 5 5 5 M11 4A1 1 0 1 0 13 4A1 1 0 1 0 11 4Z",
    ),
    IconData::new(
        "piano",
        "media",
        "music|audio|sound|noise|notes|chord|keys|octave|acoustic|instrument|play|pianist|performance|concert",
        "M10 13v4 M14 13v4 M18 13v4 M2 13h20 M22 11.5A3.5 3.5 0 0 0 18.5 8a3.52 3.52 0 0 1-3.173-2A7 7 0 0 0 2 9v10a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2z M6 13v4",
    ),
    IconData::new(
        "pill",
        "data",
        "medicine|medication|drug|prescription|tablet|pharmacy|sick|illness",
        "m10.5 20.5 10-10a4.95 4.95 0 1 0-7-7l-10 10a4.95 4.95 0 1 0 7 7 m8.5 8.5 7 7",
    ),
    IconData::new(
        "plane",
        "general",
        "plane|trip|airplane",
        "M17.8 19.2 16 11l3.5-3.5C21 6 21.5 4 21 3c-1-.5-3 0-4.5 1.5L13 8 4.8 6.2c-.5-.1-.9.1-1.1.5l-.3.5c-.2.5-.1 1 .3 1.3L9 12l-2 3H4l-1 1 3 2 2 3 1-1v-3l3-2 3.5 5.3c.3.4.8.5 1.3.3l.5-.2c.4-.3.6-.7.5-1.2",
    ),
    IconData::new(
        "plug",
        "system",
        "electricity|energy|electronics|socket|outlet|power|voltage|current|charger",
        "M12 22v-5 M15 8V2 M17 8a1 1 0 0 1 1 1v4a4 4 0 0 1-4 4h-4a4 4 0 0 1-4-4V9a1 1 0 0 1 1-1z M9 8V2",
    ),
    IconData::new(
        "pointer",
        "general",
        "mouse",
        "M22 14a8 8 0 0 1-8 8 M18 11v-1a2 2 0 0 0-2-2 2 2 0 0 0-2 2 M14 10V9a2 2 0 0 0-2-2 2 2 0 0 0-2 2v1 M10 9.5V4a2 2 0 0 0-2-2 2 2 0 0 0-2 2v10 M18 11a2 2 0 1 1 4 0v3a8 8 0 0 1-8 8h-2c-2.8 0-4.5-.86-5.99-2.34l-3.6-3.6a2 2 0 0 1 2.83-2.82L7 15",
    ),
    IconData::new(
        "projector",
        "media",
        "cinema|film|movie|home video|presentation|slideshow|office|meeting|project|planning",
        "M5 7 3 5 M9 6V3 m13 7 2-2 M6 13A3 3 0 1 0 12 13A3 3 0 1 0 6 13Z M11.83 12H20a2 2 0 0 1 2 2v4a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2v-4a2 2 0 0 1 2-2h2.17 M16 16h2",
    ),
    IconData::new(
        "puzzle",
        "general",
        "component|module|part|piece",
        "M15.39 4.39a1 1 0 0 0 1.68-.474 2.5 2.5 0 1 1 3.014 3.015 1 1 0 0 0-.474 1.68l1.683 1.682a2.414 2.414 0 0 1 0 3.414L19.61 15.39a1 1 0 0 1-1.68-.474 2.5 2.5 0 1 0-3.014 3.015 1 1 0 0 1 .474 1.68l-1.683 1.682a2.414 2.414 0 0 1-3.414 0L8.61 19.61a1 1 0 0 0-1.68.474 2.5 2.5 0 1 1-3.014-3.015 1 1 0 0 0 .474-1.68l-1.683-1.682a2.414 2.414 0 0 1 0-3.414L4.39 8.61a1 1 0 0 1 1.68.474 2.5 2.5 0 1 0 3.014-3.015 1 1 0 0 1-.474-1.68l1.683-1.682a2.414 2.414 0 0 1 3.414 0z",
    ),
    IconData::new(
        "rabbit",
        "general",
        "animal|rodent|pet|pest|bunny|hare|fast|speed|hop",
        "M13 16a3 3 0 0 1 2.24 5 M18 12h.01 M18 21h-8a4 4 0 0 1-4-4 7 7 0 0 1 7-7h.2L9.6 6.4a1 1 0 1 1 2.8-2.8L15.8 7h.2c3.3 0 6 2.7 6 6v1a2 2 0 0 1-2 2h-1a3 3 0 0 0-3 3 M20 8.54V4a2 2 0 1 0-4 0v3 M7.612 12.524a3 3 0 1 0-1.6 4.3",
    ),
    IconData::new(
        "rainbow",
        "weather",
        "colors|colours|spectrum|light|prism|arc|clear|sunshine",
        "M22 17a10 10 0 0 0-20 0 M6 17a6 6 0 0 1 12 0 M10 17a2 2 0 0 1 4 0",
    ),
    IconData::new(
        "receipt",
        "actions",
        "bill|voucher|slip|check|counterfoil|currency|dollar|usd|$|cashier",
        "M12 17V7 M16 8h-6a2 2 0 0 0 0 4h4a2 2 0 0 1 0 4H8 M4 3a1 1 0 0 1 1-1 1.3 1.3 0 0 1 .7.2l.933.6a1.3 1.3 0 0 0 1.4 0l.934-.6a1.3 1.3 0 0 1 1.4 0l.933.6a1.3 1.3 0 0 0 1.4 0l.933-.6a1.3 1.3 0 0 1 1.4 0l.934.6a1.3 1.3 0 0 0 1.4 0l.933-.6A1.3 1.3 0 0 1 19 2a1 1 0 0 1 1 1v18a1 1 0 0 1-1 1 1.3 1.3 0 0 1-.7-.2l-.933-.6a1.3 1.3 0 0 0-1.4 0l-.934.6a1.3 1.3 0 0 1-1.4 0l-.933-.6a1.3 1.3 0 0 0-1.4 0l-.933.6a1.3 1.3 0 0 1-1.4 0l-.934-.6a1.3 1.3 0 0 0-1.4 0l-.933.6a1.3 1.3 0 0 1-.7.2 1 1 0 0 1-1-1z",
    ),
    IconData::new(
        "recycle",
        "navigation",
        "sustainability|salvage|arrows",
        "M7 19H4.815a1.83 1.83 0 0 1-1.57-.881 1.79 1.79 0 0 1-.004-1.784L7.196 9.5 M11 19h8.203a1.83 1.83 0 0 0 1.556-.89 1.78 1.78 0 0 0 0-1.775l-1.226-2.12 m14 16-3 3 3 3 M8.293 13.596 7.196 9.5 3.1 10.598 m9.344 5.811 1.093-1.892A1.83 1.83 0 0 1 11.985 3a1.78 1.78 0 0 1 1.546.888l3.943 6.843 m13.378 9.633 4.096 1.098 1.097-4.096",
    ),
    IconData::new(
        "repeat",
        "navigation",
        "loop|arrows",
        "m17 2 4 4-4 4 M3 11v-1a4 4 0 0 1 4-4h14 m7 22-4-4 4-4 M21 13v1a4 4 0 0 1-4 4H3",
    ),
    IconData::new(
        "ribbon",
        "general",
        "awareness|strip|band|tape|strap|cordon",
        "M12 11.22C11 9.997 10 9 10 8a2 2 0 0 1 4 0c0 1-.998 2.002-2.01 3.22 m12 18 2.57-3.5 M6.243 9.016a7 7 0 0 1 11.507-.009 M9.35 14.53 12 11.22 M9.35 14.53C7.728 12.246 6 10.221 6 7a6 5 0 0 1 12 0c-.005 3.22-1.778 5.235-3.43 7.5l3.557 4.527a1 1 0 0 1-.203 1.43l-1.894 1.36a1 1 0 0 1-1.384-.215L12 18l-2.679 3.593a1 1 0 0 1-1.39.213l-1.865-1.353a1 1 0 0 1-.203-1.422z",
    ),
    IconData::new(
        "router",
        "navigation",
        "computer|server|cloud",
        "M4 14H20A2 2 0 0 1 22 16V20A2 2 0 0 1 20 22H4A2 2 0 0 1 2 20V16A2 2 0 0 1 4 14Z M6.01 18H6 M10.01 18H10 M15 10v4 M17.84 7.17a4 4 0 0 0-5.66 0 M20.66 4.34a8 8 0 0 0-11.31 0",
    ),
    IconData::new(
        "ruler",
        "communication",
        "measurements|centimeters|cm|millimeters|mm|metre|foot|feet|inches|units|size|length|width|height|dimensions|depth|breadth|extent|stationery",
        "M21.3 15.3a2.4 2.4 0 0 1 0 3.4l-2.6 2.6a2.4 2.4 0 0 1-3.4 0L2.7 8.7a2.41 2.41 0 0 1 0-3.4l2.6-2.6a2.41 2.41 0 0 1 3.4 0Z m14.5 12.5 2-2 m11.5 9.5 2-2 m8.5 6.5 2-2 m17.5 15.5 2-2",
    ),
    IconData::new(
        "sailboat",
        "communication",
        "ship|boat|harbor|harbour|dock",
        "M10 2v15 M7 22a4 4 0 0 1-4-4 1 1 0 0 1 1-1h16a1 1 0 0 1 1 1 4 4 0 0 1-4 4z M9.159 2.46a1 1 0 0 1 1.521-.193l9.977 8.98A1 1 0 0 1 20 13H4a1 1 0 0 1-.824-1.567z",
    ),
    IconData::new(
        "sandwich",
        "general",
        "food|snack|dish|restaurant|lunch|meal",
        "m2.37 11.223 8.372-6.777a2 2 0 0 1 2.516 0l8.371 6.777 M21 15a1 1 0 0 1 1 1v2a1 1 0 0 1-1 1h-5.25 M3 15a1 1 0 0 0-1 1v2a1 1 0 0 0 1 1h9 m6.67 15 6.13 4.6a2 2 0 0 0 2.8-.4l3.15-4.2 M3 11H21A1 1 0 0 1 22 12V14A1 1 0 0 1 21 15H3A1 1 0 0 1 2 14V12A1 1 0 0 1 3 11Z",
    ),
    IconData::new(
        "scale",
        "general",
        "balance|legal|license|right|rule|law|justice|weight|measure|compare|judge|fair|ethics|decision",
        "M12 3v18 m19 8 3 8a5 5 0 0 1-6 0zV7 M3 7h1a17 17 0 0 0 8-2 17 17 0 0 0 8 2h1 m5 8 3 8a5 5 0 0 1-6 0zV7 M7 21h10",
    ),
    IconData::new(
        "school",
        "communication",
        "building|education|childhood|university|learning|campus|scholar|student|lecture|degree|course|academia|study|knowledge|classroom|research|diploma|graduation|professor|tutorial|homework|assignment|exam",
        "M14 21v-3a2 2 0 0 0-4 0v3 M18 4.933V21 m4 6 7.106-3.79a2 2 0 0 1 1.788 0L20 6 m6 11-3.52 2.147a1 1 0 0 0-.48.854V19a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-5a1 1 0 0 0-.48-.853L18 11 M6 4.933V21 M10 9A2 2 0 1 0 14 9A2 2 0 1 0 10 9Z",
    ),
    IconData::new(
        "scroll",
        "files",
        "paper|log|scripture|document|notes|parchment|list|long|script|story|code|coding",
        "M19 17V5a2 2 0 0 0-2-2H4 M8 21h12a2 2 0 0 0 2-2v-1a1 1 0 0 0-1-1H11a1 1 0 0 0-1 1v1a2 2 0 1 1-4 0V5a2 2 0 1 0-4 0v2a1 1 0 0 0 1 1h3",
    ),
    IconData::new(
        "sheet",
        "data",
        "spreadsheets|table|excel|csv|xls|xlsx",
        "M5 3H19A2 2 0 0 1 21 5V19A2 2 0 0 1 19 21H5A2 2 0 0 1 3 19V5A2 2 0 0 1 5 3Z M3 9L21 9 M3 15L21 15 M9 9L9 21 M15 9L15 21",
    ),
    IconData::new(
        "shell",
        "system",
        "beach|sand|holiday|sea life|fossil|ammonite|biology|ocean|terminal|command line|session|bash|zsh|roll|wrap|chewing gum|bubble gum|sweet|sugar|hosepipe|carpet|string|spiral|spinner|hypnotise|hypnosis",
        "M14 11a2 2 0 1 1-4 0 4 4 0 0 1 8 0 6 6 0 0 1-12 0 8 8 0 0 1 16 0 10 10 0 1 1-20 0 11.93 11.93 0 0 1 2.42-7.22 2 2 0 1 1 3.16 2.44",
    ),
    IconData::new(
        "ship",
        "communication",
        "boat|knots|nautical mile|maritime|sailing|yacht|cruise|ocean liner|tanker|vessel|navy|trip|releases",
        "M12 2v2 M12 9.189V13 M19 12V6a2 2 0 0 0-2-2H7a2 2 0 0 0-2 2v6 M19.38 19A11.6 11.6 0 0 0 21 13l-8.188-3.639a2 2 0 0 0-1.624 0L3 13.001a11.6 11.6 0 0 0 2.81 7.76 M2 20c.6.5 1.2 1 2.5 1 2.5 0 2.5-2 5-2 1.3 0 1.9.5 2.5 1s1.2 1 2.5 1c2.5 0 2.5-2 5-2 1.3 0 1.9.5 2.5 1",
    ),
    IconData::new(
        "shirt",
        "general",
        "t-shirt|shopping|store|clothing|clothes",
        "M20.38 3.46 16 2a4 4 0 0 1-8 0L3.62 3.46a2 2 0 0 0-1.34 2.23l.58 3.47a1 1 0 0 0 .99.84H6v10c0 1.1.9 2 2 2h8a2 2 0 0 0 2-2V10h2.15a1 1 0 0 0 .99-.84l.58-3.47a2 2 0 0 0-1.34-2.23",
    ),
    IconData::new(
        "shovel",
        "general",
        "dig|spade|treasure",
        "M21.56 4.56a1.5 1.5 0 0 1 0 2.122l-.47.47a3 3 0 0 1-4.212-.03 3 3 0 0 1 0-4.243l.44-.44a1.5 1.5 0 0 1 2.121 0z M3 22a1 1 0 0 1-1-1v-3.586a1 1 0 0 1 .293-.707l3.355-3.355a1.205 1.205 0 0 1 1.704 0l3.296 3.296a1.205 1.205 0 0 1 0 1.704l-3.355 3.355a1 1 0 0 1-.707.293z m9 15 7.879-7.878",
    ),
    IconData::new(
        "shuffle",
        "media",
        "music|random|reorder",
        "m18 14 4 4-4 4 m18 2 4 4-4 4 M2 18h1.973a4 4 0 0 0 3.3-1.7l5.454-8.6a4 4 0 0 1 3.3-1.7H22 M2 6h1.972a4 4 0 0 1 3.6 2.2 M22 18h-6.041a4 4 0 0 1-3.3-1.8l-.359-.45",
    ),
    IconData::new(
        "sigma",
        "data",
        "alphabet|character|text|font|typography|sum|calculate|formula|math|enumeration|enumerate",
        "M18 7V5a1 1 0 0 0-1-1H6.5a.5.5 0 0 0-.4.8l4.5 6a2 2 0 0 1 0 2.4l-4.5 6a.5.5 0 0 0 .4.8H17a1 1 0 0 0 1-1v-2",
    ),
    IconData::new(
        "signal",
        "communication",
        "connection|wireless|gsm|phone|2g|3g|4g|5g",
        "M2 20h.01 M7 20v-4 M12 20v-8 M17 20V8 M22 4v16",
    ),
    IconData::new(
        "siren",
        "general",
        "police|ambulance|emergency|security|alert|alarm|light",
        "M7 18v-6a5 5 0 1 1 10 0v6 M5 21a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-1a2 2 0 0 0-2-2H7a2 2 0 0 0-2 2z M21 12h1 M18.5 4.5 18 5 M2 12h1 M12 2v1 m4.929 4.929.707.707 M12 12v6",
    ),
    IconData::new(
        "skull",
        "communication",
        "death|danger|bone",
        "m12.5 17-.5-1-.5 1z M15 22a1 1 0 0 0 1-1v-1a2 2 0 0 0 1.56-3.25 8 8 0 1 0-11.12 0A2 2 0 0 0 8 20v1a1 1 0 0 0 1 1z M14 12A1 1 0 1 0 16 12A1 1 0 1 0 14 12Z M8 12A1 1 0 1 0 10 12A1 1 0 1 0 8 12Z",
    ),
    IconData::new(
        "slice",
        "general",
        "cutter|scalpel|knife",
        "M11 16.586V19a1 1 0 0 1-1 1H2L18.37 3.63a1 1 0 1 1 3 3l-9.663 9.663a1 1 0 0 1-1.414 0L8 14",
    ),
    IconData::new(
        "smartphone",
        "data",
        "phone|cellphone|device|mobile|screen|display|touchscreen|portable|responsive",
        "M8 2H16A2 2 0 0 1 18 4V20A2 2 0 0 1 16 22H8A2 2 0 0 1 6 20V4A2 2 0 0 1 8 2Z M12 18h.01",
    ),
    IconData::new(
        "snowflake",
        "communication",
        "cold|weather|freeze|snow|winter",
        "m10 20-1.25-2.5L6 18 M10 4 8.75 6.5 6 6 m14 20 1.25-2.5L18 18 m14 4 1.25 2.5L18 6 m17 21-3-6h-4 m17 3-3 6 1.5 3 M2 12h6.5L10 9 m20 10-1.5 2 1.5 2 M22 12h-6.5L14 15 m4 10 1.5 2L4 14 m7 21 3-6-1.5-3 m7 3 3 6h4",
    ),
    IconData::new(
        "sofa",
        "communication",
        "armchair|furniture|leisure|lounge|loveseat|couch",
        "M20 9V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v3 M2 16a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-5a2 2 0 0 0-4 0v1.5a.5.5 0 0 1-.5.5h-11a.5.5 0 0 1-.5-.5V11a2 2 0 0 0-4 0z M4 18v2 M20 18v2 M12 4v9",
    ),
    IconData::new(
        "soup",
        "weather",
        "food|dish|restaurant|course|meal|bowl|starter",
        "M11.248 3c.273.1.808.53.747 1.36-.05.83-.938 1.2-.989 2.02-.06.78.333 1.24.727 1.62 M16.252 3c.268.1.794.53.745 1.36-.06.83-.923 1.2-.993 2.02-.05.78.338 1.24.725 1.62 M19.5 12 22 6 M4 12a1 1 0 0 0-.99 1.133A9 9 0 0 0 12 21a9 9 0 0 0 8.99-7.867A1 1 0 0 0 20 12z M6.252 3c.268.1.794.53.745 1.36-.06.83-.923 1.2-.993 2.02-.05.78.338 1.24.735 1.62 M7 21h10",
    ),
    IconData::new(
        "speaker",
        "media",
        "sound|audio|music|tweeter|subwoofer|bass|production|producer|dj",
        "M6 2H18A2 2 0 0 1 20 4V20A2 2 0 0 1 18 22H6A2 2 0 0 1 4 20V4A2 2 0 0 1 6 2Z M12 6h.01 M8 14A4 4 0 1 0 16 14A4 4 0 1 0 8 14Z M12 14h.01",
    ),
    IconData::new(
        "split",
        "communication",
        "break|disband|divide|separate|branch|disunite",
        "M16 3h5v5 M8 3H3v5 M12 22v-8.3a4 4 0 0 0-1.172-2.872L3 3 m15 9 6-6",
    ),
    IconData::new(
        "sprout",
        "communication",
        "eco|green|growth|leaf|nature|plant|seed|spring|sustainability",
        "M14 9.536V7a4 4 0 0 1 4-4h1.5a.5.5 0 0 1 .5.5V5a4 4 0 0 1-4 4 4 4 0 0 0-4 4c0 2 1 3 1 5a5 5 0 0 1-1 3 M4 9a5 5 0 0 1 8 4 5 5 0 0 1-8-4 M5 21h14",
    ),
    IconData::new(
        "square",
        "media",
        "stop|playback|music|audio|video|rectangle|aspect ratio|1:1|shape",
        "M5 3H19A2 2 0 0 1 21 5V19A2 2 0 0 1 19 21H5A2 2 0 0 1 3 19V5A2 2 0 0 1 5 3Z",
    ),
    IconData::new(
        "stamp",
        "general",
        "mark|print|clone|loyalty|library",
        "M14 13V8.5C14 7 15 7 15 5a3 3 0 0 0-6 0c0 2 1 2 1 3.5V13 M20 15.5a2.5 2.5 0 0 0-2.5-2.5h-11A2.5 2.5 0 0 0 4 15.5V17a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1z M5 22h14",
    ),
    IconData::new(
        "stethoscope",
        "communication",
        "phonendoscope|medical|heart|lungs|sound|patient",
        "M11 2v2 M5 2v2 M5 3H4a2 2 0 0 0-2 2v4a6 6 0 0 0 12 0V5a2 2 0 0 0-2-2h-1 M8 15a6 6 0 0 0 12 0v-3 M18 10A2 2 0 1 0 22 10A2 2 0 1 0 18 10Z",
    ),
    IconData::new(
        "sticker",
        "general",
        "reaction|emotion|smile|happy|feedback",
        "M21 9a2.4 2.4 0 0 0-.706-1.706l-3.588-3.588A2.4 2.4 0 0 0 15 3H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2z M15 3v5a1 1 0 0 0 1 1h5 M8 13h.01 M16 13h.01 M10 16s.8 1 2 1c1.3 0 2-1 2-1",
    ),
    IconData::new(
        "sticky-note",
        "files",
        "post-it|comment|annotation|reaction|memo|reminder|todo|task|idea|brainstorm|document|page|paper|sheet|stationary|office",
        "M21 9a2.4 2.4 0 0 0-.706-1.706l-3.588-3.588A2.4 2.4 0 0 0 15 3H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2z M15 3v5a1 1 0 0 0 1 1h5",
    ),
    IconData::new(
        "store",
        "general",
        "shop|supermarket|stand|boutique|building|sell|selling|merchant",
        "M15 21v-5a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v5 M17.774 10.31a1.12 1.12 0 0 0-1.549 0 2.5 2.5 0 0 1-3.451 0 1.12 1.12 0 0 0-1.548 0 2.5 2.5 0 0 1-3.452 0 1.12 1.12 0 0 0-1.549 0 2.5 2.5 0 0 1-3.77-3.248l2.889-4.184A2 2 0 0 1 7 2h10a2 2 0 0 1 1.653.873l2.895 4.192a2.5 2.5 0 0 1-3.774 3.244 M4 10.95V19a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-8.05",
    ),
    IconData::new(
        "sunrise",
        "communication",
        "weather|time|morning|day",
        "M12 3v6 M16 17a4 4 0 0 0-8 0 m19.07 9.93-1.41 1.41 M2 17h2 M20 17h2 M22 21H2 m4.93 9.93 1.41 1.41 m9 6 3-3 3 3",
    ),
    IconData::new(
        "swatch-book",
        "files",
        "colors|colours|swatches|pantone|shades|tint|hue|saturation|brightness|theme|scheme|palette|samples|textile|carpet",
        "M11 17a4 4 0 0 1-8 0V5a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2Z M16.7 13H19a2 2 0 0 1 2 2v4a2 2 0 0 1-2 2H7 M7 17h.01 m11 8 2.3-2.3a2.4 2.4 0 0 1 3.404.004L18.6 7.6a2.4 2.4 0 0 1 .026 3.434L9.9 19.8",
    ),
    IconData::new(
        "sword",
        "communication",
        "battle|challenge|combat|duel|fantasy|game|knight|melee|medieval|offense|rpg|sharp|weapon|war|warrior",
        "m11 19-6-6 m5 21-2-2 m8 16-4 4 M9.5 17.5 20.414 6.586A2 2 0 0 0 21 5.172V3h-2.172a2 2 0 0 0-1.414.586L6.5 14.5",
    ),
    IconData::new(
        "syringe",
        "general",
        "medicine|medical|needle|pump|plunger|nozzle|blood",
        "m18 2 4 4 m17 7 3-3 M19 9 8.7 19.3c-1 1-2.5 1-3.4 0l-.6-.6c-1-1-1-2.5 0-3.4L15 5 m9 11 4 4 m5 19-3 3 m14 4 6 6",
    ),
    IconData::new(
        "tablet",
        "data",
        "device|mobile|screen|display|touchscreen|portable|responsive",
        "M6 2H18A2 2 0 0 1 20 4V20A2 2 0 0 1 18 22H6A2 2 0 0 1 4 20V4A2 2 0 0 1 6 2Z M12 18L12.01 18",
    ),
    IconData::new(
        "tags",
        "actions",
        "labels|badges|tickets|marks|copy|multiple",
        "M13.172 2a2 2 0 0 1 1.414.586l6.71 6.71a2.4 2.4 0 0 1 0 3.408l-4.592 4.592a2.4 2.4 0 0 1-3.408 0l-6.71-6.71A2 2 0 0 1 6 9.172V3a1 1 0 0 1 1-1z M2 7v6.172a2 2 0 0 0 .586 1.414l6.71 6.71a2.4 2.4 0 0 0 3.191.193 M10 6.5A0.5 0.5 0 1 0 11 6.5A0.5 0.5 0 1 0 10 6.5Z",
    ),
    IconData::new(
        "telescope",
        "communication",
        "astronomy|space|discovery|exploration|explore|vision|perspective|focus|stargazing|observe|view",
        "m10.065 12.493-6.18 1.318a.934.934 0 0 1-1.108-.702l-.537-2.15a1.07 1.07 0 0 1 .691-1.265l13.504-4.44 m13.56 11.747 4.332-.924 m16 21-3.105-6.21 M16.485 5.94a2 2 0 0 1 1.455-2.425l1.09-.272a1 1 0 0 1 1.212.727l1.515 6.06a1 1 0 0 1-.727 1.213l-1.09.272a2 2 0 0 1-2.425-1.455z m6.158 8.633 1.114 4.456 m8 21 3.105-6.21 M10 13A2 2 0 1 0 14 13A2 2 0 1 0 10 13Z",
    ),
    IconData::new(
        "tent",
        "communication",
        "tipi|teepee|wigwam|lodge|camping|campsite|holiday|retreat|nomadic|native american|indian|wilderness|outdoors",
        "M3.5 21 14 3 M20.5 21 10 3 M15.5 21 12 15l-3.5 6 M2 21h20",
    ),
    IconData::new(
        "test-tube",
        "actions",
        "tube|vial|phial|flask|ampoule|ampule|lab|chemistry|experiment|test",
        "M14.5 2v17.5c0 1.4-1.1 2.5-2.5 2.5s-2.5-1.1-2.5-2.5V2 M8.5 2h7 M14.5 16h-5",
    ),
    IconData::new(
        "ticket",
        "communication",
        "entry|pass|voucher|event|concert|show|perforated|dashed|invite|invitation",
        "M2 9a3 3 0 0 1 0 6v2a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-2a3 3 0 0 1 0-6V7a2 2 0 0 0-2-2H4a2 2 0 0 0-2 2Z M13 5v2 M13 17v2 M13 11v2",
    ),
    IconData::new(
        "tornado",
        "communication",
        "weather|wind|storm|hurricane",
        "M21 4H3 M18 8H6 M19 12H9 M16 16h-6 M11 20H9",
    ),
    IconData::new(
        "touchpad",
        "navigation",
        "trackpad|cursor",
        "M4 4H20A2 2 0 0 1 22 6V18A2 2 0 0 1 20 20H4A2 2 0 0 1 2 18V6A2 2 0 0 1 4 4Z M2 14h20 M12 20v-6",
    ),
    IconData::new(
        "triangle",
        "communication",
        "equilateral|delta|shape|pyramid|hierarchy",
        "M13.73 4a2 2 0 0 0-3.46 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3Z",
    ),
    IconData::new(
        "trophy",
        "communication",
        "prize|sports|winner|achievement|award|champion|celebration|victory|competition|tournament|leaderboard|ranking|success|reward|cup|first|gold|result",
        "M10 14.66V17a1 1 0 0 1-1 1 2 2 0 0 0-2 2v2 M14 14.66V17a1 1 0 0 0 1 1 2 2 0 0 1 2 2v2 M17.916 10H19.5A2.5 2.5 0 0 0 22 7.5V5a1 1 0 0 0-1-1h-3 M4 22h16 M6 9a6 6 0 0 0 12 0V3a1 1 0 0 0-1-1H7a1 1 0 0 0-1 1z M6.084 10H4.5A2.5 2.5 0 0 1 2 7.5V5a1 1 0 0 1 1-1h3",
    ),
    IconData::new(
        "truck",
        "general",
        "delivery|van|shipping|haulage|lorry",
        "M14 18V6a2 2 0 0 0-2-2H4a2 2 0 0 0-2 2v11a1 1 0 0 0 1 1h2 M15 18H9 M19 18h2a1 1 0 0 0 1-1v-3.65a1 1 0 0 0-.22-.624l-3.48-4.35A1 1 0 0 0 17.52 8H14 M15 18A2 2 0 1 0 19 18A2 2 0 1 0 15 18Z M5 18A2 2 0 1 0 9 18A2 2 0 1 0 5 18Z",
    ),
    IconData::new(
        "turtle",
        "general",
        "animal|pet|tortoise|slow|speed",
        "m12 10 2 4v3a1 1 0 0 0 1 1h2a1 1 0 0 0 1-1v-3a8 8 0 1 0-16 0v3a1 1 0 0 0 1 1h2a1 1 0 0 0 1-1v-3l2-4z M4.82 7.9 8 10 M15.18 7.9 12 10 M16.93 10H20a2 2 0 0 1 0 4H2",
    ),
    IconData::new(
        "tv",
        "media",
        "television|stream|display|widescreen|high-definition|hd|1080p|4k|8k|smart|digital|video|entertainment|showtime|channels|terrestrial|satellite|cable|broadcast|live|frequency|tune|scan|aerial|receiver|transmission|signal|connection|connectivity",
        "m17 2-5 5-5-5 M4 7H20A2 2 0 0 1 22 9V20A2 2 0 0 1 20 22H4A2 2 0 0 1 2 20V9A2 2 0 0 1 4 7Z",
    ),
    IconData::new(
        "usb",
        "general",
        "universal|serial|bus|controller|connector|interface",
        "M9 7A1 1 0 1 0 11 7A1 1 0 1 0 9 7Z M3 20A1 1 0 1 0 5 20A1 1 0 1 0 3 20Z M4.7 19.3 19 5 m21 3-3 1 2 2Z M9.26 7.68 5 12l2 5 m10 14 5 2 3.5-3.5 m18 12 1-1 1 1-1 1Z",
    ),
    IconData::new(
        "utensils",
        "data",
        "fork|knife|cutlery|flatware|tableware|silverware|food|restaurant|meal|breakfast|dinner|supper",
        "M3 2v7c0 1.1.9 2 2 2h4a2 2 0 0 0 2-2V2 M7 2v20 M21 15V2a5 5 0 0 0-5 5v6c0 1.1.9 2 2 2zm0 0v7",
    ),
    IconData::new(
        "vault",
        "security",
        "safe|lockbox|deposit|locker|coffer|strongbox|safety|secure|storage|valuables|bank",
        "M5 3H19A2 2 0 0 1 21 5V19A2 2 0 0 1 19 21H5A2 2 0 0 1 3 19V5A2 2 0 0 1 5 3Z M7 7.5A0.5 0.5 0 1 0 8 7.5A0.5 0.5 0 1 0 7 7.5Z m7.9 7.9 2.7 2.7 M16 7.5A0.5 0.5 0 1 0 17 7.5A0.5 0.5 0 1 0 16 7.5Z m13.4 10.6 2.7-2.7 M7 16.5A0.5 0.5 0 1 0 8 16.5A0.5 0.5 0 1 0 7 16.5Z m7.9 16.1 2.7-2.7 M16 16.5A0.5 0.5 0 1 0 17 16.5A0.5 0.5 0 1 0 16 16.5Z m13.4 13.4 2.7 2.7 M10 12A2 2 0 1 0 14 12A2 2 0 1 0 10 12Z",
    ),
    IconData::new(
        "videotape",
        "media",
        "vhs|movie|film|recording|motion picture|showreel|cassette",
        "M4 4H20A2 2 0 0 1 22 6V18A2 2 0 0 1 20 20H4A2 2 0 0 1 2 18V6A2 2 0 0 1 4 4Z M2 8h20 M6 14A2 2 0 1 0 10 14A2 2 0 1 0 6 14Z M8 12h8 M14 14A2 2 0 1 0 18 14A2 2 0 1 0 14 14Z",
    ),
    IconData::new(
        "voicemail",
        "media",
        "phone|cassette|tape|reel|recording|audio",
        "M2 12A4 4 0 1 0 10 12A4 4 0 1 0 2 12Z M14 12A4 4 0 1 0 22 12A4 4 0 1 0 14 12Z M6 16L18 16",
    ),
    IconData::new(
        "wallet",
        "general",
        "money|finance|pocket|budget",
        "M19 7V4a1 1 0 0 0-1-1H5a2 2 0 0 0 0 4h15a1 1 0 0 1 1 1v4h-3a2 2 0 0 0 0 4h3a1 1 0 0 0 1-1v-2a1 1 0 0 0-1-1 M3 5v14a2 2 0 0 0 2 2h15a1 1 0 0 0 1-1v-4",
    ),
    IconData::new(
        "warehouse",
        "general",
        "storage|storehouse|depot|depository|repository|stockroom|logistics|building",
        "M18 21V10a1 1 0 0 0-1-1H7a1 1 0 0 0-1 1v11 M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V8a2 2 0 0 1 1.132-1.803l7.95-3.974a2 2 0 0 1 1.837 0l7.948 3.974A2 2 0 0 1 22 8z M6 13h12 M6 17h12",
    ),
    IconData::new(
        "webcam",
        "media",
        "camera|security",
        "M4 10A8 8 0 1 0 20 10A8 8 0 1 0 4 10Z M9 10A3 3 0 1 0 15 10A3 3 0 1 0 9 10Z M7 22h10 M12 22v-4",
    ),
    IconData::new(
        "weight",
        "general",
        "mass|heavy|lead|metal|measure|geometry|scales|balance",
        "M9 5A3 3 0 1 0 15 5A3 3 0 1 0 9 5Z M6.5 8a2 2 0 0 0-1.905 1.46L2.1 18.5A2 2 0 0 0 4 21h16a2 2 0 0 0 1.925-2.54L19.4 9.5A2 2 0 0 0 17.48 8Z",
    ),
    IconData::new(
        "wind",
        "communication",
        "weather|air|blow",
        "M12.8 19.6A2 2 0 1 0 14 16H2 M17.5 8a2.5 2.5 0 1 1 2 4H2 M9.8 4.4A2 2 0 1 1 11 8H2",
    ),
    IconData::new(
        "wine",
        "general",
        "alcohol|beverage|bar|drink|glass|sommelier|vineyard|winery",
        "M8 22h8 M7 10h10 M12 15v7 M12 15a5 5 0 0 0 5-5c0-2-.5-4-2-8H9c-1.5 4-2 6-2 8a5 5 0 0 0 5 5",
    ),
    IconData::new(
        "workflow",
        "communication",
        "network|nodes|edges|links|connections|relationships|structure|topology|action|continuous integration|ci|automation|devops|node|connection|ci/cd|cicd|pipeline|deploy",
        "M5 3H9A2 2 0 0 1 11 5V9A2 2 0 0 1 9 11H5A2 2 0 0 1 3 9V5A2 2 0 0 1 5 3Z M7 11v4a2 2 0 0 0 2 2h4 M15 13H19A2 2 0 0 1 21 15V19A2 2 0 0 1 19 21H15A2 2 0 0 1 13 19V15A2 2 0 0 1 15 13Z",
    ),
    IconData::new(
        "x",
        "navigation",
        "alphabet|character|text|font|typography|x|remove|delete|cancel|clear|close|discard|dismiss|erase|abort|reject|canceled|cancelled|cancellation|cross|times|ex|×|deny|decline|refuse|disabled|failed|unavailable|error|math|multiply|multiplication",
        "M18 6 6 18 m6 6 12 12",
    ),
    IconData::new(
        "shield-x",
        "navigation",
        "shield|privacy|safeguard|security|cybersecurity|secure|safety|protection|protected|guard|guardian|defense|defence|defender|prevention|armored|armoured|block|threat|antivirus|vigilance|vigilant|detection|scan|find|strength|strong|tough|invincible|invincibility|invulnerable|undamaged|audit|admin|verification|crest|bravery|knight|foot soldier|infantry|trooper|pawn|battle|war|military|army|cadet|scout|x|remove|delete|cancel|clear|close|discard|dismiss|erase|abort|reject|canceled|cancelled|cancellation|cross|times|ex|×|deny|decline|refuse|disabled|failed|unavailable|error|unshielded|insecure|unsecured|unsafe|unprotected|unguarded|unarmored|unarmoured|defenseless|defenceless|undefended|blocked|stopped|intercepted|interception|saved|thwarted|prevented|detected|scanned|found|exploit|vulnerability|vulnerable|weakness|infection|infected|compromised|data leak|audited|unverified|inactive|wrong|false|attacked|damaged|injured|hit|dead|deceased|expired|eliminated|exterminated",
        "M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z m14.5 9.5-5 5 m9.5 9.5 5 5",
    ),
    IconData::new(
        "shield-ban",
        "files",
        "shield|privacy|safeguard|security|cybersecurity|secure|safety|protection|protected|guard|guardian|defense|defence|defender|prevention|armored|armoured|block|threat|antivirus|vigilance|vigilant|detection|scan|find|strength|strong|tough|invincible|invincibility|invulnerable|undamaged|audit|admin|verification|crest|bravery|knight|foot soldier|infantry|trooper|pawn|battle|war|military|army|cadet|scout|off|disable|hide|restricted|turn off|/|cancel|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line|unshielded|insecure|unsecured|unsafe|unprotected|unguarded|unarmored|unarmoured|defenseless|defenceless|undefended|stopped|intercepted|interception|saved|thwarted|unprevented|detected|scanned|found|exploit|vulnerability|vulnerable|weakness|infection|infected|compromised|data leak|audited|unverified|uncertified|error|attacked|damaged|injured|hit|expired|eliminated",
        "M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z m4.243 5.21 14.39 12.472",
    ),
    IconData::new(
        "shield-exclamation-point",
        "files",
        "shield|privacy|safeguard|security|cybersecurity|secure|safety|protection|protected|guard|guardian|defense|defence|defender|prevention|armored|armoured|block|threat|antivirus|vigilance|vigilant|detection|scan|find|strength|strong|tough|invincible|invincibility|invulnerable|undamaged|audit|admin|verification|crest|bravery|knight|foot soldier|infantry|trooper|pawn|battle|war|military|army|cadet|scout|alert|warning|danger|caution|notice|error|risk|concern|hazard|exclamation mark|exclamation point|!|critical|urgent|severity|punctuation|symbol|unshielded|insecure|unsecured|unsafe|unprotected|unguarded|unarmored|unarmoured|defenseless|defenceless|undefended|blocked|stopped|intercepted|interception|saved|thwarted|unprevented|detected|scanned|found|exploit|vulnerability|vulnerable|weakness|infection|infected|compromised|data leak|audited|unverified|uncertified|emergency|attention|alarm|attacked|damaged|injured|hit|expired|disabled|inactive",
        "M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z M12 8v4 M12 16h.01",
    ),
    IconData::new(
        "shield-off",
        "data",
        "shield|privacy|safeguard|security|cybersecurity|secure|safety|protection|protected|guard|guardian|defense|defence|defender|prevention|armored|armoured|block|threat|antivirus|vigilance|vigilant|detection|scan|find|strength|strong|tough|invincible|invincibility|invulnerable|undamaged|audit|admin|verification|crest|bravery|knight|foot soldier|infantry|trooper|pawn|battle|war|military|army|cadet|scout|off|disable|hide|restricted|turn off|/|cancel|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line|unshielded|insecure|unsecured|unsafe|unprotected|unguarded|unarmored|unarmoured|defenseless|defenceless|undefended|interception|unprevented|undetected|exploit|vulnerability|vulnerable|weakness|infected|infection|compromised|data leak|unaudited|unverified|error|damaged|injured|hit|expired|eliminated",
        "m2 2 20 20 M5 5a1 1 0 0 0-1 1v7c0 5 3.5 7.5 7.67 8.94a1 1 0 0 0 .67.01c2.35-.82 4.48-1.97 5.9-3.71 M9.309 3.652A12.3 12.3 0 0 0 11.24 2.28a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1v7a10 10 0 0 1-.08 1.264",
    ),
    IconData::new(
        "shield-question-mark",
        "data",
        "shield|privacy|safeguard|security|cybersecurity|secure|safety|protection|protected|guard|guardian|defense|defence|defender|prevention|armored|armoured|block|threat|antivirus|vigilance|vigilant|detection|scan|find|strength|strong|tough|invincible|invincibility|invulnerable|undamaged|audit|admin|verification|crest|bravery|knight|foot soldier|infantry|trooper|pawn|battle|war|military|army|cadet|scout|help|assistance|support|guide|tutorial|manual|faq|hint|query|unknown|unidentified|unspecified|uncertain|unsure|doubt|undetermined|missing|to be determined|mystery|question|question mark|?|quiz|inquiry|enquiry|ask|punctuation|symbol|unshielded|insecure|unsecured|unsafe|unprotected|unguarded|unarmored|unarmoured|defenseless|defenceless|undefended|unprevented|undetected|exploit|vulnerability|vulnerable|weakness|infection|compromised|data leak|unverified|uncertified|inactive",
        "M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z M9 9.5a3 2.5 0 0 1 6 0c0 2-2 2-3 3.5 M12 17h.01",
    ),
    IconData::new(
        "shield-minus",
        "navigation",
        "shield|privacy|safeguard|security|cybersecurity|secure|safety|protection|protected|guard|guardian|defense|defence|defender|prevention|armored|armoured|block|threat|antivirus|vigilance|vigilant|detection|scan|find|strength|strong|tough|invincible|invincibility|invulnerable|undamaged|audit|admin|verification|crest|bravery|knight|foot soldier|infantry|trooper|pawn|battle|war|military|army|cadet|scout|minus|remove|delete|cancel|erase|subtract|reduce|clear|exclude|-|unshield|unsecure|unguard|unblock|clean|disinfect|patch|fix|stop|relax|weakened|damaged|hit|unarm|disable|deactivate|decommission|downgraded|minimum",
        "M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z M9 12h6",
    ),
    IconData::new(
        "book-x",
        "navigation",
        "reading|paperback|booklet|magazine|leaflet|pamphlet|tome|library|writing|written|writer|author|story|script|fiction|novel|information|knowledge|education|high school|university|college|academy|student|study|learning|homework|research|documentation|x|remove|delete|cancel|clear|close|discard|dismiss|erase|abort|reject|canceled|cancelled|cancellation|cross|times|ex|×|deny|decline|refuse|disabled|failed|unavailable|error|code|coding|version control|git|repository|misinformation|disinformation|misinformed|charlatan|sophistry|false|lies|untruth|propaganda|censored|forbidden|prohibited|banned|uneducated|re-education|unlearn",
        "m14.5 7.5-5 5 M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H19a1 1 0 0 1 1 1v18a1 1 0 0 1-1 1H6.5a1 1 0 0 1 0-5H20 m9.5 7.5 5 5",
    ),
    IconData::new(
        "book-open-check",
        "files",
        "reading|paperback|booklet|magazine|leaflet|pamphlet|tome|library|writing|written|writer|author|story|script|fiction|novel|information|knowledge|education|high school|university|college|academy|student|study|learning|homework|research|documentation|pages|screenplay|revealed|blank|plain|checkmark|done|completed|finished|successful|confirmed|verified|validated|approved|accepted|correct|valid|ticked|task|todo|selected|okay|ok|enabled|read|authored|published|informed|knowledgeable|educated|schooled|examined|tested|marked|passed|graduated|studied|learned|lesson|researched|documented|plain language|true|truth|corrected",
        "M12 5v16 m16 12 2 2 4-4 M22 6V5a2 2 0 0 0-1.999-2L16 3.002A5 5 0 0 0 12 5a5 5 0 0 0-4-2H4a2 2 0 0 0-2 2v12a2 2 0 0 0 1.999 2H8a5 5 0 0 1 4 2 5 5 0 0 1 4-2h4.001A2 2 0 0 0 22 17v-1.344",
    ),
    IconData::new(
        "book-check",
        "files",
        "reading|paperback|booklet|magazine|leaflet|pamphlet|tome|library|writing|written|writer|author|story|script|fiction|novel|information|knowledge|education|high school|university|college|academy|student|study|learning|homework|research|documentation|checkmark|done|completed|finished|successful|confirmed|verified|validated|approved|accepted|correct|valid|ticked|task|todo|selected|okay|ok|enabled|read|authored|published|informed|knowledgeable|educated|schooled|examined|tested|marked|passed|graduated|studied|learned|lesson|researched|documented|revealed|blank|plain language|true|truth|corrected",
        "M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H19a1 1 0 0 1 1 1v18a1 1 0 0 1-1 1H6.5a1 1 0 0 1 0-5H20 m9 9.5 2 2 4-4",
    ),
    IconData::new(
        "shield-ellipsis",
        "communication",
        "shield|privacy|safeguard|security|cybersecurity|secure|safety|protection|protected|guard|guardian|defense|defence|defender|prevention|armored|armoured|block|threat|antivirus|vigilance|vigilant|detection|scan|find|strength|strong|tough|invincible|invincibility|invulnerable|undamaged|audit|admin|verification|crest|bravery|knight|foot soldier|infantry|trooper|pawn|battle|war|military|army|cadet|scout|securing|protecting|guarding|armoring|armouring|defending|blocking|preventing|detecting|scanning|finding|auditing|verifying|upgrading|loader|loading|throbber|progress|dots|more|etc|...|…",
        "M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z M8 12h.01 M12 12h.01 M16 12h.01",
    ),
    IconData::new(
        "shield-plus",
        "communication",
        "shield|privacy|safeguard|security|cybersecurity|secure|safety|protection|protected|guard|guardian|defense|defence|defender|prevention|armored|armoured|block|threat|antivirus|vigilance|vigilant|detection|scan|find|strength|strong|tough|invincible|invincibility|invulnerable|undamaged|audit|admin|verification|crest|bravery|knight|foot soldier|infantry|trooper|pawn|battle|war|military|army|cadet|scout|plus|add|new|create|+|increase|increment|extra|insert|addition|added|professional|enterprise|full|maximum|upgraded|ultra|activate|enable|medic",
        "M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z M9 12h6 M12 9v6",
    ),
    IconData::new(
        "shield-lock",
        "data",
        "shield|privacy|safeguard|security|cybersecurity|secure|safety|protection|protected|guard|guardian|defense|defence|defender|prevention|armored|armoured|block|threat|antivirus|vigilance|vigilant|detection|scan|find|strength|strong|tough|invincible|invincibility|invulnerable|undamaged|audit|admin|verification|crest|bravery|knight|foot soldier|infantry|trooper|pawn|battle|war|military|army|cadet|scout|lock|padlock|private|password|restricted|encrypted|authorization|read-only|blocked|locked|authentication|credentials|data protection|encryption|login|ssl|tls|two-factor authentication|vpn",
        "M20 9.807V6a1 1 0 0 0-1-1c-2 0-4.49-1.19-6.24-2.72a1.17 1.17 0 0 0-1.52 0C9.5 3.8 7 5 5 5a1 1 0 0 0-1 1v7c0 3.88 2.107 6.254 5 7.796 M19 17v-2a2 2 0 0 0-4 0v2 M14 17H20A1 1 0 0 1 21 18V21A1 1 0 0 1 20 22H14A1 1 0 0 1 13 21V18A1 1 0 0 1 14 17Z",
    ),
    IconData::new(
        "shield-cog-corner",
        "communication",
        "shield|privacy|safeguard|security|cybersecurity|secure|safety|protection|protected|guard|guardian|defense|defence|defender|prevention|armored|armoured|block|threat|antivirus|vigilance|vigilant|detection|scan|find|strength|strong|tough|invincible|invincibility|invulnerable|undamaged|audit|admin|verification|crest|bravery|knight|foot soldier|infantry|trooper|pawn|battle|war|military|army|cadet|scout|cog|cogwheel|gear|pinion|sprocket|settings|configuration|preferences|options|customization|controls|control panel|edit|tools|shield cog",
        "M11 22c-3.806-1.45-7-3.966-7-9V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1v4 M14.923 16.547 14 16.164 m14.923 18.843-.923.383 M16.547 14.923 16.164 14 m16.547 20.467-.383.924 m18.843 14.923.383-.923 m19.225 21.391-.382-.924 m20.467 16.547.923-.383 m20.467 18.843.923.383 M14.695 17.695A3 3 0 1 0 20.695 17.695A3 3 0 1 0 14.695 17.695Z",
    ),
    IconData::new(
        "shield-user",
        "files",
        "shield|privacy|safeguard|security|cybersecurity|secure|safety|protection|protected|guard|guardian|defense|defence|defender|prevention|armored|armoured|block|threat|antivirus|vigilance|vigilant|detection|scan|find|strength|strong|tough|invincible|invincibility|invulnerable|undamaged|audit|admin|verification|crest|bravery|knight|foot soldier|infantry|trooper|pawn|battle|war|military|army|cadet|scout|user|people|identity|individual|personal|person|account|contact|profile|member|client|participant|guest|customer|username",
        "M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z M6.376 18.91a6 6 0 0 1 11.249.003 M8 11A4 4 0 1 0 16 11A4 4 0 1 0 8 11Z",
    ),
    IconData::new(
        "credit-card-x",
        "navigation",
        "bank|purchase|payment|cc|cashier|merchant|banking|wallet|checkout|billing|account|cardholder|debit|atm|cash machine|cash point|withdrawal|finance|financial|transaction|spending|budget|shopping|retail|store|mall|consumer|loyalty|points|cashback|contactless|chip|swipe|tap|x|remove|delete|cancel|clear|close|discard|dismiss|erase|abort|reject|canceled|cancelled|cancellation|cross|times|ex|×|deny|decline|refuse|disabled|failed|unavailable|error|declined|rejected|invalid",
        "M12.5 19H4a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v3.5 M2 10h20 M6 14h2 m16.5 14.5 5 5 m21.5 14.5-5 5",
    ),
    IconData::new(
        "database-x",
        "navigation",
        "storage|memory|container|tin|pot|bytes|servers|sql|db|query|sqlite|mysql|backup|export|import|dump|restore|migration|schema|records|tables|snapshot|archive|server|attachment|artifact|log|relational|dataset|dbms|structured data|data source|data|x|remove|delete|cancel|clear|close|discard|dismiss|erase|abort|reject|canceled|cancelled|cancellation|cross|times|ex|×|deny|decline|refuse|disabled|failed|unavailable|error|invalid|rejected|denied|disconnect",
        "m17 17 5 5 M19.323 13.744A9 3 0 0 0 21 12 M21 13.127V5 m22 17-5 5 M3 12a9 3 0 0 0 10.563 2.954 M3 5v14a9 3 0 0 0 10 2.981 M3 5A9 3 0 1 0 21 5A9 3 0 1 0 3 5Z",
    ),
    IconData::new(
        "shield-cog",
        "communication",
        "shield|privacy|safeguard|security|cybersecurity|secure|safety|protection|protected|guard|guardian|defense|defence|defender|prevention|armored|armoured|block|threat|antivirus|vigilance|vigilant|detection|scan|find|strength|strong|tough|invincible|invincibility|invulnerable|undamaged|audit|admin|verification|crest|bravery|knight|foot soldier|infantry|trooper|pawn|battle|war|military|army|cadet|scout|cog|cogwheel|gear|pinion|sprocket|settings|configuration|preferences|options|customization|controls|control panel|edit|tools",
        "m10.929 14.467-.383.924 M10.929 8.923 10.546 8 M13.225 8.923 13.608 8 m13.607 15.391-.382-.924 m14.849 10.547.923-.383 m14.849 12.843.923.383 M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z m9.305 10.547-.923-.383 m9.305 12.843-.923.383 M9.077 11.695A3 3 0 1 0 15.077 11.695A3 3 0 1 0 9.077 11.695Z",
    ),
    IconData::new(
        "book-heart",
        "files",
        "reading|paperback|booklet|magazine|leaflet|pamphlet|tome|library|writing|written|writer|author|story|script|fiction|novel|information|knowledge|education|high school|university|college|academy|student|study|learning|homework|research|documentation|favorite|favourite|like|love|save|wishlist|reaction|health|diary|romance|journal|entry|entries|personal|private|secret|crush|emotion|feminine|girls|teens|teenager|therapy|therapeutic|therapist|planner|organizer|organiser|notes|notepad|stationery|sketchbook",
        "M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H19a1 1 0 0 1 1 1v18a1 1 0 0 1-1 1H6.5a1 1 0 0 1 0-5H20 M8.62 9.8A2.25 2.25 0 1 1 12 6.836a2.25 2.25 0 1 1 3.38 2.966l-2.626 2.856a.998.998 0 0 1-1.507 0z",
    ),
    IconData::new(
        "shield-half",
        "communication",
        "shield|privacy|safeguard|security|cybersecurity|secure|safety|protection|protected|guard|guardian|defense|defence|defender|prevention|armored|armoured|block|threat|antivirus|vigilance|vigilant|detection|scan|find|strength|strong|tough|invincible|invincibility|invulnerable|undamaged|audit|admin|verification|crest|bravery|knight|foot soldier|infantry|trooper|pawn|battle|war|military|army|cadet|scout|logo|sigil|flag|team|faction|fraternity|university|college|academy|school|education|uniform|ranking",
        "M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z M12 22V2",
    ),
    IconData::new(
        "book-key",
        "files",
        "reading|paperback|booklet|magazine|leaflet|pamphlet|tome|library|writing|written|writer|author|story|script|fiction|novel|information|knowledge|education|high school|university|college|academy|student|study|learning|homework|research|documentation|key|password|security|secure|keychain|key ring|access|credentials|unlocked|permission|authentication|authorization|passkey|secret|token|API key|encryption|protection|protected|privacy|private|public|license|ownership|code|coding|version control|git|repository|hidden|revealed",
        "M13 2H6.5A2.5 2.5 0 0 0 4 4.5v15 M17 2v6 M17 4h2 M20 15.2V21a1 1 0 0 1-1 1H6.5a1 1 0 0 1 0-5H20 M15 10A2 2 0 1 0 19 10A2 2 0 1 0 15 10Z",
    ),
    IconData::new(
        "brick-wall-shield",
        "communication",
        "bricks|mortar|cement|materials|construction|builder|labourer|quantity surveyor|blocks|stone|shield|privacy|safeguard|security|cybersecurity|secure|safety|protection|protected|guard|guardian|defense|defence|defender|prevention|firewall|armored|armoured|block|threat|antivirus|vigilance|vigilant|detection|scan|find|strength|strong|tough|invincible|invincibility|invulnerable|undamaged|audit|admin|verification|crest|bravery|knight|foot soldier|infantry|trooper|pawn|battle|war|military|army|cadet|scout",
        "M12 9v1.258 M16 3v5.46 M21 9.118V5a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h5.75 M22 17.5c0 2.499-1.75 3.749-3.83 4.474a.5.5 0 0 1-.335-.005c-2.085-.72-3.835-1.97-3.835-4.47V14a.5.5 0 0 1 .5-.499c1 0 2.25-.6 3.12-1.36a.6.6 0 0 1 .76-.001c.875.765 2.12 1.36 3.12 1.36a.5.5 0 0 1 .5.5z M3 15h7 M3 9h12.142 M8 15v6 M8 3v6",
    ),
    IconData::new(
        "ticket-slash",
        "navigation",
        "entry|pass|voucher|event|concert|show|perforated|dashed|invite|invitation|minus|remove|delete|cancel|erase|subtract|reduce|clear|exclude|-|off|disable|hide|restricted|turn off|block|/|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line|redeemed|used|marked|checked|verified|spoiled|invalidated|void|denied|refused|banned|barred|cancellation|refunded|error",
        "M2 9a3 3 0 0 1 0 6v2a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-2a3 3 0 0 1 0-6V7a2 2 0 0 0-2-2H4a2 2 0 0 0-2 2Z m9.5 14.5 5-5",
    ),
    IconData::new(
        "pen-off",
        "data",
        "edit|modify|update|revise|amend|create|change|write|writer|writing|pencil|compose|draft|author|annotate|comment|note|draw|sketch|doodle|rename|customize|biro|ink|marker|felt tip|stationery|artist|off|disable|hide|restricted|turn off|block|/|cancel|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line|non-editable|locked|read-only|unmodifiable|frozen",
        "m10 10-6.157 6.162a2 2 0 0 0-.5.833l-1.322 4.36a.5.5 0 0 0 .622.624l4.358-1.323a2 2 0 0 0 .83-.5L14 13.982 m12.829 7.172 4.359-4.346a1 1 0 1 1 3.986 3.986l-4.353 4.353 m2 2 20 20",
    ),
    IconData::new(
        "book-plus",
        "files",
        "reading|paperback|booklet|magazine|leaflet|pamphlet|tome|library|writing|written|writer|author|story|script|fiction|novel|information|knowledge|education|high school|university|college|academy|student|study|learning|homework|research|documentation|plus|add|new|create|+|increase|increment|extra|insert|addition|added|code|coding|version control|git|repository|read|write|publish|inform|graduate|re-educate|learn|improve|upgrade|level up",
        "M12 7v6 M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H19a1 1 0 0 1 1 1v18a1 1 0 0 1-1 1H6.5a1 1 0 0 1 0-5H20 M9 10h6",
    ),
    IconData::new(
        "book-audio",
        "files",
        "reading|paperback|booklet|magazine|leaflet|pamphlet|tome|library|writing|written|writer|author|story|script|fiction|novel|information|knowledge|education|high school|university|college|academy|student|study|learning|homework|research|documentation|graphic equaliser|sound|noise|listen|hearing|hertz|frequency|wavelength|vibrate|sine|synthesizer|synthesiser|levels|track|music|playback|radio|broadcast|airwaves|voice|vocals|singer|song|audiobook|listening",
        "M12 6v7 M16 8v3 M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H19a1 1 0 0 1 1 1v18a1 1 0 0 1-1 1H6.5a1 1 0 0 1 0-5H20 M8 8v3",
    ),
    IconData::new(
        "credit-card-check",
        "people",
        "bank|purchase|payment|cc|cashier|merchant|banking|wallet|checkout|billing|account|cardholder|debit|atm|cash machine|cash point|withdrawal|finance|financial|transaction|spending|budget|shopping|retail|store|mall|consumer|loyalty|points|cashback|contactless|chip|swipe|tap|checkmark|done|completed|finished|successful|confirmed|verified|validated|approved|accepted|correct|valid|ticked|task|todo|selected|okay|ok|enabled|authorized",
        "M12.5 19H4a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v4 M2 10h20 M6 14h2 m16 17 2 2 4-4",
    ),
    IconData::new(
        "database-search",
        "files",
        "storage|memory|container|tin|pot|bytes|servers|sql|db|query|sqlite|mysql|backup|export|import|dump|restore|migration|schema|records|tables|snapshot|archive|server|attachment|artifact|log|relational|dataset|dbms|structured data|data source|data|search|magnifier|scan|scanning|browsing|finding|find|lookup|locate|explore|discover|browse|inspect|examine|investigate|magnifying glass|lens|zoom|inspection|visual search|loupe",
        "M21 11.693V5 m22 22-1.875-1.875 M3 12a9 3 0 0 0 8.697 2.998 M3 5v14a9 3 0 0 0 9.28 2.999 M15 18A3 3 0 1 0 21 18A3 3 0 1 0 15 18Z M3 5A9 3 0 1 0 21 5A9 3 0 1 0 3 5Z",
    ),
    IconData::new(
        "globe-ban",
        "communication",
        "world|browser|language|translate|location|country|coverage|publish|connection|global|earth|globe|internet|planet|network|www|http|https|website|off|disable|hide|restricted|turn off|block|/|cancel|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line|web|banned|geo blocking|offline|parental controls|content filter|region lock|public access|access control|domain blocking|region restriction",
        "M12 22a14.48 14.48 0 0 1-4.008-10C7.993 9.136 9 5.258 11 2.05A10 10 0 0 0 12 22 m15.172 3.172 5.656 5.656 M15.86 14a14.5 14.5 0 0 1-3.859 8 10 10 0 0 0 9.949-9 M2 12h10.5 M14 6A4 4 0 1 0 22 6A4 4 0 1 0 14 6Z",
    ),
    IconData::new(
        "message-circle-off",
        "navigation",
        "comment|chat|conversation|dialog|feedback|speech bubble|x|remove|delete|cancel|clear|close|discard|dismiss|erase|abort|reject|canceled|cancelled|cancellation|cross|times|ex|×|deny|decline|refuse|disabled|failed|unavailable|error|off|disable|hide|restricted|turn off|block|/|inactive|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line|silence|mute|moderate",
        "m2 2 20 20 M4.93 4.929a10 10 0 0 0-1.938 11.412 2 2 0 0 1 .094 1.167l-1.065 3.29a1 1 0 0 0 1.236 1.168l3.413-.998a2 2 0 0 1 1.099.092 10 10 0 0 0 11.302-1.989 M8.35 2.69A10 10 0 0 1 21.3 15.65",
    ),
    IconData::new(
        "message-square-off",
        "navigation",
        "comment|chat|conversation|dialog|feedback|speech bubble|x|remove|delete|cancel|clear|close|discard|dismiss|erase|abort|reject|canceled|cancelled|cancellation|cross|times|ex|×|deny|decline|refuse|disabled|failed|unavailable|error|off|disable|hide|restricted|turn off|block|/|inactive|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line|silence|mute|moderate",
        "M19 19H6.828a2 2 0 0 0-1.414.586l-2.202 2.202A.7.7 0 0 1 2 21.286V5a2 2 0 0 1 1.184-1.826 m2 2 20 20 M8.656 3H20a2 2 0 0 1 2 2v11.344",
    ),
    IconData::new(
        "pencil-off",
        "data",
        "edit|modify|update|revise|amend|create|change|write|writer|writing|pencil|compose|draft|author|annotate|comment|note|draw|sketch|doodle|rename|customize|rubber|stationery|artist|off|disable|hide|restricted|turn off|block|/|cancel|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line|non-editable|locked|read-only|unmodifiable|frozen",
        "m10 10-6.157 6.162a2 2 0 0 0-.5.833l-1.322 4.36a.5.5 0 0 0 .622.624l4.358-1.323a2 2 0 0 0 .83-.5L14 13.982 m12.829 7.172 4.359-4.346a1 1 0 1 1 3.986 3.986l-4.353 4.353 m15 5 4 4 m2 2 20 20",
    ),
    IconData::new(
        "audio-lines-off",
        "data",
        "graphic equaliser|sound|noise|listen|hearing|hertz|frequency|wavelength|vibrate|sine|synthesizer|synthesiser|levels|track|music|playback|radio|broadcast|airwaves|voice|vocals|singer|song|off|disable|hide|restricted|turn off|block|/|cancel|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line|audio|mute|silence|equalizer|equaliser|waveform",
        "M10 10v11 M10 3v1.35 M14 14v1 M14 8v.35 M18 5v7.35 M2 10v3 m2 2 20 20 M22 10v3 M6 6v11",
    ),
    IconData::new(
        "audio-lines-x",
        "navigation",
        "graphic equaliser|sound|noise|listen|hearing|hertz|frequency|wavelength|vibrate|sine|synthesizer|synthesiser|levels|track|music|playback|radio|broadcast|airwaves|voice|vocals|singer|song|x|remove|delete|cancel|clear|close|discard|dismiss|erase|abort|reject|canceled|cancelled|cancellation|cross|times|ex|×|deny|decline|refuse|disabled|failed|unavailable|error|mute|silence|equalizer|equaliser|waveform",
        "M10 3v18 M14 8v6.35 m17 17 5 5 M18 5v8.1 M2 10v3 M22 10v3 m22 17-5 5 M6 6v11",
    ),
    IconData::new(
        "book-user",
        "files",
        "reading|paperback|booklet|magazine|leaflet|pamphlet|tome|library|writing|written|writer|author|story|script|fiction|novel|information|knowledge|education|high school|university|college|academy|student|study|learning|homework|research|documentation|user|people|identity|individual|personal|person|account|contact|profile|member|client|participant|guest|customer|username|family|friends|acquaintances|details|addresses|phone numbers|directory|listing|networking",
        "M15 13a3 3 0 1 0-6 0 M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H19a1 1 0 0 1 1 1v18a1 1 0 0 1-1 1H6.5a1 1 0 0 1 0-5H20 M10 8A2 2 0 1 0 14 8A2 2 0 1 0 10 8Z",
    ),
    IconData::new(
        "germ-off",
        "media",
        "virus|microbe|bacterium|bacteria|germ|organism|cilia|pathogen|infection|disease|contagion|contamination|microbiology|health|medicine|biology|science|microorganism|pandemic|epidemic|outbreak|amoeba|flu|security|single cell|unicellular|vaccine|immunity|quarantine|off|disable|hide|restricted|turn off|block|/|cancel|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line",
        "m11 2 .925 1.848 M13 15h.01 M13.424 7.768a2 2 0 1 1 2.808 2.808 m16 21-1-2.472 M16.988 16.988A12 12 0 0 1 9 20a5 5 0 0 1-2.759-9.171 8.8 8.8 0 0 0 2.307-2.28 m19 2-1 1.804 m2 19 2.746-1.373 m2 2 20 20 m22 16-2.474-2.13a12 12 0 0 0 1.376-3.786 6 6 0 0 0-10.313-5.151 m22 5-1.804 1 m3 10 2 2 M9 16h.01 M9 20v2",
    ),
    IconData::new(
        "shield-house",
        "communication",
        "shield|privacy|safeguard|security|cybersecurity|secure|safety|protection|protected|guard|guardian|defense|defence|defender|prevention|armored|armoured|block|threat|antivirus|vigilance|vigilant|detection|scan|find|strength|strong|tough|invincible|invincibility|invulnerable|undamaged|audit|admin|verification|crest|bravery|knight|foot soldier|infantry|trooper|pawn|battle|war|military|army|cadet|scout|property|household|connectivity|building|residence",
        "M15 22a1 1 0 0 1-1-1v-4a1 1 0 0 1 .445-.832l3-2a1 1 0 0 1 1.11 0l3 2A1 1 0 0 1 22 17v4a1 1 0 0 1-1 1z M18 22v-3 M20 10.418V6a1 1 0 0 0-1-1c-2 0-4.49-1.19-6.24-2.72a1.17 1.17 0 0 0-1.52 0C9.5 3.8 7 5 5 5a1 1 0 0 0-1 1v7c0 4.602 2.67 7.1 6.037 8.603",
    ),
    IconData::new(
        "book-lock",
        "files",
        "reading|paperback|booklet|magazine|leaflet|pamphlet|tome|library|writing|written|writer|author|story|script|fiction|novel|information|knowledge|education|high school|university|college|academy|student|study|learning|homework|research|documentation|lock|padlock|private|privacy|protection|password|secure|security|safety|protected|restricted|encrypted|authorization|read-only|blocked|locked|code|coding|version control|git|repository|secret|hidden",
        "M18 6V4a2 2 0 1 0-4 0v2 M20 15v6a1 1 0 0 1-1 1H6.5a1 1 0 0 1 0-5H20 M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H10 M13 6H19A1 1 0 0 1 20 7V10A1 1 0 0 1 19 11H13A1 1 0 0 1 12 10V7A1 1 0 0 1 13 6Z",
    ),
    IconData::new(
        "book-minus",
        "navigation",
        "reading|paperback|booklet|magazine|leaflet|pamphlet|tome|library|writing|written|writer|author|story|script|fiction|novel|information|knowledge|education|high school|university|college|academy|student|study|learning|homework|research|documentation|minus|remove|delete|cancel|erase|subtract|reduce|clear|exclude|-|code|coding|version control|git|repository|censor|forbid|prohibit|ban|uneducated|re-educate|unlearn|downgrade",
        "M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H19a1 1 0 0 1 1 1v18a1 1 0 0 1-1 1H6.5a1 1 0 0 1 0-5H20 M9 10h6",
    ),
    IconData::new(
        "database-check",
        "files",
        "storage|memory|container|tin|pot|bytes|servers|sql|db|query|sqlite|mysql|backup|export|import|dump|restore|migration|schema|records|tables|snapshot|archive|server|attachment|artifact|log|relational|dataset|dbms|structured data|data source|data|checkmark|done|completed|finished|successful|confirmed|verified|validated|approved|accepted|correct|valid|ticked|task|todo|selected|okay|ok|enabled",
        "m16 19 2 2 4-4 M21 13.127V5 M3 12a9 3 0 0 0 18 0 M3 5v14a9 3 0 0 0 10.318 2.968 M3 5A9 3 0 1 0 21 5A9 3 0 1 0 3 5Z",
    ),
    IconData::new(
        "monitor-activity",
        "navigation",
        "tv|computer|desktop|screen|display|external display|screen sharing|virtual machine|vm|pulse|action|motion|movement|exercise|fitness|healthcare|heart rate monitor|vital signs|vitals|emergency room|er|intensive care|hospital|defibrillator|earthquake|seismic|magnitude|richter scale|aftershock|tremor|shockwave|audio|waveform|synthesizer|synthesiser|music|heartbeat|health|performance|diagnostics|metrics|telemetry|network|observability|uptime|server|infrastructure|resource usage|system status|real-time|monitoring|dashboard",
        "M12 17v4 M18 10h-2.315a1 1 0 0 0-.932.64l-.787 2.034a.5.5 0 0 1-.932 0l-2.068-5.348a.5.5 0 0 0-.932 0l-.787 2.035a1 1 0 0 1-.932.639H6 M8 21h8 M4 3H20A2 2 0 0 1 22 5V15A2 2 0 0 1 20 17H4A2 2 0 0 1 2 15V5A2 2 0 0 1 4 3Z",
    ),
    IconData::new(
        "search-x",
        "navigation",
        "search|magnifier|scan|scanning|browsing|finding|find|lookup|query|locate|explore|discover|browse|inspect|examine|investigate|magnifying glass|lens|zoom|inspection|visual search|loupe|enlarge|x|remove|delete|cancel|clear|close|discard|dismiss|erase|abort|reject|canceled|cancelled|cancellation|cross|times|ex|×|deny|decline|refuse|disabled|failed|unavailable|error|stop|404|not found|page not found",
        "m13.5 8.5-5 5 m8.5 8.5 5 5 M3 11A8 8 0 1 0 19 11A8 8 0 1 0 3 11Z m21 21-4.3-4.3",
    ),
    IconData::new(
        "app-window-mac-x",
        "navigation",
        "application|app|window|gui|interface|modal|popup|menu bar|pane|executable|instance|integration|software|preferences|macos|osx|desktop|title bar|traffic lights|close button|minimize|maximize|native app|x|remove|delete|cancel|clear|close|discard|dismiss|erase|abort|reject|canceled|cancelled|cancellation|cross|times|ex|×|deny|decline|refuse|disabled|failed|unavailable|error|uninstall|crash|quit",
        "M10 8h.01 M12.5 20H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v4.5 m16.5 14.5 5 5 m21.5 14.5-5 5 M6 8h.01",
    ),
    IconData::new(
        "book-copy",
        "files",
        "reading|paperback|booklet|magazine|leaflet|pamphlet|tome|library|writing|written|writer|author|story|script|fiction|novel|information|knowledge|education|high school|university|college|academy|student|study|learning|homework|research|documentation|clone|duplicate|multiple|code|coding|version control|git|repository|fork|books|copies|copied|plagiarism|plagiarised|plagiarized|reading list|informed|knowledgeable|knowledgable|smart|intelligent|intellectual",
        "M5 7a2 2 0 0 0-2 2v11 M5.803 18H5a2 2 0 0 0 0 4h9.5a.5.5 0 0 0 .5-.5V21 M9 15V4a2 2 0 0 1 2-2h9.5a.5.5 0 0 1 .5.5v14a.5.5 0 0 1-.5.5H11a2 2 0 0 1 0-4h10",
    ),
    IconData::new(
        "book-search",
        "files",
        "reading|paperback|booklet|magazine|leaflet|pamphlet|tome|library|writing|written|writer|author|story|script|fiction|novel|information|knowledge|education|high school|university|college|academy|student|study|learning|homework|research|documentation|search|magnifier|scan|scanning|browsing|finding|find|lookup|query|locate|explore|discover|browse|inspect|examine|investigate|magnifying glass|lens|zoom|inspection|visual search|loupe",
        "M11 22H5.5a1 1 0 0 1 0-5h4.501 m21 22-1.879-1.878 M3 19.5v-15A2.5 2.5 0 0 1 5.5 2H18a1 1 0 0 1 1 1v8 M14 18A3 3 0 1 0 20 18A3 3 0 1 0 14 18Z",
    ),
    IconData::new(
        "package-question-mark",
        "files",
        "box|container|storage|sealed|delivery|undelivered|unopened|packed|archive|zip|module|shipping|recipient|inventory|logistics|tracking|order|product|help|assistance|support|guide|tutorial|manual|faq|hint|query|unknown|unidentified|unspecified|uncertain|unsure|doubt|undetermined|missing|to be determined|mystery|question|question mark|?|quiz|inquiry|enquiry|ask|punctuation|symbol|unresolved|placeholder|pending|lost|dependency",
        "M12 22V12l8.71-5 M21 10.342V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l2.33-1.332 M3.29 7 12 12 m7.5 4.27 9 5.15 M19 18.5c.5-1 2-1 2-2.5a2 2 0 0 0-2-2 2.5 2.5 0 0 0-2 1 M19 22h.01",
    ),
    IconData::new(
        "globe-off",
        "communication",
        "world|browser|language|translate|location|country|coverage|publish|connection|global|earth|globe|internet|planet|network|www|http|https|website|off|disable|hide|restricted|turn off|block|/|cancel|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line|mute|avoid|offline|disconnected|no connection|network failure|signal off",
        "M10.114 4.462A14.5 14.5 0 0 1 12 2a10 10 0 0 1 9.313 13.643 M15.557 15.556A14.5 14.5 0 0 1 12 22 10 10 0 0 1 4.929 4.929 M15.892 10.234A14.5 14.5 0 0 0 12 2a10 10 0 0 0-3.643.687 M17.656 12H22 M19.071 19.071A10 10 0 0 1 12 22 14.5 14.5 0 0 1 8.44 8.45 M2 12h10 m2 2 20 20",
    ),
    IconData::new(
        "carton-off",
        "communication",
        "milk|dairy|beverage|drink|diet|lactose|liquid|liter|litre|pint|pints|pasteurized|skim|skimmed|container|packaging|grocery|juice|cream|cow|off|disable|hide|restricted|turn off|block|/|cancel|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line|lactose free|non dairy|allergy|intolerance|vegan",
        "M10 10H5v10a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2v-1 M13 22v-9 M13.902 8.245 16 6h-4.343 M19 13.343V10a2 2 0 0 0-.539-1.367L16 6V3a1 1 0 0 0-1-1H9a1 1 0 0 0-.857.486 m2 2 20 20 M7.034 7.034 5.539 8.633A2 2 0 0 0 5 10",
    ),
    IconData::new(
        "columns-2-plus-left",
        "data",
        "lines|list|queue|preview|panel|parallel|series|split|vertical|horizontal|half|center|middle|even|sidebar|drawer|gutter|fold|reflow|typography|pagination|pages|plus|add|new|create|+|increase|increment|extra|insert|addition|added|position|placement|left|left edge|leftmost|left side|inline|x|x-axis|settings|customize|table|grid|adjust|configuration|layout",
        "M12 3v18 M3 5.536V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-.535 M5 15V9 M8 12H2",
    ),
    IconData::new(
        "columns-2-plus-right",
        "data",
        "lines|list|queue|preview|panel|parallel|series|split|vertical|horizontal|half|center|middle|even|sidebar|drawer|gutter|fold|reflow|typography|pagination|pages|plus|add|new|create|+|increase|increment|extra|insert|addition|added|position|placement|right|right edge|rightmost|right side|inline|x|x-axis|settings|customize|table|grid|adjust|configuration|layout",
        "M12 3v18 M16 12h6 M19 15V9 M21 5.536V5a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-.535",
    ),
    IconData::new(
        "credit-card-plus",
        "files",
        "bank|purchase|payment|cc|cashier|merchant|banking|wallet|checkout|billing|account|cardholder|debit|atm|cash machine|cash point|withdrawal|finance|financial|transaction|spending|budget|shopping|retail|store|mall|consumer|loyalty|points|cashback|contactless|chip|swipe|tap|plus|add|new|create|+|increase|increment|extra|insert|addition|added|link|save|method|plastic",
        "M22 11.354V7a2 2 0 0 0-2-2H4a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2h8.536 M22 10H2 M6 14h2 M16 17h6 M19 14v6",
    ),
    IconData::new(
        "globe-x",
        "navigation",
        "world|browser|language|translate|location|country|coverage|publish|connection|global|earth|globe|internet|planet|network|www|http|https|website|x|remove|delete|cancel|clear|close|discard|dismiss|erase|abort|reject|canceled|cancelled|cancellation|cross|times|ex|×|deny|decline|refuse|disabled|failed|unavailable|error|offline|disconnected|no connection|network failure|signal off",
        "m16 3 5 5 M2 12h20A10 10 0 1 1 12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 4-10 m21 3-5 5",
    ),
    IconData::new(
        "notebook-pen",
        "files",
        "notepad|notes|stationery|sketchbook|moleskine|closure|strap|band|elastic|organizer|organiser|planner|diary|journal|writing|written|writer|reading|high school|university|college|academy|student|study|homework|research|edit|modify|update|revise|amend|create|change|write|pencil|compose|draft|author|annotate|comment|note|draw|sketch|doodle|rename|customize|noted|eraser|rubber",
        "M13.4 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-7.4 M2 6h4 M2 10h4 M2 14h4 M2 18h4 M21.378 5.626a1 1 0 1 0-3.004-3.004l-5.01 5.012a2 2 0 0 0-.506.854l-.837 2.87a.5.5 0 0 0 .62.62l2.87-.837a2 2 0 0 0 .854-.506z",
    ),
    IconData::new(
        "star-x",
        "navigation",
        "starred|featured|favorite|favourite|save|wishlist|bookmark|highlight|important|priority|rating|review|score|quality|award|achievement|excellence|like|x|remove|delete|cancel|clear|close|discard|dismiss|erase|abort|reject|canceled|cancelled|cancellation|cross|times|ex|×|deny|decline|refuse|disabled|failed|unavailable|error|mark|symbol|shape|vector|design|graphic",
        "m15.5 15.5 5 5 m20.063 11.525 1.777-1.731a.53.53 0 0 0-.294-.905l-5.166-.755a2.1 2.1 0 0 1-1.595-1.16l-2.31-4.68a.53.53 0 0 0-.95.001L9.216 6.974a2.1 2.1 0 0 1-1.597 1.16l-5.165.755a.53.53 0 0 0-.294.906l3.736 3.637a2.1 2.1 0 0 1 .611 1.879l-.88 5.139a.53.53 0 0 0 .769.56l4.617-2.428a2.1 2.1 0 0 1 .987-.243 2 2 0 0 1 .132.004 m20.5 15.5-5 5",
    ),
    IconData::new(
        "virus-off",
        "navigation",
        "pathogen|infection|disease|illness|contagion|outbreak|pandemic|epidemic|covid|coronavirus|germ|microbe|microorganism|biology|medical|healthcare|malware|cybersecurity|threat|off|disable|hide|restricted|turn off|block|/|cancel|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line|antivirus|removed|clean|safe|prevention|quarantine",
        "M10.01 10h.01 M12 14.991h.01 M12 22v-3 M12 2v3 M13 22h-2 M13 2h-2 m16.5 19.794-1-1.733 m16.5 4.205-1 1.732 M18.891 13.235a7 7 0 0 0-8.126-8.126 m19.794 7.5-1.732 1 M2 12h3 M2 13v-2 m2 2 20 20 M22 12h-3 M22 13v-2 m4.206 16.5 1.732-1 m4.206 7.5 1.732 1 M7.05 7.05a7 7 0 0 0 9.9 9.9 m7.5 19.794 1-1.733 M9 12h.01",
    ),
    IconData::new(
        "credit-card-minus",
        "navigation",
        "bank|purchase|payment|cc|cashier|merchant|banking|wallet|checkout|billing|account|cardholder|debit|atm|cash machine|cash point|withdrawal|finance|financial|transaction|spending|budget|shopping|retail|store|mall|consumer|loyalty|points|cashback|contactless|chip|swipe|tap|minus|remove|delete|cancel|erase|subtract|reduce|clear|exclude|-|unlink|revoke|decline|canceled",
        "M22 13V7a2 2 0 0 0-2-2H4a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2h8.536 M22 10H2 M6 14h2 M16 17h6",
    ),
    IconData::new(
        "shield-keyhole",
        "communication",
        "shield|privacy|safeguard|security|cybersecurity|secure|safety|protection|protected|guard|guardian|defense|defence|defender|prevention|armored|armoured|block|threat|antivirus|vigilance|vigilant|detection|scan|find|strength|strong|tough|invincible|invincibility|invulnerable|undamaged|audit|admin|verification|crest|bravery|knight|foot soldier|infantry|trooper|pawn|battle|war|military|army|cadet|scout",
        "M12 13v3 M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z M10 11A2 2 0 1 0 14 11A2 2 0 1 0 10 11Z",
    ),
    IconData::new(
        "square-dashed-x",
        "navigation",
        "dashed|dotted|broken line|selection|square|rectangular|marquee|tool|box|region|area|region of interest|x|remove|delete|cancel|clear|close|discard|dismiss|erase|abort|reject|canceled|cancelled|cancellation|cross|times|ex|×|deny|decline|refuse|disabled|failed|unavailable|error|deselect|unselect|select|border|width|layout|style|design|rectangle|aspect ratio|1:1",
        "M14 21h1 M14 3h1 M19 3a2 2 0 0 1 2 2 M21 14v1 M21 19a2 2 0 0 1-2 2 M21 9v1 M3 14v1 M3 9v1 M5 21a2 2 0 0 1-2-2 M5 3a2 2 0 0 0-2 2 m9 15 6-6 M9 21h1 M9 3h1 m9 9 6 6",
    ),
    IconData::new(
        "square-dashed-x-corner",
        "navigation",
        "dashed|dotted|broken line|selection|square|rectangular|marquee|tool|box|region|area|region of interest|x|remove|delete|cancel|clear|close|discard|dismiss|erase|abort|reject|canceled|cancelled|cancellation|cross|times|ex|×|deny|decline|refuse|disabled|failed|unavailable|error|deselect|unselect|select|border|width|layout|style|design|rectangle|aspect ratio|1:1",
        "M14 3h1 m16 16 5 5 M19 3a2 2 0 0 1 2 2 m21 16-5 5 M21 9v1 M3 14v1 M3 9v1 M5 21a2 2 0 0 1-2-2 M5 3a2 2 0 0 0-2 2 M9 21h1 M9 3h1",
    ),
    IconData::new(
        "tv-minimal-play",
        "media",
        "television|stream|display|widescreen|high-definition|hd|1080p|4k|8k|smart|digital|video|entertainment|showtime|channels|terrestrial|satellite|cable|broadcast|live|frequency|tune|scan|aerial|receiver|transmission|signal|connection|connectivity|flat screen|home cinema|catchup|start|run|running|execute|launch|resume|preview|begin|continue|proceed|activate|trigger|initiate|movie|ott|film",
        "M15.033 9.44a.647.647 0 0 1 0 1.12l-4.065 2.352a.645.645 0 0 1-.968-.56V7.648a.645.645 0 0 1 .967-.56z M7 21h10 M4 3H20A2 2 0 0 1 22 5V15A2 2 0 0 1 20 17H4A2 2 0 0 1 2 15V5A2 2 0 0 1 4 3Z",
    ),
    IconData::new(
        "notebook-dot",
        "files",
        "notepad|notes|stationery|sketchbook|moleskine|closure|strap|band|elastic|organizer|organiser|planner|diary|journal|writing|written|writer|reading|high school|university|college|academy|student|study|homework|research|notification|indicator|badge|pill|bullet|spot|marker|new|status|online|active|unread|current|document|file|page|paper|record|entry|notebook|note",
        "M16 11.75V22 M2 10h4 M2 14h4 M2 18h4 M2 6h4 M20 11.75V20a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h5.65 M15 5A3 3 0 1 0 21 5A3 3 0 1 0 15 5Z",
    ),
    IconData::new(
        "route-off",
        "navigation",
        "path|journey|planner|points|stops|stations|direction|right|flow|reroute|detour|navigate|forward|auto|map|waypoint|gps|turn|location|directional|off|disable|hide|restricted|turn off|block|/|cancel|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line|reset|clear|closed",
        "M3 19A3 3 0 1 0 9 19A3 3 0 1 0 3 19Z M9 19h8.5c.4 0 .9-.1 1.3-.2 M5.2 5.2A3.5 3.53 0 0 0 6.5 12H12 m2 2 20 20 M21 15.3a3.5 3.5 0 0 0-3.3-3.3 M15 5h-4.3 M15 5A3 3 0 1 0 21 5A3 3 0 1 0 15 5Z",
    ),
    IconData::new(
        "trash-off",
        "navigation",
        "minus|remove|delete|cancel|erase|subtract|reduce|clear|exclude|-|empty|deletion|cleanup|junk|garbage|bin|waste|recycle|discard|rubbish|off|disable|hide|restricted|turn off|block|/|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line|trash|prevent|locked|protected",
        "M10 11v6 M14 17v-3 M16 6V4a2 2 0 0 0-2-2h-4a2 2 0 0 0-1.576.768 M19 6v7.344 m2 2 20 20 M21 6h-9.344 M3 6h3 M5 6v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2v-1",
    ),
    IconData::new(
        "book-exclamation-point",
        "files",
        "reading|paperback|booklet|magazine|leaflet|pamphlet|tome|library|writing|written|writer|author|story|script|fiction|novel|information|knowledge|education|high school|university|college|academy|student|study|learning|homework|research|documentation|alert|warning|danger|caution|notice|error|risk|concern|hazard|exclamation mark|exclamation point|!|critical|urgent|severity|punctuation|symbol",
        "M12 13h.01 M12 6v3 M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H19a1 1 0 0 1 1 1v18a1 1 0 0 1-1 1H6.5a1 1 0 0 1 0-5H20",
    ),
    IconData::new(
        "bookmark-off",
        "navigation",
        "save|favorite|favourite|mark|label|attachment|file|stick|pin|read|clip|marker|tag|off|disable|hide|restricted|turn off|block|/|cancel|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line|unsaved|unfavorite|unmarked|unlabel|removed|unpin|unread|unclip|untag",
        "M19 19v1a1 1 0 0 1-1.496.868l-4.512-2.578a2 2 0 0 0-1.984 0l-4.512 2.578A1 1 0 0 1 5 20V5 m2 2 20 20 M8.656 3H17a2 2 0 0 1 2 2v8.344",
    ),
    IconData::new(
        "mouth-off",
        "communication",
        "speech|voice|talk|speaking|taste|tasting|flavor|palate|tongue|gustatory|oral|dental|expression|communication|accessibility|off|disable|hide|restricted|turn off|block|/|cancel|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line|mute|silence|speechless|taste loss|flavor loss|ageusia|tasteless",
        "M13.074 7.417a2.6 2.6 0 0 1 2.989.099c1.829 1.36 3.053 2.076 5.479 3.644a1 1 0 0 1 .308 1.368 11.6 11.6 0 0 1-1.617 2.05 M2 12a50.5 50.5 0 0 0 10.99.99 m2 2 20 20 M21 11a1 1 0 0 1 1 1 51 51 0 0 1-3.734.61 M7.695 7.695c-1.7 1.247-2.92 1.967-5.238 3.464a1 1 0 0 0-.307 1.369 11.6 11.6 0 0 0 14.766 4.388",
    ),
    IconData::new(
        "package-arrow-bend-up-left",
        "navigation",
        "box|container|storage|sealed|delivery|undelivered|unopened|packed|archive|zip|module|shipping|recipient|inventory|logistics|tracking|order|product|direction|movement|horizontal|leftward|leftwards|west|diagonal|northwest|north-west|north west|shipment|move|framed|returned|back|send back|refund|exchange|reverse|revert|undo|return|parcel|return shipping|reverse logistics|restocking|return merchandise authorization|rma",
        "M12 15.343V12l8.71-5 m17 22-3-3 3-3 M21 15V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4 M22 22v-1a2 2 0 0 0-2-2h-6 M3.29 7 12 12 m7.5 4.27 9 5.15",
    ),
    IconData::new(
        "pencil-sparkles",
        "communication",
        "edit|modify|update|revise|amend|create|change|write|writer|writing|pencil|compose|draft|author|annotate|comment|note|draw|sketch|doodle|rename|customize|rubber|stationery|artist|sparkle|magic|ai|stars|glitter|shimmer|twinkle|shine|shiny|enchantment|polish|sanitize|artificial intelligence|smart|assistant|automation|generate|enhancement|tools|wizard|magician",
        "M10 3H8 m15.007 5.008 3.987 3.986 M20 15v4 M21.174 6.813a2.82 2.82 0 0 0-3.986-3.987L3.842 16.175a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z M22 17h-4 M4 5v4 M6 7H2 M9 2v2",
    ),
    IconData::new(
        "star-off",
        "navigation",
        "starred|featured|favorite|favourite|save|wishlist|bookmark|highlight|important|priority|rating|review|score|quality|award|achievement|excellence|like|off|disable|hide|restricted|turn off|block|/|cancel|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line|dislike|unlike|remove|unrate",
        "m10.344 4.688 1.181-2.393a.53.53 0 0 1 .95 0l2.31 4.679a2.12 2.12 0 0 0 1.595 1.16l5.166.756a.53.53 0 0 1 .294.904l-3.237 3.152 m17.945 17.945.43 2.505a.53.53 0 0 1-.771.56l-4.618-2.428a2.12 2.12 0 0 0-1.973 0L6.396 21.01a.53.53 0 0 1-.77-.56l.881-5.139a2.12 2.12 0 0 0-.611-1.879L2.16 9.795a.53.53 0 0 1 .294-.906l5.165-.755a8 8 0 0 0 .4-.099 m2 2 20 20",
    ),
    IconData::new(
        "ticket-x",
        "navigation",
        "entry|pass|voucher|event|concert|show|perforated|dashed|invite|invitation|x|remove|delete|cancel|clear|close|discard|dismiss|erase|abort|reject|canceled|cancelled|cancellation|cross|times|ex|×|deny|decline|refuse|disabled|failed|unavailable|error|refunded|used|void|invalidated|spoiled|denied|refused|banned|barred|forbidden|prohibited",
        "M2 9a3 3 0 0 1 0 6v2a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-2a3 3 0 0 1 0-6V7a2 2 0 0 0-2-2H4a2 2 0 0 0-2 2Z m9.5 14.5 5-5 m9.5 9.5 5 5",
    ),
    IconData::new(
        "x-line-top",
        "navigation",
        "alphabet|character|text|font|typography|x|remove|delete|cancel|clear|close|discard|dismiss|erase|abort|reject|canceled|cancelled|cancellation|cross|times|ex|×|deny|decline|refuse|disabled|failed|unavailable|error|math|multiply|multiplication|line|top|arrow|navigation|up|pointer|direction|vector|symbol|mean|median|average|x̄",
        "M18 4H6 M18 8 6 20 m6 8 12 12",
    ),
    IconData::new(
        "alarm-clock-off",
        "communication",
        "clock|time|hour|minute|second|timestamp|timer|duration|interval|frequency|schedule|deadline|pending|delayed|watch|history|morning|off|disable|hide|restricted|turn off|block|/|cancel|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line|silent|silence|disarmed|muted",
        "M6.87 6.87a8 8 0 1 0 11.26 11.26 M19.9 14.25a8 8 0 0 0-9.15-9.15 m22 6-3-3 M6.26 18.67 4 21 m2 2 20 20 M4 4 2 6",
    ),
    IconData::new(
        "book-a",
        "files",
        "reading|paperback|booklet|magazine|leaflet|pamphlet|tome|library|writing|written|writer|author|story|script|fiction|novel|information|knowledge|education|high school|university|college|academy|student|study|learning|homework|research|documentation|alphabet|character|text|font|typography|dictionary|define|definition|thesaurus|encyclopedia|encyclopaedia|language|translate|alphabetical|a-z|ordered",
        "M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H19a1 1 0 0 1 1 1v18a1 1 0 0 1-1 1H6.5a1 1 0 0 1 0-5H20 m8 13 4-7 4 7 M9.1 11h5.7",
    ),
    IconData::new(
        "database-plus",
        "files",
        "storage|memory|container|tin|pot|bytes|servers|sql|db|query|sqlite|mysql|backup|export|import|dump|restore|migration|schema|records|tables|snapshot|archive|server|attachment|artifact|log|relational|dataset|dbms|structured data|data source|data|plus|add|new|create|+|increase|increment|extra|insert|addition|added|expand",
        "M19 16v6 M21 12.536V5 M22 19h-6 M3 12a9 3 0 0 0 12.182 2.806 M3 5v14a9 3 0 0 0 10.318 2.968 M3 5A9 3 0 1 0 21 5A9 3 0 1 0 3 5Z",
    ),
    IconData::new(
        "list-x-corner",
        "navigation",
        "text|typography|typesetting|formatting|writing|lines|paragraph|x|remove|delete|cancel|clear|close|discard|dismiss|erase|abort|reject|canceled|cancelled|cancellation|cross|times|ex|×|deny|decline|refuse|disabled|failed|unavailable|error|playlist|subtract|unqueue|mark|sharp|options|bottom|to-do|checklist|item|task|entry|queue",
        "m15 16 5 5 M16 12H3 M16 5H3 m20 16-5 5 M3 19h8.5",
    ),
    IconData::new(
        "book-up-2",
        "navigation",
        "reading|paperback|booklet|magazine|leaflet|pamphlet|tome|library|writing|written|writer|author|story|script|fiction|novel|information|knowledge|education|high school|university|college|academy|student|study|learning|homework|research|documentation|direction|movement|vertical|upward|upwards|north|ascend|page up|code|coding|version control|git|repository|push|force",
        "M12 13V7 M18 2h1a1 1 0 0 1 1 1v18a1 1 0 0 1-1 1H6.5a1 1 0 0 1 0-5H20 M4 19.5v-15A2.5 2.5 0 0 1 6.5 2 m9 10 3-3 3 3 m9 5 3-3 3 3",
    ),
    IconData::new(
        "brain-off",
        "communication",
        "medical|mind|mental|intellect|cerebral|consciousness|genius|artificial intelligence|ai|think|thought|insight|intelligent|smart|deep learning|machine learning|computing|skill|skills|expertise|off|disable|hide|restricted|turn off|block|/|cancel|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line",
        "M12 18v-6 M12 5v1.344 M17.707 6.293A3 3 0 1 0 12 5a3 3 0 0 0-4.124-2.781 M17.997 5.125a4 4 0 0 1 2.526 5.77 M19.644 19.644A4 4 0 0 1 12 18a4 4 0 1 1-7.967-.517 m2 2 20 20 M20 10.536a4 4 0 0 1 1.533 5.34 M3.477 10.895a4 4 0 0 1 1.876-5.542 M6 18a4 4 0 0 1-2-7.464 M9 13a4.17 4.17 0 0 0 2.166-1.5 4 4 0 0 0 .138-.196",
    ),
    IconData::new(
        "columns-3-cog",
        "data",
        "lines|list|queue|preview|parallel|series|split|vertical|horizontal|thirds|triple|center|middle|alignment|even|sidebars|drawers|gutters|fold|reflow|typography|pagination|pages|cog|cogwheel|gear|pinion|sprocket|settings|configuration|preferences|options|customization|controls|control panel|edit|tools|columns|customize|table|grid|adjust|panel|layout",
        "M10.6 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v5.6 m14.305 19.53.923-.382 M15 3v7.6 m15.229 16.852-.924-.383 m16.852 15.228-.383-.923 m16.852 20.772-.383.924 m19.148 15.228.383-.923 m19.53 21.696-.382-.924 m20.773 16.852.922-.383 m20.773 19.148.922.383 M9 3v18 M15 18A3 3 0 1 0 21 18A3 3 0 1 0 15 18Z",
    ),
    IconData::new(
        "database-arrow-down",
        "navigation",
        "storage|memory|container|tin|pot|bytes|servers|sql|db|query|sqlite|mysql|backup|export|import|dump|restore|migration|schema|records|tables|snapshot|archive|server|attachment|artifact|log|relational|dataset|dbms|structured data|data source|data|direction|movement|vertical|downward|downwards|south|descend|page down|download|pull|downsize",
        "m16 19 3 3 3-3 M19 16v6 M21 12.536V5 M3 12a9 3 0 0 0 12.182 2.806 M3 5v14a9 3 0 0 0 10.318 2.968 M3 5A9 3 0 1 0 21 5A9 3 0 1 0 3 5Z",
    ),
    IconData::new(
        "database-arrow-up",
        "navigation",
        "storage|memory|container|tin|pot|bytes|servers|sql|db|query|sqlite|mysql|backup|export|import|dump|restore|migration|schema|records|tables|snapshot|archive|server|attachment|artifact|log|relational|dataset|dbms|structured data|data source|data|direction|movement|vertical|upward|upwards|north|ascend|page up|upload|push|upscale",
        "M19 22v-6 M21 12.536V5 m22 19-3-3-3 3 M3 12a9 3 0 0 0 11.457 2.886 M3 5v14a9 3 0 0 0 10.318 2.968 M3 5A9 3 0 1 0 21 5A9 3 0 1 0 3 5Z",
    ),
    IconData::new(
        "database-zap",
        "files",
        "storage|memory|container|tin|pot|bytes|servers|sql|db|query|sqlite|mysql|backup|export|import|dump|restore|migration|schema|records|tables|snapshot|archive|server|attachment|artifact|log|relational|dataset|dbms|structured data|data source|data|flash|camera|lightning|electricity|energy|power|quick|thunder|thunderbolt|cache busting|crash",
        "M3 5A9 3 0 1 0 21 5A9 3 0 1 0 3 5Z M3 5v14a9 3 0 0 0 12 2.84 M21 5v3 m21 12-3 5h4l-3 5 M3 12a9 3 0 0 0 11.59 2.87",
    ),
    IconData::new(
        "scan-search",
        "media",
        "qr-code|barcode|checkout|augmented reality|ar|target|surveillance|camera|lens|focus|frame|select|box|boundary|bounds|area|square|dashed|search|magnifier|scan|scanning|browsing|finding|find|lookup|query|locate|explore|discover|browse|inspect|examine|investigate|magnifying glass|zoom|inspection|visual search|loupe|preview|expand|fullscreen|gallery|image",
        "M3 7V5a2 2 0 0 1 2-2h2 M17 3h2a2 2 0 0 1 2 2v2 M21 17v2a2 2 0 0 1-2 2h-2 M7 21H5a2 2 0 0 1-2-2v-2 M9 12A3 3 0 1 0 15 12A3 3 0 1 0 9 12Z m16 16-1.9-1.9",
    ),
    IconData::new(
        "square-letter-p-off",
        "data",
        "parking lot|car park|alphabet|character|text|font|typography|uppercase|parking|phosphorus|chemistry|p-value|statistics|piano|soft|music|page|probability|math|off|disable|hide|restricted|turn off|block|/|cancel|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line|no parking",
        "M12 12h1a2 2 0 0 0 0-4H9.5a.5.5 0 0 0-.5.5V9 M15.343 21H5a2 2 0 0 1-2-2V8.657 M22 22 2 2 M3.586 3.586A2 2 0 0 1 5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-.586 1.414 M9 14.657V16",
    ),
    IconData::new(
        "badge-question-mark",
        "communication",
        "seal|emblem|rosette|insignia|sticker|stamp|label|award|achievement|certification|official|status|starburst|scalloped|shape|help|assistance|support|guide|tutorial|manual|faq|hint|query|unknown|unidentified|unspecified|uncertain|unsure|doubt|undetermined|missing|to be determined|mystery|question|question mark|?|quiz|inquiry|enquiry|ask|punctuation|symbol",
        "M3.85 8.62a4 4 0 0 1 4.78-4.77 4 4 0 0 1 6.74 0 4 4 0 0 1 4.78 4.78 4 4 0 0 1 0 6.74 4 4 0 0 1-4.77 4.78 4 4 0 0 1-6.75 0 4 4 0 0 1-4.78-4.77 4 4 0 0 1 0-6.76 M9 9.5a3 2.5 0 0 1 6 0c0 2-2 2-3 3.5 M12 17h.01",
    ),
    IconData::new(
        "book-dashed",
        "files",
        "reading|paperback|booklet|magazine|leaflet|pamphlet|tome|library|writing|written|writer|author|story|script|fiction|novel|information|knowledge|education|high school|university|college|academy|student|study|learning|homework|research|documentation|dashed|dotted|broken line|code|coding|version control|git|repository|template|draft|screenplay|unwritten|unpublished|untold",
        "M12 17h1.5 M12 22h1.5 M12 2h1.5 M17.5 22H19a1 1 0 0 0 1-1 M17.5 2H19a1 1 0 0 1 1 1v1.5 M20 14v3h-2.5 M20 8.5V10 M4 10V8.5 M4 19.5V14 M4 4.5A2.5 2.5 0 0 1 6.5 2H8 M8 22H6.5a1 1 0 0 1 0-5H8",
    ),
    IconData::new(
        "book-down",
        "navigation",
        "reading|paperback|booklet|magazine|leaflet|pamphlet|tome|library|writing|written|writer|author|story|script|fiction|novel|information|knowledge|education|high school|university|college|academy|student|study|learning|homework|research|documentation|direction|movement|vertical|downward|downwards|south|descend|page down|code|coding|version control|git|repository|pull",
        "M12 13V7 M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H19a1 1 0 0 1 1 1v18a1 1 0 0 1-1 1H6.5a1 1 0 0 1 0-5H20 m9 10 3 3 3-3",
    ),
    IconData::new(
        "book-open-text",
        "files",
        "reading|paperback|booklet|magazine|leaflet|pamphlet|tome|library|writing|written|writer|author|story|script|fiction|novel|information|knowledge|education|high school|university|college|academy|student|study|learning|homework|research|documentation|pages|screenplay|revealed|blank|plain|text|typography|typesetting|formatting|lines|paragraph|docs|wiki|knowledge base",
        "M12 5v16 M16 13h2 M16 9h2 M20.001 19A2 2 0 0 0 22 17V5a2 2 0 0 0-1.999-2L16 3.002A5 5 0 0 0 12 5a5 5 0 0 0-4-2H4a2 2 0 0 0-2 2v12a2 2 0 0 0 1.999 2H8a5 5 0 0 1 4 2 5 5 0 0 1 4-2z M6 13h2 M6 9h2",
    ),
    IconData::new(
        "book-up",
        "navigation",
        "reading|paperback|booklet|magazine|leaflet|pamphlet|tome|library|writing|written|writer|author|story|script|fiction|novel|information|knowledge|education|high school|university|college|academy|student|study|learning|homework|research|documentation|direction|movement|vertical|upward|upwards|north|ascend|page up|code|coding|version control|git|repository|push",
        "M12 13V7 M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H19a1 1 0 0 1 1 1v18a1 1 0 0 1-1 1H6.5a1 1 0 0 1 0-5H20 m9 10 3-3 3 3",
    ),
    IconData::new(
        "database-minus",
        "navigation",
        "storage|memory|container|tin|pot|bytes|servers|sql|db|query|sqlite|mysql|backup|export|import|dump|restore|migration|schema|records|tables|snapshot|archive|server|attachment|artifact|log|relational|dataset|dbms|structured data|data source|data|minus|remove|delete|cancel|erase|subtract|reduce|clear|exclude|-",
        "M21 15V5 M22 19h-6 M3 12a9 3 0 0 0 18 0 M3 5v14a9 3 0 0 0 10.318 2.968 M3 5A9 3 0 1 0 21 5A9 3 0 1 0 3 5Z",
    ),
    IconData::new(
        "grid-2x2-x",
        "navigation",
        "table|rows|columns|blocks|plot|land|geometry|measure|size|width|height|distance|surface area|square meter|acre|window|skylight|x|remove|delete|cancel|clear|close|discard|dismiss|erase|abort|reject|canceled|cancelled|cancellation|cross|times|ex|×|deny|decline|refuse|disabled|failed|unavailable|error|data",
        "M12 3v17a1 1 0 0 1-1 1H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v6a1 1 0 0 1-1 1H3 m16.5 16.5 5 5 m16.5 21.5 5-5",
    ),
    IconData::new(
        "package-x",
        "navigation",
        "box|container|storage|sealed|delivery|undelivered|unopened|packed|archive|zip|module|shipping|recipient|inventory|logistics|tracking|order|product|x|remove|delete|cancel|clear|close|discard|dismiss|erase|abort|reject|canceled|cancelled|cancellation|cross|times|ex|×|deny|decline|refuse|disabled|failed|unavailable|error",
        "M12 22V12 m16.5 14.5 5 5 m16.5 19.5 5-5 M21 10.5V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.729l7 4a2 2 0 0 0 2 .001l.13-.074 M3.29 7 12 12l8.71-5 m7.5 4.27 8.997 5.148",
    ),
    IconData::new(
        "pencil-ruler",
        "communication",
        "edit|modify|update|revise|amend|create|change|write|writer|writing|pencil|compose|draft|author|annotate|comment|note|draw|sketch|doodle|rename|customize|rubber|stationery|artist|measurements|centimeters|cm|millimeters|mm|metre|foot|feet|inches|units|size|length|width|height|dimensions|depth|breadth|extent",
        "M13 7 8.7 2.7a2.41 2.41 0 0 0-3.4 0L2.7 5.3a2.41 2.41 0 0 0 0 3.4L7 13 m8 6 2-2 m18 16 2-2 m17 11 4.3 4.3c.94.94.94 2.46 0 3.4l-2.6 2.6c-.94.94-2.46.94-3.4 0L11 17 M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z m15 5 4 4",
    ),
    IconData::new(
        "refresh-cw-off",
        "navigation",
        "synchronize|synchronise|refresh|reload|update|reconnect|retry|renew|rerun|repeat|cycle|rotate|arrows|circular|off|disable|hide|restricted|turn off|block|/|cancel|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line|no|stop|error|disconnect|ignore",
        "m21 8-2.26-2.26A9.75 9.75 0 0 0 12 3c-1 0-1.97.16-2.87.47 M8 16H3v5 M3 12c0-2.49 1-4.74 2.64-6.36 m3 16 2.26 2.26A9.75 9.75 0 0 0 12 21c2.49 0 4.74-1 6.36-2.64 M21 12c0 1-.16 1.97-.47 2.87 M21 3v5h-5 M22 22 2 2",
    ),
    IconData::new(
        "search-check",
        "communication",
        "search|magnifier|scan|scanning|browsing|finding|find|lookup|query|locate|explore|discover|browse|inspect|examine|investigate|magnifying glass|lens|zoom|inspection|visual search|loupe|enlarge|checkmark|done|completed|finished|successful|confirmed|verified|validated|approved|accepted|correct|valid|ticked|task|todo|selected|okay|ok|enabled|found",
        "m8 11 2 2 4-4 M3 11A8 8 0 1 0 19 11A8 8 0 1 0 3 11Z m21 21-4.3-4.3",
    ),
    IconData::new(
        "shrimp-off",
        "communication",
        "seafood|shellfish|crustacean|prawn|scallop|whelk|arthropod|littleneck|quahog|marine|creature|fisherman|ocean|fresh|cuisine|marine-life|off|disable|hide|restricted|turn off|block|/|cancel|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line|allergy|intolerance|diet",
        "M10 2a3.28 3.28 0 0 0 3.227 1.798l6.17-.561A1 1 0 1 1 19.614 8H13.5 M11 20c-.5.5-1.12 1-2.5 1a1 1 0 0 1 0-5H12a7 7 0 0 0 3.283-.817 M11 22c-.5-.5-1.12-1-2.5-1a6.5 6.5 0 0 1-5.63-3.25 6.44 6.44 0 0 1 5.236-9.744 M18.04 12.54A7 7 0 0 0 19 9V8 m2 2 20 20 M8 16c-2 0-4.5-4-4-6 M9.43 9.33A8.5 8.5 0 0 0 10 16",
    ),
    IconData::new(
        "book-image",
        "files",
        "reading|paperback|booklet|magazine|leaflet|pamphlet|tome|library|writing|written|writer|author|story|script|fiction|novel|information|knowledge|education|high school|university|college|academy|student|study|learning|homework|research|documentation|picture|photo|images|pictures|photos|album|collection|event|catalog|catalogue|brochure|browse|gallery",
        "m20 13.7-2.1-2.1a2 2 0 0 0-2.8 0L9.7 17 M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H19a1 1 0 0 1 1 1v18a1 1 0 0 1-1 1H6.5a1 1 0 0 1 0-5H20 M8 8A2 2 0 1 0 12 8A2 2 0 1 0 8 8Z",
    ),
    IconData::new(
        "circle-letter-p-off",
        "data",
        "alphabet|character|text|font|typography|uppercase|parking|phosphorus|chemistry|p-value|statistics|piano|soft|music|page|probability|math|off|disable|hide|restricted|turn off|block|/|cancel|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line|no parking",
        "M12 12h1a2 2 0 0 0 0-4H9.5a.5.5 0 0 0-.5.5V9 M15.652 21.31A10 10 0 0 1 2.691 8.348 M22 22 2 2 M4.929 4.929a10 10 0 0 1 16.729 4.483 10 10 0 0 1-2.588 9.658 M9 14.657V16",
    ),
    IconData::new(
        "globe-check",
        "communication",
        "world|browser|language|translate|location|country|coverage|publish|connection|global|earth|globe|internet|planet|network|www|http|https|website|checkmark|done|completed|finished|successful|confirmed|verified|validated|approved|accepted|correct|valid|ticked|task|todo|selected|okay|ok|enabled|web|available|online|status",
        "m15 6 2 2 4-4 M2 12h20A10 10 0 1 1 12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 4-10",
    ),
    IconData::new(
        "search-exclamation-point",
        "communication",
        "search|magnifier|scan|scanning|browsing|finding|find|lookup|query|locate|explore|discover|browse|inspect|examine|investigate|magnifying glass|lens|zoom|inspection|visual search|loupe|enlarge|alert|warning|danger|caution|notice|error|risk|concern|hazard|exclamation mark|exclamation point|!|critical|urgent|severity|punctuation|symbol|stop|anomaly",
        "M3 11A8 8 0 1 0 19 11A8 8 0 1 0 3 11Z m21 21-4.3-4.3 M11 7v4 M11 15h.01",
    ),
    IconData::new(
        "search-sparkles",
        "communication",
        "search|magnifier|scan|scanning|browsing|finding|find|lookup|query|locate|explore|discover|browse|inspect|examine|investigate|magnifying glass|lens|zoom|inspection|visual search|loupe|enlarge|sparkle|magic|ai|stars|glitter|shimmer|twinkle|shine|shiny|enchantment|polish|sanitize|artificial intelligence|smart|assistant|automation|generate|enhancement|semantic",
        "M14 3h2 M15 2v2 M18.419 14A8 8 0 1 1 10 3.062 M19 6v4 m21 21-4.34-4.34 M21 8h-4",
    ),
    IconData::new(
        "user-key",
        "files",
        "user|people|identity|individual|personal|person|account|contact|profile|member|client|participant|guest|customer|username|key|password|security|secure|keychain|key ring|access|credentials|unlocked|permission|authentication|authorization|passkey|secret|token|API key|encryption|protection|protected|privacy|private|public|license|ownership|login|roles|permissions",
        "M20 11v6 M20 13h2 M3 21v-2a4 4 0 0 1 4-4h6a4 4 0 0 1 2.072.578 M6 7A4 4 0 1 0 14 7A4 4 0 1 0 6 7Z M18 19A2 2 0 1 0 22 19A2 2 0 1 0 18 19Z",
    ),
    IconData::new(
        "user-round-key",
        "files",
        "user|people|identity|individual|personal|person|account|contact|profile|member|client|participant|guest|customer|username|key|password|security|secure|keychain|key ring|access|credentials|unlocked|permission|authentication|authorization|passkey|secret|token|API key|encryption|protection|protected|privacy|private|public|license|ownership|login|roles|permissions",
        "M19 11v6 M19 13h2 M2 21a8 8 0 0 1 12.868-6.349 M5 8A5 5 0 1 0 15 8A5 5 0 1 0 5 8Z M17 19A2 2 0 1 0 21 19A2 2 0 1 0 17 19Z",
    ),
    IconData::new(
        "user-round-x",
        "navigation",
        "user|people|identity|individual|personal|person|account|contact|profile|member|client|participant|guest|customer|username|x|remove|delete|cancel|clear|close|discard|dismiss|erase|abort|reject|canceled|cancelled|cancellation|cross|times|ex|×|deny|decline|refuse|disabled|failed|unavailable|error|unfollow|unsubscribe",
        "m16.5 16.5 5 5 M2 21a8 8 0 0 1 11.531-7.18 m21.5 16.5-5 5 M5 8A5 5 0 1 0 15 8A5 5 0 1 0 5 8Z",
    ),
    IconData::new(
        "user-x",
        "navigation",
        "user|people|identity|individual|personal|person|account|contact|profile|member|client|participant|guest|customer|username|x|remove|delete|cancel|clear|close|discard|dismiss|erase|abort|reject|canceled|cancelled|cancellation|cross|times|ex|×|deny|decline|refuse|disabled|failed|unavailable|error|unfollow|unsubscribe",
        "M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2 M5 7A4 4 0 1 0 13 7A4 4 0 1 0 5 7Z M17 8L22 13 M22 8L17 13",
    ),
    IconData::new(
        "app-window-x",
        "navigation",
        "application|app|window|gui|interface|modal|popup|menu bar|pane|executable|instance|integration|software|x|remove|delete|cancel|clear|close|discard|dismiss|erase|abort|reject|canceled|cancelled|cancellation|cross|times|ex|×|deny|decline|refuse|disabled|failed|unavailable|error|uninstall|crash|terminate",
        "M12.5 20H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v4.5 M14 4v4 m16.5 14.5 5 5 M18 4v4 M2 8h20 m21.5 14.5-5 5",
    ),
    IconData::new(
        "badge-x",
        "navigation",
        "seal|emblem|rosette|insignia|sticker|stamp|label|award|achievement|certification|official|status|starburst|scalloped|shape|x|remove|delete|cancel|clear|close|discard|dismiss|erase|abort|reject|canceled|cancelled|cancellation|cross|times|ex|×|deny|decline|refuse|disabled|failed|unavailable|error|lost",
        "M3.85 8.62a4 4 0 0 1 4.78-4.77 4 4 0 0 1 6.74 0 4 4 0 0 1 4.78 4.78 4 4 0 0 1 0 6.74 4 4 0 0 1-4.77 4.78 4 4 0 0 1-6.75 0 4 4 0 0 1-4.78-4.77 4 4 0 0 1 0-6.76 M15 9L9 15 M9 9L15 15",
    ),
    IconData::new(
        "calendar-off",
        "navigation",
        "day|date|month|year|timestamp|event|birthday|birthdate|minus|remove|delete|cancel|erase|subtract|reduce|clear|exclude|-|off|disable|hide|restricted|turn off|block|/|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line",
        "M16 2v3 m2 2 20 20 M21 9h-5.5 M3 9h6 M3.586 3.586A2 2 0 0 0 3 5v14a2 2 0 0 0 2 2h14a2 2 0 0 0 1.414-.586 M8.656 3H19a2 2 0 0 1 2 2v10.344",
    ),
    IconData::new(
        "globe-clock",
        "communication",
        "world|browser|language|translate|location|country|coverage|publish|connection|global|earth|globe|internet|planet|network|www|http|https|website|clock|time|hour|minute|second|timestamp|timer|duration|interval|frequency|schedule|deadline|pending|delayed|watch|history|world clock|timezone|international time|time conversion|time difference|local time",
        "M15.5 15.758A14.5 14.5 0 0 1 12.001 22 10 10 0 0 1 9.5 2.316 M17 5.5v1.7l1 .625 M2 12h7.5 M21.678 14.5a10 10 0 0 1-9.677 7.5 14.48 14.48 0 0 1-4.009-10 16 16 0 0 1 .307-3 M12 7A5 5 0 1 0 22 7A5 5 0 1 0 12 7Z",
    ),
    IconData::new(
        "package-search",
        "files",
        "box|container|storage|sealed|delivery|undelivered|unopened|packed|archive|zip|module|shipping|recipient|inventory|logistics|tracking|order|product|search|magnifier|scan|scanning|browsing|finding|find|lookup|query|locate|explore|discover|browse|inspect|examine|investigate|magnifying glass|lens|zoom|inspection|visual search|loupe|product process",
        "M12 22V12 M20.27 18.27 22 20 M21 10.498V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.729l7 4a2 2 0 0 0 2 .001l.98-.559 M3.29 7 12 12l8.71-5 m7.5 4.27 8.997 5.148 M16 16.5A2.5 2.5 0 1 0 21 16.5A2.5 2.5 0 1 0 16 16.5Z",
    ),
    IconData::new(
        "sticky-note-off",
        "files",
        "post-it|comment|annotation|reaction|memo|reminder|todo|task|idea|brainstorm|document|page|paper|sheet|stationary|office|off|disable|hide|restricted|turn off|block|/|cancel|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line|mute",
        "M15 3v5a1 1 0 0 0 1 1h5 m2 2 20 20 M3.586 3.586A2 2 0 0 0 3 5v14a2 2 0 0 0 2 2h14a2 2 0 0 0 1.414-.586 M8.656 3H15a2.4 2.4 0 0 1 1.706.706l3.588 3.588A2.4 2.4 0 0 1 21 9v6.344",
    ),
    IconData::new(
        "sticky-note-x",
        "navigation",
        "post-it|comment|annotation|reaction|memo|reminder|todo|task|idea|brainstorm|document|page|paper|sheet|stationary|office|x|remove|delete|cancel|clear|close|discard|dismiss|erase|abort|reject|canceled|cancelled|cancellation|cross|times|ex|×|deny|decline|refuse|disabled|failed|unavailable|error",
        "M15 3v5a1 1 0 0 0 1 1h5 m16 16 5 5 M21 12V9a2.4 2.4 0 0 0-.706-1.706l-3.588-3.588A2.4 2.4 0 0 0 15 3H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h7 m21 16-5 5",
    ),
    IconData::new(
        "timer-off",
        "communication",
        "clock|time|hour|minute|second|timestamp|timer|duration|interval|frequency|schedule|deadline|pending|delayed|watch|history|stopwatch|off|disable|hide|restricted|turn off|block|/|cancel|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line",
        "M10 2h4 M4.6 11a8 8 0 0 0 1.7 8.7 8 8 0 0 0 8.7 1.7 M7.4 7.4a8 8 0 0 1 10.3 1 8 8 0 0 1 .9 10.2 m2 2 20 20 M12 12v-2",
    ),
    IconData::new(
        "book-bookmark",
        "files",
        "reading|paperback|booklet|magazine|leaflet|pamphlet|tome|library|writing|written|writer|author|story|script|fiction|novel|information|knowledge|education|high school|university|college|academy|student|study|learning|homework|research|documentation|dictionary|saved|later|future|reference|index|code|coding|version control|git|repository",
        "M10 2v7.751a.25.25 0 0 0 .407.195l2.28-1.834a.5.5 0 0 1 .627 0l2.28 1.834A.25.25 0 0 0 16 9.751V2 M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H19a1 1 0 0 1 1 1v18a1 1 0 0 1-1 1H6.5a1 1 0 0 1 0-5H20",
    ),
    IconData::new(
        "book-type",
        "files",
        "reading|paperback|booklet|magazine|leaflet|pamphlet|tome|library|writing|written|writer|author|story|script|fiction|novel|information|knowledge|education|high school|university|college|academy|student|study|learning|homework|research|documentation|alphabet|character|text|font|typography|thesaurus|synonym|language|translate|fonts|collection",
        "M10 13h4 M12 6v7 M16 8V6H8v2 M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H19a1 1 0 0 1 1 1v18a1 1 0 0 1-1 1H6.5a1 1 0 0 1 0-5H20",
    ),
    IconData::new(
        "bug-off",
        "communication",
        "issue|error|defect|testing|troubleshoot|problem|report|debug|code|insect|beetle|off|disable|hide|restricted|turn off|block|/|cancel|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line|fixed|resolved|kill|exterminate|pest control",
        "M12 20v-8 M12.656 7H14a4 4 0 0 1 4 4v1.344 M14.12 3.88 16 2 M17.123 17.123A6 6 0 0 1 6 14v-3a4 4 0 0 1 1.72-3.287 m2 2 20 20 M21 5a4 4 0 0 1-3.55 3.97 M22 13h-3.344 M3 21a4 4 0 0 1 3.81-4 M3 5a4 4 0 0 0 3.55 3.97 M6 13H2 m8 2 1.88 1.88 M9.712 4.06A3 3 0 0 1 15 6v1.13",
    ),
    IconData::new(
        "circle-slash",
        "communication",
        "off|disable|hide|restricted|turn off|block|/|cancel|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line|diameter|zero|Ø|nothing|null|void|no|stop|error|incorrect|mistake|wrong|failure|divide|division|or",
        "M2 12A10 10 0 1 0 22 12A10 10 0 1 0 2 12Z M9 15L15 9",
    ),
    IconData::new(
        "clock-arrow-down",
        "navigation",
        "clock|time|hour|minute|second|timestamp|timer|duration|interval|frequency|schedule|deadline|pending|delayed|watch|history|alarm|direction|movement|vertical|downward|downwards|south|descend|page down|sort|order|arrange|reorder|ascending|descending|increasing|decreasing|rising|falling|ordering|arrangement|sequence|ranking|filter",
        "M12 6v6l2.422 1.211 m18 21-3-3 m21 18-3 3v-6 M21.83 13.849a10 10 0 1 0-8.565 8.073",
    ),
    IconData::new(
        "clock-arrow-up",
        "navigation",
        "clock|time|hour|minute|second|timestamp|timer|duration|interval|frequency|schedule|deadline|pending|delayed|watch|history|alarm|direction|movement|vertical|upward|upwards|north|ascend|page up|sort|order|arrange|reorder|ascending|descending|increasing|decreasing|rising|falling|ordering|arrangement|sequence|ranking|filter",
        "M12 6v6l2.229 1.114 M18 15v6 m21 18-3-3-3 3 M21.92 13.265a10 10 0 1 0-8.073 8.565",
    ),
    IconData::new(
        "egg-off",
        "communication",
        "bird|chicken|nest|hatch|shell|incubate|soft boiled|hard|breakfast|brunch|morning|easter|off|disable|hide|restricted|turn off|block|/|cancel|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line|egg free|vegan|hatched|bad egg",
        "m2 2 20 20 M20 14.347V14c0-6-4-12-8-12-1.078 0-2.157.436-3.157 1.19 M6.206 6.21C4.871 8.4 4 11.2 4 14a8 8 0 0 0 14.568 4.568",
    ),
    IconData::new(
        "package-pen",
        "files",
        "box|container|storage|sealed|delivery|undelivered|unopened|packed|archive|zip|module|shipping|recipient|inventory|logistics|tracking|order|product|edit|modify|update|revise|amend|create|change|write|writer|writing|pencil|compose|draft|author|annotate|comment|note|draw|sketch|doodle|rename|customize",
        "M12 14.34V12l8.71-5 M16.511 21.141a2 2 0 0 0 .854-.506l4.013-4.009a1 1 0 1 0-3.004-3.004l-4.01 4.012a2 2 0 0 0-.506.854l-.837 2.87a.5.5 0 0 0 .599.626z M21 9.114V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l5.087 2.907 M3.29 7 12 12 m7.5 4.27 9 5.15",
    ),
    IconData::new(
        "play-off",
        "media",
        "start|run|running|execute|launch|resume|preview|begin|continue|proceed|activate|trigger|initiate|music|audio|video|off|disable|hide|restricted|turn off|block|/|cancel|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line",
        "m10.215 4.56 9.79 5.71a2 2 0 0 1 .003 3.458l-.393.23 m16.042 16.042-8.034 4.686A2 2 0 0 1 5 19V5 m2 2 20 20",
    ),
    IconData::new(
        "arrow-down-up",
        "navigation",
        "direction|movement|vertical|downward|downwards|south|descend|page down|upward|upwards|north|ascend|page up|sort|order|arrange|reorder|ascending|descending|increasing|decreasing|rising|falling|ordering|arrangement|sequence|ranking|filter|bidirectional|two-way|2-way|swap|switch|network|traffic|flow|mobile data|internet|move",
        "m3 16 4 4 4-4 M7 20V4 m21 8-4-4-4 4 M17 4v16",
    ),
    IconData::new(
        "notebook-tabs",
        "files",
        "notepad|notes|stationery|sketchbook|moleskine|closure|strap|band|elastic|organizer|organiser|planner|diary|journal|writing|written|writer|reading|high school|university|college|academy|student|study|homework|research|people|family|friends|acquaintances|contacts|details|addresses|phone numbers|directory|listing|networking|alphabetical|a-z",
        "M2 6h4 M2 10h4 M2 14h4 M2 18h4 M6 2H18A2 2 0 0 1 20 4V20A2 2 0 0 1 18 22H6A2 2 0 0 1 4 20V4A2 2 0 0 1 6 2Z M15 2v20 M15 7h5 M15 12h5 M15 17h5",
    ),
    IconData::new(
        "notebook-text",
        "files",
        "notepad|notes|stationery|sketchbook|moleskine|closure|strap|band|elastic|organizer|organiser|planner|diary|journal|writing|written|writer|reading|high school|university|college|academy|student|study|homework|research|text|typography|typesetting|formatting|lines|paragraph|pages|paper|write|opened|docs|wiki|knowledge base",
        "M2 6h4 M2 10h4 M2 14h4 M2 18h4 M6 2H18A2 2 0 0 1 20 4V20A2 2 0 0 1 18 22H6A2 2 0 0 1 4 20V4A2 2 0 0 1 6 2Z M9.5 8h5 M9.5 12H16 M9.5 16H14",
    ),
    IconData::new(
        "rotate-ccw-key",
        "navigation",
        "arrow|left|counter-clockwise|restart|reload|rerun|refresh|backup|undo|replay|redo|retry|rewind|reverse|key|password|security|secure|keychain|key ring|access|credentials|unlocked|permission|authentication|authorization|passkey|secret|token|API key|encryption|protection|protected|privacy|private|public|license|ownership|change",
        "M12 7v6 M12 9h2 M3 12a9 9 0 1 0 9-9 9.74 9.74 0 0 0-6.74 2.74L3 8 M3 3v5h5 M10 15A2 2 0 1 0 14 15A2 2 0 1 0 10 15Z",
    ),
    IconData::new(
        "rotate-cw-clock",
        "navigation",
        "arrow|right|clockwise|refresh|reload|rerun|redo|clock|time|hour|minute|second|timestamp|timer|duration|interval|frequency|schedule|deadline|pending|delayed|watch|history|modify|edit|sync|renew|revision|settings|adjust|upgrade|timeline|version|time machine|backup|synchronize|circular|cycle|update",
        "M12 7v5l4 2 M16 8h5V3 m21 8-2.3-2.3A9.7 9.7 0 0 0 12 3a9 9 0 1 0 9 9",
    ),
    IconData::new(
        "user-exclamation-point",
        "files",
        "user|people|identity|individual|personal|person|account|contact|profile|member|client|participant|guest|customer|username|alert|warning|danger|caution|notice|error|risk|concern|hazard|exclamation mark|exclamation point|!|critical|urgent|severity|punctuation|symbol|flagged|suspicious|reported|violation|moderation|account issue|review",
        "M15 15H9a4 4 0 0 0-4 4v2 M18.988 13v4 M18.988 21h.01 M8 7A4 4 0 1 0 16 7A4 4 0 1 0 8 7Z",
    ),
    IconData::new(
        "user-round-clock",
        "files",
        "user|people|identity|individual|personal|person|account|contact|profile|member|client|participant|guest|customer|username|clock|time|hour|minute|second|timestamp|timer|duration|interval|frequency|schedule|deadline|pending|delayed|watch|history|log|recent|activity|session|avatar|badge|reminder|audit",
        "M17 15.5v1.7l1 .625 M2 21a8 8 0 0 1 6.898-7.924 M8.987 12.897a5 5 0 1 1 6.008-4.673 M12 17A5 5 0 1 0 22 17A5 5 0 1 0 12 17Z",
    ),
    IconData::new(
        "user-round-exclamation-point",
        "files",
        "user|people|identity|individual|personal|person|account|contact|profile|member|client|participant|guest|customer|username|alert|warning|danger|caution|notice|error|risk|concern|hazard|exclamation mark|exclamation point|!|critical|urgent|severity|punctuation|symbol|flagged|suspicious|reported|violation|moderation|account issue|review",
        "M19.99 13v4 M19.99 21H20 M4 21a8 8 0 0 1 11.99-6.934 M7 8A5 5 0 1 0 17 8A5 5 0 1 0 7 8Z",
    ),
    IconData::new(
        "user-round-star",
        "files",
        "user|people|identity|individual|personal|person|account|contact|profile|member|client|participant|guest|customer|username|starred|featured|favorite|favourite|save|wishlist|bookmark|highlight|important|priority|rating|review|score|quality|award|achievement|excellence|like|admin|avatar|moderator|verified|badge|champion",
        "M16.051 12.616a1 1 0 0 1 1.909.024l.737 1.452a1 1 0 0 0 .737.535l1.634.256a1 1 0 0 1 .588 1.806l-1.172 1.168a1 1 0 0 0-.282.866l.259 1.613a1 1 0 0 1-1.541 1.134l-1.465-.75a1 1 0 0 0-.912 0l-1.465.75a1 1 0 0 1-1.539-1.133l.258-1.613a1 1 0 0 0-.282-.867l-1.156-1.152a1 1 0 0 1 .572-1.822l1.633-.256a1 1 0 0 0 .737-.535z M2 21a8 8 0 0 1 6.778-7.905 M8.927 12.885a5 5 0 1 1 6.061-4.535",
    ),
    IconData::new(
        "alarm-clock-check",
        "communication",
        "clock|time|hour|minute|second|timestamp|timer|duration|interval|frequency|schedule|deadline|pending|delayed|watch|history|morning|checkmark|done|completed|finished|successful|confirmed|verified|validated|approved|accepted|correct|valid|ticked|task|todo|selected|okay|ok|enabled|reminder|wake-up",
        "M4 13A8 8 0 1 0 20 13A8 8 0 1 0 4 13Z M5 3 2 6 m22 6-3-3 M6.38 18.7 4 21 M17.64 18.67 20 21 m9 13 2 2 4-4",
    ),
    IconData::new(
        "app-window-mac-plus",
        "data",
        "application|app|window|gui|interface|modal|popup|menu bar|pane|executable|instance|integration|software|preferences|macos|osx|desktop|title bar|traffic lights|close button|minimize|maximize|native app|plus|add|new|create|+|increase|increment|extra|insert|addition|added|open|install|tab|expand",
        "M10 8h.01 M16 17h6 M19 14v6 M22 11V6a2 2 0 0 0-2-2H4a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h9 M6 8h.01",
    ),
    IconData::new(
        "book-text",
        "files",
        "reading|paperback|booklet|magazine|leaflet|pamphlet|tome|library|writing|written|writer|author|story|script|fiction|novel|information|knowledge|education|high school|university|college|academy|student|study|learning|homework|research|documentation|text|typography|typesetting|formatting|lines|paragraph|docs|wiki|knowledge base",
        "M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H19a1 1 0 0 1 1 1v18a1 1 0 0 1-1 1H6.5a1 1 0 0 1 0-5H20 M8 11h8 M8 7h6",
    ),
    IconData::new(
        "bookmark-x",
        "navigation",
        "save|favorite|favourite|mark|label|attachment|file|stick|pin|read|clip|marker|tag|x|remove|delete|cancel|clear|close|discard|dismiss|erase|abort|reject|canceled|cancelled|cancellation|cross|times|ex|×|deny|decline|refuse|disabled|failed|unavailable|error",
        "m14.5 7.5-5 5 M17 3a2 2 0 0 1 2 2v15a1 1 0 0 1-1.496.868l-4.512-2.578a2 2 0 0 0-1.984 0l-4.512 2.578A1 1 0 0 1 5 20V5a2 2 0 0 1 2-2z m9.5 7.5 5 5",
    ),
    IconData::new(
        "bot-x",
        "navigation",
        "robot|ai|chat|assistant|chatbot|automation|machine-learning|ai-assistant|intelligent-assistant|agent|x|remove|delete|cancel|clear|close|discard|dismiss|erase|abort|reject|canceled|cancelled|cancellation|cross|times|ex|×|deny|decline|refuse|disabled|failed|unavailable|error|disconnected|offline|integration",
        "M12 8V4H8 M15 13v1.5 m18 17 4 4 M2 14h2 M20 13.5V10a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h8 m22 17-4 4 M9 13v2",
    ),
    IconData::new(
        "captions-off",
        "data",
        "text|typography|typesetting|formatting|writing|lines|paragraph|closed captions|subtitles|subhead|transcription|transcribe|dialogue|accessibility|off|disable|hide|restricted|turn off|block|/|cancel|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line",
        "M10.5 5H19a2 2 0 0 1 2 2v8.5 M17 11h-.5 M19 19H5a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2 m2 2 20 20 M7 11h4 M7 15h2.5",
    ),
    IconData::new(
        "circle-dashed-check",
        "communication",
        "dashed|dotted|broken line|pending|dot|progress|issue|draft|code|coding|version control|checkmark|done|completed|finished|successful|confirmed|verified|validated|approved|accepted|correct|valid|ticked|task|todo|selected|okay|ok|enabled|changes|revision|reapproval|published|schedule|assignment|request|review",
        "M10.1 2.182a10 10 0 0 1 3.8 0 M13.9 21.818a10 10 0 0 1-3.8 0 m16 9-5.5 5.5L8 12 M17.609 3.721a10 10 0 0 1 2.69 2.7 M2.182 13.9a10 10 0 0 1 0-3.8 M20.279 17.609a10 10 0 0 1-2.7 2.69 M21.818 10.1a10 10 0 0 1 0 3.8 M3.721 6.391a10 10 0 0 1 2.7-2.69 M6.391 20.279a10 10 0 0 1-2.69-2.7",
    ),
    IconData::new(
        "credit-card-reader",
        "people",
        "bank|purchase|payment|cc|cashier|merchant|banking|wallet|checkout|billing|account|cardholder|debit|atm|cash machine|cash point|withdrawal|finance|financial|transaction|spending|budget|shopping|retail|store|mall|consumer|loyalty|points|cashback|contactless|chip|swipe|tap|terminal|kiosk|pos|point of sale",
        "M15 16v1 M16.963 7.734A1 1 0 0 0 15.999 7H8.003a1 1 0 0 0-.964.734L4.073 18.467A2 2 0 0 0 6 21h12a2 2 0 0 0 1.927-2.532z M2.678 8.5A2 2 0 0 1 2 7V5a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v2a2 2 0 0 1-.676 1.499 m9 21 2-14",
    ),
    IconData::new(
        "layout-grid-plus",
        "communication",
        "app|home|start|apps|menu|block|applications|collection|dashboard|overview|tiles|grid|matrix|launcher|widgets|ui|circles|shortcuts|plus|add|new|create|+|increase|increment|extra|insert|addition|added|structure|rows|columns|expand|interface|design|section|widget|tile",
        "M15 18h6 M18 15v6 M15 3H20A1 1 0 0 1 21 4V9A1 1 0 0 1 20 10H15A1 1 0 0 1 14 9V4A1 1 0 0 1 15 3Z M4 14H9A1 1 0 0 1 10 15V20A1 1 0 0 1 9 21H4A1 1 0 0 1 3 20V15A1 1 0 0 1 4 14Z M4 3H9A1 1 0 0 1 10 4V9A1 1 0 0 1 9 10H4A1 1 0 0 1 3 9V4A1 1 0 0 1 4 3Z",
    ),
    IconData::new(
        "package-check",
        "files",
        "box|container|storage|sealed|delivery|undelivered|unopened|packed|archive|zip|module|shipping|recipient|inventory|logistics|tracking|order|product|checkmark|done|completed|finished|successful|confirmed|verified|validated|approved|accepted|correct|valid|ticked|task|todo|selected|okay|ok|enabled|delivered",
        "M12 22V12 m16 17 2 2 4-4 M21 11.127V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.729l7 4a2 2 0 0 0 2 .001l1.32-.753 M3.29 7 12 12l8.71-5 m7.5 4.27 8.997 5.148",
    ),
    IconData::new(
        "receipt-pound-sterling",
        "communication",
        "bill|voucher|slip|check|counterfoil|currency|dollar|usd|$|cashier|money|cash|banknote|funds|finance|payment|balance|transaction|invoice|receipt|fee|subscription|price|cost|amount|revenue|income|expense|banking|exchange|financial|economy|pricing|prices|monetization|british|gbp|£",
        "M10 17V9.5a1 1 0 0 1 5 0 M4 3a1 1 0 0 1 1-1 1.3 1.3 0 0 1 .7.2l.933.6a1.3 1.3 0 0 0 1.4 0l.934-.6a1.3 1.3 0 0 1 1.4 0l.933.6a1.3 1.3 0 0 0 1.4 0l.933-.6a1.3 1.3 0 0 1 1.4 0l.934.6a1.3 1.3 0 0 0 1.4 0l.933-.6A1.3 1.3 0 0 1 19 2a1 1 0 0 1 1 1v18a1 1 0 0 1-1 1 1.3 1.3 0 0 1-.7-.2l-.933-.6a1.3 1.3 0 0 0-1.4 0l-.934.6a1.3 1.3 0 0 1-1.4 0l-.933-.6a1.3 1.3 0 0 0-1.4 0l-.933.6a1.3 1.3 0 0 1-1.4 0l-.934-.6a1.3 1.3 0 0 0-1.4 0l-.933.6a1.3 1.3 0 0 1-.7.2 1 1 0 0 1-1-1z M8 13h5 M8 17h7",
    ),
    IconData::new(
        "rows-2-plus-bottom",
        "data",
        "lines|list|queue|preview|panel|paragraphs|parallel|series|split|vertical|horizontal|half|center|middle|even|drawer|plus|add|new|create|+|increase|increment|extra|insert|addition|added|position|placement|bottom|bottommost|bottom edge|lower edge|lower|below|block|y|y-axis",
        "M12 22v-6 M18.464 21H19a2 2 0 0 0 2-2V5a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h.535 M21 12H3 M9 19h6",
    ),
    IconData::new(
        "rows-2-plus-top",
        "data",
        "lines|list|queue|preview|panel|paragraphs|parallel|series|split|vertical|horizontal|half|center|middle|even|drawer|plus|add|new|create|+|increase|increment|extra|insert|addition|added|position|placement|top|topmost|top edge|upper edge|upper|above|block|y|y-axis",
        "M12 2v6 M18.464 3H19a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h.535 M21 12H3 M9 5h6",
    ),
    IconData::new(
        "trending-up-down",
        "navigation",
        "diagram|graph|visualization|data|analytics|analysis|statistics|presentation|reporting|data visualisation|visualisation|analyze|kpi|metrics|insights|direction|movement|vertical|upward|upwards|north|ascend|page up|downward|downwards|south|descend|page down|arrows|estimated|indeterminate|data fluctuation|uncertain|forecast|variable|prediction|dynamic|volatile",
        "M14.828 14.828 21 21 M21 16v5h-5 m21 3-9 9-4-4-6 6 M21 8V3h-5",
    ),
    IconData::new(
        "wine-off",
        "communication",
        "alcohol|beverage|bar|drink|glass|sommelier|vineyard|winery|off|disable|hide|restricted|turn off|block|/|cancel|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line|alcohol free|abstinence|abstaining|teetotalism|allergy|intolerance",
        "M8 22h8 M7 10h3m7 0h-1.343 M12 15v7 M7.307 7.307A12.3 12.3 0 0 0 7 10a5 5 0 0 0 7.391 4.391M8.638 2.981Q8.807 2.511 9 2h6c1.5 4 2 6 2 8q-.001.613-.145 1.198 M2 2L22 22",
    ),
    IconData::new(
        "arrow-up-down",
        "navigation",
        "direction|movement|vertical|upward|upwards|north|ascend|page up|downward|downwards|south|descend|page down|sort|order|arrange|reorder|ascending|descending|increasing|decreasing|rising|falling|ordering|arrangement|sequence|ranking|filter|bidirectional|two-way|2-way|swap|switch|network|mobile data|internet|move",
        "m21 16-4 4-4-4 M17 20V4 m3 8 4-4 4 4 M7 4v16",
    ),
    IconData::new(
        "badge-percent",
        "communication",
        "seal|emblem|rosette|insignia|sticker|stamp|label|award|achievement|certification|official|status|starburst|scalloped|shape|discount|sale|offer|deal|markdown|savings|reduction|rate|interest|tax|ratio|fraction|proportion|percentage|%|marketing|reduced|price tag|sell|selling|promotion|promo",
        "M3.85 8.62a4 4 0 0 1 4.78-4.77 4 4 0 0 1 6.74 0 4 4 0 0 1 4.78 4.78 4 4 0 0 1 0 6.74 4 4 0 0 1-4.77 4.78 4 4 0 0 1-6.75 0 4 4 0 0 1-4.78-4.77 4 4 0 0 1 0-6.76 m15 9-6 6 M9 9h.01 M15 15h.01",
    ),
    IconData::new(
        "banknote-x",
        "navigation",
        "currency|money|payment|bill|cash|funds|transaction|finance|salary|x|remove|delete|cancel|clear|close|discard|dismiss|erase|abort|reject|canceled|cancelled|cancellation|cross|times|ex|×|deny|decline|refuse|disabled|failed|unavailable|error|rejected|declined|lost",
        "M13 18H4a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v5 m17 17 5 5 M18 12h.01 m22 17-5 5 M6 12h.01 M10 12A2 2 0 1 0 14 12A2 2 0 1 0 10 12Z",
    ),
    IconData::new(
        "broom-sparkles",
        "communication",
        "broomstick|brush|sweep|sweeping|floor|cleaning|housekeeping|chores|tidy|spotless|dust|debris|bristles|handle|janitor|maintenance|witch|halloween|sparkle|magic|ai|stars|glitter|shimmer|twinkle|shine|shiny|enchantment|polish|sanitize|artificial intelligence|smart|assistant|automation|generate|enhancement|pristine",
        "M11 2v2 M12 3h-2 M13.5 10.5 22 2 M14.734 13.841a2 2 0 0 0-.314-2.42L12.58 9.58a2 2 0 0 0-2.421-.314l-7.657 4.461A1 1 0 0 0 2.3 15.3l6.403 6.403a1 1 0 0 0 1.571-.204z M20 15v4 M22 17h-4 M4 4v4 m5 18 2-2 M6 6H2 m7.699 10.7 5.602 5.601",
    ),
    IconData::new(
        "bug-x",
        "navigation",
        "issue|error|defect|testing|troubleshoot|problem|report|debug|code|insect|beetle|x|remove|delete|cancel|clear|close|discard|dismiss|erase|abort|reject|canceled|cancelled|cancellation|cross|times|ex|×|deny|decline|refuse|disabled|failed|unavailable|invalid|unresolved",
        "M12 11v9a6 6 0 0 1-6-6v-3a4 4 0 0 1 4-4h4a4 4 0 0 1 4 4v1.537 M14.12 3.88 16 2 m16 21 5-5 m21 21-5-5 M21 5a4 4 0 0 1-3.55 3.97 M3 21a4 4 0 0 1 3.81-4 M3 5a4 4 0 0 0 3.55 3.97 M6 13H2 m8 2 1.88 1.88 M9 7.13V6a3 3 0 0 1 6 0v1.13",
    ),
    IconData::new(
        "circle-off",
        "communication",
        "off|disable|hide|restricted|turn off|block|/|cancel|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line|diameter|zero|Ø|nothing|null|void|no|stop|error|incorrect|mistake|wrong|failure",
        "m2 2 20 20 M8.35 2.69A10 10 0 0 1 21.3 15.65 M19.08 19.08A10 10 0 1 1 4.92 4.92",
    ),
    IconData::new(
        "database-backup",
        "navigation",
        "storage|memory|container|tin|pot|bytes|servers|sql|db|query|sqlite|mysql|backup|export|import|dump|restore|migration|schema|records|tables|snapshot|archive|server|attachment|artifact|log|relational|dataset|dbms|structured data|data source|data|time machine|rotate|arrow|left",
        "M3 5A9 3 0 1 0 21 5A9 3 0 1 0 3 5Z M3 12a9 3 0 0 0 5 2.69 M21 9.3V5 M3 5v14a9 3 0 0 0 6.47 2.88 M12 12v4h4 M13 20a5 5 0 0 0 9-3 4.5 4.5 0 0 0-4.5-4.5c-1.33 0-2.54.54-3.41 1.41L12 16",
    ),
    IconData::new(
        "fish-off",
        "communication",
        "dish|restaurant|course|meal|seafood|pet|sea|marine|off|disable|hide|restricted|turn off|block|/|cancel|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line|food|animal|allergy|intolerance|diet",
        "M18 12.47v.03m0-.5v.47m-.475 5.056A6.7 6.7 0 0 1 15 18c-3.56 0-7.56-2.53-8.5-6 .348-1.28 1.114-2.433 2.121-3.38m3.444-2.088A8.8 8.8 0 0 1 15 6c3.56 0 6.06 2.54 7 6-.309 1.14-.786 2.177-1.413 3.058 M7 10.67C7 8 5.58 5.97 2.73 5.5c-1 1.5-1 5 .23 6.5-1.24 1.5-1.24 5-.23 6.5C5.58 18.03 7 16 7 13.33m7.48-4.372A9.8 9.8 0 0 1 16 6.07m0 11.86a9.8 9.8 0 0 1-1.728-3.618 m16.01 17.93-.23 1.4A2 2 0 0 1 13.8 21H9.5a5.96 5.96 0 0 0 1.49-3.98M8.53 3h5.27a2 2 0 0 1 1.98 1.67l.23 1.4M2 2l20 20",
    ),
    IconData::new(
        "globe-lock",
        "communication",
        "world|browser|language|translate|location|country|coverage|publish|connection|global|earth|globe|internet|planet|network|www|http|https|website|lock|padlock|private|privacy|protection|password|secure|security|safety|protected|restricted|encrypted|authorization|read-only|blocked|locked|vpn|encryption",
        "M15.686 15A14.5 14.5 0 0 1 12 22a14.5 14.5 0 0 1 0-20 10 10 0 1 0 9.542 13 M2 12h8.5 M20 6V4a2 2 0 1 0-4 0v2 M15 6H21A1 1 0 0 1 22 7V10A1 1 0 0 1 21 11H15A1 1 0 0 1 14 10V7A1 1 0 0 1 15 6Z",
    ),
    IconData::new(
        "grid-2x2-check",
        "data",
        "table|rows|columns|blocks|plot|land|geometry|measure|size|width|height|distance|surface area|square meter|acre|window|skylight|checkmark|done|completed|finished|successful|confirmed|verified|validated|approved|accepted|correct|valid|ticked|task|todo|selected|okay|ok|enabled|data",
        "M12 3v17a1 1 0 0 1-1 1H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v6a1 1 0 0 1-1 1H3 m16 19 2 2 4-4",
    ),
    IconData::new(
        "message-circle-dashed-check",
        "communication",
        "comment|chat|conversation|dialog|feedback|speech bubble|dashed|dotted|broken line|draft|checkmark|done|completed|finished|successful|confirmed|verified|validated|approved|accepted|correct|valid|ticked|task|todo|selected|okay|ok|enabled|pending|provisional|verification|confirmation|status|approval|moderate|resolved",
        "M10.1 2.182a10 10 0 0 1 3.8 0 M13.9 21.818a10 10 0 0 1-3.8 0 M17.609 3.72a10 10 0 0 1 2.69 2.7 M2.182 13.9a10 10 0 0 1 0-3.8 M20.28 17.61a10 10 0 0 1-2.7 2.69 M21.818 10.1a10 10 0 0 1 0 3.8 M3.721 6.391a10 10 0 0 1 2.7-2.69 m6.163 21.117-2.906.85a1 1 0 0 1-1.236-1.169l.965-2.98 m16 9-5.5 5.5L8 12",
    ),
    IconData::new(
        "monitor-x",
        "navigation",
        "tv|computer|desktop|screen|display|external display|screen sharing|virtual machine|vm|x|remove|delete|cancel|clear|close|discard|dismiss|erase|abort|reject|canceled|cancelled|cancellation|cross|times|ex|×|deny|decline|refuse|disabled|failed|unavailable|error|disconnected|stop|suspend",
        "m14.5 12.5-5-5 m9.5 12.5 5-5 M4 3H20A2 2 0 0 1 22 5V15A2 2 0 0 1 20 17H4A2 2 0 0 1 2 15V5A2 2 0 0 1 4 3Z M12 17v4 M8 21h8",
    ),
    IconData::new(
        "star-check",
        "files",
        "starred|featured|favorite|favourite|save|wishlist|bookmark|highlight|important|priority|rating|review|score|quality|award|achievement|excellence|like|checkmark|done|completed|finished|successful|confirmed|verified|validated|approved|accepted|correct|valid|ticked|task|todo|selected|okay|ok|enabled",
        "m19.06 12.501 2.78-2.707a.53.53 0 0 0-.294-.905l-5.166-.755a2.1 2.1 0 0 1-1.595-1.16l-2.31-4.68a.53.53 0 0 0-.95.001L9.216 6.974a2.1 2.1 0 0 1-1.597 1.16l-5.165.755a.53.53 0 0 0-.294.906l3.736 3.637a2.1 2.1 0 0 1 .611 1.879l-.88 5.139a.53.53 0 0 0 .769.56l4.617-2.428.027-.014 m15 18 2 2 4-4",
    ),
    IconData::new(
        "user-pen",
        "files",
        "user|people|identity|individual|personal|person|account|contact|profile|member|client|participant|guest|customer|username|edit|modify|update|revise|amend|create|change|write|writer|writing|pencil|compose|draft|author|annotate|comment|note|draw|sketch|doodle|rename|customize",
        "M11.5 15H7a4 4 0 0 0-4 4v2 M21.378 16.626a1 1 0 0 0-3.004-3.004l-4.01 4.012a2 2 0 0 0-.506.854l-.837 2.87a.5.5 0 0 0 .62.62l2.87-.837a2 2 0 0 0 .854-.506z M6 7A4 4 0 1 0 14 7A4 4 0 1 0 6 7Z",
    ),
    IconData::new(
        "user-round-pen",
        "files",
        "user|people|identity|individual|personal|person|account|contact|profile|member|client|participant|guest|customer|username|edit|modify|update|revise|amend|create|change|write|writer|writing|pencil|compose|draft|author|annotate|comment|note|draw|sketch|doodle|rename|customize",
        "M2 21a8 8 0 0 1 10.821-7.487 M21.378 16.626a1 1 0 0 0-3.004-3.004l-4.01 4.012a2 2 0 0 0-.506.854l-.837 2.87a.5.5 0 0 0 .62.62l2.87-.837a2 2 0 0 0 .854-.506z M5 8A5 5 0 1 0 15 8A5 5 0 1 0 5 8Z",
    ),
    IconData::new(
        "user-round-search",
        "files",
        "user|people|identity|individual|personal|person|account|contact|profile|member|client|participant|guest|customer|username|search|magnifier|scan|scanning|browsing|finding|find|lookup|query|locate|explore|discover|browse|inspect|examine|investigate|magnifying glass|lens|zoom|inspection|visual search|loupe",
        "M5 8A5 5 0 1 0 15 8A5 5 0 1 0 5 8Z M2 21a8 8 0 0 1 10.434-7.62 M15 18A3 3 0 1 0 21 18A3 3 0 1 0 15 18Z m22 22-1.9-1.9",
    ),
    IconData::new(
        "user-search",
        "files",
        "user|people|identity|individual|personal|person|account|contact|profile|member|client|participant|guest|customer|username|search|magnifier|scan|scanning|browsing|finding|find|lookup|query|locate|explore|discover|browse|inspect|examine|investigate|magnifying glass|lens|zoom|inspection|visual search|loupe",
        "M6 7A4 4 0 1 0 14 7A4 4 0 1 0 6 7Z M10.3 15H7a4 4 0 0 0-4 4v2 M14 17A3 3 0 1 0 20 17A3 3 0 1 0 14 17Z m21 21-1.9-1.9",
    ),
    IconData::new(
        "app-window-mac-minus",
        "navigation",
        "application|app|window|gui|interface|modal|popup|menu bar|pane|executable|instance|integration|software|preferences|macos|osx|desktop|title bar|traffic lights|close button|minimize|maximize|native app|minus|remove|delete|cancel|erase|subtract|reduce|clear|exclude|-|close|uninstall|collapse",
        "M10 8h.01 M13.354 20H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v7 M16 17h6 M6 8h.01",
    ),
    IconData::new(
        "camera-off",
        "data",
        "photography|lens|focus|capture|shot|visual|image|device|equipment|photo|webcam|video|off|disable|hide|restricted|turn off|block|/|cancel|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line",
        "M14.564 14.558a3 3 0 1 1-4.122-4.121 m2 2 20 20 M20 20H4a2 2 0 0 1-2-2V9a2 2 0 0 1 2-2h1.997a2 2 0 0 0 .819-.175 M9.695 4.024A2 2 0 0 1 10.004 4h3.993a2 2 0 0 1 1.76 1.05l.486.9A2 2 0 0 0 18.003 7H20a2 2 0 0 1 2 2v7.344",
    ),
    IconData::new(
        "circle-chevrons-left",
        "navigation",
        "direction|movement|horizontal|leftward|leftwards|west|navigation|initial|beginning|home|first page|earliest|preceding|back|backward|backwards|prior|previous|rewind|first|start|music|caret|button|pagination|skip|skip-back|seek-back|media-controls|player|playlist|track|chapter|jump|timeline|controls",
        "m10 9-3 3 3 3 m16 9-3 3 3 3 M2 12A10 10 0 1 0 22 12A10 10 0 1 0 2 12Z",
    ),
    IconData::new(
        "clock-check",
        "communication",
        "clock|time|hour|minute|second|timestamp|timer|duration|interval|frequency|schedule|deadline|pending|delayed|watch|history|alarm|checkmark|done|completed|finished|successful|confirmed|verified|validated|approved|accepted|correct|valid|ticked|task|todo|selected|okay|ok|enabled",
        "M21.95 13a10 10 0 1 0-8.685 8.92 M12 6v6l4 2 m16 19 2 2 4-4",
    ),
    IconData::new(
        "columns-4",
        "data",
        "lines|list|queue|preview|parallel|series|split|vertical|horizontal|thirds|triple|center|middle|alignment|even|sidebars|drawers|gutters|fold|reflow|typography|pagination|pages|prison|jail|bars|sentence|police|cops|cell|crime|criminal|justice|law|enforcement|grill",
        "M5 3H19A2 2 0 0 1 21 5V19A2 2 0 0 1 19 21H5A2 2 0 0 1 3 19V5A2 2 0 0 1 5 3Z M7.5 3v18 M12 3v18 M16.5 3v18",
    ),
    IconData::new(
        "flag-off",
        "communication",
        "report|marker|notification|warning|milestone|goal|notice|signal|attention|banner|off|disable|hide|restricted|turn off|block|/|cancel|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line|unflag|unmark",
        "M16 16c-3 0-5-2-8-2a6 6 0 0 0-4 1.528 m2 2 20 20 M4 22V4 M7.656 2H8c3 0 5 2 7.333 2q2 0 3.067-.8A1 1 0 0 1 20 4v10.347",
    ),
    IconData::new(
        "monitor-off",
        "media",
        "tv|computer|desktop|screen|display|external display|screen sharing|virtual machine|vm|off|disable|hide|restricted|turn off|block|/|cancel|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line|offline|disconnected|power",
        "M12 17v4 M17 17H4a2 2 0 0 1-2-2V5a2 2 0 0 1 1.184-1.826 m2 2 20 20 M8 21h8 M8.656 3H20a2 2 0 0 1 2 2v10a2 2 0 0 1-.293 1.042",
    ),
    IconData::new(
        "power-off",
        "communication",
        "on|off|device|switch|toggle|binary|boolean|reboot|restart|button|keyboard|troubleshoot|quit|disable|hide|restricted|turn off|block|/|cancel|cancelled|disabled|inactive|unavailable|deactivated|slash|blocked|ban|prohibited|forbidden|disallowed|hidden|invisible|strikethrough|crossed out|diagonal line",
        "M18.36 6.64A9 9 0 0 1 20.77 15 M6.16 6.16a9 9 0 1 0 12.68 12.68 M12 2v4 m2 2 20 20",
    ),
    IconData::new(
        "rotate-ccw-clock",
        "navigation",
        "arrow|left|counter-clockwise|restart|reload|rerun|refresh|backup|undo|replay|redo|retry|rewind|reverse|clock|time|hour|minute|second|timestamp|timer|duration|interval|frequency|schedule|deadline|pending|delayed|watch|history|timeline|version|time machine|ccw|changelog|release notes",
        "M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8 M3 3v5h5 M12 7v5l4 2",
    ),
    IconData::new(
        "square-arrow-right-enter",
        "navigation",
        "direction|movement|horizontal|rightward|rightwards|east|in|inside|inwards|input|incoming|import|insert|entry|entrance|ingress|pane|grid|resize|window|merge|resizing|left|source|place|->|sign in|log in|login|join|auth|data flow|node editor|panel|expand|unfold",
        "M3 12h10 M3 8V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-3 m9 16 4-4-4-4",
    ),
    IconData::new(
        "ticket-check",
        "files",
        "entry|pass|voucher|event|concert|show|perforated|dashed|invite|invitation|checkmark|done|completed|finished|successful|confirmed|verified|validated|approved|accepted|correct|valid|ticked|task|todo|selected|okay|ok|enabled|booked|purchased|receipt|redeemed|certified|checked|used",
        "M2 9a3 3 0 0 1 0 6v2a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-2a3 3 0 0 1 0-6V7a2 2 0 0 0-2-2H4a2 2 0 0 0-2 2Z m9 12 2 2 4-4",
    ),
];

/// Number of bundled icons (>= 297 real geometries).
pub const COUNT: usize = ICONS.len();

/// 按名字查找图标（kebab-case，区分大小写）。
///
/// 名表**不是**严格字典序（生成器按主题分批追加），因此这里用线性扫描。
/// 图标数固定为 360，单次查找的最坏代价可以忽略；若将来需要频繁查找，
/// 应先加一个编译期生成的有序索引，而不是在这里假定输入有序。
#[must_use]
pub fn get(name: &str) -> Option<&'static IconData> {
    ICONS.iter().find(|icon| icon.name == name)
}

/// 某分类下的全部图标。
pub fn in_category(category: &'static str) -> impl Iterator<Item = &'static IconData> {
    ICONS.iter().filter(move |icon| icon.category == category)
}

/// 按关键字子串搜索（ASCII 大小写不敏感，匹配 `keywords` 与 `name`）。
///
/// `no_std` 环境下不分配：查询与候选都按字节窗口比较，空查询返回全部图标。
pub fn search(query: &str) -> impl Iterator<Item = &'static IconData> + use<'_> {
    ICONS.iter().filter(move |icon| {
        contains_ignore_case(icon.name, query) || contains_ignore_case(icon.keywords, query)
    })
}

/// ASCII 大小写不敏感子串匹配；非 ASCII 按字节比较，不谎报 Unicode 折叠。
fn contains_ignore_case(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    haystack
        .as_bytes()
        .windows(needle.len())
        .any(|window| window.eq_ignore_ascii_case(needle.as_bytes()))
}

/// 渲染为一段完整的 `<svg>` 字符串。
///
/// 生成的 SVG 是 **描边图标**：`fill="none"`、`stroke="currentColor"`、
/// `stroke-width` 默认 2、`stroke-linecap="round"`、`stroke-linejoin="round"`、
/// 24×24 viewBox。`currentColor` 让颜色由外部 CSS/绘制层决定。
#[must_use]
pub fn to_svg(name: &str) -> Option<String> {
    let icon = get(name)?;
    Some(render_svg(icon.path, 2.0))
}

/// 用自定义描边宽度渲染 `<svg>`。
#[must_use]
pub fn to_svg_with_stroke(name: &str, stroke_width: f32) -> Option<String> {
    let icon = get(name)?;
    Some(render_svg(icon.path, stroke_width))
}

fn render_svg(path: &str, stroke_width: f32) -> String {
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"24\" height=\"24\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"{stroke_width}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"{path}\"/></svg>"
    )
}

/// 收集全部去重分类名到 `out`，返回写入的数量。
///
/// `no_std` 下不分配：调用方提供缓冲区。分类数远小于图标数，16 个槽位足够；
/// 缓冲区不足时只写入能容纳的部分，返回值仍是实际写入数。
pub fn collect_categories(out: &mut [&'static str]) -> usize {
    let mut count = 0usize;
    'outer: for icon in ICONS {
        for slot in &out[..count] {
            if *slot == icon.category {
                continue 'outer;
            }
        }
        if count >= out.len() {
            break;
        }
        out[count] = icon.category;
        count += 1;
    }
    // 插入排序：分类数很小，避免引入复杂逻辑。
    for i in 1..count {
        let mut j = i;
        while j > 0 && out[j - 1] > out[j] {
            out.swap(j - 1, j);
            j -= 1;
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundle_contains_at_least_297_real_geometries_with_metadata() {
        const { assert!(COUNT >= 297) };
        for icon in ICONS {
            assert!(!icon.name().is_empty());
            assert!(!icon.path().is_empty());
            assert!(!icon.category().is_empty());
        }
        assert!(ICONS.iter().any(|icon| icon.name() == "airplay"));
        assert!(ICONS.iter().any(|icon| icon.name() == "armchair"));
    }

    #[test]
    fn lookup_finds_every_icon() {
        for icon in ICONS {
            assert!(get(icon.name()).is_some(), "missing {}", icon.name());
            let found = match get(icon.name()) {
                Some(found) => found,
                None => continue,
            };
            assert_eq!(found.path(), icon.path());
        }
        assert!(get("definitely-not-an-icon").is_none());
    }

    #[test]
    fn categories_are_sorted_and_unique() {
        let mut buffer = [""; 16];
        let count = collect_categories(&mut buffer);
        assert!(count > 0);
        let all = &buffer[..count];
        for pair in all.windows(2) {
            assert!(pair[0] < pair[1], "categories not sorted: {pair:?}");
        }
        for category in all {
            assert!(
                in_category(category).count() > 0,
                "empty category {category}"
            );
        }
        // 缓冲区不足时只写能容纳的部分，不越界。
        let mut small = [""; 2];
        assert_eq!(collect_categories(&mut small), 2);
    }

    #[test]
    fn search_matches_name_and_keywords_case_insensitively() {
        assert!(search("AIRPLAY").any(|icon| icon.name() == "airplay"));
        // 关键字命中。
        assert!(search("checkmark").count() > 0);
        assert!(search("").count() == COUNT);
    }

    #[test]
    fn svg_export_is_well_formed() -> Result<(), &'static str> {
        let svg = to_svg("airplay").ok_or("airplay missing")?;
        assert!(svg.starts_with("<svg "));
        assert!(svg.ends_with("</svg>"));
        assert!(svg.contains("viewBox=\"0 0 24 24\""));
        assert!(svg.contains("stroke=\"currentColor\""));
        assert!(svg.contains("stroke-width=\"2\""));
        assert!(svg.contains("<path d=\""));
        // 未知图标返回 None 而不是空 SVG。
        assert!(to_svg("nope").is_none());

        let thin = to_svg_with_stroke("airplay", 1.25).ok_or("airplay missing")?;
        assert!(thin.contains("stroke-width=\"1.25\""));
        Ok(())
    }
}
