//! Third-party driver packages: reading `pnputil /enum-drivers /devices /format xml`,
//! what a backup says about each one, and the command that installs it again.

use serde::{Deserialize, Serialize};

/// A driver package in Windows' driver store.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Driver {
    /// The name Windows gave it here, `oem3.inf`.
    pub published: String,
    /// The name its maker gave it.
    pub inf: String,
    pub maker: String,
    pub class: String,
    /// As pnputil writes it: `MM/DD/YYYY 1.2.3.4`.
    pub version: String,
    /// A device is using it, plugged in now or not.
    pub used: bool,
}

impl Driver {
    pub fn network(&self) -> bool {
        self.class.eq_ignore_ascii_case("Net")
    }

    /// Ticked for a backup at first. Graphics, printer and firmware drivers are better fetched fresh.
    pub fn suggested(&self) -> bool {
        self.used && !["Display", "Printer", "Firmware"].iter().any(|c| self.class.eq_ignore_ascii_case(c))
    }
}

/// A driver as a backup file lists it.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    /// Its `.7z` inside the backup's drivers folder. An older backup names a folder here.
    pub folder: String,
    pub inf: String,
    pub maker: String,
    pub class: String,
    pub version: String,
    pub files: Vec<File>,
}

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct File {
    /// Inside the driver's folder.
    pub path: String,
    pub sha256: String,
}

/// A file or folder name with nothing that could lead elsewhere.
pub fn plain(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.ends_with(['.', ' ']) && !name.chars().any(|c| c.is_control() || r#"\/:*?"<>|"#.contains(c))
}

impl Saved {
    /// Whether it is kept as a `.7z`.
    pub fn packed(&self) -> bool {
        self.folder.to_ascii_lowercase().ends_with(".7z")
    }

    /// Whether every name in it stays inside the drivers folder.
    pub fn safe(&self) -> bool {
        let inf = self.inf.to_ascii_lowercase();
        plain(&self.folder)
            && plain(&self.inf)
            && inf.ends_with(".inf")
            && !self.files.is_empty()
            && self.files.iter().all(|f| f.path.split(['/', '\\']).all(plain))
            && self.files.iter().any(|f| f.path.eq_ignore_ascii_case(&self.inf))
    }

    /// Whether this PC already has this driver, as new or newer.
    pub fn here(&self, installed: &[Driver]) -> bool {
        let wanted = order(&self.version);
        installed.iter().any(|d| d.inf.eq_ignore_ascii_case(&self.inf) && order(&d.version) >= wanted)
    }
}

/// How hard a backed-up driver is compressed.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// Packed as it is: quickest, and as large as the driver.
    Off,
    #[default]
    Normal,
    /// Somewhat smaller than `Normal`, and several times slower.
    Smallest,
}

impl Level {
    pub fn next(self) -> Level {
        match self {
            Level::Off => Level::Normal,
            Level::Normal => Level::Smallest,
            Level::Smallest => Level::Off,
        }
    }

    /// What `tar.exe` is told.
    pub fn options(self) -> &'static str {
        match self {
            Level::Off => "7zip:compression=store",
            Level::Normal => "7zip:compression-level=1",
            Level::Smallest => "7zip:compression-level=6",
        }
    }
}

/// What a driver's `.7z` is called, without the ending: `Net - Maker - netcard 1.2.3`.
/// Letters Windows or a command line could trip on are left out.
pub fn archive_name(driver: &Driver) -> String {
    let clean = |text: &str| {
        let kept: String = text.chars().map(|c| if c.is_ascii_alphanumeric() || " .-_()&+,".contains(c) { c } else { ' ' }).take(50).collect();
        kept.split_whitespace().collect::<Vec<_>>().join(" ").trim_matches(['.', ' ', '-', ',']).to_string()
    };
    let inf = driver.inf.rsplit_once('.').map_or(driver.inf.as_str(), |(stem, _)| stem);
    let number = driver.version.split_whitespace().last().unwrap_or_default();
    let last = format!("{} {}", clean(inf), clean(number));
    let parts = [clean(&driver.class), clean(&driver.maker), last.trim().to_string()];
    let name = parts.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" - ");
    if name.is_empty() {
        "driver".into()
    } else {
        name
    }
}

/// Date first, then the number, which is how Windows ranks two versions of a driver.
fn order(version: &str) -> ([u32; 3], Vec<u32>) {
    let (date, number) = version.trim().split_once(' ').unwrap_or((version, ""));
    let mut parts = date.split('/').map(|p| p.parse().unwrap_or(0));
    let (month, day, year) = (parts.next().unwrap_or(0), parts.next().unwrap_or(0), parts.next().unwrap_or(0));
    ([year, month, day], number.split('.').map(|p| p.parse().unwrap_or(0)).collect())
}

fn unescape(text: &str) -> String {
    text.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

fn field(block: &str, tag: &str) -> String {
    let (open, close) = (format!("<{tag}>"), format!("</{tag}>"));
    let value = block.split_once(&open).and_then(|(_, rest)| rest.split_once(&close)).map(|(value, _)| value);
    unescape(value.unwrap_or_default().trim())
}

/// `None` when this is not the XML asked for, as from a Windows whose pnputil cannot write it.
pub fn parse(output: &str) -> Option<Vec<Driver>> {
    if !output.contains("<PnpUtil") {
        return None;
    }
    let drivers = output.split("<Driver DriverName=\"").skip(1).filter_map(|rest| {
        let (published, block) = rest.split_once('"')?;
        // A block cut short is left out.
        let (block, _) = block.split_once("</Driver>")?;
        let driver = Driver {
            published: published.to_string(),
            inf: field(block, "OriginalName"),
            maker: field(block, "ProviderName"),
            class: field(block, "ClassName"),
            version: field(block, "DriverVersion"),
            used: block.contains("<Device InstanceId="),
        };
        let oem = published.to_ascii_lowercase();
        (oem.starts_with("oem") && oem.ends_with(".inf") && plain(published) && plain(&driver.inf)).then_some(driver)
    });
    Some(drivers.collect())
}

// Single quotes: PowerShell reads nothing inside them but the quote itself.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

/// The command that installs a backed-up driver, for an administrator's PowerShell.
pub fn install_command(inf: &str) -> String {
    format!("pnputil /add-driver {} /install", quoted(inf))
}

/// The same for a `.7z`, which is unpacked into a new folder first.
pub fn unpack_command(archive: &str, inf: &str) -> String {
    format!(
        // `tar.exe` cannot open every path, so the copy it reads is named by us, beside it.
        "$d = Join-Path $env:TEMP ([guid]::NewGuid()); New-Item -ItemType Directory $d | Out-Null; Copy-Item -LiteralPath {} (Join-Path $d 'pack.7z'); Push-Location -LiteralPath $d; & \"$env:SystemRoot\\System32\\tar.exe\" -xf pack.7z; Pop-Location; pnputil /add-driver (Join-Path $d {}) /install",
        quoted(archive),
        quoted(inf)
    )
}

/// The source name of the driver updates Windows Update offers.
pub const SOURCE: &str = "drivers";
/// Windows security updates, offered by the same search and switched on separately.
pub const SECURITY: &str = "security";

/// Whether rows of this source are Windows Update's to install.
pub fn from_windows(source: &str) -> bool {
    source == SOURCE || source == SECURITY
}

#[derive(Deserialize)]
struct Offers {
    offers: Vec<Offer>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Offer {
    id: Option<String>,
    title: Option<String>,
    maker: Option<String>,
    model: Option<String>,
    class: Option<String>,
    date: Option<String>,
    size: u64,
    /// A Windows security update rather than a driver, with its article number.
    security: bool,
    kb: Option<String>,
}

/// The PowerShell that downloads and installs one offered update through Windows Update's
/// own interface. It changes no pause setting. `None` for an id that is not one.
pub fn install_script(id: &str) -> Option<String> {
    let usable = !id.is_empty() && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    usable.then(|| INSTALL.replace("{id}", id))
}

/// Exits 0 when installed, 2 when the update is no longer offered, else 1.
const INSTALL: &str = r#"$ErrorActionPreference = 'Stop'
try {
    $session = New-Object -ComObject Microsoft.Update.Session
    $searcher = $session.CreateUpdateSearcher()
    $searcher.ServerSelection = 2
    'Searching Windows Update...'
    $found = @($searcher.Search("IsInstalled=0 and IsHidden=0").Updates | Where-Object { $_.Identity.UpdateID -eq '{id}' })
    if (-not $found) { 'Windows Update no longer offers this update.'; exit 2 }
    $list = New-Object -ComObject Microsoft.Update.UpdateColl
    if (-not $found[0].EulaAccepted) { $found[0].AcceptEula() }
    [void]$list.Add($found[0])
    "Downloading $($found[0].Title)"
    $downloader = $session.CreateUpdateDownloader()
    $downloader.Updates = $list
    $result = $downloader.Download()
    if ($result.ResultCode -ne 2) { 'The download failed: 0x{0:x8}' -f $result.GetUpdateResult(0).HResult; exit 1 }
    'Installing...'
    $installer = $session.CreateUpdateInstaller()
    $installer.Updates = $list
    $result = $installer.Install()
    if ($result.ResultCode -ne 2) { 'The install failed: 0x{0:x8}' -f $result.GetUpdateResult(0).HResult; exit 1 }
    if ($result.RebootRequired) { 'Restart Windows to finish.' }
    exit 0
} catch {
    $_.Exception.Message
    exit 1
}"#;

/// What the Windows Update search wrote, as rows for Updates. Firmware is left out. `None`
/// when it is not the JSON asked for.
pub fn offers(output: &str) -> Option<Vec<crate::Package>> {
    let found: Offers = serde_json::from_str(output.trim().trim_start_matches('\u{feff}')).ok()?;
    let rows = found.offers.into_iter().filter_map(|o| {
        let text = |value: Option<String>| crate::one_line(&value.unwrap_or_default());
        let (id, title, maker, model, date) = (text(o.id), text(o.title), text(o.maker), text(o.model), text(o.date));
        let usable = !id.is_empty() && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
        if !usable || text(o.class).eq_ignore_ascii_case("Firmware") {
            return None;
        }
        if o.security {
            let kb = text(o.kb);
            let new = if kb.is_empty() { date.clone() } else { format!("KB{kb}") };
            // The size Windows Update gives is the most it could download, many times what it does.
            let about = [crate::i18n::tr("Security update"), date];
            return Some(crate::Package {
                name: title,
                id,
                version: String::new(),
                available: Some(new),
                source: SECURITY.into(),
                about: about.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · "),
            });
        }
        // There is no version field; most titles end with one.
        let version = title.split_whitespace().rev().find(|word| word.split('.').count() >= 3 && word.split('.').all(|p| p.parse::<u32>().is_ok()));
        let size = (o.size > 0).then(|| format!("{:.1} MB", o.size as f64 / 1_048_576.0));
        let new = version.map_or_else(|| date.clone(), str::to_string);
        let about = [maker, if version.is_some() { date } else { String::new() }, size.unwrap_or_default()];
        Some(crate::Package {
            name: if model.is_empty() { title } else { model },
            id,
            version: String::new(),
            available: Some(new),
            source: SOURCE.into(),
            about: about.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · "),
        })
    });
    Some(rows.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<PnpUtil Version="10.0.26200" Command="/enum-drivers /devices /format xml">
    <Driver DriverName="oem1.inf">
        <OriginalName>netcard.inf</OriginalName>
        <ProviderName>Maker &amp; Sons</ProviderName>
        <ClassName>Net</ClassName>
        <DriverVersion>09/07/2026 15.11.30.17</DriverVersion>
        <Devices>
            <Device InstanceId="PCI\VEN_1234\0">
                <DeviceDescription>Network card</DeviceDescription>
            </Device>
        </Devices>
    </Driver>
    <Driver DriverName="oem2.inf">
        <OriginalName>screen.inf</OriginalName>
        <ProviderName>Maker</ProviderName>
        <ClassName>Display</ClassName>
        <DriverVersion>01/02/2025 1.0</DriverVersion>
    </Driver>
    <Driver DriverName="oem3.inf">
        <OriginalName>..\bad.inf</OriginalName>
    </Driver>
    <Driver DriverName="oem4.inf">
        <OriginalName>cut.inf</OriginalName>
"#;

    #[test]
    fn packages_are_read_and_broken_ones_left_out() {
        let found = parse(SAMPLE).unwrap();
        assert_eq!(found.iter().map(|d| d.published.as_str()).collect::<Vec<_>>(), ["oem1.inf", "oem2.inf"]);
        assert_eq!(found[0].maker, "Maker & Sons");
        assert!(found[0].used && found[0].network() && found[0].suggested());
        assert!(!found[1].used && !found[1].suggested());
        assert_eq!(parse("Microsoft PnP Utility\nInvalid parameter."), None);
        for bad in ["<PnpUtil><Driver DriverName=\"", "<PnpUtil><Driver DriverName=\"x\"></Driver>", "<PnpUtil>"] {
            assert_eq!(parse(bad), Some(Vec::new()), "{bad}");
        }
    }

    #[test]
    fn an_archive_is_named_after_its_driver() {
        let driver = Driver {
            class: "Net".into(),
            maker: "Maker: \"A/B\" Inc.".into(),
            inf: "netcard.inf".into(),
            version: "09/07/2026 15.11.30.17".into(),
            ..Driver::default()
        };
        assert_eq!(archive_name(&driver), "Net - Maker A B Inc - netcard 15.11.30.17");
        assert!(plain(&archive_name(&driver)));
        assert_eq!(archive_name(&Driver::default()), "driver");
        assert!(Saved { folder: "a.7z".into(), ..Saved::default() }.packed() && !Saved { folder: "oem1".into(), ..Saved::default() }.packed());
        let command = unpack_command(r"E:\Bob's\a.7z", "a.inf");
        assert!(command.contains(r"-LiteralPath 'E:\Bob''s\a.7z' ") && command.ends_with("(Join-Path $d 'a.inf') /install"));
    }

    #[test]
    fn offers_from_windows_update_are_read_without_firmware() {
        let json = r#"{"offers":[
            {"id":"0a1b-2c","title":"Maker - Net - 10.50.511.2021","maker":"Maker","model":"Network card","class":"Net","date":"2026-05-11","size":1572864},
            {"id":"ff","title":"Maker - Firmware - 1.0.0","class":"Firmware"},
            {"id":"ee","title":"A screen","maker":null,"model":null,"date":"2025-01-02","size":0},
            {"id":"x y","title":"bad id"}]}"#;
        let rows = offers(json).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].name.as_str(), rows[0].available.as_deref()), ("Network card", Some("10.50.511.2021")));
        assert_eq!(rows[0].about, "Maker · 2026-05-11 · 1.5 MB");
        assert_eq!((rows[1].name.as_str(), rows[1].available.as_deref(), rows[1].about.as_str()), ("A screen", Some("2025-01-02"), ""));
        assert_eq!(offers(r#"{"offers":[]}"#), Some(Vec::new()));
        for bad in ["", "oops", "{}", r#"{"offers":1}"#] {
            assert_eq!(offers(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_saved_driver_stays_in_its_folder_and_knows_when_it_is_already_here() {
        let file = |path: &str| File { path: path.into(), sha256: String::new() };
        let saved = Saved {
            folder: "oem1".into(),
            inf: "netcard.inf".into(),
            version: "09/07/2026 15.11.30.9".into(),
            files: vec![file("netcard.inf")],
            ..Saved::default()
        };
        assert!(saved.safe());
        for bad in [
            Saved { folder: "..".into(), ..saved.clone() },
            Saved { folder: r"a\b".into(), ..saved.clone() },
            Saved { inf: r"C:\x.inf".into(), ..saved.clone() },
            Saved { inf: "x.exe".into(), ..saved.clone() },
            Saved { files: vec![file("netcard.inf"), file(r"..\x")], ..saved.clone() },
            Saved { files: Vec::new(), ..saved.clone() },
        ] {
            assert!(!bad.safe(), "{bad:?}");
        }
        let installed = parse(SAMPLE).unwrap();
        assert!(saved.here(&installed)); // 17 here is newer than 9
        assert!(!Saved { version: "10/01/2026 1.0".into(), ..saved.clone() }.here(&installed));
        assert_eq!(install_command(r"E:\Bob's\a.inf"), r"pnputil /add-driver 'E:\Bob''s\a.inf' /install");
    }
}

#[cfg(test)]
mod install {
    use super::install_script;

    #[test]
    fn only_an_update_id_reaches_the_script() {
        let script = install_script("702e6ed7-4f31-4f3b-9f49-de333467baf8").unwrap();
        assert!(script.contains("-eq '702e6ed7-4f31-4f3b-9f49-de333467baf8'") && !script.contains("{id}"));
        for bad in ["", "x'; Remove-Item C:\\", "abc def", "$(calc)"] {
            assert_eq!(install_script(bad), None, "{bad}");
        }
    }
}

#[cfg(test)]
mod security {
    use super::offers;

    #[test]
    fn a_security_update_is_named_by_its_article() {
        let json =
            r#"{"offers":[{"id":"ab-1","title":"2026-12 Cumulative Update (KB5050000)","date":"2026-12-08","size":900000000,"security":true,"kb":"5050000"}]}"#;
        let row = offers(json).unwrap().remove(0);
        assert_eq!((row.name.as_str(), row.available.as_deref()), ("2026-12 Cumulative Update (KB5050000)", Some("KB5050000")));
        assert_eq!((row.source.as_str(), row.about.as_str()), ("security", "Security update · 2026-12-08"));
    }
}
