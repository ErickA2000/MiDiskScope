use std::path::Path;

use super::*;

fn fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    std::fs::read_to_string(path).unwrap()
}

fn command(app: &App) -> &str {
    match &app.uninstall {
        Uninstall::Command(command) => command,
        other => panic!("se esperaba un comando: {other:?}"),
    }
}

#[test]
fn dpkg_keeps_installed_packages_with_sizes_in_bytes() {
    let apps = parse_dpkg(&fixture("dpkg-query.txt"));
    let names: Vec<_> = apps.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["libreoffice-core", "libc6"]);
    let office = &apps[0];
    assert_eq!(office.size, Some(118_840 * 1024));
    assert_eq!(office.version, "4:24.8.3-1");
    assert_eq!(
        office.publisher.as_deref(),
        Some("Debian LibreOffice Maintainers")
    );
    assert_eq!(office.source, Source::Apt);
    assert_eq!(command(office), "sudo apt remove libreoffice-core");
    // Con varias arquitecturas, el paquete lleva la suya.
    assert_eq!(apps[1].package, "libc6:amd64");
    assert_eq!(command(&apps[1]), "sudo apt remove libc6:amd64");
}

#[test]
fn rpm_skips_gpg_keys_and_reads_the_install_time() {
    let apps = parse_rpm(&fixture("rpm-qa.txt"));
    let names: Vec<_> = apps.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["firefox", "fprintd"]);
    assert_eq!(apps[0].size, Some(268_435_456));
    assert_eq!(apps[0].installed, Some(1_733_036_280));
    assert_eq!(apps[0].publisher.as_deref(), Some("Fedora Project"));
    assert_eq!(apps[1].publisher, None, "(none) no es un editor");
    assert_eq!(command(&apps[0]), "sudo dnf remove firefox");
}

#[test]
fn pacman_desc_has_everything_in_one_file() {
    let app = parse_pacman_desc(&fixture("pacman-desc.txt")).unwrap();
    assert_eq!(app.name, "acl");
    assert_eq!(app.version, "2.4.0-1");
    assert_eq!(app.size, Some(353_496));
    assert_eq!(app.installed, Some(1_796_222_567));
    assert_eq!(app.publisher.as_deref(), Some("Christian Hesse"));
    assert_eq!(command(&app), "sudo pacman -R acl");
    assert_eq!(parse_pacman_desc("%VERSION%\n1\n"), None, "sin nombre");
}

#[test]
fn flatpak_sizes_are_decimal_and_user_apps_say_so() {
    let apps = parse_flatpak(&fixture("flatpak-list.txt"));
    assert_eq!(apps.len(), 2, "la cabecera y las líneas rotas no cuentan");
    assert_eq!(apps[0].name, "Android Studio");
    assert_eq!(apps[0].size, Some(3_400_000_000));
    assert_eq!(
        command(&apps[0]),
        "flatpak uninstall com.google.AndroidStudio"
    );
    assert_eq!(
        command(&apps[1]),
        "flatpak uninstall --user com.valvesoftware.Steam"
    );
}

#[test]
fn snap_list_gives_the_revision_and_a_clean_publisher() {
    let snaps = parse_snap(&fixture("snap-list.txt"));
    let names: Vec<_> = snaps.iter().map(|(a, _)| a.name.as_str()).collect();
    assert_eq!(names, ["blender", "core22", "firefox"]);
    assert_eq!(snaps[0].1, "5422");
    assert_eq!(snaps[0].0.publisher.as_deref(), Some("blenderfoundation"));
    assert_eq!(snaps[2].0.publisher.as_deref(), Some("mozilla"));
    assert_eq!(command(&snaps[0].0), "sudo snap remove blender");
}

#[test]
fn human_sizes() {
    assert_eq!(parse_human_size("1.2 GB"), Some(1_200_000_000));
    assert_eq!(parse_human_size("812,0\u{a0}MB"), Some(812_000_000));
    assert_eq!(parse_human_size("4 kB"), Some(4_000));
    assert_eq!(parse_human_size("3 MiB"), Some(3 * 1024 * 1024));
    assert_eq!(parse_human_size("512 bytes"), Some(512));
    assert_eq!(parse_human_size(""), None);
    assert_eq!(parse_human_size("unknown"), None);
    assert_eq!(parse_human_size("3 parsecs"), None);
}

#[test]
fn windows_install_dates() {
    assert_eq!(parse_windows_date("19700101"), Some(0));
    assert_eq!(parse_windows_date("20240314"), Some(1_710_374_400));
    assert_eq!(parse_windows_date("20000229"), Some(951_782_400));
    assert_eq!(parse_windows_date("2024-03-14"), None);
    assert_eq!(parse_windows_date("20241301"), None);
    assert_eq!(parse_windows_date(""), None);
}

#[test]
fn quoting_only_when_needed() {
    assert_eq!(shell_quote("libc6:amd64"), "libc6:amd64");
    assert_eq!(
        shell_quote("/home/ana/Applications/My App.AppImage"),
        "'/home/ana/Applications/My App.AppImage'"
    );
    assert_eq!(shell_quote("it's"), r"'it'\''s'");
    assert_eq!(shell_quote(""), "''");
}

#[test]
fn dpkg_skips_lines_with_the_wrong_number_of_fields() {
    let few = "pkg\t1.0\t10\tMe <a@b.c>\tii \n";
    let many = "pkg\t1.0\t10\tMe <a@b.c>\tii \tpkg\textra\n";
    assert!(parse_dpkg(few).is_empty());
    assert!(parse_dpkg(many).is_empty());
    assert!(parse_dpkg("").is_empty());
    assert!(parse_dpkg("\n\n").is_empty());
}

#[test]
fn dpkg_only_counts_fully_installed_packages() {
    let text = "a\t1\t1\tM\trc \ta\nb\t1\t1\tM\tun \tb\nc\t1\t1\tM\thi \tc\nd\t1\t1\tM\tii \td\n";
    let names: Vec<_> = parse_dpkg(text).into_iter().map(|a| a.name).collect();
    assert_eq!(names, ["d"]);
}

#[test]
fn dpkg_unknown_size_and_publisher_stay_empty() {
    let apps = parse_dpkg("tool\t1\t\t<only@mail.org>\tii \t\n");
    assert_eq!(apps.len(), 1);
    assert_eq!(apps[0].size, None, "un tamaño vacío no es 0");
    assert_eq!(apps[0].publisher, None, "un correo no es un editor");
    assert_eq!(
        apps[0].package, "tool",
        "sin paquete binario se usa el nombre"
    );
    let text = "tool\t1\tabc\tM\tii \ttool\n";
    assert_eq!(parse_dpkg(text)[0].size, None, "tamaño no numérico");
}

#[test]
fn dpkg_quotes_package_names_that_a_shell_would_misread() {
    let apps = parse_dpkg("evil\t1\t1\tM\tii \tx; rm -rf ~\n");
    assert_eq!(command(&apps[0]), "sudo apt remove 'x; rm -rf ~'");
}

#[test]
fn rpm_skips_broken_lines_and_unknown_numbers_stay_empty() {
    assert!(parse_rpm("name\t1\t10\tV\n").is_empty(), "faltan campos");
    assert!(parse_rpm("\t1\t10\tV\t5\n").is_empty(), "sin nombre");
    assert!(parse_rpm("").is_empty());
    let apps = parse_rpm("pkg\t1-2\t(none)\t(none)\t\n");
    assert_eq!(apps.len(), 1);
    assert_eq!(apps[0].size, None);
    assert_eq!(apps[0].installed, None);
    assert_eq!(apps[0].publisher, None);
}

#[test]
fn pacman_desc_with_empty_or_missing_fields_still_gives_a_name() {
    let app = parse_pacman_desc("%NAME%\nacl\n\n%VERSION%\n\n%SIZE%\nabc\n").unwrap();
    assert_eq!(app.version, "");
    assert_eq!(app.size, None);
    assert_eq!(app.installed, None);
    assert_eq!(app.publisher, None);
}

#[test]
fn pacman_desc_without_a_usable_name_is_not_an_app() {
    assert_eq!(parse_pacman_desc(""), None);
    assert_eq!(parse_pacman_desc("%NAME%\n\n%VERSION%\n1\n"), None);
    assert_eq!(parse_pacman_desc("%NAME%"), None, "la clave sin valor");
}

#[test]
fn pacman_desc_quotes_odd_names() {
    let app = parse_pacman_desc("%NAME%\nmy pkg\n").unwrap();
    assert_eq!(command(&app), "sudo pacman -R 'my pkg'");
}

#[test]
fn flatpak_without_a_name_uses_the_application_id() {
    let apps = parse_flatpak("org.example.App\t\t1.0\t\tsystem\n");
    assert_eq!(apps.len(), 1);
    assert_eq!(apps[0].name, "org.example.App");
    assert_eq!(apps[0].size, None, "tamaño vacío");
}

#[test]
fn flatpak_skips_lines_without_id_or_with_extra_fields() {
    assert!(parse_flatpak("\tName\t1\t1 MB\tsystem\n").is_empty());
    assert!(parse_flatpak("a.b\tN\t1\t1 MB\tsystem\textra\n").is_empty());
    assert!(parse_flatpak("").is_empty());
}

#[test]
fn snap_without_a_header_has_no_apps() {
    assert!(parse_snap("blender 4.3.1 5422 4.3/stable blenderfoundation -\n").is_empty());
    assert!(parse_snap("").is_empty());
    assert!(parse_snap("Name Version Rev Tracking Publisher Notes\n").is_empty());
}

#[test]
fn snap_skips_short_lines_and_dash_publishers() {
    let text =
        "Name Version Rev Tracking Publisher Notes\nshort 1 2 3\ntool 1.0 7 latest/stable - -\n";
    let snaps = parse_snap(text);
    assert_eq!(snaps.len(), 1);
    assert_eq!(snaps[0].0.name, "tool");
    assert_eq!(snaps[0].0.publisher, None);
    assert_eq!(snaps[0].1, "7");
}

#[test]
fn human_size_accepts_every_unit_and_odd_spacing() {
    assert_eq!(parse_human_size("  7 B  "), Some(7));
    assert_eq!(parse_human_size("7"), Some(7));
    assert_eq!(parse_human_size("1 TB"), Some(1_000_000_000_000));
    assert_eq!(parse_human_size("1 TiB"), Some(1 << 40));
    assert_eq!(parse_human_size("2 gib"), Some(2 << 30));
    assert_eq!(parse_human_size("1KB"), Some(1_000));
    assert_eq!(parse_human_size("0 bytes"), Some(0));
}

#[test]
fn human_size_rejects_malformed_numbers() {
    assert_eq!(parse_human_size("MB"), None, "sin número");
    assert_eq!(parse_human_size("-1 MB"), None, "negativo");
    assert_eq!(parse_human_size("1.2.3 MB"), None);
    assert_eq!(parse_human_size("   "), None);
}

#[test]
fn windows_dates_reject_impossible_parts() {
    assert_eq!(parse_windows_date("20240000"), None, "mes 0");
    assert_eq!(parse_windows_date("20240100"), None, "día 0");
    assert_eq!(parse_windows_date("20240132"), None, "día 32");
    assert_eq!(parse_windows_date("19691231"), None, "antes de 1970");
    assert_eq!(parse_windows_date("2024031"), None, "corta");
    assert_eq!(parse_windows_date("202403141"), None, "larga");
    assert_eq!(parse_windows_date("2024031a"), None, "no numérica");
    assert_eq!(parse_windows_date(" 20240314 "), Some(1_710_374_400));
}

#[test]
fn days_from_civil_handles_leap_years_and_dates_before_1970() {
    assert_eq!(days_from_civil(1970, 1, 1), 0);
    assert_eq!(days_from_civil(1969, 12, 31), -1);
    assert_eq!(
        days_from_civil(2000, 3, 1) - days_from_civil(2000, 2, 29),
        1
    );
    assert_eq!(
        days_from_civil(1900, 3, 1) - days_from_civil(1900, 2, 28),
        1
    );
    assert_eq!(
        days_from_civil(2025, 1, 1) - days_from_civil(2024, 1, 1),
        366
    );
}

#[test]
fn quoting_neutralises_shell_metacharacters() {
    assert_eq!(shell_quote("a b"), "'a b'");
    assert_eq!(shell_quote("$(id)"), "'$(id)'");
    assert_eq!(shell_quote("a;b"), "'a;b'");
    assert_eq!(shell_quote("say \"hi\""), "'say \"hi\"'");
    assert_eq!(shell_quote("a\nb"), "'a\nb'");
    assert_eq!(shell_quote("''"), r"''\'''\'''");
    assert_eq!(
        shell_quote("ñandú"),
        "'ñandú'",
        "fuera de ASCII se entrecomilla"
    );
    assert_eq!(shell_quote("a+b_c-d.e:f@g/h=i,j"), "a+b_c-d.e:f@g/h=i,j");
}

#[test]
fn every_source_has_a_distinct_name_and_all_is_sorted() {
    let names: std::collections::HashSet<_> = Source::ALL.iter().map(|s| s.name()).collect();
    assert_eq!(names.len(), Source::ALL.len());
    assert!(Source::ALL.windows(2).all(|w| w[0] < w[1]));
}
