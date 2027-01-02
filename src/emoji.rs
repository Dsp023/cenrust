//! Embedded static emoji dataset with instant fuzzy search (`emoji <query>` or `:<query>`).

use crate::indexer::AppEntry;
use fuzzy_matcher::FuzzyMatcher;
use fuzzy_matcher::skim::SkimMatcherV2;

pub struct EmojiItem {
    pub glyph: &'static str,
    pub name: &'static str,
    pub keywords: &'static str,
}

pub const EMOJIS: &[EmojiItem] = &[
    // Smileys & Emotion
    EmojiItem {
        glyph: "😀",
        name: "Grinning Face",
        keywords: "smile happy grin joy",
    },
    EmojiItem {
        glyph: "😄",
        name: "Smiling Eyes",
        keywords: "happy smile laugh cheerful",
    },
    EmojiItem {
        glyph: "😁",
        name: "Beaming Face",
        keywords: "grin happy teeth",
    },
    EmojiItem {
        glyph: "😂",
        name: "Face with Tears of Joy",
        keywords: "laugh cry lol funny",
    },
    EmojiItem {
        glyph: "🤣",
        name: "Rolling on the Floor Laughing",
        keywords: "rofl lol laugh",
    },
    EmojiItem {
        glyph: "😊",
        name: "Smiling Face with Smiling Eyes",
        keywords: "blush happy warm",
    },
    EmojiItem {
        glyph: "😉",
        name: "Winking Face",
        keywords: "wink playful flirt",
    },
    EmojiItem {
        glyph: "😍",
        name: "Heart Eyes",
        keywords: "love heart crush",
    },
    EmojiItem {
        glyph: "🥰",
        name: "Smiling Face with Hearts",
        keywords: "love adore affectionate",
    },
    EmojiItem {
        glyph: "😎",
        name: "Cool Sunglasses",
        keywords: "cool sunglasses awesome",
    },
    EmojiItem {
        glyph: "🤔",
        name: "Thinking Face",
        keywords: "think hmm wonder",
    },
    EmojiItem {
        glyph: "🧐",
        name: "Face with Monocle",
        keywords: "inspect curious smart",
    },
    EmojiItem {
        glyph: "😏",
        name: "Smirking Face",
        keywords: "smirk sly",
    },
    EmojiItem {
        glyph: "🙄",
        name: "Rolling Eyes",
        keywords: "eyeroll annoyed",
    },
    EmojiItem {
        glyph: "😴",
        name: "Sleeping Face",
        keywords: "sleep zzz tired",
    },
    EmojiItem {
        glyph: "🥳",
        name: "Partying Face",
        keywords: "party celebrate birthday",
    },
    EmojiItem {
        glyph: "🤩",
        name: "Star-Struck",
        keywords: "wow star amazed",
    },
    EmojiItem {
        glyph: "😅",
        name: "Grinning with Sweat",
        keywords: "relief sweat awkward",
    },
    EmojiItem {
        glyph: "🤯",
        name: "Mind Blown",
        keywords: "mindblown shocked boom",
    },
    EmojiItem {
        glyph: "😢",
        name: "Crying Face",
        keywords: "sad cry tear",
    },
    EmojiItem {
        glyph: "😭",
        name: "Loudly Crying",
        keywords: "sob cry sad",
    },
    EmojiItem {
        glyph: "😤",
        name: "Face with Steam",
        keywords: "frustrated triumph angry",
    },
    EmojiItem {
        glyph: "😡",
        name: "Angry Face",
        keywords: "mad angry rage",
    },
    EmojiItem {
        glyph: "😱",
        name: "Screaming in Fear",
        keywords: "shocked fear omg",
    },
    EmojiItem {
        glyph: "🤗",
        name: "Hugging Face",
        keywords: "hug warm welcome",
    },
    EmojiItem {
        glyph: "🫡",
        name: "Saluting Face",
        keywords: "salute respect yes sir",
    },
    EmojiItem {
        glyph: "🫠",
        name: "Melting Face",
        keywords: "melt hot overwhelmed",
    },
    EmojiItem {
        glyph: "😬",
        name: "Grimacing Face",
        keywords: "awkward yikes",
    },
    // Gestures & People
    EmojiItem {
        glyph: "👍",
        name: "Thumbs Up",
        keywords: "yes ok approve like good",
    },
    EmojiItem {
        glyph: "👎",
        name: "Thumbs Down",
        keywords: "no dislike bad",
    },
    EmojiItem {
        glyph: "👏",
        name: "Clapping Hands",
        keywords: "applause clap bravo",
    },
    EmojiItem {
        glyph: "🙏",
        name: "Folded Hands",
        keywords: "please thanks pray gratitude",
    },
    EmojiItem {
        glyph: "🙌",
        name: "Raising Hands",
        keywords: "hooray celebrate yay",
    },
    EmojiItem {
        glyph: "🤝",
        name: "Handshake",
        keywords: "deal agree partner",
    },
    EmojiItem {
        glyph: "👋",
        name: "Waving Hand",
        keywords: "hello hi bye wave",
    },
    EmojiItem {
        glyph: "✌️",
        name: "Victory Hand",
        keywords: "peace two",
    },
    EmojiItem {
        glyph: "👌",
        name: "OK Hand",
        keywords: "ok perfect nice",
    },
    EmojiItem {
        glyph: "💪",
        name: "Flexed Biceps",
        keywords: "strong muscle power",
    },
    EmojiItem {
        glyph: "🤞",
        name: "Crossed Fingers",
        keywords: "luck hope wish",
    },
    EmojiItem {
        glyph: "👀",
        name: "Eyes",
        keywords: "look see watch",
    },
    EmojiItem {
        glyph: "🧠",
        name: "Brain",
        keywords: "smart think mind",
    },
    // Hearts & Symbols
    EmojiItem {
        glyph: "❤️",
        name: "Red Heart",
        keywords: "love heart like",
    },
    EmojiItem {
        glyph: "🧡",
        name: "Orange Heart",
        keywords: "love heart orange ferrite",
    },
    EmojiItem {
        glyph: "💛",
        name: "Yellow Heart",
        keywords: "love heart yellow",
    },
    EmojiItem {
        glyph: "💚",
        name: "Green Heart",
        keywords: "love heart green",
    },
    EmojiItem {
        glyph: "💙",
        name: "Blue Heart",
        keywords: "love heart blue",
    },
    EmojiItem {
        glyph: "💜",
        name: "Purple Heart",
        keywords: "love heart purple",
    },
    EmojiItem {
        glyph: "🖤",
        name: "Black Heart",
        keywords: "love heart black dark",
    },
    EmojiItem {
        glyph: "💔",
        name: "Broken Heart",
        keywords: "sad breakup heart",
    },
    EmojiItem {
        glyph: "✨",
        name: "Sparkles",
        keywords: "magic shine polish new clean",
    },
    EmojiItem {
        glyph: "🔥",
        name: "Fire",
        keywords: "hot lit flame awesome",
    },
    EmojiItem {
        glyph: "⚡",
        name: "High Voltage",
        keywords: "fast lightning bolt zap speed",
    },
    EmojiItem {
        glyph: "💯",
        name: "Hundred Points",
        keywords: "100 perfect score",
    },
    EmojiItem {
        glyph: "✅",
        name: "Check Mark Button",
        keywords: "done check ok yes pass",
    },
    EmojiItem {
        glyph: "❌",
        name: "Cross Mark",
        keywords: "no error fail wrong cancel",
    },
    EmojiItem {
        glyph: "⚠️",
        name: "Warning",
        keywords: "alert caution warn",
    },
    EmojiItem {
        glyph: "ℹ️",
        name: "Information",
        keywords: "info help about",
    },
    EmojiItem {
        glyph: "❓",
        name: "Question Mark",
        keywords: "question ask help",
    },
    EmojiItem {
        glyph: "⭐",
        name: "Star",
        keywords: "favorite star rating",
    },
    EmojiItem {
        glyph: "🌟",
        name: "Glowing Star",
        keywords: "shine star sparkle",
    },
    EmojiItem {
        glyph: "🎉",
        name: "Party Popper",
        keywords: "tada celebrate congrats launch",
    },
    EmojiItem {
        glyph: "🚀",
        name: "Rocket",
        keywords: "ship launch fast deploy",
    },
    EmojiItem {
        glyph: "💡",
        name: "Light Bulb",
        keywords: "idea tip smart",
    },
    EmojiItem {
        glyph: "🔒",
        name: "Locked",
        keywords: "lock security private",
    },
    EmojiItem {
        glyph: "🔓",
        name: "Unlocked",
        keywords: "unlock open security",
    },
    EmojiItem {
        glyph: "🔑",
        name: "Key",
        keywords: "password auth key",
    },
    // Tech & Work
    EmojiItem {
        glyph: "💻",
        name: "Laptop",
        keywords: "computer code dev",
    },
    EmojiItem {
        glyph: "🖥️",
        name: "Desktop Computer",
        keywords: "pc monitor screen",
    },
    EmojiItem {
        glyph: "🦀",
        name: "Crab",
        keywords: "rust ferris crab",
    },
    EmojiItem {
        glyph: "🐛",
        name: "Bug",
        keywords: "issue defect error",
    },
    EmojiItem {
        glyph: "🛠️",
        name: "Hammer and Wrench",
        keywords: "tools fix build",
    },
    EmojiItem {
        glyph: "🔧",
        name: "Wrench",
        keywords: "settings fix tool",
    },
    EmojiItem {
        glyph: "⚙️",
        name: "Gear",
        keywords: "settings config cog",
    },
    EmojiItem {
        glyph: "📦",
        name: "Package",
        keywords: "crate box bundle ship",
    },
    EmojiItem {
        glyph: "📁",
        name: "File Folder",
        keywords: "directory folder files",
    },
    EmojiItem {
        glyph: "📄",
        name: "Page Facing Up",
        keywords: "file doc document",
    },
    EmojiItem {
        glyph: "📋",
        name: "Clipboard",
        keywords: "copy paste clipboard",
    },
    EmojiItem {
        glyph: "📌",
        name: "Pushpin",
        keywords: "pin note bookmark",
    },
    EmojiItem {
        glyph: "🔗",
        name: "Link",
        keywords: "url chain hyperlink",
    },
    EmojiItem {
        glyph: "🔍",
        name: "Magnifying Glass",
        keywords: "search find lookup",
    },
    EmojiItem {
        glyph: "⏱️",
        name: "Stopwatch",
        keywords: "timer clock speed",
    },
    EmojiItem {
        glyph: "⏰",
        name: "Alarm Clock",
        keywords: "time reminder wake",
    },
    EmojiItem {
        glyph: "📅",
        name: "Calendar",
        keywords: "date schedule event",
    },
    EmojiItem {
        glyph: "📊",
        name: "Bar Chart",
        keywords: "stats metrics graph data",
    },
    EmojiItem {
        glyph: "📈",
        name: "Chart Increasing",
        keywords: "growth up profit trend",
    },
    EmojiItem {
        glyph: "📝",
        name: "Memo",
        keywords: "note write edit todo",
    },
    EmojiItem {
        glyph: "💬",
        name: "Speech Balloon",
        keywords: "chat message comment",
    },
    EmojiItem {
        glyph: "📧",
        name: "E-Mail",
        keywords: "email mail inbox",
    },
    // Nature & Weather
    EmojiItem {
        glyph: "☀️",
        name: "Sun",
        keywords: "sunny weather bright warm",
    },
    EmojiItem {
        glyph: "🌙",
        name: "Crescent Moon",
        keywords: "night dark sleep moon",
    },
    EmojiItem {
        glyph: "☁️",
        name: "Cloud",
        keywords: "weather cloudy sky",
    },
    EmojiItem {
        glyph: "🌧️",
        name: "Cloud with Rain",
        keywords: "rain weather storm",
    },
    EmojiItem {
        glyph: "❄️",
        name: "Snowflake",
        keywords: "snow cold winter ice",
    },
    EmojiItem {
        glyph: "🌈",
        name: "Rainbow",
        keywords: "color sky happy",
    },
    EmojiItem {
        glyph: "🌱",
        name: "Seedling",
        keywords: "plant grow fresh",
    },
    EmojiItem {
        glyph: "☕",
        name: "Hot Beverage",
        keywords: "coffee tea cafe drink",
    },
    EmojiItem {
        glyph: "🍵",
        name: "Teacup",
        keywords: "tea green matcha drink",
    },
    EmojiItem {
        glyph: "🍕",
        name: "Pizza",
        keywords: "food dinner slice",
    },
    EmojiItem {
        glyph: "🍔",
        name: "Hamburger",
        keywords: "food burger lunch",
    },
    EmojiItem {
        glyph: "🍺",
        name: "Beer Mug",
        keywords: "drink beer cheers",
    },
    EmojiItem {
        glyph: "🎵",
        name: "Musical Note",
        keywords: "music audio song",
    },
    EmojiItem {
        glyph: "🎧",
        name: "Headphones",
        keywords: "music podcast listen",
    },
    EmojiItem {
        glyph: "🎮",
        name: "Video Game",
        keywords: "game controller play",
    },
    EmojiItem {
        glyph: "🎯",
        name: "Bullseye",
        keywords: "target goal focus",
    },
    EmojiItem {
        glyph: "🏆",
        name: "Trophy",
        keywords: "win award champion",
    },
];

/// Matches `emoji`, `emoji <query>`, or `:<query>` prefix.
pub fn strip_emoji_prefix(trimmed: &str) -> Option<&str> {
    let lower = trimmed.to_lowercase();
    if lower == "emoji" {
        return Some("");
    }
    if lower.starts_with("emoji ") {
        return Some(trimmed[6..].trim());
    }
    if let Some(rest) = trimmed.strip_prefix(':') {
        let q = rest.trim();
        if !q.contains(' ') {
            return Some(q);
        }
    }
    None
}

pub fn search_emojis(query: &str, max_results: usize, matcher: &SkimMatcherV2) -> Vec<AppEntry> {
    let q = query.trim();
    let mut scored: Vec<(i64, &EmojiItem)> = Vec::new();

    for item in EMOJIS {
        if q.is_empty() {
            scored.push((0, item));
            continue;
        }
        let haystack = format!("{} {}", item.name, item.keywords);
        if let Some(score) = matcher.fuzzy_match(&haystack, q) {
            let bonus = if item.name.to_lowercase().contains(&q.to_lowercase()) {
                400
            } else if item.keywords.to_lowercase().contains(&q.to_lowercase()) {
                200
            } else {
                0
            };
            scored.push((score + bonus, item));
        }
    }

    scored.sort_by(|(sa, a), (sb, b)| sb.cmp(sa).then_with(|| a.name.cmp(b.name)));
    scored
        .into_iter()
        .take(max_results)
        .map(|(_, item)| AppEntry {
            id: format!("emoji:{}", item.name.to_lowercase().replace(' ', "_")),
            name: format!("{}  {}", item.glyph, item.name),
            subtitle: format!("{} · Enter to copy", item.keywords),
            launch_target: item.glyph.to_string(),
            entry_type: "emoji".to_string(),
            icon_png: None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_emoji_prefix_recognizes_commands() {
        assert_eq!(strip_emoji_prefix("emoji"), Some(""));
        assert_eq!(strip_emoji_prefix("emoji fire"), Some("fire"));
        assert_eq!(strip_emoji_prefix(":rocket"), Some("rocket"));
        assert_eq!(strip_emoji_prefix("hello world"), None);
    }

    #[test]
    fn search_emojis_finds_by_name_and_keyword() {
        let matcher = SkimMatcherV2::default();
        let results = search_emojis("rocket", 10, &matcher);
        assert!(!results.is_empty());
        assert_eq!(results[0].launch_target, "🚀");

        let rust_res = search_emojis("rust", 10, &matcher);
        assert!(!rust_res.is_empty());
        assert_eq!(rust_res[0].launch_target, "🦀");
    }
}
