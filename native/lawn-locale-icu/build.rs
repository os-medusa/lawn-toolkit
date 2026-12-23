// SPDX-License-Identifier: BSD-3-Clause
fn main() {
    let icu = pkg_config::Config::new()
        .atleast_version("60")
        .probe("icu-i18n")
        .expect(
            "native-locale requires ICU4C development files (Debian: libicu-dev) and pkg-config",
        );
    let major = icu
        .version
        .split('.')
        .next()
        .unwrap()
        .parse::<u32>()
        .expect("numeric ICU version");
    println!("cargo:rustc-env=LAWN_ICU_MAJOR={major}");
}
