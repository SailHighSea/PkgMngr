//! Categories for browsing: a short picked list of well-known winget apps in each, and the
//! tags that find the rest. Every id was looked up with `winget show` when it was added.

use serde::Serialize;

use crate::{winget, Package, Query};

#[derive(Debug, Serialize)]
pub struct Genre {
    pub id: &'static str,
    pub title: &'static str,
    /// The name of one of the window's own icons.
    pub icon: &'static str,
    /// What manifest authors call this kind of app. They do not agree, hence several.
    #[serde(skip)]
    pub tags: &'static [&'static str],
    /// (winget id, name), in the order shown.
    pub apps: &'static [(&'static str, &'static str)],
}

pub const GENRES: &[Genre] = &[
    Genre {
        id: "browsers",
        title: "Browsers",
        icon: "globe",
        tags: &["browser", "web-browser"],
        apps: &[
            ("Mozilla.Firefox", "Firefox"),
            ("Google.Chrome", "Google Chrome"),
            ("Brave.Brave", "Brave"),
            ("Vivaldi.Vivaldi", "Vivaldi"),
            ("Opera.Opera", "Opera"),
            ("LibreWolf.LibreWolf", "LibreWolf"),
        ],
    },
    Genre {
        id: "documents",
        title: "PDF and ebooks",
        icon: "file",
        tags: &["pdf", "pdf-reader", "pdf-editor", "ebook"],
        apps: &[
            ("SumatraPDF.SumatraPDF", "SumatraPDF"),
            ("Adobe.Acrobat.Reader.64-bit", "Adobe Acrobat Reader"),
            ("TrackerSoftware.PDF-XChangeEditor", "PDF-XChange Editor"),
            ("geeksoftwareGmbH.PDF24Creator", "PDF24 Creator"),
            ("calibre.calibre", "calibre"),
            ("KDE.Okular", "Okular"),
        ],
    },
    Genre {
        id: "office",
        title: "Office",
        icon: "output",
        tags: &["office", "spreadsheet", "word-processor"],
        apps: &[("TheDocumentFoundation.LibreOffice", "LibreOffice"), ("ONLYOFFICE.DesktopEditors", "ONLYOFFICE"), ("Apache.OpenOffice", "OpenOffice")],
    },
    Genre {
        id: "notes",
        title: "Notes",
        icon: "backups",
        tags: &["notes", "note-taking"],
        apps: &[
            ("Obsidian.Obsidian", "Obsidian"),
            ("Notion.Notion", "Notion"),
            ("Joplin.Joplin", "Joplin"),
            ("Logseq.Logseq", "Logseq"),
            ("Notepad++.Notepad++", "Notepad++"),
        ],
    },
    Genre {
        id: "media",
        title: "Audio and video",
        icon: "play",
        tags: &["media-player", "video-player", "music-player", "audio-player"],
        apps: &[
            ("VideoLAN.VLC", "VLC media player"),
            ("clsid2.mpc-hc", "MPC-HC"),
            ("shinchiro.mpv", "mpv"),
            ("Spotify.Spotify", "Spotify"),
            ("AIMP.AIMP", "AIMP"),
            ("Audacity.Audacity", "Audacity"),
            ("OBSProject.OBSStudio", "OBS Studio"),
            ("HandBrake.HandBrake", "HandBrake"),
        ],
    },
    Genre {
        id: "graphics",
        title: "Graphics and 3D",
        icon: "logos",
        tags: &["image-editor", "photo-editor", "image-viewer", "drawing"],
        apps: &[
            ("GIMP.GIMP.3", "GIMP"),
            ("KDE.Krita", "Krita"),
            ("Inkscape.Inkscape", "Inkscape"),
            ("dotPDN.PaintDotNet", "paint.net"),
            ("IrfanSkiljan.IrfanView", "IrfanView"),
            ("BlenderFoundation.Blender", "Blender"),
        ],
    },
    Genre {
        id: "capture",
        title: "Screen capture",
        icon: "selectAll",
        tags: &["screenshot", "screen-capture", "screen-recorder"],
        apps: &[
            ("ShareX.ShareX", "ShareX"),
            ("Greenshot.Greenshot", "Greenshot"),
            ("Flameshot.Flameshot", "Flameshot"),
            ("NickeManarin.ScreenToGif", "ScreenToGif"),
        ],
    },
    Genre {
        id: "compression",
        title: "Compression",
        icon: "restore",
        tags: &["compression", "zip", "archiver"],
        apps: &[
            ("7zip.7zip", "7-Zip"),
            ("M2Team.NanaZip", "NanaZip"),
            ("Giorgiotani.Peazip", "PeaZip"),
            ("RARLab.WinRAR", "WinRAR"),
            ("Bandisoft.Bandizip", "Bandizip"),
        ],
    },
    Genre {
        id: "development",
        title: "Development",
        icon: "commands",
        tags: &["ide", "code-editor", "text-editor", "git"],
        apps: &[
            ("Microsoft.VisualStudioCode", "Visual Studio Code"),
            ("Git.Git", "Git"),
            ("Microsoft.WindowsTerminal", "Windows Terminal"),
            ("Microsoft.PowerShell", "PowerShell"),
            ("Python.Python.3.13", "Python 3.13"),
            ("OpenJS.NodeJS.LTS", "Node.js LTS"),
            ("Docker.DockerDesktop", "Docker Desktop"),
            ("JetBrains.IntelliJIDEA.Community", "IntelliJ IDEA Community"),
        ],
    },
    Genre {
        id: "security",
        title: "Passwords and VPN",
        icon: "shield",
        tags: &["password-manager", "vpn"],
        apps: &[
            ("Bitwarden.Bitwarden", "Bitwarden"),
            ("KeePassXCTeam.KeePassXC", "KeePassXC"),
            ("AgileBits.1Password", "1Password"),
            ("Proton.ProtonVPN", "Proton VPN"),
        ],
    },
    Genre {
        id: "communication",
        title: "Communication",
        icon: "about",
        tags: &["chat", "messaging", "email", "video-conferencing"],
        apps: &[
            ("Discord.Discord", "Discord"),
            ("SlackTechnologies.Slack", "Slack"),
            ("Telegram.TelegramDesktop", "Telegram"),
            ("OpenWhisperSystems.Signal", "Signal"),
            ("Zoom.Zoom", "Zoom"),
            ("Microsoft.Teams", "Microsoft Teams"),
            ("Mozilla.Thunderbird", "Thunderbird"),
        ],
    },
];

/// Arguments for `winget` that list what carries a tag. The tag is one of `GENRES`.
pub fn args(tag: &str) -> Vec<String> {
    ["search", "--tag", tag, "--source", "winget", "--count", "200", "--accept-source-agreements", "--disable-interactivity"].map(String::from).to_vec()
}

/// One list from what each tag found: every app once, by name.
pub fn found(outputs: &[String]) -> Vec<Package> {
    let query = Query::Search(String::new());
    let mut packages: Vec<Package> = outputs.iter().flat_map(|output| winget::parse(&query, output)).collect();
    // The last column says why winget matched; these all come from its own source.
    packages.iter_mut().for_each(|p| p.source = "winget".into());
    packages.sort_by_key(|p| p.id.to_lowercase());
    packages.dedup_by(|a, b| a.id.eq_ignore_ascii_case(&b.id));
    packages.sort_by_key(|p| p.name.to_lowercase());
    packages
}
