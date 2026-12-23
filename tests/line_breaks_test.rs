// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::ui::line_breaks::line_breaks;
#[test]
fn break_opportunities_match_all_upstream_reference_strings() {
    for (text, want) in [
        (
            "Import the configuration file your VPN provider gives you, such as an OpenVPN .ovpn or a WireGuard .conf file.",
            &[
                7, 11, 25, 30, 35, 39, 48, 54, 59, 64, 67, 70, 78, 84, 87, 89, 99, 105, 110,
            ][..],
        ),
        (
            "Visit https://github.com/cutefishos/settings/issues?q=is%3Aopen+label%3Abug for open bugs.",
            &[6, 14, 25, 36, 45, 52, 76, 80, 85, 90][..],
        ),
        (
            "Files in /usr/share/icons/hicolor/48x48/apps/ and ~/.local/share/icons stay.",
            &[6, 9, 10, 14, 20, 26, 34, 40, 46, 50, 59, 65, 71, 76][..],
        ),
        (
            "Prices: $1,234.56, (USD) 12%, -5.5, +3; ranges 10-20 and 3/4.",
            &[8, 19, 25, 30, 36, 40, 47, 53, 57, 61][..],
        ),
        (
            "He said “hello, world!” and ‘goodbye’; then (quietly) left… really?",
            &[3, 8, 16, 24, 28, 39, 44, 54, 60, 67][..],
        ),
        (
            "A well-known, state-of-the-art e-mail client—fast—for everyone.",
            &[2, 7, 14, 20, 23, 27, 31, 33, 38, 44, 45, 49, 50, 54, 63][..],
        ),
        (
            "中文的换行规则：标点符号「不能」出现在行首，例如，句号。逗号、顿号！",
            &[
                1, 2, 3, 4, 5, 6, 8, 9, 10, 11, 12, 14, 16, 17, 18, 19, 20, 22, 23, 25, 26, 28, 29,
                31, 32, 34,
            ][..],
        ),
        (
            "日本語のテキストはどこでも改行できますが、「括弧」や句読点は例外です。",
            &[
                1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 21, 23, 25, 26,
                27, 28, 29, 30, 31, 32, 33, 35,
            ][..],
        ),
        (
            "한국어 문장은 띄어쓰기 단위로 줄을 바꿉니다. 예를 들어 이 문장처럼.",
            &[4, 8, 13, 17, 20, 26, 29, 32, 34, 39][..],
        ),
        (
            "Emoji 👍🏽 and flags 🇩🇪🇫🇷 with ZWJ 👩‍💻 sequences.",
            &[6, 11, 15, 21, 25, 30, 35, 39, 45, 55][..],
        ),
        (
            "Version 6.8.2 (build 2024-11-27T10:00) on x86_64; 1.5× scale, 150 %.",
            &[8, 14, 21, 39, 42, 50, 55, 62, 66, 68][..],
        ),
        (
            "Mixed 中文English混排 text, with 数字123和English words.",
            &[6, 7, 8, 15, 16, 18, 24, 29, 30, 31, 34, 35, 43, 49][..],
        ),
        (
            "Tabs\tand  double  spaces, trailing.  ",
            &[5, 10, 18, 26, 37][..],
        ),
        (
            "key=value;another_key=some/long/path.conf,third-item",
            &[27, 32, 48, 52][..],
        ),
    ] {
        let actual: Vec<usize> = line_breaks(text)
            .into_iter()
            .enumerate()
            .filter_map(|(i, b)| b.then_some(i))
            .collect();
        assert_eq!(actual, want, "{text}");
    }
}
