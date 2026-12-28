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
    /// (winget id, name, what it is for), in the order shown.
    pub apps: &'static [(&'static str, &'static str, &'static str)],
}

pub const GENRES: &[Genre] = &[
    Genre {
        id: "browsers",
        title: "Browsers",
        icon: "globe",
        tags: &["browser", "web-browser"],
        apps: &[
            ("Mozilla.Firefox", "Firefox", "Open-source web browser from Mozilla"),
            ("Google.Chrome", "Google Chrome", "Web browser from Google"),
            ("Brave.Brave", "Brave", "Web browser that blocks ads and trackers"),
            ("Vivaldi.Vivaldi", "Vivaldi", "Web browser with many layout options"),
            ("Opera.Opera", "Opera", "Web browser with a built-in VPN and sidebar"),
            ("LibreWolf.LibreWolf", "LibreWolf", "Firefox-based browser tuned for privacy"),
        ],
    },
    Genre {
        id: "documents",
        title: "PDF and ebooks",
        icon: "file",
        tags: &["pdf", "pdf-reader", "pdf-editor", "ebook"],
        apps: &[
            ("SumatraPDF.SumatraPDF", "SumatraPDF", "Small, fast reader for PDF and ebooks"),
            ("Adobe.Acrobat.Reader.64-bit", "Adobe Acrobat Reader", "Adobe's free PDF reader"),
            ("TrackerSoftware.PDF-XChangeEditor", "PDF-XChange Editor", "Views, annotates and edits PDF files"),
            ("geeksoftwareGmbH.PDF24Creator", "PDF24 Creator", "Creates, merges and converts PDF files"),
            ("calibre.calibre", "calibre", "Ebook library, reader and converter"),
            ("KDE.Okular", "Okular", "Document viewer for PDF, ebooks and more"),
        ],
    },
    Genre {
        id: "office",
        title: "Office",
        icon: "output",
        tags: &["office", "spreadsheet", "word-processor"],
        apps: &[
            ("TheDocumentFoundation.LibreOffice", "LibreOffice", "Free office suite: documents, spreadsheets, slides"),
            ("ONLYOFFICE.DesktopEditors", "ONLYOFFICE", "Office suite that works well with Microsoft formats"),
            ("Apache.OpenOffice", "OpenOffice", "Free office suite, the older sibling of LibreOffice"),
        ],
    },
    Genre {
        id: "notes",
        title: "Notes",
        icon: "backups",
        tags: &["notes", "note-taking"],
        apps: &[
            ("Obsidian.Obsidian", "Obsidian", "Notes in plain Markdown files, linked together"),
            ("Notion.Notion", "Notion", "Notes, wikis and task lists in one workspace"),
            ("Joplin.Joplin", "Joplin", "Open-source notes with sync and encryption"),
            ("Logseq.Logseq", "Logseq", "Outliner for notes and journals, kept on this PC"),
            ("Notepad++.Notepad++", "Notepad++", "Text and code editor with tabs"),
        ],
    },
    Genre {
        id: "media",
        title: "Audio and video",
        icon: "play",
        tags: &["media-player", "video-player", "music-player", "audio-player"],
        apps: &[
            ("VideoLAN.VLC", "VLC media player", "Plays almost any video or audio file"),
            ("clsid2.mpc-hc", "MPC-HC", "Light, classic video player"),
            ("shinchiro.mpv", "mpv", "Minimal video player run from the keyboard"),
            ("Spotify.Spotify", "Spotify", "Music streaming"),
            ("AIMP.AIMP", "AIMP", "Music player with an equaliser"),
            ("Audacity.Audacity", "Audacity", "Records and edits audio"),
            ("OBSProject.OBSStudio", "OBS Studio", "Records the screen and streams live"),
            ("HandBrake.HandBrake", "HandBrake", "Converts and compresses video"),
        ],
    },
    Genre {
        id: "graphics",
        title: "Graphics and 3D",
        icon: "logos",
        tags: &["image-editor", "photo-editor", "image-viewer", "drawing"],
        apps: &[
            ("GIMP.GIMP.3", "GIMP", "Photo and image editor"),
            ("KDE.Krita", "Krita", "Digital painting and drawing"),
            ("Inkscape.Inkscape", "Inkscape", "Vector drawing: logos, icons, diagrams"),
            ("dotPDN.PaintDotNet", "paint.net", "Simple photo and image editor"),
            ("IrfanSkiljan.IrfanView", "IrfanView", "Fast image viewer and batch converter"),
            ("BlenderFoundation.Blender", "Blender", "3D modelling, animation and rendering"),
        ],
    },
    Genre {
        id: "capture",
        title: "Screen capture",
        icon: "selectAll",
        tags: &["screenshot", "screen-capture", "screen-recorder"],
        apps: &[
            ("ShareX.ShareX", "ShareX", "Screenshots, screen recordings and quick uploads"),
            ("Greenshot.Greenshot", "Greenshot", "Screenshots with arrows and notes"),
            ("Flameshot.Flameshot", "Flameshot", "Screenshots you can mark up at once"),
            ("NickeManarin.ScreenToGif", "ScreenToGif", "Records part of the screen as a GIF"),
        ],
    },
    Genre {
        id: "compression",
        title: "Compression",
        icon: "restore",
        tags: &["compression", "zip", "archiver"],
        apps: &[
            ("7zip.7zip", "7-Zip", "Opens and makes ZIP, 7z, RAR and other archives"),
            ("M2Team.NanaZip", "NanaZip", "7-Zip with a Windows 11 style"),
            ("Giorgiotani.Peazip", "PeaZip", "Archive manager for many formats"),
            ("RARLab.WinRAR", "WinRAR", "Makes and opens RAR and ZIP archives"),
            ("Bandisoft.Bandizip", "Bandizip", "Fast archive tool for many formats"),
        ],
    },
    Genre {
        id: "development",
        title: "Development",
        icon: "commands",
        tags: &["ide", "code-editor", "text-editor", "git"],
        apps: &[
            ("Microsoft.VisualStudioCode", "Visual Studio Code", "Code editor from Microsoft"),
            ("Git.Git", "Git", "Version control for code"),
            ("Microsoft.WindowsTerminal", "Windows Terminal", "Tabbed terminal for PowerShell, Command Prompt and WSL"),
            ("Microsoft.PowerShell", "PowerShell", "The current PowerShell, newer than the one in Windows"),
            ("Python.Python.3.13", "Python 3.13", "The Python programming language"),
            ("OpenJS.NodeJS.LTS", "Node.js LTS", "JavaScript runtime, long-term support version"),
            ("Docker.DockerDesktop", "Docker Desktop", "Runs apps in containers"),
            ("JetBrains.IntelliJIDEA.Community", "IntelliJ IDEA Community", "Java and Kotlin IDE, free edition"),
        ],
    },
    Genre {
        id: "security",
        title: "Passwords and VPN",
        icon: "shield",
        tags: &["password-manager", "vpn"],
        apps: &[
            ("Bitwarden.Bitwarden", "Bitwarden", "Open-source password manager"),
            ("KeePassXCTeam.KeePassXC", "KeePassXC", "Password manager that keeps its vault on this PC"),
            ("AgileBits.1Password", "1Password", "Password manager (subscription)"),
            ("Proton.ProtonVPN", "Proton VPN", "VPN from the makers of Proton Mail, with a free plan"),
        ],
    },
    Genre {
        id: "communication",
        title: "Communication",
        icon: "about",
        tags: &["chat", "messaging", "email", "video-conferencing"],
        apps: &[
            ("Discord.Discord", "Discord", "Voice, video and text chat for communities"),
            ("SlackTechnologies.Slack", "Slack", "Team chat for work"),
            ("Telegram.TelegramDesktop", "Telegram", "Messaging app"),
            ("OpenWhisperSystems.Signal", "Signal", "End-to-end encrypted messaging"),
            ("Zoom.Zoom", "Zoom", "Video meetings"),
            ("Microsoft.Teams", "Microsoft Teams", "Chat and meetings from Microsoft"),
            ("Mozilla.Thunderbird", "Thunderbird", "Email, calendar and contacts"),
        ],
    },
];

/// Arguments for `winget` that list what carries a tag. The tag is one of `GENRES`.
pub fn args(tag: &str) -> Vec<String> {
    ["search", "--tag", tag, "--source", "winget", "--count", "200", "--accept-source-agreements", "--disable-interactivity"].map(String::from).to_vec()
}

impl Genre {
    /// The well-known apps, listed at once, before winget is asked for the rest.
    pub fn picked(&self) -> Vec<Package> {
        self.apps
            .iter()
            .map(|&(id, name, about)| Package {
                name: name.into(),
                id: id.into(),
                version: String::new(),
                available: None,
                source: "winget".into(),
                about: about.into(),
            })
            .collect()
    }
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
