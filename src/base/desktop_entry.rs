//! Application desktop entries with session-language lookup.
use std::collections::BTreeMap;
type Values = BTreeMap<String, String>;
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct DesktopAction {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub exec: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DesktopEntry {
    pub id: String,
    pub path: String,
    pub entry_type: String,
    pub name: String,
    pub generic_name: String,
    pub comment: String,
    pub icon: String,
    pub exec: String,
    pub try_exec: String,
    pub working_directory: String,
    pub startup_wm_class: String,
    pub categories: Vec<String>,
    pub keywords: Vec<String>,
    pub mime_types: Vec<String>,
    pub only_show_in: Vec<String>,
    pub not_show_in: Vec<String>,
    pub actions: Vec<DesktopAction>,
    pub terminal: bool,
    pub no_display: bool,
    pub hidden: bool,
    pub dbus_activatable: bool,
    pub startup_notify: bool,
    pub bundle: bool,
}
impl Default for DesktopEntry {
    fn default() -> Self {
        Self {
            id: String::new(),
            path: String::new(),
            entry_type: String::new(),
            name: String::new(),
            generic_name: String::new(),
            comment: String::new(),
            icon: String::new(),
            exec: String::new(),
            try_exec: String::new(),
            working_directory: String::new(),
            startup_wm_class: String::new(),
            categories: vec![],
            keywords: vec![],
            mime_types: vec![],
            only_show_in: vec![],
            not_show_in: vec![],
            actions: vec![],
            terminal: false,
            no_display: false,
            hidden: false,
            dbus_activatable: false,
            startup_notify: true,
            bundle: false,
        }
    }
}
fn trim(s: &str) -> &str {
    s.trim_matches([' ', '\t', '\r', '\n'])
}
fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut ch = s.chars();
    while let Some(c) = ch.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        let Some(n) = ch.next() else {
            out.push(c);
            break;
        };
        let decoded = match n {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            's' => ' ',
            ';' | '\\' => n,
            _ => {
                out.push(c);
                n
            }
        };
        out.push(decoded);
    }
    out
}
fn locale_candidates(lang: &str) -> Vec<String> {
    let (name, m) = lang
        .split_once('@')
        .map(|(n, _)| (n, &lang[n.len()..]))
        .unwrap_or((lang, ""));
    let mut parts = name.split('_');
    let base = parts.next().unwrap_or("");
    let mut script = "";
    let mut territory = "";
    for p in parts {
        if p.len() == 4 {
            script = p
        } else if !p.is_empty() {
            territory = p
        }
    }
    let plain = if territory.is_empty() {
        base.to_string()
    } else {
        format!("{base}_{territory}")
    };
    let mut c = vec![
        format!("{plain}{m}"),
        plain,
        format!("{base}{m}"),
        base.into(),
    ];
    if base == "zh" {
        if territory == "MO" {
            c.push("zh_HK".into())
        }
        let traditional = script == "Hant" || matches!(territory, "HK" | "MO" | "TW");
        c.push(
            if traditional && script != "Hans" {
                "zh_TW"
            } else {
                "zh_CN"
            }
            .into(),
        )
    } else if base == "pt" {
        c.push("pt_BR".into())
    }
    c.push(name.replace('_', "-"));
    let mut unique = vec![];
    for s in c {
        if !s.is_empty() && !unique.contains(&s) {
            unique.push(s)
        }
    }
    unique
}
fn tokenize(exec: &str) -> Vec<String> {
    let mut result = vec![];
    let mut token = String::new();
    let mut quotes = None;
    let mut started = false;
    let mut it = exec.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\\'
            && let Some(n) = it.next()
        {
            token.push(n);
            continue;
        }
        if matches!(c, '"' | '\'') {
            match quotes {
                None => {
                    quotes = Some(c);
                    started = true
                }
                Some(q) if q == c => quotes = None,
                _ => token.push(c),
            }
            continue;
        }
        if quotes.is_none() && super::strings::is_ascii_whitespace(c) {
            if !token.is_empty() || started {
                result.push(std::mem::take(&mut token));
                started = false
            }
            continue;
        }
        token.push(c)
    }
    if !token.is_empty() || started {
        result.push(token)
    }
    result
}
impl DesktopEntry {
    /// Original compatibility desktop. Pass ["Lawn"] to should_show_in for a Lawn session.
    pub fn display_language() -> String {
        let s = super::settings::Settings::new(super::paths::cutefish_config("services"))
            .string_value("Language/language", "");
        if s.is_empty() {
            super::locale::Locale::system_language()
        } else {
            s.replace('-', "_")
        }
    }
    pub fn parse(id: &str, path: &str, contents: &str) -> Option<Self> {
        Self::parse_in_language(id, path, contents, "")
    }
    pub fn current_desktops() -> [&'static str; 1] {
        ["Cutefish"]
    }
    pub fn should_show(&self) -> bool {
        self.should_show_in(&Self::current_desktops())
    }
    pub fn should_show_in(&self, desktops: &[impl AsRef<str>]) -> bool {
        let matches = |list: &[String]| {
            list.iter()
                .any(|n| desktops.iter().any(|d| n.eq_ignore_ascii_case(d.as_ref())))
        };
        !self.hidden
            && !self.no_display
            && (!self.exec.is_empty() || self.dbus_activatable)
            && (self.try_exec.is_empty() || super::paths::find_executable(&self.try_exec).is_some())
            && (self.only_show_in.is_empty() || matches(&self.only_show_in))
            && !matches(&self.not_show_in)
    }
    pub fn command(&self) -> Vec<String> {
        self.command_for_arguments::<String>(&[])
    }
    pub fn command_for_arguments<S: AsRef<str>>(&self, args: &[S]) -> Vec<String> {
        let mut out = vec![];
        for t in tokenize(&self.exec) {
            match t.as_str() {
                "%F" | "%U" => out.extend(args.iter().map(|a| a.as_ref().into())),
                "%f" | "%u" => {
                    if let Some(a) = args.first() {
                        out.push(a.as_ref().into())
                    }
                }
                "%i" => {
                    if !self.icon.is_empty() {
                        out.push("--icon".into());
                        out.push(self.icon.clone())
                    }
                }
                _ => {
                    let mut s = String::new();
                    let mut it = t.chars();
                    while let Some(c) = it.next() {
                        if c != '%' {
                            s.push(c);
                            continue;
                        }
                        let Some(code) = it.next() else {
                            s.push('%');
                            break;
                        };
                        match code {
                            '%' => s.push('%'),
                            'c' => s += &self.name,
                            'k' => s += &self.path,
                            'f' | 'F' | 'u' | 'U' => {
                                if let Some(a) = args.first() {
                                    s += a.as_ref()
                                }
                            }
                            _ => (),
                        }
                    }
                    if !s.is_empty() || t.is_empty() {
                        out.push(s)
                    }
                }
            }
        }
        out
    }
    pub fn parse_exec(exec: &str) -> Vec<String> {
        Self {
            exec: exec.into(),
            ..Self::default()
        }
        .command()
    }
    /// Compatibility entry point: empty requests the desktop language setting.
    pub fn parse_in_language(id: &str, path: &str, contents: &str, language: &str) -> Option<Self> {
        let display;
        let language = if language.is_empty() {
            display = Self::display_language();
            &display
        } else {
            language
        };
        Self::parse_resolved_language(id, path, contents, language)
    }
    /// The registry already selected this language. Empty is an explicit
    /// request for unlocalized keys; it is not an ambient settings lookup.
    pub(super) fn parse_resolved_language(
        id: &str,
        path: &str,
        contents: &str,
        language: &str,
    ) -> Option<Self> {
        let langs = locale_candidates(language);
        let mut entry = Self {
            id: id.into(),
            path: path.into(),
            ..Self::default()
        };
        let mut group = "";
        let mut values = Values::new();
        let mut actions: BTreeMap<String, Values> = BTreeMap::new();
        let localized = |v: &Values, k: &str| {
            langs
                .iter()
                .find_map(|l| v.get(&format!("{k}[{l}]")))
                .or_else(|| v.get(k))
                .cloned()
                .unwrap_or_default()
        };
        let finish = |e: &mut Self, group: &str, v: &Values, a: &BTreeMap<String, Values>| {
            if group == "Desktop Entry" {
                let get = |k: &str| v.get(k).map_or("", String::as_str);
                let list = |k| {
                    get(k)
                        .split(';')
                        .filter(|s| !s.is_empty())
                        .map(|s| trim(s).to_owned())
                        .collect()
                };
                let boolean = |k| get(k).eq_ignore_ascii_case("true");
                e.entry_type = get("Type").into();
                e.name = localized(v, "Name");
                e.generic_name = localized(v, "GenericName");
                e.comment = localized(v, "Comment");
                e.icon = get("Icon").into();
                e.exec = get("Exec").into();
                e.try_exec = get("TryExec").into();
                e.working_directory = get("Path").into();
                e.startup_wm_class = get("StartupWMClass").into();
                e.categories = list("Categories");
                e.keywords = list("Keywords");
                e.mime_types = list("MimeType");
                e.only_show_in = list("OnlyShowIn");
                e.not_show_in = list("NotShowIn");
                e.terminal = boolean("Terminal");
                e.no_display = boolean("NoDisplay");
                e.hidden = boolean("Hidden");
                e.dbus_activatable = boolean("DBusActivatable");
                e.startup_notify = !get("StartupNotify").eq_ignore_ascii_case("false")
            } else if let Some(id) = group.strip_prefix("Desktop Action ")
                && let Some(v) = a.get(id)
                && !v.is_empty()
            {
                e.actions.push(DesktopAction {
                    id: id.into(),
                    name: localized(v, "Name"),
                    icon: v.get("Icon").cloned().unwrap_or_default(),
                    exec: v.get("Exec").cloned().unwrap_or_default(),
                })
            }
        };
        for raw in contents.split('\n') {
            let line = trim(raw);
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(g) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                finish(&mut entry, group, &values, &actions);
                values.clear();
                group = g;
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            if k.is_empty() {
                continue;
            }
            let k = trim(k);
            let v = unescape(trim(v));
            if let Some(id) = group.strip_prefix("Desktop Action ") {
                actions.entry(id.into()).or_default().insert(k.into(), v);
            } else if group == "Desktop Entry" {
                values.insert(k.into(), v);
            }
        }
        finish(&mut entry, group, &values, &actions);
        (entry.entry_type == "Application" && (!entry.name.is_empty() || entry.hidden))
            .then_some(entry)
    }
}
