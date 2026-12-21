//! Lectura de las salidas de los gestores de paquetes. Funciones puras, probadas con fixtures.

use crate::model::{App, Source, Uninstall};

/// Formato que se pide a `dpkg-query -W -f`.
pub const DPKG_FORMAT: &str =
    "${Package}\t${Version}\t${Installed-Size}\t${Maintainer}\t${db:Status-Abbrev}\t${binary:Package}\n";

/// Formato que se pide a `rpm -qa --queryformat`.
pub const RPM_FORMAT: &str = "%{NAME}\t%{VERSION}-%{RELEASE}\t%{SIZE}\t%{VENDOR}\t%{INSTALLTIME}\n";

/// Columnas que se piden a `flatpak list --app --columns=`.
pub const FLATPAK_COLUMNS: &str = "application,name,version,size,installation";

/// `Nombre Apellido <correo>` → `Nombre Apellido`. `None` si queda vacío.
fn publisher(text: &str) -> Option<String> {
    let name = text.split('<').next().unwrap_or("").trim();
    let name = name.trim_end_matches(['*', '✓', '✪']).trim();
    (!name.is_empty() && name != "(none)" && name != "-").then(|| name.to_owned())
}

/// Entrecomilla para una shell POSIX si hace falta.
pub fn shell_quote(text: &str) -> String {
    let safe = |c: char| c.is_ascii_alphanumeric() || "-_.+:@/=,".contains(c);
    if !text.is_empty() && text.chars().all(safe) {
        text.to_owned()
    } else {
        format!("'{}'", text.replace('\'', r"'\''"))
    }
}

/// Paquetes instalados de `dpkg-query` con [`DPKG_FORMAT`]. El tamaño viene en KiB.
pub fn parse_dpkg(output: &str) -> Vec<App> {
    output
        .lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            let [name, version, size, maintainer, status, package] = fields[..] else {
                return None;
            };
            // `ii` = instalado; los que solo dejan configuración no ocupan.
            if !status.starts_with("ii") {
                return None;
            }
            let package = if package.is_empty() { name } else { package };
            Some(App {
                name: name.to_owned(),
                version: version.to_owned(),
                publisher: publisher(maintainer),
                size: size.trim().parse::<u64>().ok().map(|kib| kib * 1024),
                source: Source::Apt,
                installed: None,
                package: package.to_owned(),
                uninstall: Uninstall::Command(format!("sudo apt remove {}", shell_quote(package))),
            })
        })
        .collect()
}

/// Paquetes de `rpm -qa` con [`RPM_FORMAT`]. El tamaño viene en bytes y la fecha en segundos.
pub fn parse_rpm(output: &str) -> Vec<App> {
    output
        .lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            let [name, version, size, vendor, installed] = fields[..] else {
                return None;
            };
            // Las claves GPG importadas aparecen como paquetes, pero no lo son.
            if name.is_empty() || name == "gpg-pubkey" {
                return None;
            }
            Some(App {
                name: name.to_owned(),
                version: version.to_owned(),
                publisher: publisher(vendor),
                size: size.trim().parse().ok(),
                source: Source::Dnf,
                installed: installed.trim().parse().ok(),
                package: name.to_owned(),
                uninstall: Uninstall::Command(format!("sudo dnf remove {}", shell_quote(name))),
            })
        })
        .collect()
}

/// Un archivo `desc` de la base de datos local de pacman (`/var/lib/pacman/local/*/desc`).
pub fn parse_pacman_desc(text: &str) -> Option<App> {
    let field = |key: &str| -> Option<String> {
        // Cada campo: `%CLAVE%` y su valor en la línea siguiente.
        let mut lines = text.lines();
        lines.find(|line| line.trim() == key)?;
        let value = lines.next()?.trim();
        (!value.is_empty()).then(|| value.to_owned())
    };
    let name = field("%NAME%")?;
    Some(App {
        version: field("%VERSION%").unwrap_or_default(),
        publisher: field("%PACKAGER%").and_then(|p| publisher(&p)),
        size: field("%SIZE%").and_then(|s| s.parse().ok()),
        source: Source::Pacman,
        installed: field("%INSTALLDATE%").and_then(|s| s.parse().ok()),
        uninstall: Uninstall::Command(format!("sudo pacman -R {}", shell_quote(&name))),
        package: name.clone(),
        name,
    })
}

/// Aplicaciones de `flatpak list --app --columns=` con [`FLATPAK_COLUMNS`].
pub fn parse_flatpak(output: &str) -> Vec<App> {
    output
        .lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split('\t').map(str::trim).collect();
            let [id, name, version, size, installation] = fields[..] else {
                return None;
            };
            if id.is_empty() || id == "Application ID" {
                return None;
            }
            let user = if installation == "user" {
                "--user "
            } else {
                ""
            };
            Some(App {
                name: if name.is_empty() { id } else { name }.to_owned(),
                version: version.to_owned(),
                publisher: None,
                size: parse_human_size(size),
                source: Source::Flatpak,
                installed: None,
                package: id.to_owned(),
                uninstall: Uninstall::Command(format!(
                    "flatpak uninstall {user}{}",
                    shell_quote(id)
                )),
            })
        })
        .collect()
}

/// Snaps de `snap list`, con su revisión (el tamaño está en `<nombre>_<rev>.snap`).
pub fn parse_snap(output: &str) -> Vec<(App, String)> {
    output
        .lines()
        .skip_while(|line| !line.starts_with("Name"))
        .skip(1)
        .filter_map(|line| {
            let fields: Vec<&str> = line.split_whitespace().collect();
            let [name, version, revision, _tracking, publisher_name, ..] = fields[..] else {
                return None;
            };
            let app = App {
                name: name.to_owned(),
                version: version.to_owned(),
                publisher: publisher(publisher_name),
                size: None,
                source: Source::Snap,
                installed: None,
                package: name.to_owned(),
                uninstall: Uninstall::Command(format!("sudo snap remove {}", shell_quote(name))),
            };
            Some((app, revision.to_owned()))
        })
        .collect()
}

/// `1.2 GB`, `812.0 MB`, `4,1 kB`, `3 MiB` o `512 bytes` en bytes. Las unidades sin `i`
/// son decimales, como las escribe GLib (flatpak).
pub fn parse_human_size(text: &str) -> Option<u64> {
    let text = text.replace('\u{a0}', " ").replace(',', ".");
    let text = text.trim();
    let split = text
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(text.len());
    let (number, unit) = text.split_at(split);
    let number: f64 = number.parse().ok()?;
    let factor: f64 = match unit.trim().to_ascii_lowercase().as_str() {
        "" | "b" | "byte" | "bytes" => 1.,
        "kb" | "k" => 1e3,
        "mb" | "m" => 1e6,
        "gb" | "g" => 1e9,
        "tb" | "t" => 1e12,
        "kib" => 1024.,
        "mib" => 1024f64.powi(2),
        "gib" => 1024f64.powi(3),
        "tib" => 1024f64.powi(4),
        _ => return None,
    };
    Some((number * factor).round() as u64)
}

/// Días desde 1970-01-01 de una fecha del calendario gregoriano.
pub fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let month = i64::from(month);
    let day_of_year =
        (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// `InstallDate` del registro de Windows (`AAAAMMDD`) en segundos desde 1970.
pub fn parse_windows_date(text: &str) -> Option<i64> {
    let text = text.trim();
    if text.len() != 8 || !text.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let year: i64 = text[..4].parse().ok()?;
    let month: u32 = text[4..6].parse().ok()?;
    let day: u32 = text[6..].parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || year < 1970 {
        return None;
    }
    Some(days_from_civil(year, month, day) * 86_400)
}

#[cfg(test)]
mod tests;
