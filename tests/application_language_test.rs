// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::{
    base::{i18n, session_language::Environment},
    ui::{application_language::ApplicationLanguage, translation},
};
use std::path::Path;
use tr::Translator;
/// A tiny GNU MO containing one context and Russian plural formula.
fn write_mo(dir: &Path) {
    let mut strings = [
        (
            "",
            "Content-Type: text/plain; charset=UTF-8\nPlural-Forms: nplurals=3; plural=n%10==1 && n%100!=11 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2;\n",
        ),
        ("Open", "Открыть"),
        ("state\x04Open", "Открыто"),
        ("{n} file\0{n} files", "{n} файл\0{n} файла\0{n} файлов"),
    ];
    strings.sort_by_key(|p| p.0);
    let n = strings.len();
    let off = 28 + 16 * n;
    let mut tables = [Vec::new(), Vec::new()];
    let mut data = Vec::new();
    for (i, table) in tables.iter_mut().enumerate() {
        for &(a, b) in &strings {
            let v = if i == 0 { a } else { b };
            table.extend_from_slice(&(v.len() as u32).to_le_bytes());
            table.extend_from_slice(&((off + data.len()) as u32).to_le_bytes());
            data.extend_from_slice(v.as_bytes());
            data.push(0);
        }
    }
    let mut bytes = vec![];
    for x in [0x950412de, 0, n as u32, 28, (28 + 8 * n) as u32, 0, 0] {
        bytes.extend_from_slice(&x.to_le_bytes());
    }
    bytes.extend(&tables[0]);
    bytes.extend(&tables[1]);
    bytes.extend(&data);
    let path = dir.join("ru/LC_MESSAGES");
    std::fs::create_dir_all(&path).unwrap();
    std::fs::write(path.join("cutefish-toolkit.mo"), bytes).unwrap();
}
#[test]
fn live_session_uses_actual_catalog_preserves_process_env_and_refreshes_region() {
    let dir = tempfile::tempdir().unwrap();
    write_mo(dir.path());
    let config = dir.path().join("region.conf");
    let original = std::env::var_os("LANGUAGE");
    let mut language = ApplicationLanguage::new(
        &config,
        Environment::from([
            ("LANG".into(), "C.UTF-8".into()),
            ("LANGUAGE".into(), "en".into()),
        ]),
    );
    assert!(i18n::bind_domain_at(
        translation::TRANSLATION_DOMAIN,
        dir.path()
    ));
    let variables = Environment::from([
        ("LANGUAGE".into(), "missing:ru_RU.UTF-8".into()),
        ("LC_TIME".into(), "".into()),
    ]);
    assert!(language.set_language_environment(&variables));
    assert_eq!(translation::tr("Open"), "Открыть");
    assert_eq!(translation::trc("state", "Open"), "Открыто");
    assert_eq!(translation::trn("{n} file", "{n} files", 1), "1 файл");
    assert_eq!(translation::trn("{n} file", "{n} files", 2), "2 файла");
    assert_eq!(translation::trn("{n} file", "{n} files", 5), "5 файлов");
    assert_eq!(translation::trn("{n} file", "{n} files", 22), "22 файла");
    assert_eq!(translation::trn("{n} file", "{n} files", 11), "11 файлов");
    assert!(!language.refresh(Some(&variables)));
    assert_eq!(language.generation(), 1);
    std::fs::write(config, "[Region]\nregion=CA\n").unwrap();
    assert!(language.refresh(None));
    assert_eq!(language.generation(), 2);
    assert_eq!(std::env::var_os("LANGUAGE"), original);
    let mut child = std::process::Command::new("sh");
    language.configure_child(&mut child);
    assert!(child.get_envs().any(|(k,v)|k=="LANGUAGE"&&v==Some(std::ffi::OsStr::new("missing:ru_RU.UTF-8"))));
    assert!(child.get_envs().any(|(k, v)| k == "LC_TIME" && v.is_none()));
    assert!(language.refresh(Some(&Environment::from([("LC_ALL".into(), "C".into())]))));
    assert_eq!(translation::tr("Open"), "Open");
}
#[test]
fn original_packaged_catalogs_parse_if_staging_dir_supplied() {
    let Some(root) = std::env::var_os("LAWN_TEST_MO_DIR") else {
        return;
    };
    let mut count = 0;
    for d in std::fs::read_dir(root).unwrap().flatten() {
        let f = d.path().join("LC_MESSAGES/cutefish-toolkit.mo");
        if f.exists() {
            let c =
                tr::MoTranslator::from_path(&f).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
            if d.file_name() == "ru" {
                assert_ne!(c.translate("Cancel", None), "Cancel");
            }
            count += 1;
        }
    }
    assert_eq!(count, 23);
}
